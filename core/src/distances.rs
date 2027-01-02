//! Distances between companies the game itself gave in its offers, collected from saves.
use crate::freight::{Game, Offer};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Distance {
    pub km: u32,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub ferry_time: u32,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub ferry_price: u32,
}

fn is_zero(value: &u32) -> bool {
    *value == 0
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Known {
    #[serde(flatten)]
    distance: Distance,
    /// Real time of the save in seconds; game clocks of different profiles cannot be compared.
    saved_at: u64,
}

/// An offer the planner wrote with an estimated distance, so that it is not taken for the game's own.
#[derive(Serialize, Deserialize, PartialEq)]
struct Estimated {
    pair: String,
    km: u32,
    expires: u64,
}

#[derive(Serialize, Deserialize, Default)]
pub struct Distances {
    known: BTreeMap<String, Known>,
    estimated: Vec<Estimated>,
}

fn pair(source: &str, target: &str) -> String {
    format!("{source}>{target}")
}

pub fn default_path(game: Game) -> Option<PathBuf> {
    let file = match game {
        Game::Eut2 => "eut2-distances.json",
        Game::Ats => "ats-distances.json",
    };
    crate::routes::default_path().map(|p| p.with_file_name(file))
}

impl Distances {
    pub fn load(path: &Path) -> Result<Self, String> {
        match std::fs::read_to_string(path) {
            Ok(text) => serde_json::from_str(&text).map_err(|e| format!("{} nejde přečíst: {e}", path.display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(format!("{} nejde přečíst: {e}", path.display())),
        }
    }

    pub fn store(&self, path: &Path) -> Result<(), String> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| format!("{} nejde vytvořit: {e}", dir.display()))?;
        }
        // Replaced in one step, an interrupted write would lose distances from saves that no longer exist.
        let part = path.with_extension("json.part");
        std::fs::write(&part, serde_json::to_string(self).unwrap())
            .and_then(|()| std::fs::rename(&part, path))
            .map_err(|e| format!("{} nejde zapsat: {e}", path.display()))
    }

    pub fn len(&self) -> usize {
        self.known.len()
    }

    pub fn is_empty(&self) -> bool {
        self.known.is_empty()
    }

    pub fn get(&self, source: &str, target: &str) -> Option<Distance> {
        self.known.get(&pair(source, target)).map(|k| k.distance)
    }

    /// Takes the distances over from the offers of a save; the later save wins. Returns whether anything changed.
    pub fn learn(&mut self, offers: &[Offer], saved_at: u64) -> bool {
        let mut changed = false;
        for offer in offers {
            let pair = pair(&offer.source, &offer.target);
            if self.estimated.iter().any(|e| e.pair == pair && e.km == offer.distance.km && e.expires == offer.expires) {
                continue;
            }
            if self.known.get(&pair).is_some_and(|k| k.saved_at >= saved_at) {
                continue;
            }
            self.known.insert(pair, Known { distance: offer.distance, saved_at });
            changed = true;
        }
        changed
    }

    pub fn mark_estimated(&mut self, source: &str, target: &str, km: u32, expires: u64) {
        let estimated = Estimated { pair: pair(source, target), km, expires };
        if !self.estimated.contains(&estimated) {
            self.estimated.push(estimated);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn offer(km: u32, expires: u64) -> Offer {
        Offer { source: "a.x".into(), target: "b.y".into(), distance: Distance { km, ferry_time: 0, ferry_price: 0 }, expires }
    }

    fn km(d: &Distances) -> Option<u32> {
        d.get("a.x", "b.y").map(|d| d.km)
    }

    #[test]
    fn later_save_wins() {
        let mut d = Distances::default();
        assert!(d.learn(&[offer(100, 1)], 50));
        assert!(!d.learn(&[offer(90, 1)], 40));
        // Confirmed at 60, a save from 55 no longer changes it.
        assert!(d.learn(&[offer(100, 1)], 60));
        assert!(!d.learn(&[offer(90, 1)], 55));
        assert_eq!(km(&d), Some(100));
        assert!(d.learn(&[offer(110, 1)], 70));
        assert_eq!((km(&d), d.len()), (Some(110), 1));
        assert_eq!(d.get("b.y", "a.x"), None);
    }

    #[test]
    fn does_not_learn_its_own_estimate() {
        let mut d = Distances::default();
        d.mark_estimated("a.x", "b.y", 123, 5000);
        assert!(!d.learn(&[offer(123, 5000)], 700));
        assert_eq!(km(&d), None);
        assert!(d.learn(&[offer(140, 5600)], 800));
        assert_eq!(km(&d), Some(140));
    }

    #[test]
    fn survives_storing() {
        let dir = std::env::temp_dir().join(format!("planner-distances-{}", std::process::id()));
        let path = dir.join("ats-distances.json");
        assert!(Distances::load(&path).unwrap().is_empty());
        let mut d = Distances::default();
        d.learn(&[offer(100, 1)], 50);
        d.mark_estimated("a.x", "c.z", 7, 9);
        d.store(&path).unwrap();
        let mut loaded = Distances::load(&path).unwrap();
        assert_eq!(km(&loaded), Some(100));
        assert!(!loaded.learn(&[Offer { target: "c.z".into(), ..offer(7, 9) }], 60));
        std::fs::write(&path, "{").unwrap();
        assert!(Distances::load(&path).is_err());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
