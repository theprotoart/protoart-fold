#!/bin/bash
# Makes ProtoArt Fold's .dmg installer (same recipe as Protoart Studio's):
#   1. builds a fresh app with Tauri (signed ad hoc)
#   2. packs it with an Applications shortcut, a "Read me first" note and the drag-to-install window
#   3. writes the checksum, and signs the DMG for in-app updates when the signing key is on this Mac
# Result: dist/ProtoArt-Fold-<version>.dmg (+ .sha256, + .sig)
#
# Run it with "Make DMG for friends.command" (double-click) or:  bash packaging/make_dmg.sh   [--pack-only]
set -euo pipefail

cd "$(dirname "$0")/.."
ROOT="$PWD"
APP_NAME="ProtoArt Fold"
VERSION="$(sed -n 's/.*"version": *"\([^"]*\)".*/\1/p' "$ROOT/src-tauri/tauri.conf.json" | head -1)"
BUILT="$ROOT/src-tauri/target/release/bundle/macos/$APP_NAME.app"
mkdir -p "$ROOT/dist"
APP="$ROOT/dist/$APP_NAME.app"
DMG="$ROOT/dist/ProtoArt-Fold-${VERSION}.dmg"

step() { printf '\n\033[1m== %s\033[0m\n' "$*"; }
fail() { printf '\n\033[31mStopped: %s\033[0m\n' "$*"; exit 1; }

[ "$(uname)" = "Darwin" ] || fail "this has to run on a Mac."

if [ "${1:-}" = "--pack-only" ] && [ -d "$APP" ]; then
  step "Using the app already built in dist/ (--pack-only)"
else
  step "Building ProtoArt Fold $VERSION"
  # Same tools as Protoart Press RS: Homebrew's Rust first (the one Little Snitch lets through), and the
  # Tauri build tool from npm. The first build downloads and compiles the Rust libraries (5–15 minutes).
  export PATH="/opt/homebrew/bin:/usr/local/bin:$HOME/.cargo/bin:/usr/bin:/bin:/usr/sbin:/sbin"
  cargo --version || fail "Rust (cargo) isn't available."
  rustc --version
  xcrun --version >/dev/null 2>&1 || fail "Apple's command line tools are missing (run: xcode-select --install)."
  if [ ! -x "$ROOT/node_modules/.bin/tauri" ]; then
    echo "Installing the Tauri build tool with npm (once)…"
    (cd "$ROOT" && npm install --no-audit --no-fund) || fail "npm couldn't install the Tauri tools."
  fi
  if [ ! -f "$ROOT/src-tauri/icons/icon.icns" ] || [ "$ROOT/src-tauri/icons/icon.png" -nt "$ROOT/src-tauri/icons/icon.icns" ]; then   # macOS wants an .icns; made from icons/icon.png
    (cd "$ROOT" && node_modules/.bin/tauri icon src-tauri/icons/icon.png >/dev/null) || fail "couldn't make the app icon."
  fi
  export RUSTFLAGS="--remap-path-prefix=$HOME=/build"   # keeps your home folder's path out of the app
  (cd "$ROOT/src-tauri" && "$ROOT/node_modules/.bin/tauri" build --bundles app 2>&1 | grep -vE '^\s+(Compiling|Downloaded|Downloading) '; exit "${PIPESTATUS[0]}") ||
    fail "the build failed, see the errors above."
  [ -d "$BUILT" ] || fail "the build didn't produce $BUILT."
  rm -rf "$APP"
  ditto "$BUILT" "$APP"
fi
codesign --verify --deep "$APP" >/dev/null 2>&1 && echo "Signature OK." ||
  echo "Note: the signature couldn't be verified (the app may show a 'damaged' message on other Macs)."

step "Packing the DMG"
for v in "/Volumes/$APP_NAME" "/Volumes/$APP_NAME "*; do [ -d "$v" ] && hdiutil detach "$v" -force >/dev/null 2>&1 || true; done
WORK="$(mktemp -d)"
MOUNT=""
cleanup() {
  [ -n "$MOUNT" ] && [ -d "$MOUNT" ] && { hdiutil detach "$MOUNT" >/dev/null 2>&1 || hdiutil detach "$MOUNT" -force >/dev/null 2>&1; }
  rm -rf "$WORK"
}
trap cleanup EXIT  # always remove the temporary copy and disk image, also when something fails
STAGE="$WORK/$APP_NAME"
mkdir -p "$STAGE"
ditto "$APP" "$STAGE/$APP_NAME.app"
ln -s /Applications "$STAGE/Applications"
cat > "$STAGE/Read me first.txt" <<TXT
ProtoArt Fold ${VERSION}
====================

CHECK THE DOWNLOAD (recommended)
Each release lists a SHA-256 checksum. In Terminal, run
    shasum -a 256 ~/Downloads/ProtoArt-Fold-${VERSION}.dmg
and compare the long code it prints with the one on the release page. They must match exactly.

INSTALL
1. Drag "ProtoArt Fold" onto the Applications folder in this window.
2. Open Applications and double-click ProtoArt Fold.

THE FIRST TIME, macOS WILL WARN YOU
This version isn't signed with an Apple developer certificate yet, so macOS can't check it.
  * macOS 15 (Sequoia) or newer: click Done, then open System Settings > Privacy & Security,
    scroll down and click "Open Anyway" next to ProtoArt Fold, then confirm.
  * Older macOS: right-click (or Control-click) the app, choose Open, then Open again.
You only need to do this once.

UPDATES
Settings (the gear) > Updates > Check now. ProtoArt Fold downloads the new version, checks it, and
restarts into it. It only goes online when you ask, or once a day if you said yes to that.

CHANGING APP ICONS
Apple's own apps can't be changed. App Store apps need System Settings > Privacy & Security >
App Management turned on for ProtoArt Fold. An app's custom icon resets when that app updates.

PRIVATE BY DESIGN
Everything happens on your Mac: no account, no tracking. Your images and settings are kept in
~/Library/Application Support/com.protoart.fold.

COMMON PROBLEMS
  * "is damaged and can't be opened": the download was changed or broken on the way. Delete it,
    download it again from the official release page, and check the checksum.
  * An icon didn't change in the Dock: Settings > "refresh Dock" (the Dock keeps old icons).
TXT

# The window people see when they open the DMG: the app on the left, an arrow, Applications on the right.
BG_OK=0
mkdir -p "$STAGE/.background"
if tiffutil -cathidpicheck "$ROOT/packaging/dmg/bg.png" "$ROOT/packaging/dmg/bg@2x.png" -out "$STAGE/.background/bg.tiff" >/dev/null 2>&1; then
  BG_OK=1
fi

rm -f "$DMG" "$DMG.sha256" "$DMG.sig"
RW="$WORK/rw.dmg"
hdiutil create -volname "$APP_NAME" -srcfolder "$STAGE" -fs HFS+ -format UDRW -ov "$RW" >/dev/null ||
  fail "hdiutil couldn't create the disk image ($(df -h "$ROOT" | awk 'NR==2 {print $4}') free)."
rm -rf "$STAGE"
echo "Laying out the install window…"
MOUNT="$(hdiutil attach -readwrite -noverify -noautoopen "$RW" | awk -F'\t' '/\/Volumes\// {print $NF}' | tail -1)"
[ -n "$MOUNT" ] && [ -d "$MOUNT" ] || fail "couldn't open the new disk image to lay out its window."
DISK="$(basename "$MOUNT")"
BGLINE=""
[ "$BG_OK" = 1 ] && BGLINE='set background picture of opts to file ".background:bg.tiff"'
STYLED=0
# (the first time, macOS asks whether Terminal may control Finder: allow it, so the window is laid out)
if osascript <<OSA >/dev/null 2>&1
tell application "Finder"
  tell disk "$DISK"
    open
    set current view of container window to icon view
    set toolbar visible of container window to false
    set statusbar visible of container window to false
    set bounds of container window to {200, 120, 860, 608}
    set opts to the icon view options of container window
    set arrangement of opts to not arranged
    set icon size of opts to 96
    set text size of opts to 13
    $BGLINE
    set position of item "$APP_NAME.app" of container window to {170, 160}
    set position of item "Applications" of container window to {490, 160}
    set position of item "Read me first.txt" of container window to {330, 335}
    update without registering applications
    delay 1
    close
  end tell
end tell
OSA
then STYLED=1; fi
[ -d "$MOUNT/.fseventsd" ] && rm -rf "$MOUNT/.fseventsd" || true
sync
hdiutil detach "$MOUNT" >/dev/null 2>&1 || hdiutil detach "$MOUNT" -force >/dev/null 2>&1 || true
MOUNT=""
[ "$STYLED" = 1 ] && echo "Install window ready: app → arrow → Applications." ||
  echo "Note: couldn't lay out the window (Finder automation not allowed?); the DMG still has the Applications shortcut."

echo "Compressing…"
hdiutil convert "$RW" -format ULFO -o "$DMG" >/dev/null 2>&1 ||
  hdiutil convert "$RW" -format UDZO -imagekey zlib-level=9 -o "$DMG" >/dev/null ||
  fail "hdiutil couldn't compress the DMG."
hdiutil verify "$DMG" >/dev/null 2>&1 && echo "DMG checked OK."
(cd "$(dirname "$DMG")" && shasum -a 256 "$(basename "$DMG")" > "$(basename "$DMG").sha256")
echo "SHA-256: $(cut -d' ' -f1 "$DMG.sha256")"

# 🔏 the signature the app checks before it installs an update (packaging/release_key.js)
if [ -f "$HOME/.protoart-fold-release/update-signing-key.pem" ]; then
  node "$ROOT/packaging/release_key.js" sign "$DMG" || fail "couldn't sign the DMG (see above)."
elif [ -s "$ROOT/src-tauri/update_key.pub" ]; then
  fail "the app checks updates against a signing key, but the key isn't on this Mac (~/.protoart-fold-release). Restore it from your backup, then make the DMG again."
else
  echo "Note: not signed for updates (no signing key yet). Double-click 'Make signing key.command' in packaging once."
fi

printf '\n\033[32mReady: %s (%s)\033[0m\n' "$DMG" "$(du -h "$DMG" | cut -f1)"
echo "Double-click it to check the install window. To publish an update, see RELEASING.md."
open -R "$DMG"
