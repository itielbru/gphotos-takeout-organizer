use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use gphotos_core::{
    default_fallback_time_zone, default_log_path, expand_input_paths, locate_exiftool,
    validate_auxiliary_path, validate_options, write_report_csv, write_report_json,
    ProcessingOptions, ProcessingPipeline, ProcessingProgress, ProcessingReport,
};
use serde::Serialize;
use tauri::{AppHandle, Emitter, State};
use tauri_plugin_opener::OpenerExt;

#[derive(Default)]
struct RunState {
    active_cancel: Mutex<Option<Arc<AtomicBool>>>,
    last_report: Mutex<Option<ProcessingReport>>,
    last_output: Mutex<Option<String>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    pub name: &'static str,
    pub version: &'static str,
    pub core_version: &'static str,
    pub default_time_zone: Option<String>,
    pub default_cpu_parallelism: usize,
    pub metadata_engine_ready: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SelectedZipDto {
    pub path: String,
    pub size_bytes: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExpandedInputsDto {
    pub zips: Vec<SelectedZipDto>,
    pub rejected_count: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ProgressPayload {
    phase: &'static str,
    total: usize,
    processed: usize,
    current_file: Option<String>,
    errors: usize,
    elapsed_seconds: f64,
    items_per_second: f64,
    eta_seconds: Option<f64>,
}

impl From<&ProcessingProgress> for ProgressPayload {
    fn from(p: &ProcessingProgress) -> Self {
        Self {
            phase: p.phase,
            total: p.total,
            processed: p.processed,
            current_file: p.current_file.clone(),
            errors: p.errors,
            elapsed_seconds: p.elapsed_seconds,
            items_per_second: p.items_per_second(),
            eta_seconds: p.eta_seconds(),
        }
    }
}

fn expand_inputs_impl(paths: &[String]) -> ExpandedInputsDto {
    let expanded = expand_input_paths(paths);
    let zips = expanded
        .zips
        .into_iter()
        .map(|p| {
            let size_bytes = fs::metadata(&p).ok().map(|m| m.len());
            SelectedZipDto {
                path: p.to_string_lossy().into_owned(),
                size_bytes,
            }
        })
        .collect();
    ExpandedInputsDto {
        zips,
        rejected_count: expanded.rejected.len(),
    }
}

fn export_report_impl(
    report: &ProcessingReport,
    path: &str,
    format: &str,
    input_zips: &[String],
) -> Result<(), String> {
    let dest = Path::new(path);
    validate_auxiliary_path(input_zips, dest).map_err(|e| e.to_string())?;
    match format.to_ascii_lowercase().as_str() {
        "csv" => write_report_csv(report, dest).map_err(|e| e.to_string()),
        "json" => write_report_json(report, dest).map_err(|e| e.to_string()),
        other => Err(format!("unsupported report format: {other}")),
    }
}

#[tauri::command]
fn app_info() -> AppInfo {
    AppInfo {
        name: "GPhotos Takeout Organizer",
        version: env!("CARGO_PKG_VERSION"),
        core_version: gphotos_core::crate_version(),
        default_time_zone: default_fallback_time_zone(),
        default_cpu_parallelism: std::thread::available_parallelism()
            .map(std::num::NonZeroUsize::get)
            .unwrap_or(4),
        metadata_engine_ready: locate_exiftool().is_some(),
    }
}

#[tauri::command]
fn expand_inputs(paths: Vec<String>) -> ExpandedInputsDto {
    expand_inputs_impl(&paths)
}

#[tauri::command]
async fn start_processing(
    app: AppHandle,
    state: State<'_, RunState>,
    mut options: ProcessingOptions,
) -> Result<ProcessingReport, String> {
    if options.write_metadata && options.exiftool_path.is_none() {
        options.exiftool_path = locate_exiftool().map(|p| p.to_string_lossy().into_owned());
    }
    if options.log_path.is_none() {
        options.log_path = default_log_path().map(|p| p.to_string_lossy().into_owned());
    }
    validate_options(&options).map_err(|e| e.to_string())?;

    let cancel = Arc::new(AtomicBool::new(false));
    {
        let mut active = state
            .active_cancel
            .lock()
            .map_err(|_| "internal state lock error".to_string())?;
        if active.is_some() {
            return Err("a processing run is already in progress".to_string());
        }
        *active = Some(Arc::clone(&cancel));
    }

    let output_directory = options.output_directory.clone();
    let cancel_for_task = Arc::clone(&cancel);
    let app_for_task = app.clone();
    let join_result = tauri::async_runtime::spawn_blocking(move || {
        let last_emit: Mutex<Option<(Instant, &'static str)>> = Mutex::new(None);
        let on_progress = |p: &ProcessingProgress| {
            let should_emit = match last_emit.lock() {
                Ok(mut guard) => {
                    let now = Instant::now();
                    let due = match *guard {
                        None => true,
                        Some((prev_time, prev_phase)) => {
                            prev_phase != p.phase
                                || p.processed == 0
                                || p.processed >= p.total
                                || now.duration_since(prev_time) >= Duration::from_millis(60)
                        }
                    };
                    if due {
                        *guard = Some((now, p.phase));
                    }
                    due
                }
                Err(_) => true,
            };
            if should_emit {
                let _ = app_for_task.emit("processing-progress", ProgressPayload::from(p));
            }
        };

        ProcessingPipeline::run(&options, Some(cancel_for_task.as_ref()), Some(&on_progress))
            .map_err(|e| match options.log_path.as_deref() {
                Some(log) => format!("{e} (log: {log})"),
                None => e.to_string(),
            })
    })
    .await;

    if let Ok(mut active) = state.active_cancel.lock() {
        *active = None;
    }

    let run_result = join_result.map_err(|e| format!("background worker failed: {e}"))?;

    if let Ok(ref report) = run_result {
        if let Ok(mut last) = state.last_report.lock() {
            *last = Some(report.clone());
        }
        if let Ok(mut last) = state.last_output.lock() {
            *last = Some(output_directory);
        }
    }

    run_result
}

#[tauri::command]
fn cancel_processing(state: State<'_, RunState>) -> bool {
    if let Ok(active) = state.active_cancel.lock() {
        if let Some(flag) = active.as_ref() {
            flag.store(true, Ordering::Relaxed);
            return true;
        }
    }
    false
}

/// Opens the destination of the last run. The webview cannot name a path itself.
#[tauri::command]
fn open_output_folder(app: AppHandle, state: State<'_, RunState>) -> Result<(), String> {
    let dir = state
        .last_output
        .lock()
        .map_err(|_| "internal state lock error".to_string())?
        .clone()
        .ok_or_else(|| "no completed run yet".to_string())?;
    if !Path::new(&dir).is_dir() {
        return Err(format!("folder not found: {dir}"));
    }
    app.opener()
        .open_path(dir, None::<&str>)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn export_report(
    state: State<'_, RunState>,
    path: String,
    format: String,
    input_zips: Vec<String>,
) -> Result<(), String> {
    let report = {
        let guard = state
            .last_report
            .lock()
            .map_err(|_| "internal state lock error".to_string())?;
        guard
            .clone()
            .ok_or_else(|| "no completed report available to export".to_string())?
    };
    export_report_impl(&report, &path, &format, &input_zips)
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .manage(RunState::default())
        .invoke_handler(tauri::generate_handler![
            app_info,
            expand_inputs,
            start_processing,
            cancel_processing,
            open_output_folder,
            export_report
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_info_exposes_core_version_and_defaults() {
        let info = app_info();
        assert_eq!(info.name, "GPhotos Takeout Organizer");
        assert_eq!(info.core_version, gphotos_core::crate_version());
        assert!(info.default_cpu_parallelism >= 1);
    }

    #[test]
    fn expand_inputs_counts_rejected_paths() {
        let res = expand_inputs_impl(&["not-a-zip.txt".to_string()]);
        assert!(res.zips.is_empty());
        assert_eq!(res.rejected_count, 1);
    }

    #[test]
    fn export_report_rejects_unknown_format() {
        let report = ProcessingReport::default();
        let err = export_report_impl(&report, "out.xml", "xml", &[]).unwrap_err();
        assert!(err.contains("unsupported report format"));
    }

    #[test]
    fn progress_payload_computes_rate() {
        let progress = ProcessingProgress {
            phase: "Processing",
            total: 100,
            processed: 50,
            current_file: Some("photo.jpg".to_string()),
            errors: 0,
            elapsed_seconds: 2.0,
        };
        let payload = ProgressPayload::from(&progress);
        assert_eq!(payload.phase, "Processing");
        assert_eq!(payload.processed, 50);
        assert!((payload.items_per_second - 25.0).abs() < 0.01);
        assert!(payload.eta_seconds.is_some());
    }
}
