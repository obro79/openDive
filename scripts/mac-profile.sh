#!/usr/bin/env bash
# Profile the existing macOS package. Smoke elapsed includes the entire UI test.
set -euo pipefail
export LC_ALL=C

cd "$(dirname "${BASH_SOURCE[0]}")/../dist/native"
app=openDive.app
binary="$PWD/$app/Contents/MacOS/openDive"
version=$(plutil -extract CFBundleShortVersionString raw "$app/Contents/Info.plist")
arch=$(uname -m)
archive="openDive-$version-mac-$arch.zip"
if [[ ! -x "$binary" || ! -f "$archive" ]]; then
  echo "Missing packaged executable or $archive. Run scripts/mac-build.sh first." >&2
  exit 1
fi

bundle_bytes=$(find "$app" -type f -exec stat -f %z {} + | awk '{ total += $1 } END { print total }')
printf 'openDive %s %s  bundle_bytes=%s  zip_bytes=%s\n' \
  "$version" "$arch" "$bundle_bytes" "$(stat -f %z "$archive")"

# Keep smoke screenshots and provider environment variables out of the sample.
for run in 1 2 3; do
  if ! report=$(env -i HOME="$HOME" PATH=/usr/bin:/bin:/usr/sbin:/sbin LC_ALL=C \
    /usr/bin/time -l "$binary" --smoke 2>&1); then
    echo "Smoke run $run failed. Check --smoke and /usr/bin/time -l in a graphical Mac session." >&2
    exit 1
  fi
  printf '%s\n' "$report" | awk -v run="$run" '
    /^first_frame_ms=[0-9]+([.][0-9]+)?$/ { split($0, parts, "="); frame = parts[2] }
    $2 == "real" && $4 == "user" && $6 == "sys" { elapsed = $1 }
    /maximum resident set size$/ { rss = $1 }
    END {
      if (frame == "" || elapsed == "" || rss == "") {
        print "Missing first frame, elapsed time or RSS on run " run > "/dev/stderr"
        exit 1
      }
      print frame, elapsed, rss
    }'
done | awk '
  {
    printf "run=%d  first_frame_ms=%s  smoke_elapsed_s=%s  peak_rss_mib=%.2f\n", NR, $1, $2, $3/1048576
    frames += $1
    seconds += $2
    if ($3 > peak) peak = $3
  }
  END {
    if (NR != 3) exit 1
    printf "runs=%d  mean_first_frame_ms=%.1f  mean_smoke_elapsed_s=%.3f  max_peak_rss_mib=%.2f\n", NR, frames/NR, seconds/NR, peak/1048576
  }'
