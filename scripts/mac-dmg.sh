#!/usr/bin/env bash
# Build and exercise the Mac download. Publication is a separate, explicit step.
set -euo pipefail

root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
cd "$root"
[[ $(uname -s) == Darwin ]] || { echo 'A Mac is required.' >&2; exit 1; }

# Rust panic locations can otherwise disclose the path of the checkout or registry.
export CARGO_ENCODED_RUSTFLAGS="--remap-path-prefix=$root=/src/openDive"$'\x1f'"--remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=/cargo"
OPENDIVE_BUNDLE_NOTICES=1 bash scripts/mac-check.sh

app="$root/dist/native/openDive.app"
version=$(plutil -extract CFBundleShortVersionString raw "$app/Contents/Info.plist")
arch=$(uname -m)
name="openDive-$version-mac-$arch.dmg"
outdir="$root/dist/release"
mkdir -p "$outdir"
stage=$(mktemp -d "$outdir/.dmg.XXXXXX")
mount="$stage/mounted"
mounted=0
cleanup() {
  if [[ $mounted == 1 ]]; then
    hdiutil detach "$mount" -quiet || { echo "Please eject $mount" >&2; return 1; }
  fi
  rm -rf "$stage"
}
trap cleanup EXIT

# Only the app and a shortcut to Applications appear in Finder.
mkdir "$stage/image" "$mount"
ditto --noextattr "$app" "$stage/image/openDive.app"
ln -s /Applications "$stage/image/Applications"
hdiutil create -quiet -volname "openDive" -fs HFS+ -format UDZO \
  -srcfolder "$stage/image" "$stage/$name"
hdiutil verify -quiet "$stage/$name"

# Test drag-to-install semantics. The copied app must work after ejection.
hdiutil attach -quiet -readonly -nobrowse -noautoopen -mountpoint "$mount" "$stage/$name"
mounted=1
test "$(readlink "$mount/Applications")" = /Applications
installed="$stage/installed/openDive.app"
ditto "$mount/openDive.app" "$installed"
hdiutil detach -quiet "$mount"
mounted=0

codesign --verify --deep --strict --verbose=2 "$installed"
binary="$installed/Contents/MacOS/openDive"
lipo "$binary" -verify_arch "$arch"
cmp "$binary" "$app/Contents/MacOS/openDive"
for file in LICENSE THIRD_PARTY.md ThirdPartyNotices.txt; do
  test -s "$installed/Contents/Resources/$file"
  cmp "$installed/Contents/Resources/$file" "$app/Contents/Resources/$file"
done
if LC_ALL=C grep -aFq -e "$root/" -e "$HOME/" "$binary"; then
  echo "Found a local build path in the app executable." >&2
  exit 1
fi

(
  mkdir "$stage/smoke-home"
  cd "$stage/smoke-home"
  env -i PATH=/usr/bin:/bin:/usr/sbin:/sbin HOME="$PWD" CFFIXED_USER_HOME="$PWD" TMPDIR="$PWD/" "$binary" --smoke
  cd ..
  shasum -a 256 "$name" > "$name.sha256"
  shasum -a 256 -c "$name.sha256"
)
mv "$stage/$name" "$stage/$name.sha256" "$outdir/"
echo "Verified $outdir/$name and $name.sha256"
