//! Freight market of both games: which jobs the game's own rules allow and writing one into a save.
use crate::distances::{Distance, Distances};
use crate::save::{read_sii, sort_event_queue, HOLD_MINUTES};
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap, HashMap, HashSet};
use std::path::Path;
use std::sync::OnceLock;

/// The game counts a two-axle truck of 10 t into the state weight limits, its offers fit that.
const TRUCK_MASS: f64 = 10_000.0;
const TRUCK_AXLES: usize = 2;
/// Trailers made for a single cargo carry this many units, less only when a weight limit says so.
const WHOLE_LOAD: f64 = 100.0;
const MAX_DISTANCE_KM: u32 = 10_000;
/// A day with sleep, about 500 miles: a job waits that much longer for every such part of the jobs before it.
const KM_PER_DAY: u32 = 800;
const DAY_MINUTES: u32 = 24 * 60;
/// The game does not always sail the shortest way: a minute on board counted as this many metres fits most of its offers.
const FERRY_MINUTE_METRES: usize = 1000;

#[derive(Deserialize, Clone, Copy, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum Game {
    Eut2,
    Ats,
}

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
    /// From, to, minutes and price.
    #[serde(default)]
    ferries: Vec<(usize, usize, u32, u32)>,
}

#[derive(Clone, Copy, Default)]
struct Way {
    metres: usize,
    ferry_time: u32,
    ferry_price: u32,
}

pub fn cargo_ids(game: Game) -> impl Iterator<Item = &'static String> {
    data(game).cargo.keys()
}

pub fn data(game: Game) -> &'static Data {
    static EUT2: OnceLock<Data> = OnceLock::new();
    static ATS: OnceLock<Data> = OnceLock::new();
    match game {
        Game::Eut2 => EUT2.get_or_init(|| serde_json::from_str(include_str!("../data/eut2-freight.json")).expect("eut2-freight.json")),
        Game::Ats => ATS.get_or_init(|| serde_json::from_str(include_str!("../data/ats-freight.json")).expect("ats-freight.json")),
    }
}

pub fn roads(game: Game) -> &'static Roads {
    static EUT2: OnceLock<Roads> = OnceLock::new();
    static ATS: OnceLock<Roads> = OnceLock::new();
    match game {
        Game::Eut2 => EUT2.get_or_init(|| serde_json::from_str(include_str!("../data/eut2-roads.json")).expect("eut2-roads.json")),
        Game::Ats => ATS.get_or_init(|| serde_json::from_str(include_str!("../data/ats-roads.json")).expect("ats-roads.json")),
    }
}

impl Roads {
    /// The way from a company to every company that can be reached; like in the game, its length leaves the ferries out.
    fn from(&self, source: &str) -> HashMap<&str, Distance> {
        let mut costs = vec![usize::MAX; self.roads.len()];
        let mut ways = vec![Way::default(); self.roads.len()];
        let mut ferries: HashMap<usize, Vec<_>> = HashMap::new();
        for &(from, to, time, price) in &self.ferries {
            ferries.entry(from).or_default().push((to, time, price));
        }
        let mut heap = BinaryHeap::new();
        for &state in self.companies.get(source).into_iter().flatten() {
            costs[state] = 0;
            heap.push(Reverse((0, state)));
        }
        while let Some(Reverse((cost, state))) = heap.pop() {
            if cost > costs[state] {
                continue;
            }
            let way = ways[state];
            let roads = self.roads[state].chunks_exact(2).map(|r| (r[0], r[1], Way { metres: way.metres + r[1], ..way }));
            let sailings = ferries.get(&state).into_iter().flatten().map(|&(to, time, price)| {
                (to, time as usize * FERRY_MINUTE_METRES, Way { ferry_time: way.ferry_time + time, ferry_price: way.ferry_price + price, ..way })
            });
            for (to, length, way) in roads.chain(sailings) {
                let next = cost + length;
                if next < costs[to] {
                    costs[to] = next;
                    ways[to] = way;
                    heap.push(Reverse((next, to)));
                }
            }
        }
        self.companies
            .iter()
            .filter_map(|(company, states)| {
                let nearest = states.iter().copied().filter(|&s| costs[s] != usize::MAX).min_by_key(|&s| costs[s])?;
                let Way { metres, ferry_time, ferry_price } = ways[nearest];
                Some((company.as_str(), Distance { km: (metres as f64 / 1000.0).round().max(1.0) as u32, ferry_time, ferry_price }))
            })
            .collect()
    }
}

/// A company in a city; `id` is `<company>.<city>` as the save writes it.
#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Place {
    pub id: String,
    pub company: String,
    /// Set when the company has more depots in the city, all under the same name.
    pub depot: Option<String>,
    pub city: String,
    pub state: String,
    pub discovered: bool,
    /// How many jobs can be written there at once.
    pub slots: usize,
    /// Whether the player has already loaded or unloaded a delivered job there.
    pub loaded: bool,
    pub unloaded: bool,
    /// Not to be offered: skipped as done, or a dead end.
    pub hidden: bool,
    /// Whatever the player would choose from there is skipped.
    pub dead_end: bool,
}

#[derive(Serialize, Debug, PartialEq)]
pub struct CargoOption {
    pub id: String,
    pub name: String,
    pub bodies: Vec<String>,
    pub carried: bool,
    /// Another cargo of the game has the same name.
    pub namesake: bool,
    pub hidden: bool,
}

/// What the player has already done and does not want to be offered.
#[derive(Deserialize, Clone, Copy, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Skip {
    pub skip_visited: bool,
    pub skip_carried: bool,
}

#[derive(Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Target {
    #[serde(flatten)]
    pub place: Place,
    /// None when no road leads there.
    pub km: Option<u32>,
    /// The distance comes from an offer of the game, otherwise it is an estimate from the map.
    pub exact: bool,
    /// Minutes on ferries along the way.
    pub ferry_time: u32,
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
    /// The player's own distance; without it the game's one is used, or an estimate from the map.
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
    history: History,
}

/// Companies and cargo of the delivered jobs.
#[derive(Default)]
struct History {
    sources: HashSet<String>,
    targets: HashSet<String>,
    cargo: HashSet<String>,
}

impl History {
    fn parse(text: &str) -> Self {
        let mut history = History::default();
        for entry in re(r"(?ms)^delivery_log_entry : \S+ \{\n(.*?)^\}").captures_iter(text) {
            let params = fields(entry.get(1).unwrap().as_str());
            let param = |i: usize| params.get(format!("params[{i}]").as_str()).map_or("", |v| v.trim_matches('"'));
            // A free roam entry has no cargo.
            let (Some(source), Some(target), Some(cargo)) =
                (param(1).strip_prefix("company.volatile."), param(2).strip_prefix("company.volatile."), param(3).strip_prefix("cargo."))
            else {
                continue;
            };
            history.sources.insert(source.to_string());
            history.targets.insert(target.to_string());
            history.cargo.insert(cargo.to_string());
        }
        history
    }
}

/// The distance between the companies and whether it comes from the game; without a road there is none.
fn distance_to(estimates: &HashMap<&str, Distance>, distances: &Distances, source: &str, target: &str) -> (Option<Distance>, bool) {
    match distances.get(source, target) {
        Some(known) => (Some(known), true),
        None => (estimates.get(target).copied(), false),
    }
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

pub fn open(save_dir: &Path, game: Game) -> Result<FreightSave, String> {
    let save = FreightSave::parse(read_sii(&save_dir.join("game.sii"))?, &read_sii(&save_dir.join("info.sii"))?)?;
    save.check_game(game)?;
    Ok(save)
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
        Ok(FreightSave { game_time, saved_at, dlcs, companies, offers, trucks, history: History::parse(&text), text })
    }

    /// Distances of the other game must not get into the database.
    fn check_game(&self, game: Game) -> Result<(), String> {
        let data = data(game);
        if self.companies.is_empty() || self.companies.keys().any(|id| self.company(data, id).is_some()) {
            return Ok(());
        }
        let name = match game {
            Game::Eut2 => "Euro Truck Simulatoru 2",
            Game::Ats => "American Truck Simulatoru",
        };
        Err(format!("V savu není žádná firma z {name}, zkontroluj složku v Nastavení."))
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
            slots: self.companies[id].slots.len(),
            loaded: self.history.sources.contains(id),
            unloaded: self.history.targets.contains(id),
            hidden: false,
            dead_end: false,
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

    fn skips_place(&self, skip: Skip, id: &str) -> bool {
        skip.skip_visited && (self.history.sources.contains(id) || self.history.targets.contains(id))
    }

    fn skips_cargo(&self, skip: Skip, cargo: &str) -> bool {
        skip.skip_carried && self.history.cargo.contains(cargo)
    }

    /// Companies a job can start from; hidden are those where nothing is left after skipping.
    pub fn sources(&self, data: &Data, roads: &Roads, distances: &Distances, skip: Skip) -> Vec<Place> {
        let mut takers: HashMap<&str, Vec<&str>> = HashMap::new();
        for id in self.companies.keys().filter(|id| !self.skips_place(skip, id)) {
            for cargo in self.company(data, id).map(|(c, _)| &c.takes).into_iter().flatten() {
                takers.entry(cargo).or_default().push(id);
            }
        }
        let with_slot = self.companies.iter().filter(|(_, c)| !c.slots.is_empty());
        with_slot
            .filter_map(|(id, _)| {
                let goods: Vec<&String> = self.company(data, id)?.0.ships.iter().filter(|g| self.writable(data, g)).collect();
                let mut place = (!goods.is_empty()).then(|| self.place(data, id))??;
                // The way is needed only for the few cargoes with a distance limit.
                let estimates = OnceLock::new();
                let leads = |cargo: &str, target: &str| {
                    let limited = data.cargo.get(cargo).is_some_and(|c| c.max_distance > 0);
                    let km = limited.then(|| distance_to(estimates.get_or_init(|| roads.from(id)), distances, id, target).0).flatten();
                    self.delivers(data, id, target, cargo, km.map(|d| d.km))
                };
                place.dead_end = !goods
                    .iter()
                    .filter(|g| !self.skips_cargo(skip, g))
                    .any(|g| takers.get(g.as_str()).into_iter().flatten().any(|t| leads(g, t)));
                place.hidden = place.dead_end || self.skips_place(skip, id);
                Some(place)
            })
            .collect()
    }

    /// Whether the game has a job with the cargo between the companies, `km` apart when that is known.
    fn delivers(&self, data: &Data, source: &str, target: &str, cargo: &str, km: Option<u32>) -> bool {
        let limit = data.cargo.get(cargo).map_or(0, |c| c.max_distance);
        target != source
            && (limit == 0 || km.is_none_or(|km| km <= limit))
            && self.company(data, target).is_some_and(|(c, _)| c.takes.iter().any(|g| g == cargo))
            && !self.loads(data, source, target, cargo).is_empty()
    }

    /// Cargo the company ships, with `target` only what can go there.
    pub fn cargo_from(&self, data: &Data, roads: &Roads, distances: &Distances, source: &str, target: Option<&str>, skip: Skip) -> Vec<CargoOption> {
        let Some((company, _)) = self.company(data, source) else { return Vec::new() };
        let estimates = roads.from(source);
        let targets: Vec<(&str, Option<u32>)> = match target {
            Some(id) => vec![(id, distance_to(&estimates, distances, source, id).0.map(|d| d.km))],
            None => self.companies.keys().map(|id| (id.as_str(), distance_to(&estimates, distances, source, id).0.map(|d| d.km))).collect(),
        };
        company
            .ships
            .iter()
            .filter(|id| self.writable(data, id))
            .filter_map(|id| {
                let mut taken = targets.iter().filter(|(t, km)| self.delivers(data, source, t, id, *km)).peekable();
                taken.peek()?;
                let left = target.is_some() || taken.any(|(t, _)| !self.skips_place(skip, t));
                Some(CargoOption {
                    id: id.clone(),
                    name: data.cargo[id].name.clone(),
                    bodies: data.cargo[id].bodies.clone(),
                    carried: self.history.cargo.contains(id),
                    namesake: data.cargo.iter().any(|(other, c)| other != id && c.name == data.cargo[id].name),
                    hidden: self.skips_cargo(skip, id) || !left,
                })
            })
            .collect()
    }

    /// Companies the cargo can go to, without `cargo` those that take anything the source ships.
    pub fn targets(&self, data: &Data, roads: &Roads, distances: &Distances, source: &str, cargo: Option<&str>, skip: Skip) -> Vec<Target> {
        let Some((company, _)) = self.company(data, source) else { return Vec::new() };
        let goods: Vec<&String> = company.ships.iter().filter(|g| cargo.is_none_or(|c| c == *g) && self.writable(data, g)).collect();
        let estimates = roads.from(source);
        self.companies
            .keys()
            .filter_map(|id| {
                let (distance, exact) = distance_to(&estimates, distances, source, id);
                let km = distance.map(|d| d.km);
                let mut taken = goods.iter().filter(|g| self.delivers(data, source, id, g, km)).peekable();
                taken.peek()?;
                let mut place = self.place(data, id)?;
                place.hidden = self.skips_place(skip, id) || !(cargo.is_some() || taken.any(|g| !self.skips_cargo(skip, g)));
                Some(Target { place, km, exact, ferry_time: distance.map_or(0, |d| d.ferry_time) })
            })
            .collect()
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

    /// The distance a job gets; the player's one keeps the ferries on the way.
    fn job_distance(&self, roads: &Roads, distances: &Distances, job: &NewJob) -> Result<Distance, String> {
        let way = distances.get(&job.source, &job.target).or_else(|| roads.from(&job.source).get(job.target.as_str()).copied());
        let km = job.km.or(way.map(|w| w.km)).ok_or("Vzdálenost neznáme, zadej ji ručně.")?;
        if !(1..=MAX_DISTANCE_KM).contains(&km) {
            return Err(format!("Vzdálenost musí být 1–{MAX_DISTANCE_KM} km."));
        }
        Ok(Distance { km, ..way.unwrap_or_default() })
    }

    /// The save with the jobs in the order they are to be driven, each in an empty slot of its source company or in place of its offer that expires first.
    pub fn with_jobs(&self, data: &Data, roads: &Roads, distances: &Distances, jobs: &[NewJob]) -> Result<Written, String> {
        if jobs.is_empty() {
            return Err("Není co zapsat.".into());
        }
        let mut expires = self.game_time + HOLD_MINUTES;
        let mut text = self.text.clone();
        let mut used = HashSet::new();
        let mut written = Vec::new();
        for (i, job) in jobs.iter().enumerate() {
            let distance = self
                .put_job(&mut text, &mut used, data, roads, distances, job, expires)
                .map_err(|e| if jobs.len() > 1 { format!("{}. zakázka: {e}", i + 1) } else { e })?;
            written.push(WrittenJob { km: distance.km, expires });
            expires += u64::from(days(&distance) * DAY_MINUTES);
        }
        Ok(Written { text: sort_event_queue(&text)?, jobs: written })
    }

    #[allow(clippy::too_many_arguments)]
    fn put_job<'a>(
        &'a self,
        text: &mut String,
        used: &mut HashSet<&'a str>,
        data: &Data,
        roads: &Roads,
        distances: &Distances,
        job: &NewJob,
        expires: u64,
    ) -> Result<Distance, String> {
        let goods = self.shipped(data, &job.source, &job.cargo).ok_or("Tahle firma vybraný náklad neodesílá.")?;
        if !self.delivers(data, &job.source, &job.target, &job.cargo, None) {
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
        let distance = self.job_distance(roads, distances, job)?;
        let known = distances.get(&job.source, &job.target).map_or(0, |d| d.km);
        if goods.max_distance > 0 && distance.km.max(known) > goods.max_distance {
            return Err(format!("Tenhle náklad hra vozí nejvýš {} km.", goods.max_distance));
        }
        let slot = self.companies[&job.source]
            .slots
            .iter()
            .filter(|s| !used.contains(s.name.as_str()))
            .min_by_key(|s| (s.cargo.is_some(), s.expires))
            .ok_or("Výchozí firma už nemá v savu místo pro další zakázku.")?;
        used.insert(&slot.name);
        let truck = self.trucks.get(&goods.overweight).ok_or("V savu není tahač, který hra k takovému nákladu dává. Zkus novější save.")?;
        let new_body = format!(
            " target: \"{}\"\n expiration_time: {expires}\n urgency: {}\n shortest_distance_km: {}\n ferry_time: {}\n ferry_price: {}\n \
             cargo: cargo.{}\n company_truck: {truck}\n trailer_variant: trailer.{}\n trailer_definition: trailer_def.{}\n \
             units_count: {}\n fill_ratio: 1\n trailer_place: 0\n",
            job.target, job.urgency, distance.km, distance.ferry_time, distance.ferry_price, job.cargo, load.variant, load.definition, load.units
        );
        let body = job_body(&slot.name).captures(text).and_then(|c| c.get(1)).map(|m| m.range()).ok_or("Nabídka v savu chybí.")?;
        text.replace_range(body, &new_body);
        let event = event_time(&job.source, slot.index).captures(text).and_then(|c| c.get(1)).map(|m| m.range());
        text.replace_range(event.ok_or("Nabídce v savu chybí událost.")?, &expires.to_string());
        Ok(distance)
    }
}

pub struct Written {
    pub text: String,
    pub jobs: Vec<WrittenJob>,
}

#[derive(Serialize, Debug, PartialEq)]
pub struct WrittenJob {
    pub km: u32,
    pub expires: u64,
}

/// Days a job takes, with the time on ferries.
fn days(distance: &Distance) -> u32 {
    (distance.km * DAY_MINUTES + distance.ferry_time * KM_PER_DAY).div_ceil(KM_PER_DAY * DAY_MINUTES)
}

/// 0 when the trailer does not carry even one unit.
fn units<'a>(trailer: &Trailer, cargo: &Cargo, countries: impl Iterator<Item = &'a Country>) -> u32 {
    let mut payload = trailer.limit - trailer.mass;
    // Overweight cargo goes on a special permit.
    if !cargo.overweight {
        for limits in countries.map(|c| &c.mass_limits) {
            if let Some(limit) = limits.get(trailer.axles + TRUCK_AXLES - 2).or(limits.last()) {
                payload = payload.min(limit - TRUCK_MASS - trailer.mass);
            }
        }
    }
    // The game keeps them in single precision, which decides about the last unit.
    let [room, volume, mass] = [trailer.volume, cargo.volume, cargo.mass].map(|v| f64::from(v as f32));
    let fits = if trailer.chain.is_none() { WHOLE_LOAD } else { room / volume };
    fits.min(payload / mass).max(0.0) as u32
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
            {"variant": "pens", "definition": "pens", "body": "livestock", "chain": null, "volume": 1, "mass": 1, "limit": 20001, "axles": 2, "countries": [], "oversize": null, "dlc": null}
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

    fn delivery(source: &str, target: &str, cargo: &str) -> String {
        let company = |id: &str| if id.is_empty() { String::new() } else { format!("company.volatile.{id}") };
        format!(
            "delivery_log_entry : _d {{\n params: 24\n params[1]: \"{}\"\n params[2]: \"{}\"\n params[3]: \"{cargo}\"\n}}\n\n",
            company(source),
            company(target)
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
        text += &delivery("mine.alpha", "mill.beta", "cargo.ore");
        text += &delivery("", "", "");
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

    fn write(save: &FreightSave, data: &Data, distances: &Distances, jobs: &[NewJob]) -> Result<Written, String> {
        save.with_jobs(data, &serde_json::from_str(ROADS).unwrap(), distances, jobs)
    }

    fn sources(data: &Data, save: &FreightSave, skip: Skip) -> Vec<Place> {
        save.sources(data, &serde_json::from_str(ROADS).unwrap(), &Distances::default(), skip)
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
        assert_eq!(sources(&data, &save, Skip::default()).iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), ["mine.alpha", "mine.beta"]);
        // The tractor needs a DLC the save does not list.
        assert_eq!(ids(&save.cargo_from(&data, &roads, &none, "mine.alpha", None, Skip::default())), ["ore", "crane", "sheep"]);
        let owner = FreightSave::parse(save_text(), &INFO.replace("dlc|ats_nevada", "rdlc|ats_farm")).unwrap();
        assert_eq!(ids(&owner.cargo_from(&data, &roads, &none, "mine.alpha", None, Skip::default())), ["ore", "crane", "tractor", "sheep"]);
    }

    #[test]
    fn targets_take_the_cargo_and_prefer_the_games_distance() {
        let (data, save) = sample();
        let roads: Roads = serde_json::from_str(ROADS).unwrap();
        let mut distances = Distances::default();
        distances.learn(save.offers(), save.saved_at);
        let targets = |cargo| -> Vec<(String, Option<u32>, bool)> {
            save.targets(&data, &roads, &distances, "mine.alpha", Some(cargo), Skip::default()).into_iter().map(|t| (t.place.id, t.km, t.exact)).collect()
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
    fn finds_cargo_for_a_target_chosen_first() {
        let (data, save) = sample();
        let roads: Roads = serde_json::from_str(ROADS).unwrap();
        let mut distances = Distances::default();
        distances.learn(save.offers(), save.saved_at);
        let targets = save.targets(&data, &roads, &distances, "mine.alpha", None, Skip::default());
        assert_eq!(targets.iter().map(|t| t.place.id.as_str()).collect::<Vec<_>>(), ["mill.alpha", "mill.beta", "mill.gamma"]);
        let to = |target| save.cargo_from(&data, &roads, &distances, "mine.alpha", Some(target), Skip::default());
        assert_eq!(ids(&to("mill.alpha")), ["ore", "crane", "sheep"]);
        // 640 km is too far for the sheep.
        assert_eq!(ids(&to("mill.beta")), ["ore", "crane"]);
        assert!(to("shop.beta").is_empty() && to("mine.alpha").is_empty() && to("old.alpha").is_empty());
    }

    #[test]
    fn hides_what_leads_only_to_things_already_done() {
        let data: Data = serde_json::from_str(DATA).unwrap();
        let roads: Roads = serde_json::from_str(ROADS).unwrap();
        // Done: mine.alpha, mill.beta, mill.gamma and the ore with the sheep.
        let done = delivery("mine.alpha", "mill.gamma", "cargo.sheep");
        let save = FreightSave::parse(save_text() + &done, INFO).unwrap();
        let none = Distances::default();
        let (visited, carried) = (Skip { skip_visited: true, ..Skip::default() }, Skip { skip_carried: true, ..Skip::default() });
        let targets = |cargo, skip| -> Vec<String> {
            let all = save.targets(&data, &roads, &none, "mine.alpha", cargo, skip);
            all.into_iter().filter(|t| !t.place.hidden).map(|t| t.place.id).collect()
        };
        let goods = |target, skip| -> Vec<String> {
            let all = save.cargo_from(&data, &roads, &none, "mine.alpha", target, skip);
            all.into_iter().filter(|c| !c.hidden).map(|c| c.id).collect()
        };
        assert_eq!(targets(None, visited), ["mill.alpha"]);
        assert_eq!(goods(None, carried), ["crane"]);
        // Without the heavy truck only the ore and the sheep are left, both done.
        let light = FreightSave::parse((save_text() + &done).replace("heavy/", ""), INFO).unwrap();
        let hidden = |skip| sources(&data, &light, skip).iter().map(|p| p.hidden).collect::<Vec<_>>();
        assert_eq!((hidden(Skip::default()), hidden(carried), hidden(visited)), (vec![false, false], vec![true, true], vec![true, false]));
        let dead_ends = |skip| sources(&data, &light, skip).iter().map(|p| p.dead_end).collect::<Vec<_>>();
        assert_eq!((dead_ends(carried), dead_ends(visited)), (vec![true, true], vec![false, false]));
        assert!(light.targets(&data, &roads, &none, "mine.alpha", None, carried).iter().all(|t| t.place.hidden));
        // A choice the player has made counts even when it is done.
        assert_eq!(targets(Some("ore"), carried), ["mill.alpha", "mill.beta", "mill.gamma"]);
        assert_eq!(goods(Some("mill.beta"), visited), ["ore", "crane", "sheep"]);
    }

    #[test]
    fn tells_what_the_player_has_already_driven() {
        let (data, save) = sample();
        let visits = |id| save.place(&data, id).map(|p| (p.loaded, p.unloaded)).unwrap();
        assert_eq!((visits("mine.alpha"), visits("mill.beta"), visits("mill.alpha")), ((true, false), (false, true), (false, false)));
        let roads: Roads = serde_json::from_str(ROADS).unwrap();
        let carried: Vec<_> =
            save.cargo_from(&data, &roads, &Distances::default(), "mine.alpha", None, Skip::default()).into_iter().map(|c| (c.id, c.carried)).collect();
        assert_eq!(carried, [("ore".to_string(), true), ("crane".to_string(), false), ("sheep".to_string(), false)]);
    }

    #[test]
    fn tells_cargo_of_the_same_name_apart() {
        let (_, save) = sample();
        // The tractor is not even offered, its DLC is missing.
        let data: Data = serde_json::from_str(&DATA.replace("Traktor", "Ruda")).unwrap();
        let roads: Roads = serde_json::from_str(ROADS).unwrap();
        let goods = save.cargo_from(&data, &roads, &Distances::default(), "mine.alpha", None, Skip::default());
        assert_eq!(goods.iter().map(|c| (c.id.as_str(), c.namesake)).collect::<Vec<_>>(), [("ore", true), ("crane", false), ("sheep", false)]);
    }

    #[test]
    fn hides_cargo_without_a_truck_for_it() {
        let data: Data = serde_json::from_str(DATA).unwrap();
        let roads: Roads = serde_json::from_str(ROADS).unwrap();
        let save = FreightSave::parse(save_text().replace("heavy/", ""), INFO).unwrap();
        assert_eq!(ids(&save.cargo_from(&data, &roads, &Distances::default(), "mine.alpha", None, Skip::default())), ["ore", "sheep"]);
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
        assert_eq!(ids(&save.cargo_from(&data, &roads, &Distances::default(), "mine.alpha", None, Skip::default())), ["ore", "crane"]);
    }

    #[test]
    fn estimate_is_the_shortest_way() {
        let roads: Roads = serde_json::from_str(ROADS).unwrap();
        let from = roads.from("mine.alpha");
        assert_eq!((from["mill.alpha"].km, from["mill.beta"].km, from.get("mill.gamma")), (5, 505, None));
        assert!(roads.from("unknown.alpha").is_empty());
    }

    const FERRY_ROADS: &str = r#"{
        "companies": {"mine.alpha": [0], "mill.gamma": [3]},
        "roads": [[1, 20000], [3, 400000], [3, 10000], []],
        "ferries": [[1, 2, 105, 404]]
    }"#;

    #[test]
    fn ferry_replaces_a_longer_way_by_road_and_its_length_is_left_out() {
        let way = |roads: &str| serde_json::from_str::<Roads>(roads).unwrap().from("mine.alpha")["mill.gamma"];
        assert_eq!(way(FERRY_ROADS), Distance { km: 30, ferry_time: 105, ferry_price: 404 });
        // Six hours on board are worse than 400 km.
        assert_eq!(way(&FERRY_ROADS.replace("105, 404", "400, 404")), Distance { km: 420, ferry_time: 0, ferry_price: 0 });
    }

    #[test]
    fn job_with_an_estimate_gets_its_ferry_and_the_next_one_waits_for_it() {
        let (data, save) = sample();
        let roads: Roads = serde_json::from_str(&FERRY_ROADS.replace("105, 404", "1600, 404").replace("[3, 400000]", "[]")).unwrap();
        let none = Distances::default();
        for (typed, km) in [(None, 30), (Some(50), 50)] {
            let first = NewJob { km: typed, ..job() };
            let written = save.with_jobs(&data, &roads, &none, &[first, job()]).unwrap();
            let expected = format!(" shortest_distance_km: {km}\n ferry_time: 1600\n ferry_price: 404\n");
            assert!(block(&written.text, "empty").contains(&expected), "{typed:?}");
            assert_eq!(written.jobs[1].expires - written.jobs[0].expires, 2 * u64::from(DAY_MINUTES));
        }
        let targets = save.targets(&data, &roads, &none, "mine.alpha", Some("ore"), Skip::default());
        assert_eq!(targets.iter().find(|t| t.place.id == "mill.gamma").map(|t| (t.km, t.ferry_time)), Some((Some(30), 1600)));
    }

    #[test]
    fn save_of_the_other_game_gets_no_job() {
        let id = |game: Game| data(game).companies.iter().find(|(_, c)| !c.ships.is_empty()).map(|(t, c)| format!("{t}.{}", c.cities[0])).unwrap();
        for (game, other) in [(Game::Eut2, Game::Ats), (Game::Ats, Game::Eut2)] {
            let text = save_text().replace("mine.alpha", &id(other));
            let save = FreightSave::parse(text, INFO).unwrap();
            assert!(save.check_game(game).is_err() && save.check_game(other).is_ok());
            let roads = roads(game);
            assert!(save.sources(data(game), roads, &Distances::default(), Skip::default()).is_empty());
            let job = NewJob { source: id(other), ..job() };
            assert!(save.with_jobs(data(game), roads, &Distances::default(), &[job]).is_err());
        }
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
        let mut heavy = data;
        heavy.cargo.get_mut("sheep").unwrap().mass = 250.0;
        let loads: Vec<u32> = save.loads(&heavy, "mine.alpha", "mill.beta", "sheep").iter().map(|l| l.units).collect();
        // The weight limit of the trailer holds for a whole load too.
        assert_eq!(loads, [80]);
    }

    #[test]
    fn writes_the_job_into_the_empty_slot() {
        let (data, save) = sample();
        let written = write(&save, &data, &Distances::default(), &[job().clone()]).unwrap();
        assert_eq!(written.jobs, [WrittenJob { km: 320, expires: 1000 + HOLD_MINUTES }]);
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
        let text = write(&save, &data, &Distances::default(), &[crane.clone()]).unwrap().text;
        assert!(block(&text, "soon").contains(" target: \"mill.alpha\"\n"));
        assert!(block(&text, "soon").contains(" company_truck: \"heavy/truck_soon\"\n"));
        assert_eq!(block(&text, "late"), block(&save.text, "late"));

        let without_heavy = FreightSave::parse(save_text().replace("heavy/", ""), INFO).unwrap();
        assert!(write(&without_heavy, &data, &Distances::default(), &[crane]).is_err());
    }

    #[test]
    fn distance_is_the_players_or_the_games_or_an_estimate() {
        let (data, save) = sample();
        let to = |target: &str, variant: &str, definition: &str, km| NewJob {
            target: target.into(),
            variant: variant.into(),
            definition: definition.into(),
            km,
            ..job()
        };
        let mut distances = Distances::default();
        let known = Offer {
            source: "mine.alpha".into(),
            target: "mill.gamma".into(),
            distance: Distance { km: 333, ferry_time: 18, ferry_price: 40 },
            expires: 1,
        };
        distances.learn(&[known], 1);
        for (name, job, expected) in [
            ("known", to("mill.gamma", "dump_n", "dump.double", None), " shortest_distance_km: 333\n ferry_time: 18\n ferry_price: 40\n"),
            ("edited", to("mill.gamma", "dump_n", "dump.double", Some(400)), " shortest_distance_km: 400\n ferry_time: 18\n ferry_price: 40\n"),
            ("estimate", to("mill.beta", "dump", "dump.single", None), " shortest_distance_km: 505\n ferry_time: 0\n ferry_price: 0\n"),
        ] {
            let body = block(&write(&save, &data, &distances, &[job]).unwrap().text, "empty");
            assert!(body.contains(expected), "{name}: {body}");
        }
    }

    #[test]
    fn writes_several_jobs_into_different_slots() {
        let (data, save) = sample();
        let second = NewJob { km: Some(801), ..job() };
        let third = NewJob { source: "mine.beta".into(), km: Some(50), variant: "dump".into(), definition: "dump.single".into(), ..job() };
        let written = write(&save, &data, &Distances::default(), &[job(), second.clone(), third]).unwrap();
        // One more day after 320 km, two more after 801 km.
        let day = |n| 5320 + n * u64::from(DAY_MINUTES);
        assert_eq!(
            written.jobs,
            [(320, day(0)), (801, day(1)), (50, day(3))].map(|(km, expires)| WrittenJob { km, expires })
        );
        for (slot, company, index, km, expires) in [("empty", "mine.alpha", 1, 320, day(0)), ("full", "mine.alpha", 0, 801, day(1)), ("soon", "mine.beta", 1, 50, day(3))] {
            let body = block(&written.text, slot);
            assert!(body.contains(&format!(" expiration_time: {expires}\n urgency: 2\n shortest_distance_km: {km}\n")), "{slot}: {body}");
            assert_eq!(event_time(company, index).captures(&written.text).unwrap()[1], expires.to_string());
        }
        assert!(written.text.contains(" data[0]: e4\n data[1]: e3\n data[2]: e2\n data[3]: e1\n"));

        let error = write(&save, &data, &Distances::default(), &[job(), second.clone(), second]).err().unwrap();
        assert!(error.starts_with("3. zakázka: "), "{error}");
        assert_eq!(sources(&data, &save, Skip::default())[0].slots, 2);
        assert!(write(&save, &data, &Distances::default(), &[]).is_err());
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
            ("no distance and no road", NewJob { km: None, ..job() }),
            ("zero distance", NewJob { km: Some(0), ..job() }),
            ("huge distance", NewJob { km: Some(MAX_DISTANCE_KM + 1), ..job() }),
            ("too far for the cargo", NewJob { cargo: "sheep".into(), variant: "pens".into(), definition: "pens".into(), km: Some(601), ..job() }),
        ];
        for (name, job) in cases {
            assert!(write(&save, &data, &Distances::default(), &[job.clone()]).is_err(), "{name}");
        }
    }

    #[test]
    fn typed_distance_does_not_bring_cargo_within_its_limit() {
        let (data, save) = sample();
        let sheep = NewJob { target: "mill.beta".into(), cargo: "sheep".into(), variant: "pens".into(), definition: "pens".into(), km: Some(500), ..job() };
        assert!(write(&save, &data, &Distances::default(), &[sheep.clone()]).is_ok());
        let mut distances = Distances::default();
        distances.learn(save.offers(), save.saved_at);
        assert!(write(&save, &data, &distances, &[sheep]).is_err());
    }

    #[test]
    fn bundled_data_is_consistent() {
        for game in [Game::Eut2, Game::Ats] {
            let (data, roads) = (data(game), roads(game));
            assert!(roads.roads.iter().all(|r| r.len() % 2 == 0 && r.iter().step_by(2).all(|&s| s < roads.roads.len())));
            assert!(roads.companies.values().flatten().all(|&s| s < roads.roads.len()));
            assert!(roads.ferries.iter().all(|f| f.0.max(f.1) < roads.roads.len()));
            for c in data.companies.values() {
                assert!(c.cities.iter().all(|city| data.countries.contains_key(&data.cities[city].country)), "{}", c.name);
                assert!(c.ships.iter().chain(&c.takes).all(|g| data.cargo.contains_key(g)), "{}", c.name);
            }
            assert!(data.countries.values().all(|c| !c.mass_limits.is_empty()));
        }
        assert!(!roads(Game::Eut2).ferries.is_empty());
    }
}
