"""Generated pictures for the menus until drawn ones replace them: a dark
rock face (seeded noise) and the FREEFALL word set in our pixel font.

SPDX-License-Identifier: GPL-3.0-or-later
"""
import numpy as np

from . import palette as P


def _noise(h, w, seed, octaves=5):
    rng = np.random.default_rng(seed)
    out = np.zeros((h, w))
    amp, total = 1.0, 0.0
    for o in range(octaves):
        cell = max(2, 64 >> o)
        gh, gw = h // cell + 2, w // cell + 2
        g = rng.random((gh, gw))
        ys, xs = np.arange(h) / cell, np.arange(w) / cell
        y0, x0 = ys.astype(int), xs.astype(int)
        fy, fx = (ys - y0)[:, None], (xs - x0)[None, :]
        fy, fx = fy * fy * (3 - 2 * fy), fx * fx * (3 - 2 * fx)
        a = g[y0][:, x0]; b = g[y0][:, x0 + 1]
        c = g[y0 + 1][:, x0]; d = g[y0 + 1][:, x0 + 1]
        out += amp * ((a * (1 - fx) + b * fx) * (1 - fy) + (c * (1 - fx) + d * fx) * fy)
        total += amp
        amp *= 0.5
    return out / total


def rock(h, w, pal6, seed=7, tint=(0.35, 0.42, 0.55), lo=0.05, hi=0.35):
    n = _noise(h, w, seed)
    n = (n - n.min()) / (np.ptp(n) or 1)
    v = lo + (hi - lo) * n
    rgb = np.array(tint)[None, None, :] * v[:, :, None] / max(tint) * 63
    return P.closest(pal6, rgb.reshape(-1, 3)).reshape(h, w)


def stamp_text(idx, text, glyphs, x, y, scale, colours, pal6, shadow=True):
    """Draw text into idx with a vertical colour ramp and a drop shadow."""
    ramp = P.closest(pal6, np.round(np.array(colours) * 63))
    rows = len(colours)
    cx = x
    for ch in text:
        g = glyphs[ch]
        big = np.kron(g, np.ones((scale, scale), dtype=bool))
        gh, gw = big.shape
        for yy in range(gh):
            for xx in range(gw):
                if big[yy, xx]:
                    if shadow:
                        off = max(1, scale // 3)
                        sy, sx = y + yy + off, cx + xx + off
                        if 0 <= sy < idx.shape[0] and 0 <= sx < idx.shape[1]:
                            idx[sy, sx] = 0
        for yy in range(gh):
            col = ramp[min(rows - 1, yy * rows // gh)]
            for xx in range(gw):
                if big[yy, xx] and 0 <= y + yy < idx.shape[0] and 0 <= cx + xx < idx.shape[1]:
                    idx[y + yy, cx + xx] = col
        cx += gw + scale
    return cx


def text_width(text, glyphs, scale):
    return sum(glyphs[c].shape[1] * scale + scale for c in text) - scale


def title_screen(h, w, pal6, glyphs, seed=7):
    idx = rock(h, w, pal6, seed)
    scale = max(2, w // 64)
    word = "FREEFALL"
    tw = text_width(word, glyphs, scale)
    amber = [(1.0, 0.85, 0.35), (1.0, 0.7, 0.2), (0.95, 0.55, 0.1),
             (0.85, 0.4, 0.05), (0.7, 0.3, 0.05), (0.55, 0.22, 0.04), (0.45, 0.18, 0.03)]
    stamp_text(idx, word, glyphs, (w - tw) // 2, h // 10, scale, amber, pal6)
    return idx


def briefing_screen(h, w, pal6, seed=19):
    """Behind the briefing text: dark rock with a framed panel where the
    engine writes (at 20, 22 in a 320x200 picture, scaled for larger)."""
    idx = rock(h, w, pal6, seed, tint=(0.4, 0.38, 0.36), lo=0.03, hi=0.14)
    sx, sy = w / 320, h / 200
    x0, y0, x1, y1 = int(12 * sx), int(14 * sy), int(300 * sx), int(194 * sy)
    panel = rock(y1 - y0, x1 - x0, pal6, seed + 1, tint=(0.25, 0.3, 0.35), lo=0.03, hi=0.08)
    idx[y0:y1, x0:x1] = panel
    edge = P.closest(pal6, [[0.55 * 63, 0.4 * 63, 0.12 * 63]])[0]
    dark = P.closest(pal6, [[0, 0, 0]])[0]
    t = max(1, int(sx))
    idx[y0:y0 + t, x0:x1] = edge
    idx[y1 - t:y1, x0:x1] = edge
    idx[y0:y1, x0:x0 + t] = edge
    idx[y0:y1, x1 - t:x1] = edge
    idx[y1:y1 + t, x0 + t:x1 + t] = dark
    idx[y0 + t:y1 + t, x1:x1 + t] = dark
    return idx
