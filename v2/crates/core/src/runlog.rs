//! Plain-text log of one run, so a problem can be diagnosed after the fact.
//! It stays on this computer and contains file names and paths.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use chrono::Utc;

/// Thread-safe line writer. Every line goes straight to disk, so it survives a crash.
pub struct RunLog {
    file: Mutex<File>,
}

impl RunLog {
    /// Opens `path` for appending, creating its folder.
    pub fn open(path: &Path) -> io::Result<Self> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let file = OpenOptions::new().create(true).append(true).open(path)?;
        Ok(Self {
            file: Mutex::new(file),
        })
    }

    pub fn info(&self, message: &str) {
        self.line("INFO ", message);
    }

    pub fn error(&self, message: &str) {
        self.line("ERROR", message);
    }

    // Logging must never fail a run, so write errors are dropped.
    fn line(&self, level: &str, message: &str) {
        if let Ok(mut file) = self.file.lock() {
            let time = Utc::now().format("%Y-%m-%dT%H:%M:%S%.3fZ");
            let message = message.replace(['\r', '\n'], " ");
            let _ = writeln!(file, "{time} {level} {message}");
        }
    }
}

/// A new timestamped file in the folder v1 logs to
/// (`%LOCALAPPDATA%\GPhotosTakeout\logs` on Windows).
#[must_use]
pub fn default_log_path() -> Option<PathBuf> {
    let var = |name: &str| std::env::var_os(name).map(PathBuf::from);
    let folder = if cfg!(windows) {
        var("LOCALAPPDATA")?.join("GPhotosTakeout").join("logs")
    } else if cfg!(target_os = "macos") {
        var("HOME")?.join("Library/Logs/GPhotosTakeout")
    } else {
        var("HOME")?.join(".local/share/GPhotosTakeout/logs")
    };
    let stamp = Utc::now().format("%Y%m%d-%H%M%S-%3f");
    Some(folder.join(format!("v2-run-{stamp}.log")))
}
