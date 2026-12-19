# Releasing ProtoArt Fold

Same flow as Protoart Studio: releases are built on your Mac and published as GitHub Releases, and the app updates
itself from them. The repository holds source code only: **never commit the `.app`, the `.dmg`, or any key.**

## Once

1. Create the GitHub repository and put its name in `src-tauri/src/updater.rs` (`UPDATE_REPO`, now
   `theprotoart/protoart-fold`).
2. Double-click **`packaging/Make signing key.command`**. It makes `~/.protoart-fold-release/update-signing-key.pem`
   (private, back it up, never upload it) and writes the public half to `src-tauri/update_key.pub`, which is built
   into the app. From then on the app only installs updates signed with your key.

## Each release

1. Raise `"version"` in `src-tauri/tauri.conf.json` and `src-tauri/Cargo.toml`, add a section to `CHANGELOG.md`, and write
   `packaging/release-notes-<version>.md`.
2. Double-click **`Publish ProtoArt Fold.command`**. It:
   - makes the signing key the first time (back up `~/.protoart-fold-release`), rebuilds and signs the DMG;
   - **checks for leaks** and stops if anything's found: key or credential files, your home-folder path, your Mac's
     name or email addresses in the files, gitleaks on the files and on the whole git history, home paths inside the
     app, and unexpected files inside the DMG;
   - shows what will become public and waits for you to type `publish`;
   - pushes the source to `theprotoart/protoart-fold` (commits use GitHub's private no-reply address), creates the
     release with the DMG, `.sha256` and `.sig`, and uploads them with the README to `brushpenbob/protoart-fold`.

All three files must be on the release: the app refuses an update without its `.sha256`, and without a `.sig` that
matches the key built into it. The tag must be a higher version than the one installed.

## What people see

Settings (⚙) → Updates → **Check now** (or the once-a-day check, if they said yes on first launch) → **Download**
(progress bar, checksum and signature checked) → **Install and restart**. ProtoArt Fold copies the new version next to
itself, quits, swaps them, and opens again. If it can't write to Applications, it opens the DMG instead.

## Signing and notarisation (optional, later)

With an Apple Developer account the app can be signed with a Developer ID and notarised, so macOS opens it without
the Open Anyway step: set `bundle.macOS.signingIdentity` in `tauri.conf.json` to your Developer ID and export
`APPLE_ID`, `APPLE_PASSWORD` (app-specific) and `APPLE_TEAM_ID` before running `Make DMG for friends.command`; Tauri notarises
during the build. Keep those in the Keychain, never in the repository.
