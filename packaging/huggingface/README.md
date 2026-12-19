---
license: apache-2.0
tags:
- macos
- apple-silicon
- app
- icons
---

# ProtoArt Fold

**Same folders, new style.** Give your Mac's folders and apps custom artwork in a few clicks. Everything stays on
your Mac: no account, no cloud, no tracking.

This repository holds the **Mac installer** (`.dmg`), its checksum and its signature (the app checks updates against
its own key). It is not a model. The source code and release notes are on GitHub:

- **Download and release notes:** https://github.com/theprotoart/protoart-fold/releases/latest
- **Source code:** https://github.com/theprotoart/protoart-fold

![ProtoArt Fold](https://raw.githubusercontent.com/theprotoart/protoart-fold/main/docs/screenshots/main.png)

## What it does

- **Folders:** drag folders in (or add every folder on your Desktop), pick artwork, press **apply fold**. Restore the
  original icon any time.
- **✥ Adjust picture:** zoom and drag to choose which part of a picture shows, or show the whole picture with a
  soft blurred fill (great for logos).
- **Apps:** restyle app icons too, from a searchable list of your Applications.
- **Artwork:** 16 built-in designs (sunsets, polka dots, stripes, waves, retro rings, gradients), or drop in any photo
  (JPG, PNG, WebP, HEIC…).
- Undo, apply to all, favourites, keyboard shortcuts, light and dark mode, in-app updates.

## Requirements

- Apple Silicon Mac (M1 or newer), macOS 11 Big Sur or newer
- About 10 MB

## Install

1. Download `ProtoArt-Fold-{{VERSION}}.dmg` (and, optionally, `ProtoArt-Fold-{{VERSION}}.dmg.sha256`).
2. Optional check: in Terminal run `shasum -a 256 ~/Downloads/ProtoArt-Fold-{{VERSION}}.dmg`. It must print
   `{{SHA256}}`.
3. Open the DMG and drag **ProtoArt Fold** onto **Applications**.
4. First launch: the app isn't notarised by Apple, so macOS blocks it the first time. Open **System Settings →
   Privacy & Security → Open Anyway** (macOS 15+), or right-click the app → **Open** (older macOS).

## Support ProtoArt

ProtoArt Fold is free. If it made your Mac a little nicer, you can buy me a coffee. Thank you ♥

| [☕ Buy me a coffee](https://www.buymeacoffee.com/theprotoarb) | [PayPal](https://www.paypal.com/qrcodes/p2pqrc/UUTNQRKN2MEU8) |
| :---: | :---: |
| <img src="https://raw.githubusercontent.com/theprotoart/protoart-fold/main/docs/support/buy-me-a-coffee.png" width="180" alt="Buy Me a Coffee QR code"> | <img src="https://raw.githubusercontent.com/theprotoart/protoart-fold/main/docs/support/paypal.png" width="180" alt="PayPal QR code"> |

## Licence

Open source under the Apache License 2.0. Bundled libraries and their licences are listed in
[THIRD_PARTY_NOTICES.md](https://github.com/theprotoart/protoart-fold/blob/main/THIRD_PARTY_NOTICES.md).
