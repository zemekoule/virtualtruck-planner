//! ATS freight market: which jobs the game's own rules allow and writing one into a save.
use crate::distances::{Distance, Distances};
use crate::save::{read_sii, sort_event_queue, HOLD_MINUTES};
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap, HashMap, HashSet};
use std::path::Path;
use std::sync::OnceLock;

/// The game counts a two-axle truck of 10 t into the state weight limits: fits 99.8 % of the units in its offers.
const TRUCK_MASS: f64 = 10_000.0;
const TRUCK_AXLES: usize = 2;
/// Trailers made for a single cargo always carry this many units.
const WHOLE_LOAD: u32 = 100;
const MAX_DISTANCE_KM: u32 = 10_000;

#[derive(Deserialize)]
pub struct Data {
    companies: BTreeMap<String, Company>,
    cities: HashMap<String, City>,
    countries: HashMap<String, Country>,
    cargo: BTreeMap<String, Cargo>,
    trailers: Vec<Trailer>,
}

#[derive(Deserialize)]
struct Company {
    name: String,
    cities: Vec<String>,
    ships: Vec<String>,
    takes: Vec<String>,
}

#[derive(Deserialize)]
struct City {
    name: String,
    country: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Country {
    name: String,
    /// kg for a vehicle with 2, 3, … axles, the last one holds for more.
    mass_limits: Vec<f64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Cargo {
    name: String,
    bodies: Vec<String>,
    volume: f64,
    mass: f64,
    overweight: bool,
    oversize: bool,
    /// 0 = no limit.
    max_distance: u32,
    dlc: Option<String>,
}

#[derive(Deserialize)]
struct Trailer {
    variant: String,
    definition: String,
    body: String,
    /// None for a trailer made for a single cargo.
    chain: Option<String>,
    volume: f64,
    mass: f64,
    limit: f64,
    axles: usize,
    /// Empty = allowed everywhere.
    countries: Vec<String>,
    oversize: Option<bool>,
    dlc: Option<String>,
}

#[derive(Deserialize)]
pub struct Roads {
    companies: HashMap<String, Vec<usize>>,
    /// For every state its neighbours as pairs of state and metres.
    roads: Vec<Vec<usize>>,
}

pub fn data() -> &'static Data {
    static DATA: OnceLock<Data> = OnceLock::new();
    DATA.get_or_init(|| serde_json::from_str(include_str!("../data/ats-freight.json")).expect("ats-freight.json"))
}

pub fn roads() -> &'static Roads {
    static ROADS: OnceLock<Roads> = OnceLock::new();
    ROADS.get_or_init(|| serde_json::from_str(include_str!("../data/ats-roads.json")).expect("ats-roads.json"))
}

impl Roads {
    /// Kilometres of the shortest way from a company to every company that can be reached.
    fn from(&self, source: &str) -> HashMap<&str, u32> {
        let mut metres = vec![usize::MAX; self.roads.len()];
        let mut heap = BinaryHeap::new();
        for &state in self.companies.get(source).into_iter().flatten() {
            metres[state] = 0;
            heap.push(Reverse((0, state)));
        }
        while let Some(Reverse((length, state))) = heap.pop() {
            if length > metres[state] {
                continue;
            }
            for road in self.roads[state].chunks_exact(2) {
                let next = length + road[1];
                if next < metres[road[0]] {
                    metres[road[0]] = next;
                    heap.push(Reverse((next, road[0])));
                }
            }
        }
        self.companies
            .iter()
            .filter_map(|(company, states)| {
                let shortest = states.iter().map(|&s| metres[s]).min().filter(|&m| m != usize::MAX)?;
                Some((company.as_str(), (shortest as f64 / 1000.0).round().max(1.0) as u32))
            })
            .collect()
    }
}

/// A company in a city; `id` is `<company>.<city>` as the save writes it.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Place {
    pub id: String,
    pub company: String,
    /// Set when the company has more depots in the city, all under the same name.
    pub depot: Option<String>,
    pub city: String,
    pub state: String,
    pub discovered: bool,
}

#[derive(Serialize, Debug, PartialEq)]
pub struct CargoOption {
    pub id: String,
    pub name: String,
    pub bodies: Vec<String>,
}

#[derive(Serialize, Debug, PartialEq)]
pub struct Target {
    #[serde(flatten)]
    pub place: Place,
    /// None when no road leads there.
    pub km: Option<u32>,
    /// The distance comes from an offer of the game, otherwise it is an estimate from the map.
    pub exact: bool,
}

#[derive(Serialize, Debug, PartialEq)]
pub struct Load {
    pub variant: String,
    pub definition: String,
    pub body: String,
    pub chain: Option<String>,
    pub axles: usize,
    pub units: u32,
    pub mass: u32,
}

#[derive(Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct NewJob {
    pub source: String,
    pub target: String,
    pub cargo: String,
    pub variant: String,
    pub definition: String,
    /// 0 standard, 1 important, 2 urgent.
    pub urgency: u8,
    /// Used only when the distance is not known from an offer of the game.
    pub km: Option<u32>,
}

/// A job of the game in the save.
pub struct Offer {
    pub source: String,
    pub target: String,
    pub distance: Distance,
    pub expires: u64,
}

struct Slot {
    index: usize,
    name: String,
    cargo: Option<String>,
    expires: u64,
}

struct SavedCompany {
    discovered: bool,
    slots: Vec<Slot>,
}

pub struct FreightSave {
    text: String,
    pub game_time: u64,
    /// Real time of the save in seconds.
    pub saved_at: u64,
    dlcs: HashSet<String>,
    companies: BTreeMap<String, SavedCompany>,
    offers: Vec<Offer>,
    /// Trucks of quick jobs in the save, by whether they are heavy.
    trucks: HashMap<bool, String>,
}

fn re(pattern: &str) -> Regex {
    Regex::new(pattern).unwrap()
}

fn fields(body: &str) -> HashMap<&str, &str> {
    body.lines().filter_map(|l| l.trim_start().split_once(": ")).collect()
}

fn job_body(name: &str) -> Regex {
    re(&format!(r"(?ms)^job_offer_data : {} \{{\n(.*?)^\}}", regex::escape(name)))
}

fn event_time(company: &str, index: usize) -> Regex {
    re(&format!(r"(?m)^economy_event : \S+ \{{\n time: (\d+)\n unit_link: company\.volatile\.{}\n param: {index}$", regex::escape(company)))
}

pub fn open(save_dir: &Path) -> Result<FreightSave, String> {
    FreightSave::parse(read_sii(&save_dir.join("game.sii"))?, &read_sii(&save_dir.join("info.sii"))?)
}

impl FreightSave {
    pub fn parse(text: String, info: &str) -> Result<Self, String> {
        let game_time = re(r"(?m)^ game_time: (\d+)$")
            .captures(&text)
            .and_then(|c| c[1].parse().ok())
            .ok_or("V savu chybí herní čas (game_time).")?;
        let saved_at = re(r"(?m)^ file_time: (\d+)$").captures(info).and_then(|c| c[1].parse().ok()).ok_or("V savu chybí čas uložení (file_time).")?;
        // The archives of all DLCs are installed, only this list tells which ones the player has.
        let dlcs = re(r#""r?dlc\|(\w+)\|"#).captures_iter(info).map(|c| c[1].to_string()).collect();
        let events: HashSet<(&str, usize)> = re(r"(?m)^economy_event : \S+ \{\n time: \d+\n unit_link: company\.volatile\.(\S+)\n param: (\d+)$")
            .captures_iter(&text)
            .filter_map(|c| Some((c.get(1)?.as_str(), c[2].parse().ok()?)))
            .collect();
        let jobs: HashMap<&str, HashMap<&str, &str>> = re(r"(?ms)^job_offer_data : (\S+) \{\n(.*?)^\}")
            .captures_iter(&text)
            .map(|c| (c.get(1).unwrap().as_str(), fields(c.get(2).unwrap().as_str())))
            .collect();
        let slot_re = re(r"job_offer\[(\d+)\]: (\S+)");
        let (mut companies, mut offers, mut trucks) = (BTreeMap::new(), Vec::new(), HashMap::new());
        for c in re(r"(?ms)^company : company\.volatile\.(\S+) \{\n(.*?)^\}").captures_iter(&text) {
            let (id, body) = (c.get(1).unwrap().as_str(), c.get(2).unwrap().as_str());
            let mut slots = Vec::new();
            for s in slot_re.captures_iter(body) {
                let (index, name) = (s[1].parse::<usize>().map_err(|e| e.to_string())?, s.get(2).unwrap().as_str());
                let Some(job) = jobs.get(name) else { continue };
                let number = |key: &str| job.get(key).and_then(|v| v.parse::<u32>().ok());
                let cargo = job.get("cargo").and_then(|c| c.strip_prefix("cargo."));
                let expires = job.get("expiration_time").and_then(|v| v.parse().ok()).unwrap_or(0);
                if let Some(target) = job.get("target").filter(|_| cargo.is_some()) {
                    if let (Some(km), Some(ferry_time), Some(ferry_price)) =
                        (number("shortest_distance_km").filter(|km| *km > 0), number("ferry_time"), number("ferry_price"))
                    {
                        offers.push(Offer {
                            source: id.to_string(),
                            target: target.trim_matches('"').to_string(),
                            distance: Distance { km, ferry_time, ferry_price },
                            expires,
                        });
                    }
                }
                // Empty slots keep the truck of their last offer.
                if let Some(truck) = job.get("company_truck").filter(|t| !matches!(**t, "null" | "\"\"")) {
                    trucks.entry(truck.contains("heavy/")).or_insert_with(|| truck.to_string());
                }
                // Without its event the game would never clear the offer.
                if events.contains(&(id, index)) {
                    slots.push(Slot { index, name: name.to_string(), cargo: cargo.map(str::to_string), expires });
                }
            }
            companies.insert(id.to_string(), SavedCompany { discovered: body.contains(" discovered: true\n"), slots });
        }
        Ok(FreightSave { game_time, saved_at, dlcs, companies, offers, trucks, text })
    }

    pub fn offers(&self) -> &[Offer] {
        &self.offers
    }

    pub fn into_offers(self) -> Vec<Offer> {
        self.offers
    }

    /// The company and the city's state, when both the game and this save have the company there.
    fn company<'a>(&self, data: &'a Data, id: &str) -> Option<(&'a Company, &'a str)> {
        let (company, city) = id.split_once('.')?;
        let found = data.companies.get(company).filter(|c| c.cities.iter().any(|c| c == city))?;
        self.companies.contains_key(id).then_some((found, data.cities.get(city)?.country.as_str()))
    }

    fn place(&self, data: &Data, id: &str) -> Option<Place> {
        let (company, country) = self.company(data, id)?;
        let (token, city) = id.split_once('.')?;
        let namesakes = data.companies.iter().filter(|(_, c)| c.name == company.name && c.cities.iter().any(|c| c == city));
        Some(Place {
            id: id.to_string(),
            company: company.name.clone(),
            depot: (namesakes.count() > 1).then(|| token.to_string()),
            city: data.cities[city].name.clone(),
            state: data.countries.get(country)?.name.clone(),
            discovered: self.companies[id].discovered,
        })
    }

    fn owns(&self, dlc: &Option<String>) -> bool {
        dlc.as_ref().is_none_or(|d| self.dlcs.contains(d))
    }

    fn cargo<'a>(&self, data: &'a Data, cargo: &str) -> Option<&'a Cargo> {
        data.cargo.get(cargo).filter(|c| self.owns(&c.dlc))
    }

    /// Whether a job with the cargo can be written: the save must also have a truck the game gives to it.
    fn writable(&self, data: &Data, cargo: &str) -> bool {
        self.cargo(data, cargo).is_some_and(|c| self.trucks.contains_key(&c.overweight))
    }

    /// Companies a job can start from.
    pub fn sources(&self, data: &Data) -> Vec<Place> {
        let with_slot = self.companies.iter().filter(|(_, c)| !c.slots.is_empty());
        with_slot
            .filter(|(id, _)| self.company(data, id).is_some_and(|(c, _)| c.ships.iter().any(|g| self.writable(data, g))))
            .filter_map(|(id, _)| self.place(data, id))
            .collect()
    }

    /// Companies that take the cargo and that a trailer can bring it to.
    fn takers<'a>(&'a self, data: &'a Data, source: &'a str, cargo: &'a str) -> impl Iterator<Item = &'a str> + 'a {
        self.companies.keys().map(String::as_str).filter(move |id| {
            *id != source
                && self.company(data, id).is_some_and(|(c, _)| c.takes.iter().any(|g| g == cargo))
                && !self.loads(data, source, id, cargo).is_empty()
        })
    }

    pub fn cargo_from(&self, data: &Data, roads: &Roads, distances: &Distances, source: &str) -> Vec<CargoOption> {
        let Some((company, _)) = self.company(data, source) else { return Vec::new() };
        let estimates = roads.from(source);
        company
            .ships
            .iter()
            .filter(|id| self.writable(data, id))
            .filter(|id| self.reachable(data, &estimates, distances, source, id).next().is_some())
            .map(|id| CargoOption { id: id.clone(), name: data.cargo[id].name.clone(), bodies: data.cargo[id].bodies.clone() })
            .collect()
    }

    pub fn targets(&self, data: &Data, roads: &Roads, distances: &Distances, source: &str, cargo: &str) -> Vec<Target> {
        if self.shipped(data, source, cargo).is_none() {
            return Vec::new();
        }
        let estimates = roads.from(source);
        self.reachable(data, &estimates, distances, source, cargo)
            .filter_map(|(id, km, exact)| Some(Target { place: self.place(data, id)?, km, exact }))
            .collect()
    }

    /// Takers no farther than the cargo may travel, with the distance and whether it comes from the game.
    fn reachable<'a>(
        &'a self,
        data: &'a Data,
        estimates: &'a HashMap<&str, u32>,
        distances: &'a Distances,
        source: &'a str,
        cargo: &'a str,
    ) -> impl Iterator<Item = (&'a str, Option<u32>, bool)> + 'a {
        let limit = data.cargo.get(cargo).map_or(0, |c| c.max_distance);
        self.takers(data, source, cargo).filter_map(move |id| {
            let known = distances.get(source, id).map(|d| d.km);
            let km = known.or_else(|| estimates.get(id).copied());
            (limit == 0 || km.is_none_or(|km| km <= limit)).then_some((id, km, known.is_some()))
        })
    }

    fn shipped<'a>(&self, data: &'a Data, source: &str, cargo: &str) -> Option<&'a Cargo> {
        let (company, _) = self.company(data, source)?;
        company.ships.iter().any(|g| g == cargo).then(|| self.cargo(data, cargo))?
    }

    /// Trailers that can carry the cargo between the two companies, with the load the game would give them.
    pub fn loads(&self, data: &Data, source: &str, target: &str, cargo: &str) -> Vec<Load> {
        let (Some(goods), Some((_, from)), Some((_, to))) = (self.cargo(data, cargo), self.company(data, source), self.company(data, target)) else {
            return Vec::new();
        };
        let allowed = |t: &&Trailer| {
            goods.bodies.contains(&t.body)
                && self.owns(&t.dlc)
                && t.oversize.is_none_or(|o| o == goods.oversize)
                && (t.countries.is_empty() || [from, to].iter().all(|c| t.countries.iter().any(|a| a == c)))
        };
        data.trailers
            .iter()
            .filter(allowed)
            .filter_map(|t| {
                let units = units(t, goods, [from, to].iter().filter_map(|c| data.countries.get(*c)));
                (units > 0).then(|| Load {
                    variant: t.variant.clone(),
                    definition: t.definition.clone(),
                    body: t.body.clone(),
                    chain: t.chain.clone(),
                    axles: t.axles,
                    units,
                    mass: (f64::from(units) * goods.mass).round() as u32,
                })
            })
            .collect()
    }

    /// The distance a job gets: known from an offer of the game, otherwise the player's.
    fn job_distance(&self, distances: &Distances, job: &NewJob) -> Result<Distance, String> {
        if let Some(known) = distances.get(&job.source, &job.target) {
            return Ok(known);
        }
        let km = job.km.filter(|km| (1..=MAX_DISTANCE_KM).contains(km)).ok_or(format!("Vzdálenost musí být 1–{MAX_DISTANCE_KM} km."))?;
        Ok(Distance { km, ferry_time: 0, ferry_price: 0 })
    }

    /// The save with the job in an empty slot of the source company, or in place of its offer that expires first.
    pub fn with_job(&self, data: &Data, distances: &Distances, job: &NewJob) -> Result<Written, String> {
        let goods = self.shipped(data, &job.source, &job.cargo).ok_or("Tahle firma vybraný náklad neodesílá.")?;
        if !self.takers(data, &job.source, &job.cargo).any(|id| id == job.target) {
            return Err("Cílová firma vybraný náklad nepřijímá.".into());
        }
        let load = self
            .loads(data, &job.source, &job.target, &job.cargo)
            .into_iter()
            .find(|l| l.variant == job.variant && l.definition == job.definition)
            .ok_or("S tímhle návěsem vybraný náklad vézt nejde.")?;
        if job.urgency > 2 {
            return Err("Naléhavost musí být 0–2.".into());
        }
        let distance = self.job_distance(distances, job)?;
        if goods.max_distance > 0 && distance.km > goods.max_distance {
            return Err(format!("Tenhle náklad hra vozí nejvýš {} km.", goods.max_distance));
        }
        let slot = self.companies[&job.source]
            .slots
            .iter()
            .min_by_key(|s| (s.cargo.is_some(), s.expires))
            .ok_or("Výchozí firma nemá v savu místo pro nabídku.")?;
        let expires = self.game_time + HOLD_MINUTES;

        let body = job_body(&slot.name).captures(&self.text).and_then(|c| c.get(1)).ok_or("Nabídka v savu chybí.")?;
        let truck = self.trucks.get(&goods.overweight).ok_or("V savu není tahač, který hra k takovému nákladu dává. Zkus novější save.")?;
        let new_body = format!(
            " target: \"{}\"\n expiration_time: {expires}\n urgency: {}\n shortest_distance_km: {}\n ferry_time: {}\n ferry_price: {}\n \
             cargo: cargo.{}\n company_truck: {truck}\n trailer_variant: trailer.{}\n trailer_definition: trailer_def.{}\n \
             units_count: {}\n fill_ratio: 1\n trailer_place: 0\n",
            job.target, job.urgency, distance.km, distance.ferry_time, distance.ferry_price, job.cargo, load.variant, load.definition, load.units
        );
        let mut text = format!("{}{new_body}{}", &self.text[..body.start()], &self.text[body.end()..]);
        let event = event_time(&job.source, slot.index).captures(&text).and_then(|c| c.get(1)).map(|m| m.range());
        text.replace_range(event.ok_or("Nabídce v savu chybí událost.")?, &expires.to_string());
        Ok(Written { text: sort_event_queue(&text)?, km: distance.km, expires })
    }
}

pub struct Written {
    pub text: String,
    pub km: u32,
    pub expires: u64,
}

/// 0 when the trailer does not carry even one unit.
fn units<'a>(trailer: &Trailer, cargo: &Cargo, countries: impl Iterator<Item = &'a Country>) -> u32 {
    if trailer.chain.is_none() {
        return WHOLE_LOAD;
    }
    let mut payload = trailer.limit - trailer.mass;
    // Overweight cargo goes on a special permit.
    if !cargo.overweight {
        for limits in countries.map(|c| &c.mass_limits) {
            if let Some(limit) = limits.get(trailer.axles + TRUCK_AXLES - 2).or(limits.last()) {
                payload = payload.min(limit - TRUCK_MASS - trailer.mass);
            }
        }
    }
    ((trailer.volume / cargo.volume).min(payload / cargo.mass) + 1e-6).max(0.0) as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    const DATA: &str = r#"{
        "companies": {
            "mine": {"name": "Mine", "cities": ["alpha", "beta"], "ships": ["ore", "crane", "tractor", "sheep"], "takes": []},
            "mill": {"name": "Mill", "cities": ["alpha", "beta", "gamma"], "ships": [], "takes": ["ore", "crane", "sheep"]},
            "shop": {"name": "Shop", "cities": ["beta"], "ships": [], "takes": ["tractor"]}
        },
        "cities": {
            "alpha": {"name": "Alpha", "country": "north"},
            "beta": {"name": "Beta", "country": "south"},
            "gamma": {"name": "Gamma", "country": "north"}
        },
        "countries": {
            "north": {"name": "North", "massLimits": [18000, 27000, 45000]},
            "south": {"name": "South", "massLimits": [18000, 27000, 36000]}
        },
        "cargo": {
            "ore": {"name": "Ruda", "bodies": ["dumper"], "volume": 1, "mass": 1000, "overweight": false, "oversize": false, "maxDistance": 0, "dlc": null},
            "crane": {"name": "Jeřáb", "bodies": ["lowboy"], "volume": 10, "mass": 40000, "overweight": true, "oversize": true, "maxDistance": 0, "dlc": null},
            "tractor": {"name": "Traktor", "bodies": ["lowboy"], "volume": 10, "mass": 9000, "overweight": false, "oversize": false, "maxDistance": 0, "dlc": "ats_farm"},
            "sheep": {"name": "Ovce", "bodies": ["livestock"], "volume": 1, "mass": 100, "overweight": false, "oversize": false, "maxDistance": 600, "dlc": null}
        },
        "trailers": [
            {"variant": "dump", "definition": "dump.single", "body": "dumper", "chain": "single", "volume": 30, "mass": 6000, "limit": 35000, "axles": 2, "countries": [], "oversize": null, "dlc": null},
            {"variant": "dump_n", "definition": "dump.double", "body": "dumper", "chain": "double", "volume": 60, "mass": 9000, "limit": 60000, "axles": 5, "countries": ["north"], "oversize": null, "dlc": null},
            {"variant": "low", "definition": "low.single", "body": "lowboy", "chain": "single", "volume": 90, "mass": 8000, "limit": 60000, "axles": 3, "countries": [], "oversize": false, "dlc": null},
            {"variant": "low_os", "definition": "low.single", "body": "lowboy", "chain": "single", "volume": 90, "mass": 8000, "limit": 60000, "axles": 3, "countries": [], "oversize": true, "dlc": null},
            {"variant": "low_weak", "definition": "low.weak", "body": "lowboy", "chain": "single", "volume": 90, "mass": 8000, "limit": 20000, "axles": 3, "countries": [], "oversize": null, "dlc": null},
            {"variant": "pens", "definition": "pens", "body": "livestock", "chain": null, "volume": 1, "mass": 1, "limit": 2, "axles": 2, "countries": [], "oversize": null, "dlc": null}
        ]
    }"#;

    const ROADS: &str = r#"{
        "companies": {"mine.alpha": [0], "mill.alpha": [1], "mill.beta": [2], "mill.gamma": [3], "shop.beta": [2]},
        "roads": [[1, 5000, 2, 900000], [2, 500400], [], []]
    }"#;

    const INFO: &str = "SiiNunit\n{\nsave_container : _a {\n name: \"\"\n file_time: 1700000000\n dependencies: 1\n dependencies[0]: \"dlc|ats_nevada|DLC - Nevada\"\n}\n}\n";

    fn company(id: &str, offers: &[&str]) -> String {
        let slots: String = offers.iter().enumerate().map(|(i, o)| format!(" job_offer[{i}]: {o}\n")).collect();
        format!("company : company.volatile.{id} {{\n job_offer: {}\n{slots} discovered: true\n}}\n\n", offers.len())
    }

    fn offer(name: &str, target: &str, cargo: &str, km: u32, expires: &str) -> String {
        let truck = if cargo == "cargo.crane" { format!("\"heavy/truck_{name}\"") } else { format!("truck_{name}") };
        format!(
            "job_offer_data : {name} {{\n target: \"{target}\"\n expiration_time: {expires}\n urgency: 1\n shortest_distance_km: {km}\n ferry_time: 0\n \
             ferry_price: 0\n cargo: {cargo}\n company_truck: {truck}\n trailer_variant: null\n trailer_definition: null\n units_count: 0\n \
             fill_ratio: 1\n trailer_place: 0\n}}\n\n"
        )
    }

    fn event(name: &str, company: &str, index: usize, time: u64) -> String {
        format!("economy_event : {name} {{\n time: {time}\n unit_link: company.volatile.{company}\n param: {index}\n}}\n\n")
    }

    fn save_text() -> String {
        let mut text = String::from("SiiNunit\n{\neconomy : _e {\n game_time: 1000\n}\n\n");
        text += &company("mine.alpha", &["full", "empty", "orphan"]);
        text += &company("mine.beta", &["late", "soon"]);
        for id in ["mill.alpha", "mill.beta", "mill.gamma", "shop.beta", "old.alpha"] {
            text += &company(id, &[]);
        }
        text += &offer("full", "mill.beta", "cargo.ore", 640, "1200");
        text += &offer("empty", "", "null", 0, "nil");
        text += &offer("orphan", "", "null", 0, "nil");
        text += &offer("late", "mill.alpha", "cargo.ore", 650, "1900");
        text += &offer("soon", "mill.gamma", "cargo.crane", 700, "1100");
        text += &event("e1", "mine.beta", 1, 1100);
        text += &event("e2", "mine.alpha", 0, 1200);
        text += &event("e3", "mine.alpha", 1, 1300);
        text += &event("e4", "mine.beta", 0, 1900);
        text + "economy_event_queue : _q {\n data: 4\n data[0]: e1\n data[1]: e2\n data[2]: e3\n data[3]: e4\n}\n\n}\n"
    }

    fn sample() -> (Data, FreightSave) {
        let data: Data = serde_json::from_str(DATA).unwrap();
        let save = FreightSave::parse(save_text(), INFO).unwrap();
        (data, save)
    }

    fn job() -> NewJob {
        NewJob {
            source: "mine.alpha".into(),
            target: "mill.gamma".into(),
            cargo: "ore".into(),
            variant: "dump_n".into(),
            definition: "dump.double".into(),
            urgency: 2,
            km: Some(320),
        }
    }

    fn block(text: &str, name: &str) -> String {
        job_body(name).captures(text).unwrap()[1].to_string()
    }

    fn ids(options: &[CargoOption]) -> Vec<&str> {
        options.iter().map(|c| c.id.as_str()).collect()
    }

    #[test]
    fn offers_only_what_the_company_ships_and_the_player_owns() {
        let (data, save) = sample();
        assert_eq!((save.game_time, save.saved_at), (1000, 1_700_000_000));
        let (roads, none): (Roads, _) = (serde_json::from_str(ROADS).unwrap(), Distances::default());
        assert_eq!(save.sources(&data).iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), ["mine.alpha", "mine.beta"]);
        // The tractor needs a DLC the save does not list.
        assert_eq!(ids(&save.cargo_from(&data, &roads, &none, "mine.alpha")), ["ore", "crane", "sheep"]);
        let owner = FreightSave::parse(save_text(), &INFO.replace("dlc|ats_nevada", "rdlc|ats_farm")).unwrap();
        assert_eq!(ids(&owner.cargo_from(&data, &roads, &none, "mine.alpha")), ["ore", "crane", "tractor", "sheep"]);
    }

    #[test]
    fn targets_take_the_cargo_and_prefer_the_games_distance() {
        let (data, save) = sample();
        let roads: Roads = serde_json::from_str(ROADS).unwrap();
        let mut distances = Distances::default();
        distances.learn(save.offers(), save.saved_at);
        let targets = |cargo| -> Vec<(String, Option<u32>, bool)> {
            save.targets(&data, &roads, &distances, "mine.alpha", cargo).into_iter().map(|t| (t.place.id, t.km, t.exact)).collect()
        };
        assert_eq!(
            targets("ore"),
            [("mill.alpha".into(), Some(5), false), ("mill.beta".into(), Some(640), true), ("mill.gamma".into(), None, false)]
        );
        // Sheep travel 600 km at most.
        assert_eq!(targets("sheep"), [("mill.alpha".into(), Some(5), false), ("mill.gamma".into(), None, false)]);
        assert!(targets("tractor").is_empty());
    }

    #[test]
    fn hides_cargo_without_a_truck_for_it() {
        let data: Data = serde_json::from_str(DATA).unwrap();
        let roads: Roads = serde_json::from_str(ROADS).unwrap();
        let save = FreightSave::parse(save_text().replace("heavy/", ""), INFO).unwrap();
        assert_eq!(ids(&save.cargo_from(&data, &roads, &Distances::default(), "mine.alpha")), ["ore", "sheep"]);
    }

    #[test]
    fn tells_depots_of_one_company_in_a_city_apart() {
        let data: Data = serde_json::from_str(&DATA.replace("\"name\": \"Shop\"", "\"name\": \"Mill\"")).unwrap();
        let save = FreightSave::parse(save_text(), INFO).unwrap();
        let depot = |id| save.place(&data, id).unwrap().depot;
        assert_eq!((depot("mill.beta"), depot("shop.beta"), depot("mill.alpha")), (Some("mill".into()), Some("shop".into()), None));
    }

    #[test]
    fn hides_cargo_that_may_not_travel_as_far_as_its_takers() {
        let (data, save) = sample();
        let roads: Roads = serde_json::from_str(&ROADS.replace("[1, 5000, 2, 900000]", "[1, 601000, 3, 700000]")).unwrap();
        assert_eq!(ids(&save.cargo_from(&data, &roads, &Distances::default(), "mine.alpha")), ["ore", "crane"]);
    }

    #[test]
    fn estimate_is_the_shortest_way() {
        let roads: Roads = serde_json::from_str(ROADS).unwrap();
        let from = roads.from("mine.alpha");
        assert_eq!((from["mill.alpha"], from["mill.beta"], from.get("mill.gamma")), (5, 505, None));
        assert!(roads.from("unknown.alpha").is_empty());
    }

    #[test]
    fn loads_follow_bodies_states_and_weight_limits() {
        let (data, save) = sample();
        let loads = |target, cargo| -> Vec<(String, u32)> {
            save.loads(&data, "mine.alpha", target, cargo).into_iter().map(|l| (l.variant, l.units)).collect()
        };
        // 36 t in the south − 10 t truck − 6 t trailer; the double is allowed only in the north.
        assert_eq!(loads("mill.beta", "ore"), [("dump".into(), 20)]);
        assert_eq!(loads("mill.gamma", "ore"), [("dump".into(), 29), ("dump_n".into(), 26)]);
        // Overweight cargo ignores state limits, the weak trailer cannot carry it at all.
        assert_eq!(loads("mill.beta", "crane"), [("low_os".into(), 1)]);
        assert_eq!(loads("mill.beta", "sheep"), [("pens".into(), 100)]);
    }

    #[test]
    fn writes_the_job_into_the_empty_slot() {
        let (data, save) = sample();
        let written = save.with_job(&data, &Distances::default(), &job()).unwrap();
        assert_eq!(written.expires, 1000 + HOLD_MINUTES);
        let body = block(&written.text, "empty");
        assert_eq!(
            body,
            " target: \"mill.gamma\"\n expiration_time: 5320\n urgency: 2\n shortest_distance_km: 320\n ferry_time: 0\n ferry_price: 0\n \
             cargo: cargo.ore\n company_truck: truck_full\n trailer_variant: trailer.dump_n\n trailer_definition: trailer_def.dump.double\n \
             units_count: 26\n fill_ratio: 1\n trailer_place: 0\n"
        );
        assert_eq!(&event_time("mine.alpha", 1).captures(&written.text).unwrap()[1], "5320");
        assert!(written.text.contains(" data[0]: e1\n data[1]: e2\n data[2]: e4\n data[3]: e3\n"));
        for untouched in ["full", "orphan", "late", "soon"] {
            assert_eq!(block(&written.text, untouched), block(&save.text, untouched), "{untouched}");
        }
    }

    #[test]
    fn replaces_the_offer_that_expires_first_and_uses_a_heavy_truck() {
        let (data, save) = sample();
        let crane = NewJob {
            source: "mine.beta".into(),
            target: "mill.alpha".into(),
            cargo: "crane".into(),
            variant: "low_os".into(),
            definition: "low.single".into(),
            ..job()
        };
        let text = save.with_job(&data, &Distances::default(), &crane).unwrap().text;
        assert!(block(&text, "soon").contains(" target: \"mill.alpha\"\n"));
        assert!(block(&text, "soon").contains(" company_truck: \"heavy/truck_soon\"\n"));
        assert_eq!(block(&text, "late"), block(&save.text, "late"));

        let without_heavy = FreightSave::parse(save_text().replace("heavy/", ""), INFO).unwrap();
        assert!(without_heavy.with_job(&data, &Distances::default(), &crane).is_err());
    }

    #[test]
    fn known_distance_wins_over_the_players() {
        let (data, save) = sample();
        let mut distances = Distances::default();
        let known = Offer {
            source: "mine.alpha".into(),
            target: "mill.gamma".into(),
            distance: Distance { km: 333, ferry_time: 18, ferry_price: 40 },
            expires: 1,
        };
        distances.learn(&[known], 1);
        let body = block(&save.with_job(&data, &distances, &job()).unwrap().text, "empty");
        assert!(body.contains(" shortest_distance_km: 333\n ferry_time: 18\n ferry_price: 40\n"));
    }

    #[test]
    fn rejects_what_the_game_does_not_have() {
        let (data, save) = sample();
        let cases = [
            ("not shipped", NewJob { source: "mill.alpha".into(), ..job() }),
            ("unknown source", NewJob { source: "mine.gamma".into(), ..job() }),
            ("cargo without its DLC", NewJob { cargo: "tractor".into(), target: "shop.beta".into(), variant: "low".into(), definition: "low.single".into(), ..job() }),
            ("not accepted", NewJob { target: "shop.beta".into(), ..job() }),
            ("target missing in the game", NewJob { target: "old.alpha".into(), ..job() }),
            ("same company", NewJob { target: "mine.alpha".into(), ..job() }),
            ("trailer of another body", NewJob { variant: "low".into(), definition: "low.single".into(), ..job() }),
            ("trailer not allowed in the state", NewJob { target: "mill.beta".into(), ..job() }),
            ("injected target", NewJob { target: "mill.gamma\"\n urgency: 0".into(), ..job() }),
            ("urgency", NewJob { urgency: 3, ..job() }),
            ("no distance", NewJob { km: None, ..job() }),
            ("zero distance", NewJob { km: Some(0), ..job() }),
            ("huge distance", NewJob { km: Some(MAX_DISTANCE_KM + 1), ..job() }),
            ("too far for the cargo", NewJob { cargo: "sheep".into(), variant: "pens".into(), definition: "pens".into(), km: Some(601), ..job() }),
        ];
        for (name, job) in cases {
            assert!(save.with_job(&data, &Distances::default(), &job).is_err(), "{name}");
        }
    }

    #[test]
    fn bundled_data_is_consistent() {
        let (data, roads) = (data(), roads());
        assert!(roads.roads.iter().all(|r| r.len() % 2 == 0 && r.iter().step_by(2).all(|&s| s < roads.roads.len())));
        assert!(roads.companies.values().flatten().all(|&s| s < roads.roads.len()));
        for c in data.companies.values() {
            assert!(c.cities.iter().all(|city| data.countries.contains_key(&data.cities[city].country)), "{}", c.name);
            assert!(c.ships.iter().chain(&c.takes).all(|g| data.cargo.contains_key(g)), "{}", c.name);
        }
        assert!(data.countries.values().all(|c| !c.mass_limits.is_empty()));
    }
}
