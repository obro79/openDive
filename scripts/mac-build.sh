#!/usr/bin/env bash
# Build a local, ad-hoc-signed-by-default macOS app bundle. This script never
# publishes a release and deliberately does not search the keychain.
set -euo pipefail

root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
cd "$root"

case "$(uname -s)" in
  Darwin) ;;
  *) echo "mac-build.sh must run on macOS." >&2; exit 1 ;;
esac

for tool in cargo sips iconutil codesign plutil ditto shasum lipo otool; do
  command -v "$tool" >/dev/null || { echo "Missing required tool: $tool" >&2; exit 1; }
done

version=$(sed -n 's/^version = "\([0-9][0-9A-Za-z.+-]*\)"$/\1/p' Cargo.toml | head -n 1)
if [[ -z "$version" ]]; then
  echo "Could not read a release version from Cargo.toml." >&2
  exit 1
fi

export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-4}"
arch=$(uname -m)
if [[ "$(sysctl -in sysctl.proc_translated)" == 1 ]]; then
  echo "Run from a native arm64 shell instead of Rosetta." >&2
  exit 1
fi
case "$arch" in
  arm64|x86_64) ;;
  *) echo "Unsupported macOS architecture: $arch" >&2; exit 1 ;;
esac

outdir="$root/dist/native"
archive="openDive-$version-mac-$arch.zip"
mkdir -p "$outdir"
stage=$(mktemp -d "$outdir/.opendive-stage.XXXXXX")
artifacts=(openDive.app "$archive" SHA256SUMS)
installing=0
cleanup() {
  if [[ "$installing" == 1 ]]; then
    # If a restore fails, leave the entire staging area available for recovery.
    echo "Restoring previous artifacts from $stage" >&2
    for item in "${artifacts[@]}"; do
      if [[ ! -e "$stage/$item" && -e "$outdir/$item" ]]; then
        mv "$outdir/$item" "$stage/$item" || return 1
      fi
      if [[ -e "$stage/previous/$item" || -L "$stage/previous/$item" ]]; then
        mv "$stage/previous/$item" "$outdir/$item" || return 1
      fi
    done
  fi
  rm -rf "$stage"
}
trap cleanup EXIT
bundle="$stage/openDive.app"
mkdir -p "$bundle/Contents/MacOS" "$bundle/Contents/Resources"

cargo build --release --locked --bin opendive
install -m 755 "${CARGO_TARGET_DIR:-target}/release/opendive" "$bundle/Contents/MacOS/openDive"
sed "s/@VERSION@/$version/g" native/Info.plist > "$bundle/Contents/Info.plist"
cp LICENSE THIRD_PARTY.md "$bundle/Contents/Resources/"
if [[ "${OPENDIVE_BUNDLE_NOTICES:-0}" == 1 ]]; then
  bash scripts/mac-notices.sh "$bundle/Contents/Resources/ThirdPartyNotices.txt"
fi

iconset="$stage/openDive.iconset"
mkdir -p "$iconset"
for spec in 16:icon_16x16 32:icon_16x16@2x 32:icon_32x32 64:icon_32x32@2x 128:icon_128x128 256:icon_128x128@2x 256:icon_256x256 512:icon_256x256@2x 512:icon_512x512 1024:icon_512x512@2x; do
  pixels=${spec%%:*}
  name=${spec#*:}
  sips --resampleHeightWidth "$pixels" "$pixels" assets/icon.png --out "$iconset/$name.png" >/dev/null
done
iconutil -c icns "$iconset" -o "$bundle/Contents/Resources/openDive.icns"

if [[ -n "${OPENDIVE_SIGN_IDENTITY:-}" ]]; then
  entitlement="$stage/openDive.entitlements"
  cat > "$entitlement" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>com.apple.security.device.audio-input</key><true/>
</dict></plist>
PLIST
  codesign --force --sign "$OPENDIVE_SIGN_IDENTITY" --options runtime --timestamp --entitlements "$entitlement" "$bundle"
else
  codesign --force --sign - --timestamp=none "$bundle"
fi

codesign --verify --deep --strict --verbose=2 "$bundle"
test -x "$bundle/Contents/MacOS/openDive"
test "$(plutil -extract CFBundleExecutable raw "$bundle/Contents/Info.plist")" = openDive
test "$(plutil -extract CFBundleShortVersionString raw "$bundle/Contents/Info.plist")" = "$version"

(
  cd "$stage"
  ditto -c -k --keepParent openDive.app "$archive"
  shasum -a 256 "$archive" > SHA256SUMS
  shasum -a 256 -c SHA256SUMS
  ditto -x -k "$archive" unpacked
  app="$stage/unpacked/openDive.app"
  binary="$app/Contents/MacOS/openDive"
  codesign --verify --deep --strict --verbose=2 "$app"
  test -x "$binary"
  lipo "$binary" -verify_arch "$arch"
  links=$(otool -L "$binary")
  payload=$(find "$app/Contents" -print)
  if grep -Eiq '/(WebKit[^/]*[.]framework|Electron[^/]*|node(_modules)?|libnode[^/]*[.]dylib)(/|$| )|[.](asar|html?|css|[cm]?js)$' <<< "$links
$payload"; then
    echo "Unexpected browser or Node dependency in package." >&2
    exit 1
  fi

  if [[ "${1:-}" == --smoke ]]; then
    mkdir smoke-home
    cd smoke-home
    env -i PATH=/usr/bin:/bin:/usr/sbin:/sbin HOME="$PWD" CFFIXED_USER_HOME="$PWD" TMPDIR="$PWD/" "$binary" --smoke
  fi
)

# Only replace existing artifacts once the archive itself passes all checks.
mkdir "$stage/previous"
installing=1
for item in "${artifacts[@]}"; do
  if [[ -e "$outdir/$item" || -L "$outdir/$item" ]]; then
    mv "$outdir/$item" "$stage/previous/$item"
  fi
  mv "$stage/$item" "$outdir/$item"
done
installing=0

echo "Built $outdir/$archive"
