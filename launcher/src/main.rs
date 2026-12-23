//! FreeFall: starts the mines. The first screen offers the game's own
//! levels, the two free Descent demos (downloaded when picked), and the
//! full games from the player's own copy; whatever is picked is played by
//! its engine in lib/, and leaving it comes back here.
//!
//!     freefall                    the menu
//!     freefall reach|demo1|demo2|1|2 [engine options]
//!     freefall --install FILE|FOLDER
//!     freefall [engine options]   the menu; the options go to the game
//!
//! RUST_LOG=debug freefall 2>freefall.log logs keys and what is started.

mod games;
mod install;
mod screen;
mod shaft;

use games::{Game, Place};
use std::process::{Command, ExitCode, Stdio};

fn main() -> ExitCode {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("off")).init();
    match run() {
        Ok(code) => code,
        Err(e) => {
            eprintln!("freefall: {e}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<ExitCode, String> {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("-h" | "--help") => {
            println!("FreeFall {}\n\nusage: freefall [reach | demo1 | demo2 | 1 | 2] [engine options]\n       freefall --install FILE|FOLDER", env!("CARGO_PKG_VERSION"));
            return Ok(ExitCode::SUCCESS);
        }
        Some("-V" | "--version") => {
            println!("FreeFall {}", env!("CARGO_PKG_VERSION"));
            return Ok(ExitCode::SUCCESS);
        }
        Some("--install") => {
            let p = args.get(1).ok_or("--install needs a file or a folder")?;
            for g in install::add(std::path::Path::new(p), &install::Progress::default())? {
                println!("{} is ready to play.", g.title());
            }
            return Ok(ExitCode::SUCCESS);
        }
        _ => {}
    }
    let place = Place::find().ok_or("lib/ and data/ are missing beside the program")?;
    games::bring_old_pilots();
    if let Some(g) = args.first().and_then(|a| Game::by_id(a)) {
        args.remove(0);
        if g != Game::Reach && install::find(g).is_none() {
            return Err(format!("{} is not here yet: start freefall without options to get it.", g.title()));
        }
        return play(&place, g, &args).map(|()| ExitCode::SUCCESS);
    }
    let mut at = screen::Menu::new();
    while let Some(g) = screen::run(&mut at)? {
        at.note = play(&place, g, &args).err();
    }
    Ok(ExitCode::SUCCESS)
}

/// Hands the terminal to a game's engine until it ends.
fn play(place: &Place, g: Game, args: &[String]) -> Result<(), String> {
    let data = if g == Game::Reach { place.reach_data() } else { install::find(g).ok_or("the game's files are gone")? };
    let state = games::state_dir().ok_or("no home folder for pilots and saved games")?.join(g.id());
    std::fs::create_dir_all(&state).map_err(|e| format!("{}: {e}", state.display()))?;
    let engine = place.engine(g);
    let mut home = state.clone().into_os_string();
    home.push(std::path::MAIN_SEPARATOR_STR); // the engine wants it to end in one
    let mut c = Command::new(&engine);
    c.arg("-hogdir").arg(&data).args(args).env(g.home_var(), home);
    // what it complains about on the way out, off the screen
    let log = state.join("stderr.txt");
    if let Ok(f) = std::fs::File::create(&log) {
        c.stderr(Stdio::from(f));
    }
    log::info!("starting {} with {} and {}", engine.display(), data.display(), state.display());
    let status = quietly(&mut c).map_err(|e| format!("{}: {e}", engine.display()))?;
    log::info!("{} ended: {status}", g.id());
    if status.success() {
        return Ok(());
    }
    let why = if g == Game::Reach { "" } else { " Its files may be damaged: try getting them again." };
    Err(format!("{} stopped with an error.{why} What it said is in {}.", g.title(), log.display()))
}

/// Runs it with Ctrl+C left to the game: a terminal sends that to both.
#[cfg(unix)]
fn quietly(c: &mut Command) -> std::io::Result<std::process::ExitStatus> {
    use std::os::unix::process::CommandExt;
    // SAFETY: signal() only swaps handlers, and is async-signal-safe, so
    // also fine between fork and exec, where the game gets its default back
    unsafe {
        let old = libc::signal(libc::SIGINT, libc::SIG_IGN);
        c.pre_exec(|| {
            libc::signal(libc::SIGINT, libc::SIG_DFL);
            Ok(())
        });
        let r = c.status();
        libc::signal(libc::SIGINT, old);
        r
    }
}

#[cfg(not(unix))]
fn quietly(c: &mut Command) -> std::io::Result<std::process::ExitStatus> {
    c.status()
}
