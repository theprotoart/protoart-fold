# ProtoArt Fold

**Same folders, new style.** Give your Mac's folders and apps custom artwork in a few clicks.
Free and open source. Everything stays on your Mac: no account, no cloud, no tracking.

**[Download for Mac](https://github.com/theprotoart/protoart-fold/releases/latest)** · Apple Silicon, macOS 11 or newer · [♥ Support ProtoArt](#support-protoart)

![ProtoArt Fold: pick a folder, pick artwork, apply](docs/screenshots/main.png)

| Apps too | Dark mode |
| --- | --- |
| ![Restyling app icons](docs/screenshots/apps.png) | ![Dark mode](docs/screenshots/dark.png) |

## What it does

- **Folders:** drag folders in (or add every folder on your Desktop), pick artwork, press **apply fold**.
  **Restore original icon** puts the Mac's own back.
- **✥ Adjust picture:** zoom and drag to choose which part of a picture shows, or show the whole picture with a
  soft blurred fill (great for logos).
- **Apps:** restyle app icons too, from a searchable list of your Applications.
- **Artwork:** 16 built-in designs (sunsets, polka dots, stripes, waves, retro rings, gradients), or drop in any photo
  (JPG, PNG, WebP, HEIC…).
- Undo (⌘Z), apply to all, favourites, keyboard shortcuts (←/→ artwork · ↑/↓ target · Return apply), light and dark mode.
- **In-app updates:** Settings (⚙) → Updates, checked against the release's checksum and signature.

## Install

1. Download `ProtoArt-Fold-<version>.dmg` from [Releases](https://github.com/theprotoart/protoart-fold/releases/latest).
2. Optional check: `shasum -a 256 ~/Downloads/ProtoArt-Fold-<version>.dmg` must print the code in the `.sha256` file.
3. Open the DMG and drag **ProtoArt Fold** onto **Applications**.

   ![The install window](docs/screenshots/install.png)
4. First launch: the app isn't notarised by Apple yet, so open **System Settings → Privacy & Security → Open Anyway**
   (macOS 15+), or right-click the app → **Open** (older macOS).

## Good to know

- **App icons** reset when that app updates itself. Apple's built-in apps can't be changed. App Store apps need
  *App Management* turned on for ProtoArt Fold in System Settings → Privacy & Security.
- The **Dock** keeps old icons until it restarts: use **refresh Dock** in Apps mode.
- Privacy: see [PRIVACY.md](PRIVACY.md). Security and reporting a problem: [SECURITY.md](SECURITY.md).

## Build it yourself

Needs Rust (Homebrew's or rustup's), Node.js and Apple's command line tools (`xcode-select --install`).

- **`Start ProtoArt Fold (dev).command`**: runs it from the source, reloading the interface as you edit `ui/`.
- **`Make DMG for friends.command`**: builds the app and the drag-to-install DMG in `dist/`.
- **`Publish ProtoArt Fold.command`**: the maintainer's release button (see [RELEASING.md](RELEASING.md)).

| | |
|---|---|
| `src-tauri/src/icon.rs` | draws the folder and app-icon shapes with your artwork |
| `src-tauri/src/macos.rs` | applies icons with `NSWorkspace.setIcon` (what Finder uses) |
| `src-tauri/src/updater.rs` | in-app updates |
| `src-tauri/src/main.rs` | library, favourites, saved targets, commands |
| `ui/` | the interface (`ui/theme.css` holds every colour and font) |
| `packaging/` | DMG builder, install-window art, app icon, update signing |

## Support ProtoArt

ProtoArt Fold is free. If it made your Mac a little nicer, you can buy me a coffee. Thank you ♥

| [☕ Buy me a coffee](https://www.buymeacoffee.com/theprotoarb) | [PayPal](https://www.paypal.com/qrcodes/p2pqrc/UUTNQRKN2MEU8) |
| :---: | :---: |
| <img src="docs/support/buy-me-a-coffee.png" width="180" alt="Buy Me a Coffee QR code"> | <img src="docs/support/paypal.png" width="180" alt="PayPal QR code"> |

## Licence

Apache License 2.0. Bundled libraries and their licences: [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
