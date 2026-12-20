<p align="center"><a href="https://asciiverse.sh"><img src="https://asciiverse.sh/img/logo.png" alt="Asciiverse: where text comes alive" width="396"></a></p>

> Part of [Asciiverse](https://asciiverse.sh), a free collection of over 400 terminal games and programs, old and new, installed and launched by one small client, [av](https://asciiverse.sh/get-av.html). To play this one: `av install pedigree`

# Pedigree

Fly a mining ship down through the tunnels of the Cinder Reach, where the
robots stopped answering and started shooting. Six degrees of freedom: up
is wherever you decide it is. Drones hunt you down dark rock tunnels,
wasps come in swarms, brutes soak up missiles, and below it all the
Foreman, the rig that ran the deep works, has stopped taking orders from
anyone.

Pedigree is drawn in your terminal, in half blocks, sextants or Braille,
whatever your terminal can show. Your family has flown these mines for
four generations. Nobody is surprised they called you first.

## Playing

    pedigree

| Keys | |
|---|---|
| W / S | thrust forward, back |
| A / D | slide left, right |
| C / X | slide up, down |
| arrows | turn |
| Q / E | bank |
| Space | fire the gun |
| F or Enter | fire a missile |
| G | drop a flare |
| 1 to 5, 6 to 0 | pick a gun, pick a missile |
| Tab | map |
| Esc | menu |

A gamepad works too, plugged in before or during play:

| Pad | |
|---|---|
| left stick | thrust (up, down), slide (left, right) |
| right stick | turn and pitch |
| LB / RB | bank |
| right trigger | fire the gun |
| left trigger | fire a missile |
| Y | drop a flare |
| X | rear view |
| d-pad left, right | next gun, next missile |
| d-pad down | map |
| Start | pause |
| A / B in menus | choose, back |

Both can be rebound under Options, Controls.

Sit in an amber energy station to fill your energy, and in a cyan repair
bay to mend your shields. Destroy the reactor (or whatever runs the
level) and the locked door to the exit opens, and a countdown starts: be
out before it ends.

The picture (half blocks, sextants, chafa, Braille) is chosen under
Options, Graphics.

## Building

Pedigree is the DXX-Rebirth engine with a terminal frontend and data of
its own. You need SCons, SDL2 and SDL2_mixer, PhysicsFS, libpng, chafa
and libcaca, and Python 3 with numpy and Pillow for the data:

    scons d1x=0 d2x=1 sdl2=1 opengl=0 term=1 sdlmixer=1 sdlimage=0 builddir=build/term
    python3 -m tools.pdc.build
    ./build/term/d2x-rebirth/d2x-rebirth -hogdir build/data

Everything the game shows and plays is built from `data/` by
`tools/pdc`: levels drawn as text, walls, models, sounds made in code,
fonts, briefings and pictures.

## Credits

- **Engine:** DXX-Rebirth by the DXX-Rebirth team. See
  [COPYING.txt](COPYING.txt) for its terms, and
  [its own README](Documentation/README-DXX-Rebirth.md).
- **Walls:** Nicolas Burri's d2xx-ai-textures, CC0 1.0
  (github.com/nburri/d2xx-ai-textures).
- **Ships, robots and machines:** Kenney's Space Kit, CC0 1.0
  (kenney.nl/assets/space-kit).
- **Music:** Juhani Junkala's 5 Action Chiptunes (Retro Game Music
  Pack), CC0 1.0 (opengameart.org/content/5-chiptunes-action).
- **Everything else** (the terminal frontend, sounds, fonts, sprites,
  levels, story, the data compiler): ours.

## Licence

Our own code and data are GPL-3.0-or-later; the terminal frontend files
`term/av_*` are GPL-2.0-or-later. The engine's terms are in
[COPYING.txt](COPYING.txt).
