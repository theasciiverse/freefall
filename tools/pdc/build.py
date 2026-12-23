"""Build freefall.hog from data/.

    python3 -m tools.pdc.build [--out build/data]

SPDX-License-Identifier: GPL-3.0-or-later
"""
import argparse
import os
import sys

import numpy as np

from . import art, combat, doors, stations, font, gauges, hog, level, model, objmodel, palette as P, pcx, sounds, tables, text, walls

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
DATA = os.path.join(ROOT, "data")


def mission(levels):
    head = ("name = The Cinder Reach\n"
            "type = normal\n"
            f"num_levels = {len(levels)}\n")
    return (head + "".join(f"{n}\n" for n in levels) + "num_secrets = 0\n"
            "briefing = freefall.tex\nending = freefall.tex\n").encode("ascii")


def music():
    """The OGG files and the song list in the engine's order: title,
    briefing, credits, end of level, end of game, then the level songs
    (the engine cycles through those)."""
    d = os.path.join(DATA, "music")
    names = ["title.ogg", "level1.ogg", "level2.ogg", "level3.ogg", "ending.ogg"]
    out = []
    for n in names:
        with open(os.path.join(d, n), "rb") as f:
            out.append((n, f.read()))
    order = ["title.ogg", "title.ogg", "ending.ogg", "ending.ogg", "ending.ogg",
             "level1.ogg", "level2.ogg", "level3.ogg"]
    out.append(("descent.sng", "".join(f"{n}\n" for n in order).encode("ascii")))
    return out


def fonts(pal6, glyphs):
    white = font.gradient((0.95, 0.97, 1.0), (0.6, 0.68, 0.8))
    amber = font.gradient((1.0, 0.9, 0.45), (0.9, 0.5, 0.1))
    dim = font.gradient((0.55, 0.6, 0.7), (0.35, 0.4, 0.5))
    big = font.gradient((1.0, 0.85, 0.35), (0.6, 0.25, 0.04))
    out = []
    for suffix, s in (("", 1), ("h", 2)):
        out += [
            (f"font1-1{suffix}.fnt", font.build_fnt(glyphs, 2 * s, big, pal6)),
            (f"font2-1{suffix}.fnt", font.build_fnt(glyphs, s, white, pal6)),
            (f"font2-2{suffix}.fnt", font.build_fnt(glyphs, s, amber, pal6)),
            (f"font2-3{suffix}.fnt", font.build_fnt(glyphs, s, dim, pal6)),
            (f"font3-1{suffix}.fnt", font.build_fnt(glyphs, s)),
        ]
    return out


def pictures(pal6, glyphs):
    pal8 = P.pal8(pal6)
    out = []
    for name, (w, h) in (("menu.pcx", (320, 200)), ("menub.pcx", (640, 480))):
        out.append((name, pcx.build_pcx(art.title_screen(h, w, pal6, glyphs), pal8)))
    for name, (w, h) in (("brief.pcx", (320, 200)), ("briefb.pcx", (640, 480))):
        out.append((name, pcx.build_pcx(art.briefing_screen(h, w, pal6), pal8)))
    for name, (w, h), seed in (("scores.pcx", (320, 200), 11), ("scoresb.pcx", (640, 480), 11),
                               ("stars.pcx", (320, 200), 13), ("starsb.pcx", (640, 480), 13)):
        out.append((name, pcx.build_pcx(art.rock(h, w, pal6, seed, lo=0.03, hi=0.2), pal8)))
    return out


def build(out_dir, levels_dir=None):
    levels_dir = levels_dir or os.path.join(DATA, "levels")
    pal6 = P.default_palette()
    glyphs = font.load_glyphs(os.path.join(DATA, "fonts", "freefall5x7.txt"))
    pal = P.build_256(pal6)
    files = [("default.256", pal), ("groupa.256", pal), ("palette.256", pal), ("credits.256", pal)]
    files += fonts(pal6, glyphs)
    files += pictures(pal6, glyphs)
    files.append(("descent.tex", text.build_tex(os.path.join(DATA, "text", "strings.txt"))))
    with open(os.path.join(DATA, "text", "briefing.txt"), encoding="ascii") as f:
        files.append(("freefall.tex", f.read().encode("ascii")))     # briefings and ending
    with open(os.path.join(DATA, "text", "credits.txt"), encoding="ascii") as f:
        files.append(("credits.tex", f.read().encode("ascii")))      # the credits roll
    pig = tables.Pig()
    ham = tables.Ham()
    wl = walls.Walls(os.path.join(DATA, "walls"), pal6, pig)
    ham.textures = wl.textures
    ham.eclips = wl.eclips
    wl.add(pig, "fuelpad", stations.energy(pal6), light=0.6)
    wl.add(pig, "mendpad", stations.repair(pal6), light=0.6)
    door_tex = [wl.add(pig, f"door{i:02d}", f) for i, f in enumerate(doors.frames(pal6))]
    ham.models = [model.player_ship(), model.drone(), model.reactor(), model.reactor_wreck(),
                  model.wasp(), model.brute(), model.drone()] + [model.drone()] * 7
    for slot, m in objmodel.load_manifest(os.path.join(DATA, "models", "MODELS.txt")).items():
        ham.models[slot] = m
    ham.dead_models = {2: 3}
    ham.gauges = gauges.add(pig, pal6)
    combat.build(pig, pal6, ham, [np.array(m.points) for m in ham.models])
    ham.wall_anims = [combat.door_clip(door_tex)]
    scenery = {}
    for marker, slot, shields in (("0", 7, 12.0), ("1", 8, 30000.0), ("2", 9, 30000.0),
                                  ("3", 10, 30000.0), ("4", 11, 40.0)):
        origin, size = ham.models[slot].scenery
        scenery[marker] = (slot, origin, size, shields)
    ham.player_ship["expl_vclip"] = combat.V_BIG_PLAYER_EXPL
    # Gun points: the engine refuses one more than 5 units from the centre.
    ham.player_ship["gun_points"] = [
        (-1.3, -0.6, 3.8), (1.3, -0.6, 3.8), (-1.2, -0.6, 2.5), (1.2, -0.6, 2.5),
        (-1.5, -0.8, 1.5), (1.5, -0.8, 1.5), (0.0, -0.5, 3.0), (0.0, -0.9, -1.5)]
    ham.player_ship["model"] = 0
    samples, table = sounds.build()
    ham.sounds = [(n, n) for n in table]
    files.append(("descent2.ham", ham.build()))
    files.append(("groupa.pig", pig.build()))
    level_files = []
    for lname in sorted(os.listdir(levels_dir)):
        if lname.endswith(".txt"):
            level_files.append(lname[:-4] + ".rl2")
            with open(os.path.join(levels_dir, lname)) as f:
                lv = level.Level(f.read(), wl, ham.powerup_vclips, scenery)
            files.append((lname[:-4] + ".rl2", lv.build()))
    s22, s11 = tables.Sounds(), tables.Sounds()
    for name, x in samples:
        s22.add(name, sounds.to_u8(x))
        s11.add(name, sounds.to_u8(x, rate=sounds.RATE // 2))
    files += [("descent2.s22", s22.build()), ("descent2.s11", s11.build())]
    files.append(("freefall.mn2", mission(level_files)))
    files += music()
    os.makedirs(out_dir, exist_ok=True)
    path = os.path.join(out_dir, "freefall.hog")
    blob = hog.build_hog(files)
    with open(path, "wb") as f:
        f.write(blob)
    print(f"{path}: {len(files)} files, {len(blob)} bytes")
    return path


def main(argv=None):
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", default=os.path.join(ROOT, "build", "data"))
    ap.add_argument("--levels", help="build these levels instead of data/levels (for tests)")
    a = ap.parse_args(argv)
    build(a.out, a.levels)


if __name__ == "__main__":
    sys.exit(main())
