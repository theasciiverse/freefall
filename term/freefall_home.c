/*
 * FreeFall: where an engine keeps its files when it is started by hand.
 *
 * The first screen (launcher/) sets D1X_REBIRTH_HOME or D2X_REBIRTH_HOME
 * and gives -hogdir.  On Windows, without them, this falls back to
 * %LOCALAPPDATA%\freefall\ and the data\ folder beside the program.
 *
 * This file is part of FreeFall, built on DXX-Rebirth.  See COPYING.txt.
 */
#include <stddef.h>

#ifdef _WIN32
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <windows.h>

/* Sets D2X_REBIRTH_HOME when it is not set and writes the data folder's
 * path into hogdir.  Returns 0 when it could not find the program. */
int freefall_home_prepare(char *hogdir, size_t cap)
{
    const char *home = getenv("D2X_REBIRTH_HOME");
    const char *local = getenv("LOCALAPPDATA");
    char exe[MAX_PATH];
    DWORD n;
    char *slash;

    if (!(home && *home) && local && *local) {
        char path[MAX_PATH + 16];

        snprintf(path, sizeof(path), "%s\\freefall\\", local);
        _putenv_s("D2X_REBIRTH_HOME", path);
    }
    n = GetModuleFileNameA(NULL, exe, (DWORD)sizeof(exe));
    if (n == 0 || n >= sizeof(exe))
        return 0;
    slash = strrchr(exe, '\\');
    if (!slash)
        return 0;
    *slash = 0;
    snprintf(hogdir, cap, "%s\\data", exe);
    return 1;
}

#else

int freefall_home_prepare(char *hogdir, size_t cap)
{
    (void)hogdir;
    (void)cap;
    return 0;
}

#endif
