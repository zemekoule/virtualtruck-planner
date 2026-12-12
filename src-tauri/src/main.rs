#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use planner_core::Planner;
use tauri::menu::{Menu, MenuItem, MenuItemKind, PredefinedMenuItem};
use tauri::Emitter;

#[tauri::command]
async fn call(planner: tauri::State<'_, Planner>, cmd: String, args: serde_json::Value) -> Result<serde_json::Value, String> {
    planner.call(&cmd, args)
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_window_state::Builder::default().build())
        .menu(|app| {
            let menu = Menu::default(app)?;
            if let Some(MenuItemKind::Submenu(app_menu)) = menu.items()?.into_iter().next() {
                let settings = MenuItem::with_id(app, "settings", "Nastavení…", true, Some("CmdOrCtrl+,"))?;
                // After "About" and its separator, where macOS apps keep Settings.
                app_menu.insert_items(&[&settings, &PredefinedMenuItem::separator(app)?], 2)?;
            }
            Ok(menu)
        })
        .on_menu_event(|app, event| {
            if event.id() == "settings" {
                let _ = app.emit("open-settings", ());
            }
        })
        .manage(Planner::default())
        .invoke_handler(tauri::generate_handler![call])
        .run(tauri::generate_context!())
        .expect("error while running the app");
}
