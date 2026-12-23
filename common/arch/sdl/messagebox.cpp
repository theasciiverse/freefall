/*
 * This file is part of the DXX-Rebirth project <https://github.com/dxx-rebirth/dxx-rebirth/>.
 * It is copyright by its individual contributors, as recorded in the
 * project's Git history.  See COPYING.txt at the top level for license
 * terms and a link to the Git history.
 */
/*
 *  Display an error or warning messagebox using the SDL2 messagebox function.
 *
 */

#include <SDL.h>
#include "window.h"
#include "event.h"
#include "messagebox.h"
#if DXX_USE_TERM
#include "term/freefall_term.h"
#endif

namespace dcx {

#if !DXX_USE_TERM
static void display_sdl_alert(const char *message, int error)
{
	window	*wind;

	// Handle Descent's windows properly
	if ((wind = window_get_front()))
		wind->send_event(d_event{event_type::window_deactivated});

	int fullscreen = (grd_curscreen && gr_check_fullscreen());
	if (fullscreen)
		gr_toggle_fullscreen();

	SDL_ShowSimpleMessageBox(error?SDL_MESSAGEBOX_ERROR:SDL_MESSAGEBOX_WARNING, error?"Sorry, a critical error has occurred.":"Attention!", message, NULL);

	if ((wind = window_get_front()))
		wind->send_event(d_event{event_type::window_activated});

	if (!error && fullscreen)
		gr_toggle_fullscreen();
}
#endif

#if DXX_USE_TERM
/* FreeFall: no windows.  Warnings stay in the log (the console already
 * has them); a fatal error gives the terminal back, then is printed. */
void msgbox_warning(const std::span<const char>)
{
}

void msgbox_error(const char *message)
{
	freefall::term_fatal(message);
}
#else
void msgbox_warning(const std::span<const char> message)
{
	display_sdl_alert(message.data(), 0);
}

void msgbox_error(const char *message)
{
	display_sdl_alert(message, 1);
}
#endif

}
