mod archive;
pub mod collect;
pub mod distances;
pub mod freight;
mod gdeflate;
mod icons;
pub mod lines;
pub mod routes;
pub mod save;
pub mod sii;
pub mod tours;

use distances::Distances;
use freight::{FreightSave, Game};
use lines::Segments;
use tours::Tours;
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

/// Commands shared by the Tauri app and the dev server. The save is read again on every command,
/// the game may have rewritten it in the meantime.
#[derive(Default)]
pub struct Planner {
    db: Mutex<Option<(PathBuf, SystemTime, Db)>>,
    /// Choosing a job takes several commands over one save, it is read again only after it changes.
    freight: Mutex<Option<(Game, PathBuf, [SystemTime; 2], Arc<FreightSave>)>>,
    /// Held while a distance database is read, changed and stored.
    distances: Mutex<()>,
    /// Pictures of cargo by the game and its folder, reading them takes a while.
    icons: Mutex<Option<(Game, PathBuf, BTreeMap<String, String>)>>,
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

#[derive(Deserialize)]
struct FreightSaveArgs {
    game: Game,
    save: PathBuf,
}

#[derive(Deserialize)]
struct FreightArgs {
    game: Game,
    save: PathBuf,
    #[serde(default)]
    source: String,
    #[serde(default)]
    cargo: String,
    #[serde(default)]
    target: String,
    #[serde(flatten)]
    skip: freight::Skip,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct IconsArgs {
    game: Game,
    game_dir: PathBuf,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct FreightWriteArgs {
    game: Game,
    save: PathBuf,
    /// The save the player planned with.
    saved_at: u64,
    game_time: u64,
    jobs: Vec<freight::NewJob>,
    name: String,
}

/// An empty id is a choice the player has not made yet.
fn chosen(id: &str) -> Option<&str> {
    Some(id).filter(|id| !id.is_empty())
}

fn distances_path(game: Game) -> Result<PathBuf, String> {
    distances::default_path(game).ok_or_else(|| "Není kam ukládat vzdálenosti.".to_string())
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

fn game_dir(variable: &str, folder: &str) -> Option<PathBuf> {
    std::env::var(variable).map(PathBuf::from).ok().or_else(|| {
        if cfg!(target_os = "macos") {
            dirs::data_dir()
        } else {
            dirs::document_dir()
        }
        .map(|d| d.join(folder))
    })
}

fn install_dir(variable: &str, game: Game) -> Option<PathBuf> {
    std::env::var(variable).map(PathBuf::from).ok().or_else(|| icons::find_game(&dirs::data_dir()?.join("Steam"), game))
}

pub fn default_paths() -> Value {
    json!({
        "ets2Dir": game_dir("PLANNER_ETS2_DIR", "Euro Truck Simulator 2"),
        "atsDir": game_dir("PLANNER_ATS_DIR", "American Truck Simulator"),
        "ets2GameDir": install_dir("PLANNER_ETS2_GAME_DIR", Game::Eut2),
        "atsGameDir": install_dir("PLANNER_ATS_GAME_DIR", Game::Ats),
        "db": std::env::var("PLANNER_DB").ok(),
    })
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
            "freight_open" => {
                let a: FreightSaveArgs = args(value)?;
                let save = self.freight_save(a.game, &a.save)?;
                let (_, known) = self.learn(a.game, &[(save.saved_at, save.offers())])?;
                Ok(json!({ "gameTime": save.game_time, "savedAt": save.saved_at, "distances": known }))
            }
            "freight_sources" => {
                let a: FreightArgs = args(value)?;
                let distances = Distances::load(&distances_path(a.game)?)?;
                Ok(json!(self.freight_save(a.game, &a.save)?.sources(freight::data(a.game), freight::roads(a.game), &distances, a.skip)))
            }
            "freight_cargo" => {
                let a: FreightArgs = args(value)?;
                let distances = Distances::load(&distances_path(a.game)?)?;
                Ok(json!(self.freight_save(a.game, &a.save)?.cargo_from(freight::data(a.game), freight::roads(a.game), &distances, &a.source, chosen(&a.target), a.skip)))
            }
            "freight_targets" => {
                let a: FreightArgs = args(value)?;
                let distances = Distances::load(&distances_path(a.game)?)?;
                Ok(json!(self.freight_save(a.game, &a.save)?.targets(freight::data(a.game), freight::roads(a.game), &distances, &a.source, chosen(&a.cargo), a.skip)))
            }
            "freight_trailers" => {
                let a: FreightArgs = args(value)?;
                Ok(json!(self.freight_save(a.game, &a.save)?.loads(freight::data(a.game), &a.source, &a.target, &a.cargo)))
            }
            "freight_write" => {
                let a: FreightWriteArgs = args(value)?;
                self.freight_write(&a)
            }
            "freight_learn" => {
                let a: FreightSaveArgs = args(value)?;
                self.freight_learn(a.game, &a.save)
            }
            "cargo_icons" => {
                let a: IconsArgs = args(value)?;
                Ok(json!(self.cargo_icons(a.game, a.game_dir)))
            }
            _ => Err(format!("Neznámý příkaz {cmd}.")),
        }
    }

    fn cargo_icons(&self, game: Game, dir: PathBuf) -> BTreeMap<String, String> {
        let mut cached = self.icons.lock().unwrap();
        if let Some((_, _, icons)) = cached.as_ref().filter(|(g, d, icons)| *g == game && *d == dir && !icons.is_empty()) {
            return icons.clone();
        }
        let icons = icons::read(&dir, freight::cargo_ids(game));
        *cached = Some((game, dir, icons.clone()));
        icons
    }

    fn freight_save(&self, game: Game, dir: &Path) -> Result<Arc<FreightSave>, String> {
        let modified = |file: &str| {
            let path = dir.join(file);
            std::fs::metadata(&path).and_then(|m| m.modified()).map_err(|e| format!("{} nejde přečíst: {e}", path.display()))
        };
        let modified = [modified("game.sii")?, modified("info.sii")?];
        let mut cached = self.freight.lock().unwrap();
        if let Some((_, _, _, save)) = cached.as_ref().filter(|(g, d, t, _)| *g == game && d == dir && *t == modified) {
            return Ok(save.clone());
        }
        let save = Arc::new(freight::open(dir, game)?);
        *cached = Some((game, dir.to_path_buf(), modified, save.clone()));
        Ok(save)
    }

    /// Adds the distances of the saves to the database; returns how many it had and how many it has.
    fn learn(&self, game: Game, offers: &[(u64, &[freight::Offer])]) -> Result<(usize, usize), String> {
        let _lock = self.distances.lock().unwrap();
        let path = distances_path(game)?;
        let mut distances = Distances::load(&path)?;
        let before = distances.len();
        let mut changed = false;
        for (saved_at, offers) in offers {
            changed |= distances.learn(offers, *saved_at);
        }
        if changed {
            distances.store(&path)?;
        }
        Ok((before, distances.len()))
    }

    fn freight_learn(&self, game: Game, save: &Path) -> Result<Value, String> {
        let dir = save.parent().ok_or("Neplatná složka savu.")?;
        let folders: Vec<PathBuf> = std::fs::read_dir(dir)
            .map_err(|e| format!("{} nejde přečíst: {e}", dir.display()))?
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.join("game.sii").is_file())
            .collect();
        // Only the offers are kept, the texts of all the saves would take hundreds of megabytes.
        let saves: Vec<_> = folders.iter().filter_map(|f| freight::open(f, game).ok()).map(|s| (s.saved_at, s.into_offers())).collect();
        let (before, total) = self.learn(game, &saves.iter().map(|(t, o)| (*t, o.as_slice())).collect::<Vec<_>>())?;
        Ok(json!({ "added": total - before, "total": total, "saves": saves.len(), "unreadable": folders.len() - saves.len() }))
    }

    fn freight_write(&self, a: &FreightWriteArgs) -> Result<Value, String> {
        let save = self.freight_save(a.game, &a.save)?;
        if (save.saved_at, save.game_time) != (a.saved_at, a.game_time) {
            return Err("Save se mezitím změnil, naplánuj zakázky znovu.".into());
        }
        let _lock = self.distances.lock().unwrap();
        let path = distances_path(a.game)?;
        let mut distances = Distances::load(&path)?;
        distances.learn(save.offers(), save.saved_at);
        let written = save.with_jobs(freight::data(a.game), freight::roads(a.game), &distances, &a.jobs)?;
        // Noted before the save exists, otherwise a failure here would leave distances that look like the game's own.
        for (job, w) in a.jobs.iter().zip(&written.jobs) {
            if distances.get(&job.source, &job.target).is_none_or(|known| known.km != w.km) {
                distances.mark_estimated(&job.source, &job.target, w.km, w.expires);
            }
        }
        distances.store(&path)?;
        let folder = save::write_new(&a.save, &written.text, &a.name)?;
        Ok(json!({ "folder": folder.file_name().map(|n| n.to_string_lossy().into_owned()), "jobs": written.jobs }))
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn freight_plan_is_written_only_into_the_save_it_was_made_for() {
        let dir = std::env::temp_dir().join(format!("planner-freight-{}/save/autosave", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("game.sii"), "SiiNunit\n{\neconomy : _e {\n game_time: 1000\n}\n}\n").unwrap();
        std::fs::write(dir.join("info.sii"), "SiiNunit\n{\nsave_container : _s {\n name: \"\"\n file_time: 70\n}\n}\n").unwrap();
        let write = |saved_at, game_time| {
            let args = json!({ "game": "ats", "save": dir, "savedAt": saved_at, "gameTime": game_time, "jobs": [], "name": "x" });
            Planner::default().call("freight_write", args).unwrap_err()
        };
        assert_eq!(write(70, 1000), "Není co zapsat.");
        for (saved_at, game_time) in [(71, 1000), (70, 1001)] {
            assert_eq!(write(saved_at, game_time), "Save se mezitím změnil, naplánuj zakázky znovu.");
        }
        assert_eq!(std::fs::read_dir(dir.parent().unwrap()).unwrap().count(), 1);
        std::fs::remove_dir_all(dir.parent().unwrap().parent().unwrap()).unwrap();
    }
}
