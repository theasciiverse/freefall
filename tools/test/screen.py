"""Replay a recorded terminal stream (keyrun.sh's out.txt) into a cell grid
and draw it: what the player's terminal showed at the end, status line and
all, which the engine's own frames (FREEFALL_FRAMES) do not include.

    python3 tools/test/screen.py OUT/out.txt screen.png [COLS ROWS] [--message]

With --message, the first frame showing a message in the top row; with
--back=K, the frame K frames before the end (the last ones are often the
quit clearing the screen); with --find=TEXT, the first frame showing TEXT.

Understands what our frontend sends: cursor moves, 24-bit colours, reset,
and characters; half blocks (U+2580) are drawn as two colours, any other
character as text in a plain font.

SPDX-License-Identifier: GPL-3.0-or-later
"""
import re
import sys

from PIL import Image, ImageDraw

CSI = re.compile(r"\x1b\[([0-9;?]*)([A-Za-z])")


def replay(data, cols, rows, stop=None):
    """The grid at the end of data, or at the first frame end (the
    synchronised-output close, ESC [?2026l) where stop(grid) is true."""
    grid = [[(" ", (200, 200, 200), (0, 0, 0)) for _ in range(cols)] for _ in range(rows)]
    r = c = 0
    fg, bg = (200, 200, 200), (0, 0, 0)
    i, n = 0, len(data)
    text = data.decode("utf-8", errors="replace")
    i, n = 0, len(text)
    while i < n:
        ch = text[i]
        if ch == "\x1b" and i + 1 < n and text[i + 1] == "[":
            m = CSI.match(text, i)
            if not m:
                i += 1
                continue
            args, cmd = m.group(1), m.group(2)
            i = m.end()
            if cmd == "H":
                p = [int(x) if x else 1 for x in args.split(";")] if args else [1, 1]
                r, c = p[0] - 1, (p[1] if len(p) > 1 else 1) - 1
            elif cmd == "m":
                p = [int(x) for x in args.split(";") if x.isdigit()] or [0]
                k = 0
                while k < len(p):
                    if p[k] == 0:
                        fg, bg = (200, 200, 200), (0, 0, 0)
                    elif p[k] in (38, 48) and k + 4 < len(p) + 0 and p[k + 1] == 2:
                        col = tuple(p[k + 2:k + 5])
                        if p[k] == 38:
                            fg = col
                        else:
                            bg = col
                        k += 4
                    k += 1
            elif cmd == "C":
                c += int(args or 1)
            elif cmd == "l" and args == "?2026" and stop and stop(grid):
                return grid
            continue
        if ch == "\x1b":
            i += 1
            continue
        if ch in "\r\n":
            if ch == "\n":
                r += 1
            else:
                c = 0
            i += 1
            continue
        if 0 <= r < rows and 0 <= c < cols:
            grid[r][c] = (ch, fg, bg)
        c += 1
        i += 1
    return grid


def draw(grid, out, cw=8, chh=16):
    rows, cols = len(grid), len(grid[0])
    im = Image.new("RGB", (cols * cw, rows * chh))
    d = ImageDraw.Draw(im)
    for r, line in enumerate(grid):
        for c, (ch, fg, bg) in enumerate(line):
            x, y = c * cw, r * chh
            if ch == "▀":
                d.rectangle([x, y, x + cw - 1, y + chh // 2 - 1], fill=fg)
                d.rectangle([x, y + chh // 2, x + cw - 1, y + chh - 1], fill=bg)
            else:
                d.rectangle([x, y, x + cw - 1, y + chh - 1], fill=bg)
                if ch.strip():
                    d.text((x, y + 2), ch, fill=fg)
    im.save(out)


def main():
    path, out = sys.argv[1], sys.argv[2]
    args = [a for a in sys.argv[3:] if not a.startswith("--")]
    cols = int(args[0]) if args else 100
    rows = int(args[1]) if len(args) > 1 else 30
    with open(path, "rb") as f:
        data = f.read()
    if "--message" in sys.argv:
        def top_text(grid):
            return any(ch.isalpha() for ch, _, _ in grid[0])
        draw(replay(data, cols, rows, top_text), out)
        return 0
    find = [a.split("=", 1)[1] for a in sys.argv if a.startswith("--find=")]
    if find:
        def has(grid):
            return any(find[0] in "".join(ch for ch, _, _ in row) for row in grid)
        draw(replay(data, cols, rows, has), out)
        return 0
    back = [int(a.split("=")[1]) for a in sys.argv if a.startswith("--back=")]
    if back:
        total = data.count(b"\x1b[?2026l")
        seen = [0]

        def count(grid):
            seen[0] += 1
            return seen[0] >= total - back[0]
        draw(replay(data, cols, rows, count), out)
        return 0
    # The last few frames are enough.
    cut = max(0, len(data) - 3_000_000)
    draw(replay(data[cut:], cols, rows), out)
    return 0


if __name__ == "__main__":
    sys.exit(main())
