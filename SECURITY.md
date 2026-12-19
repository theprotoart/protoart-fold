# Security policy

## Reporting a vulnerability

Please report security problems privately, not in a public issue:
use **GitHub → Security → Report a vulnerability** (private advisory) on this repository.

Include what you found, how to reproduce it, and the version (Settings → Updates shows it).
You should get a reply within a week. Please give us a reasonable time to fix it before disclosing it publicly.

## Supported versions

Only the latest release gets security fixes. Settings → Updates → Check now installs it.

## How the app is built to be safe

- Everything runs on your Mac: no account, no telemetry, no analytics, no crash reporting.
- It goes online only to check GitHub for a new version, when you ask or once a day if you said yes on first launch.
- **Updates are verified twice before they're installed:** the DMG must match the SHA-256 checksum published with
  the release, and its ed25519 signature must match the public key built into the app (`src-tauri/update_key.pub`).
  A release someone else uploaded (with a stolen password, say) is refused. The private key never leaves the
  maintainer's Mac and is not in this repository.
- Downloads only come from `github.com` addresses; anything else is refused.
- The window runs with a strict Content Security Policy (no remote scripts) and only the Tauri permissions it needs
  (`src-tauri/capabilities/default.json`).
- Icons are applied with macOS's own `NSWorkspace.setIcon`, the same call Finder uses. Nothing runs with admin rights.
- Builds strip this Mac's home-folder path out of the app (`--remap-path-prefix`), and each release is checked for
  keys, tokens and personal information before it's published (`Publish ProtoArt Fold.command`).
