#!/bin/sh
# Builds FreeFall for a release, on Linux (glibc; on Ubuntu 22.04, so it
# runs on glibc 2.35 and newer). Leaves build/release/freefall (the
# first screen), the engines in build/release/lib/ and our game data in
# build/data/freefall.hog.
#
# The engines need only libc and libm: SDL2, SDL2_mixer and PhysicsFS are
# built static from pinned sources below (SDL with its dummy video driver
# only, the picture being the terminal's; ALSA, PulseAudio, PipeWire and
# udev are loaded at run time when present, and the game plays silently
# without them), libpng, zlib, chafa and GLib come from their static
# archives, and libstdc++ and libgcc are linked in. No libcaca: its
# picture is for local builds.
#
# Needs Rust 1.93 or newer, a C++23 compiler (GCC 14 or newer; CXX and CC name it), cmake,
# SCons, pkg-config, Python 3 with numpy and Pillow, and the -dev packages
# for libpng, zlib, chafa, GLib, ALSA, PulseAudio and udev.
set -eu
cd "$(dirname "$0")/.."
ROOT=$PWD
R=$ROOT/build/rel
P=$R/prefix
mkdir -p "$R/src" "$P/lib"

fetch() {    # url file sha256
    [ -f "$R/src/$2" ] || curl -sSL -o "$R/src/$2" "$1"
    echo "$3  $R/src/$2" | sha256sum -c -
}
fetch https://github.com/libsdl-org/SDL/releases/download/release-2.32.10/SDL2-2.32.10.tar.gz \
    SDL2-2.32.10.tar.gz 5f5993c530f084535c65a6879e9b26ad441169b3e25d789d83287040a9ca5165
fetch https://github.com/libsdl-org/SDL_mixer/releases/download/release-2.8.1/SDL2_mixer-2.8.1.tar.gz \
    SDL2_mixer-2.8.1.tar.gz cb760211b056bfe44f4a1e180cc7cb201137e4d1572f2002cc1be728efd22660
fetch https://github.com/icculus/physfs/archive/refs/tags/release-3.2.0.tar.gz \
    physfs-3.2.0.tar.gz 1991500eaeb8d5325e3a8361847ff3bf8e03ec89252b7915e1f25b3f8ab5d560

cmake_lib() {    # tarball folder options...
    t=$1 d=$2; shift 2
    rm -rf "$R/$d" && tar -xzf "$R/src/$t" -C "$R"
    cmake -S "$R/$d" -B "$R/$d/out" -DCMAKE_BUILD_TYPE=Release \
        -DCMAKE_INSTALL_PREFIX="$P" -DCMAKE_INSTALL_LIBDIR=lib \
        -DCMAKE_PREFIX_PATH="$P" -DCMAKE_POSITION_INDEPENDENT_CODE=ON "$@" >/dev/null
    cmake --build "$R/$d/out" -j4 >/dev/null
    cmake --install "$R/$d/out" >/dev/null
}
[ -f "$P/lib/libSDL2.a" ] || cmake_lib SDL2-2.32.10.tar.gz SDL2-2.32.10 \
    -DSDL_SHARED=OFF -DSDL_STATIC=ON -DSDL_TEST=OFF \
    -DSDL_X11=OFF -DSDL_WAYLAND=OFF -DSDL_KMSDRM=OFF -DSDL_OPENGL=OFF \
    -DSDL_OPENGLES=OFF -DSDL_VULKAN=OFF -DSDL_DIRECTFB=OFF -DSDL_RPI=OFF \
    -DSDL_OFFSCREEN=OFF -DSDL_DUMMYVIDEO=ON -DSDL_IBUS=OFF -DSDL_DBUS=OFF \
    -DSDL_JACK=OFF -DSDL_SNDIO=OFF -DSDL_ESD=OFF -DSDL_ARTS=OFF -DSDL_NAS=OFF \
    -DSDL_ALSA=ON -DSDL_ALSA_SHARED=ON -DSDL_PULSEAUDIO=ON -DSDL_PULSEAUDIO_SHARED=ON \
    -DSDL_PIPEWIRE=ON -DSDL_PIPEWIRE_SHARED=ON -DSDL_LIBUDEV=ON -DSDL_HIDAPI=ON
[ -f "$P/lib/libSDL2_mixer.a" ] || cmake_lib SDL2_mixer-2.8.1.tar.gz SDL2_mixer-2.8.1 \
    -DBUILD_SHARED_LIBS=OFF -DSDL2MIXER_SAMPLES=OFF -DSDL2MIXER_VENDORED=OFF \
    -DSDL2MIXER_VORBIS=STB -DSDL2MIXER_OPUS=OFF -DSDL2MIXER_FLAC=OFF \
    -DSDL2MIXER_MOD=OFF -DSDL2MIXER_MIDI=OFF -DSDL2MIXER_MP3=OFF \
    -DSDL2MIXER_WAVPACK=OFF -DSDL2MIXER_GME=OFF
[ -f "$P/lib/libphysfs.a" ] || cmake_lib physfs-3.2.0.tar.gz physfs-release-3.2.0 \
    -DPHYSFS_BUILD_SHARED=OFF -DPHYSFS_BUILD_STATIC=ON -DPHYSFS_BUILD_TEST=OFF \
    -DPHYSFS_BUILD_DOCS=OFF

# The system's static archives, in a folder searched first, so that -lpng16
# and the rest find lib<name>.a and never the shared library beside it.
A=$R/static
rm -rf "$A" && mkdir -p "$A"
for name in png16 z $(pkg-config --static --libs-only-l chafa | sed 's/-l//g'); do
    case $name in c|m|pthread|dl|rt|resolv) continue ;; esac
    a=
    for d in $(pkg-config --variable=libdir chafa) /usr/lib/$(gcc -dumpmachine) /usr/lib; do
        [ -f "$d/lib$name.a" ] && { a=$d/lib$name.a; break; }
    done
    [ -n "$a" ] || a=$(${CC:-cc} -print-file-name="lib$name.a")
    [ -f "$a" ] || { echo "build.sh: no lib$name.a" >&2; exit 1; }
    ln -sf "$a" "$A/"
done

# pkg-config always asked for static flags, from our prefix first
cat > "$R/pkg-config" <<EOF
#!/bin/sh
PKG_CONFIG_PATH=$P/lib/pkgconfig\${PKG_CONFIG_PATH:+:\$PKG_CONFIG_PATH} exec pkg-config --static "\$@"
EOF
chmod +x "$R/pkg-config"

python3 -m tools.pdc.build

# The three engines (launcher/src/games.rs): reach plays our own data,
# descent1 and descent2 the original games' (originals=1).
# (libcaca's -dev package must not be installed, or SConstruct links it)
rm -rf build/release/lib && mkdir -p build/release/lib
engine() {    # name program options...
    name=$1 prog=$2; shift 2
    PKG_CONFIG=$R/pkg-config ${SCONS:-scons} -j4 "$@" sdl2=1 opengl=0 term=1 sdlmixer=1 \
        sdlimage=0 builddir="build/release/$name" PKG_CONFIG="$R/pkg-config" \
        LINKFLAGS="-L$A -L$P/lib -static-libstdc++ -static-libgcc"
    cp "build/release/$name/$prog/$prog" "build/release/lib/$name"
    strip "build/release/lib/$name"
}
engine reach d2x-rebirth d1x=0 d2x=1
engine descent1 d1x-rebirth d1x=1 d2x=0 originals=1
engine descent2 d2x-rebirth d1x=0 d2x=1 originals=1

# the first screen
${CARGO:-cargo} build --release --locked --manifest-path launcher/Cargo.toml
cp launcher/target/release/freefall build/release/freefall
