//! Pictures of cargo. They belong to the game, so they are read from its installation and never shipped with the planner.
use crate::archive::{Archive, Image};
use crate::freight::Game;
use base64::{prelude::BASE64_STANDARD, Engine};
use regex::Regex;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const DIR: &str = "material/ui/cargo_icons";

/// Data URLs of the pictures by cargo. A cargo without a picture, or one that cannot be read, is left out.
pub fn read<'a>(game: &Path, cargo: impl Iterator<Item = &'a String>) -> BTreeMap<String, String> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(game).into_iter().flatten().flatten().map(|e| e.path()).collect();
    files.retain(|f| {
        let name = f.file_name().unwrap_or_default().to_string_lossy();
        name == "base.scs" || (name.starts_with("dlc_") && name.ends_with(".scs"))
    });
    files.sort();
    let mut archives: Vec<_> = files.iter().filter_map(|f| Archive::open(f)).filter(|a| a.has(DIR)).collect();
    let source = Regex::new(r#"source\s*:\s*"([^"]+)""#).unwrap();
    cargo
        .filter_map(|cargo| {
            // The picture can have another name than the cargo, the material knows it.
            let image = archives.iter_mut().find_map(|a| {
                let material = a.text(&format!("{DIR}/{cargo}.mat"))?;
                a.image(&format!("{DIR}/{}", &source.captures(&material)?[1]))
            })?;
            Some((cargo.clone(), format!("data:image/png;base64,{}", BASE64_STANDARD.encode(png(&image)?))))
        })
        .collect()
}

fn png(image: &Image) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, image.width, image.height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.write_header().ok()?.write_image_data(&image.rgba).ok()?;
    Some(out)
}

/// The installation of the game in one of the Steam libraries.
pub fn find_game(steam: &Path, game: Game) -> Option<PathBuf> {
    let folder = match game {
        Game::Eut2 => "steamapps/common/Euro Truck Simulator 2",
        Game::Ats => "steamapps/common/American Truck Simulator",
    };
    let libraries = std::fs::read_to_string(steam.join("steamapps/libraryfolders.vdf")).ok()?;
    let path = Regex::new(r#""path"\s+"([^"]+)""#).unwrap();
    let game = path.captures_iter(&libraries).map(|c| Path::new(&c[1]).join(folder)).find(|g| g.join("base.scs").is_file());
    game
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::archive::tests::sample;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("planner-icons-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn reads_pictures_of_base_and_dlc() {
        let dir = temp("read");
        let archive = |file: &str, cargo: &str, image: &str| {
            let material = format!("effect : \"ui.rfx\" {{\n\tsource : \"{image}\"\n}}");
            let content = sample(DIR, (&format!("{DIR}/{cargo}.mat"), &material), (&format!("{DIR}/{image}"), [9; 16]));
            std::fs::write(dir.join(file), content).unwrap();
        };
        archive("base.scs", "milk", "milk_x.tobj");
        archive("dlc_a.scs", "boat", "boat.tobj");
        archive("mod.scs", "acid", "acid.tobj");
        std::fs::write(dir.join("dlc_b.scs"), "broken").unwrap();
        let cargo = ["acid", "boat", "milk", "sulfur"].map(String::from);
        let icons = read(&dir, cargo.iter());
        assert_eq!(icons.keys().collect::<Vec<_>>(), ["boat", "milk"]);
        assert!(icons["milk"].starts_with("data:image/png;base64,iVBORw0KGgo"));
        assert!(read(&dir.join("missing"), cargo.iter()).is_empty());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn finds_the_game_in_any_library() {
        let dir = temp("steam");
        let (steam, other) = (dir.join("steam"), dir.join("other"));
        std::fs::create_dir_all(steam.join("steamapps")).unwrap();
        assert_eq!(find_game(&steam, Game::Ats), None);
        let libraries = format!("\"0\" {{ \"path\"\t\t\"{}\" }}\n\"1\" {{ \"path\"\t\t\"{}\" }}", steam.display(), other.display());
        std::fs::write(steam.join("steamapps/libraryfolders.vdf"), libraries).unwrap();
        assert_eq!(find_game(&steam, Game::Ats), None);
        // Steam can leave the folder behind when the game moves to another library.
        std::fs::create_dir_all(steam.join("steamapps/common/American Truck Simulator")).unwrap();
        std::fs::create_dir_all(other.join("steamapps/common/American Truck Simulator")).unwrap();
        std::fs::write(other.join("steamapps/common/American Truck Simulator").join("base.scs"), "").unwrap();
        assert_eq!(find_game(&steam, Game::Ats), Some(other.join("steamapps/common/American Truck Simulator")));
        assert_eq!(find_game(&steam, Game::Eut2), None);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
