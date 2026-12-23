#!/bin/sh
# Play the game with keys typed on a schedule, for tests.
#
#   tools/test/keyrun.sh OUT "DELAY:KEYS|DELAY:KEYS|..."
#
# Each step waits DELAY seconds, then types KEYS (printf escapes, so
# '\r' is Enter). The game runs in a fresh HOME under OUT, through
# `script` (it needs a terminal), inside a 2 GB memory cap, and is
# stopped after T seconds (default 20). Left in OUT afterwards:
#   frames/NNNN.ppm  a frame every half second (FREEFALL_FRAMES)
#   frame.ppm        the last frame
#   dbg.txt          keys, ship state and hits (FREEFALL_DEBUG)
# Variables: T, COLS, ROWS, GAME (the program, default the term build), HOG (hog folder, default build/data),
# GAMEARGS (default -nosound -nomusic), STREAM (where the terminal
# stream goes, default OUT/out.txt; it grows by gigabytes on long runs,
# so keep OUT on disk, or send it to /dev/null).
# A new pilot "ace" takes: "4:ace\r|2:\r|1:\r|1:\r" (name, New game,
# first level, difficulty); briefings then need Enter or Space.
#
# SPDX-License-Identifier: GPL-3.0-or-later
set -u
ROOT=$(cd "$(dirname "$0")/../.." && pwd)
OUT=$(mkdir -p "$1" && cd "$1" && pwd)
SEQ=$2
GAME=${GAME:-$ROOT/build/term/d2x-rebirth/d2x-rebirth}
rm -rf "$OUT/home" "$OUT/frames" "$OUT/dbg.txt" "$OUT/frame.ppm"
mkdir -p "$OUT/home" "$OUT/frames"
(
    IFS='|'
    for step in $SEQ; do
        sleep "${step%%:*}"
        printf "${step#*:}"
    done
    sleep "${T:-20}"
) | HOME=$OUT/home FREEFALL_DEBUG=$OUT/dbg.txt FREEFALL_FRAME=$OUT/frame.ppm \
    FREEFALL_FRAMES=$OUT/frames FREEFALL_TEXTLOG=$OUT/text.txt \
    timeout -s KILL $((${T:-20} + 10)) script -qe -c "stty cols ${COLS:-100} rows ${ROWS:-30}; \
systemd-run --user --scope -q -p MemoryMax=2G timeout ${T:-20} $GAME ${GAMEARGS:--nosound -nomusic} \
-hogdir ${HOG:-$ROOT/build/data}" "${STREAM:-$OUT/out.txt}" >/dev/null 2>&1 &
wait_for=$((${T:-20} + 10))
# Return when the game is gone (the key feeder may still be sleeping).
i=0
while [ $i -lt $wait_for ]; do
    sleep 1
    i=$((i + 1))
    pgrep -f "$GAME" >/dev/null || [ $i -lt 3 ] || break
done
pkill -KILL -f "^$GAME" 2>/dev/null
echo "$(ls "$OUT/frames" | wc -l) frames in $OUT/frames"
