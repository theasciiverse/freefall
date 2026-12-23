//! The five things FreeFall can start, and where each keeps its files.

use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Game {
    Reach,
    Demo1,
    Demo2,
    Descent1,
    Descent2,
}

pub const ALL: [Game; 5] = [Game::Reach, Game::Demo1, Game::Demo2, Game::Descent1, Game::Descent2];

/// A free demo: the original archive, unchanged, from where it is kept.
pub struct Demo {
    pub url: &'static str,
    pub sha256: &'static str,
    pub bytes: u64,
}

const DEMO1: Demo = Demo {
    url: "https://icculus.org/d2x/data/desc14sw.tar.gz",
    sha256: "8b65eda01d03401d7a2dc71976528fbb7e0b07a93ce8ee0a9f1d9103623ae249",
    bytes: 2_893_467,
};
const DEMO2: Demo = Demo {
    url: "https://icculus.org/d2x/data/d2shar10.tar.gz",
    sha256: "65e8dc58dc7fdc09696f9a06c814ef81f8026b330976a2dced3347895814a4af",
    bytes: 4_311_406,
};

impl Game {
    /// The name in folders and on the command line.
    pub fn id(self) -> &'static str {
        match self {
            Game::Reach => "reach",
            Game::Demo1 => "demo1",
            Game::Demo2 => "demo2",
            Game::Descent1 => "descent1",
            Game::Descent2 => "descent2",
        }
    }

    pub fn by_id(s: &str) -> Option<Game> {
        match s {
            "1" => Some(Game::Descent1),
            "2" => Some(Game::Descent2),
            _ => ALL.into_iter().find(|g| g.id() == s),
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Game::Reach => "The Cinder Reach",
            Game::Demo1 => "Descent, the demo",
            Game::Demo2 => "Descent II, the demo",
            Game::Descent1 => "Descent",
            Game::Descent2 => "Descent II",
        }
    }

    pub fn demo(self) -> Option<&'static Demo> {
        match self {
            Game::Demo1 => Some(&DEMO1),
            Game::Demo2 => Some(&DEMO2),
            _ => None,
        }
    }

    /// Played from the player's own copy.
    pub fn owned(self) -> bool {
        matches!(self, Game::Descent1 | Game::Descent2)
    }

    /// The files a game cannot start without; the first marks its folder.
    pub fn needs(self) -> &'static [&'static str] {
        match self {
            Game::Reach => &["freefall.hog"],
            Game::Demo1 | Game::Descent1 => &["descent.hog", "descent.pig"],
            Game::Demo2 => &["d2demo.hog", "d2demo.ham", "d2demo.pig"],
            Game::Descent2 => &["descent2.hog", "descent2.ham", "groupa.pig", "alien1.pig", "alien2.pig", "fire.pig", "ice.pig", "water.pig"],
        }
    }

    /// Whether `dir` holds the whole game, its names as the engine wants
    /// them. The demo of the first game uses the full game's file names and
    /// is told apart by size (2.3 MB against 6.8 MB and more).
    pub fn in_dir(self, dir: &Path) -> bool {
        self.needs().iter().all(|n| dir.join(n).is_file()) && (self != Game::Descent1 || size(&dir.join("descent.hog")) > 4_000_000)
    }

    /// The engine: file name in lib/, and where a checkout builds it.
    fn engine(self) -> (&'static str, &'static str) {
        match self {
            Game::Reach => ("reach", "build/term/d2x-rebirth/d2x-rebirth"),
            Game::Demo1 | Game::Descent1 => ("descent1", "build/d1/d1x-rebirth/d1x-rebirth"),
            Game::Demo2 | Game::Descent2 => ("descent2", "build/d2/d2x-rebirth/d2x-rebirth"),
        }
    }

    /// The variable that tells the engine where pilots and saves go.
    pub fn home_var(self) -> &'static str {
        match self {
            Game::Demo1 | Game::Descent1 => "D1X_REBIRTH_HOME",
            _ => "D2X_REBIRTH_HOME",
        }
    }
}

fn size(p: &Path) -> u64 {
    p.metadata().map(|m| m.len()).unwrap_or(0)
}

/// Where the program sits: an install folder with lib/ and data/, or a
/// checkout with its build/ folder.
pub enum Place {
    Installed(PathBuf),
    Checkout(PathBuf),
}

impl Place {
    pub fn find() -> Option<Place> {
        let exe = std::env::current_exe().ok()?;
        let exe = exe.canonicalize().unwrap_or(exe);
        let here = exe.parent()?;
        if here.join("lib").is_dir() && here.join("data").is_dir() {
            return Some(Place::Installed(here.to_path_buf()));
        }
        here.ancestors().find(|d| d.join("SConstruct").is_file()).map(|d| Place::Checkout(d.to_path_buf()))
    }

    pub fn engine(&self, g: Game) -> PathBuf {
        let (name, built) = g.engine();
        let p = match self {
            Place::Installed(d) => d.join("lib").join(name),
            Place::Checkout(d) => d.join(built),
        };
        p.with_extension(std::env::consts::EXE_EXTENSION)
    }

    pub fn reach_data(&self) -> PathBuf {
        match self {
            Place::Installed(d) => d.join("data"),
            Place::Checkout(d) => d.join("build/data"),
        }
    }
}

pub fn home() -> Option<PathBuf> {
    std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(PathBuf::from)
}

fn base(var: &str, unix: &str) -> Option<PathBuf> {
    if let Some(x) = std::env::var_os(var).map(PathBuf::from).filter(|p| p.is_absolute()) {
        return Some(x);
    }
    if cfg!(windows) {
        if let Some(a) = std::env::var_os("LOCALAPPDATA") {
            return Some(PathBuf::from(a));
        }
    }
    home().map(|h| h.join(unix))
}

/// Downloaded demos and games unpacked from installers.
pub fn data_dir() -> Option<PathBuf> {
    base("XDG_DATA_HOME", ".local/share").map(|d| d.join("freefall"))
}

/// Pilots, settings, saved games and scores, a folder for each game.
pub fn state_dir() -> Option<PathBuf> {
    base("XDG_STATE_HOME", ".local/state").map(|d| d.join("freefall"))
}

/// The game was called Pedigree up to 0.10.5: brings those pilots and
/// saved games along, once, leaving the old folder as it is. Saved games
/// and pilots name their campaign's file, `pedigree` then, `freefall` now;
/// both are eight letters, so the name is replaced where it stands.
pub fn bring_old_pilots() {
    let Some(new) = state_dir().map(|d| d.join(Game::Reach.id())) else { return };
    let Some(old) = state_dir().and_then(|d| d.parent().map(|p| p.join("pedigree"))) else { return };
    if new.exists() || !old.is_dir() {
        return;
    }
    match copy_renamed(&old, &new) {
        Ok(n) => log::info!("{n} files brought from {} to {}", old.display(), new.display()),
        Err(e) => log::warn!("bringing {} along: {e}", old.display()),
    }
}

fn copy_renamed(old: &Path, new: &Path) -> std::io::Result<usize> {
    let (from, to) = (b"pedigree", b"freefall");
    let tmp = new.with_extension("tmp");
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp)?;
    let mut n = 0;
    for e in std::fs::read_dir(old)? {
        let e = e?;
        if !e.file_type()?.is_file() {
            continue;
        }
        let mut b = std::fs::read(e.path())?;
        let mut i = 0;
        while i + from.len() <= b.len() {
            if &b[i..i + from.len()] == from {
                b[i..i + from.len()].copy_from_slice(to);
                i += from.len();
            } else {
                i += 1;
            }
        }
        std::fs::write(tmp.join(e.file_name().to_string_lossy().replace("pedigree", "freefall")), b)?;
        n += 1;
    }
    std::fs::rename(&tmp, new)?;
    Ok(n)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_pilots_come_along() {
        let t = std::env::temp_dir().join(format!("ff-old-{}", std::process::id()));
        let (old, new) = (t.join("pedigree"), t.join("freefall/reach"));
        std::fs::create_dir_all(&old).unwrap();
        std::fs::create_dir_all(t.join("freefall")).unwrap();
        std::fs::write(old.join("ace.sg0"), b"\0\0pedigree\0\x05").unwrap();
        std::fs::write(old.join("pedigree.cfg"), b"picture=2").unwrap();
        assert_eq!(copy_renamed(&old, &new).unwrap(), 2);
        assert_eq!(std::fs::read(new.join("ace.sg0")).unwrap(), b"\0\0freefall\0\x05");
        assert_eq!(std::fs::read(new.join("freefall.cfg")).unwrap(), b"picture=2");
        assert!(old.join("ace.sg0").is_file());
        std::fs::remove_dir_all(&t).unwrap();
    }

    #[test]
    fn ids() {
        for g in ALL {
            assert_eq!(Game::by_id(g.id()), Some(g));
        }
        assert_eq!(Game::by_id("2"), Some(Game::Descent2));
        assert_eq!(Game::by_id("3"), None);
    }
}
