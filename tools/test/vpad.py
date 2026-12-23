"""A virtual gamepad for tests: an Xbox 360-style pad made through
/dev/uinput, which SDL finds and maps like the real thing.

    python3 tools/test/vpad.py "DELAY:ACTION|DELAY:ACTION|..."

Each step waits DELAY seconds, then does ACTION:
    a b x y lb rb back start guide ls rs   press and release a button
    up down left right                     tap the d-pad
    lx=N ly=N rx=N ry=N                    move a stick (-32768 to 32767)
    lt=N rt=N                              squeeze a trigger (0 to 255)
    +a / -a                                hold / let go of a button
The pad stays plugged in for a second after the last step.

Needs write access to /dev/uinput.

SPDX-License-Identifier: GPL-3.0-or-later
"""
import ctypes
import fcntl
import os
import struct
import sys
import time

EV_SYN, EV_KEY, EV_ABS = 0, 1, 3
BUTTONS = {
    "a": 0x130, "b": 0x131, "x": 0x133, "y": 0x134,
    "lb": 0x136, "rb": 0x137, "back": 0x13a, "start": 0x13b,
    "guide": 0x13c, "ls": 0x13d, "rs": 0x13e,
}
AXES = {  # code, min, max
    "lx": (0x00, -32768, 32767), "ly": (0x01, -32768, 32767),
    "lt": (0x02, 0, 255),
    "rx": (0x03, -32768, 32767), "ry": (0x04, -32768, 32767),
    "rt": (0x05, 0, 255),
    "hatx": (0x10, -1, 1), "haty": (0x11, -1, 1),
}
DPAD = {"up": ("haty", -1), "down": ("haty", 1),
        "left": ("hatx", -1), "right": ("hatx", 1)}


def _IOW(nr, size):
    return (1 << 30) | (size << 16) | (ord("U") << 8) | nr


UI_SET_EVBIT = _IOW(100, 4)
UI_SET_KEYBIT = _IOW(101, 4)
UI_SET_ABSBIT = _IOW(103, 4)
UI_DEV_CREATE = (ord("U") << 8) | 1
UI_DEV_DESTROY = (ord("U") << 8) | 2


class Pad:
    def __init__(self):
        self.fd = os.open("/dev/uinput", os.O_WRONLY | os.O_NONBLOCK)
        for ev in (EV_KEY, EV_ABS):
            fcntl.ioctl(self.fd, UI_SET_EVBIT, ev)
        for code in BUTTONS.values():
            fcntl.ioctl(self.fd, UI_SET_KEYBIT, code)
        absmin, absmax, absflat = [0] * 64, [0] * 64, [0] * 64
        for code, lo, hi in AXES.values():
            fcntl.ioctl(self.fd, UI_SET_ABSBIT, code)
            absmin[code], absmax[code] = lo, hi
            absflat[code] = 128 if hi > 255 else 0
        name = b"FreeFall test pad (Xbox 360 layout)"
        # struct uinput_user_dev: name[80], input_id (bustype, vendor,
        # product, version), ff_effects_max, absmax, absmin, absfuzz, absflat
        dev = struct.pack("80sHHHHI64i64i64i64i", name, 0x03, 0x045e, 0x028e,
                          0x0114, 0, *absmax, *absmin, *([0] * 64), *absflat)
        os.write(self.fd, dev)
        fcntl.ioctl(self.fd, UI_DEV_CREATE)

    def emit(self, typ, code, value):
        now = time.time()
        sec, usec = int(now), int((now % 1) * 1e6)
        os.write(self.fd, struct.pack("llHHi", sec, usec, typ, code, value))
        os.write(self.fd, struct.pack("llHHi", sec, usec, EV_SYN, 0, 0))

    def close(self):
        fcntl.ioctl(self.fd, UI_DEV_DESTROY)
        os.close(self.fd)


def act(pad, action):
    if action in BUTTONS:
        pad.emit(EV_KEY, BUTTONS[action], 1)
        time.sleep(0.12)
        pad.emit(EV_KEY, BUTTONS[action], 0)
    elif action[:1] in "+-" and action[1:] in BUTTONS:
        pad.emit(EV_KEY, BUTTONS[action[1:]], 1 if action[0] == "+" else 0)
    elif action in DPAD:
        axis, value = DPAD[action]
        pad.emit(EV_ABS, AXES[axis][0], value)
        time.sleep(0.12)
        pad.emit(EV_ABS, AXES[axis][0], 0)
    elif "=" in action:
        name, value = action.split("=", 1)
        pad.emit(EV_ABS, AXES[name][0], int(value))
    else:
        raise SystemExit(f"vpad: no such action {action!r}")


def main():
    steps = [s.split(":", 1) for s in sys.argv[1].split("|") if s]
    pad = Pad()
    try:
        for delay, action in steps:
            time.sleep(float(delay))
            act(pad, action)
        time.sleep(1)
    finally:
        pad.close()
    return 0


if __name__ == "__main__":
    sys.exit(main())
