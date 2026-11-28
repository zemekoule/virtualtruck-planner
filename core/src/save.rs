use crate::lines::Segment;
use crate::sii;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

/// How long the inserted offer stays in the city before the game regenerates the slot.
const HOLD_MINUTES: u64 = 3 * 24 * 60;

#[derive(Serialize, Deserialize, Clone, Copy)]
#[serde(rename_all = "camelCase")]
pub struct Ranks {
    pub tight_schedule: u8,
    pub satisfaction_decrease: u8,
    pub low_acceleration: u8,
}

struct Slot {
    index: usize,
    name: String,
}

pub struct Save {
    text: String,
    pub game_time: u64,
    slots: BTreeMap<String, Slot>,
}

fn re(pattern: &str) -> Regex {
    Regex::new(pattern).unwrap()
}

impl Save {
    pub fn parse(text: String) -> Result<Self, String> {
        let game_time = re(r"(?m)^ game_time: (\d+)$")
            .captures(&text)
            .and_then(|c| c[1].parse().ok())
            .ok_or("V savu chybí herní čas (game_time).")?;
        let regular: HashSet<&str> = re(r"(?m)^line_offer_data : (\S+) \{\n type: regular$")
            .captures_iter(&text)
            .map(|c| c.get(1).unwrap().as_str())
            .collect();
        let events: HashSet<(&str, usize)> = re(r"(?m)^economy_event : \S+ \{\n time: \d+\n unit_link: bus_stop\.city\.(\S+)\n param: (\d+)$")
            .captures_iter(&text)
            .map(|c| (c.get(1).unwrap().as_str(), c[2].parse().unwrap()))
            .collect();
        let slot_re = re(r"lines_offer\[(\d+)\]: (\S+)");
        let mut slots = BTreeMap::new();
        for stop in re(r"(?ms)^bus_stop : bus_stop\.city\.(\S+) \{\n(.*?)^\}").captures_iter(&text) {
            let city = stop.get(1).unwrap().as_str();
            let usable = slot_re.captures_iter(stop.get(2).unwrap().as_str()).find_map(|s| {
                let index: usize = s[1].parse().ok()?;
                let name = s.get(2).unwrap().as_str();
                (regular.contains(name) && events.contains(&(city, index))).then(|| Slot { index, name: name.to_string() })
            });
            if let Some(slot) = usable {
                slots.insert(city.to_string(), slot);
            }
        }
        Ok(Save { text, game_time, slots })
    }

    /// Cities with a regular line offer that can be replaced.
    pub fn cities(&self) -> Vec<String> {
        self.slots.keys().cloned().collect()
    }

    pub fn with_line(&self, route: &[Segment], departure: u32, ranks: Ranks) -> Result<String, String> {
        let source = &route.first().ok_or("Prázdná trasa.")?.from;
        if departure >= 24 * 60 {
            return Err("Odjezd musí být mezi 0:00 a 23:59.".into());
        }
        if [ranks.tight_schedule, ranks.satisfaction_decrease, ranks.low_acceleration].iter().any(|r| *r > 3) {
            return Err("Stupeň dovednosti musí být 0–3.".into());
        }
        let slot = self.slots.get(source).ok_or_else(|| format!("Ve městě {source} není linka, kterou jde nahradit."))?;
        let until = self.game_time + HOLD_MINUTES;

        let block = re(&format!(r"(?ms)^line_offer_data : {} \{{\n(.*?)^\}}", regex::escape(&slot.name)))
            .captures(&self.text)
            .unwrap();
        let bus_name = re(r"(?m)^ bus_name: (\S+)$")
            .captures(block.get(1).unwrap().as_str())
            .map(|c| c[1].to_string())
            .ok_or("Nabídce linky chybí bus_name.")?;
        let body = offer_body(source, route, departure, &bus_name, until, ranks);
        let range = block.get(1).unwrap().range();
        let mut text = format!("{}{}{}", &self.text[..range.start], body, &self.text[range.end..]);

        let event = re(&format!(
            r"(?m)^economy_event : \S+ \{{\n time: (\d+)\n unit_link: bus_stop\.city\.{}\n param: {}$",
            regex::escape(source),
            slot.index
        ));
        let range = event.captures(&text).unwrap().get(1).unwrap().range();
        text.replace_range(range, &until.to_string());

        sort_event_queue(&text)
    }
}

fn offer_body(source: &str, route: &[Segment], departure: u32, bus_name: &str, until: u64, ranks: Ranks) -> String {
    let mut out = format!(" type: regular\n source: bus_stop.city.{source}\n");
    let mut array = |key: &str, values: Vec<String>| {
        out += &format!(" {key}: {}\n", values.len());
        for (i, v) in values.iter().enumerate() {
            out += &format!(" {key}[{i}]: {v}\n");
        }
    };
    array("saved_targets", route.iter().map(|s| format!("\"city.{}\"", s.to)).collect());
    array("targets_distances", route.iter().map(|s| s.distance.to_string()).collect());
    array("targets_times", route.iter().map(|s| s.time.to_string()).collect());
    array("targets_ferry_times", route.iter().map(|s| s.ferry_time.to_string()).collect());
    array("targets_base_times", route.iter().map(|s| s.base_time.to_string()).collect());
    out += &format!(
        " departure_time_of_day: {departure}\n bus_name: {bus_name}\n expiration_time: {until}\n \
         tight_schedule_rank: {}\n satisfaction_decrease_rank: {}\n low_acceleration_rank: {}\n",
        ranks.tight_schedule, ranks.satisfaction_decrease, ranks.low_acceleration
    );
    out
}

/// The game keeps `economy_event_queue` ordered by event time.
fn sort_event_queue(text: &str) -> Result<String, String> {
    let times: HashMap<&str, u64> = re(r"(?m)^economy_event : (\S+) \{\n time: (\d+)$")
        .captures_iter(text)
        .map(|c| (c.get(1).unwrap().as_str(), c[2].parse().unwrap()))
        .collect();
    let queue = re(r"(?m)^economy_event_queue : \S+ \{\n data: \d+\n((?: data\[\d+\]: \S+\n)+)")
        .captures(text)
        .ok_or("V savu chybí economy_event_queue.")?;
    let items = queue.get(1).unwrap();
    let mut ids: Vec<&str> = re(r"data\[\d+\]: (\S+)").captures_iter(items.as_str()).map(|c| c.get(1).unwrap().as_str()).collect();
    if let Some(unknown) = ids.iter().find(|id| !times.contains_key(*id)) {
        return Err(format!("Událost {unknown} z fronty v savu chybí."));
    }
    ids.sort_by_key(|id| times[id]);
    let sorted: String = ids.iter().enumerate().map(|(n, id)| format!(" data[{n}]: {id}\n")).collect();
    Ok(format!("{}{}{}", &text[..items.start()], sorted, &text[items.end()..]))
}

#[derive(Serialize)]
pub struct SaveEntry {
    pub path: PathBuf,
    pub profile: String,
    pub folder: String,
    pub name: String,
    pub game_time: u64,
    pub modified: u64,
}

fn profile_name(folder: &str) -> String {
    let bytes: Option<Vec<u8>> = (0..folder.len())
        .step_by(2)
        .map(|i| folder.get(i..i + 2).and_then(|h| u8::from_str_radix(h, 16).ok()))
        .collect();
    bytes.and_then(|b| String::from_utf8(b).ok()).unwrap_or_else(|| folder.to_string())
}

fn read_sii(path: &Path) -> Result<String, String> {
    sii::decode(&std::fs::read(path).map_err(|e| format!("{} nejde přečíst: {e}", path.display()))?)
}

pub fn list(ets2_dir: &Path) -> Vec<SaveEntry> {
    let name_re = re(r#"(?m)^ name: "(.*)"$"#);
    let time_re = re(r"(?m)^ time: (\d+)$");
    let mut saves = Vec::new();
    for profiles in ["profiles", "steam_profiles"] {
        let Ok(dirs) = std::fs::read_dir(ets2_dir.join(profiles)) else { continue };
        for profile in dirs.flatten() {
            let Ok(save_dirs) = std::fs::read_dir(profile.path().join("save")) else { continue };
            for save in save_dirs.flatten() {
                let path = save.path();
                let Ok(meta) = std::fs::metadata(path.join("game.sii")) else { continue };
                let info = read_sii(&path.join("info.sii")).unwrap_or_default();
                saves.push(SaveEntry {
                    profile: profile_name(&profile.file_name().to_string_lossy()),
                    folder: save.file_name().to_string_lossy().into_owned(),
                    name: name_re.captures(&info).map(|c| sii::unquote(&c[1])).unwrap_or_default(),
                    game_time: time_re.captures(&info).and_then(|c| c[1].parse().ok()).unwrap_or(0),
                    modified: meta.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs()),
                    path,
                });
            }
        }
    }
    saves.sort_by_key(|s| std::cmp::Reverse(s.modified));
    saves
}

pub fn open(save_dir: &Path) -> Result<Save, String> {
    Save::parse(read_sii(&save_dir.join("game.sii"))?)
}

/// Writes a new numbered save next to `save_dir`; the source save is never touched.
pub fn write_new(save_dir: &Path, game_sii: &str, name: &str) -> Result<PathBuf, String> {
    let parent = save_dir.parent().ok_or("Neplatná složka savu.")?;
    let next = std::fs::read_dir(parent)
        .map_err(|e| format!("{} nejde přečíst: {e}", parent.display()))?
        .flatten()
        .filter_map(|e| e.file_name().to_str()?.parse::<u32>().ok())
        .max()
        .map_or(1, |n| n + 1);
    let info = read_sii(&save_dir.join("info.sii"))?;
    let info = re(r#"(?m)^ name: ".*"$"#).replace(&info, regex::NoExpand(&format!(" name: {}", sii::quote(name)))).into_owned();
    let target = parent.join(next.to_string());
    std::fs::create_dir(&target).map_err(|e| format!("{} nejde vytvořit: {e}", target.display()))?;
    std::fs::write(target.join("game.sii"), game_sii).map_err(|e| e.to_string())?;
    std::fs::write(target.join("info.sii"), info).map_err(|e| e.to_string())?;
    Ok(target)
}

#[cfg(test)]
mod tests {
    use super::*;

    pub const SAVE: &str = "SiiNunit
{
economy : _nameless.1 {
 game_time: 2580990
}
bus_stop : bus_stop.city.poznan {
 discovered: true
 lines_offer: 2
 lines_offer[0]: _nameless.a
 lines_offer[1]: _nameless.b
}
line_offer_data : _nameless.a {
 type: tourist
 source: bus_stop.city.poznan
 bus_name: bus_t
}
line_offer_data : _nameless.b {
 type: regular
 source: bus_stop.city.poznan
 saved_targets: 1
 saved_targets[0]: \"city.berlin\"
 targets_distances: 1
 targets_distances[0]: 270
 departure_time_of_day: 120
 bus_name: man_lions
 expiration_time: 2581000
 tight_schedule_rank: 2
 satisfaction_decrease_rank: 1
 low_acceleration_rank: 0
}
bus_stop : bus_stop.city.wroclaw {
 discovered: true
 lines_offer: 1
 lines_offer[0]: _nameless.c
}
line_offer_data : _nameless.c {
 type: regular
 source: bus_stop.city.wroclaw
 bus_name: setra
}
economy_event : _nameless.e1 {
 time: 2581000
 unit_link: bus_stop.city.poznan
 param: 1
}
economy_event : _nameless.e2 {
 time: 2582000
 unit_link: company.volatile.x
 param: 0
}
economy_event_queue : _nameless.q {
 data: 2
 data[0]: _nameless.e1
 data[1]: _nameless.e2
}
}
";

    const RANKS: Ranks = Ranks { tight_schedule: 1, satisfaction_decrease: 2, low_acceleration: 3 };

    fn segment(from: &str, to: &str, distance: u32, time: u32) -> Segment {
        Segment { from: from.into(), to: to.into(), distance, time, base_time: time - 10, ferry_time: 0 }
    }

    #[test]
    fn finds_replaceable_regular_slots() {
        let save = Save::parse(SAVE.into()).unwrap();
        assert_eq!(save.game_time, 2580990);
        // Wrocław has a regular offer but no economy event for it.
        assert_eq!(save.cities(), vec!["poznan"]);
    }

    #[test]
    fn writes_line_into_regular_slot() {
        let save = Save::parse(SAVE.into()).unwrap();
        let route = [segment("poznan", "wroclaw", 180, 190), segment("wroclaw", "prague", 280, 200)];
        let text = save.with_line(&route, 660, RANKS).unwrap();
        let until = 2580990 + HOLD_MINUTES;
        let expected = format!(
            "line_offer_data : _nameless.b {{
 type: regular
 source: bus_stop.city.poznan
 saved_targets: 2
 saved_targets[0]: \"city.wroclaw\"
 saved_targets[1]: \"city.prague\"
 targets_distances: 2
 targets_distances[0]: 180
 targets_distances[1]: 280
 targets_times: 2
 targets_times[0]: 190
 targets_times[1]: 200
 targets_ferry_times: 2
 targets_ferry_times[0]: 0
 targets_ferry_times[1]: 0
 targets_base_times: 2
 targets_base_times[0]: 180
 targets_base_times[1]: 190
 departure_time_of_day: 660
 bus_name: man_lions
 expiration_time: {until}
 tight_schedule_rank: 1
 satisfaction_decrease_rank: 2
 low_acceleration_rank: 3
}}"
        );
        assert!(text.contains(&expected), "{text}");
        assert!(text.contains(&format!("economy_event : _nameless.e1 {{\n time: {until}\n")));
        assert!(text.contains(" data[0]: _nameless.e2\n data[1]: _nameless.e1\n"));
        assert!(text.contains("line_offer_data : _nameless.a {\n type: tourist\n source: bus_stop.city.poznan\n bus_name: bus_t\n}"));
    }

    #[test]
    fn rejects_unknown_city_bad_departure_and_rank() {
        let save = Save::parse(SAVE.into()).unwrap();
        let ok = [segment("poznan", "wroclaw", 180, 190)];
        assert!(save.with_line(&[segment("wroclaw", "prague", 280, 200)], 600, RANKS).is_err());
        assert!(save.with_line(&ok, 1440, RANKS).is_err());
        assert!(save.with_line(&ok, 600, Ranks { low_acceleration: 4, ..RANKS }).is_err());
    }

    #[test]
    fn decodes_profile_folder_names() {
        assert_eq!(profile_name("616E64726F73"), "andros");
        assert_eq!(profile_name("autosave"), "autosave");
    }

    #[test]
    fn writes_next_numbered_save_and_keeps_source() {
        let root = std::env::temp_dir().join(format!("planner-test-{}", std::process::id()));
        let source = root.join("save/autosave");
        std::fs::create_dir_all(&source).unwrap();
        std::fs::create_dir_all(root.join("save/7")).unwrap();
        std::fs::write(source.join("game.sii"), SAVE).unwrap();
        std::fs::write(source.join("info.sii"), "SiiNunit\n{\nsave_container : _nameless.1 {\n name: \"\"\n time: 5\n}\n}\n").unwrap();

        let written = write_new(&source, "SiiNunit\nnew", "Poznaň → Praha").unwrap();

        assert_eq!(written, root.join("save/8"));
        assert_eq!(std::fs::read_to_string(written.join("game.sii")).unwrap(), "SiiNunit\nnew");
        assert!(std::fs::read_to_string(written.join("info.sii")).unwrap().contains(" name: \"Pozna\\xc5\\x88 \\xe2\\x86\\x92 Praha\"\n"));
        assert_eq!(std::fs::read_to_string(source.join("game.sii")).unwrap(), SAVE);
        std::fs::remove_dir_all(root).unwrap();
    }
}
