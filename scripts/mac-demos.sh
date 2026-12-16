#!/usr/bin/env bash
# Record only the packaged window with local test data. Requires macOS 14.4+.
set -euo pipefail
cd "$(dirname "$0")/.."
app="$PWD/dist/native/openDive.app/Contents/MacOS/openDive"
[[ -x "$app" ]] || { echo "Run bash scripts/mac-build.sh first." >&2; exit 1; }
command -v ffmpeg >/dev/null || { echo "Install FFmpeg to encode the documentation GIFs." >&2; exit 1; }
out="$PWD/dist/demos"
mkdir -p "$out"
run=$(mktemp -d "$out/recording.XXXXXX")
record() {
  name=$1
  shift
  dir="$run/$name"
  mkdir -p "$dir/home"
  env -i HOME="$dir/home" CFFIXED_USER_HOME="$dir/home" PATH=/usr/bin:/bin:/usr/sbin:/sbin \
    OPENDIVE_DEMO_DIR="$dir" "$app" --smoke "$@"
  ffmpeg -hide_banner -v error -f concat -safe 1 -i "$dir/clip.ffconcat" \
    -filter_complex 'scale=1040:-1:flags=lanczos,setsar=1,split[a][b];[a]palettegen=stats_mode=diff[p];[b][p]paletteuse=dither=bayer:bayer_scale=4:diff_mode=rectangle' \
    -fps_mode vfr -loop 0 "$dir/$name.gif"
  cp "$dir/$name.gif" "$out/"
}
record commands --dark
record models --light
echo "Preview dist/demos/commands.gif and dist/demos/models.gif before copying them to docs/native/."
