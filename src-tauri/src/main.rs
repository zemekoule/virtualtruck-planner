#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use planner_core::Planner;

#[tauri::command]
async fn call(planner: tauri::State<'_, Planner>, cmd: String, args: serde_json::Value) -> Result<serde_json::Value, String> {
    planner.call(&cmd, args)
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_window_state::Builder::default().build())
        .manage(Planner::default())
        .invoke_handler(tauri::generate_handler![call])
        .run(tauri::generate_context!())
        .expect("error while running the app");
}
