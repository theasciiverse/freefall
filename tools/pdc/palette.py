"""Palettes (.256): 256 colours as 6-bit RGB, then the fade table, 34 levels
of 256 entries (level k is colour c at brightness k/31; the engine lights
with levels 0 to 31). 9472 bytes in all.

Index 254 is the see-through colour of "super transparent" bitmaps and
255 the transparent colour; the engine forces fade[k][255] = 255.

SPDX-License-Identifier: GPL-3.0-or-later
"""
import colorsys

import numpy as np

FADE_LEVELS = 34
TRANSPARENT = 255
SUPER_TRANSPARENT = 254


def _ramp(h, s, n=16):
    """Dark to bright to pale in one hue (0..1 floats)."""
    out = []
    for i in range(n):
        t = (i + 1) / n
        v = min(1.0, 0.12 + t * 1.1)
        sat = s if t < 0.75 else s * (1.0 - (t - 0.75) * 2.4)
        out.append(colorsys.hsv_to_rgb(h, max(0.0, sat), v))
    return out


def default_palette():
    """FreeFall's base palette: a 32-step grey ramp, thirteen 16-step hue
    ramps, fourteen hot colours for glows, then the two reserved slots."""
    cols = [(i / 31, i / 31, i / 31) for i in range(32)]
    hues = [0.0, 0.05, 0.09, 0.14, 0.22, 0.33, 0.45, 0.5, 0.56, 0.63,
            0.74, 0.86, 0.07]
    sats = [0.9, 0.9, 0.85, 0.8, 0.8, 0.75, 0.7, 0.75, 0.7, 0.8, 0.7, 0.75, 0.55]
    for h, s in zip(hues, sats):
        cols += _ramp(h, s)
    cols += [
        (1, 1, 0.6), (1, 0.9, 0.3), (1, 0.6, 0.1), (1, 0.3, 0.1),
        (1, 0.1, 0.1), (0.6, 1, 0.6), (0.3, 1, 0.3), (0.6, 0.9, 1),
        (0.3, 0.6, 1), (0.9, 0.5, 1), (1, 0.5, 0.8), (0.8, 1, 1),
        (1, 1, 0.9), (0.95, 0.95, 1),
    ]
    assert len(cols) == 254, len(cols)
    cols += [(0.0, 0.0, 0.0), (1.0, 0.0, 1.0)]
    return np.clip(np.round(np.array(cols) * 63), 0, 63).astype(np.uint8)


def closest(pal6, rgb6):
    """Nearest palette index (0..253) for each 6-bit RGB row of rgb6."""
    p = pal6[:254].astype(np.int32)
    q = np.asarray(rgb6, dtype=np.int32).reshape(-1, 3)
    # Pictures repeat colours: match each distinct one once.
    uniq, inv = np.unique(q, axis=0, return_inverse=True)
    w = np.array([3, 4, 2])
    d = (((uniq[:, None, :] - p[None, :, :]) ** 2) * w).sum(axis=2)
    return d.argmin(axis=1).astype(np.uint8)[inv.ravel()]


def fade_table(pal6):
    rows = []
    for k in range(FADE_LEVELS):
        f = min(k, 31) / 31
        row = closest(pal6, np.round(pal6.astype(np.float64) * f))
        row[TRANSPARENT] = TRANSPARENT
        row[SUPER_TRANSPARENT] = SUPER_TRANSPARENT
        rows.append(row)
    return np.stack(rows)


def build_256(pal6):
    pal6 = np.asarray(pal6, dtype=np.uint8)
    assert pal6.shape == (256, 3) and pal6.max() <= 63
    blob = pal6.tobytes() + fade_table(pal6).tobytes()
    assert len(blob) == 9472
    return blob


def pal8(pal6):
    """8-bit RGB for pictures (PCX) and previews."""
    p = np.asarray(pal6, dtype=np.uint16)
    return ((p << 2) | (p >> 4)).astype(np.uint8)
