pub mod collect;
pub mod lines;
pub mod routes;
pub mod save;
pub mod sii;
pub mod tours;

use lines::Segments;
use tours::Tours;
use serde::Deserialize;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::SystemTime;

/// Commands shared by the Tauri app and the dev server. The save is read again on every command,
/// the game may have rewritten it in the meantime.
#[derive(Default)]
pub struct Planner {
    db: Mutex<Option<(PathBuf, SystemTime, Db)>>,
}

/// The line database, read as line segments and as tours.
struct Db {
    lines: Segments,
    tours: Tours,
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
struct ToursArgs {
    db: PathBuf,
    city: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SaveCityArgs {
    save: PathBuf,
    city: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RouteArgs {
    db: PathBuf,
    tight_schedule: u8,
    cities: Vec<String>,
    #[serde(flatten)]
    offer: OfferArgs,
}

/// A line the game offers in the save (its slot): its segments go before the database.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct OfferArgs {
    save: Option<PathBuf>,
    slot: Option<String>,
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

/// A line or a tour to write. With `slot` (an offer of the game in the save) it replaces that offer and takes its segments.
#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
enum Item {
    #[serde(rename_all = "camelCase")]
    Line { cities: Vec<String>, slot: Option<String>, departure: u32, ranks: save::Ranks },
    #[serde(rename_all = "camelCase")]
    Tour { city: String, viewpoint: String, slot: Option<String>, departure: u32, ranks: save::Ranks },
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct WriteArgs {
    save: PathBuf,
    db: PathBuf,
    items: Vec<Item>,
    name: String,
}

fn offer_segments(save: &save::Save, slot: &str, cities: &[String], tight_schedule: u8) -> Result<Vec<lines::Segment>, String> {
    let city = cities.first().ok_or("Prázdná trasa.")?;
    let offer = save.lines(city).into_iter().find(|l| l.slot == slot).ok_or_else(|| format!("Linka {slot} už v savu není."))?;
    // The offer's times hold only for its own tight schedule level.
    Ok(if offer.ranks.tight_schedule == tight_schedule { offer.segments } else { Vec::new() })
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
                Ok(json!({ "gameTime": s.game_time, "cities": s.cities(), "tourCities": s.tour_cities() }))
            }
            "segments_from" => {
                let a: SegmentsArgs = args(value)?;
                self.with_db(&a.db, |db| Ok(json!(db.lines.from(a.tight_schedule, &a.city))))
            }
            "db_cities" => {
                let a: DbArgs = args(value)?;
                self.with_db(&a.db, |db| Ok(json!(db.lines.cities(a.tight_schedule))))
            }
            "route" => {
                let a: RouteArgs = args(value)?;
                let known = match (&a.offer.save, &a.offer.slot) {
                    (Some(save), Some(slot)) => offer_segments(&save::open(save)?, slot, &a.cities, a.tight_schedule)?,
                    _ => Vec::new(),
                };
                self.with_db(&a.db, |db| Ok(json!(db.lines.route_with(a.tight_schedule, &a.cities, &known)?)))
            }
            "find_route" => {
                let a: FindArgs = args(value)?;
                self.with_db(&a.db, |db| {
                    db.lines.fastest(a.tight_schedule, &a.from, &a.to)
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
            "write" => {
                let a: WriteArgs = args(value)?;
                let save = save::open(&a.save)?;
                let offers = a.items.iter().map(|item| self.new_offer(&save, &a.db, item)).collect::<Result<Vec<_>, _>>()?;
                let written = save::write_new(&a.save, &save.with_offers(&offers)?, &a.name)?;
                Ok(json!({ "folder": written.file_name().map(|n| n.to_string_lossy().into_owned()) }))
            }
            "save_lines" => {
                let a: SaveCityArgs = args(value)?;
                Ok(json!(save::open(&a.save)?.lines(&a.city)))
            }
            "save_tours" => {
                let a: SaveCityArgs = args(value)?;
                Ok(json!(save::open(&a.save)?.tours(&a.city)))
            }
            "tours_from" => {
                let a: ToursArgs = args(value)?;
                self.with_db(&a.db, |db| Ok(json!(db.tours.from(&a.city))))
            }
            _ => Err(format!("Neznámý příkaz {cmd}.")),
        }
    }

    fn new_offer(&self, save: &save::Save, db: &Path, item: &Item) -> Result<save::NewOffer, String> {
        Ok(match item {
            Item::Line { cities, slot, departure, ranks } => {
                let known = match slot {
                    Some(slot) => offer_segments(save, slot, cities, ranks.tight_schedule)?,
                    None => Vec::new(),
                };
                let route = self.with_db(db, |db| db.lines.route_with(ranks.tight_schedule, cities, &known))?;
                save::NewOffer { kind: save::Kind::Regular, route, departure: *departure, ranks: *ranks, slot: slot.clone() }
            }
            Item::Tour { city, viewpoint, slot, departure, ranks } => {
                let route = match slot {
                    Some(slot) => save
                        .tours(city)
                        .into_iter()
                        .find(|t| &t.slot == slot && &t.viewpoint == viewpoint)
                        .map(|t| t.segments)
                        .ok_or_else(|| format!("Zájezd k památce {viewpoint} už v savu není."))?,
                    None => self.with_db(db, |db| db.tours.trip(city, viewpoint))?,
                };
                // The game never gives a tour a tight schedule, its times are only known without it.
                let ranks = save::Ranks { tight_schedule: 0, ..*ranks };
                save::NewOffer { kind: save::Kind::Tourist, route, departure: *departure, ranks, slot: slot.clone() }
            }
        })
    }

    fn with_db<T>(&self, path: &Path, f: impl FnOnce(&Db) -> Result<T, String>) -> Result<T, String> {
        let modified = std::fs::metadata(path)
            .and_then(|m| m.modified())
            .map_err(|e| format!("Databázi linek {} nejde přečíst: {e}", path.display()))?;
        let mut cached = self.db.lock().unwrap();
        if cached.as_ref().is_none_or(|(p, t, _)| p != path || *t != modified) {
            let text = std::fs::read_to_string(path).map_err(|e| format!("Databázi linek {} nejde přečíst: {e}", path.display()))?;
            *cached = Some((path.to_path_buf(), modified, Db { lines: Segments::parse(&text)?, tours: Tours::parse(&text)? }));
        }
        f(&cached.as_ref().unwrap().2)
    }
}
