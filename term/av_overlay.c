/* FreeFall: terminal text over the picture.
 *
 * The interface is Aftershock's (av_overlay.h): the half-block family asks
 * for it while laying out cells, other backends get it emitted after the
 * frame.  What FreeFall shows is a status line in the bottom row while
 * flying: shields, energy, the gun and missiles, miners, lives, score and
 * the countdown, in real terminal characters, where the engine's own
 * corner text would be a few blurred pixels.  The engine reports it while
 * drawing its HUD (freefall_hud.h); menus and briefings keep the bar empty.
 *
 * SPDX-License-Identifier: GPL-2.0-or-later
 */
#include "av_overlay.h"
#include "av_term.h"
#include "freefall_hud.h"

#include <pthread.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define RGB(r, g, b) (((uint32_t)(r) << 16) | ((uint32_t)(g) << 8) | (b))
#define PAPER       RGB(16, 18, 16)
#define C_LABEL     RGB(110, 150, 110)
#define C_VALUE     RGB(170, 255, 150)
#define C_LOW       RGB(255, 90, 70)
#define C_GUN       RGB(255, 205, 90)
#define C_MINER     RGB(255, 160, 60)
#define C_DIM       RGB(80, 100, 80)
#define C_ALARM     RGB(255, 70, 50)

static pthread_mutex_t lock = PTHREAD_MUTEX_INITIALIZER;
static struct freefall_hud reported, shown;
static int have_reported, in_flight;
static char msg_reported[FREEFALL_HUD_MESSAGES][80], msg_shown[FREEFALL_HUD_MESSAGES][80];
static int n_msg_reported, n_msg_shown;

/* The engine's own text (menus, briefings, score screens), as lines. */
#define TEXT_LINES 1024
#define TEXT_CHARS 8192
typedef struct {
    short x, y, w, h;
    unsigned char centred;
    unsigned char colour;
    unsigned short at, n;
} text_line;
typedef struct {
    int n, used, screen_w, screen_h;
    text_line line[TEXT_LINES];
    char chars[TEXT_CHARS];
    uint32_t palette[256];
} text_frame;
static text_frame text_building, text_shown;

int freefall_text(int x, int y, int w, int h, int centred, int colour, const char *s, int n)
{
    text_frame *f = &text_building;          /* engine thread only */
    text_line *l;

    {
        static FILE *dbg;
        static int tried;
        if (!tried) {
            const char *pth = getenv("FREEFALL_TEXTLOG");
            tried = 1;
            dbg = pth ? fopen(pth, "w") : NULL;
        }
        if (dbg)
            fprintf(dbg, "%d %d %d %d c%d col%d %.*s\n", x, y, w, h, centred, colour, n, s), fflush(dbg);
    }
    if (f->used + n + 1 > TEXT_CHARS || n <= 0)
        return 1;
    /* Text drawn a character at a time (briefings) joins the line it
     * continues: same row and colour, starting where the last one ended
     * or a space later. */
    if (f->n && !centred) {
        l = &f->line[f->n - 1];
        if (!l->centred && l->y == y && l->h == h && l->colour == colour &&
            l->at + l->n == f->used) {
            int gap = x - (l->x + l->w);

            if (gap >= -1 && gap <= h) {
                if (gap > h / 3)
                    f->chars[f->used++] = ' ', l->n++;
                memcpy(f->chars + f->used, s, (size_t)n);
                f->used += n;
                l->n = (unsigned short)(l->n + n);
                l->w = (short)(x + w - l->x);
                return 1;
            }
        }
    }
    if (f->n >= TEXT_LINES)
        return 1;
    l = &f->line[f->n++];
    l->x = (short)x;
    l->y = (short)y;
    l->w = (short)w;
    l->h = (short)h;
    l->centred = (unsigned char)(centred != 0);
    l->colour = (unsigned char)colour;
    l->at = (unsigned short)f->used;
    l->n = (unsigned short)n;
    memcpy(f->chars + f->used, s, (size_t)n);
    f->used += n;
    return 1;
}

void freefall_text_cover(int x, int y, int w, int h)
{
    text_frame *f = &text_building;
    int i, k = 0;

    for (i = 0; i < f->n; i++) {
        const text_line *l = &f->line[i];

        if (l->x < x + w && l->x + l->w > x && l->y < y + h && l->y + l->h > y)
            continue;
        f->line[k++] = *l;
    }
    f->n = k;
}

void freefall_text_screen(int w, int h, const unsigned colours[256])
{
    text_building.screen_w = w;
    text_building.screen_h = h;
    memcpy(text_building.palette, colours, sizeof text_building.palette);
}

void freefall_hud_messages(const char *const *lines, int n)
{
    int i;

    if (n > FREEFALL_HUD_MESSAGES)
        n = FREEFALL_HUD_MESSAGES;
    for (i = 0; i < n; i++)
        snprintf(msg_reported[i], sizeof msg_reported[i], "%s", lines[i]);
    n_msg_reported = n;
}

void freefall_hud_report(const struct freefall_hud *hud)
{
    reported = *hud;            /* engine thread only */
    have_reported = 1;
}

void freefall_hud_frame_done(void)
{
    pthread_mutex_lock(&lock);
    in_flight = have_reported;
    if (have_reported)
        shown = reported;
    have_reported = 0;
    n_msg_shown = in_flight ? n_msg_reported : 0;
    memcpy(msg_shown, msg_reported, sizeof msg_shown);
    n_msg_reported = 0;
    text_shown = text_building;
    pthread_mutex_unlock(&lock);
    text_building.n = text_building.used = 0;
}

void av_overlay_capture(void)
{
}

int av_overlay_reserved_rows(void)
{
    return 1;
}

/* ---- the status line as a row of cells ---------------------------------- */

typedef struct {
    int cols;
    uint32_t ink[512], paper[512], ch[512];
} line;

static int put(line *l, int c, const char *s, uint32_t ink)
{
    for (; *s && c < l->cols; s++, c++) {
        l->ch[c] = (unsigned char)*s >= 0x20 && (unsigned char)*s < 0x7f
                   ? (unsigned char)*s : ' ';
        l->ink[c] = ink;
    }
    return c;
}

static int field(line *l, int c, const char *label, const char *value, uint32_t ink)
{
    c = put(l, c, label, C_LABEL);
    c = put(l, c, " ", C_LABEL);
    c = put(l, c, value, ink);
    return put(l, c, "  ", C_LABEL);
}

static void build(line *l, int cols)
{
    struct freefall_hud h;
    int flying, c, i;
    char buf[64];

    if (cols > 512)
        cols = 512;
    l->cols = cols;
    for (i = 0; i < cols; i++) {
        l->ink[i] = C_DIM;
        l->paper[i] = PAPER;
        l->ch[i] = ' ';
    }
    pthread_mutex_lock(&lock);
    flying = in_flight;
    h = shown;
    pthread_mutex_unlock(&lock);
    if (!flying)
        return;

    c = 1;
    snprintf(buf, sizeof buf, "%d", h.shields);
    c = field(l, c, "SHIELDS", buf, h.shields < 30 ? C_LOW : C_VALUE);
    snprintf(buf, sizeof buf, "%d", h.energy);
    c = field(l, c, "ENERGY", buf, h.energy < 20 ? C_LOW : C_VALUE);
    c = field(l, c, "GUN", h.primary, C_GUN);
    c = field(l, c, "MISSILE", h.secondary, C_GUN);
    if (h.miners_aboard || h.miners_left) {
        snprintf(buf, sizeof buf, "%d aboard, %d left", h.miners_aboard, h.miners_left);
        c = field(l, c, h.miners ? h.miners : "MINERS", buf, C_MINER);
    }
    if (h.invulnerable > 0) {
        snprintf(buf, sizeof buf, "%d", h.invulnerable);
        c = field(l, c, "INVULNERABLE", buf, C_VALUE);
    }
    if (h.countdown >= 0) {
        snprintf(buf, sizeof buf, "%d:%02d", h.countdown / 60, h.countdown % 60);
        c = field(l, c, "GET OUT", buf, C_ALARM);
    }

    /* Right side: lives and score, then the level when there is room. */
    snprintf(buf, sizeof buf, "SHIPS %d  SCORE %d ", h.lives, h.score);
    i = cols - (int)strlen(buf);
    if (i > c) {
        int lv = i - (int)strlen(h.level) - 2;

        if (lv > c && h.level[0])
            put(l, lv, h.level, C_DIM);
        c = put(l, i, "SHIPS ", C_LABEL);
        snprintf(buf, sizeof buf, "%d", h.lives);
        c = put(l, c, buf, h.lives ? C_VALUE : C_LOW);
        c = put(l, c, "  SCORE ", C_LABEL);
        snprintf(buf, sizeof buf, "%d", h.score);
        put(l, c, buf, C_VALUE);
    }
}

/* The messages on show now (copied under the lock). */
static int take_messages(char out[FREEFALL_HUD_MESSAGES][80])
{
    int n;

    pthread_mutex_lock(&lock);
    n = n_msg_shown;
    memcpy(out, msg_shown, sizeof msg_shown);
    pthread_mutex_unlock(&lock);
    return n;
}

#define C_MESSAGE   RGB(150, 255, 140)

static uint32_t darken(uint32_t a, uint32_t b)
{
    unsigned r = (((a >> 16) & 255) + ((b >> 16) & 255)) / 2;
    unsigned g = (((a >> 8) & 255) + ((b >> 8) & 255)) / 2;
    unsigned bl = ((a & 255) + (b & 255)) / 2;

    return RGB(r * 30 / 100, g * 30 / 100, bl * 30 / 100);
}

/* The engine's text laid out on a grid of cols by rows (the picture's
 * rows, the status line not counted): put(col, row, ch, ink) for each
 * character, and a blank (ch 0) one cell either side of each line. */
typedef void (*text_put)(void *ctx, int col, int row, unsigned ch, uint32_t ink);

static void lay_out_text(int cols, int rows, text_put put_cell, void *ctx)
{
    static text_frame f;
    int i, k;

    pthread_mutex_lock(&lock);
    f.n = text_shown.n;
    f.screen_w = text_shown.screen_w;
    f.screen_h = text_shown.screen_h;
    if (f.n) {
        memcpy(f.line, text_shown.line, sizeof f.line[0] * (size_t)f.n);
        memcpy(f.chars, text_shown.chars, (size_t)text_shown.used);
        memcpy(f.palette, text_shown.palette, sizeof f.palette);
    }
    pthread_mutex_unlock(&lock);
    if (!f.n || f.screen_w <= 0 || f.screen_h <= 0)
        return;
    for (i = 0; i < f.n; i++) {
        const text_line *l = &f.line[i];
        int row = (int)(((long)l->y + l->h / 2) * rows / f.screen_h);
        int col;
        uint32_t ink = f.palette[l->colour];

        if (l->centred)
            col = (int)(((long)l->x + l->w / 2) * cols / f.screen_w) - l->n / 2;
        else
            col = (int)((long)l->x * cols / f.screen_w);
        if (row < 0 || row >= rows)
            continue;
        if (col < 0)
            col = 0;
        put_cell(ctx, col - 1, row, 0, ink);
        for (k = 0; k < l->n; k++)
            put_cell(ctx, col + k, row, (unsigned char)f.chars[l->at + k], ink);
        put_cell(ctx, col + l->n, row, 0, ink);
    }
}

typedef struct {
    int cols, rows;
    uint32_t *top, *bot, *ch;
    size_t stride;
} cells_ctx;

static void put_in_cells(void *p, int col, int row, unsigned c, uint32_t ink)
{
    cells_ctx *x = p;
    size_t at;
    uint32_t *t, *b, *h;

    if (col < 0 || col >= x->cols || row < 0 || row >= x->rows)
        return;
    at = ((size_t)row * x->cols + col) * x->stride;
    t = (uint32_t *)((char *)x->top + at);
    b = (uint32_t *)((char *)x->bot + at);
    h = (uint32_t *)((char *)x->ch + at);
    if (c == 0) {
        /* A blank beside the text, unless text is there already. */
        if (!(*h >= 0x20 && *h < 0x7f)) {
            *b = darken(*t, *b);
            *t = *b;
            *h = ' ';
        }
        return;
    }
    if (!(*h >= 0x20 && *h < 0x7f))
        *b = darken(*t, *b);
    *t = ink;
    *h = c >= 0x20 && c < 0x7f ? c : ' ';
}

void av_overlay_apply_cells(int cols, int rows, uint32_t *top, uint32_t *bot,
                            uint32_t *ch, size_t stride)
{
    static line l;
    char msgs[FREEFALL_HUD_MESSAGES][80];
    int c, n, m;

    if (rows < 2 || cols < 1)
        return;
    /* Messages: centred in the top rows, over the picture darkened. */
    n = take_messages(msgs);
    for (m = 0; m < n && m < rows - 1; m++) {
        int len = (int)strlen(msgs[m]), c0 = (cols - len) / 2, k;

        if (c0 < 0)
            c0 = 0;
        for (k = -1; k <= len && c0 + k < cols; k++) {
            size_t at;
            uint32_t *t, *b, *x;

            if (c0 + k < 0)
                continue;
            at = ((size_t)m * cols + (c0 + k)) * stride;
            t = (uint32_t *)((char *)top + at);
            b = (uint32_t *)((char *)bot + at);
            x = (uint32_t *)((char *)ch + at);
            *b = darken(*t, *b);
            *t = C_MESSAGE;
            *x = k >= 0 && k < len && (unsigned char)msgs[m][k] >= 0x20 &&
                 (unsigned char)msgs[m][k] < 0x7f ? (unsigned char)msgs[m][k] : ' ';
        }
    }
    {
        cells_ctx x = { cols, rows - 1, top, bot, ch, stride };

        lay_out_text(cols, rows - 1, put_in_cells, &x);
    }
    build(&l, cols);
    for (c = 0; c < l.cols; c++) {
        size_t at = ((size_t)(rows - 1) * cols + c) * stride;

        *(uint32_t *)((char *)top + at) = l.ink[c];
        *(uint32_t *)((char *)bot + at) = l.paper[c];
        *(uint32_t *)((char *)ch + at) = l.ch[c];
    }
}

/* The other pictures: the engine's text is written over them, on a dark
 * backing. */
typedef struct {
    int cols, rows;
    uint32_t ink[60][512];
    unsigned char ch[60][512];
} text_grid;

static void put_in_grid(void *p, int col, int row, unsigned c, uint32_t ink)
{
    text_grid *g = p;

    if (col < 0 || col >= g->cols || row < 0 || row >= g->rows)
        return;
    if (c == 0) {
        if (!g->ch[row][col])
            g->ch[row][col] = ' ';
        return;
    }
    g->ch[row][col] = c >= 0x20 && c < 0x7f ? (unsigned char)c : ' ';
    g->ink[row][col] = ink;
}

static void emit_text(int cols, int rows, int origin_col, int origin_row)
{
    static text_grid g;
    static char out[60 * 512 * 24];
    size_t o = 0;
    int r, c;

    g.cols = cols > 512 ? 512 : cols;
    g.rows = rows > 60 ? 60 : rows;
    memset(g.ch, 0, sizeof g.ch);
    lay_out_text(g.cols, g.rows, put_in_grid, &g);
    for (r = 0; r < g.rows; r++) {
        uint32_t fg = 0xffffffff;

        for (c = 0; c < g.cols; c++) {
            if (!g.ch[r][c])
                continue;
            if (c == 0 || !g.ch[r][c - 1]) {
                o += (size_t)snprintf(out + o, sizeof out - o, "\033[%d;%dH\033[48;2;12;14;12m",
                                      origin_row + r, origin_col + c);
                fg = 0xffffffff;
            }
            if (g.ch[r][c] != ' ' && g.ink[r][c] != fg) {
                fg = g.ink[r][c];
                o += (size_t)snprintf(out + o, sizeof out - o, "\033[38;2;%u;%u;%um",
                                      (fg >> 16) & 255, (fg >> 8) & 255, fg & 255);
            }
            if (o + 64 < sizeof out)
                out[o++] = (char)g.ch[r][c];
        }
    }
    if (o) {
        o += (size_t)snprintf(out + o, sizeof out - o, "\033[0m");
        av_term_write_raw(out, o);
    }
}

void av_overlay_emit(int cols, int rows, int origin_col, int origin_row)
{
    static line l;
    char out[512 * 40 + 64];
    size_t o = 0;
    uint32_t fg = 0xffffffff;
    int c;

    if (rows < 2 || cols < 1)
        return;
    av_term_write_raw("\033[?2026h", 8);
    emit_text(cols, rows - 1, origin_col, origin_row);
    build(&l, cols);
    o += (size_t)snprintf(out + o, sizeof out - o, "\033[?2026h\033[%d;%dH\033[48;2;%u;%u;%um",
                          origin_row + rows - 1, origin_col,
                          (PAPER >> 16) & 255, (PAPER >> 8) & 255, PAPER & 255);
    for (c = 0; c < l.cols; c++) {
        if (l.ink[c] != fg) {
            fg = l.ink[c];
            o += (size_t)snprintf(out + o, sizeof out - o, "\033[38;2;%u;%u;%um",
                                  (fg >> 16) & 255, (fg >> 8) & 255, fg & 255);
        }
        out[o++] = (char)l.ch[c];
    }
    {
        char msgs[FREEFALL_HUD_MESSAGES][80];
        int n = take_messages(msgs), m;

        for (m = 0; m < n && m < rows - 1; m++) {
            int len = (int)strlen(msgs[m]), c0 = (cols - len) / 2;

            if (c0 < 1)
                c0 = 1;
            o += (size_t)snprintf(out + o, sizeof out - o,
                                  "\033[%d;%dH\033[48;2;12;14;12m\033[38;2;%u;%u;%um %s ",
                                  origin_row + m, origin_col + c0 - 1,
                                  (C_MESSAGE >> 16) & 255, (C_MESSAGE >> 8) & 255,
                                  C_MESSAGE & 255, msgs[m]);
        }
    }
    o += (size_t)snprintf(out + o, sizeof out - o, "\033[0m\033[?2026l");
    av_term_write_raw(out, o);
}
