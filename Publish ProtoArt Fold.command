#!/bin/bash
# 🚀 Double-click to publish ProtoArt Fold:
#   1. makes the update signing key (once), rebuilds and signs the DMG
#   2. safety checks: no keys, tokens or personal information in the code, the app or the DMG (stops if anything's found)
#   3. asks you to confirm, then pushes the source to github.com/theprotoart/protoart-fold with a Release
#      (DMG + checksum + signature), and uploads the installer to huggingface.co/brushpenbob/protoart-fold
# Everything it prints is also saved in publish-log.txt. Safe to run again: it skips what's already done.
cd "$(dirname "$0")"
ROOT="$(pwd)"
exec > >(tee "$ROOT/publish-log.txt") 2>&1
export PATH="/opt/homebrew/bin:/usr/local/bin:$HOME/.cargo/bin:/usr/bin:/bin:/usr/sbin:/sbin"

GH_REPO="theprotoart/protoart-fold"
HF_REPO="brushpenbob/protoart-fold"
KEY="$HOME/.protoart-fold-release/update-signing-key.pem"
PUB="$ROOT/src-tauri/update_key.pub"
VERSION="$(sed -n 's/.*"version": *"\([^"]*\)".*/\1/p' "$ROOT/src-tauri/tauri.conf.json" | head -1)"
DMG="$ROOT/dist/ProtoArt-Fold-${VERSION}.dmg"
APP="$ROOT/dist/ProtoArt Fold.app"
NOTES="$ROOT/packaging/release-notes-${VERSION}.md"

step() { printf '\n\033[1m== %s\033[0m\n' "$*"; }
ok()   { printf '   \033[32m✓\033[0m %s\n' "$*"; }
fail() { printf '\n\033[31mSTOPPED: %s\033[0m\nNothing after this point was published.\n' "$*"; read -r -p "Press Return to close this window." _; exit 1; }

echo "Publishing ProtoArt Fold $VERSION"
[ -f "$NOTES" ] || fail "no release notes for $VERSION yet: write packaging/release-notes-${VERSION}.md first."

# ---------------------------------------------------------------- tools
step "Tools"
command -v git  >/dev/null || fail "git is missing (run: xcode-select --install)."
command -v node >/dev/null || fail "Node.js is missing."
need_brew() { command -v brew >/dev/null || fail "$1 is missing, and Homebrew isn't here to install it. Install $1, then run this again."; }
command -v gh >/dev/null       || { need_brew "the GitHub tool (gh)"; echo "Installing the GitHub tool (once)…"; brew install gh >/dev/null || fail "couldn't install gh."; }
command -v gitleaks >/dev/null || { need_brew "gitleaks"; echo "Installing gitleaks, the secret scanner (once)…"; brew install gitleaks >/dev/null || fail "couldn't install gitleaks."; }
# the Hugging Face tool: an existing copy, else Homebrew's, else a private Python environment (never system-wide pip)
find_hf() {
  for c in hf huggingface-cli "$HOME/.protoart-tools/hf-venv/bin/hf" "$HOME/miniconda3/bin/hf" "$HOME/miniconda3/bin/huggingface-cli" \
           "$HOME/.local/bin/hf" "$HOME"/Library/Python/*/bin/hf; do
    if [ -x "$c" ] || command -v "$c" >/dev/null 2>&1; then echo "$c"; return 0; fi
  done
  return 1
}
HF="$(find_hf)"
if [ -z "$HF" ] && command -v brew >/dev/null; then
  echo "Installing the Hugging Face tool with Homebrew (once)…"
  brew install hf >/dev/null 2>&1 || brew install huggingface-cli >/dev/null 2>&1
  HF="$(find_hf)"
fi
if [ -z "$HF" ]; then
  echo "Installing the Hugging Face tool in its own folder (once, ~/.protoart-tools)…"
  PY="$(command -v python3 || echo "$HOME/miniconda3/bin/python3")"
  "$PY" -m venv "$HOME/.protoart-tools/hf-venv" && "$HOME/.protoart-tools/hf-venv/bin/python" -m pip install --quiet -U "huggingface_hub[cli]" \
    || fail "couldn't install the Hugging Face tool."
  HF="$(find_hf)"
fi
[ -n "$HF" ] || fail "the Hugging Face tool isn't available."
ok "git, node, gh, gitleaks, $(basename "$HF")"

# ---------------------------------------------------------------- 🔏 key + build
step "Update signing key"
if [ ! -f "$KEY" ] || [ ! -s "$PUB" ]; then
  node packaging/release_key.js new || fail "couldn't make the signing key."
  echo "   Back up the folder .protoart-fold-release in your home folder (USB stick or password manager). Never upload it."
fi
ok "key in ~/.protoart-fold-release (stays on this Mac); public half in src-tauri/update_key.pub"

step "Building and signing the DMG"
bash packaging/make_dmg.sh || fail "the DMG build didn't finish (see above)."
[ -f "$DMG" ] && [ -f "$DMG.sha256" ] && [ -f "$DMG.sig" ] || fail "the DMG, its .sha256 or its .sig is missing."
SHA="$(cut -d' ' -f1 "$DMG.sha256")"
[ "$(shasum -a 256 "$DMG" | cut -d' ' -f1)" = "$SHA" ] || fail "the DMG doesn't match its checksum."
node -e '
  const c = require("crypto"), fs = require("fs"), path = require("path");
  const [dmg, sha, pub, sig] = process.argv.slice(1);
  const msg = Buffer.from(`protoart-fold-update\n${path.basename(dmg)}\n${sha}\n`);
  process.exit(c.verify(null, msg, c.createPublicKey(fs.readFileSync(pub)), Buffer.from(fs.readFileSync(sig, "utf8").trim(), "base64")) ? 0 : 1);
' "$DMG" "$SHA" "$PUB" "$DMG.sig" || fail "the DMG's signature doesn't match the key built into the app."
ok "DMG checksum and signature verified"

# ---------------------------------------------------------------- 🛡 safety checks
step "Safety checks: keys, tokens and personal information"
ME="$(id -un)"; HOST="$(scutil --get LocalHostName 2>/dev/null || hostname -s)"; COMPUTER="$(scutil --get ComputerName 2>/dev/null)"
MYMAIL="$(git config --global user.email 2>/dev/null)"

# a · no key or credential files anywhere in the project
BAD="$(find . \( -path ./node_modules -o -path ./src-tauri/target -o -path ./dist -o -path ./.git \) -prune -o -type f \
  \( -name '*.pem' -o -name '*.p12' -o -name '*.p8' -o -name '*.key' -o -name '.env*' -o -name 'id_rsa*' -o -name 'id_ed25519*' \
     -o -name '*.mobileprovision' -o -name 'credentials*' -o -name '.netrc' -o -name '*.keychain*' \) -print)"
[ -z "$BAD" ] || fail "these look like key or credential files and must not be published:
$BAD"
ok "no key or credential files"

# b · the files that would go to GitHub (exactly what git will commit)
[ -d .git ] || git init -q -b main
git add -A
NFILES="$(git ls-files | wc -l | tr -d ' ')"
git ls-files | grep -q -E '^(dist/|node_modules/|src-tauri/target/)|\.pem$|publish-log|dmg\.log' && fail "build output, keys or logs are about to be committed (check .gitignore)."
PATS=(-e "/Users/$ME" -e "$HOST" -e "@gmail.com" -e "@icloud.com" -e "@me.com" -e "@outlook.com" -e "@yahoo.com")
[ -n "$COMPUTER" ] && PATS+=(-e "$COMPUTER")
[ -n "$MYMAIL" ] && PATS+=(-e "$MYMAIL")
# (this script is left out: it names the patterns it looks for)
LEAK="$(git ls-files -z -- . ':!Publish ProtoArt Fold.command' | xargs -0 grep -I -l -i -F "${PATS[@]}" 2>/dev/null)"
[ -z "$LEAK" ] || fail "personal information (your home folder, Mac's name or an email) is in:
$LEAK"
ok "no home-folder paths, Mac name or email addresses in $NFILES files"

# c · gitleaks on exactly those files (the whole history is scanned again after committing)
SNAP="$(mktemp -d)"
git checkout-index -a --prefix="$SNAP/"
gitleaks dir "$SNAP" --no-banner --redact -v --exit-code 1 > "$SNAP.txt" 2>&1 ||
  { head -40 "$SNAP.txt"; fail "gitleaks found something that looks like a secret (above)."; }
rm -rf "$SNAP" "$SNAP.txt"
ok "gitleaks: no secrets in the files"

# d · the app and the DMG people download
SB="$(strings -n 6 "$APP/Contents/MacOS/"* 2>/dev/null | grep -c -i -F -e "/Users/" -e "$HOST" ${COMPUTER:+-e "$COMPUTER"})"
[ "$SB" = "0" ] || fail "the app contains $SB home-folder paths or your Mac's name."
MNT="$(mktemp -d)"
hdiutil attach -nobrowse -readonly -noautoopen -mountpoint "$MNT" "$DMG" >/dev/null || fail "couldn't open the DMG to check it."
EXTRA="$(cd "$MNT" && find . -maxdepth 1 -mindepth 1 | sed 's|^\./||' | grep -v -x -E 'ProtoArt Fold\.app|Applications|Read me first\.txt|\.background|\.DS_Store|\.fseventsd|\.Trashes|\.VolumeIcon\.icns')"
RM_HITS="$(grep -c -i -F -e "/Users/" -e "$HOST" "$MNT/Read me first.txt" 2>/dev/null)"
hdiutil detach "$MNT" >/dev/null 2>&1 || hdiutil detach "$MNT" -force >/dev/null 2>&1
[ -z "$EXTRA" ] || fail "the DMG holds unexpected files: $EXTRA"
[ "${RM_HITS:-0}" = "0" ] || fail "the DMG's Read me contains personal information."
ok "app and DMG: nothing personal, only the app, Applications, Read me first and the window art"

# ---------------------------------------------------------------- confirm
step "Ready to publish ProtoArt Fold $VERSION (public)"
echo "   GitHub:       https://github.com/$GH_REPO  ($NFILES source files) + release v$VERSION"
echo "   Hugging Face: https://huggingface.co/$HF_REPO  (DMG, checksum, signature, README)"
echo "   SHA-256:      $SHA"
read -r -p $'\nType publish and press Return to make these public (anything else stops): ' answer
[ "$answer" = "publish" ] || fail "you didn't type publish."

# ---------------------------------------------------------------- GitHub
step "GitHub"
gh auth status >/dev/null 2>&1 || { echo "Sign in to GitHub in the browser window that opens:"; gh auth login --web --git-protocol https || fail "not signed in to GitHub."; }
gh auth setup-git >/dev/null 2>&1
LOGIN="$(gh api user --jq .login)"; UID_="$(gh api user --jq .id)"
# commits use GitHub's private no-reply address, never your real email
git config user.name "$LOGIN"
git config user.email "${UID_}+${LOGIN}@users.noreply.github.com"
git diff --cached --quiet || git commit -q -m "ProtoArt Fold $VERSION" || fail "couldn't commit."
gitleaks git . --no-banner --redact --exit-code 1 >/dev/null 2>&1 || fail "gitleaks found a secret in the git history (run: gitleaks git . -v)."
ok "history scans clean; commits by ${LOGIN} (no-reply address)"
if ! gh repo view "$GH_REPO" >/dev/null 2>&1; then
  gh repo create "$GH_REPO" --public --description "Same folders, new style. Custom artwork for your Mac's folders and app icons. Free, local, open source." \
    || fail "couldn't create the GitHub repository."
fi
git remote get-url origin >/dev/null 2>&1 || git remote add origin "https://github.com/$GH_REPO.git"
git push -u origin main || fail "the push to GitHub didn't go through."
git rev-parse "v$VERSION" >/dev/null 2>&1 || git tag -a "v$VERSION" -m "ProtoArt Fold $VERSION"
git push origin "v$VERSION" >/dev/null 2>&1 || true
if gh release view "v$VERSION" -R "$GH_REPO" >/dev/null 2>&1; then
  gh release upload "v$VERSION" "$DMG" "$DMG.sha256" "$DMG.sig" -R "$GH_REPO" --clobber || fail "couldn't update the release files."
else
  gh release create "v$VERSION" "$DMG" "$DMG.sha256" "$DMG.sig" -R "$GH_REPO" --title "ProtoArt Fold $VERSION" --notes-file "$NOTES" \
    || fail "couldn't create the GitHub release."
fi
gh repo edit "$GH_REPO" --add-topic macos --add-topic apple-silicon --add-topic icons --add-topic tauri --add-topic rust >/dev/null 2>&1 || true
ok "https://github.com/$GH_REPO/releases/tag/v$VERSION"

# ---------------------------------------------------------------- Hugging Face
step "Hugging Face"
"$HF" auth whoami >/dev/null 2>&1 || "$HF" whoami >/dev/null 2>&1 || { echo "Log in to Hugging Face (paste a write token):"; "$HF" auth login 2>/dev/null || "$HF" login || fail "not logged in to Hugging Face."; }
CARD="$(mktemp -d)/README.md"
sed -e "s/{{VERSION}}/$VERSION/g" -e "s/{{SHA256}}/$SHA/g" packaging/huggingface/README.md > "$CARD"
"$HF" upload "$HF_REPO" "$CARD" README.md --commit-message "ProtoArt Fold $VERSION" || fail "the README upload didn't finish."
for f in "$DMG" "$DMG.sha256" "$DMG.sig"; do
  "$HF" upload "$HF_REPO" "$f" "$(basename "$f")" --commit-message "ProtoArt Fold $VERSION" || fail "the upload of $(basename "$f") didn't finish."
done
ok "https://huggingface.co/$HF_REPO"

printf '\n\033[32mSTATUS: DONE. ProtoArt Fold %s is published.\033[0m\n' "$VERSION"
echo "   Download page: https://github.com/$GH_REPO/releases/latest"
echo "   Keep ~/.protoart-fold-release backed up: every future update must be signed with it."
read -r -p "Press Return to close this window." _
