mod p2p;
mod api;

use tauri::Manager;

#[tauri::command]
fn greet(name: &str) -> String {
    format!("Hello, {}! You've been greeted from Rust!", name)
}


#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let handle = app.handle().clone();
            let p2p = tauri::async_runtime::block_on(p2p::start(handle))?;
            app.manage(p2p);
            let dir = app.path().data_dir()?.join("lynq");
            let file_name = match std::env::var("LYNQ_PROFILE") {
                Ok(name) if !name.is_empty() => format!("session-{}.json", name),
                _ => "session.json".to_string(),
            };
            app.manage(api::ApiState::new(dir.join(file_name)));
            tauri::async_runtime::spawn(api::heartbeat_loop(app.handle().clone()));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            greet,
            api::current_user,
            p2p::my_id,
            p2p::send_message,
            api::login,
            api::register,
            api::get_user,
            api::logout

        ])

        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
