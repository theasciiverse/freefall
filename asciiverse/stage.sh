#!/bin/sh
# Lays out the av archive in stage/: the first screen (launcher/) at the
# top, the engines it starts in lib/, our game data in data/, and the
# licenses and credits. The same on every system.
set -eu
cd "$(dirname "$0")/.."
rm -rf stage && mkdir -p stage/lib stage/data stage/licenses
exe=
[ -f build/release/freefall.exe ] && exe=.exe
cp "build/release/freefall$exe" stage/
for e in reach descent1 descent2; do
    cp "build/release/lib/$e$exe" stage/lib/
done
cp build/data/freefall.hog stage/data/
cp README.md stage/
cp COPYING.txt GPL-3.txt stage/licenses/
cp data/models/kenney-space-kit/License.txt stage/licenses/kenney-space-kit.txt
cp data/walls/SOURCES.txt stage/licenses/walls.txt
cp data/music/SOURCES.txt stage/licenses/music.txt
cp launcher/THIRD-PARTY.txt stage/licenses/launcher-crates.txt
