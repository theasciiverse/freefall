"""Smoke test of the Windows build in a pseudo console (ConPTY, through
pywinpty), as the catalog's own smoke test runs it: the staged game, 100x30,
silent; a pilot is made (ace, Enter) and the main menu must come up with
our version on it (FREEFALL_TEXTLOG lists the text handed to the terminal).

  python asciiverse/smoke-windows.py stage\\freefall.exe TEXTLOG VERSION

VERSION empty: any "FreeFall " line will do (a branch build).
"""
import os
import subprocess
import sys
import threading
import time

from winpty import PtyProcess

exe, textlog, version = sys.argv[1], sys.argv[2], sys.argv[3] if len(sys.argv) > 3 else ""
os.environ["FREEFALL_TEXTLOG"] = textlog
# pywinpty looks the program up with shutil.which on the first word as
# written (quotes kept), so an absolute path, quoted only when it must be
p = PtyProcess.spawn(subprocess.list2cmdline([os.path.abspath(exe), "reach", "-nosound", "-nomusic"]),
                     dimensions=(30, 100))
out = []


def reader():
    while True:
        try:
            out.append(p.read(4096))
        except Exception:
            return


threading.Thread(target=reader, daemon=True).start()
time.sleep(6)
if p.isalive():
    p.write("ace\r")
time.sleep(8)
alive = p.isalive()
code = None if alive else p.exitstatus
if alive:
    p.terminate(force=True)
time.sleep(0.5)

text = ""
if os.path.exists(textlog):
    with open(textlog, encoding="utf-8", errors="replace") as f:
        text = f.read()
print("still running" if alive else f"exited with {code}")
print(f"terminal output: {sum(len(c) for c in out)} characters")
print("--- text handed to the terminal (first 40 lines)")
print("\n".join(text.splitlines()[:40]))
want = f"FreeFall {version}"
ok = alive and any(want in line for line in text.splitlines())
if not ok:
    print("--- last terminal output")
    print(repr("".join(out)[-2000:]))
    print(f"FAIL: no line with {want!r}" if alive else "FAIL: the game exited")
sys.exit(0 if ok else 1)
