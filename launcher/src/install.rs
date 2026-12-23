//! Getting the games in place: the free demos by download, the full games
//! from the player's own copy, an installer or a folder.
//!
//! From an archive only the game's own data files are taken, by plain file
//! name into a folder of ours, so nothing in it can land anywhere else and
//! no installer is ever run.

use crate::games::{self, Demo, Game};
use sha2::{Digest, Sha256};
use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

/// Shared with the screen while a download or an unpack runs.
#[derive(Default)]
pub struct Progress {
    pub done: AtomicU64,
    pub stop: AtomicBool,
}

impl Progress {
    /// Copies everything, counting, and gives up when the player does.
    fn copy(&self, from: &mut dyn Read, to: &mut dyn Write) -> io::Result<u64> {
        let mut buf = vec![0; 64 * 1024];
        let mut n = 0;
        loop {
            if self.stop.load(Ordering::Relaxed) {
                return Err(io::Error::other("stopped"));
            }
            let k = match from.read(&mut buf) {
                Ok(0) => return Ok(n),
                Ok(k) => k,
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(e),
            };
            to.write_all(&buf[..k])?;
            n += k as u64;
            self.done.fetch_add(k as u64, Ordering::Relaxed);
        }
    }
}

fn own(g: Game) -> Result<PathBuf, String> {
    games::data_dir().map(|d| d.join(g.id())).ok_or_else(|| "no home folder to keep the game in".into())
}

/// Where a game folder outside our own is remembered: one line, its path.
fn pointer(g: Game) -> Option<PathBuf> {
    games::data_dir().map(|d| d.join(format!("{}-folder.txt", g.id())))
}

/// The folder with the game's data, when it is in place: our own, the one
/// the player gave, then where GOG and Steam put it.
pub fn find(g: Game) -> Option<PathBuf> {
    if g == Game::Reach {
        return None; // comes with FreeFall (Place::reach_data)
    }
    let ours = own(g).ok().filter(|d| g.in_dir(d));
    if ours.is_some() || !g.owned() {
        return ours;
    }
    let told = pointer(g).and_then(|p| fs::read_to_string(p).ok()).map(|t| PathBuf::from(t.trim_end_matches(['\r', '\n'])));
    told.filter(|d| g.in_dir(d)).or_else(|| store_dirs().iter().find_map(|d| find_below(g, d, 4)))
}

fn find_below(g: Game, dir: &Path, depth: u32) -> Option<PathBuf> {
    if g.in_dir(dir) {
        return Some(dir.to_path_buf());
    }
    if depth == 0 {
        return None;
    }
    subfolders(dir).iter().find_map(|d| find_below(g, d, depth - 1))
}

fn subfolders(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
    v.sort();
    v
}

/// Downloads a demo's original archive, checks it and unpacks its data.
pub fn download(g: Game, d: &Demo, p: &Progress) -> Result<(), String> {
    log::info!("downloading {}", d.url);
    let s = |n| Some(std::time::Duration::from_secs(n));
    let agent: ureq::Agent =
        ureq::Agent::config_builder().timeout_connect(s(10)).timeout_recv_response(s(20)).timeout_recv_body(s(600)).build().into();
    let mut r = agent.get(d.url).call().map_err(|e| format!("Could not download the demo: {e}"))?;
    let mut buf = Vec::new();
    let mut body = r.body_mut().as_reader().take(d.bytes + 1);
    p.copy(&mut body, &mut buf).map_err(|e| format!("The download broke off: {e}"))?;
    unpack_demo(g, d.sha256, &buf)
}

fn unpack_demo(g: Game, sha256: &str, archive: &[u8]) -> Result<(), String> {
    let sum: String = Sha256::digest(archive).iter().map(|b| format!("{b:02x}")).collect();
    if sum != sha256 {
        log::warn!("checksum {sum}, expected {sha256}");
        return Err("What came down is not the demo's original archive, so it was thrown away. Try again later.".into());
    }
    let dest = own(g)?;
    let tmp = fresh(&dest)?;
    let mut tar = tar::Archive::new(flate2::read::GzDecoder::new(archive));
    for e in tar.entries().map_err(|e| e.to_string())? {
        let mut e = e.map_err(|e| e.to_string())?;
        let path = e.path().map_err(|e| e.to_string())?.to_string_lossy().into_owned();
        let name = path.rsplit('/').next().unwrap_or_default().to_lowercase();
        if e.header().entry_type().is_file() && (wanted(&name).is_some() || name == "readme.txt" || name == "orderfrm.txt") {
            let mut w = create(&tmp.join(name))?;
            io::copy(&mut e, &mut w).map_err(|e| e.to_string())?;
        }
    }
    if !g.in_dir(&tmp) {
        return Err("The demo's archive is missing files.".into());
    }
    swap_in(&tmp, &dest)
}

/// Takes what the player gave, an installer or a folder; the games found.
pub fn add(path: &Path, p: &Progress) -> Result<Vec<Game>, String> {
    log::info!("adding {}", path.display());
    if path.is_dir() {
        return add_folder(path, p);
    }
    if !path.is_file() {
        return Err(format!("{}: no such file or folder", path.display()));
    }
    let mut magic = [0; 2];
    let _ = fs::File::open(path).and_then(|mut f| f.read_exact(&mut magic));
    let all = games::data_dir().ok_or("no home folder to keep the game in")?.join("unpack");
    let tmp = fresh(&all)?;
    let r = if &magic == b"MZ" { from_inno(path, &tmp, p) } else { from_zip(path, &tmp, p) };
    let r = r.and_then(|()| keep(&tmp));
    let _ = fs::remove_dir_all(&tmp);
    r.and_then(|v| if v.is_empty() { Err(format!("There is no full Descent or Descent II in {}.", path.display())) } else { Ok(v) })
}

/// The file names both games use, and the folder below the game's they go
/// in ("" or "missions"). Movies, levels and recorded demos come along.
fn wanted(name: &str) -> Option<()> {
    let ext = name.rsplit_once('.')?.1;
    ["hog", "pig", "ham", "s11", "s22", "mvl", "msn", "mn2", "dem"].contains(&ext).then_some(())
}

/// Where a file from an archive goes: its game's folder unknown yet, so
/// kept by the folder it came from, numbered as they turn up.
struct Sorter<'a> {
    tmp: &'a Path,
    dirs: Vec<String>,
}

impl Sorter<'_> {
    fn place(&mut self, inside: &str) -> Option<PathBuf> {
        let inside = inside.replace('\\', "/").to_lowercase();
        let (dir, name) = inside.rsplit_once('/').unwrap_or(("", &inside));
        wanted(name)?;
        if name.contains(':') || name.starts_with('.') {
            return None;
        }
        let (dir, sub) = match dir.strip_suffix("missions") {
            Some(d) if d.is_empty() || d.ends_with('/') => (d.trim_end_matches('/'), "missions"),
            _ => (dir, ""),
        };
        let i = self.dirs.iter().position(|d| d == dir).unwrap_or_else(|| {
            self.dirs.push(dir.to_string());
            self.dirs.len() - 1
        });
        Some(self.tmp.join(i.to_string()).join(sub).join(name))
    }
}

/// GOG's Linux installer, a zip behind a shell script; plain zips too.
fn from_zip(file: &Path, tmp: &Path, p: &Progress) -> Result<(), String> {
    let f = fs::File::open(file).map_err(|e| format!("{}: {e}", file.display()))?;
    let mut zip = zip::ZipArchive::new(io::BufReader::new(f)).map_err(|e| {
        log::warn!("{}: {e}", file.display());
        format!("{} is not an installer FreeFall can open: it takes GOG's .exe and .sh, a .zip, or the game's folder.", file.display())
    })?;
    let mut s = Sorter { tmp, dirs: Vec::new() };
    for i in 0..zip.len() {
        let mut e = zip.by_index(i).map_err(|e| e.to_string())?;
        let name = e.name().map(|n| n.to_string()).unwrap_or_default();
        if e.is_dir() {
            continue;
        }
        if let Some(out) = s.place(&name) {
            p.copy(&mut e, &mut create(&out)?).map_err(|e| format!("{name}: {e}"))?;
        }
    }
    Ok(())
}

/// GOG's Windows installer (Inno Setup), read without running it.
fn from_inno(file: &Path, tmp: &Path, p: &Progress) -> Result<(), String> {
    let bad = |e: String| {
        log::warn!("{}: {e}", file.display());
        format!("{} could not be opened as a GOG installer: {e}", file.display())
    };
    let mut inno = inno::Inno::open(file).map_err(|e| bad(e.to_string()))?;
    let mut s = Sorter { tmp, dirs: Vec::new() };
    let mut files = inno.streaming_files(|e| {
        let d = e.file().destination().unwrap_or_default().replace('\\', "/").to_lowercase();
        wanted(d.rsplit('/').next().unwrap_or_default()).is_some()
    });
    while let Some(r) = files.next() {
        let (entry, mut read) = r.map_err(|e| bad(e.to_string()))?;
        let name = entry.file().destination().unwrap_or_default().to_string();
        if let Some(out) = s.place(&name) {
            p.copy(&mut read, &mut create(&out)?).map_err(|e| format!("{name}: {e}"))?;
        }
    }
    Ok(())
}

/// Moves each full game among the unpacked folders into place.
fn keep(tmp: &Path) -> Result<Vec<Game>, String> {
    let mut got = Vec::new();
    for g in [Game::Descent1, Game::Descent2] {
        if let Some(d) = subfolders(tmp).into_iter().find(|d| g.in_dir(d)) {
            swap_in(&d, &own(g)?)?;
            got.push(g);
        }
    }
    Ok(got)
}

/// A folder is remembered where it is; one with names in capitals, as DOS
/// left them, is copied, since the engine looks for small letters.
fn add_folder(dir: &Path, p: &Progress) -> Result<Vec<Game>, String> {
    let mut got = Vec::new();
    for g in [Game::Descent1, Game::Descent2] {
        if let Some(d) = find_below(g, dir, 5) {
            let d = d.canonicalize().unwrap_or(d);
            let to = pointer(g).ok_or("no home folder to remember it in")?;
            fs::create_dir_all(to.parent().unwrap_or(&to)).and_then(|()| fs::write(&to, format!("{}\n", d.display()))).map_err(|e| format!("{}: {e}", to.display()))?;
            log::info!("{} is in {}", g.id(), d.display());
            got.push(g);
        }
    }
    if !got.is_empty() {
        return Ok(got);
    }
    let all = games::data_dir().ok_or("no home folder to keep the game in")?.join("unpack");
    let tmp = fresh(&all)?;
    let r = copy_shouting(dir, 5, &mut Sorter { tmp: &tmp, dirs: Vec::new() }, p).and_then(|()| keep(&tmp));
    let _ = fs::remove_dir_all(&tmp);
    r.and_then(|v| if v.is_empty() { Err(format!("There is no full Descent or Descent II in {}.", dir.display())) } else { Ok(v) })
}

/// Copies game files from folders that hold one of the two marks.
fn copy_shouting(dir: &Path, depth: u32, s: &mut Sorter, p: &Progress) -> Result<(), String> {
    let files: Vec<PathBuf> = fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_file()).collect();
    let is = |f: &PathBuf, n: &str| f.file_name().is_some_and(|x| x.to_string_lossy().eq_ignore_ascii_case(n));
    if files.iter().any(|f| is(f, "descent.hog") || is(f, "descent2.hog")) {
        let subs = subfolders(dir);
        let missions = subs.iter().find(|d| d.file_name().is_some_and(|n| n.eq_ignore_ascii_case("missions")));
        let extra = missions.map(|m| fs::read_dir(m).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_file()).collect()).unwrap_or(Vec::new());
        for f in files.iter().chain(&extra) {
            if let Some(out) = s.place(&f.to_string_lossy()) {
                let mut r = fs::File::open(f).map_err(|e| format!("{}: {e}", f.display()))?;
                p.copy(&mut r, &mut create(&out)?).map_err(|e| format!("{}: {e}", f.display()))?;
            }
        }
        return Ok(());
    }
    if depth > 0 {
        for d in subfolders(dir) {
            copy_shouting(&d, depth - 1, s, p)?;
        }
    }
    Ok(())
}

/// An empty folder beside `dest` to unpack into, so a full disk or a lost
/// connection halfway leaves no half game.
fn fresh(dest: &Path) -> Result<PathBuf, String> {
    // numbered by process: two FreeFalls may be unpacking at once
    let tmp = dest.with_extension(format!("{}.tmp", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).map_err(|e| format!("{}: {e}", tmp.display()))?;
    Ok(tmp)
}

fn swap_in(from: &Path, dest: &Path) -> Result<(), String> {
    let _ = fs::remove_dir_all(dest);
    fs::rename(from, dest).map_err(|e| format!("{}: {e}", dest.display()))?;
    log::info!("in place: {}", dest.display());
    Ok(())
}

fn create(p: &Path) -> Result<fs::File, String> {
    if let Some(d) = p.parent() {
        fs::create_dir_all(d).map_err(|e| format!("{}: {e}", d.display()))?;
    }
    fs::File::create(p).map_err(|e| format!("{}: {e}", p.display()))
}

/// Installers of the two games in the usual download places.
pub fn installers() -> Vec<PathBuf> {
    let Some(h) = games::home() else { return Vec::new() };
    let mut out = Vec::new();
    for dir in [h.join("Downloads"), h.join("Desktop"), h] {
        for e in fs::read_dir(dir).into_iter().flatten().flatten() {
            let n = e.file_name().to_string_lossy().to_lowercase();
            // not the third game, nor other titles with the word in them
            let ours = ["descent_1", "descent_2", "descent_ii", "setup_descent", "gog_descent"].iter().any(|w| n.contains(w));
            if ours && !n.contains("descent_3") && !n.contains("freespace") && (n.ends_with(".exe") || n.ends_with(".sh")) && e.path().is_file() {
                out.push(e.path());
            }
        }
    }
    out.sort();
    out
}

/// Where GOG and Steam put the games.
fn store_dirs() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    let mut steam = Vec::new();
    if let Some(h) = games::home() {
        roots.extend([h.join("GOG Games"), h.join("Games")]);
        steam.extend([h.join(".steam/steam"), h.join(".local/share/Steam"), h.join(".var/app/com.valvesoftware.Steam/.local/share/Steam"), h.join("Library/Application Support/Steam")]);
    }
    if cfg!(windows) {
        roots.extend([r"C:\GOG Games", r"C:\Program Files (x86)\GOG Galaxy\Games"].map(PathBuf::from));
        steam.extend([r"C:\Program Files (x86)\Steam", r"C:\Program Files\Steam"].map(PathBuf::from));
    }
    if cfg!(target_os = "macos") {
        roots.push("/Applications".into());
    }
    for s in steam {
        roots.push(s.join("steamapps/common"));
        // "path"		"/mnt/games/SteamLibrary"
        for line in fs::read_to_string(s.join("steamapps/libraryfolders.vdf")).unwrap_or_default().lines() {
            let parts: Vec<&str> = line.split('"').collect();
            if parts.len() >= 4 && parts[1] == "path" {
                roots.push(PathBuf::from(parts[3].replace("\\\\", "\\")).join("steamapps/common"));
            }
        }
    }
    let mut out: Vec<PathBuf> = roots
        .iter()
        .flat_map(|r| subfolders(r))
        .filter(|d| d.file_name().is_some_and(|n| n.to_string_lossy().to_lowercase().starts_with("descent")))
        .collect();
    out.sort();
    out.dedup();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let t = std::env::temp_dir().join(format!("ff-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&t);
        fs::create_dir_all(&t).unwrap();
        t
    }

    #[test]
    fn files_go_by_name_only() {
        let t = PathBuf::from("/t");
        let mut s = Sorter { tmp: &t, dirs: Vec::new() };
        assert_eq!(s.place("data/noarch/game/descent/DESCENT.HOG"), Some("/t/0/descent.hog".into()));
        assert_eq!(s.place("data/noarch/game/descent/missions/a.msn"), Some("/t/0/missions/a.msn".into()));
        assert_eq!(s.place(r"{app}\descent2.ham"), Some("/t/1/descent2.ham".into()));
        assert_eq!(s.place(r"{app}\MISSIONS\d2x.hog"), Some("/t/1/missions/d2x.hog".into()));
        assert_eq!(s.place("../../../etc/x.hog"), Some("/t/2/x.hog".into()));
        assert_eq!(s.place("setup.exe"), None);
        assert_eq!(s.place("c:x.hog"), None);
        assert_eq!(s.place(".hog"), None);
    }

    #[test]
    fn the_demo_is_not_the_full_game() {
        let t = tmp("size");
        fs::write(t.join("descent.pig"), b"x").unwrap();
        fs::write(t.join("descent.hog"), vec![0; 2_339_773]).unwrap();
        assert!(Game::Demo1.in_dir(&t));
        assert!(!Game::Descent1.in_dir(&t));
        fs::write(t.join("descent.hog"), vec![0; 6_856_701]).unwrap();
        assert!(Game::Descent1.in_dir(&t));
        fs::remove_dir_all(&t).unwrap();
    }

    /// A shell script with a zip behind it, as GOG's Linux installer is.
    #[test]
    fn a_zip_behind_a_script() {
        let t = tmp("zip");
        let mut z = zip::ZipWriter::new(io::Cursor::new(Vec::new()));
        let o = zip::write::SimpleFileOptions::default();
        for (n, len) in [("DESCENT.HOG", 5_000_000), ("descent.pig", 9), ("setup.exe", 9)] {
            z.start_file(format!("data/noarch/game/descent/{n}"), o).unwrap();
            z.write_all(&vec![7; len]).unwrap();
        }
        let mut sh = b"#!/bin/sh\nexit\n".to_vec();
        sh.extend(z.finish().unwrap().into_inner());
        fs::write(t.join("gog.sh"), sh).unwrap();
        from_zip(&t.join("gog.sh"), &t.join("out"), &Progress::default()).unwrap();
        assert!(Game::Descent1.in_dir(&t.join("out/0")));
        assert!(!t.join("out/0/setup.exe").exists());
        fs::write(t.join("gog.sh"), b"not a zip").unwrap();
        assert!(from_zip(&t.join("gog.sh"), &t.join("out"), &Progress::default()).is_err());
        fs::remove_dir_all(&t).unwrap();
    }

    #[test]
    fn a_wrong_download_is_refused() {
        assert!(unpack_demo(Game::Demo1, Game::Demo1.demo().unwrap().sha256, b"<html>not found</html>").is_err());
    }
}
