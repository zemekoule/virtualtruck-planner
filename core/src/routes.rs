use crate::save::Ranks;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Serialize, Deserialize)]
pub struct SavedRoute {
    pub name: String,
    pub cities: Vec<String>,
    pub ranks: Ranks,
}

pub fn default_path() -> Option<PathBuf> {
    std::env::var("PLANNER_ROUTES")
        .map(PathBuf::from)
        .ok()
        .or_else(|| dirs::data_dir().map(|d| d.join("virtualtruck-planner/routes.json")))
}

pub fn list(path: &Path) -> Result<Vec<SavedRoute>, String> {
    match std::fs::read_to_string(path) {
        Ok(text) => serde_json::from_str(&text).map_err(|e| format!("{} nejde přečíst: {e}", path.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(format!("{} nejde přečíst: {e}", path.display())),
    }
}

fn write(path: &Path, routes: &[SavedRoute]) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{} nejde vytvořit: {e}", dir.display()))?;
    }
    let json = serde_json::to_string_pretty(routes).unwrap();
    std::fs::write(path, json).map_err(|e| format!("{} nejde zapsat: {e}", path.display()))
}

/// A route with the same name is replaced.
pub fn save(path: &Path, route: SavedRoute) -> Result<(), String> {
    let mut routes = list(path)?;
    routes.retain(|r| r.name != route.name);
    routes.push(route);
    routes.sort_by(|a, b| a.name.cmp(&b.name));
    write(path, &routes)
}

pub fn delete(path: &Path, name: &str) -> Result<(), String> {
    let mut routes = list(path)?;
    routes.retain(|r| r.name != name);
    write(path, &routes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn route(name: &str, last: &str) -> SavedRoute {
        SavedRoute {
            name: name.into(),
            cities: vec!["prague".into(), last.into()],
            ranks: Ranks { tight_schedule: 1, satisfaction_decrease: 0, low_acceleration: 2 },
        }
    }

    #[test]
    fn saves_replaces_and_deletes_by_name() {
        let path = std::env::temp_dir().join(format!("planner-routes-{}/routes.json", std::process::id()));
        assert!(list(&path).unwrap().is_empty());

        save(&path, route("B", "berlin")).unwrap();
        save(&path, route("A", "dresden")).unwrap();
        save(&path, route("B", "brno")).unwrap();
        let routes = list(&path).unwrap();
        assert_eq!(routes.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), ["A", "B"]);
        assert_eq!(routes[1].cities[1], "brno");
        assert_eq!(routes[1].ranks.low_acceleration, 2);

        delete(&path, "A").unwrap();
        assert_eq!(list(&path).unwrap().len(), 1);
        std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }
}
