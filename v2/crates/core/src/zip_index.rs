//! Access to every central-directory record of a ZIP, including repeated names.
//!
//! The `zip` crate keys entries by name, so of several records sharing a name only
//! the last is reachable. The hidden ones are reached by opening the same file again
//! behind a central directory that lists only the records not yet seen.

use std::collections::HashMap;
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::sync::Arc;

use zip::read::ZipFile;
use zip::result::ZipResult;
use zip::ZipArchive;

const RECORD_SIGNATURE: &[u8; 4] = b"PK\x01\x02";
const RECORD_FIXED_LEN: usize = 46;

/// The first `head_len` bytes of a file, followed by the in-memory `tail`.
pub(crate) struct ArchiveView {
    file: Arc<File>,
    head_len: u64,
    tail: Vec<u8>,
    position: u64,
}

impl Read for ArchiveView {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = if self.position < self.head_len {
            let left = usize::try_from(self.head_len - self.position).unwrap_or(usize::MAX);
            let len = buf.len().min(left);
            // The handle is shared between views, so seek before every read.
            let mut file = &*self.file;
            file.seek(SeekFrom::Start(self.position))?;
            file.read(&mut buf[..len])?
        } else {
            let start = usize::try_from(self.position - self.head_len).unwrap_or(usize::MAX);
            self.tail.get(start..).unwrap_or_default().read(buf)?
        };
        self.position += n as u64;
        Ok(n)
    }
}

impl Seek for ArchiveView {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        let end = self.head_len + self.tail.len() as u64;
        self.position = match to {
            SeekFrom::Start(offset) => Some(offset),
            SeekFrom::End(delta) => end.checked_add_signed(delta),
            SeekFrom::Current(delta) => self.position.checked_add_signed(delta),
        }
        .ok_or_else(|| io::Error::from(io::ErrorKind::InvalidInput))?;
        Ok(self.position)
    }
}

/// A ZIP archive whose entries are addressed by central-directory order.
pub(crate) struct IndexedZip {
    /// The archive as written, then one view per further repetition of a name.
    layers: Vec<ZipArchive<ArchiveView>>,
    /// For each record: its layer and its index within that layer.
    slots: Vec<(usize, usize)>,
}

impl IndexedZip {
    pub(crate) fn open(file: File) -> ZipResult<Self> {
        let file = Arc::new(file);
        let file_len = file.metadata()?.len();
        let mut base = ZipArchive::new(ArchiveView {
            file: Arc::clone(&file),
            head_len: file_len,
            tail: Vec::new(),
            position: 0,
        })?;

        let directory_start = base.central_directory_start();
        let archive_offset = base.offset();
        let records = read_records(&file, directory_start)?;

        if records.len() <= base.len() {
            let slots = (0..base.len()).map(|i| (0, i)).collect();
            return Ok(Self {
                layers: vec![base],
                slots,
            });
        }

        let mut positions = Vec::with_capacity(records.len());
        let mut next = directory_start;
        for record in &records {
            positions.push(next);
            next += record.len() as u64;
        }

        let mut slots = vec![None; records.len()];
        let ordinals: HashMap<u64, usize> = positions.iter().copied().zip(0..).collect();
        for i in 0..base.len() {
            if let Some(&n) = ordinals.get(&base.by_index_raw(i)?.central_header_start()) {
                slots[n] = Some((0, i));
            }
        }
        let mut layers = vec![base];

        loop {
            let hidden: Vec<usize> = (0..slots.len()).filter(|&n| slots[n].is_none()).collect();
            if hidden.is_empty() {
                break;
            }

            let mut ordinals = HashMap::with_capacity(hidden.len());
            let mut directory = Vec::new();
            for &n in &hidden {
                ordinals.insert(directory_start + directory.len() as u64, n);
                directory.extend_from_slice(&records[n]);
            }
            let end = end_records(
                hidden.len() as u64,
                directory.len() as u64,
                directory_start - archive_offset,
            );
            directory.extend(end);

            let mut layer = ZipArchive::new(ArchiveView {
                file: Arc::clone(&file),
                head_len: directory_start,
                tail: directory,
                position: 0,
            })?;
            let mut found = 0;
            for i in 0..layer.len() {
                if let Some(&n) = ordinals.get(&layer.by_index_raw(i)?.central_header_start()) {
                    slots[n] = Some((layers.len(), i));
                    found += 1;
                }
            }
            if found == 0 {
                return Err(io::Error::other("cannot index repeated ZIP entry names").into());
            }
            layers.push(layer);
        }

        Ok(Self {
            layers,
            slots: slots.into_iter().flatten().collect(),
        })
    }

    pub(crate) fn len(&self) -> usize {
        self.slots.len()
    }

    pub(crate) fn by_index(&mut self, index: usize) -> ZipResult<ZipFile<'_, ArchiveView>> {
        let (layer, i) = *self
            .slots
            .get(index)
            .ok_or(zip::result::ZipError::FileNotFound)?;
        self.layers[layer].by_index(i)
    }
}

/// Reads the raw central-directory records that begin at `start`.
fn read_records(file: &File, start: u64) -> io::Result<Vec<Vec<u8>>> {
    let mut reader = io::BufReader::new(file);
    reader.seek(SeekFrom::Start(start))?;
    let mut records = Vec::new();
    loop {
        let mut record = vec![0_u8; RECORD_FIXED_LEN];
        match reader.read_exact(&mut record) {
            Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => break,
            other => other?,
        }
        if !record.starts_with(RECORD_SIGNATURE) {
            break;
        }
        // Name, extra field and comment lengths.
        let variable: usize = [28, 30, 32]
            .iter()
            .map(|&at| usize::from(u16::from_le_bytes([record[at], record[at + 1]])))
            .sum();
        record.resize(RECORD_FIXED_LEN + variable, 0);
        reader.read_exact(&mut record[RECORD_FIXED_LEN..])?;
        records.push(record);
    }
    Ok(records)
}

/// ZIP64 end-of-central-directory record, its locator, and the classic record.
fn end_records(entries: u64, directory_len: u64, directory_offset: u64) -> Vec<u8> {
    let mut end = Vec::new();
    // ZIP64 end of central directory.
    end.extend_from_slice(b"PK\x06\x06");
    end.extend(44_u64.to_le_bytes());
    end.extend(45_u16.to_le_bytes()); // version made by
    end.extend(45_u16.to_le_bytes()); // version needed
    end.extend([0_u8; 8]); // disk numbers
    end.extend(entries.to_le_bytes());
    end.extend(entries.to_le_bytes());
    end.extend(directory_len.to_le_bytes());
    end.extend(directory_offset.to_le_bytes());
    // ZIP64 locator.
    end.extend_from_slice(b"PK\x06\x07");
    end.extend(0_u32.to_le_bytes());
    end.extend((directory_offset + directory_len).to_le_bytes());
    end.extend(1_u32.to_le_bytes());
    // Classic record that defers every field to ZIP64.
    end.extend_from_slice(b"PK\x05\x06");
    end.extend([0_u8; 4]);
    end.extend([0xFF_u8; 12]);
    end.extend([0_u8; 2]);
    end
}
