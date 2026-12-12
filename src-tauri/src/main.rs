#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use planner_core::Planner;
use tauri::menu::{Menu, MenuItem, MenuItemKind, PredefinedMenuItem};
use tauri::{AppHandle, Emitter};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};
use tauri_plugin_updater::UpdaterExt;

#[tauri::command]
async fn call(planner: tauri::State<'_, Planner>, cmd: String, args: serde_json::Value) -> Result<serde_json::Value, String> {
    planner.call(&cmd, args)
}

async fn check_for_update(app: AppHandle, manual: bool) {
    if let Err(e) = update(&app, manual).await {
        if manual {
            app.dialog()
                .message(format!("Kontrola aktualizací selhala: {e}"))
                .title("Aktualizace")
                .kind(MessageDialogKind::Error)
                .blocking_show();
        } else {
            eprintln!("update check failed: {e}");
        }
    }
}

async fn update(app: &AppHandle, manual: bool) -> tauri_plugin_updater::Result<()> {
    let Some(update) = app.updater()?.check().await? else {
        if manual {
            app.dialog().message("Máš nejnovější verzi.").title("Aktualizace").blocking_show();
        }
        return Ok(());
    };
    let install = app
        .dialog()
        .message(format!("Je k dispozici verze {}. Nainstalovat a restartovat?", update.version))
        .title("Aktualizace")
        .buttons(MessageDialogButtons::OkCancelCustom("Nainstalovat".into(), "Teď ne".into()))
        .blocking_show();
    if install {
        update.download_and_install(|_, _| {}, || {}).await?;
        app.restart();
    }
    Ok(())
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_window_state::Builder::default().build())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .menu(|app| {
            let menu = Menu::default(app)?;
            if let Some(MenuItemKind::Submenu(app_menu)) = menu.items()?.into_iter().next() {
                let settings = MenuItem::with_id(app, "settings", "Nastavení…", true, Some("CmdOrCtrl+,"))?;
                let updates = MenuItem::with_id(app, "updates", "Zkontrolovat aktualizace…", true, None::<&str>)?;
                // After "About" and its separator, where macOS apps keep Settings.
                app_menu.insert_items(&[&settings, &updates, &PredefinedMenuItem::separator(app)?], 2)?;
            }
            Ok(menu)
        })
        .on_menu_event(|app, event| match event.id().as_ref() {
            "settings" => {
                let _ = app.emit("open-settings", ());
            }
            "updates" => {
                tauri::async_runtime::spawn(check_for_update(app.clone(), true));
            }
            _ => {}
        })
        .setup(|app| {
            tauri::async_runtime::spawn(check_for_update(app.handle().clone(), false));
            Ok(())
        })
        .manage(Planner::default())
        .invoke_handler(tauri::generate_handler![call])
        .run(tauri::generate_context!())
        .expect("error while running the app");
}
