use serde::{Deserialize, Serialize};
use std::{path::PathBuf, sync::Mutex};
use tauri_plugin_autostart::ManagerExt;

// 設定の中身。項目を増やすときはここに足す
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub resident: bool,
    pub autostart: bool,
}

pub struct SettingsState {
    pub current: Mutex<Settings>,
    path: PathBuf,
}

impl SettingsState {
    pub fn new(path: PathBuf) -> Self {
        //　保存済みの設定を読む。なければ初期値（常駐しない）
        let current = std::fs::read_to_string(&path)
            .ok()
            .and_then(|s| serde_json::from_str::<Settings>(&s).ok())
            .unwrap_or_default();

        Self { current: Mutex::new(current), path }
    }
}

// 今の設定を画面に渡す
#[tauri::command]
pub fn get_settings(state: tauri::State<'_, SettingsState>) -> Settings {
    state.current.lock().unwrap().clone()
}
// 画面から受け取った設定をファイルとメモリの両方に反映する
#[tauri::command]
pub fn save_settings(
    app: tauri::AppHandle,
    state: tauri::State<'_, SettingsState>,
    settings: Settings,
) -> Result<(), String> {
    // 今の状態と違うときだけ、OSの自動切り替えを切り替える
    let autolaunch = app.autolaunch();
    let enabled = autolaunch.is_enabled().map_err(|e| e.to_string())?;
    if settings.autostart && !enabled {
        autolaunch.enable().map_err(|e| e.to_string())?;
    } else if !settings.autostart && enabled {
        autolaunch.disable().map_err(|e| e.to_string())?;
    }

    let json = serde_json::to_string(&settings).map_err(|e| e.to_string())?;
    std::fs::write(&state.path, json).map_err(|e| e.to_string())?;
    *state.current.lock().unwrap() = settings;
    Ok(())
}