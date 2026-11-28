use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Segment {
    pub from: String,
    pub to: String,
    pub distance: u32,
    pub time: u32,
    pub base_time: u32,
    pub ferry_time: u32,
}

#[derive(Deserialize)]
struct Row {
    offer: Offer,
}

#[derive(Deserialize)]
struct Offer {
    #[serde(rename = "type")]
    kind: String,
    source: String,
    saved_targets: Vec<String>,
    targets_distances: Vec<String>,
    targets_times: Vec<String>,
    targets_ferry_times: Vec<String>,
    targets_base_times: Vec<String>,
    tight_schedule_rank: String,
}

/// City → next city. Only offers with `tight_schedule_rank` 0, because `targets_times` depends on it
/// and inserted lines are always written with rank 0.
#[derive(Default)]
pub struct Segments(BTreeMap<String, BTreeMap<String, Segment>>);

fn city(code: &str) -> &str {
    code.trim_start_matches("bus_stop.").trim_start_matches("city.")
}

fn number(values: &[String], i: usize) -> Option<u32> {
    values.get(i)?.parse().ok()
}

impl Segments {
    pub fn parse(jsonl: &str) -> Result<Self, String> {
        let mut segments = Segments::default();
        for (n, line) in jsonl.lines().enumerate().filter(|(_, l)| !l.trim().is_empty()) {
            let row: Row = serde_json::from_str(line).map_err(|e| format!("Databáze linek, řádek {}: {e}", n + 1))?;
            let o = row.offer;
            if o.kind != "regular" || o.tight_schedule_rank != "0" {
                continue;
            }
            let mut from = city(&o.source).to_string();
            for (i, target) in o.saved_targets.iter().enumerate() {
                let to = city(target).to_string();
                let parsed = (|| {
                    Some(Segment {
                        from: from.clone(),
                        to: to.clone(),
                        distance: number(&o.targets_distances, i)?,
                        time: number(&o.targets_times, i)?,
                        base_time: number(&o.targets_base_times, i)?,
                        ferry_time: number(&o.targets_ferry_times, i)?,
                    })
                })();
                let Some(segment) = parsed else { break };
                segments.0.entry(from.clone()).or_default().insert(to.clone(), segment);
                from = to;
            }
        }
        Ok(segments)
    }

    pub fn load(path: &Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("Databázi linek {} nejde přečíst: {e}", path.display()))?;
        Self::parse(&text)
    }

    pub fn from(&self, city: &str) -> Vec<Segment> {
        self.0.get(city).map(|m| m.values().cloned().collect()).unwrap_or_default()
    }

    pub fn get(&self, from: &str, to: &str) -> Option<&Segment> {
        self.0.get(from)?.get(to)
    }

    pub fn route(&self, cities: &[String]) -> Result<Vec<Segment>, String> {
        if cities.len() < 2 {
            return Err("Trasa potřebuje aspoň dvě města.".into());
        }
        cities
            .windows(2)
            .map(|w| self.get(&w[0], &w[1]).cloned().ok_or_else(|| format!("Úsek {} → {} v databázi není.", w[0], w[1])))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DB: &str = r#"{"offer": {"type": "regular", "source": "bus_stop.city.prague", "saved_targets": ["city.dresden", "city.berlin"], "targets_distances": ["150", "190"], "targets_times": ["100", "130"], "targets_ferry_times": ["0", "0"], "targets_base_times": ["90", "120"], "tight_schedule_rank": "0"}}
{"offer": {"type": "regular", "source": "bus_stop.city.prague", "saved_targets": ["city.dresden"], "targets_distances": ["150"], "targets_times": ["95"], "targets_ferry_times": ["0"], "targets_base_times": ["90"], "tight_schedule_rank": "1"}}
{"offer": {"type": "tourist", "source": "bus_stop.city.prague", "saved_targets": ["city.wien"], "targets_distances": ["330"], "targets_times": ["300"], "targets_ferry_times": ["0"], "targets_base_times": ["280"], "tight_schedule_rank": "0"}}
"#;

    #[test]
    fn splits_offers_into_rank_zero_segments() {
        let s = Segments::parse(DB).unwrap();
        assert_eq!(
            s.from("prague"),
            vec![Segment { from: "prague".into(), to: "dresden".into(), distance: 150, time: 100, base_time: 90, ferry_time: 0 }]
        );
        assert_eq!(s.get("dresden", "berlin").unwrap().time, 130);
        assert!(s.get("prague", "wien").is_none());
    }

    #[test]
    fn route_needs_known_segments() {
        let s = Segments::parse(DB).unwrap();
        let ok = s.route(&["prague".into(), "dresden".into(), "berlin".into()]).unwrap();
        assert_eq!(ok.iter().map(|x| x.distance).sum::<u32>(), 340);
        assert!(s.route(&["prague".into(), "berlin".into()]).unwrap_err().contains("prague → berlin"));
        assert!(s.route(&["prague".into()]).is_err());
    }
}
