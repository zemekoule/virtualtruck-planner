use serde::{Deserialize, Serialize};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, BinaryHeap, HashMap};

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

/// `tight_schedule_rank` → city → next city; `targets_times` depends on the rank, nothing else does.
#[derive(Default)]
pub struct Segments(BTreeMap<u8, BTreeMap<String, BTreeMap<String, Segment>>>);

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
            let Ok(rank) = o.tight_schedule_rank.parse::<u8>() else { continue };
            if o.kind != "regular" {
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
                segments.0.entry(rank).or_default().entry(from.clone()).or_default().insert(to.clone(), segment);
                from = to;
            }
        }
        Ok(segments)
    }

    pub fn from(&self, rank: u8, city: &str) -> Vec<Segment> {
        self.0.get(&rank).and_then(|r| r.get(city)).map(|m| m.values().cloned().collect()).unwrap_or_default()
    }

    pub fn get(&self, rank: u8, from: &str, to: &str) -> Option<&Segment> {
        self.0.get(&rank)?.get(from)?.get(to)
    }

    /// Every city a segment starts or ends in.
    pub fn cities(&self, rank: u8) -> Vec<String> {
        let mut all = BTreeSet::new();
        for (from, targets) in self.0.get(&rank).into_iter().flatten() {
            all.insert(from.clone());
            all.extend(targets.keys().cloned());
        }
        all.into_iter().collect()
    }

    /// Route with the shortest total segment time (ferries included), Dijkstra.
    pub fn fastest(&self, rank: u8, from: &str, to: &str) -> Option<Vec<Segment>> {
        let graph = self.0.get(&rank)?;
        let mut best: HashMap<&str, (u32, Option<&Segment>)> = HashMap::from([(from, (0, None))]);
        let mut queue = BinaryHeap::from([Reverse((0u32, from))]);
        while let Some(Reverse((time, city))) = queue.pop() {
            if city == to {
                break;
            }
            if time > best[city].0 {
                continue;
            }
            for segment in graph.get(city).into_iter().flat_map(|t| t.values()) {
                let next = time + segment.time;
                if best.get(segment.to.as_str()).is_none_or(|(t, _)| next < *t) {
                    best.insert(&segment.to, (next, Some(segment)));
                    queue.push(Reverse((next, &segment.to)));
                }
            }
        }
        let mut route = Vec::new();
        let mut city = to;
        while city != from {
            let segment = best.get(city)?.1?;
            route.push(segment.clone());
            city = &segment.from;
        }
        route.reverse();
        (!route.is_empty()).then_some(route)
    }

    pub fn route(&self, rank: u8, cities: &[String]) -> Result<Vec<Segment>, String> {
        self.route_with(rank, cities, &[])
    }

    /// `known` segments (an offer in the save, not yet in the database) go before the database.
    pub fn route_with(&self, rank: u8, cities: &[String], known: &[Segment]) -> Result<Vec<Segment>, String> {
        if cities.len() < 2 {
            return Err("Trasa potřebuje aspoň dvě města.".into());
        }
        cities
            .windows(2)
            .map(|w| {
                known
                    .iter()
                    .find(|s| s.from == w[0] && s.to == w[1])
                    .or_else(|| self.get(rank, &w[0], &w[1]))
                    .cloned()
                    .ok_or_else(|| format!("Úsek {} → {} s náročností jízdního řádu {rank} v databázi není.", w[0], w[1]))
            })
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
    fn splits_regular_offers_into_segments_per_rank() {
        let s = Segments::parse(DB).unwrap();
        assert_eq!(
            s.from(0, "prague"),
            vec![Segment { from: "prague".into(), to: "dresden".into(), distance: 150, time: 100, base_time: 90, ferry_time: 0 }]
        );
        assert_eq!(s.get(1, "prague", "dresden").unwrap().time, 95);
        assert_eq!(s.get(0, "dresden", "berlin").unwrap().time, 130);
        assert!(s.get(1, "dresden", "berlin").is_none());
        assert!(s.get(0, "prague", "wien").is_none());
    }

    #[test]
    fn finds_fastest_route() {
        let db = r#"{"offer": {"type": "regular", "source": "bus_stop.city.a", "saved_targets": ["city.b", "city.d"], "targets_distances": ["10", "10"], "targets_times": ["60", "60"], "targets_ferry_times": ["0", "0"], "targets_base_times": ["50", "50"], "tight_schedule_rank": "0"}}
{"offer": {"type": "regular", "source": "bus_stop.city.a", "saved_targets": ["city.c", "city.d"], "targets_distances": ["5", "5"], "targets_times": ["30", "200"], "targets_ferry_times": ["0", "180"], "targets_base_times": ["25", "190"], "tight_schedule_rank": "0"}}
"#;
        let s = Segments::parse(db).unwrap();
        let cities = |r: Vec<Segment>| r.iter().map(|x| x.to.clone()).collect::<Vec<_>>();
        assert_eq!(cities(s.fastest(0, "a", "d").unwrap()), vec!["b", "d"]);
        assert_eq!(cities(s.fastest(0, "a", "c").unwrap()), vec!["c"]);
        assert!(s.fastest(0, "d", "a").is_none());
        assert!(s.fastest(0, "a", "a").is_none());
        assert!(s.fastest(1, "a", "d").is_none());
        assert_eq!(s.cities(0), vec!["a", "b", "c", "d"]);
    }

    #[test]
    fn route_needs_known_segments() {
        let s = Segments::parse(DB).unwrap();
        let ok = s.route(0, &["prague".into(), "dresden".into(), "berlin".into()]).unwrap();
        assert_eq!(ok.iter().map(|x| x.distance).sum::<u32>(), 340);
        assert!(s.route(1, &["prague".into(), "dresden".into(), "berlin".into()]).unwrap_err().contains("dresden → berlin"));
        assert!(s.route(0, &["prague".into(), "berlin".into()]).unwrap_err().contains("prague → berlin"));
        assert!(s.route(0, &["prague".into()]).is_err());
    }

    #[test]
    fn known_segments_go_before_the_database() {
        let s = Segments::parse(DB).unwrap();
        let known = [Segment { from: "berlin".into(), to: "hamburg".into(), distance: 290, time: 200, base_time: 190, ferry_time: 0 }];
        let route = s.route_with(0, &["prague".into(), "dresden".into(), "berlin".into(), "hamburg".into()], &known).unwrap();
        assert_eq!(route.iter().map(|x| x.distance).collect::<Vec<_>>(), [150, 190, 290]);
    }
}
