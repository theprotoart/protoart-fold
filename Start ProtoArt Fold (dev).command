#!/bin/bash
# ▶️ Double-click: runs ProtoArt Fold straight from the source, reloading the interface when you edit ui/.
cd "$(dirname "$0")"
export PATH="/opt/homebrew/bin:/usr/local/bin:$HOME/.cargo/bin:/usr/bin:/bin:/usr/sbin:/sbin"
[ -x node_modules/.bin/tauri ] || npm install --no-audit --no-fund
[ -f src-tauri/icons/icon.icns ] || node_modules/.bin/tauri icon src-tauri/icons/icon.png
cd src-tauri && ../node_modules/.bin/tauri dev
