//! The first screen: which mines to fly, the free demos' download, and the
//! place to hand over one's own copy of the full games.

use crate::games::{self, ALL, Game};
use crate::{install, shaft};
use ratatui::Frame;
use ratatui::crossterm::event::{self, DisableBracketedPaste, EnableBracketedPaste, Event, KeyCode, KeyEventKind, KeyModifiers};
use ratatui::crossterm::terminal::{BeginSynchronizedUpdate, EndSynchronizedUpdate};
use ratatui::crossterm::{execute, queue};
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Clear, Padding, Paragraph, Wrap};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

const AMBER: Color = Color::Rgb(255, 190, 80);
const ORANGE: Color = Color::Rgb(255, 128, 48);
const TEXT: Color = Color::Rgb(214, 210, 205);
const DIM: Color = Color::Rgb(142, 134, 130);
const GREEN: Color = Color::Rgb(130, 215, 130);
const RED: Color = Color::Rgb(255, 120, 110);
const BACK: Color = Color::Rgb(14, 12, 16);

const LOGO: [&str; 3] = ["█▀▀ █▀█ █▀▀ █▀▀ █▀▀ ▄▀█ █   █  ", "█▀  █▀▄ █▀  █▀  █▀  █▀█ █   █  ", "▀   ▀ ▀ ▀▀▀ ▀▀▀ ▀   ▀ ▀ ▀▀▀ ▀▀▀"];

/// The menu as it stands; kept while a game runs, so you come back to it.
pub struct Menu {
    sel: usize,
    ready: [bool; 5],
    pub note: Option<String>,
    copy: Option<Copy>,
    job: Option<Job>,
    start: Instant,
    /// Whether the shaft moves: see whole_frames(). None: not asked yet.
    moves: Option<bool>,
}

/// Handing over one's own copy.
struct Copy {
    found: Vec<PathBuf>,
    sel: usize,
    path: String,
}

struct Job {
    game: Game,
    progress: Arc<install::Progress>,
    done: mpsc::Receiver<Result<Vec<Game>, String>>,
}

impl Menu {
    pub fn new() -> Menu {
        Menu { sel: 0, ready: [false; 5], note: None, copy: None, job: None, start: Instant::now(), moves: None }
    }

    fn look(&mut self) {
        self.ready = ALL.map(|g| g == Game::Reach || install::find(g).is_some());
    }

    fn game(&self) -> Option<Game> {
        ALL.get(self.sel).copied()
    }

    fn work(&mut self, game: Game, f: impl FnOnce(&install::Progress) -> Result<Vec<Game>, String> + Send + 'static) {
        let progress = Arc::new(install::Progress::default());
        let (tx, done) = mpsc::channel();
        let p = progress.clone();
        std::thread::spawn(move || {
            let _ = tx.send(f(&p));
        });
        self.note = None;
        self.job = Some(Job { game, progress, done });
    }
}

/// Runs the menu. Some(game) to play, None when the player leaves.
pub fn run(m: &mut Menu) -> Result<Option<Game>, String> {
    m.look();
    let mut term = ratatui::try_init().map_err(|e| format!("this needs a terminal ({e})"))?;
    if m.moves.is_none() {
        m.moves = Some(whole_frames());
        log::debug!("whole frames: {:?}", m.moves);
    }
    let _ = execute!(std::io::stdout(), EnableBracketedPaste);
    let r = steps(m, &mut term);
    let _ = execute!(std::io::stdout(), DisableBracketedPaste);
    ratatui::restore();
    r
}

/// The moment of the fall shown where the shaft stands still.
const STILL: f32 = 3.0;

/// Asks the terminal whether it can hold back a frame until it is complete
/// (synchronized output, mode 2026). Without that a moving background
/// flickers behind the menu (GNOME Terminal, David 2026-12-24), so it stands
/// still. The second question, which every terminal answers, ends the wait.
#[cfg(unix)]
fn whole_frames() -> bool {
    use std::io::Write;
    if unsafe { libc::isatty(0) } == 0 {
        return false;
    }
    let mut out = std::io::stdout();
    if out.write_all(b"\x1b[?2026$p\x1b[c").and_then(|_| out.flush()).is_err() {
        return false;
    }
    let (mut got, end) = (Vec::new(), Instant::now() + Duration::from_millis(500));
    loop {
        let left = end.saturating_duration_since(Instant::now()).as_millis() as libc::c_int;
        let mut p = libc::pollfd { fd: 0, events: libc::POLLIN, revents: 0 };
        if left == 0 || unsafe { libc::poll(&mut p, 1, left) } <= 0 {
            return can_hold(&got);
        }
        let mut b = [0u8; 64];
        let n = unsafe { libc::read(0, b.as_mut_ptr().cast(), b.len()) };
        if n <= 0 {
            return can_hold(&got);
        }
        got.extend_from_slice(&b[..n as usize]);
        // the answer to the second question: ESC [ ? ... c
        if got.windows(3).enumerate().any(|(i, w)| w == b"\x1b[?" && got[i + 3..].iter().find(|c| c.is_ascii_alphabetic()) == Some(&b'c')) {
            return can_hold(&got);
        }
    }
}

#[cfg(not(unix))]
fn whole_frames() -> bool {
    false
}

/// 1 is on and 2 is off: it knows the mode. 0 is unknown, 4 never on.
#[cfg(unix)]
fn can_hold(got: &[u8]) -> bool {
    [b"\x1b[?2026;1$y", b"\x1b[?2026;2$y"].iter().any(|a| got.windows(a.len()).any(|w| w == *a))
}

fn steps(m: &mut Menu, term: &mut ratatui::DefaultTerminal) -> Result<Option<Game>, String> {
    loop {
        if let Some(r) = m.job.as_ref().and_then(|j| j.done.try_recv().ok()) {
            let j = m.job.take();
            let stopped = j.is_some_and(|j| j.progress.stop.load(Ordering::Relaxed));
            m.look();
            match r {
                Ok(got) => {
                    m.copy = None;
                    m.sel = ALL.iter().position(|g| got.first() == Some(g)).unwrap_or(m.sel);
                    let names: Vec<&str> = got.iter().map(|g| g.title()).collect();
                    m.note = Some(format!("{} ready. Press Enter to fly.", if names.len() == 1 { format!("{} is", names[0]) } else { format!("{} are", names.join(" and ")) }));
                }
                Err(_) if stopped => m.note = None,
                Err(e) => {
                    log::warn!("{e}");
                    m.note = Some(e);
                }
            }
        }
        // the terminal shows each frame whole, never half of one
        let _ = queue!(std::io::stdout(), BeginSynchronizedUpdate);
        let drawn = term.draw(|f| draw(f, m)).map(|_| ()).map_err(|e| e.to_string());
        let _ = execute!(std::io::stdout(), EndSynchronizedUpdate);
        drawn?;
        let next = Instant::now() + Duration::from_millis(if m.moves == Some(true) { 50 } else { 100 });
        while event::poll(next.saturating_duration_since(Instant::now())).map_err(|e| e.to_string())? {
            match event::read().map_err(|e| e.to_string())? {
                Event::Paste(t) => {
                    if m.job.is_none() {
                        if let Some(c) = &mut m.copy {
                            c.path.push_str(t.trim_matches(['\r', '\n']));
                            m.note = None;
                        }
                    }
                }
                Event::Key(k) if k.kind != KeyEventKind::Release => {
                    log::debug!("key {:?} {:?}", k.code, k.modifiers);
                    let ctrl = k.modifiers.contains(KeyModifiers::CONTROL);
                    if ctrl && k.code == KeyCode::Char('c') {
                        return Ok(None);
                    }
                    if let Some(j) = &m.job {
                        if k.code == KeyCode::Esc {
                            j.progress.stop.store(true, Ordering::Relaxed);
                        }
                    } else if m.copy.is_some() {
                        copy_key(m, k.code, ctrl);
                    } else {
                        match menu_key(m, k.code) {
                            Go::Stay => {}
                            Go::Play(g) => return Ok(Some(g)),
                            Go::Leave => return Ok(None),
                        }
                    }
                }
                _ => {}
            }
        }
    }
}

enum Go {
    Stay,
    Play(Game),
    Leave,
}

fn menu_key(m: &mut Menu, k: KeyCode) -> Go {
    let n = ALL.len() + 1;
    match k {
        KeyCode::Up | KeyCode::Char('k') => m.sel = (m.sel + n - 1) % n,
        KeyCode::Down | KeyCode::Char('j') => m.sel = (m.sel + 1) % n,
        KeyCode::Esc | KeyCode::Char('q') => return Go::Leave,
        KeyCode::Enter | KeyCode::Char(' ') => {
            m.note = None;
            let Some(g) = m.game() else { return Go::Leave };
            if m.ready[m.sel] {
                return Go::Play(g);
            }
            match g.demo() {
                Some(d) => m.work(g, move |p| install::download(g, d, p).map(|()| vec![g])),
                None => m.copy = Some(Copy { found: install::installers(), sel: 0, path: String::new() }),
            }
            return Go::Stay;
        }
        _ => return Go::Stay,
    }
    m.note = None;
    Go::Stay
}

fn copy_key(m: &mut Menu, k: KeyCode, ctrl: bool) {
    let Some(c) = &mut m.copy else { return };
    match k {
        KeyCode::Esc => {
            m.copy = None;
            m.note = None;
        }
        KeyCode::Char('u') if ctrl => c.path.clear(),
        KeyCode::Char(ch) if !ctrl => {
            c.path.push(ch);
            m.note = None;
        }
        KeyCode::Backspace => {
            c.path.pop();
        }
        KeyCode::Up => c.sel = c.sel.saturating_sub(1),
        KeyCode::Down => c.sel = (c.sel + 1).min(c.found.len().saturating_sub(1)),
        KeyCode::Enter => {
            let pick = if c.path.trim().is_empty() { c.found.get(c.sel).cloned() } else { Some(clean_path(&c.path)) };
            if let Some(p) = pick {
                let g = m.game().unwrap_or(Game::Descent1);
                m.work(g, move |pr| install::add(&p, pr));
                return;
            }
            // nothing given: look again, the game may be there now
            c.found = install::installers();
            c.sel = 0;
            m.look();
            if m.ready[m.sel] {
                m.copy = None;
                m.note = Some("Found it. Press Enter to fly.".into());
            } else if m.copy.as_ref().is_some_and(|c| c.found.is_empty()) {
                m.note = Some("Looked again: no copy of the game here yet.".into());
            }
        }
        _ => {}
    }
}

/// A path as people paste or drop it: quoted, file://, with escaped
/// spaces, or starting with ~.
fn clean_path(raw: &str) -> PathBuf {
    let t = raw.trim();
    let quoted = t.len() >= 2 && ((t.starts_with('\'') && t.ends_with('\'')) || (t.starts_with('"') && t.ends_with('"')));
    let mut t = if quoted { t[1..t.len() - 1].to_string() } else { t.to_string() };
    if let Some(u) = t.strip_prefix("file://") {
        t = percent_decode(u);
    } else if !quoted && !cfg!(windows) {
        let mut out = String::new();
        let mut it = t.chars();
        while let Some(c) = it.next() {
            out.push(if c == '\\' { it.next().unwrap_or('\\') } else { c });
        }
        t = out;
    }
    if let (Some(rest), Some(h)) = (t.strip_prefix("~/"), games::home()) {
        return h.join(rest);
    }
    PathBuf::from(t)
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let hex = |c: u8| (c as char).to_digit(16);
        if let (b'%', Some(h), Some(l)) = (b[i], b.get(i + 1).and_then(|&c| hex(c)), b.get(i + 2).and_then(|&c| hex(c))) {
            out.push((h * 16 + l) as u8);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The end of a long path, so the file name stays in view.
fn tail(s: &str, width: usize) -> String {
    let n = s.chars().count();
    if n <= width {
        return s.to_string();
    }
    format!("...{}", s.chars().skip(n - width.saturating_sub(3)).collect::<String>())
}

fn name(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

fn mb(n: u64) -> String {
    format!("{:.1} MB", n as f64 / 1e6)
}

fn about(g: Option<Game>, ready: bool) -> &'static str {
    match (g, ready) {
        (Some(Game::Reach), _) => "Our own mines: five levels so far, and growing. The robots of the Reach have started shooting, and the guild called you first.",
        (Some(Game::Demo1), true) => "The original demo: the first seven levels.",
        (Some(Game::Demo1), false) => "The original demo: the first seven levels, free. Press Enter to download it.",
        (Some(Game::Demo2), true) => "The original demo: three levels, and the Guide-Bot.",
        (Some(Game::Demo2), false) => "The original demo: three levels, and the Guide-Bot, free. Press Enter to download it.",
        (Some(Game::Descent1), true) => "The whole game of 1995, from your own copy.",
        (Some(Game::Descent1), false) => "The whole game of 1995, played from your own copy. Press Enter to show FreeFall where it is.",
        (Some(Game::Descent2), true) => "The whole game of 1996, movies and all, from your own copy.",
        (Some(Game::Descent2), false) => "The whole game of 1996, movies and all, played from your own copy. Press Enter to show FreeFall where it is.",
        (None, _) => "Back to the surface.",
    }
}

fn bold(c: Color) -> Style {
    Style::new().fg(c).add_modifier(Modifier::BOLD)
}

fn draw(f: &mut Frame, m: &Menu) {
    let area = f.area();
    shaft::draw(area, f.buffer_mut(), if m.moves == Some(true) { m.start.elapsed().as_secs_f32() } else { STILL });
    let w = area.width.min(if m.copy.is_some() { 80 } else { 66 });
    let inner = w.saturating_sub(6) as usize;
    let (mut l, keys, title) = if let Some(c) = &m.copy { copy_lines(m, c, inner) } else { menu_lines(m, inner) };
    if let Some(j) = &m.job {
        let n = j.progress.done.load(Ordering::Relaxed);
        l.push(match j.game.demo().filter(|_| m.copy.is_none()) {
            Some(d) => {
                let k = (n.min(d.bytes) * 24 / d.bytes) as usize;
                Line::from(vec![
                    Span::styled("Downloading ", Style::new().fg(TEXT)),
                    Span::styled("█".repeat(k), Style::new().fg(ORANGE)),
                    Span::styled("░".repeat(24 - k), Style::new().fg(DIM)),
                    Span::styled(format!(" {} of {}", mb(n), mb(d.bytes)), Style::new().fg(TEXT)),
                ])
            }
            None => Line::styled(format!("Unpacking the game... {}", mb(n)), bold(ORANGE)),
        });
    } else if let Some(n) = &m.note {
        l.push(Line::styled(n.clone(), Style::new().fg(if n.ends_with("to fly.") { GREEN } else { RED })));
    }
    let text = Paragraph::new(l).wrap(Wrap { trim: false }).style(Style::new().bg(BACK).fg(TEXT));
    let logo = if m.copy.is_none() && area.height >= 24 { 5 } else { 0 };
    let h = (text.line_count(w.saturating_sub(6)) as u16 + 2).min(area.height.saturating_sub(logo));
    let top = (area.height - h - logo) / 2;
    if logo > 0 && area.width >= 40 {
        let lw = LOGO[0].chars().count() as u16;
        let r = Rect { x: (area.width - lw - 4) / 2, y: top, width: lw + 4, height: 4 };
        f.render_widget(Clear, r);
        let c = [Color::Rgb(255, 206, 96), Color::Rgb(255, 158, 60), Color::Rgb(232, 96, 40)];
        let lines: Vec<Line> = LOGO.iter().zip(c).map(|(s, c)| Line::styled(format!("  {s}"), Style::new().fg(c))).collect();
        let mut lines = lines;
        lines.insert(0, Line::raw(""));
        f.render_widget(Paragraph::new(lines).style(Style::new().bg(BACK)), r);
    }
    let r = Rect { x: (area.width - w) / 2, y: top + logo, width: w, height: h };
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(ORANGE).bg(BACK))
        .title(Line::styled(title, bold(AMBER)).centered())
        .title_bottom(Line::styled(keys, Style::new().fg(AMBER)).centered())
        .padding(Padding::horizontal(2));
    f.render_widget(Clear, r);
    f.render_widget(text.block(block), r);
}

type Lines = (Vec<Line<'static>>, &'static str, &'static str);

fn menu_lines(m: &Menu, inner: usize) -> Lines {
    let mut l = vec![Line::raw("")];
    let heads = [(0, "OUR OWN"), (1, "FREE DEMOS"), (3, "YOUR OWN COPY")];
    for (i, g) in ALL.iter().enumerate() {
        if let Some((_, h)) = heads.iter().find(|(at, _)| *at == i) {
            l.push(Line::styled(*h, Style::new().fg(DIM)));
        }
        let (right, c) = match (m.ready[i], g.demo()) {
            (true, _) => ("ready".to_string(), GREEN),
            (false, Some(d)) => (format!("download, {}", mb(d.bytes)), DIM),
            (false, None) => ("add your copy".to_string(), DIM),
        };
        l.push(entry(g.title(), &right, c, i == m.sel, inner));
    }
    l.push(entry("Quit", "", DIM, m.sel == ALL.len(), inner));
    l.push(Line::raw(""));
    l.push(Line::raw(about(m.game(), m.ready.get(m.sel).copied().unwrap_or(false))));
    let keys = if m.job.is_some() { " Esc: stop " } else { " Up/Down: choose   Enter: go   Esc: quit " };
    (l, keys, if m.job.is_some() { " Fetching " } else { " Which mines? " })
}

fn entry(title: &str, right: &str, c: Color, on: bool, inner: usize) -> Line<'static> {
    let gap = inner.saturating_sub(title.chars().count() + right.chars().count() + 3).max(1);
    Line::from(vec![
        Span::styled(if on { " > " } else { "   " }, bold(ORANGE)),
        Span::styled(title.to_string(), if on { bold(AMBER) } else { Style::new().fg(TEXT) }),
        Span::raw(" ".repeat(gap)),
        Span::styled(right.to_string(), Style::new().fg(c)),
    ])
}

fn copy_lines(m: &Menu, c: &Copy, inner: usize) -> Lines {
    let two = m.game() == Some(Game::Descent2);
    let t = if two { "Descent II" } else { "Descent" };
    let shop = if two { "https://www.gog.com/en/game/descent_2" } else { "https://www.gog.com/en/game/descent" };
    let step = |n: &'static str, s: String| Line::from(vec![Span::styled(n, bold(ORANGE)), Span::raw(s)]);
    let mut l = vec![
        Line::raw(""),
        Line::raw(format!("FreeFall plays the whole of {t} from the copy you own.")),
        Line::raw(""),
        step("1  ", format!("Get {t} on GOG or Steam.")),
        Line::styled(format!("   {shop}"), Style::new().fg(DIM)),
        step("2  ", "Already installed? Press Enter to look for it.".into()),
        step("   ", "Or give GOG's installer (.exe or .sh) or the game's folder: type".into()),
        step("   ", "or paste its path, or drop the file on this window.".into()),
        Line::raw(""),
    ];
    if !c.found.is_empty() {
        l.push(Line::styled("Found on this computer:", Style::new().fg(AMBER)));
        for (i, p) in c.found.iter().enumerate().skip(c.sel.saturating_sub(3)).take(4) {
            let on = i == c.sel && c.path.is_empty();
            l.push(Line::styled(format!("{} {}", if on { ">" } else { " " }, tail(&name(p), inner.saturating_sub(2))), if on { bold(AMBER) } else { Style::new().fg(TEXT) }));
        }
    }
    l.push(Line::from(vec![Span::styled("Path: ", Style::new().fg(AMBER)), Span::raw(tail(&c.path, inner.saturating_sub(7))), Span::styled("█", Style::new().fg(ORANGE))]));
    let keys = if m.job.is_some() {
        " Esc: stop "
    } else if !c.path.is_empty() {
        " Enter: use this path   Esc: back "
    } else if !c.found.is_empty() {
        " Enter: use the one marked   Up/Down: choose   Esc: back "
    } else {
        " Enter: look again   Esc: back "
    };
    (l, keys, " Your own copy ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::{Terminal, backend::TestBackend};

    fn shown(m: &Menu, w: u16, h: u16) -> String {
        let mut t = Terminal::new(TestBackend::new(w, h)).unwrap();
        t.draw(|f| draw(f, m)).unwrap();
        t.backend().to_string()
    }

    #[test]
    fn paths_as_pasted() {
        assert_eq!(clean_path(" '/a b/c.sh' "), PathBuf::from("/a b/c.sh"));
        assert_eq!(clean_path("file:///a%20b/%C3%A5.sh"), PathBuf::from("/a b/å.sh"));
        #[cfg(not(windows))]
        assert_eq!(clean_path(r"/a\ b/c\(1\).exe "), PathBuf::from("/a b/c(1).exe"));
    }

    /// Everything fits 80x24, whichever entry is marked, and any size draws.
    #[test]
    fn fits_80x24() {
        let mut m = Menu::new();
        m.note = Some("There is no full Descent or Descent II in /a/rather/long/path/that/needs/more/than/one/line/to/show.".into());
        for i in 0..=ALL.len() {
            m.sel = i;
            let s = shown(&m, 80, 24);
            for want in ["The Cinder Reach", "Descent II, the demo", "Quit", "one/line/to/show", "Esc: quit"] {
                assert!(s.contains(want), "{want} missing:\n{s}");
            }
        }
        m.sel = 4;
        m.copy = Some(Copy { found: (0..6).map(|i| PathBuf::from(format!("/x/setup_descent_2_{i}.exe"))).collect(), sel: 5, path: "/very/long".repeat(20) });
        let s = shown(&m, 80, 24);
        for want in ["game/descent_2", "setup_descent_2_5.exe", "Path: ...", "one/line/to/show", "Esc: back"] {
            assert!(s.contains(want), "{want} missing:\n{s}");
        }
        for (w, h) in [(1, 1), (10, 3), (40, 12), (200, 60)] {
            shown(&m, w, h);
            m.copy = None;
            shown(&m, w, h);
        }
    }
}

#[cfg(all(test, unix))]
mod asks {
    #[test]
    fn only_a_terminal_that_knows_the_mode_can_hold_a_frame() {
        assert!(super::can_hold(b"\x1b[?2026;2$y\x1b[?62;22c"));
        assert!(!super::can_hold(b"\x1b[?2026;4$y\x1b[?61;1;21;22c")); // GNOME Terminal 0.84
        assert!(!super::can_hold(b"\x1b[?2026;0$y\x1b[?1;2c"));
        assert!(!super::can_hold(b"\x1b[?1;2c"));
    }
}
