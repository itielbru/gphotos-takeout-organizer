use std::collections::HashSet;
use std::fs::{self, File, OpenOptions};
use std::io::{self, BufRead, BufReader, Write};
use std::path::Path;
use std::sync::Mutex;

pub const JOURNAL_FILE_NAME: &str = ".gphotos-resume.log";

/// Append-only journal of processed entry keys so interrupted runs can resume cleanly.
pub struct ResumeJournal {
    done: Mutex<HashSet<String>>,
    writer: Mutex<File>,
}

impl ResumeJournal {
    pub fn open(output_dir: &Path) -> io::Result<Self> {
        fs::create_dir_all(output_dir)?;
        let path = output_dir.join(JOURNAL_FILE_NAME);

        let mut done = HashSet::new();
        if path.exists() {
            let file = File::open(&path)?;
            for line in BufReader::new(file).lines().map_while(Result::ok) {
                let trimmed = line.trim();
                if !trimmed.is_empty() {
                    done.insert(trimmed.to_string());
                }
            }
        }

        let writer = OpenOptions::new().create(true).append(true).open(&path)?;
        Ok(Self {
            done: Mutex::new(done),
            writer: Mutex::new(writer),
        })
    }

    #[must_use]
    pub fn is_done(&self, key: &str) -> bool {
        self.done
            .lock()
            .map(|set| set.contains(key))
            .unwrap_or(false)
    }

    pub fn mark_done(&self, key: &str) -> io::Result<()> {
        if let Ok(mut set) = self.done.lock() {
            if !set.insert(key.to_string()) {
                return Ok(());
            }
        }
        if let Ok(mut writer) = self.writer.lock() {
            writeln!(writer, "{key}")?;
            writer.flush()?;
        }
        Ok(())
    }
}
