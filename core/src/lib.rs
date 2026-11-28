pub mod collect;
pub mod lines;
pub mod routes;
pub mod save;
pub mod sii;

use lines::Segments;
use serde::Deserialize;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::SystemTime;

/// Commands shared by the Tauri app and the dev server. The save is read again on every command,
/// the game may have rewritten it in the meantime.
#[derive(Default)]
pub struct Planner {
    db: Mutex<Option<(PathBuf, SystemTime, Segments)>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SaveArgs {
    save: PathBuf,
}

/// `save` is any save of the profile; every save next to it is read.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct UpdateArgs {
    save: PathBuf,
    db: PathBuf,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SegmentsArgs {
    db: PathBuf,
    city: String,
    tight_schedule: u8,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RouteArgs {
    db: PathBuf,
    tight_schedule: u8,
    cities: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct FindArgs {
    db: PathBuf,
    tight_schedule: u8,
    from: String,
    to: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct DbArgs {
    db: PathBuf,
    tight_schedule: u8,
}

fn routes_path() -> Result<PathBuf, String> {
    routes::default_path().ok_or_else(|| "Není kam ukládat trasy.".to_string())
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct WriteArgs {
    save: PathBuf,
    db: PathBuf,
    cities: Vec<String>,
    departure: u32,
    ranks: save::Ranks,
    name: String,
}

fn args<T: for<'de> Deserialize<'de>>(value: Value) -> Result<T, String> {
    serde_json::from_value(value).map_err(|e| format!("Neplatné parametry: {e}"))
}

pub fn default_paths() -> Value {
    let ets2 = std::env::var("PLANNER_ETS2_DIR").map(PathBuf::from).ok().or_else(|| {
        if cfg!(target_os = "macos") {
            dirs::data_dir()
        } else {
            dirs::document_dir()
        }
        .map(|d| d.join("Euro Truck Simulator 2"))
    });
    json!({ "ets2Dir": ets2, "db": std::env::var("PLANNER_DB").ok() })
}

impl Planner {
    pub fn call(&self, cmd: &str, value: Value) -> Result<Value, String> {
        match cmd {
            "default_paths" => Ok(default_paths()),
            "list_saves" => {
                let dir: PathBuf = args::<Value>(value)?["ets2Dir"].as_str().ok_or("Chybí ets2Dir.")?.into();
                Ok(json!(save::list(&dir)))
            }
            "open_save" => {
                let a: SaveArgs = args(value)?;
                let s = save::open(&a.save)?;
                Ok(json!({ "gameTime": s.game_time, "cities": s.cities() }))
            }
            "segments_from" => {
                let a: SegmentsArgs = args(value)?;
                self.with_db(&a.db, |db| Ok(json!(db.from(a.tight_schedule, &a.city))))
            }
            "db_cities" => {
                let a: DbArgs = args(value)?;
                self.with_db(&a.db, |db| Ok(json!(db.cities(a.tight_schedule))))
            }
            "route" => {
                let a: RouteArgs = args(value)?;
                self.with_db(&a.db, |db| Ok(json!(db.route(a.tight_schedule, &a.cities)?)))
            }
            "find_route" => {
                let a: FindArgs = args(value)?;
                self.with_db(&a.db, |db| {
                    db.fastest(a.tight_schedule, &a.from, &a.to)
                        .map(|r| json!(r))
                        .ok_or_else(|| format!("Z {} do {} nevede v databázi žádná trasa.", a.from, a.to))
                })
            }
            "update_db" => {
                let a: UpdateArgs = args(value)?;
                let saves_dir = a.save.parent().ok_or("Neplatná složka savu.")?;
                let saves: Vec<PathBuf> = std::fs::read_dir(saves_dir)
                    .map_err(|e| format!("{} nejde přečíst: {e}", saves_dir.display()))?
                    .flatten()
                    .map(|e| e.path())
                    .collect();
                Ok(json!(collect::collect(&a.db, &saves)?))
            }
            "list_routes" => Ok(json!(routes::list(&routes_path()?)?)),
            "save_route" => {
                routes::save(&routes_path()?, args(value)?)?;
                Ok(Value::Null)
            }
            "delete_route" => {
                let name = args::<Value>(value)?["name"].as_str().ok_or("Chybí name.")?.to_string();
                routes::delete(&routes_path()?, &name)?;
                Ok(Value::Null)
            }
            "write_line" => {
                let a: WriteArgs = args(value)?;
                let route = self.with_db(&a.db, |db| db.route(a.ranks.tight_schedule, &a.cities))?;
                let text = save::open(&a.save)?.with_line(&route, a.departure, a.ranks)?;
                let written = save::write_new(&a.save, &text, &a.name)?;
                Ok(json!({ "folder": written.file_name().map(|n| n.to_string_lossy().into_owned()) }))
            }
            _ => Err(format!("Neznámý příkaz {cmd}.")),
        }
    }

    fn with_db<T>(&self, path: &Path, f: impl FnOnce(&Segments) -> Result<T, String>) -> Result<T, String> {
        let modified = std::fs::metadata(path)
            .and_then(|m| m.modified())
            .map_err(|e| format!("Databázi linek {} nejde přečíst: {e}", path.display()))?;
        let mut cached = self.db.lock().unwrap();
        if cached.as_ref().is_none_or(|(p, t, _)| p != path || *t != modified) {
            *cached = Some((path.to_path_buf(), modified, Segments::load(path)?));
        }
        f(&cached.as_ref().unwrap().2)
    }
}
