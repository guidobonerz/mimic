#!/usr/bin/env bash
# Build the recorder library of `mimic-record` (mimicrec.dll / libmimicrec.so)
# from crates/mimic-record/shim/mimicrec.c and a static FFmpeg build with
# libx264 (as the go64u project builds it: ffmpeg_static/prefix with
# include/ and lib/).
#
#   tools/build-mimicrec.sh [FFMPEG_PREFIX] [OUT_DIR]
#
# FFMPEG_PREFIX defaults to ../go64u/ffmpeg_static/prefix, OUT_DIR to
# target/release (next to the programs, where mimic-record looks first).
# On Windows the compiler is MinGW's gcc ($CC, else gcc on the PATH); the
# library carries its own runtime, so the MSVC-built programs can load it.
#
# The result contains FFmpeg and x264 (GPL): do not commit it.
set -euo pipefail
here="$(cd "$(dirname "$0")/.." && pwd)"
prefix="${1:-$here/../go64u/ffmpeg_static/prefix}"
out="${2:-$here/target/release}"
cc="${CC:-gcc}"
src="$here/crates/mimic-record/shim/mimicrec.c"

[ -f "$prefix/lib/libavcodec.a" ] || { echo "no FFmpeg build in $prefix" >&2; exit 1; }
mkdir -p "$out"

libs="-lavformat -lavcodec -lswscale -lswresample -lavutil -lx264"
case "$(uname -s)" in
  MINGW*|MSYS*|CYGWIN*)
    target="$out/mimicrec.dll"
    sys="-lva_win32 -lva -lz -lbz2 -llzma -liconv -lncrypt -lcrypt32 -lbcrypt -lws2_32 -lsecur32 -lole32 -luser32 -lstrmiids -luuid -lm -static -static-libgcc"
    ;;
  Darwin)
    target="$out/libmimicrec.dylib"
    sys="-lm -lpthread -framework CoreFoundation -framework VideoToolbox -framework CoreMedia -framework CoreVideo -framework Security"
    ;;
  *)
    target="$out/libmimicrec.so"
    sys="-lm -lpthread -ldl -Wl,-Bsymbolic"
    ;;
esac

# shellcheck disable=SC2086
"$cc" -O2 -Wall -shared -fPIC -s -Wl,--gc-sections -o "$target" "$src" -I"$prefix/include" -L"$prefix/lib" $libs $sys
echo "$target"
