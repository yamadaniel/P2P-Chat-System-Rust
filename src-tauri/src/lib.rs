mod p2p;
mod api;
mod settings;
mod history;

use tauri::{
    Manager, WindowEvent, menu::{Menu, MenuItem}, tray::TrayIconBuilder,
};

// 新しい版があれば入れ替えて再起動する
async fn update(app: tauri::AppHandle) -> tauri_plugin_updater::Result<()> {
    use tauri_plugin_updater::UpdaterExt;

    if let Some(update) = app.updater()?.check().await? {
        update.download_and_install(|_, _| {}, || {}).await?;
        app.restart()
    }
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            None,
        ))
        .setup(|app| {
            let handle = app.handle().clone();

            // 配布版だけ、起動時に更新を確認する（開発中は確認しない
            if !cfg!(debug_assertions) {
                let updater = app.handle().clone();
                tauri::async_runtime::spawn(async move {
                    if let Err(e) = update(updater).await {
                        eprintln!("更新の確認に失敗: {e}");
                    }
                });
            }


            let p2p = tauri::async_runtime::block_on(p2p::start(handle))?;
            app.manage(p2p);
            let dir = app.path().data_dir()?.join("lynq");
            let file_name = match std::env::var("LYNQ_PROFILE") {
                Ok(name) if !name.is_empty() => format!("session-{}.json", name),
                _ => "session.json".to_string(),
            };
            app.manage(api::ApiState::new(dir.join(file_name)));
            app.manage(settings::SettingsState::new(dir.join("settings.json")));
            tauri::async_runtime::spawn(api::heartbeat_loop(app.handle().clone()));
            // トレイアイコンと右クリックメニュー
            let show = MenuItem::with_id(app, "show", "開く", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "終了", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show, &quit])?;
            TrayIconBuilder::new()
                .icon(app.default_window_icon().unwrap().clone())
                .menu(&menu)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "show" => {
                        if let Some(window) = app.get_webview_window("main") {
                            let _ = window.show();
                            let _ = window.set_focus();
                        }
                    }
                    "quit" => app.exit(0),
                    _ => {}
                })
                .build(app)?;
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                // 【常駐】がオンのときだけ、終了せずに隠す
                let resident = window
                    .state::<settings::SettingsState>()
                    .current
                    .lock()
                    .unwrap()
                    .resident;
                if resident {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            api::current_user,
            p2p::my_id,
            p2p::send_message,
            api::login,
            api::register,
            api::get_user,
            api::resolve_peers,
            api::logout,
            settings::get_settings,
            settings::save_settings,
            history::save_sent,
            history::load_history,
            history::list_peers,
            history::peer_endpoints,

        ])

        .build(tauri::generate_context!())
        .expect("error while running tauri application")
        .run(|_app, _event| {
            // Mac: Dockのアイコンを押したらウィンドウを戻す
            #[cfg(target_os = "macos")]
            if let tauri::RunEvent::Reopen { .. } = _event {
                if let Some(window) = _app.get_webview_window("main") {
                    let _ = window.show();
                    let _ = window.set_focus();
                }
            }
        });
}