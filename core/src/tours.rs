use crate::lines::Segment;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// A tour the game offered: source city → viewpoint → back to the source city.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Tour {
    pub viewpoint: String,
    pub segments: Vec<Segment>,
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
}

/// Source city → viewpoint → tour. The game never gives a tour a tight schedule, and the distances
/// and times of a tour (city + viewpoint) are always the same, whatever the other skills and the departure.
#[derive(Default)]
pub struct Tours(BTreeMap<String, BTreeMap<String, Tour>>);

fn number(value: Option<&String>) -> Option<u32> {
    value?.parse().ok()
}

fn tour(o: &Offer) -> Option<(String, Tour)> {
    let source = o.source.strip_prefix("bus_stop.city.")?.to_string();
    let [viewpoint, back] = o.saved_targets.as_slice() else { return None };
    let viewpoint = viewpoint.strip_prefix("viewpoints.")?.to_string();
    if back.strip_prefix("city.")? != source {
        return None;
    }
    let segments = [(&source, &viewpoint), (&viewpoint, &source)]
        .iter()
        .enumerate()
        .map(|(i, (from, to))| {
            Some(Segment {
                from: (*from).clone(),
                to: (*to).clone(),
                distance: number(o.targets_distances.get(i))?,
                time: number(o.targets_times.get(i))?,
                base_time: number(o.targets_base_times.get(i))?,
                ferry_time: number(o.targets_ferry_times.get(i))?,
            })
        })
        .collect::<Option<Vec<_>>>()?;
    Some((source, Tour { viewpoint, segments }))
}

impl Tours {
    pub fn parse(jsonl: &str) -> Result<Self, String> {
        let mut tours = Tours::default();
        for (n, line) in jsonl.lines().enumerate().filter(|(_, l)| !l.trim().is_empty()) {
            let row: Row = serde_json::from_str(line).map_err(|e| format!("Databáze linek, řádek {}: {e}", n + 1))?;
            if row.offer.kind != "tourist" {
                continue;
            }
            let Some((source, tour)) = tour(&row.offer) else { continue };
            tours.0.entry(source).or_default().insert(tour.viewpoint.clone(), tour);
        }
        Ok(tours)
    }

    pub fn from(&self, city: &str) -> Vec<Tour> {
        self.0.get(city).map(|t| t.values().cloned().collect()).unwrap_or_default()
    }

    /// There and back.
    pub fn trip(&self, city: &str, viewpoint: &str) -> Result<Vec<Segment>, String> {
        self.0
            .get(city)
            .and_then(|tours| tours.get(viewpoint))
            .map(|t| t.segments.clone())
            .ok_or_else(|| format!("Zájezd z {city} k památce {viewpoint} v databázi není."))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DB: &str = r#"{"offer": {"type": "tourist", "source": "bus_stop.city.tekirdag", "saved_targets": ["viewpoints.grkalabaka", "city.tekirdag"], "targets_distances": ["644", "778"], "targets_times": ["680", "820"], "targets_ferry_times": ["0", "0"], "targets_base_times": ["515", "621"], "departure_time_of_day": "1125", "tight_schedule_rank": "0", "satisfaction_decrease_rank": "0", "low_acceleration_rank": "1"}}
{"offer": {"type": "tourist", "source": "bus_stop.city.tekirdag", "saved_targets": ["viewpoints.grkalabaka", "city.tekirdag"], "targets_distances": ["644", "778"], "targets_times": ["680", "820"], "targets_ferry_times": ["0", "0"], "targets_base_times": ["515", "621"], "departure_time_of_day": "1125", "tight_schedule_rank": "0", "satisfaction_decrease_rank": "0", "low_acceleration_rank": "1"}}
{"offer": {"type": "tourist", "source": "bus_stop.city.tekirdag", "saved_targets": ["viewpoints.blkwdurres", "city.tekirdag"], "targets_distances": ["909", "914"], "targets_times": ["1120", "1125"], "targets_ferry_times": ["0", "0"], "targets_base_times": ["850", "855"], "departure_time_of_day": "60", "tight_schedule_rank": "0", "satisfaction_decrease_rank": "2", "low_acceleration_rank": "0"}}
{"offer": {"type": "regular", "source": "bus_stop.city.tekirdag", "saved_targets": ["city.burgas"], "targets_distances": ["387"], "targets_times": ["385"], "targets_ferry_times": ["0"], "targets_base_times": ["315"], "departure_time_of_day": "150", "tight_schedule_rank": "0", "satisfaction_decrease_rank": "0", "low_acceleration_rank": "0"}}
"#;

    #[test]
    fn reads_one_tour_per_viewpoint() {
        let t = Tours::parse(DB).unwrap();
        let tours = t.from("tekirdag");
        assert_eq!(tours.iter().map(|o| o.viewpoint.as_str()).collect::<Vec<_>>(), vec!["blkwdurres", "grkalabaka"]);
        assert_eq!(
            tours[1].segments,
            vec![
                Segment { from: "tekirdag".into(), to: "grkalabaka".into(), distance: 644, time: 680, base_time: 515, ferry_time: 0 },
                Segment { from: "grkalabaka".into(), to: "tekirdag".into(), distance: 778, time: 820, base_time: 621, ferry_time: 0 },
            ]
        );
        assert!(t.from("burgas").is_empty());
    }

    #[test]
    fn trip_needs_a_known_viewpoint() {
        let t = Tours::parse(DB).unwrap();
        assert_eq!(t.trip("tekirdag", "blkwdurres").unwrap().iter().map(|s| s.distance).sum::<u32>(), 1823);
        assert!(t.trip("tekirdag", "frbrest").unwrap_err().contains("frbrest"));
        assert!(t.trip("burgas", "grkalabaka").is_err());
    }
}
