# FreeFall

A six-degrees-of-freedom mine shooter drawn in the terminal, on the engine
of a 1995 classic (DXX-Rebirth). It opens on a menu of what to fly (David,
2026-12-23): our own levels, the free demos of Descent 1 and 2, or the full
games from the player's own copy.

It was called **Pedigree** until 0.10.5 and had only our own levels; David
renamed the title, the repository and everything else on 2026-12-23.
Pedigree's pilots and saved games are brought along on the first start
(`bring_old_pilots` in `launcher/src/games.rs`).

## Identity rules

- The title is **FreeFall** (ids, files and folders: `freefall`). Our own
  campaign is **The Cinder Reach**.
- The menu and the store page name Descent and Descent II for what they
  are. Our own campaign keeps to its own world: none of Descent's names,
  robots, places, weapons or texts in its menus, HUD, messages, briefings.
- Player-visible names in the engine go through `DXX_OURS(ours, theirs)`
  (`common/include/freefall_text.h`).

## The menu and the three engines (2026-12-23)

- `launcher/` (Rust + Ratatui) is the program av starts. It runs an engine
  with `-hogdir` and `D1X_REBIRTH_HOME`/`D2X_REBIRTH_HOME` set, waits, and
  shows the menu again. Installed: engines in `lib/` (`reach`, `descent1`,
  `descent2`), our data in `data/`. In a checkout it finds `build/term`,
  `build/d1` and `build/d2` itself.
- SConstruct: `term=1` draws in the terminal (`DXX_USE_TERM`);
  `originals=1` with it plays the original games' data under their own
  names. `DXX_OWN_CONTENT` is term without originals: our names and data.
- **Demos are downloaded, never shipped:** Descent 1's may be passed on
  unmodified, but Descent 2's license rules out bundling it with another
  product. From icculus.org/d2x/data, pinned by sha256.
- **Own copies:** GOG's `.sh` (a zip) and `.exe` (Inno Setup, read by the
  `inno` crate, nothing run), a folder, or where GOG and Steam install.
  Tested on GOG's Descent 1.0.2 `.sh` and Descent 2 1.1 `.exe`.
- Files: `~/.local/share/freefall/{demo1,demo2,descent1,descent2}` for
  game data, `~/.local/state/freefall/{reach,...}` for pilots and saves.
- Raise the version in `launcher/Cargo.toml` and `FREEFALL_VERSION`
  (term/freefall_term.h) together.
- `launcher/THIRD-PARTY.txt` lists the crates' licenses: refresh it when
  the dependencies change.

## Flicker (2026-12-24)

- GNOME Terminal (VTE 0.84) has no synchronized output (it answers mode 2026
  with 4, permanently off), so nothing may be painted twice and a waiting
  screen must send nothing.
- Pictures that work out cells (half blocks, sextants, Braille, and chafa in
  24-bit color, Mosaic included) go through `av_cells_*` in term/av_half.c:
  text laid over the cells, only changes sent. Before 0.11.2 Mosaic sent
  22 MB/s in a waiting menu. Caca, and chafa with fewer colors, still paint
  the text over the picture every frame.
- The render thread draws at most 60 frames a second.
- The first screen asks for mode 2026 (`whole_frames` in
  launcher/src/screen.rs) and moves its shaft only where it is there.
- Test with the player's own Picture setting, not only the default.

## Multiplayer (checked 2026-12-24)

- Two copies on one machine: start both with `-no-tracker` (keeps the game
  off the public list) and different `-udp_myport`; the second joins by
  "Join game manually", localhost, port 42424. The LAN search holds port
  42424 while open, so host first.
- Fixed in 0.11.1: a guest killed by the host saw the host at -1
  (`multi_do_kill_host` took the sender for the player who died). It is
  DXX-Rebirth's issue 796; sent upstream 2026-12-24 as their PR 950, from
  the fork sandbranch/dxx-rebirth (branch `multi-kill-host-victim`, also
  local here; keep both until it is merged).
- Open: The Cinder Reach has one start per level and a match needs eight
  ("Not enough start positions").
- Open: without key releases (no kitty protocol), a second press of the same
  key within 0.55 s is taken for the first still held (`hold_press` in
  term/av_keys.c): "hello" arrives as "helo", quick double Downs move one.

## What was checked (2026-11-27)

- **No free data set exists.** Freescent (2007) is placeholders with no
  licence of its own and non-free sounds; the Open Descent Foundation's
  SourceForge project (GPL-2, last code 2008) holds Descent 3 tools only;
  Flight Back never shipped content. Texture packs from dxx-redux and the
  D2X-XL community are reworked original art, not usable.
- **Engine:** github.com/dxx-rebirth/dxx-rebirth (active). Parallax's code
  is for non-commercial use only; Rebirth's own code is GPLv3 with an
  exception for that conflict. The software renderer is still in
  (`opengl=0`, SDL1 only). Parallax's data compiler survives: `bmread.cpp`
  reads `bitmaps.tbl` plus source art and the PIG can be rebuilt, so our art
  goes through the original pipeline. The built-in editor is experimental.
- **Walls to start from:** nburri/d2xx-ai-textures, CC0 1.0. 50 designs,
  163 files with animation frames (rock, lava, metal, grates, lights, panels,
  fan, doors), made from text prompts only with no image input; they read
  well at 64x64. Files are named after the textures they stood in for
  (`rock072`): give them our own names. Credit Nicolas Burri in the README.

## Repo and build (2026-11-27)

This folder is a git repo on DXX-Rebirth (remote `upstream`, full history;
`main` starts at upstream 3155f19a3). Ours so far:

- `term/`: the terminal layer. `term/av_*.c` and their headers are the
  shared Asciiverse frontend copied from Aftershock (all ours, clean room,
  GPL-2.0-or-later): pictures (half, sextant, Braille, chafa, caca),
  terminal setup, render thread, key decoding, pointer, look. `term/gr.cpp`
  is Rebirth's SDL software video file reworked: the 8-bit canvas goes
  through the palette to RGB and into `av_render_submit`. Terminal keys are
  pushed into SDL's queue as key events, so the engine's own key handling is
  untouched. SDL2 runs on its dummy video driver (no window) for sound,
  timing and events. `term/av_overlay.c` draws the status line, the
  bottom row kept out of the picture: shields, energy, gun, missiles,
  miners, invulnerability, the countdown, spare ships and score in real
  terminal text. gauges.cpp reports them while drawing the HUD
  (`term/freefall_hud.h`) and no longer draws its own corner text in the
  term build; gr_flip hands each frame's report over, so menus and
  briefings leave the bar empty. HUD messages (pick-ups, warnings) are
  terminal text too, centred in the top rows over the picture darkened
  (hud.cpp reports them). Every other line of text the engine draws on
  the screen (menus, dialogs, briefings, high scores, credits) is
  terminal text as well: gr_string and gr_ustring (common/2d/font.cpp)
  hand each line over with its screen position and palette colour
  (a colour font's most used bright colour) instead of drawing pixels,
  text drawn into an off-screen bitmap excepted; characters drawn one at
  a time (briefings) join into lines; a picture drawn over the screen
  afterwards (show_fullscr, so every dialog box) hides the text under
  it. av_overlay.c places each line at its cell over the picture
  darkened (the half-block family) or writes it after the frame
  (chafa, caca). The big font loses its size this way.
- Engine hooks, each marked `FreeFall:` and behind `DXX_USE_TERM`: `main`
  strips our options (`--video=`, `--symbols=`), `event_poll` pumps the
  terminal first, and the console never prints to stdout (stdout is the
  picture). `SConstruct` has a `term` option.
- Tools not on the system: SCons in a venv at
  `~/.local/share/freefall-tools`, PhysicsFS 3.2.0 built static into
  `build/deps` (sha256 1991500e...d560).

Releases (from v0.9.0, 2026-11-28): set `FREEFALL_VERSION` in `term/freefall_term.h` first (the smoke test checks the menu shows it), then a `v*` tag runs
`.github/workflows/release.yml` (DXX-Rebirth's own workflows are gone):
Linux x86-64 and ARM64 on Ubuntu 22.04 with GCC 14 from the toolchain PPA
(the engine needs C++23 deducing this, so GCC 13 is too old).
`asciiverse/build.sh` builds SDL2, SDL2_mixer (stb_vorbis only) and
PhysicsFS static from pinned tarballs, takes libpng, zlib, chafa and GLib
from their static archives, and links libstdc++ in: the binary needs libc
and libm only, SDL loads ALSA, PulseAudio, PipeWire and udev at run time.
`asciiverse/stage.sh` lays out the archive. Test the release
build locally in `docker run ubuntu:22.04` (`--memory=4g`) on a fresh
clone. Our tags are plain `vX.Y.Z`; the upstream remote's tags are
DXX-Rebirth's, so never `git push --tags`, push our tag by name.

macOS and Windows (from v0.10.3, 2026-12-23): `asciiverse/build-port.sh`
builds them the way build.sh builds Linux, from the same pinned SDL2,
SDL2_mixer and PhysicsFS, with clang, no chafa or libcaca, no libpng
(screenshots off) and no LTO. The release workflow makes the hog once
(`data` job). macOS: both architectures on the Intel runner (ARM64
cross-compiled with -arch), macOS 11 and newer, system frameworks only;
smoke-tested on x86-64 only. Windows: in MSYS2 (UCRT64 on windows-2025,
CLANGARM64 on windows-11-arm), one static console .exe, smoke-tested in
ConPTY by `asciiverse/smoke-windows.py`. The terminal layer is
Aftershock's portable one (av_term.c: termios on POSIX, the console in VT
mode on Windows; av_clock.h, av_keys.c, av_evdev.c to match).
`term/freefall_home.c` covers an engine started without the menu on
Windows: `D2X_REBIRTH_HOME` = `%LOCALAPPDATA%\freefall\` and
`-hogdir` = `data\` beside the program (physfsx.cpp reads the variable
on Windows in the term build). Engine changes for it, marked `FreeFall:`:
the term build uses the SDL message box file's term path on macOS and
Windows too (no message box can block the game), a console program
(`-mconsole`), the x86 crash handler stubbed on ARM64 (except.cpp),
nvparse.h without libstdc++'s `.base()`, and the make_unique configure
tests discard their results (libc++ marks them nodiscard). Local check
on rover: the Windows builds cross-compile with llvm-mingw.

Build and run (always under the 4G scope, as in Aftershock):

    export PKG_CONFIG_PATH=$PWD/build/deps/lib/pkgconfig
    systemd-run --user --scope -q -p MemoryMax=4G ~/.local/share/freefall-tools/bin/scons -j8 \
        d1x=0 d2x=1 sdl2=1 opengl=0 term=1 sdlmixer=1 sdlimage=0 builddir=build/term
    ./build/term/d2x-rebirth/d2x-rebirth -nosound -nomusic --video=sextant

It needs a real tty (test through `script` with `stty cols/rows`, as in
Aftershock). Tests always pass `-nosound -nomusic` and a scratch `HOME`.
Pictures, keys, the pilot prompt and the menus work (2026-11-27).

Picture and resolution: Options, Graphics, Picture... lists the pictures
built in (half blocks, sextants, Mosaic, Braille, chafa three ways, caca;
Mosaic, picture 7 since 2026-12-14, is chafa with blocks, sextants and
the diagonal wedges only, `--video=chafa --symbols=mosaic`); the
choice is saved as `picture=N` in `~/.d2x-rebirth/freefall.cfg` and
`--video=` overrides it. The engine resolution always follows the terminal
and the picture (`choose_resolution` in term/gr.cpp: square pixels, a whole
multiple of cols by rows*2, at least 2 for sextants and Braille, between
320x200 and 1920x1200) and is reapplied on a resize through
`term_apply_resolution` in menu.cpp. The engine's resolution menu, focus
grab and original-CD track order are left out of the term build
(`DXX_NOT_IN_TERM` in menu.cpp).

## Data pipeline

`tools/pdc` (Python 3 with numpy and Pillow; a build tool, never shipped)
compiles `data/` into `build/data/freefall.hog`:

    python3 -m tools.pdc.build            # writes build/data/freefall.hog
    ./build/term/d2x-rebirth/d2x-rebirth -nosound -nomusic -hogdir build/data

Inside the hog the engine's internal file names stay (`descent2.ham`,
`groupa.pig`, `default.256`, `descent.tex`, ...); players never see them.
The engine looks for `freefall.hog` and the built-in campaign
`freefall.mn2` (term build only). What each module writes:

- `palette.py`: our palette (grey ramp, thirteen hue ramps, glows; 254 and
  255 reserved) and its 34-level fade table.
- `font.py`: fonts from `data/fonts/freefall5x7.txt`, our own pixel font;
  colour fonts for menus, mono for the HUD, `h` versions at double size.
- `pcx.py`, `art.py`: menu pictures; generated rock and the title word for
  now. The term build reads PCX itself (no SDL_image).
- `text.py`: `descent.tex` from `data/text/strings.txt`, all 649 UI
  strings in our own words. World names in it (weapons, power-ups, modes,
  difficulty) are placeholders to rename together; a few more sit in
  engine source behind `FreeFall:` hooks (gauges.cpp, powerup.cpp).
  Never a trailing space in strings.txt.
- `tables.py`: the HAM (game tables), PIG (bitmaps) and S22/S11 (sounds).
  The HAM layout is bm_read_all's order in similar/main/bm.cpp and ends
  with the full 2620-entry bitmap translation table.
- `walls.py`: `data/walls/*.png` (64x64) into the PIG and the texture
  list; texture numbers follow `data/walls/SOURCES.txt`, which also says
  where each wall came from. `import_walls.py` brings walls in from
  nburri/d2xx-ai-textures (CC0, Nicolas Burri) under our names. Lines
  of kind `frame:` (lava0 to lava8) are the frames of one animated wall
  (`lava`), run by an effect clip (eclip, 130 bytes: a vclip plus the
  texture it swaps); its tmap_info sets light, damage (shields a
  second) and the volatile flag (`ANIMATED` in walls.py).
- `model.py`: polygon models in the engine's bytecode (interp.cpp) with
  their 734-byte HAM record; flat-shaded convex hulls for now (the player
  ship is model 0).
- `gauges.py`: HUD pictures: our reticle (cross, gun pips, missile ticks)
  and lives icon in low and doubled high resolution; every other gauge
  slot is a blank, so no placeholder boxes show.
- `level.py`: levels drawn as text, `data/levels/*.txt` into `.rl2`
  (version 8 mine, game data version 31): stacked layers of characters,
  one 20-unit cube per character, its letter the wall set (`g b u r o m
  v k i a`: rocks, metal room, moss, vein rock, works, lava floor),
  upper case adds a ceiling lamp), `@` the start facing up the page.
  Static light is computed per corner from the lamps. Markers: `*` a
  drone, `^` a wasp, `#` a brute, `$` a sentry turret (never moves; robots turn toward the start), `F` the Foreman (the boss), `~` a spark (kamikaze), `&` the reactor (120 shields, set in the level header), `+`
  shield boost, `%` energy, `!` four missiles, `W` the Spray Gun, `J` the Ion Gun, `?`
  four Seeker missiles. `=` is a cube with an
  auto-closing sliding door on each open side, `L` the same locked until
  the reactor dies (listed as the reactor's links). `X` is past the
  exit: the side into it is a glowing illusion wall with an exit trigger.
  `E` is an energy station and `H` a repair bay (segment specials 1 and
  2; the engine gives 25 a second up to 100 while you sit in the cube),
  metal cubes with glowing walls drawn by `stations.py`. `P` is a miner
  to pick up (the engine's hostage, type 3, drawn with the texture
  mapper as a rod, so its frames must be 64x64; our sprite waves); the
  engine's hostage texts say miner (strings.txt, DXX_OURS in gameseq,
  gamecntl, gamerend). `Z` is a robot
  maker (works walls; segment special 4, a 20-byte matcen record) that
  makes the robots on the level's `makes = *^~` line (drones by
  default), and `T` a trigger cube: open walls (type 4) on every way
  into it carry one matcen trigger (type 2) linked to all the makers,
  so flying in starts them; each maker has three goes. Build test
  levels from another folder with `--levels DIR`.
- `objmodel.py`: free OBJ models (with MTL colours) into polygon models:
  turned and scaled, reduced to a face budget by vertex clustering,
  flat neighbours merged, then a BSP tree written as OP_SORTNORM nodes
  (the engine has no depth buffer; each node draws the far side of its
  plane first). `data/models/MODELS.txt` says which file fills which
  model slot, its size, face budget and repainted materials (`tint=`),
  and `floor=1` for things standing on a cube's floor. In use (Kenney's
  Space Kit, CC0, licence beside the files): the player's ship
  (craft_speederA), drone (craft_speederD, red), wasp (craft_racer,
  acid green), brute (craft_cargoA, purple), sentry (turret_single). The
  Scenery (slots 7 to 11, level markers `0` to `4`): barrels and a big
  tank that blow up when shot, a generator, a relay machine and a
  boulder that do not; the engine's clutter objects (type 11), set on
  the floor of their cube, with the collision sphere lowered so its top
  meets the model's (`scenery=1` in MODELS.txt). The
  hand-made shapes in model.py stay as defaults for any slot the
  manifest leaves out. Quaternius turrets lose too much at a 300-face
  budget; check a model with the preview renderer before using it.
- `doors.py`: door frames drawn by code (two steel halves with a hazard
  edge parting sideways; the gap is colour 254, which cuts through the
  wall behind), one wall animation, used over the `plate` wall.
- `sounds.py`: every sound synthesised in code (gun, drone shot,
  missile, flare, two explosions, spark, clank, hits, HUD beeps, the
  drone's chirp), 22050 Hz into `descent2.s22` and halved into `.s11`,
  plus the table from the engine's sound slots to them (all other slots
  silent). Our weapons and the drone use slots 2 to 8. Test sound
  without speakers with `SDL_AUDIODRIVER=disk SDL_DISKAUDIOFILE=out.raw`
  (44100 Hz stereo s16).
- `sprites.py`, `combat.py`: what fights, all drawn by code: shots,
  muzzle flashes, explosions, the warp-in, a pick-up glow (animation
  slots fixed by the engine: 2 small explosion, 61 warp-in, ...);
  weapons in the engine's slots (0 the Pulse gun, 5 the drone's shot,
  8 the Impact missile, 9 the flare, 12 the Spray Gun (the engine fans
  three bolts per shot), 13 the Ion Gun, 15 the Seeker (homing); the rest copy the Pulse
  gun); the
  drone robot (model 1, AIB_NORMAL); every pick-up type shows the glow.

Music: Juhani Junkala's CC0 Retro Game Music Pack (`data/music`, OGG at
half volume, SOURCES.txt), listed in `descent.sng` in the engine's order
(title, briefing, credits, end of level, end of game, then level songs in
turn). SDL_mixer plays OGG from the hog; MIDI is avoided (it needs a
soundfont on the player's machine).

Briefings: `data/text/briefing.txt` goes into the hog as `freefall.tex`
(plain text) and the mission file names it as briefing and ending.
`$S<n>` starts the screens before level n (the ending is the number
after the last level, patched in titles.cpp for our built-in campaign),
`$Zbrief.pcx` loads the background (no space after `$Z`; `briefb.pcx`
in high resolution, both drawn by art.py), `$D1 brief.pcx 0 0 20 22 272
166` places the text box (320x200 units, scaled), `$C<n>` picks a colour
(6 amber, 2 grey, 1 green), `$P` starts a page, and the file ends with a
bare `$S`, or the last screen runs on past the end of the text. Lines
40 characters at most.

Credits: `data/text/credits.txt` becomes `credits.tex` (`$` big, `*`
heading, `;` comment), rolled by the main menu's Credits and after the
ending, over `stars.pcx` with the `credits.256` palette. Without it the
Credits item aborted the game.

Campaign so far (2026-11-27): level01 First Light, level02 Deep Seam
(gold gallery, wasp nests, two brutes at the reactor hall), level03
Greywell (two moss cave loops, the reactor in a grotto above), level04
The Furnace (works corridor, a two-high lava hall, the reactor beyond),
level05 Foreman's Hall (the Spray Gun and Seekers on two branches, a gallery
with an energy station and a repair bay, the Foreman in a red hall);
`python3 -m tools.pdc.check` says what each level holds and whether
every cube and the exit can be reached; every
`data/levels/*.txt` becomes a level of `freefall.mn2`, in name order.
Robots: drone (model 1), wasp (model 4, fast, rapid stings, weapon 10),
brute (model 5, slow, 60 shields, two guns, heavy bolts, weapon 24,
drops a shield boost half the time), sentry (model 6), and the boss, the
Foreman (model 12, Kenney's craft_miner, 260 shields, three guns firing
drill bolts, weapon 26). The boss is the engine's boss type 1: it cloaks
and teleports when hurt, makes the player invulnerable while it dies,
and its death works like the reactor's (countdown, `L` doors open); the
engine removes a reactor from a level that has a boss. D2 boss types
(21 and up) spew the original's robot numbers, so never use them. A
robot's shields come from its robot table entry, not from the level.
A robot's second weapon (weapon2) made ours fire almost every frame
(the engine's pacing expects firing animations), so robots use one.
The spark (model 13, the drone's hull in yellow and black) is the
engine's kamikaze: it flies straight at the ship and blows up on contact
(`badass` 12 is its blast). It must have a gun and fire now and then:
the AI only starts a robot chasing through its firing, and a melee or
gunless robot of ours never moved. Robot drag sets top speed (about
the AI's push over drag); above about 0.3 robots crawl, which ours did
until 2026-11-27. Robots with guns keep their distance and circle
(the engine's AI), so they come at you slowly. level.py takes shields,
mass and drag from combat.ROBOTS. The debug log lists each robot's AI
mode, states, position and speed.

First flight 2026-11-27: `level01.txt` ("First Light", 54 cubes, a metal
start room, rock tunnels, a shaft up to a cavern) loads, renders and
flies; walls stop the ship. Same day: six drones that hunt and shoot
back, the Pulse gun and Impact missiles, and the exit in the top of the
dome; leaving ends the mission on the score table. Keys: W/S thrust, A/D
slide, arrows turn, Q/E bank, C/X slide up/down; the term build puts
the guns on Space (and Ctrl where the terminal reports it), missiles on
F or Enter, flares on G (kconfig.cpp), because a plain terminal never
reports Ctrl alone. Pilots made before that keep their saved keys.
Without key releases a tap counts as held about half a second, so
reloads shorter than that fire twice per tap (missiles reload in 0.6 s).
The score table starts with our own pilots, and our digit 1 is as wide
as the others (glyph 132, the original's wide 1, is our slider end).
Reactor and escape: destroying the reactor opens the `L` doors and starts
the countdown, also on our last level (cntrlcen.cpp and gamerend.cpp
skip it on the original's last level). Names the engine hard-codes
(weapon key labels, missile camera labels, the helper robot, automap
system names, pick-up and multiplayer texts) go through
`DXX_OURS(ours, theirs)` from common/include/freefall_text.h.

Parallax's own compiler (`bmread.cpp`, editor builds only) reads
BITMAPS.TBL and writes a PIG but no longer a HAM, so we write both
ourselves.

Testing: `FREEFALL_FRAME=path.ppm` makes the game keep its latest frame
as a PPM. `FREEFALL_DEBUG=path` appends every key event the terminal
layer gives the engine and, four times a second, the ship's position,
orientation, segment, thrust and control state, shields (`sh=`) and
energy (`en=`) (term/gr.cpp), and every hit on the player (`hurt N by
type T id I`, collide.cpp). `FREEFALL_FRAMES=dir` keeps a numbered PPM
every half second, for looking at a fight afterwards. Player gun points
more than 5 units from the ship's centre never fire (laser.cpp). `tools/test/keyrun.sh OUT "4:ace\r|2:\r|1:\r|1:\r|..."` plays the game
with keys on a schedule (a new pilot, New game, first level,
difficulty; briefings and score screens then want Enter or Space) in a
fresh HOME, inside a 2 GB memory cap, and leaves frames, the last frame
and the debug log in OUT; `tools/test/sheet.py` lays frames side by
side, and `tools/test/screen.py OUT/out.txt screen.png` replays the
recorded terminal stream into a picture of the whole screen (picture
plus status line; the frames hold only the engine's canvas); with
`--message` it stops at the first frame showing a message,
`--find=TEXT` at the first showing TEXT, `--back=K` K frames before the
end (the last frames are often the quit clearing the screen; static
screens send few frames). `FREEFALL_TEXTLOG=path` (set by keyrun.sh as
OUT/text.txt) logs every line of text handed to the terminal: x, y,
w, h, centred, palette colour, text. `tools/test/vpad.py "8:a|2:b|1:ly=-32000|..."`,
started just before keyrun.sh, plugs in a virtual Xbox 360 pad through
/dev/uinput (writable here) and plays a schedule on it; SDL maps it like a
real one. The pad was checked with it on 2026-11-28: A and B in menus and
briefings, both sticks, the trigger fire, all on DXX-Rebirth's own
game-controller defaults (kconfig.cpp), no changes needed. A pad plugged
in mid-game is found too, except under `env -i` (the recording script),
so the pad goes in before the game there.

`tools/test/pilot.py OUT/dbg.txt --start=6 --time=S --log=FILE`, started
beside keyrun.sh with `FREEFALL_DEBUG_HZ=20`, is an autopilot on that pad:
it plans routes over the level files (cubes of 20 units), steers by the
ship state in FREEFALL_DEBUG (which also logs `play lvl= fly= cc= cd=
dead= end=` and the reactor), shoots robots it can see while weaving,
picks up the miners, shoots the reactor, flies out, presses A outside
flight, backs off and shoots when stuck (barrels), and ends with time and
deaths per level. `--levels=DIR` plans on another levels folder, for a
test hog built with `python3 -m tools.pdc.build --out DIR --levels DIR`
(one level copied as level01.txt flies it alone). Pad signs: +rx turns right, +ry pitches the nose down,
RB lowers the right wing. Always run the game in tests through it, or another memory cap: a
runaway quit loop once took the whole machine down (2026-11-27). When
driving it through `script`, the input pipe closing at the end arrives as
Ctrl-D (fire plus slide right); a key sent in the same instant as the
Enter that starts the game can be lost. A quit signal asks the engine
to quit once and exits two seconds later if a screen ignores it
(term/gr.cpp). Errors from `Error()` go to stderr only and are lost
behind the picture; read gamelog.txt with `-verbose`, or run under
`gdb -batch -ex run -ex bt`.

## Free content to draw on (checked 2026-11-27)

Licences read at the source; nothing taken yet beyond the walls.

- Kenney.nl, CC0 (no attribution): Space Kit (150 models: ships,
  turrets, structures), Sci-Fi Sounds (70), Impact Sounds (130), Particle
  Pack (80, explosion and weapon frames), Space Shooter Redux.
- Quaternius, only the OpenGameArt copies (CC0 License.txt inside):
  LowPoly Steampunk Turrets (37, 174 to 2429 faces), Animated Mech Pack,
  LowPoly Spaceships, Sci-Fi Essentials Kit. quaternius.com's own 2026
  licence forbids redistributing assets as a pack, so never from there.
- Freedoom (BSD-3): 242 flats at 64x64, sounds, explosion sprites, MIDI.
  LibreQuake (BSD-3 for models, textures, sounds): 234 sounds, 85 models,
  tech and metal textures. Both need their notice and credits shipped.
- OpenGameArt CC0 singles: Low Poly Bug Robot (VSG, 970 tris, animated),
  Low Poly Robot (Cough-E), SENTRY-2 and BA-2 meshes (Quandtum; meshes
  only, their textures came from elsewhere), rubberduck's 50 and 100 CC0
  SFX, SubspaceAudio's 512 SFX and 5 Chiptunes, Master484's and
  StumpyStrust's explosions. CC-BY 3.0 (credit needed): Little Robot Sound
  Factory sci-fi sounds, Matthew Pablo's boss theme. Skorpio's Space Ship
  Construction Kit under its GPL-3.0 option.
- Warzone 2100 (GPL-2.0+, some files with a credit term in
  COPYING.SECTION7): low-poly droid parts.
- Rejected: Sonniss GDC bundles (no redistribution as sound effects),
  Cube 2 media (freeware, per-file), Mod Archive (licence page not
  reachable; check each module).

## Plan

1. Our own terminal frontend, written clean (not borrowed; see the OmaQuake
   trouble in `../aftershock/CLAUDE.md`): half blocks and sextants, text HUD
   and menus over the picture, keys, mouse, pad, sound, session logging.
2. Our own palette, chosen for half blocks and sextants.
3. Walls from the CC0 pack, then our own to fill the gaps.
4. Robots and the player ship (models, animation, AI and weapon tables,
   bosses), power-ups, weapon effects, explosions.
5. Sounds and music of our own.
6. A test level first, to answer the open question early: does 6DOF flight
   down dark tunnels read at terminal resolution? Then the campaign,
   briefings and story.
