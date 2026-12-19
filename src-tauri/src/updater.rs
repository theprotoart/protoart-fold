//! 🎁 In-app updates, the same way Protoart Studio does them.
//!
//! Only when the person asks (Settings → Updates → Check now) or has said yes to the daily check. Asks GitHub for the
//! latest release of this project and nothing else: no ids, no stats. The DMG is checked against the `.sha256` file
//! published beside it and, when a signing key is built in, against the `.sig` made by
//! `packaging/release_key.js`. Then the app copies the new version out of the DMG next to itself, quits, swaps the
//! two folders (instant) and opens again. If it can't write there, it opens the DMG for a drag-to-install instead.

use base64::Engine;
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};

/// GitHub "owner/repo" whose Releases hold the DMGs. Change this to your repository.
pub const UPDATE_REPO: &str = "theprotoart/protoart-fold";

/// 🔏 Public half of the release signing key (`packaging/release_key.js new` writes it). Empty = no key yet:
/// updates are then checked against their checksum only.
const PUBLIC_KEY: &str = include_str!("../update_key.pub");

const UA: &str = "ProtoArt Fold";

#[derive(Serialize, Clone)]
pub struct Asset {
    pub name: String,
    pub url: String,
    pub size: u64,
}

#[derive(Serialize, Clone)]
pub struct UpdateInfo {
    pub version: String,
    pub current: String,
    pub newer: bool,
    pub name: String,
    pub notes: String,
    pub url: String,
    pub published: String,
    pub dmg: Option<Asset>,
    #[serde(skip)]
    pub sha: Option<String>,
    #[serde(skip)]
    pub sig: Option<String>,
}

pub struct Updater {
    pub dir: PathBuf,
    pub info: Mutex<Option<UpdateInfo>>,
}

#[derive(Serialize, Clone)]
struct Progress {
    got: u64,
    total: u64,
}

#[derive(Serialize)]
pub struct Downloaded {
    pub path: String,
    pub verified: bool,
}

#[derive(Serialize)]
pub struct InstallResult {
    pub installing: bool,
    pub manual: bool,
    /// "not-installed" | "no-permission" | "disk-full" | "damaged"
    pub reason: Option<String>,
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(15))
        // nothing arriving for a minute: stop (a stalled connection)
        .timeout_read(Duration::from_secs(60))
        .build()
}

fn get_text(url: &str) -> Result<String, String> {
    agent()
        .get(url)
        .set("User-Agent", UA)
        .call()
        .map_err(|e| format!("Couldn't download {url}: {e}"))?
        .into_string()
        .map_err(|e| e.to_string())
}

fn ver_num(v: &str) -> Vec<u64> {
    v.trim_start_matches('v').split('.').map(|x| x.parse().unwrap_or(0)).collect()
}

/// `a` newer than `b`
pub fn newer(a: &str, b: &str) -> bool {
    let (x, y) = (ver_num(a), ver_num(b));
    for i in 0..x.len().max(y.len()) {
        let (p, q) = (x.get(i).copied().unwrap_or(0), y.get(i).copied().unwrap_or(0));
        if p != q {
            return p > q;
        }
    }
    false
}

fn is_github(url: &str) -> bool {
    url.starts_with("https://github.com/")
}

/// The text `packaging/release_key.js` signs: the file's name and its SHA-256.
fn message(name: &str, sha: &str) -> String {
    let base = Path::new(name).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    format!("protoart-fold-update\n{base}\n{}\n", sha.to_lowercase())
}

pub fn has_key() -> bool {
    !PUBLIC_KEY.trim().is_empty()
}

fn verify_sig(name: &str, sha: &str, sig_b64: &str) -> bool {
    use ed25519_dalek::pkcs8::DecodePublicKey;
    use ed25519_dalek::{Signature, Verifier, VerifyingKey};
    let Ok(key) = VerifyingKey::from_public_key_pem(PUBLIC_KEY.trim()) else { return false };
    let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(sig_b64.trim()) else { return false };
    let Ok(sig) = Signature::from_slice(&bytes) else { return false };
    key.verify(message(name, sha).as_bytes(), &sig).is_ok()
}

fn hash_file(path: &Path) -> Result<String, String> {
    let mut f = fs::File::open(path).map_err(|e| e.to_string())?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 8 << 20];
    loop {
        let n = f.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

pub fn check(current: &str) -> Result<UpdateInfo, String> {
    let url = format!("https://api.github.com/repos/{UPDATE_REPO}/releases/latest");
    let body = agent()
        .get(&url)
        .set("User-Agent", UA)
        .set("Accept", "application/vnd.github+json")
        .call()
        .map_err(|e| match e {
            ureq::Error::Status(404, _) => "No releases have been published yet.".to_string(),
            ureq::Error::Status(code, _) => format!("GitHub answered {code}. Try again in a while."),
            e => format!("Couldn't reach GitHub. Check the internet connection. ({e})"),
        })?
        .into_string()
        .map_err(|e| e.to_string())?;
    let j: serde_json::Value = serde_json::from_str(&body).map_err(|e| e.to_string())?;
    let s = |k: &str| j.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
    let tag = s("tag_name").trim_start_matches('v').to_string();
    let assets = j.get("assets").and_then(|a| a.as_array()).cloned().unwrap_or_default();
    let find = |suffix: &str| {
        assets.iter().find(|a| {
            a.get("name").and_then(|n| n.as_str()).map(|n| n.to_lowercase().ends_with(suffix)).unwrap_or(false)
        })
    };
    let url_of = |a: &serde_json::Value| a.get("browser_download_url").and_then(|u| u.as_str()).map(String::from);
    let dmg = find(".dmg").and_then(|a| {
        Some(Asset {
            name: a.get("name")?.as_str()?.to_string(),
            url: url_of(a)?,
            size: a.get("size").and_then(|v| v.as_u64()).unwrap_or(0),
        })
    });
    let mut notes = s("body");
    if notes.len() > 6000 {
        let mut cut = 6000;
        while !notes.is_char_boundary(cut) {
            cut -= 1;
        }
        notes.truncate(cut);
    }
    Ok(UpdateInfo {
        newer: newer(&tag, current),
        name: if s("name").is_empty() { tag.clone() } else { s("name") },
        version: tag,
        current: current.to_string(),
        notes,
        url: s("html_url"),
        published: s("published_at"),
        dmg,
        sha: find(".dmg.sha256").and_then(url_of),
        sig: find(".dmg.sig").and_then(url_of),
    })
}

pub fn download(app: &AppHandle, u: &UpdateInfo, dir: &Path) -> Result<Downloaded, String> {
    let dmg = u.dmg.as_ref().filter(|_| u.newer).ok_or("Check for updates first.")?;
    if !is_github(&dmg.url) {
        return Err("Unexpected download address.".into());
    }
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let name = Path::new(&dmg.name).file_name().ok_or("bad file name")?.to_string_lossy().into_owned();
    let dest = dir.join(&name);

    let want = match &u.sha {
        Some(url) if is_github(url) => get_text(url)?.split_whitespace().next().unwrap_or("").to_lowercase(),
        _ => String::new(),
    };
    if want.len() != 64 || !want.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err("The release has no checksum file, so it can't be checked: download it from the release page instead.".into());
    }
    // 🔏 signed by ProtoArt Fold's own key (built into this app): a release someone else put on the page is refused
    if has_key() {
        let sig_url = u.sig.as_deref().filter(|s| is_github(s)).ok_or(
            "This update isn't signed, so it wasn't downloaded (it may not be from ProtoArt Fold). Get it from the release page instead.",
        )?;
        if !verify_sig(&name, &want, &get_text(sig_url)?) {
            return Err("This update's signature doesn't match ProtoArt Fold's, so it wasn't downloaded (it may not be from ProtoArt Fold).".into());
        }
    }
    if dest.exists() && hash_file(&dest)? == want {
        return Ok(Downloaded { path: dest.to_string_lossy().into_owned(), verified: true });
    }

    let part = dir.join(format!("{name}.part"));
    let result = (|| -> Result<u64, String> {
        let resp = agent()
            .get(&dmg.url)
            .set("User-Agent", UA)
            .call()
            .map_err(|e| format!("The download didn't start ({e})."))?;
        let total: u64 = resp.header("Content-Length").and_then(|v| v.parse().ok()).unwrap_or(dmg.size);
        let mut reader = resp.into_reader();
        let mut out = fs::File::create(&part).map_err(|e| e.to_string())?;
        let mut buf = vec![0u8; 256 << 10];
        let (mut got, mut last) = (0u64, Instant::now());
        loop {
            let n = reader.read(&mut buf).map_err(|e| {
                if e.kind() == std::io::ErrorKind::TimedOut || e.kind() == std::io::ErrorKind::WouldBlock {
                    "The download stopped (nothing arrived for a minute). Check the internet connection, then press Download again.".to_string()
                } else {
                    e.to_string()
                }
            })?;
            if n == 0 {
                break;
            }
            out.write_all(&buf[..n]).map_err(|e| {
                if e.raw_os_error() == Some(28) {
                    "Your Mac ran out of space while downloading the update. Free some space (empty the Bin), then press Download again.".to_string()
                } else {
                    e.to_string()
                }
            })?;
            got += n as u64;
            if last.elapsed() > Duration::from_millis(400) {
                last = Instant::now();
                let _ = app.emit("update-progress", Progress { got, total });
            }
        }
        out.sync_all().map_err(|e| e.to_string())?;
        Ok(total)
    })();
    let total = match result {
        Ok(t) => t,
        Err(e) => {
            let _ = fs::remove_file(&part);
            return Err(e);
        }
    };
    if hash_file(&part)? != want {
        let _ = fs::remove_file(&part);
        return Err("The download didn't match its checksum, so it was thrown away. Try again.".into());
    }
    fs::rename(&part, &dest).map_err(|e| e.to_string())?;
    let _ = app.emit("update-progress", Progress { got: total, total });
    Ok(Downloaded { path: dest.to_string_lossy().into_owned(), verified: true })
}

/// `/Applications/ProtoArt Fold.app` when running from an app bundle.
fn app_bundle() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?.canonicalize().ok()?;
    let bundle = exe.parent()?.parent()?.parent()?.to_path_buf(); // …/ProtoArt Fold.app/Contents/MacOS/protoart-fold
    (bundle.extension().map(|e| e == "app").unwrap_or(false)).then_some(bundle)
}

fn can_write(dir: &Path) -> bool {
    let probe = dir.join(format!(".protoart-fold-write-test-{}", std::process::id()));
    let ok = fs::File::create(&probe).is_ok();
    let _ = fs::remove_file(&probe);
    ok
}

fn q(p: &Path) -> String {
    format!("'{}'", p.to_string_lossy().replace('\'', "'\\''"))
}

fn open_path(p: &Path) {
    let _ = std::process::Command::new("/usr/bin/open").arg(p).spawn();
}

pub fn install(app: &AppHandle, dmg_path: &str, dir: &Path) -> Result<InstallResult, String> {
    let dmg = PathBuf::from(dmg_path);
    let inside = dmg.canonicalize().ok().zip(dir.canonicalize().ok()).map(|(d, u)| d.starts_with(u)).unwrap_or(false);
    if !inside || dmg.extension().map(|e| e != "dmg").unwrap_or(true) {
        return Err("Not a downloaded update.".into());
    }
    let manual = |reason: &str| InstallResult { installing: false, manual: true, reason: Some(reason.into()) };

    // can't replace it ourselves (running from the DMG, or no permission): open the installer
    let Some(target) = app_bundle() else {
        open_path(&dmg);
        return Ok(manual("not-installed"));
    };
    let parent = target.parent().unwrap_or(Path::new("/Applications"));
    if target.starts_with("/Volumes") || !can_write(parent) || !can_write(&target.join("Contents")) {
        open_path(&dmg);
        return Ok(manual("no-permission"));
    }

    // 1 · while this app is still open: copy the new app out of the DMG next to the old one (the slow part)
    let mnt = dir.join("mnt");
    let next = PathBuf::from(format!("{}.updating", target.to_string_lossy()));
    let old = PathBuf::from(format!("{}.old", target.to_string_lossy()));
    let log = dir.join("install.log");
    let prep = [
        "#!/bin/bash".to_string(),
        "set -e".into(),
        format!("mkdir -p {m}; hdiutil detach {m} -force >/dev/null 2>&1 || true", m = q(&mnt)),
        format!("trap \"hdiutil detach {} -force >/dev/null 2>&1 || true\" EXIT", q(&mnt)),
        format!("hdiutil attach -nobrowse -readonly -noautoopen -mountpoint {} {} >/dev/null", q(&mnt), q(&dmg)),
        format!("NEW=\"$(find {} -maxdepth 1 -name '*.app' | head -1)\"", q(&mnt)),
        "[ -n \"$NEW\" ] || { echo \"no app in the update\"; exit 3; }".into(),
        format!("rm -rf {}", q(&next)),
        format!("ditto \"$NEW\" {}", q(&next)),
        format!("xattr -dr com.apple.quarantine {} 2>/dev/null || true", q(&next)),
        format!("[ -d {} ]", q(&next.join("Contents").join("MacOS"))),
    ]
    .join("\n");
    let prep_sh = dir.join("prepare.sh");
    write_script(&prep_sh, &prep)?;
    let output = std::process::Command::new("/bin/bash").arg(&prep_sh).output().map_err(|e| e.to_string())?;
    let said = format!("{}{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
    let _ = fs::write(&log, &said);
    if !output.status.success() {
        let _ = fs::remove_dir_all(&next);
        let code = output.status.code().unwrap_or(-1);
        let low = said.to_lowercase();
        let reason = if low.contains("no space left") {
            "disk-full"
        } else if code == 3 || ["no app in the update", "image not recognized", "corrupt", "checksum", "attach failed"].iter().any(|s| low.contains(s)) {
            "damaged"
        } else {
            "no-permission"
        };
        if reason == "damaged" {
            let _ = fs::remove_file(&dmg);
        } else if reason != "disk-full" {
            open_path(&dmg);
        }
        return Ok(manual(reason));
    }

    // 2 · a tiny script that waits for this app to close, swaps the folders (instant) and opens the new app;
    // if putting the new one in place fails, the old one goes back (the app is never left missing)
    let swap = [
        "#!/bin/bash".to_string(),
        format!("while kill -0 {} 2>/dev/null; do sleep 0.2; done", std::process::id()),
        format!("rm -rf {}", q(&old)),
        format!("if mv {} {}; then", q(&target), q(&old)),
        format!(
            "  if mv {n} {t}; then rm -rf {o}; echo \"updated\"; else mv {o} {t}; echo \"swap failed\"; fi",
            n = q(&next),
            t = q(&target),
            o = q(&old)
        ),
        "else echo \"couldn't move the old app\"; fi".into(),
        format!("open {}", q(&target)),
    ]
    .join("\n");
    let sh = dir.join("install.sh");
    write_script(&sh, &swap)?;
    let logf = fs::OpenOptions::new().append(true).create(true).open(&log).map_err(|e| e.to_string())?;
    let mut cmd = std::process::Command::new("/bin/bash");
    cmd.arg(&sh)
        .stdin(std::process::Stdio::null())
        .stdout(logf.try_clone().map_err(|e| e.to_string())?)
        .stderr(logf);
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0); // keeps running after this app quits
    }
    cmd.spawn().map_err(|e| e.to_string())?;
    let handle = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(300));
        handle.exit(0);
    });
    Ok(InstallResult { installing: true, manual: false, reason: None })
}

fn write_script(path: &Path, body: &str) -> Result<(), String> {
    fs::write(path, body).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o700));
    }
    Ok(())
}

pub fn open_page(u: &UpdateInfo) {
    if is_github(&u.url) {
        let _ = std::process::Command::new("/usr/bin/open").arg(&u.url).spawn();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn versions() {
        assert!(newer("0.2.0", "0.1.9"));
        assert!(newer("v1.10.0", "1.9.9"));
        assert!(!newer("1.0", "1.0.0"));
        assert!(!newer("0.1.0", "0.2.0"));
    }
}
