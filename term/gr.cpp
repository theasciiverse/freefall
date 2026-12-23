/*
 * This file is part of the DXX-Rebirth project <https://github.com/dxx-rebirth/dxx-rebirth/>.
 * It is copyright by its individual contributors, as recorded in the
 * project's Git history.  See COPYING.txt at the top level for license
 * terms and a link to the Git history.
 */
/*
 * Pedigree: video in the terminal.
 *
 * Made from similar/arch/sdl/gr.cpp, the SDL software video layer.  The
 * canvas is the same 8-bit buffer the software renderer always drew into;
 * where that file blitted it to an SDL window, this one converts it to RGB
 * through the palette and hands it to the shared Asciiverse picture code
 * (term/av_*.c).  See term/term.h.
 */

#include <algorithm>
#include <array>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <memory>
#include <vector>
#include <SDL.h>
#include "gr.h"
#include "grdef.h"
#include "palette.h"
#include "game.h"
#include "console.h"
#include "u_mem.h"
#include "dxxerror.h"
#include "gamefont.h"
#include "args.h"
#include "config.h"
#include "d_range.h"
#include "physfsx.h"
#include "pedigree_term.h"
#include "pedigree_text.h"
#include "object.h"
#include "d_levelstate.h"
#include "kconfig.h"
#include "timer.h"
#include "gameseq.h"
#include "cntrlcen.h"
#include "endlevel.h"
#include "window.h"

extern "C" {
#include "av_keys.h"
#include "av_overlay.h"
#include "pedigree_hud.h"
#include "av_pictures.h"
#include "av_render.h"
#include "av_term.h"
#include "libretro.h"
}

namespace pedigree {

namespace {

struct options
{
	const char *video = nullptr;	/* --video=, else the saved Picture */
	int symbols = AV_SYM_FINE;
	int color = AV_COLOR_TRUE;
	int cell_w = 10, cell_h = 20;
};

options opt;
const av_backend *backend;
av_config cfg;
int term_cols, term_rows;
bool term_up;

/* The canvas the renderer draws into, and the palette it is seen through
 * (0xRRGGBB, already stepped and gamma-corrected). */
std::unique_ptr<uint8_t[]> canvas_px;
unsigned canvas_w, canvas_h;
std::array<uint32_t, 256> colours;
std::vector<uint8_t> rgb;

bool starts_with(const char *s, const char *prefix, const char **rest)
{
	const auto n = std::strlen(prefix);
	if (std::strncmp(s, prefix, n) != 0)
		return false;
	*rest = s + n;
	return true;
}

int symbols_by_name(const char *s)
{
	if (!std::strcmp(s, "ascii"))
		return AV_SYM_ASCII;
	if (!std::strcmp(s, "block"))
		return AV_SYM_BLOCK;
	if (!std::strcmp(s, "mosaic"))
		return AV_SYM_MOSAIC;
	return AV_SYM_FINE;
}

/* Fits the canvas to the terminal, centred, as Aftershock does. */
void fit_canvas()
{
	const auto cw = cfg.cell_w ? cfg.cell_w : opt.cell_w;
	const auto ch = cfg.cell_h ? cfg.cell_h : opt.cell_h;
	av_config_init(&cfg);
	cfg.symbols = opt.symbols;
	cfg.color = opt.color;
	cfg.cols = std::max(term_cols, 1);
	/* The bottom row is the status line (av_overlay.c): the half-block
	 * family leaves it out of the picture itself, other pictures are made
	 * a row shorter. */
	const int reserve = backend && !av_half_family(backend) ? av_overlay_reserved_rows() : 0;
	cfg.rows = std::max(term_rows - reserve, 1);
	cfg.cell_w = cw;
	cfg.cell_h = ch;
	cfg.origin_col = 1;
	cfg.origin_row = 1;
}

void find_cell_size()
{
	int pw, ph;
	cfg.cell_w = opt.cell_w;
	cfg.cell_h = opt.cell_h;
	if (av_term_text_pixels(&pw, &ph) && term_cols > 0 && term_rows > 0 &&
		pw / term_cols >= 1 && ph / term_rows >= 1)
	{
		cfg.cell_w = pw / term_cols;
		cfg.cell_h = ph / term_rows;
	}
}

/* The engine resolution for this terminal and picture: square pixels at
 * the grid's own aspect (cols by rows*2, one pixel per half cell), a whole
 * multiple k of it.  k is at least what the picture can show in a cell
 * (sextants and Braille have two dots across and three or four down, so 2),
 * and large enough for 320x200, the size the menus and fonts are made for;
 * at most 1920x1200, where the software renderer gets slow. */
void choose_resolution(unsigned &w, unsigned &h)
{
	const int picture_rows = cfg.rows - (backend && av_half_family(backend) ? av_overlay_reserved_rows() : 0);
	const unsigned gw = std::max(cfg.cols, 1), gh = std::max(picture_rows, 1) * 2;
	const unsigned kmin = (backend == &av_backend_half) ? 1 : 2;
	unsigned k = kmin;
	while (gw * k < 320 || gh * k < 200)
		++k;
	while (k > 1 && (gw * k > 1920 || gh * k > 1200))
		--k;
	w = gw * k;
	h = gh * k;
}

/* The Picture setting, kept in pedigree.cfg in the player's folder. */
constexpr char picture_file[] = "pedigree.cfg";
int picture = 0;

int read_saved_picture()
{
	RAIIPHYSFS_File f{PHYSFS_openRead(picture_file)};
	if (!f)
		return 0;
	char line[64]{};
	const auto n = PHYSFS_readBytes(f, line, sizeof(line) - 1);
	if (n <= 0)
		return 0;
	int v;
	if (std::sscanf(line, "picture=%d", &v) == 1 && v >= 0 && v < AV_PICTURE_COUNT)
		return v;
	return 0;
}

void save_picture(int n)
{
	if (RAIIPHYSFS_File f{PHYSFS_openWrite(picture_file)})
	{
		char line[32];
		const auto len = std::snprintf(line, sizeof(line), "picture=%d\n", n);
		PHYSFS_writeBytes(f, line, len);
	}
}

/* Terminal keys become SDL key events.  libretro's key codes are SDL 1.2's,
 * so printable keys pass straight through; the rest are named here. */
SDL_Keycode sdl_key(unsigned code)
{
	switch (code)
	{
		case RETROK_UP: return SDLK_UP;
		case RETROK_DOWN: return SDLK_DOWN;
		case RETROK_LEFT: return SDLK_LEFT;
		case RETROK_RIGHT: return SDLK_RIGHT;
		case RETROK_INSERT: return SDLK_INSERT;
		case RETROK_HOME: return SDLK_HOME;
		case RETROK_END: return SDLK_END;
		case RETROK_PAGEUP: return SDLK_PAGEUP;
		case RETROK_PAGEDOWN: return SDLK_PAGEDOWN;
		case RETROK_DELETE: return SDLK_DELETE;
		case RETROK_PAUSE: return SDLK_PAUSE;
		case RETROK_PRINT: return SDLK_PRINTSCREEN;
		case RETROK_KP0: return SDLK_KP_0;
		case RETROK_KP1: return SDLK_KP_1;
		case RETROK_KP2: return SDLK_KP_2;
		case RETROK_KP3: return SDLK_KP_3;
		case RETROK_KP4: return SDLK_KP_4;
		case RETROK_KP5: return SDLK_KP_5;
		case RETROK_KP6: return SDLK_KP_6;
		case RETROK_KP7: return SDLK_KP_7;
		case RETROK_KP8: return SDLK_KP_8;
		case RETROK_KP9: return SDLK_KP_9;
		case RETROK_KP_PERIOD: return SDLK_KP_PERIOD;
		case RETROK_KP_DIVIDE: return SDLK_KP_DIVIDE;
		case RETROK_KP_MULTIPLY: return SDLK_KP_MULTIPLY;
		case RETROK_KP_MINUS: return SDLK_KP_MINUS;
		case RETROK_KP_PLUS: return SDLK_KP_PLUS;
		case RETROK_KP_ENTER: return SDLK_KP_ENTER;
		case RETROK_KP_EQUALS: return SDLK_KP_EQUALS;
		case RETROK_NUMLOCK: return SDLK_NUMLOCKCLEAR;
		case RETROK_CAPSLOCK: return SDLK_CAPSLOCK;
		case RETROK_SCROLLOCK: return SDLK_SCROLLLOCK;
		case RETROK_LSHIFT: return SDLK_LSHIFT;
		case RETROK_RSHIFT: return SDLK_RSHIFT;
		case RETROK_LCTRL: return SDLK_LCTRL;
		case RETROK_RCTRL: return SDLK_RCTRL;
		case RETROK_LALT: return SDLK_LALT;
		case RETROK_RALT: return SDLK_RALT;
		case RETROK_LMETA: return SDLK_LGUI;
		case RETROK_RMETA: return SDLK_RGUI;
		default:
			break;
	}
	if (code >= RETROK_F1 && code <= RETROK_F12)
		return SDLK_F1 + (code - RETROK_F1);
	if (code < 128)
		return static_cast<SDL_Keycode>(code);
	return SDLK_UNKNOWN;
}

void push_key(SDL_Keycode sym, bool down)
{
	if (const char *const dbg = std::getenv("PEDIGREE_DEBUG"))
		if (FILE *f = std::fopen(dbg, "a"))
		{
			std::fprintf(f, "key %d %s scan=%d t=%u\n", static_cast<int>(sym), down ? "down" : "up",
				static_cast<int>(SDL_GetScancodeFromKey(sym)), SDL_GetTicks());
			std::fclose(f);
		}
	if (sym == SDLK_UNKNOWN)
		return;
	SDL_Event e{};
	e.type = down ? SDL_KEYDOWN : SDL_KEYUP;
	e.key.state = down ? SDL_PRESSED : SDL_RELEASED;
	e.key.keysym.sym = sym;
	e.key.keysym.scancode = SDL_GetScancodeFromKey(sym);
	SDL_PushEvent(&e);
}

/* Modifiers come with each key from the terminal; the engine wants them as
 * keys of their own, held while the key is.  Ours are the ones we pressed
 * on the engine's behalf, so a real Shift held on a kitty terminal (which
 * arrives as its own key) is never released by us. */
unsigned synth_mods;

void sync_mods(unsigned mods)
{
	static constexpr struct { unsigned bit; SDL_Keycode key; } table[] = {
		{RETROKMOD_SHIFT, SDLK_LSHIFT},
		{RETROKMOD_CTRL, SDLK_LCTRL},
		{RETROKMOD_ALT, SDLK_LALT},
	};
	for (const auto &m : table)
	{
		const bool want = mods & m.bit, have = synth_mods & m.bit;
		if (want != have)
		{
			push_key(m.key, want);
			synth_mods ^= m.bit;
		}
	}
}

void on_key(unsigned code, int down, unsigned mods)
{
	const auto sym = sdl_key(code);
	switch (sym)
	{
		case SDLK_LSHIFT: case SDLK_RSHIFT:
		case SDLK_LCTRL: case SDLK_RCTRL:
		case SDLK_LALT: case SDLK_RALT:
			/* A real modifier key (kitty): pass it as it is. */
			push_key(sym, down);
			return;
		default:
			break;
	}
	if (down)
		sync_mods(mods);
	push_key(sym, down);
	if (!down)
		sync_mods(0);
}

int on_text_input()
{
	return 0;
}

void on_mouse(const av_mouse_report *)
{
}

void on_focus(int)
{
}

void on_release_toggle()
{
}

bool backend_up;

void term_shutdown()
{
	if (!term_up)
		return;
	term_up = false;
	av_render_stop();
	if (backend_up)
		backend->shutdown();
	backend_up = false;
	av_term_restore();
}

}

void term_fatal(const char *message)
{
	term_shutdown();
	fprintf(stderr, "pedigree: %s\n", message);
}

int term_take_args(int argc, char **&argv)
{
	/* No window, ever: SDL's events and timers still work on the dummy
	 * video driver. */
	SDL_setenv("SDL_VIDEODRIVER", "dummy", 1);
	/* Windows has no start script: the state folder and the data folder
	 * beside the program come from here (term/pedigree_home.c), -hogdir
	 * added unless one was given. */
	static char hogdir[1024];
	bool add_hogdir = pedigree_home_prepare(hogdir, sizeof(hogdir));
	for (int i = 1; i < argc; ++i)
		if (!std::strcmp(argv[i], "-hogdir"))
			add_hogdir = false;
	static std::vector<char *> args;
	args.assign(argv, argv + argc);
	if (add_hogdir)
	{
		static char hogdir_option[] = "-hogdir";
		args.push_back(hogdir_option);
		args.push_back(hogdir);
	}
	args.push_back(nullptr);
	argv = args.data();
	argc = static_cast<int>(args.size()) - 1;
	int out = 1;
	for (int i = 1; i < argc; ++i)
	{
		const char *v;
		if (starts_with(argv[i], "--video=", &v))
			opt.video = v;
		else if (starts_with(argv[i], "--symbols=", &v))
			opt.symbols = symbols_by_name(v);
		else
			argv[out++] = argv[i];
	}
	argv[out] = nullptr;
	if (opt.video && !av_backend_find(opt.video))
	{
		std::fprintf(stderr, "pedigree: no picture called \"%s\" (have %s)\n", opt.video, av_backend_names());
		std::exit(2);
	}
	return out;
}

static_assert(term_picture_count == AV_PICTURE_COUNT);

void (*term_resolution_hook)();

void term_resolution(unsigned &w, unsigned &h)
{
	choose_resolution(w, h);
}

int term_picture()
{
	return picture;
}

bool term_picture_available(int n)
{
	return av_pictures_mask() & (1u << n);
}

const char *term_picture_name(int n)
{
	static const char *const names[AV_PICTURE_COUNT] = {
		"Half blocks", "Sextants", "Chafa fine", "Chafa blocks",
		"Chafa ASCII", "Caca", "Braille", "Mosaic",
	};
	return (n >= 0 && n < AV_PICTURE_COUNT) ? names[n] : "";
}

void term_set_picture(int n)
{
	int symbols = opt.symbols;
	const auto be = av_picture_backend(n, &symbols);
	if (!be)
		return;
	picture = n;
	save_picture(n);
	if (be == backend && symbols == cfg.symbols)
		return;
	opt.symbols = symbols;
	backend = be;
	fit_canvas();
	av_render_switch(backend, &cfg);
}

void debug_tick();

void term_pump()
{
	if (!term_up)
		return;
	debug_tick();
	if (av_term_size(&term_cols, &term_rows))
	{
		find_cell_size();
		fit_canvas();
		av_render_reconfigure(&cfg);
		if (term_resolution_hook)
			term_resolution_hook();
	}
	av_keys_poll();
	av_keys_expire();
	if (av_term_quit_requested())
	{
		/* Ask the engine to quit once; screens that ignore it
		 * (briefings) get two seconds, then we leave (atexit restores
		 * the terminal).  Asking on every poll nests quit dialogs
		 * inside each other without end. */
		static Uint64 asked;
		const Uint64 now = SDL_GetTicks64();
		if (!asked)
		{
			asked = now;
			SDL_Event e{};
			e.type = SDL_QUIT;
			SDL_PushEvent(&e);
		}
		else if (now - asked > 2000)
			std::exit(0);
	}
}

}

namespace dcx {

/* SDL2 code elsewhere in the engine names the main window; there is none. */
SDL_Window *g_pRebirthSDLMainWindow;

using namespace pedigree;

void gr_flip()
{
	if (!canvas_px)
		return;
	const auto n = std::size_t{canvas_w} * canvas_h;
	rgb.resize(n * 3);
	const auto *src = canvas_px.get();
	auto *dst = rgb.data();
	for (std::size_t i = 0; i < n; ++i)
	{
		const auto c = colours[src[i]];
		*dst++ = c >> 16;
		*dst++ = c >> 8;
		*dst++ = c;
	}
	pedigree_text_screen(canvas_w, canvas_h, colours.data());
	pedigree_hud_frame_done();
	av_render_submit(rgb.data(), canvas_w, canvas_h, canvas_w * 3);
	/* PEDIGREE_FRAME=path: keep the latest frame as a PPM, for tests. */
	static const char *const frame_path = getenv("PEDIGREE_FRAME");
	if (frame_path)
		if (FILE *f = fopen(frame_path, "wb"))
		{
			fprintf(f, "P6\n%u %u\n255\n", unsigned{canvas_w}, unsigned{canvas_h});
			fwrite(rgb.data(), 1, rgb.size(), f);
			fclose(f);
		}
	/* PEDIGREE_FRAMES=dir: also keep a numbered frame every half second. */
	static const char *const frames_dir = getenv("PEDIGREE_FRAMES");
	if (frames_dir)
	{
		static fix64 last_kept;
		static unsigned kept;
		const fix64 now = timer_query();
		if (now - last_kept >= F1_0 / 2)
		{
			last_kept = now;
			char name[4096];
			snprintf(name, sizeof(name), "%s/%04u.ppm", frames_dir, kept++);
			if (FILE *f = fopen(name, "wb"))
			{
				fprintf(f, "P6\n%u %u\n255\n", unsigned{canvas_w}, unsigned{canvas_h});
				fwrite(rgb.data(), 1, rgb.size(), f);
				fclose(f);
			}
		}
	}
}

int gr_check_fullscreen()
{
	return 1;
}

void gr_toggle_fullscreen()
{
}

}

namespace dsx {

using namespace pedigree;

int gr_set_mode(screen_mode)
{
	/* The terminal decides the size, whatever the settings asked for. */
	unsigned w, h;
	choose_resolution(w, h);
	Game_screen_mode = screen_mode(static_cast<uint16_t>(w), static_cast<uint16_t>(h));
	canvas_px = std::make_unique<uint8_t[]>(std::size_t{w} * h);
	canvas_w = w;
	canvas_h = h;
	*grd_curscreen = {};
	grd_curscreen->set_screen_width_height(w, h);
	/* Every pixel is a square half cell (choose_resolution). */
	grd_curscreen->sc_aspect = F1_0;
	gr_init_canvas(grd_curscreen->sc_canvas, canvas_px.get(), bm_mode::linear, w, h);
	window_update_canvases();
	gr_set_default_canvas();
	gamefont_choose_game_font(w, h);
	gr_palette_load(gr_palette);
	gr_remap_color_fonts();
	return 0;
}

int gr_init()
{
	static bool installed;
	if (installed)
		return -1;
	if (av_term_init() != 0)
		Error(DXX_OURS("Pedigree", "Freefall") " needs a terminal: stdin and stdout must be one.");
	term_up = true;
	std::atexit(term_shutdown);
	if (opt.video)
	{
		backend = av_backend_find(opt.video);
		picture = std::max(av_picture_of(backend, opt.symbols), 0);
	}
	else
	{
		picture = read_saved_picture();
		backend = av_picture_backend(picture, &opt.symbols);
		if (!backend)
			backend = av_picture_backend(picture = 0, &opt.symbols);
	}
	av_term_size(&term_cols, &term_rows);
	find_cell_size();
	fit_canvas();
	if (backend->init(&cfg) != 0)
		Error("Could not set up the \"%s\" picture.", backend->name);
	backend_up = true;
	if (av_render_start(backend, &cfg) != 0)
		Error("Could not start the \"%s\" picture.", backend->name);
	static const av_keys_sink sink{
		on_key, on_text_input, on_mouse, on_focus, on_release_toggle,
		nullptr, nullptr, nullptr,
	};
	av_keys_init(&sink, av_term_kitty());

	grd_curscreen = std::make_unique<grs_screen>();
	grd_curscreen->sc_canvas.cv_fade_level = GR_FADE_OFF;
	grd_curscreen->sc_canvas.cv_font = NULL;
	grd_curscreen->sc_canvas.cv_font_fg_color = 0;
	grd_curscreen->sc_canvas.cv_font_bg_color = 0;
	gr_set_current_canvas(&grd_curscreen->sc_canvas);
	installed = true;
	return 0;
}

void gr_close()
{
	grd_curscreen.reset();
	term_shutdown();
}

}

namespace dcx {

using namespace pedigree;

namespace {

uint32_t pack(int r, int g, int b)
{
	return (std::clamp(r, 0, 63) * 4) << 16 | (std::clamp(g, 0, 63) * 4) << 8 | std::clamp(b, 0, 63) * 4;
}

}

// Palette functions follow.
static int last_r = 0, last_g = 0, last_b = 0;

void gr_palette_step_up(int r, int g, int b)
{
	const palette_array_t &p = gr_palette;
	if (r == last_r && g == last_g && b == last_b)
		return;
	last_r = r;
	last_g = g;
	last_b = b;
	for (const unsigned i : xrange(256u))
		colours[i] = pack(p[i].r + r + gr_palette_gamma, p[i].g + g + gr_palette_gamma, p[i].b + b + gr_palette_gamma);
}

void gr_palette_load(const palette_array_t &pal)
{
	if (pal != gr_current_pal && canvas_px)
		std::fill_n(canvas_px.get(), std::size_t{canvas_w} * canvas_h, 0);
	copy_bound_palette(gr_current_pal, pal);
	std::array<uint8_t, 64> gamma;
	for (const unsigned i : xrange(64u))
		gamma[i] = static_cast<int>((14.0 / 32.0) * i + 0.5);
	for (const unsigned j : xrange(256u))
	{
		const auto c = gr_find_closest_color(gamma[gr_palette[j].r], gamma[gr_palette[j].g], gamma[gr_palette[j].b]);
		gr_fade_table[(gr_fade_level{14})][j] = c;
		colours[j] = pack(gr_current_pal[j].r + gr_palette_gamma, gr_current_pal[j].g + gr_palette_gamma, gr_current_pal[j].b + gr_palette_gamma);
	}
	last_r = last_g = last_b = 0;
	reset_computed_colors();
	gr_remap_color_fonts();
}

void gr_palette_read(palette_array_t &pal)
{
	for (const unsigned i : xrange(256u))
	{
		pal[i].r = ((colours[i] >> 16) & 0xff) / 4;
		pal[i].g = ((colours[i] >> 8) & 0xff) / 4;
		pal[i].b = (colours[i] & 0xff) / 4;
	}
}

}

namespace pedigree {

/* PEDIGREE_DEBUG=file: four times a second (PEDIGREE_DEBUG_HZ=n for n),
 * where the ship is and how it is driven, and the state of play: level,
 * flying or not, reactor down, countdown, dead (a test aid, which the
 * autopilot tools/test/pilot.py reads; nothing is written without the
 * variable). */
void debug_tick()
{
	static const char *const path = std::getenv("PEDIGREE_DEBUG");
	static const int hz = [] {
		const char *const v = std::getenv("PEDIGREE_DEBUG_HZ");
		const int n = v ? std::atoi(v) : 4;
		return n > 0 && n <= 100 ? n : 4;
	}();
	static fix64 last;
	if (!path)
		return;
	const fix64 now = timer_query();
	if (now - last < F1_0 / hz)
		return;
	last = now;
	if (FILE *f = std::fopen(path, "a"))
	{
		const auto o = dsx::ConsoleObject;
		if (o)
			std::fprintf(f, "play lvl=%d fly=%d cc=%d cd=%d dead=%d end=%d\n",
				Current_level_num,
				Game_wind && window_get_front() == Game_wind,
				int{dsx::LevelUniqueObjectState.ControlCenterState.Control_center_destroyed},
				dsx::LevelUniqueObjectState.ControlCenterState.Countdown_seconds_left,
				static_cast<int>(Player_dead_state),
				static_cast<int>(Endlevel_sequence));
		if (o)
			std::fprintf(f, "t=%lld f=%d,%d,%d r=%d,%d,%d u=%d,%d,%d pos=%d,%d,%d seg=%u ctl=%u mov=%u vel=%d,%d,%d thrust=%d,%d,%d ft=%d acc=%d rev=%d sl=%d fwd=%d side=%d mz=%d sh=%d en=%d\n",
				static_cast<long long>((now * 100) >> 16),
				o->orient.fvec.x, o->orient.fvec.y, o->orient.fvec.z, o->orient.rvec.x, o->orient.rvec.y, o->orient.rvec.z,
				o->orient.uvec.x, o->orient.uvec.y, o->orient.uvec.z, o->pos.x >> 16, o->pos.y >> 16, o->pos.z >> 16,
				static_cast<unsigned>(o->segnum), static_cast<unsigned>(o->control_source),
				static_cast<unsigned>(o->movement_source),
				o->mtype.phys_info.velocity.x, o->mtype.phys_info.velocity.y, o->mtype.phys_info.velocity.z,
				o->mtype.phys_info.thrust.x, o->mtype.phys_info.thrust.y, o->mtype.phys_info.thrust.z,
				static_cast<int>(FrameTime), int{dsx::Controls.state.accelerate}, int{dsx::Controls.state.reverse},
				int{dsx::Controls.state.key_slide_left}, dsx::Controls.forward_thrust_time, dsx::Controls.sideways_thrust_time,
				dsx::Controls.mouse_axis[2], o->type == OBJ_PLAYER ? o->shields >> 16 : -1,
				o->type == OBJ_PLAYER ? o->ctype.player_info.energy >> 16 : -1);
		/* Robots: id, AI mode, current and goal state, position, speed. */
		for (auto &r : LevelUniqueObjectState.Objects.vcptr)
			if (r.type == OBJ_ROBOT)
				std::fprintf(f, "  robot id=%u mode=%u cur=%u goal=%u pos=%d,%d,%d speed=%d\n",
					static_cast<unsigned>(r.id), static_cast<unsigned>(r.ctype.ai_info.ail.mode),
					static_cast<unsigned>(r.ctype.ai_info.CURRENT_STATE),
					static_cast<unsigned>(r.ctype.ai_info.GOAL_STATE),
					r.pos.x >> 16, r.pos.y >> 16, r.pos.z >> 16,
					vm_vec_mag_quick(r.mtype.phys_info.velocity) >> 16);
			else if (r.type == OBJ_CNTRLCEN)
				std::fprintf(f, "  reactor pos=%d,%d,%d shields=%d\n",
					r.pos.x >> 16, r.pos.y >> 16, r.pos.z >> 16, r.shields >> 16);
		std::fclose(f);
	}
}

}
