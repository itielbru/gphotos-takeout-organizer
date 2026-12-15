use std::fs;
use std::io;
use std::path::Path;

use crate::models::ProcessingReport;

/// Writes a `ProcessingReport` to JSON.
pub fn write_report_json(report: &ProcessingReport, path: &Path) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }
    let json = serde_json::to_string_pretty(report).map_err(io::Error::other)?;
    fs::write(path, json)
}

/// Writes a `ProcessingReport` to UTF-8 CSV with BOM (matching v1 column schema).
pub fn write_report_csv(report: &ProcessingReport, path: &Path) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }
    let mut out = String::from("\u{FEFF}FileName,SourceFolder,Matched,DateSource,DestinationPath,MetadataWritten,IsDuplicate,Planned,Error\n");
    for o in &report.outcomes {
        out.push_str(&csv_escape(&o.file_name));
        out.push(',');
        out.push_str(&csv_escape(&o.source_folder));
        out.push(',');
        out.push_str(if o.matched { "True" } else { "False" });
        out.push(',');
        out.push_str(&csv_escape(o.date_source.as_deref().unwrap_or("")));
        out.push(',');
        out.push_str(&csv_escape(o.destination_path.as_deref().unwrap_or("")));
        out.push(',');
        out.push_str(if o.metadata_written { "True" } else { "False" });
        out.push(',');
        out.push_str(if o.is_duplicate { "True" } else { "False" });
        out.push(',');
        out.push_str(if o.planned { "True" } else { "False" });
        out.push(',');
        out.push_str(&csv_escape(o.error.as_deref().unwrap_or("")));
        out.push('\n');
    }
    fs::write(path, out)
}

fn csv_escape(value: &str) -> String {
    if value.is_empty() {
        return String::new();
    }
    if value.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_string()
    }
}
