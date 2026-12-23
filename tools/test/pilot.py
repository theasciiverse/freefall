"""An autopilot for tests and the catalog preview: it plays FreeFall through
a virtual pad (vpad.Pad), steering by the ship state the game writes to
FREEFALL_DEBUG (best at FREEFALL_DEBUG_HZ=20).

    python3 tools/test/pilot.py DEBUGFILE [--time=S] [--log=FILE] [--start=S] [--levels=DIR]

It plans on the level files (data/levels/levelNN.txt, cubes of 20 units):
a route through open cubes to the nearest miner not yet picked up, then
to the reactor, which it shoots until it blows, then out to the exit;
robots it can see on the way it turns to and shoots. Locked doors count
as open once the reactor is down. Outside flight (menus, briefings, the
score screen) it presses A; when dead, the trigger. It writes what it
does to --log, and at the end a summary per level: time taken, deaths,
whether it got out.

Plugs in the pad at once, then waits --start seconds (so the pilot's name
can be typed first), and stops after --time seconds (default 600).

SPDX-License-Identifier: GPL-3.0-or-later
"""
import collections
import math
import os
import sys
import time

sys.path.insert(0, os.path.dirname(__file__))
sys.path.insert(0, os.path.join(os.path.dirname(__file__), "..", ".."))
import vpad  # noqa: E402
from tools.pdc import level as levelfile  # noqa: E402

CELL = 20.0
ROOT = os.path.join(os.path.dirname(__file__), "..", "..")
LEVELS = os.path.join(ROOT, "data", "levels")     # --levels=DIR for a test hog
FULL = 32767
SOLID_MARKS = set()     # every non-space, non-dot character is an open cube


def load_level(num):
    path = os.path.join(LEVELS, f"level{num:02d}.txt")
    with open(path) as f:
        return levelfile.parse(f.read())


def cell_of(p):
    return tuple(int(math.floor(c / CELL)) for c in p)


def centre(c):
    return tuple((a + 0.5) * CELL for a in c)


SCENERY = "01234"


def aim_point(c, cells):
    """Where to fly through cube c: its centre, or over the scenery in it."""
    x, y, z = centre(c)
    return (x, y + 5, z) if cells.get(c) in SCENERY else (x, y, z)


def sub(a, b):
    return tuple(x - y for x, y in zip(a, b))


def dot(a, b):
    return sum(x * y for x, y in zip(a, b))


def norm(a):
    return math.sqrt(dot(a, a))


class State:
    """The newest complete block from the debug file."""

    def __init__(self, path):
        self.path = path
        self.offset = 0
        self.partial = ""
        self.play = {}
        self.ship = None
        self.robots = []
        self.reactor = None
        self.stamp = 0.0         # wall time of the newest ship line
        self._robots = []
        self._reactor = None

    def poll(self):
        try:
            with open(self.path) as f:
                f.seek(self.offset)
                data = f.read()
                self.offset = f.tell()
        except FileNotFoundError:
            return
        data = self.partial + data
        lines = data.split("\n")
        self.partial = lines.pop()
        for line in lines:
            if line.startswith("play "):
                self.play = dict(kv.split("=") for kv in line[5:].split())
                self.play = {k: int(v) for k, v in self.play.items()}
                self._robots, self._reactor = [], None
            elif line.startswith("t="):
                kv = dict(x.split("=", 1) for x in line.split() if "=" in x)
                vec = lambda s: tuple(int(v) for v in s.split(","))  # noqa: E731
                self.ship = {
                    "f": tuple(v / 65536 for v in vec(kv["f"])),
                    "r": tuple(v / 65536 for v in vec(kv["r"])),
                    "u": tuple(v / 65536 for v in vec(kv["u"])),
                    "pos": vec(kv["pos"]),
                    "sh": int(kv["sh"]), "en": int(kv["en"]),
                }
                self.stamp = time.time()
            elif line.startswith("  robot "):
                kv = dict(x.split("=", 1) for x in line.split() if "=" in x)
                self._robots.append(tuple(int(v) for v in kv["pos"].split(",")))
                self.robots = self._robots
            elif line.startswith("  reactor "):
                kv = dict(x.split("=", 1) for x in line.split() if "=" in x)
                self._reactor = tuple(int(v) for v in kv["pos"].split(","))
                self.reactor = self._reactor
            if line.startswith("t="):
                # A block with no robot lines has none left.
                self.robots, self.reactor = self._robots, self._reactor


class Pilot:
    def __init__(self, state, pad, log):
        self.s = state
        self.pad = pad
        self.log = log
        self.level = None
        self.cells = {}
        self.visited = set()
        self.axes = {}
        self.buttons = {}
        self.last_a = 0.0
        self.stats = collections.OrderedDict()
        self.dead_seen = False
        self.goal_note = ""
        self.trail = collections.deque()     # (time, pos) while travelling
        self.unstick_until = 0.0

    # ---- pad ----
    def axis(self, name, value):
        value = int(max(-FULL, min(FULL, value)))
        if abs(value - self.axes.get(name, 0)) > 600 or (value == 0 and self.axes.get(name)):
            self.pad.emit(vpad.EV_ABS, vpad.AXES[name][0], value)
            self.axes[name] = value

    def button(self, name, down):
        if name in ("rt", "lt"):    # triggers are axes
            value = 255 if down else 0
            if self.axes.get(name, 0) != value:
                self.pad.emit(vpad.EV_ABS, vpad.AXES[name][0], value)
                self.axes[name] = value
            return
        if self.buttons.get(name, False) != down:
            self.pad.emit(vpad.EV_KEY, vpad.BUTTONS[name], 1 if down else 0)
            self.buttons[name] = down

    def release_all(self):
        for name in list(self.axes):
            self.axis(name, 0)
        for name in list(self.buttons):
            self.button(name, False)

    def tap(self, name):
        self.button(name, True)
        time.sleep(0.1)
        self.button(name, False)

    # ---- the map ----
    def open_cell(self, c, goal=None):
        ch = self.cells.get(c)
        if ch is None:
            return False
        if ch == "L" and not self.s.play.get("cc"):
            return False
        if ch == "X" and goal != "exit":
            return False
        return True

    def route(self, start, targets, goal=None):
        """Shortest path of cubes from start to any of targets."""
        targets = set(targets)
        prev = {start: None}
        todo = collections.deque([start])
        while todo:
            c = todo.popleft()
            if c in targets:
                path = []
                while c is not None:
                    path.append(c)
                    c = prev[c]
                return path[::-1]
            for d in levelfile.SIDE_DIR:
                n = (c[0] + d[0], c[1] + d[1], c[2] + d[2])
                if n not in prev and (self.open_cell(n, goal) or n in targets):
                    prev[n] = c
                    todo.append(n)
        return None

    def clear_line(self, a, b, margin=0.0):
        """Whether the straight line from a to b stays in open cubes (sampled),
        margin units off the line on each side too."""
        d = sub(b, a)
        n = max(2, int(norm(d) / 2))
        offsets = [(0, 0, 0)]
        if margin:
            offsets += [(margin, 0, 0), (-margin, 0, 0), (0, margin, 0), (0, -margin, 0),
                        (0, 0, margin), (0, 0, -margin)]
        for k in range(n + 1):
            t = k / n
            for o in offsets:
                p = tuple(a[i] + d[i] * t + o[i] for i in range(3))
                c = cell_of(p)
                if c not in self.cells or (self.cells[c] == "L" and not self.s.play.get("cc")):
                    return False
                if self.cells[c] == "=" and margin == 0.0:
                    # a closed door blocks shots and sight
                    pass
        return True

    # ---- flying ----
    def steer(self, target, thrust_ok=True, stop_at=0.0):
        sh = self.s.ship
        pos = sh["pos"]
        d = sub(target, pos)
        dist = norm(d)
        x, y, z = dot(d, sh["r"]), dot(d, sh["u"]), dot(d, sh["f"])
        yaw = math.atan2(x, z)
        pitch = math.atan2(y, z)
        gain = FULL / 0.5
        self.axis("rx", yaw * gain)
        self.axis("ry", -pitch * gain)
        # level the wings: right wing up (r.y > 0) banks right
        roll = sh["r"][1]
        self.button("rb", roll > 0.2)
        self.button("lb", roll < -0.2)
        off = math.acos(max(-1.0, min(1.0, z / dist))) if dist > 0.01 else 0.0
        if thrust_ok and dist > stop_at:
            fwd = max(0.0, math.cos(min(off * 1.6, math.pi / 2)))
            speed = min(1.0, (dist - stop_at) / 30.0 + 0.25)
            self.axis("ly", -FULL * fwd * speed)
        elif stop_at and dist < stop_at * 0.6:
            self.axis("ly", FULL * 0.4)
        else:
            self.axis("ly", 0)
        # slide toward the line when close to it (corners)
        self.axis("lx", max(-1.0, min(1.0, x / 10.0)) * FULL * 0.5 if thrust_ok else 0)
        return off, dist

    def visible_robot(self, pos):
        best = None
        for r in self.s.robots:
            c = cell_of(r)
            if c not in self.cells:
                continue
            dist = norm(sub(r, pos))
            if dist < 120 and self.clear_line(pos, r) and (best is None or dist < best[0]):
                best = (dist, r)
        return best

    def note(self, text):
        if text != self.goal_note:
            self.goal_note = text
            self.log.write(f"{time.strftime('%H:%M:%S')} lvl={self.level} {text}\n")
            self.log.flush()

    def level_stats(self):
        return self.stats.setdefault(self.level, {"start": time.time(), "deaths": 0, "out": False, "time": None})

    def step(self):
        s = self.s
        now = time.time()
        play = s.play
        if not play or not play.get("fly") or s.ship is None or now - s.stamp > 1.0:
            self.release_all()
            if now - self.last_a > 1.5:
                self.note("not flying: A")
                self.tap("a")
                self.last_a = now
            return
        if play["lvl"] != self.level:
            if self.level in self.stats and play["lvl"] > (self.level or 0):
                st = self.stats[self.level]
                st["out"] = True
                if st["time"] is None:
                    st["time"] = now - st["start"]
            self.level = play["lvl"]
            if self.level < 1:
                return
            _, self.cells = load_level(self.level)
            self.visited = set()
            self.level_stats()
            self.note(f"level {self.level}: {len(self.cells)} cubes")
        st = self.level_stats()
        if play.get("dead"):
            self.release_all()
            if not self.dead_seen:
                st["deaths"] += 1
                self.dead_seen = True
                self.note("dead")
            if now - self.last_a > 1.0:
                self.button("rt", True)
                time.sleep(0.1)
                self.button("rt", False)
                self.last_a = now
            return
        self.dead_seen = False
        if play.get("end"):
            self.release_all()
            if st["time"] is None:
                st["time"] = now - st["start"]
                st["out"] = True
                self.note(f"out in {st['time']:.0f} s")
            return
        sh = s.ship
        pos = sh["pos"]
        here = cell_of(pos)
        if here in self.cells:
            self.visited.add(here)

        # 1. a robot in sight: face it and fire
        seen = self.visible_robot(pos)
        if seen:
            dist, r = seen
            off, _ = self.steer(r, thrust_ok=False)
            self.axis("ly", FULL * 0.3 if dist < 25 else 0)
            # weave from side to side, as a player dodging would, where
            # there is room
            side = math.sin(now * 1.7)
            dodge = tuple(p + 8 * side * r for p, r in zip(pos, s.ship["r"]))
            self.axis("lx", FULL * 0.8 * side if self.clear_line(pos, dodge) else 0)
            self.button("rt", off < 0.12)
            self.note("fighting")
            return

        # 2. the reactor, while it stands
        if not play.get("cc") and s.reactor is not None:
            r = s.reactor
            if norm(sub(r, pos)) < 70 and self.clear_line(pos, r):
                off, dist = self.steer(r, thrust_ok=True, stop_at=30)
                self.button("rt", off < 0.15)
                self.note("shooting the reactor")
                return
        self.button("rt", False)

        # 3. where to go next
        miners = [c for c, ch in self.cells.items() if ch == "P" and c not in self.visited]
        if miners:
            goal, targets = "miner", miners
        elif not play.get("cc") and s.reactor is not None:
            rc = cell_of(s.reactor)
            goal, targets = "reactor", [n for n in self.cells
                                        if sum(abs(a - b) for a, b in zip(n, rc)) == 1]
        else:
            goal, targets = "exit", [c for c, ch in self.cells.items() if ch == "X"]
        start = here if here in self.cells else min(self.cells, key=lambda c: norm(sub(centre(c), pos)))
        path = self.route(start, targets, goal)
        if not path:
            self.note(f"no way to the {goal}")
            self.release_all()
            return
        # head for the furthest cube on the route still in plain sight
        aim = aim_point(path[min(1, len(path) - 1)], self.cells)
        for c in path[1:6]:
            if self.clear_line(pos, aim_point(c, self.cells), margin=4.0):
                aim = aim_point(c, self.cells)
            else:
                break
        if goal == "exit" and len(path) <= 2:
            aim = centre(path[-1])
        # stuck (scenery, a robot, a corner): back off and shoot ahead
        self.trail.append((now, pos))
        while self.trail and now - self.trail[0][0] > 2.5:
            self.trail.popleft()
        if now < self.unstick_until:
            self.steer(aim, thrust_ok=False)
            self.axis("ly", FULL * 0.6)
            self.button("rt", True)
            self.note("stuck: backing off")
            return
        if (len(self.trail) > 10 and now - self.trail[0][0] > 2.0
                and norm(sub(pos, self.trail[0][1])) < 3.0):
            self.unstick_until = now + 1.0
            self.trail.clear()
            return
        self.steer(aim, thrust_ok=True)
        self.note(f"to the {goal}")

    def summary(self):
        lines = []
        for lvl, st in self.stats.items():
            took = f"{st['time']:.0f} s" if st["time"] is not None else "-"
            lines.append(f"level {lvl}: {'out' if st['out'] else 'not out'}, {took}, {st['deaths']} deaths")
        return "\n".join(lines)


def main():
    path = sys.argv[1]
    opts = dict(a[2:].split("=", 1) for a in sys.argv[2:] if a.startswith("--") and "=" in a)
    limit = float(opts.get("time", 600))
    global LEVELS
    LEVELS = opts.get("levels", LEVELS)
    log = open(opts["log"], "w") if "log" in opts else sys.stderr
    pad = vpad.Pad()
    time.sleep(float(opts.get("start", 0)))
    state = State(path)
    pilot = Pilot(state, pad, log)
    end = time.time() + limit
    try:
        while time.time() < end:
            state.poll()
            pilot.step()
            time.sleep(0.04)
    finally:
        pilot.release_all()
        pad.close()
        log.write(pilot.summary() + "\n")
        log.flush()
    return 0


if __name__ == "__main__":
    sys.exit(main())
