#!/bin/sh
# Builds FreeFall for a release on macOS and on Windows (in MSYS2), as
# asciiverse/build.sh does on Linux. Leaves the engines in build/release/lib/
# and, on macOS, the first screen in build/release/freefall.
#
# The game data, build/data/freefall.hog, is the same everywhere: the
# release workflow makes it once on Linux and puts it there first; without
# it this script makes it (Python 3 with numpy and Pillow).
#
# SDL2, SDL2_mixer (stb_vorbis only) and PhysicsFS are built static from
# the same pinned sources as on Linux. No chafa and no libcaca here, as in
# Aftershock (no static GLib on these systems); no libpng (screenshots
# off). The terminal layer (term/) speaks to a POSIX terminal on macOS and
# to the Windows console in VT mode on Windows.
#
# macOS: ARCH is arm64 or x86_64 (default: the machine's), for macOS 11
# and newer; the binary links only system libraries and frameworks.
# Windows: one .exe linked with -static: system DLLs only. CC and CXX name
# the compiler (clang and clang++; the engine needs C++23).
set -eu
cd "$(dirname "$0")/.."
ROOT=$PWD
R=$ROOT/build/rel
P=$R/prefix
mkdir -p "$R/src" "$P/lib"

case $(uname -s) in
Darwin) OS=macos ;;
MINGW* | MSYS* | CYGWIN*) OS=windows ;;
*) echo "build-port.sh: macOS and Windows only (Linux: asciiverse/build.sh)" >&2; exit 1 ;;
esac
CC=${CC:-clang}
CXX=${CXX:-clang++}

if [ $OS = macos ]; then
    ARCH=${ARCH:-$(uname -m)}
    export MACOSX_DEPLOYMENT_TARGET=11.0
    ARCHFLAGS="-arch $ARCH -mmacosx-version-min=11.0"
    GEN="Unix Makefiles"
    CMAKE_OS="-DCMAKE_OSX_ARCHITECTURES=$ARCH -DCMAKE_OSX_DEPLOYMENT_TARGET=11.0"
    sumcheck() { shasum -a 256 -c -; }
else
    ARCHFLAGS=
    GEN=Ninja
    CMAKE_OS=
    sumcheck() { sha256sum -c -; }
fi

fetch() {    # url file sha256
    [ -f "$R/src/$2" ] || curl -sSL --retry 5 -o "$R/src/$2" "$1"
    echo "$3  $R/src/$2" | sumcheck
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
    # shellcheck disable=SC2086
    cmake -S "$R/$d" -B "$R/$d/out" -G "$GEN" -DCMAKE_BUILD_TYPE=Release \
        -DCMAKE_C_COMPILER="$CC" -DCMAKE_CXX_COMPILER="$CXX" \
        -DCMAKE_INSTALL_PREFIX="$P" -DCMAKE_INSTALL_LIBDIR=lib \
        -DCMAKE_PREFIX_PATH="$P" -DCMAKE_POSITION_INDEPENDENT_CODE=ON \
        -DCMAKE_POLICY_VERSION_MINIMUM=3.5 $CMAKE_OS "$@" >/dev/null
    cmake --build "$R/$d/out" -j4 >/dev/null
    cmake --install "$R/$d/out" >/dev/null
}
# SDL draws nothing (its dummy video driver; the picture is the
# terminal's): no GL, Vulkan, Metal or Direct3D. Sound, timers, events and
# game controllers stay as SDL builds them for the system.
[ -f "$P/lib/libSDL2.a" ] || cmake_lib SDL2-2.32.10.tar.gz SDL2-2.32.10 \
    -DSDL_SHARED=OFF -DSDL_STATIC=ON -DSDL_TEST=OFF -DSDL2_DISABLE_SDL2MAIN=OFF \
    -DSDL_OPENGL=OFF -DSDL_OPENGLES=OFF -DSDL_VULKAN=OFF -DSDL_METAL=OFF \
    -DSDL_RENDER_METAL=OFF -DSDL_RENDER_D3D=OFF -DSDL_OFFSCREEN=OFF -DSDL_DUMMYVIDEO=ON
[ -f "$P/lib/libSDL2_mixer.a" ] || cmake_lib SDL2_mixer-2.8.1.tar.gz SDL2_mixer-2.8.1 \
    -DBUILD_SHARED_LIBS=OFF -DSDL2MIXER_SAMPLES=OFF -DSDL2MIXER_VENDORED=OFF \
    -DSDL2MIXER_VORBIS=STB -DSDL2MIXER_OPUS=OFF -DSDL2MIXER_FLAC=OFF \
    -DSDL2MIXER_MOD=OFF -DSDL2MIXER_MIDI=OFF -DSDL2MIXER_MP3=OFF \
    -DSDL2MIXER_WAVPACK=OFF -DSDL2MIXER_GME=OFF
[ -f "$P/lib/libphysfs.a" ] || cmake_lib physfs-3.2.0.tar.gz physfs-release-3.2.0 \
    -DPHYSFS_BUILD_SHARED=OFF -DPHYSFS_BUILD_STATIC=ON -DPHYSFS_BUILD_TEST=OFF \
    -DPHYSFS_BUILD_DOCS=OFF
# Windows: SDL's pkg-config file asks for a window program (-mwindows);
# FreeFall is a console program (SConstruct gives -mconsole).
if [ $OS = windows ]; then
    for pc in "$P"/lib/pkgconfig/sdl2.pc "$P"/lib/pkgconfig/SDL2_mixer.pc; do
        [ -f "$pc" ] && sed -i 's/ -mwindows//g' "$pc"
    done
fi

# pkg-config always asked for static flags, from our prefix only. On
# Windows SCons cannot run a shell script, so it gets pkgconf itself with
# --static (SConstruct splits the command) and the paths through the
# environment.
if [ $OS = windows ]; then
    PC=$(cygpath -m "$P/lib/pkgconfig")
    export PKG_CONFIG_PATH="$PC" PKG_CONFIG_LIBDIR="$PC"
    PKGCONFIG="$(cygpath -m "$(command -v pkgconf)") --static"
else
    cat > "$R/pkg-config" <<EOF
#!/bin/sh
PKG_CONFIG_PATH=$P/lib/pkgconfig PKG_CONFIG_LIBDIR=$P/lib/pkgconfig exec pkg-config --static "\$@"
EOF
    chmod +x "$R/pkg-config"
    PKGCONFIG=$R/pkg-config
fi

[ -f build/data/freefall.hog ] || python3 -m tools.pdc.build

if [ $OS = macos ]; then
    # PhysicsFS (IOKit, Foundation) and SDL (iconv) static want these, and
    # their pkg-config files do not say so
    LINKFLAGS="$ARCHFLAGS -L$P/lib -Wl,-framework,IOKit -Wl,-framework,Foundation -liconv"
    EXTRA="macos_add_frameworks=0"
    CPPFLAGS=
    EXE=
else
    LINKFLAGS="-L$P/lib -static"
    RC=$(command -v windres || command -v llvm-windres)
    EXTRA="RC=$RC windows_minidump=0"
    # clang's newer unused warnings stay warnings: CPPFLAGS come after the
    # -Werror=unused SConstruct adds (rbaudio.cpp, digiobj.cpp)
    CPPFLAGS="-Wno-error=unused-but-set-variable -Wno-error=unused-but-set-global"
    EXE=.exe
fi
# C files (term/) take CC and CFLAGS from the environment (SConstruct)
export CC CFLAGS="$ARCHFLAGS"
# The three engines, as in build.sh. The build folders have one-letter
# names: every object file is on the link command, and Windows stops at
# 8191 characters.
rm -rf build/release/lib && mkdir -p build/release/lib
engine() {    # name folder program options...
    name=$1 dir=build/$2 prog=$3; shift 3
    # shellcheck disable=SC2086
    PKG_CONFIG="$PKGCONFIG" ${SCONS:-scons} -j4 "$@" sdl2=1 opengl=0 term=1 sdlmixer=1 \
        sdlimage=0 screenshot=none use_tracker=0 lto=0 builddir="$dir" \
        PKG_CONFIG="$PKGCONFIG" CXX="$CXX" CXXFLAGS="-O2 -Wno-error $ARCHFLAGS" \
        CPPFLAGS="$CPPFLAGS" LINKFLAGS="$LINKFLAGS" register_install_target=0 $EXTRA ||
        { grep -n -E 'Undefined|undefined|ld: |error:|\"_' "$dir/config.log" | tail -40; exit 1; }
    src=$dir/$prog/$prog
    [ -f "$src" ] || src=$src.exe
    cp "$src" "build/release/lib/$name$EXE"
    strip "build/release/lib/$name$EXE" 2>/dev/null || llvm-strip "build/release/lib/$name$EXE"
}
engine reach r d2x-rebirth d1x=0 d2x=1
engine descent1 1 d1x-rebirth d1x=1 d2x=0 originals=1
engine descent2 2 d2x-rebirth d1x=0 d2x=1 originals=1

# The first screen. On Windows the workflow builds it beforehand, outside
# MSYS2 (the MSVC target, its C runtime linked in).
if [ $OS = macos ]; then
    [ "$ARCH" = arm64 ] && T=aarch64-apple-darwin || T=x86_64-apple-darwin
    env -u CFLAGS cargo build --release --locked --manifest-path launcher/Cargo.toml --target $T
    cp launcher/target/$T/release/freefall build/release/freefall
fi
