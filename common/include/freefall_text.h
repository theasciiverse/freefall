/*
 * FreeFall: player-visible names of our own in the terminal build, the
 * original ones elsewhere.  DXX_OURS("Impact", "Concussion").
 */
#pragma once
#include "dxxsconf.h"

#if DXX_OWN_CONTENT
#define DXX_OURS(OURS, THEIRS)	OURS
#else
#define DXX_OURS(OURS, THEIRS)	THEIRS
#endif
