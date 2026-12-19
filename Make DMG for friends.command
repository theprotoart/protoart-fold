#!/bin/bash
# 📦 Double-click: builds ProtoArt Fold and makes its DMG installer in dist/ (log in dmg.log).
cd "$(dirname "$0")"
bash packaging/make_dmg.sh 2>&1 | tee dmg.log
echo; read -n 1 -s -r -p "Press any key to close."
