#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod icon;
mod macos;
mod updater;

use base64::Engine;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tauri::{Manager, State};
use tauri_plugin_dialog::DialogExt;

const IMAGE_EXTS: &[&str] = &[
    "png", "jpg", "jpeg", "webp", "gif", "bmp", "tif", "tiff", "heic", "heif", "avif",
];

/// Built-in artwork so the gallery isn't empty on first launch: (name, style, colour A, colour B).
const PRESETS: &[(&str, &str, [u8; 3], [u8; 3])] = &[
    ("Golden Hour", "sunset", [42, 18, 6], [255, 174, 43]),
    ("Sunset", "gradient", [255, 94, 58], [255, 196, 0]),
    ("Polka", "dots", [200, 55, 45], [236, 120, 47]),
    ("Lagoon", "waves", [0, 87, 184], [0, 210, 211]),
    ("Retro", "rings", [236, 144, 32], [190, 60, 30]),
    ("Grape", "stripes", [88, 28, 135], [236, 72, 153]),
    ("Dusk", "sunset", [30, 27, 75], [244, 114, 182]),
    ("Mint", "dots", [16, 120, 100], [132, 204, 22]),
    ("Night", "gradient", [15, 23, 42], [79, 70, 229]),
    ("Peach", "waves", [240, 120, 100], [255, 223, 186]),
    ("Cherry", "stripes", [159, 18, 57], [244, 63, 94]),
    ("Ocean Sun", "sunset", [8, 47, 73], [56, 189, 248]),
    ("Forest", "rings", [20, 83, 45], [132, 204, 22]),
    ("Sand", "dots", [150, 110, 60], [245, 222, 179]),
    ("Ink", "waves", [17, 17, 17], [82, 82, 91]),
    ("Lava", "gradient", [127, 29, 29], [249, 115, 22]),
];

#[derive(Serialize, Deserialize, Default)]
struct LibraryFile {
    entries: Vec<Entry>,
    favorites: Vec<String>,
    /// Folders/apps the user was working on, restored on next launch.
    #[serde(default)]
    targets: Vec<SavedTarget>,
    #[serde(default)]
    settings: Settings,
    /// ✥ How each picture is framed on the icon (zoom, position, show whole). Missing = the automatic crop.
    #[serde(default)]
    framing: HashMap<String, icon::Framing>,
}

#[derive(Serialize, Deserialize, Default, Clone)]
struct Settings {
    /// None = not asked yet; the app asks once before ever going online.
    #[serde(rename = "autoCheck", default)]
    auto_check: Option<bool>,
    /// Unix seconds of the last automatic check.
    #[serde(rename = "lastCheck", default)]
    last_check: u64,
}

#[derive(Serialize, Deserialize, Clone)]
struct SavedTarget {
    path: String,
    name: String,
    kind: String,
    #[serde(rename = "appliedId", default)]
    applied_id: Option<String>,
}

#[derive(Serialize, Deserialize, Clone)]
struct Entry {
    id: String,
    name: String,
    file: String,
}

struct AppState {
    dir: PathBuf,
    lib: Mutex<LibraryFile>,
    thumbs: Mutex<HashMap<String, String>>,
    /// The last few pictures read from disk, so live previews while adjusting don't decode the file every time.
    decoded: Mutex<Vec<(String, std::sync::Arc<image::DynamicImage>)>>,
}

impl AppState {
    fn save(&self, lib: &LibraryFile) {
        if let Ok(json) = serde_json::to_string_pretty(lib) {
            let _ = std::fs::write(self.dir.join("library.json"), json);
        }
    }

    fn source(&self, id: &str) -> Result<image::DynamicImage, String> {
        self.source_for(id, 1024)
    }

    /// The artwork, drawn just big enough for an icon of `icon_size` pixels.
    fn source_for(&self, id: &str, icon_size: u32) -> Result<image::DynamicImage, String> {
        if let Some(name) = id.strip_prefix("preset:") {
            let (_, kind, a, b) = PRESETS
                .iter()
                .find(|p| p.0 == name)
                .ok_or("Unknown preset")?;
            let width = ((icon_size as f32 * 0.9) as u32).max(120);
            return Ok(icon::preset_art_sized(kind, *a, *b, width));
        }
        let file = {
            let lib = self.lib.lock().unwrap();
            lib.entries
                .iter()
                .find(|e| e.id == id)
                .map(|e| e.file.clone())
                .ok_or("That image is no longer in your library")?
        };
        if let Some((_, img)) = self.decoded.lock().unwrap().iter().find(|(k, _)| k == id) {
            return Ok((**img).clone());
        }
        let img = icon::load(&self.dir.join("images").join(file))?;
        let mut d = self.decoded.lock().unwrap();
        d.retain(|(k, _)| k != id);
        d.push((id.to_string(), std::sync::Arc::new(img.clone())));
        if d.len() > 4 {
            d.remove(0);
        }
        Ok(img)
    }
}

#[derive(Serialize)]
struct Item {
    id: String,
    name: String,
    kind: &'static str,
    favorite: bool,
    framing: icon::Framing,
}

#[derive(Serialize)]
struct Target {
    path: String,
    name: String,
    /// "folder" or "app"
    kind: &'static str,
}

#[derive(Serialize)]
struct Outcome {
    path: String,
    ok: bool,
    error: Option<String>,
}

#[derive(Serialize)]
struct Classified {
    folders: Vec<Target>,
    images: Vec<String>,
}

fn is_app(path: &Path) -> bool {
    path.extension().map(|x| x == "app").unwrap_or(false)
}

fn target(path: &Path) -> Target {
    let app = is_app(path);
    let name = if app { path.file_stem() } else { path.file_name() };
    Target {
        path: path.to_string_lossy().into_owned(),
        name: name
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.to_string_lossy().into_owned()),
        kind: if app { "app" } else { "folder" },
    }
}

fn is_image(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| IMAGE_EXTS.contains(&e.to_lowercase().as_str()))
        .unwrap_or(false)
}

fn data_url(png: &[u8]) -> String {
    format!(
        "data:image/png;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(png)
    )
}

// ---------------------------------------------------------------- commands

#[tauri::command(async)]
fn list_items(state: State<AppState>) -> Vec<Item> {
    let lib = state.lib.lock().unwrap();
    let fav = |id: &str| lib.favorites.iter().any(|f| f == id);
    let fr = |id: &str| lib.framing.get(id).copied().unwrap_or_default();
    let mut items: Vec<Item> = lib
        .entries
        .iter()
        .rev()
        .map(|e| Item { id: e.id.clone(), name: e.name.clone(), kind: "image", favorite: fav(&e.id), framing: fr(&e.id) })
        .collect();
    items.extend(PRESETS.iter().map(|(name, _, _, _)| {
        let id = format!("preset:{name}");
        Item { favorite: fav(&id), framing: fr(&id), id, name: name.to_string(), kind: "preset" }
    }));
    items
}

/// Rendered folder preview as a data URL. Runs off the main thread.
#[tauri::command(async)]
fn render_preview(
    state: State<AppState>,
    id: String,
    size: u32,
    shape: Option<String>,
    framing: Option<icon::Framing>,
) -> Result<String, String> {
    let size = size.clamp(64, 1024);
    let shape = icon::Shape::parse(shape.as_deref().unwrap_or("folder"));
    // ✥ live preview while adjusting: drawn every time, never cached
    if let Some(fr) = framing {
        let png = icon::render_png_framed(&state.source_for(&id, size)?, shape, size, &fr.clean())?;
        return Ok(data_url(&png));
    }
    let fr = state.lib.lock().unwrap().framing.get(&id).copied().unwrap_or_default();
    let key = if fr.is_default() { format!("{id}@{size}@{shape:?}") } else { format!("{id}@{size}@{shape:?}@{}", fr.key()) };
    if let Some(url) = state.thumbs.lock().unwrap().get(&key) {
        return Ok(url.clone());
    }
    // Saved on disk too, so the next launch shows thumbnails instantly instead of drawing them again.
    // (Kept per app version, so new or changed artwork in an update is redrawn.)
    let file = thumb_cache_dir(&state.dir).join(format!("{:016x}.png", fnv1a(&key)));
    let png = match std::fs::read(&file) {
        Ok(bytes) if !bytes.is_empty() => bytes,
        _ => {
            let png = icon::render_png_framed(&state.source_for(&id, size)?, shape, size, &fr)?;
            let _ = std::fs::write(&file, &png);
            png
        }
    };
    let url = data_url(&png);
    state.thumbs.lock().unwrap().insert(key, url.clone());
    Ok(url)
}

fn thumb_cache_dir(dir: &Path) -> PathBuf {
    let d = dir.join("thumbs").join(env!("CARGO_PKG_VERSION"));
    let _ = std::fs::create_dir_all(&d);
    d
}

/// Small stable hash for cache file names.
fn fnv1a(s: &str) -> u64 {
    s.bytes().fold(0xcbf29ce484222325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3))
}

#[tauri::command(async)]
fn import_images(state: State<AppState>, paths: Vec<String>) -> Result<Vec<Item>, String> {
    let images_dir = state.dir.join("images");
    std::fs::create_dir_all(&images_dir).map_err(|e| e.to_string())?;
    let mut added = Vec::new();
    let mut errors = Vec::new();
    for p in paths {
        let path = PathBuf::from(&p);
        // Make sure it decodes before adding it to the library.
        let img = match icon::load(&path) {
            Ok(img) => img,
            Err(e) => {
                errors.push(e);
                continue;
            }
        };
        let id = format!(
            "img-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        );
        // Store a normalized PNG copy (max 1600px) so HEIC etc. load fast later.
        let file = format!("{id}.png");
        img.thumbnail(1600, 1600)
            .save(images_dir.join(&file))
            .map_err(|e| e.to_string())?;
        let name = path
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| "Image".into());
        let entry = Entry { id: id.clone(), name: name.clone(), file };
        let mut lib = state.lib.lock().unwrap();
        lib.entries.push(entry);
        state.save(&lib);
        added.push(Item { id, name, kind: "image", favorite: false, framing: icon::Framing::default() });
    }
    if added.is_empty() && !errors.is_empty() {
        return Err(errors.join("\n"));
    }
    Ok(added)
}

/// ✥ Save how a picture is framed (or the automatic crop, when it's back to default).
#[tauri::command(async)]
fn set_framing(state: State<AppState>, id: String, framing: icon::Framing) -> icon::Framing {
    let fr = framing.clean();
    let mut lib = state.lib.lock().unwrap();
    if fr.is_default() {
        lib.framing.remove(&id);
    } else {
        lib.framing.insert(id.clone(), fr);
    }
    state.save(&lib);
    state.thumbs.lock().unwrap().retain(|k, _| !k.starts_with(&format!("{id}@")));
    fr
}

#[tauri::command(async)]
fn toggle_favorite(state: State<AppState>, id: String) -> bool {
    let mut lib = state.lib.lock().unwrap();
    let now = if let Some(i) = lib.favorites.iter().position(|f| *f == id) {
        lib.favorites.remove(i);
        false
    } else {
        lib.favorites.push(id);
        true
    };
    state.save(&lib);
    now
}

#[tauri::command(async)]
fn remove_item(state: State<AppState>, id: String) {
    let mut lib = state.lib.lock().unwrap();
    if let Some(i) = lib.entries.iter().position(|e| e.id == id) {
        let e = lib.entries.remove(i);
        let _ = std::fs::remove_file(state.dir.join("images").join(e.file));
    }
    lib.favorites.retain(|f| *f != id);
    lib.framing.remove(&id);
    state.save(&lib);
    state.thumbs.lock().unwrap().retain(|k, _| !k.starts_with(&format!("{id}@")));
    for size in [256u32, 512] {
        for shape in [icon::Shape::Folder, icon::Shape::App] {
            let key = format!("{id}@{size}@{shape:?}");
            let _ = std::fs::remove_file(thumb_cache_dir(&state.dir).join(format!("{:016x}.png", fnv1a(&key))));
        }
    }
}

/// Sort dropped paths into folders (targets) and images (new artwork).
#[tauri::command(async)]
fn classify_paths(paths: Vec<String>) -> Classified {
    let mut out = Classified { folders: vec![], images: vec![] };
    for p in paths {
        let path = PathBuf::from(&p);
        if path.is_dir() {
            out.folders.push(target(&path));
        } else if is_image(&path) {
            out.images.push(p);
        }
    }
    out
}

#[tauri::command(async)]
fn desktop_folders() -> Result<Vec<Target>, String> {
    let home = std::env::var("HOME").map_err(|_| "HOME is not set")?;
    let desktop = PathBuf::from(home).join("Desktop");
    let mut list: Vec<Target> = std::fs::read_dir(&desktop)
        .map_err(|e| format!("Couldn't read your Desktop: {e}"))?
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| {
            p.is_dir()
                && !p.file_name().map(|n| n.to_string_lossy().starts_with('.')).unwrap_or(true)
                // .app bundles are directories too, but they aren't folders.
                && p.extension().map(|x| x != "app").unwrap_or(true)
        })
        .map(|p| target(&p))
        .collect();
    list.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    Ok(list)
}

/// Apps in /Applications and ~/Applications, so app icons are one click away.
#[tauri::command(async)]
fn list_apps() -> Vec<Target> {
    let mut roots = vec![PathBuf::from("/Applications")];
    if let Ok(home) = std::env::var("HOME") {
        roots.push(PathBuf::from(home).join("Applications"));
    }
    let mut apps: Vec<Target> = roots
        .iter()
        .filter_map(|r| std::fs::read_dir(r).ok())
        .flat_map(|rd| rd.filter_map(|e| e.ok()).map(|e| e.path()))
        .filter(|p| is_app(p))
        .map(|p| target(&p))
        .collect();
    apps.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    apps
}

#[tauri::command(async)]
fn save_targets(state: State<AppState>, targets: Vec<SavedTarget>) {
    let mut lib = state.lib.lock().unwrap();
    lib.targets = targets;
    state.save(&lib);
}

#[tauri::command(async)]
fn saved_targets(state: State<AppState>) -> Vec<SavedTarget> {
    // Drop anything that was deleted or moved since last time.
    // (copied out first, so a slow or sleeping drive never holds up anything else)
    let targets = state.lib.lock().unwrap().targets.clone();
    targets.into_iter().filter(|t| Path::new(&t.path).exists()).collect()
}

/// The Dock caches app icons; restarting it picks up the new ones.
#[tauri::command(async)]
fn refresh_dock() {
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("/usr/bin/killall").arg("Dock").spawn();
}

#[tauri::command(async)]
fn pick_apps(app: tauri::AppHandle) -> Vec<Target> {
    app.dialog()
        .file()
        .set_title("Choose apps to restyle")
        .set_directory("/Applications")
        .add_filter("Applications", &["app"])
        .blocking_pick_files()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|f| f.into_path().ok())
        .map(|p| target(&p))
        .collect()
}

#[tauri::command(async)]
fn pick_folders(app: tauri::AppHandle) -> Vec<Target> {
    app.dialog()
        .file()
        .set_title("Choose folders to restyle")
        .blocking_pick_folders()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|f| f.into_path().ok())
        .map(|p| target(&p))
        .collect()
}

#[tauri::command(async)]
fn pick_images(app: tauri::AppHandle) -> Vec<String> {
    app.dialog()
        .file()
        .set_title("Choose images")
        .add_filter("Images", IMAGE_EXTS)
        .blocking_pick_files()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|f| f.into_path().ok())
        .map(|p| p.to_string_lossy().into_owned())
        .collect()
}

/// Sync command, so Tauri runs it on the main thread, which AppKit prefers.
#[tauri::command]
fn apply_icon(state: State<AppState>, id: String, folders: Vec<String>) -> Result<Vec<Outcome>, String> {
    let src = state.source(&id)?;
    let fr = state.lib.lock().unwrap().framing.get(&id).copied().unwrap_or_default();
    // Render each shape at most once, however many targets there are.
    let mut cache: HashMap<bool, Vec<u8>> = HashMap::new();
    let mut out = Vec::new();
    for path in folders {
        let app = is_app(Path::new(&path));
        let png = match cache.get(&app) {
            Some(p) => p.clone(),
            None => {
                let shape = if app { icon::Shape::App } else { icon::Shape::Folder };
                let p = icon::render_png_framed(&src, shape, 1024, &fr)?;
                cache.insert(app, p.clone());
                p
            }
        };
        out.push(match macos::set_icon(&path, Some(&png)) {
            Ok(()) => Outcome { path, ok: true, error: None },
            Err(e) => Outcome { path, ok: false, error: Some(e) },
        });
    }
    Ok(out)
}

#[tauri::command]
fn reset_icon(folders: Vec<String>) -> Vec<Outcome> {
    folders
        .into_iter()
        .map(|path| match macos::set_icon(&path, None) {
            Ok(()) => Outcome { path, ok: true, error: None },
            Err(e) => Outcome { path, ok: false, error: Some(e) },
        })
        .collect()
}

// ---------------------------------------------------------------- 🎁 updates

#[derive(Serialize)]
struct AppInfo {
    version: String,
    repo: &'static str,
    signed: bool,
    settings: Settings,
}

fn now_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

#[tauri::command(async)]
fn app_info(app: tauri::AppHandle, state: State<AppState>) -> AppInfo {
    AppInfo {
        version: app.package_info().version.to_string(),
        repo: updater::UPDATE_REPO,
        signed: updater::has_key(),
        settings: state.lib.lock().unwrap().settings.clone(),
    }
}

#[tauri::command(async)]
fn set_auto_check(state: State<AppState>, on: bool) {
    let mut lib = state.lib.lock().unwrap();
    lib.settings.auto_check = Some(on);
    state.save(&lib);
}

/// `auto`: the once-a-day check; skipped unless the person said yes and a day has passed.
#[tauri::command(async)]
fn update_check(
    app: tauri::AppHandle,
    state: State<AppState>,
    up: State<updater::Updater>,
    auto: Option<bool>,
) -> Result<Option<updater::UpdateInfo>, String> {
    if auto.unwrap_or(false) {
        let mut lib = state.lib.lock().unwrap();
        if lib.settings.auto_check != Some(true) || now_secs() < lib.settings.last_check + 86_400 {
            return Ok(None);
        }
        lib.settings.last_check = now_secs();
        state.save(&lib);
    }
    let info = updater::check(&app.package_info().version.to_string())?;
    *up.info.lock().unwrap() = Some(info.clone());
    Ok(Some(info))
}

#[tauri::command(async)]
fn update_download(app: tauri::AppHandle, up: State<updater::Updater>) -> Result<updater::Downloaded, String> {
    let info = up.info.lock().unwrap().clone().ok_or("Check for updates first.")?;
    updater::download(&app, &info, &up.dir)
}

#[tauri::command(async)]
fn update_install(app: tauri::AppHandle, up: State<updater::Updater>, path: String) -> Result<updater::InstallResult, String> {
    updater::install(&app, &path, &up.dir)
}

#[tauri::command(async)]
fn update_open_page(up: State<updater::Updater>) {
    if let Some(info) = up.info.lock().unwrap().as_ref() {
        updater::open_page(info);
    }
}

/// ♥ Donation links. Only these two fixed addresses can be opened from the window.
const SUPPORT_LINKS: &[(&str, &str)] = &[
    ("coffee", "https://www.buymeacoffee.com/theprotoarb"),
    ("paypal", "https://www.paypal.com/qrcodes/p2pqrc/UUTNQRKN2MEU8"),
];

#[tauri::command(async)]
fn open_support(which: String) -> Result<(), String> {
    let (_, url) = SUPPORT_LINKS.iter().find(|(k, _)| *k == which).ok_or("Unknown link")?;
    #[cfg(target_os = "macos")]
    std::process::Command::new("/usr/bin/open").arg(url).spawn().map_err(|e| e.to_string())?;
    #[cfg(not(target_os = "macos"))]
    let _ = url;
    Ok(())
}

/// ⏱ Startup log: ~/Library/Application Support/com.protoart.fold/startup.log (last launch only).
static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
fn startup_log(dir: &Path, step: &str) {
    let ms = START.get().map(|t| t.elapsed().as_millis()).unwrap_or(0);
    let line = format!("{ms:>6} ms  {step}\n");
    let path = dir.join("startup.log");
    let mut opts = std::fs::OpenOptions::new();
    if step == "app started" { opts.write(true).create(true).truncate(true); } else { opts.append(true).create(true); }
    if let Ok(mut f) = opts.open(path) {
        use std::io::Write;
        let _ = f.write_all(line.as_bytes());
    }
}

/// The page calls this once it has drawn: log it and show the window.
#[tauri::command(async)]
fn ui_ready(app: tauri::AppHandle, state: State<AppState>, step: String) {
    startup_log(&state.dir, &step);
    if step == "interface ready" {
        if let Some(w) = app.get_webview_window("main") {
            let _ = w.show();
            let _ = w.set_focus();
        }
    }
}

#[tauri::command(async)]
fn reveal(path: String) {
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("/usr/bin/open").arg("-R").arg(path).spawn();
    #[cfg(not(target_os = "macos"))]
    let _ = path;
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let _ = START.set(std::time::Instant::now());
            let dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(dir.join("images"))?;
            startup_log(&dir, "app started");
            if let Ok(rd) = std::fs::read_dir(dir.join("thumbs")) {
                for e in rd.flatten() {
                    if e.file_name() != env!("CARGO_PKG_VERSION") {
                        let _ = std::fs::remove_dir_all(e.path());
                    }
                }
            }
            // Safety net: if the page hasn't said it's ready after 1.5 s, show the window anyway.
            let handle = app.handle().clone();
            let log_dir = dir.clone();
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(1500));
                if let Some(w) = handle.get_webview_window("main") {
                    if !w.is_visible().unwrap_or(true) {
                        startup_log(&log_dir, "window shown by the 1.5 s safety net (page was slow)");
                        let _ = w.show();
                    }
                }
            });
            let lib = std::fs::read_to_string(dir.join("library.json"))
                .ok()
                .and_then(|s| serde_json::from_str(&s).ok())
                .unwrap_or_default();
            app.manage(updater::Updater { dir: dir.join("updates"), info: Mutex::new(None) });
            app.manage(AppState { dir, lib: Mutex::new(lib), thumbs: Mutex::new(HashMap::new()), decoded: Mutex::new(Vec::new()) });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            list_items,
            render_preview,
            import_images,
            toggle_favorite,
            remove_item,
            classify_paths,
            desktop_folders,
            list_apps,
            save_targets,
            saved_targets,
            refresh_dock,
            pick_apps,
            pick_folders,
            pick_images,
            apply_icon,
            reset_icon,
            reveal,
            app_info,
            set_auto_check,
            update_check,
            update_download,
            update_install,
            update_open_page,
            open_support,
            ui_ready,
            set_framing
        ])
        .run(tauri::generate_context!())
        .expect("error while running ProtoArt Fold");
}
