// LifeThrift desktop. The window talks to Rust through one IPC call, `api(method, args)`.
// Rust owns the vault; the web UI never sees keys and never does money math.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod api;
mod ask_origin;
mod backup;
mod email;
mod keys;
mod phone;
mod session;
mod worker;

use std::sync::Mutex;

pub struct AppState {
    pub session: Mutex<Option<session::Session>>,
    pub data_dir: Mutex<Option<std::path::PathBuf>>,
    pub pacer: Mutex<lt_quotes::Pacer>,
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        // Ask (MindBot) runs on its own origin: it can't reach the app's API, only the four calls the Ask page passes it.
        .register_uri_scheme_protocol("ask", ask_origin::serve)
        .manage(AppState { session: Mutex::new(None), data_dir: Mutex::new(None), pacer: Mutex::new(lt_quotes::Pacer::default()) })
        .setup(|app| {
            use tauri::Manager;
            let dir = app.path().app_local_data_dir()?;
            std::fs::create_dir_all(&dir)?;
            *app.state::<AppState>().data_dir.lock().unwrap_or_else(|e| e.into_inner()) = Some(dir);
            session::start_quote_loop(app.handle().clone());
            session::start_folder_watch(app.handle().clone());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![api::api])
        .run(tauri::generate_context!())
        .expect("LifeThrift failed to start");
}
