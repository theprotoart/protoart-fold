#!/bin/bash
# 🔏 Double-click once: makes ProtoArt Fold's update signing key (see packaging/release_key.js).
cd "$(dirname "$0")/.."
node packaging/release_key.js new
echo
echo "Back up the folder .protoart-fold-release in your home folder (a USB stick or a password manager)."
echo "Never share or upload it. The DMG maker signs each new DMG with it by itself."
echo; read -n 1 -s -r -p "Press any key to close."
