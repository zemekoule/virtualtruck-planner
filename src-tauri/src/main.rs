#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::sync::atomic::{AtomicBool, Ordering};

use planner_core::Planner;
use tauri::menu::{Menu, MenuItem, MenuItemKind, PredefinedMenuItem};
use tauri::{AppHandle, Emitter};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};
use tauri_plugin_updater::UpdaterExt;

#[tauri::command]
async fn call(planner: tauri::State<'_, Planner>, cmd: String, args: serde_json::Value) -> Result<serde_json::Value, String> {
    planner.call(&cmd, args)
}

static UPDATE_RUNNING: AtomicBool = AtomicBool::new(false);

async fn check_for_update(app: AppHandle, manual: bool) {
    if UPDATE_RUNNING.swap(true, Ordering::SeqCst) {
        if manual {
            app.dialog().message("Kontrola aktualizací už probíhá.").title("Aktualizace").blocking_show();
        }
        return;
    }
    run_update(&app, manual).await;
    UPDATE_RUNNING.store(false, Ordering::SeqCst);
}

async fn run_update(app: &AppHandle, manual: bool) {
    let found = match app.updater() {
        Ok(updater) => updater.check().await,
        Err(e) => Err(e),
    };
    let update = match found {
        Ok(Some(update)) => update,
        Ok(None) => {
            if manual {
                app.dialog().message("Máš nejnovější verzi.").title("Aktualizace").blocking_show();
            }
            return;
        }
        Err(e) if manual => return show_error(app, format!("Kontrola aktualizací selhala: {e}")),
        Err(e) => return eprintln!("update check failed: {e}"),
    };
    let install = app
        .dialog()
        .message(format!("Je k dispozici verze {}. Nainstalovat a restartovat?", update.version))
        .title("Aktualizace")
        .buttons(MessageDialogButtons::OkCancelCustom("Nainstalovat".into(), "Teď ne".into()))
        .blocking_show();
    if !install {
        return;
    }
    match update.download_and_install(|_, _| {}, || {}).await {
        Ok(()) => app.restart(),
        Err(e) => show_error(app, format!("Instalace aktualizace selhala: {e}")),
    }
}

fn show_error(app: &AppHandle, message: String) {
    app.dialog().message(message).title("Aktualizace").kind(MessageDialogKind::Error).blocking_show();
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
