use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    pub name: &'static str,
    pub version: &'static str,
    pub core_version: &'static str,
}

#[tauri::command]
pub fn app_info() -> AppInfo {
    AppInfo {
        name: "GPhotos Takeout Organizer",
        version: env!("CARGO_PKG_VERSION"),
        core_version: gphotos_core::crate_version(),
    }
}

pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![app_info])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_info_exposes_core_version() {
        let info = app_info();
        assert_eq!(info.name, "GPhotos Takeout Organizer");
        assert_eq!(info.core_version, gphotos_core::crate_version());
    }
}
