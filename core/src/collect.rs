use crate::sii;
use regex::Regex;
use serde::Serialize;
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, HashSet};
use std::io::Write;
use std::path::{Path, PathBuf};

/// Changes with every regeneration of the slot, not part of the line itself.
const VOLATILE: &[&str] = &["expiration_time"];
/// The planner reads these only from the save's current offers, the database keeps no history.
const DROPPED: &[&str] = &["bus_name", "departure_time_of_day"];

#[derive(Serialize, Debug, PartialEq)]
pub struct Summary {
    pub added: usize,
    pub total: usize,
    pub saves: usize,
    pub unreadable: usize,
}

pub fn offers(text: &str) -> Vec<Map<String, Value>> {
    let line = Regex::new(r"(?m)^ (\w+)(\[\d+\])?: (.*)$").unwrap();
    Regex::new(r"(?ms)^line_offer_data : \S+ \{\n(.*?)^\}")
        .unwrap()
        .captures_iter(text)
        .filter_map(|block| {
            let body = block.get(1).unwrap().as_str();
            let mut offer = Map::new();
            for c in line.captures_iter(body).filter(|c| !DROPPED.contains(&&c[1])) {
                let value = Value::String(c[3].trim_matches('"').to_string());
                if c.get(2).is_some() {
                    if let Some(Value::Array(items)) = offer.get_mut(&c[1]) {
                        items.push(value);
                    }
                } else if body.contains(&format!("\n {}[", &c[1])) {
                    // An array is written as its length followed by the indexed items.
                    offer.insert(c[1].to_string(), Value::Array(Vec::new()));
                } else {
                    offer.insert(c[1].to_string(), value);
                }
            }
            match offer.get("source").and_then(Value::as_str) {
                None | Some("null") => None,
                Some(_) => Some(offer),
            }
        })
        .collect()
}

fn key(offer: &Map<String, Value>) -> String {
    let sorted: BTreeMap<_, _> = offer.iter().filter(|(k, _)| !VOLATILE.contains(&k.as_str())).collect();
    serde_json::to_string(&sorted).unwrap()
}

/// Appends offers from `saves` that the database does not have yet.
pub fn collect(db: &Path, saves: &[PathBuf]) -> Result<Summary, String> {
    let existing = match std::fs::read_to_string(db) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(format!("Databázi linek {} nejde přečíst: {e}", db.display())),
    };
    let mut known = HashSet::new();
    for line in existing.lines().filter(|l| !l.trim().is_empty()) {
        let row: Value = serde_json::from_str(line).map_err(|e| format!("Databáze linek: {e}"))?;
        if let Some(offer) = row["offer"].as_object() {
            known.insert(key(offer));
        }
    }
    let game_time = Regex::new(r"(?m)^ game_time: (\d+)$").unwrap();
    let mut out = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(db)
        .map_err(|e| format!("Databázi linek {} nejde zapsat: {e}", db.display()))?;
    let mut summary = Summary { added: 0, total: 0, saves: 0, unreadable: 0 };
    for save in saves {
        let raw = match std::fs::read(save.join("game.sii")) {
            Ok(raw) => raw,
            // Not a save folder (or not a folder at all, e.g. .DS_Store).
            Err(e) if matches!(e.kind(), std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory) => continue,
            Err(_) => {
                summary.unreadable += 1;
                continue;
            }
        };
        let Ok(text) = sii::decode(&raw) else {
            summary.unreadable += 1;
            continue;
        };
        summary.saves += 1;
        let seen: u64 = game_time.captures(&text).and_then(|c| c[1].parse().ok()).unwrap_or(0);
        let folder = save.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        for offer in offers(&text) {
            if known.insert(key(&offer)) {
                let row = json!({ "seen_game_time": seen, "save": folder, "offer": offer });
                writeln!(out, "{row}").map_err(|e| e.to_string())?;
                summary.added += 1;
            }
        }
    }
    summary.total = known.len();
    Ok(summary)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn save(expiration: u32, departure: u32, target: &str) -> String {
        format!(
            "SiiNunit\n{{\neconomy : _nameless.1 {{\n game_time: 100\n}}\nline_offer_data : _nameless.a {{\n type: regular\n source: bus_stop.city.prague\n saved_targets: 1\n saved_targets[0]: \"city.{target}\"\n targets_distances: 1\n targets_distances[0]: 94\n departure_time_of_day: {departure}\n bus_name: setra_s_516_hd\n expiration_time: {expiration}\n tight_schedule_rank: 0\n}}\nline_offer_data : _nameless.b {{\n type: regular\n source: null\n}}\n}}\n"
        )
    }

    #[test]
    fn reads_offers_like_collect_lines_py() {
        let offers = offers(&save(500, 60, "dresden"));
        assert_eq!(offers.len(), 1);
        assert_eq!(
            Value::Object(offers[0].clone()),
            json!({"type": "regular", "source": "bus_stop.city.prague", "saved_targets": ["city.dresden"],
                   "targets_distances": ["94"], "expiration_time": "500", "tight_schedule_rank": "0"})
        );
    }

    #[test]
    fn appends_only_new_offers() {
        let root = std::env::temp_dir().join(format!("planner-collect-{}", std::process::id()));
        for (folder, expiration, departure, target) in [("1", 500, 60, "dresden"), ("2", 900, 120, "dresden"), ("3", 900, 60, "berlin")] {
            std::fs::create_dir_all(root.join(folder)).unwrap();
            std::fs::write(root.join(folder).join("game.sii"), save(expiration, departure, target)).unwrap();
        }
        std::fs::create_dir_all(root.join("broken")).unwrap();
        std::fs::write(root.join("broken/game.sii"), "BSII").unwrap();
        // A game.sii that exists but cannot be read (here a directory) counts as unreadable, a folder without one is not a save.
        std::fs::create_dir_all(root.join("locked/game.sii")).unwrap();
        std::fs::create_dir_all(root.join("other")).unwrap();
        std::fs::write(root.join(".DS_Store"), "").unwrap();
        let db = root.join("eut2.jsonl");
        let saves: Vec<PathBuf> = ["1", "2", "3", "broken", "locked", "other", ".DS_Store"].iter().map(|f| root.join(f)).collect();

        assert_eq!(collect(&db, &saves).unwrap(), Summary { added: 2, total: 2, saves: 3, unreadable: 2 });
        assert_eq!(collect(&db, &saves).unwrap(), Summary { added: 0, total: 2, saves: 3, unreadable: 2 });
        let text = std::fs::read_to_string(&db).unwrap();
        assert_eq!(text.lines().count(), 2);
        let saves: Vec<String> = text.lines().map(|l| serde_json::from_str::<Value>(l).unwrap()["save"].as_str().unwrap().into()).collect();
        assert_eq!(saves, ["1", "3"]);
        std::fs::remove_dir_all(root).unwrap();
    }
}
