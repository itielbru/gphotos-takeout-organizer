use std::collections::VecDeque;
use std::fs::{self, File};
use std::io::{self, BufRead, BufReader, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use chrono::{DateTime, NaiveDateTime, Utc};
use thiserror::Error;

const STATUS_PREFIX: &str = "gphotos-status=";
const MAX_ERROR_BUFFER_BYTES: usize = 256 * 1024;
const VIDEO_EXTENSIONS: &[&str] = &["mp4", "mov", "m4v", "mp", "mv", "3gp"];

#[derive(Debug, Error)]
pub enum ExifToolError {
    #[error("failed to start ExifTool at '{path}': {source}")]
    Start {
        path: String,
        #[source]
        source: io::Error,
    },
    #[error("invalid ExifTool argument: {0}")]
    InvalidInput(String),
    #[error("ExifTool write failed: {0}")]
    WriteFailed(String),
    #[error("ExifTool timed out writing '{file}' after {seconds}s")]
    Timeout { file: String, seconds: u64 },
    #[error("ExifTool worker unavailable: {0}")]
    WorkerUnavailable(String),
}

/// Metadata payload written into one media file by ExifTool.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ExifMetadata {
    pub date_taken_local: Option<NaiveDateTime>,
    pub date_taken_utc: Option<DateTime<Utc>>,
    pub offset: Option<String>,
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
    pub altitude: Option<f64>,
    pub description: Option<String>,
    pub favorited: bool,
}

impl ExifMetadata {
    #[must_use]
    pub fn has_gps(&self) -> bool {
        self.latitude.is_some() && self.longitude.is_some()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.date_taken_local.is_none()
            && self.date_taken_utc.is_none()
            && !self.has_gps()
            && self
                .description
                .as_deref()
                .is_none_or(|d| d.trim().is_empty())
            && !self.favorited
    }
}

/// Builds the per-file ExifTool argument list (one token per line for `-@ -`).
#[must_use]
pub fn build_args(file_path: &Path, meta: &ExifMetadata) -> Vec<String> {
    let mut args = common_args();

    let is_video = is_video(file_path);

    if is_video {
        args.push("-api".to_string());
        args.push("QuickTimeUTC=1".to_string());
        // Under QuickTimeUTC a value without a zone is read as this computer's
        // local time, so a UTC instant has to say that it is one.
        let created = meta
            .date_taken_utc
            .map(|utc| utc.format("%Y:%m:%d %H:%M:%S+00:00").to_string())
            .or_else(|| {
                let local = meta.date_taken_local?;
                Some(local.format("%Y:%m:%d %H:%M:%S").to_string())
            });
        if let Some(v) = created {
            args.push(format!("-QuickTime:CreateDate={v}"));
            args.push(format!("-QuickTime:ModifyDate={v}"));
        }
        if let (Some(lat), Some(lon)) = (meta.latitude, meta.longitude) {
            args.push(format!("-Keys:GPSCoordinates={}", format_iso6709(lat, lon)));
        }
    } else {
        if let Some(local) = meta.date_taken_local {
            let v = local.format("%Y:%m:%d %H:%M:%S");
            args.push(format!("-EXIF:DateTimeOriginal={v}"));
            args.push(format!("-EXIF:CreateDate={v}"));
            if let Some(ref offset) = meta.offset {
                if !offset.is_empty() {
                    args.push(format!("-EXIF:OffsetTimeOriginal={offset}"));
                    args.push(format!("-EXIF:OffsetTimeDigitized={offset}"));
                }
            }
        }
        if let (Some(lat), Some(lon)) = (meta.latitude, meta.longitude) {
            args.push(format!("-EXIF:GPSLatitude={}", lat.abs()));
            args.push(format!(
                "-EXIF:GPSLatitudeRef={}",
                if lat >= 0.0 { "N" } else { "S" }
            ));
            args.push(format!("-EXIF:GPSLongitude={}", lon.abs()));
            args.push(format!(
                "-EXIF:GPSLongitudeRef={}",
                if lon >= 0.0 { "E" } else { "W" }
            ));
            if let Some(alt) = meta.altitude {
                args.push(format!("-EXIF:GPSAltitude={alt}"));
            }
        }
    }

    if let Some(caption) = caption(meta) {
        args.push("-ec".to_string());
        args.push(format!("-XMP-dc:Description={caption}"));
        if !is_video {
            args.push(format!("-EXIF:ImageDescription={caption}"));
        }
    }

    if meta.favorited {
        args.push("-XMP:Rating=5".to_string());
    }

    args.push(file_path.to_string_lossy().into_owned());
    args
}

type ArgsBuilder = fn(&Path, &ExifMetadata) -> Vec<String>;

/// The same metadata as [`build_args`] writes to a photo, in XMP tags only.
fn build_xmp_args(file_path: &Path, meta: &ExifMetadata) -> Vec<String> {
    let mut args = common_args();
    if let Some(local) = meta.date_taken_local {
        let offset = meta.offset.as_deref().unwrap_or_default();
        let taken = format!("{}{offset}", local.format("%Y:%m:%d %H:%M:%S"));
        args.push(format!("-XMP-exif:DateTimeOriginal={taken}"));
        args.push(format!("-XMP-xmp:CreateDate={taken}"));
    }
    if let (Some(lat), Some(lon)) = (meta.latitude, meta.longitude) {
        args.push(format!("-XMP-exif:GPSLatitude={lat}"));
        args.push(format!("-XMP-exif:GPSLongitude={lon}"));
        if let Some(alt) = meta.altitude {
            args.push(format!("-XMP-exif:GPSAltitude={}", alt.abs()));
            args.push(format!("-XMP-exif:GPSAltitudeRef#={}", u8::from(alt < 0.0)));
        }
    }
    if let Some(caption) = caption(meta) {
        args.push("-ec".to_string());
        args.push(format!("-XMP-dc:Description={caption}"));
    }
    if meta.favorited {
        args.push("-XMP:Rating=5".to_string());
    }
    args.push(file_path.to_string_lossy().into_owned());
    args
}

fn common_args() -> Vec<String> {
    vec![
        "-charset".to_string(),
        "filename=utf8".to_string(),
        "-codedcharacterset=utf8".to_string(),
        "-overwrite_original".to_string(),
        "-echo4".to_string(),
        format!("{STATUS_PREFIX}${{status}}"),
        "-api".to_string(),
        "LargeFileSupport=1".to_string(),
    ]
}

/// The description with line breaks escaped for `-ec`, one argument per line.
fn caption(meta: &ExifMetadata) -> Option<String> {
    let desc = meta.description.as_deref().filter(|s| !s.is_empty())?;
    Some(
        desc.replace('\\', "\\\\")
            .replace('\r', "\\r")
            .replace('\n', "\\n"),
    )
}

fn is_video(path: &Path) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| {
        let lower = e.to_ascii_lowercase();
        VIDEO_EXTENSIONS.contains(&lower.as_str())
    })
}

/// Where the last well-formed top-level box ends, if bytes follow it and the
/// boxes before them include the `moov` that holds the metadata.
fn end_of_mp4_boxes(path: &Path) -> io::Result<Option<u64>> {
    let mut file = File::open(path)?;
    let length = file.metadata()?.len();
    let mut offset = 0_u64;
    let mut has_moov = false;
    while length - offset >= 8 {
        file.seek(SeekFrom::Start(offset))?;
        let mut header = [0_u8; 8];
        file.read_exact(&mut header)?;
        let kind = &header[4..8];
        let mut size = u64::from(u32::from_be_bytes([
            header[0], header[1], header[2], header[3],
        ]));
        let mut header_size = 8;
        if size == 1 && length - offset >= 16 {
            let mut large = [0_u8; 8];
            file.read_exact(&mut large)?;
            size = u64::from_be_bytes(large);
            header_size = 16;
        }
        let named = kind.iter().all(|b| b.is_ascii_graphic() || *b == b' ');
        if !named || size < header_size || size > length - offset {
            break;
        }
        has_moov |= kind == b"moov";
        offset += size;
    }
    Ok((has_moov && offset < length).then_some(offset))
}

fn format_iso6709(lat: f64, lon: f64) -> String {
    format!("{lat:+08.4}{lon:+09.4}/")
}

/// Attempts to locate an ExifTool executable in standard locations or `PATH`.
#[must_use]
pub fn locate_exiftool() -> Option<PathBuf> {
    if let Ok(env_path) = std::env::var("GPHOTOS_EXIFTOOL") {
        let p = PathBuf::from(env_path);
        if p.is_file() {
            return Some(p);
        }
    }

    let bin_name = if cfg!(windows) {
        "exiftool.exe"
    } else {
        "exiftool"
    };

    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            for candidate in [
                dir.join("Tools").join(bin_name),
                dir.join(bin_name),
                dir.join("resources").join("Tools").join(bin_name),
                dir.join("..")
                    .join("Resources")
                    .join("Tools")
                    .join(bin_name),
                dir.join("..")
                    .join("Resources")
                    .join("resources")
                    .join("Tools")
                    .join(bin_name),
            ] {
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }
    }

    #[cfg(windows)]
    if let Ok(local_app_data) = std::env::var("LOCALAPPDATA") {
        let shared = PathBuf::from(local_app_data)
            .join("GPhotosTakeout")
            .join("Tools")
            .join("exiftool.exe");
        if shared.is_file() {
            return Some(shared);
        }
    }

    if let Ok(path_var) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path_var) {
            let candidate = dir.join(bin_name);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }

    None
}

type WaiterTx = mpsc::Sender<Result<(), String>>;

/// One persistent ExifTool child process running in `-stay_open True -@ -` mode.
struct ExifToolWorker {
    child: Child,
    stdin: Option<ChildStdin>,
    waiters: Arc<Mutex<VecDeque<WaiterTx>>>,
    error_buffer: Arc<Mutex<String>>,
    faulted: Arc<AtomicBool>,
    disposing: Arc<AtomicBool>,
    _stdout_thread: Option<JoinHandle<()>>,
    _stderr_thread: Option<JoinHandle<()>>,
}

impl ExifToolWorker {
    fn start(exiftool_path: &str) -> Result<Self, ExifToolError> {
        let mut cmd = Command::new(exiftool_path);
        cmd.args(["-stay_open", "True", "-@", "-"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }

        let mut child = cmd.spawn().map_err(|source| ExifToolError::Start {
            path: exiftool_path.to_string(),
            source,
        })?;

        let stdin = child.stdin.take();
        let stdout = child.stdout.take();
        let stderr = child.stderr.take();

        let waiters: Arc<Mutex<VecDeque<WaiterTx>>> = Arc::new(Mutex::new(VecDeque::new()));
        let error_buffer = Arc::new(Mutex::new(String::new()));
        let faulted = Arc::new(AtomicBool::new(false));
        let disposing = Arc::new(AtomicBool::new(false));

        let stdout_thread = stdout.map(|mut out| {
            let faulted_c = Arc::clone(&faulted);
            thread::spawn(move || {
                let mut sink = io::sink();
                if io::copy(&mut out, &mut sink).is_err() {
                    faulted_c.store(true, Ordering::Relaxed);
                }
            })
        });

        let stderr_thread = stderr.map(|err| {
            let waiters_c = Arc::clone(&waiters);
            let error_buf_c = Arc::clone(&error_buffer);
            let faulted_c = Arc::clone(&faulted);
            let disposing_c = Arc::clone(&disposing);
            thread::spawn(move || {
                let mut reader = BufReader::new(err);
                let mut line = String::new();
                let mut diagnostics = String::new();
                loop {
                    line.clear();
                    match reader.read_line(&mut line) {
                        Ok(0) => break,
                        Ok(_) => {
                            let trimmed = line.trim_end_matches(['\r', '\n']);
                            if let Some(code) = trimmed.strip_prefix(STATUS_PREFIX) {
                                let waiter = waiters_c.lock().ok().and_then(|mut q| q.pop_front());
                                if let Some(tx) = waiter {
                                    if code.trim() == "0" {
                                        if !diagnostics.is_empty() {
                                            if let Ok(mut buf) = error_buf_c.lock() {
                                                append_bounded(&mut buf, &diagnostics);
                                            }
                                        }
                                        let _ = tx.send(Ok(()));
                                    } else {
                                        let msg = diagnostics.trim().to_string();
                                        let _ = tx.send(Err(if msg.is_empty() {
                                            format!("ExifTool returned status {code}")
                                        } else {
                                            msg
                                        }));
                                    }
                                    diagnostics.clear();
                                }
                            } else {
                                append_bounded(&mut diagnostics, trimmed);
                                append_bounded(&mut diagnostics, "\n");
                            }
                        }
                        Err(_) => break,
                    }
                }
                if !disposing_c.load(Ordering::Relaxed) {
                    faulted_c.store(true, Ordering::Relaxed);
                    if let Ok(mut q) = waiters_c.lock() {
                        while let Some(tx) = q.pop_front() {
                            let _ = tx.send(Err("ExifTool exited unexpectedly.".to_string()));
                        }
                    }
                }
            })
        });

        Ok(Self {
            child,
            stdin,
            waiters,
            error_buffer,
            faulted,
            disposing,
            _stdout_thread: stdout_thread,
            _stderr_thread: stderr_thread,
        })
    }

    fn is_healthy(&mut self) -> bool {
        if self.faulted.load(Ordering::Relaxed) {
            return false;
        }
        matches!(self.child.try_wait(), Ok(None))
    }

    fn write(
        &mut self,
        file_path: &Path,
        meta: &ExifMetadata,
        timeout: Duration,
        arguments: ArgsBuilder,
    ) -> Result<(), ExifToolError> {
        if meta.is_empty() {
            return Ok(());
        }
        if !self.is_healthy() {
            return Err(ExifToolError::WorkerUnavailable(
                "process faulted or exited".to_string(),
            ));
        }

        let abs_path = std::fs::canonicalize(file_path).unwrap_or_else(|_| file_path.to_path_buf());
        let clean_path = strip_windows_verbatim_prefix(&abs_path);
        let args = arguments(&clean_path, meta);
        for arg in &args {
            if arg.contains(['\r', '\n', '\0']) {
                return Err(ExifToolError::InvalidInput(
                    "ExifTool arguments cannot contain a line break or NUL.".to_string(),
                ));
            }
        }

        let (tx, rx) = mpsc::channel();
        if let Ok(mut q) = self.waiters.lock() {
            q.push_back(tx);
        }

        let write_res: io::Result<()> = (|| {
            let stdin = self
                .stdin
                .as_mut()
                .ok_or_else(|| io::Error::other("ExifTool stdin closed"))?;
            for arg in &args {
                stdin.write_all(arg.as_bytes())?;
                stdin.write_all(b"\n")?;
            }
            stdin.write_all(b"-execute\n")?;
            stdin.flush()
        })();

        if let Err(err) = write_res {
            self.kill_faulted();
            return Err(ExifToolError::WorkerUnavailable(err.to_string()));
        }

        match rx.recv_timeout(timeout) {
            Ok(Ok(())) => Ok(()),
            Ok(Err(msg)) => Err(ExifToolError::WriteFailed(msg)),
            Err(mpsc::RecvTimeoutError::Timeout) => {
                self.kill_faulted();
                let name = file_path
                    .file_name()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_else(|| file_path.to_string_lossy().into_owned());
                Err(ExifToolError::Timeout {
                    file: name,
                    seconds: timeout.as_secs(),
                })
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                self.kill_faulted();
                Err(ExifToolError::WorkerUnavailable(
                    "ExifTool reader disconnected".to_string(),
                ))
            }
        }
    }

    fn drain_errors(&self) -> String {
        self.error_buffer
            .lock()
            .map(|mut buf| std::mem::take(&mut *buf))
            .unwrap_or_default()
    }

    fn kill_faulted(&mut self) {
        self.faulted.store(true, Ordering::Relaxed);
        self.stdin.take();
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Drop for ExifToolWorker {
    fn drop(&mut self) {
        self.disposing.store(true, Ordering::Relaxed);
        if let Some(mut stdin) = self.stdin.take() {
            let _ = stdin.write_all(b"-stay_open\nFalse\n");
            let _ = stdin.flush();
        }
        for _ in 0..50 {
            if matches!(self.child.try_wait(), Ok(Some(_))) {
                return;
            }
            thread::sleep(Duration::from_millis(20));
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Fixed-size pool of persistent ExifTool processes with automatic replacement on crash/timeout.
pub struct ExifToolPool {
    exiftool_path: String,
    timeout: Duration,
    available: Mutex<VecDeque<ExifToolWorker>>,
    cv: Condvar,
    lost_errors: Mutex<String>,
}

impl ExifToolPool {
    pub fn start(
        exiftool_path: &str,
        size: usize,
        timeout: Duration,
    ) -> Result<Self, ExifToolError> {
        let count = size.max(1);
        let mut workers = VecDeque::with_capacity(count);
        for _ in 0..count {
            workers.push_back(ExifToolWorker::start(exiftool_path)?);
        }
        Ok(Self {
            exiftool_path: exiftool_path.to_string(),
            timeout,
            available: Mutex::new(workers),
            cv: Condvar::new(),
            lost_errors: Mutex::new(String::new()),
        })
    }

    pub fn write(&self, file_path: &Path, meta: &ExifMetadata) -> Result<(), ExifToolError> {
        match self.write_direct(file_path, meta, build_args) {
            Err(ExifToolError::WriteFailed(msg))
                if is_video(file_path) && msg.contains("garbage at end of file") =>
            {
                self.write_around_trailer(file_path, meta, msg)
            }
            Err(ExifToolError::WriteFailed(msg))
                if !is_video(file_path) && msg.contains("Error reading") && msg.contains("IFD") =>
            {
                // Some cameras wrote EXIF that ExifTool cannot rebuild. XMP sits
                // beside it, so the EXIF block is carried over as it is.
                self.write_direct(file_path, meta, build_xmp_args)
            }
            result => result,
        }
    }

    /// Samsung phones append a trailer after the last MP4 box. ExifTool will not
    /// write such a file, and forcing it (`-m`) deletes the trailer, so tag a copy
    /// without it and put the same bytes back.
    fn write_around_trailer(
        &self,
        file_path: &Path,
        meta: &ExifMetadata,
        refusal: String,
    ) -> Result<(), ExifToolError> {
        let io_error = |err: io::Error| ExifToolError::WriteFailed(format!("{refusal} ({err})"));
        let Some(end) = end_of_mp4_boxes(file_path).map_err(io_error)? else {
            return Err(ExifToolError::WriteFailed(refusal));
        };
        // Same folder, so the final rename is atomic; same extension, so ExifTool
        // treats it the same way.
        let mut name = std::ffi::OsString::from("notrailer-");
        name.push(file_path.file_name().unwrap_or_default());
        let copy = file_path.with_file_name(name);

        let result = (|| {
            let mut source = File::open(file_path).map_err(io_error)?;
            let mut target = File::create_new(&copy).map_err(io_error)?;
            io::copy(&mut (&mut source).take(end), &mut target).map_err(io_error)?;
            drop(target);
            self.write_direct(&copy, meta, build_args)?;
            let mut target = fs::OpenOptions::new()
                .append(true)
                .open(&copy)
                .map_err(io_error)?;
            source.seek(SeekFrom::Start(end)).map_err(io_error)?;
            io::copy(&mut source, &mut target).map_err(io_error)?;
            drop(target);
            drop(source);
            fs::rename(&copy, file_path).map_err(io_error)
        })();
        if result.is_err() {
            let _ = fs::remove_file(&copy);
        }
        result
    }

    fn write_direct(
        &self,
        file_path: &Path,
        meta: &ExifMetadata,
        arguments: ArgsBuilder,
    ) -> Result<(), ExifToolError> {
        if meta.is_empty() {
            return Ok(());
        }

        let mut worker = self.borrow_worker();
        if !worker.is_healthy() {
            self.preserve_errors(&worker);
            drop(worker);
            worker = ExifToolWorker::start(&self.exiftool_path)?;
        }

        let result = worker.write(file_path, meta, self.timeout, arguments);
        let needs_replace = matches!(
            result,
            Err(ExifToolError::Timeout { .. } | ExifToolError::WorkerUnavailable(_))
        );

        if needs_replace {
            self.preserve_errors(&worker);
            drop(worker);
            if let Ok(fresh) = ExifToolWorker::start(&self.exiftool_path) {
                self.return_worker(fresh);
            }
        } else {
            self.return_worker(worker);
        }

        result
    }

    /// Collects and clears any non-fatal stderr diagnostics emitted by pool workers.
    #[must_use]
    pub fn drain_errors(&self) -> String {
        let mut out = self
            .lost_errors
            .lock()
            .map(|mut s| std::mem::take(&mut *s))
            .unwrap_or_default();
        if let Ok(workers) = self.available.lock() {
            for w in workers.iter() {
                let err = w.drain_errors();
                if !err.trim().is_empty() {
                    out.push_str(&err);
                }
            }
        }
        out
    }

    fn borrow_worker(&self) -> ExifToolWorker {
        let mut guard = self.available.lock().expect("exiftool pool lock poisoned");
        loop {
            if let Some(worker) = guard.pop_front() {
                return worker;
            }
            guard = self.cv.wait(guard).expect("exiftool pool condvar poisoned");
        }
    }

    fn return_worker(&self, worker: ExifToolWorker) {
        if let Ok(mut guard) = self.available.lock() {
            guard.push_back(worker);
            self.cv.notify_one();
        }
    }

    fn preserve_errors(&self, worker: &ExifToolWorker) {
        let err = worker.drain_errors();
        if !err.trim().is_empty() {
            if let Ok(mut lost) = self.lost_errors.lock() {
                append_bounded(&mut lost, &err);
            }
        }
    }
}

fn append_bounded(buf: &mut String, text: &str) {
    buf.push_str(text);
    if buf.len() > MAX_ERROR_BUFFER_BYTES {
        let mut cut = buf.len() - MAX_ERROR_BUFFER_BYTES;
        while cut < buf.len() && !buf.is_char_boundary(cut) {
            cut += 1;
        }
        buf.drain(..cut);
    }
}

fn strip_windows_verbatim_prefix(path: &Path) -> PathBuf {
    let raw = path.to_string_lossy();
    if let Some(rest) = raw.strip_prefix(r"\\?\UNC\") {
        PathBuf::from(format!(r"\\{rest}"))
    } else if let Some(rest) = raw.strip_prefix(r"\\?\") {
        PathBuf::from(rest)
    } else {
        path.to_path_buf()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    #[test]
    fn builds_photo_args_with_offset_gps_multiline_caption_and_rating() {
        let local = NaiveDate::from_ymd_opt(2023, 8, 15)
            .unwrap()
            .and_hms_opt(14, 25, 36)
            .unwrap();
        let meta = ExifMetadata {
            date_taken_local: Some(local),
            date_taken_utc: Some(DateTime::<Utc>::from_naive_utc_and_offset(local, Utc)),
            offset: Some("+03:00".to_string()),
            latitude: Some(31.7683),
            longitude: Some(-35.2137),
            altitude: Some(754.5),
            description: Some("Line 1\nLine 2\\path".to_string()),
            favorited: true,
        };

        let args = build_args(Path::new("C:/photos/טיול.jpg"), &meta);
        assert!(args.contains(&"-EXIF:DateTimeOriginal=2023:08:15 14:25:36".to_string()));
        assert!(args.contains(&"-EXIF:OffsetTimeOriginal=+03:00".to_string()));
        assert!(args.contains(&"-EXIF:GPSLatitude=31.7683".to_string()));
        assert!(args.contains(&"-EXIF:GPSLatitudeRef=N".to_string()));
        assert!(args.contains(&"-EXIF:GPSLongitude=35.2137".to_string()));
        assert!(args.contains(&"-EXIF:GPSLongitudeRef=W".to_string()));
        assert!(args.contains(&"-EXIF:GPSAltitude=754.5".to_string()));
        assert!(args.contains(&"-ec".to_string()));
        assert!(args.contains(&"-XMP-dc:Description=Line 1\\nLine 2\\\\path".to_string()));
        assert!(args.contains(&"-EXIF:ImageDescription=Line 1\\nLine 2\\\\path".to_string()));
        assert!(args.contains(&"-XMP:Rating=5".to_string()));
    }

    #[test]
    fn builds_video_args_with_quicktime_utc_and_iso6709_gps() {
        let utc = DateTime::<Utc>::from_timestamp(1_692_100_800, 0).unwrap();
        let meta = ExifMetadata {
            date_taken_local: None,
            date_taken_utc: Some(utc),
            offset: None,
            latitude: Some(31.7683),
            longitude: Some(35.2137),
            altitude: None,
            description: None,
            favorited: false,
        };

        let args = build_args(Path::new("/tmp/clip.mp4"), &meta);
        assert!(args.contains(&"QuickTimeUTC=1".to_string()));
        assert!(args.contains(&"-QuickTime:CreateDate=2023:08:15 12:00:00+00:00".to_string()));
        assert!(args.contains(&"-Keys:GPSCoordinates=+31.7683+035.2137/".to_string()));
        assert!(!args
            .iter()
            .any(|a| a.starts_with("-EXIF:ImageDescription=")));
    }
}
