const { invoke } = window.__TAURI__.core;
const $ = (id) => document.getElementById(id);

const svg = (s) => "data:image/svg+xml;utf8," + encodeURIComponent(s);
const PLACEHOLDER = {
  folder: svg(`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64">
    <path d="M6 14a4 4 0 0 1 4-4h14l5 4h25a4 4 0 0 1 4 4v32a4 4 0 0 1-4 4H10a4 4 0 0 1-4-4z" fill="#3b95e0"/>
    <rect x="6" y="20" width="52" height="34" rx="4" fill="#6cbcf5"/></svg>`),
  app: svg(`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64">
    <rect x="7" y="7" width="50" height="50" rx="12" fill="#c9c2b6"/>
    <rect x="20" y="20" width="24" height="24" rx="6" fill="#efe9de"/></svg>`),
};

const COPY = {
  folder: {
    tagline: "same folders, <em>new style.</em>",
    step1: "Choose folders",
    quick: "Desktop",
    drop: "drag & drop a folder here",
  },
  app: {
    tagline: "same apps, <em>new style.</em>",
    step1: "Choose apps",
    quick: "Applications",
    drop: "drag & drop an app here",
  },
};

const state = {
  mode: "folder", // "folder" | "app"
  items: [],
  tab: "all",
  selected: null, // artwork id
  targets: [], // { path, name, kind, appliedId }
  activePath: null,
  thumbs: new Map(), // `${id}|${shape}` -> Promise<dataURL>
  lastAction: null, // [{ path, prevId }] for undo
  apps: null, // cached list for the app picker
};

// ------------------------------------------------------------ helpers

let toastTimer;
function toast(msg, { error = false, undo = false } = {}) {
  $("toastMsg").textContent = msg;
  $("toastUndo").hidden = !undo;
  $("toast").classList.toggle("error", error);
  $("toast").classList.add("show");
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => $("toast").classList.remove("show"), error ? 6000 : undo ? 5000 : 2200);
}

function thumb(id, shape = state.mode, size = 256) {
  const key = `${id}|${shape}|${size}`;
  if (!state.thumbs.has(key)) {
    const p = invoke("render_preview", { id, size, shape });
    p.catch(() => state.thumbs.delete(key));
    state.thumbs.set(key, p);
  }
  return state.thumbs.get(key);
}

const visibleTargets = () => state.targets.filter((t) => t.kind === state.mode);
const activeTarget = () => visibleTargets().find((t) => t.path === state.activePath) ?? null;
const selectedItem = () => state.items.find((x) => x.id === state.selected) ?? null;
const saveTargets = () => invoke("save_targets", { targets: state.targets });

// ------------------------------------------------------------ mode

function setMode(mode) {
  if (state.edit) endEdit();
  state.mode = mode;
  document.querySelectorAll("#mode button").forEach((b) => b.classList.toggle("active", b.dataset.mode === mode));
  const c = COPY[mode];
  $("tagline").innerHTML = c.tagline; // fixed strings above, never user input
  $("step1Text").textContent = c.step1;
  $("quickAdd").textContent = c.quick;
  $("dropTitle").textContent = c.drop;
  $("dockBtn").hidden = mode !== "app";
  closePicker();
  if (!activeTarget()) state.activePath = visibleTargets()[0]?.path ?? null;
  renderGrid();
  renderPanel();
}

$("mode").addEventListener("click", (e) => {
  const m = e.target.closest("button")?.dataset.mode;
  if (m && m !== state.mode) setMode(m);
});

// ------------------------------------------------------------ gallery

async function loadItems() {
  state.items = await invoke("list_items");
  renderGrid();
}

function visibleItems() {
  return state.items.filter((it) =>
    state.tab === "all" ? true : state.tab === "fav" ? it.favorite : it.kind === state.tab
  );
}

function renderGrid() {
  const grid = $("grid");
  grid.innerHTML = "";
  const items = visibleItems();
  $("emptyHint").hidden = items.length > 0 || state.loading;
  const shape = state.mode;

  for (const it of items) {
    const card = document.createElement("div");
    card.className = "card" + (it.id === state.selected ? " selected" : "");
    card.dataset.id = it.id;
    card.innerHTML = `<div class="skeleton"></div>
      <button class="star ${it.favorite ? "on" : ""}" title="Favorite">${it.favorite ? "★" : "☆"}</button>
      ${it.kind === "image" ? `<button class="del" title="Remove from library">✕</button>` : ""}
      <span class="label"></span>`;
    card.querySelector(".label").textContent = it.name;

    thumb(it.id, shape)
      .then((url) => {
        const img = new Image();
        img.src = url;
        card.querySelector(".skeleton")?.replaceWith(img);
      })
      .catch((e) => {
        card.querySelector(".skeleton")?.remove();
        card.title = String(e);
      });

    card.addEventListener("click", () => select(it.id));
    card.addEventListener("dblclick", () => applyToActive());
    card.querySelector(".star").addEventListener("click", async (ev) => {
      ev.stopPropagation();
      it.favorite = await invoke("toggle_favorite", { id: it.id });
      renderGrid();
    });
    card.querySelector(".del")?.addEventListener("click", async (ev) => {
      ev.stopPropagation();
      await invoke("remove_item", { id: it.id });
      for (const k of [...state.thumbs.keys()]) if (k.startsWith(it.id + "|")) state.thumbs.delete(k);
      if (state.selected === it.id) state.selected = null;
      await loadItems();
      renderPanel();
    });
    grid.appendChild(card);
  }
}

function select(id) {
  if (state.edit && state.edit.id !== id) endEdit();
  state.selected = id;
  document.querySelectorAll(".card").forEach((c) => c.classList.toggle("selected", c.dataset.id === id));
  document.querySelector(".card.selected")?.scrollIntoView({ block: "nearest" });
  renderPanel();
}

function moveSelection(delta) {
  const items = visibleItems();
  if (!items.length) return;
  const i = items.findIndex((x) => x.id === state.selected);
  const next = i < 0 ? 0 : (i + delta + items.length) % items.length;
  select(items[next].id);
}

$("tabs").addEventListener("click", (e) => {
  const tab = e.target.closest("button")?.dataset.tab;
  if (!tab) return;
  state.tab = tab;
  document.querySelectorAll("#tabs button").forEach((b) => b.classList.toggle("active", b.dataset.tab === tab));
  renderGrid();
});

$("shuffle").addEventListener("click", () => {
  const items = visibleItems().filter((x) => x.id !== state.selected);
  if (items.length) select(items[Math.floor(Math.random() * items.length)].id);
});

// ------------------------------------------------------------ targets + preview

function addTargets(list) {
  let added = 0;
  for (const t of list) {
    if (!state.targets.some((x) => x.path === t.path)) {
      state.targets.push({ ...t, appliedId: null });
      added++;
    }
  }
  if (list.length) {
    const kind = list[0].kind;
    if (kind !== state.mode) setMode(kind);
    if (!activeTarget() || added) state.activePath = list[0].path;
  }
  saveTargets();
  renderPanel();
  return added;
}

function removeTarget(path) {
  state.targets = state.targets.filter((t) => t.path !== path);
  if (state.activePath === path) state.activePath = visibleTargets()[0]?.path ?? null;
  saveTargets();
  renderPanel();
}

function moveTarget(delta) {
  const list = visibleTargets();
  if (!list.length) return;
  const i = list.findIndex((t) => t.path === state.activePath);
  state.activePath = list[(i + delta + list.length) % list.length].path;
  renderPanel();
}

let previewToken = 0;
async function renderPanel() {
  const box = $("targets");
  box.innerHTML = "";
  for (const t of visibleTargets()) {
    const el = document.createElement("div");
    el.className = "target" + (t.path === state.activePath ? " active" : "");
    el.title = `${t.path}\nDouble-click to show in Finder`;
    el.innerHTML = `<img class="thumb" src="${PLACEHOLDER[t.kind]}" alt="" />
      <span class="name"></span>
      ${t.appliedId ? `<span class="check">✓</span>` : ""}
      <button class="x" title="Remove from list">✕</button>`;
    el.querySelector(".name").textContent = t.name;
    if (t.appliedId) thumb(t.appliedId, t.kind).then((u) => (el.querySelector(".thumb").src = u)).catch(() => {});
    el.addEventListener("click", () => {
      state.activePath = t.path;
      renderPanel();
    });
    el.addEventListener("dblclick", () => invoke("reveal", { path: t.path }));
    el.querySelector(".x").addEventListener("click", (ev) => {
      ev.stopPropagation();
      removeTarget(t.path);
    });
    box.appendChild(el);
  }
  box.querySelector(".active")?.scrollIntoView({ inline: "nearest", block: "nearest" });

  const target = activeTarget();
  const item = selectedItem();
  const showPreview = !!(target || item);
  $("stage").classList.toggle("has-preview", showPreview);
  $("dropHint").hidden = showPreview;
  $("preview").hidden = !showPreview;
  if (!showPreview) return;

  const noun = state.mode === "app" ? "an app" : "a folder";
  $("previewName").textContent = target ? target.name : `Now choose ${noun} ↑`;
  $("applyBtn").disabled = !(target && item);
  $("applyBtn").title = !item ? "Pick artwork on the left first" : !target ? `Choose ${noun} first` : "Apply (Return)";
  const count = visibleTargets().length;
  $("applyAllBtn").hidden = !(item && count > 1);
  $("applyAllBtn").textContent = `apply to all ${count}`;
  $("resetBtn").hidden = !target;

  const img = $("previewImg");
  const id = item?.id ?? target?.appliedId;
  const shape = target?.kind ?? state.mode;
  const token = ++previewToken;
  const editing = !!(state.edit && item && state.edit.id === item.id);
  $("adjustBtn").hidden = !item || editing;
  document.querySelector(".links").hidden = editing;
  $("adjust").hidden = !editing;
  img.classList.toggle("editing", editing);
  if (editing) {
    syncAdjustControls();
    return drawLive();
  }
  if (!id) {
    img.src = PLACEHOLDER[shape];
    return;
  }
  try {
    const url = await thumb(id, shape, 512);
    if (token === previewToken) img.src = url;
  } catch (e) {
    toast(String(e), { error: true });
  }
}

// ------------------------------------------------------------ ✥ adjust picture (zoom, move, show whole)

const DEFAULT_FRAME = { zoom: 1, x: 0.5, y: 0.5, fit: false };
const clampFrame = (f) => ({ zoom: Math.min(4, Math.max(0.5, f.zoom)), x: Math.min(1, Math.max(0, f.x)), y: Math.min(1, Math.max(0, f.y)), fit: !!f.fit });
let liveBusy = false, livePending = false, saveTimer = null;

function startEdit() {
  const item = selectedItem();
  if (!item) return;
  state.edit = { id: item.id, fr: { ...DEFAULT_FRAME, ...(item.framing || {}) } };
  renderPanel();
}

function syncAdjustControls() {
  const f = state.edit.fr;
  $("zoom").value = f.zoom;
  $("fitWhole").classList.toggle("on", f.fit);
}

// draws the preview with the framing being adjusted; never more than one drawing at a time
async function drawLive() {
  if (!state.edit) return;
  if (liveBusy) { livePending = true; return; }
  liveBusy = true;
  const { id, fr } = state.edit;
  const shape = activeTarget()?.kind ?? state.mode;
  try {
    const url = await invoke("render_preview", { id, size: 512, shape, framing: fr });
    if (state.edit && state.edit.id === id) $("previewImg").src = url;
  } catch (e) {
    toast(String(e), { error: true });
  }
  liveBusy = false;
  if (livePending) { livePending = false; drawLive(); }
}

function frameChanged() {
  state.edit.fr = clampFrame(state.edit.fr);
  syncAdjustControls();
  drawLive();
  clearTimeout(saveTimer);
  saveTimer = setTimeout(saveFraming, 400);
}

async function saveFraming() {
  clearTimeout(saveTimer);
  if (!state.edit) return;
  const { id, fr } = state.edit;
  const item = state.items.find((x) => x.id === id);
  if (item && JSON.stringify(item.framing) === JSON.stringify(fr)) return;
  const saved = await invoke("set_framing", { id, framing: fr });
  if (item) item.framing = saved;
  // the gallery tile and previews of this picture are drawn again with the new framing
  for (const k of [...state.thumbs.keys()]) if (k.startsWith(id + "|")) state.thumbs.delete(k);
  const card = [...document.querySelectorAll(".card")].find((c) => c.dataset.id === id);
  const cimg = card?.querySelector("img");
  if (cimg) thumb(id, state.mode).then((u) => (cimg.src = u)).catch(() => {});
}

async function endEdit() {
  if (!state.edit) return;
  await saveFraming();
  state.edit = null;
  renderPanel();
}

$("adjustBtn").addEventListener("click", startEdit);
$("doneFrame").addEventListener("click", endEdit);
$("resetFrame").addEventListener("click", () => { state.edit.fr = { ...DEFAULT_FRAME }; frameChanged(); });
$("fitWhole").addEventListener("click", () => { const f = state.edit.fr; f.fit = !f.fit; f.zoom = 1; frameChanged(); });
$("zoom").addEventListener("input", (e) => { state.edit.fr.zoom = Number(e.target.value); frameChanged(); });

// drag the picture: the share of the panel you drag is how far the picture moves
(() => {
  const img = $("previewImg");
  let start = null;
  img.addEventListener("pointerdown", (e) => {
    if (!state.edit) return;
    img.setPointerCapture(e.pointerId);
    start = { x: e.clientX, y: e.clientY, fr: { ...state.edit.fr } };
  });
  img.addEventListener("pointermove", (e) => {
    if (!state.edit || !start) return;
    const app = (activeTarget()?.kind ?? state.mode) === "app";
    const panelW = img.clientWidth * (app ? 0.8 : 0.875), panelH = img.clientHeight * (app ? 0.8 : 0.59);
    const z = Math.max(1, start.fr.zoom);
    state.edit.fr.x = start.fr.x - (e.clientX - start.x) / (panelW * z);
    state.edit.fr.y = start.fr.y - (e.clientY - start.y) / (panelH * z);
    frameChanged();
  });
  const stop = () => (start = null);
  img.addEventListener("pointerup", stop);
  img.addEventListener("pointercancel", stop);
  img.addEventListener("wheel", (e) => {
    if (!state.edit) return;
    e.preventDefault();
    state.edit.fr.zoom *= Math.exp(-e.deltaY * 0.0025);
    frameChanged();
  }, { passive: false });
})();

// ------------------------------------------------------------ apply / undo

async function applyIcon(id, paths) {
  const results = await invoke("apply_icon", { id, folders: paths });
  for (const r of results) {
    const t = state.targets.find((x) => x.path === r.path);
    if (t && r.ok) t.appliedId = id;
  }
  return results;
}

async function apply(paths) {
  const id = state.selected;
  if (!id || !paths.length) return;
  await saveFraming(); // ✥ use the framing being adjusted
  const before = paths.map((p) => ({ path: p, prevId: state.targets.find((t) => t.path === p)?.appliedId ?? null }));
  $("applyBtn").disabled = true;
  try {
    const results = await applyIcon(id, paths);
    const ok = results.filter((r) => r.ok).map((r) => r.path);
    const failed = results.filter((r) => !r.ok);
    state.lastAction = before.filter((b) => ok.includes(b.path));
    if (failed.length) toast(failed.map((f) => f.error).join("\n"), { error: true });
    else {
      const what = state.mode === "app" ? "app" : "folder";
      toast(ok.length === 1 ? `Done! ${what === "app" ? "Click “refresh Dock” if it's in your Dock." : "Check Finder ✨"}` : `Restyled ${ok.length} ${what}s ✨`, { undo: true });
    }
    // Move on to the next target that hasn't been styled yet, like a queue.
    const next = visibleTargets().find((t) => !t.appliedId);
    if (next && paths.length === 1) state.activePath = next.path;
    saveTargets();
  } catch (e) {
    toast(String(e), { error: true });
  }
  renderPanel();
}

async function undo() {
  const action = state.lastAction;
  if (!action?.length) return;
  state.lastAction = null;
  try {
    const resets = action.filter((a) => !a.prevId).map((a) => a.path);
    if (resets.length) {
      await invoke("reset_icon", { folders: resets });
      resets.forEach((p) => {
        const t = state.targets.find((x) => x.path === p);
        if (t) t.appliedId = null;
      });
    }
    for (const a of action.filter((a) => a.prevId)) await applyIcon(a.prevId, [a.path]);
    toast("Undone");
  } catch (e) {
    toast(String(e), { error: true });
  }
  saveTargets();
  renderPanel();
}

function applyToActive() {
  const t = activeTarget();
  if (t) apply([t.path]);
}

$("applyBtn").addEventListener("click", applyToActive);
$("applyAllBtn").addEventListener("click", () => apply(visibleTargets().map((t) => t.path)));
$("toastUndo").addEventListener("click", undo);
$("dockBtn").addEventListener("click", () => invoke("refresh_dock"));

$("resetBtn").addEventListener("click", async () => {
  const t = activeTarget();
  if (!t) return;
  const [r] = await invoke("reset_icon", { folders: [t.path] });
  if (r.ok) {
    state.lastAction = [{ path: t.path, prevId: t.appliedId }].filter((a) => a.prevId);
    t.appliedId = null;
    toast(`Restored ${t.name}`, { undo: !!state.lastAction.length });
    saveTargets();
  } else toast(r.error, { error: true });
  renderPanel();
});

// ------------------------------------------------------------ adding targets

async function browse() {
  addTargets(await invoke(state.mode === "app" ? "pick_apps" : "pick_folders"));
}
$("browse").addEventListener("click", browse);
$("stage").addEventListener("click", () => {
  if (!$("dropHint").hidden) browse();
});

$("quickAdd").addEventListener("click", async () => {
  if (state.mode === "app") return $("picker").hidden ? openPicker() : closePicker();
  try {
    const n = addTargets(await invoke("desktop_folders"));
    toast(n ? `Added ${n} Desktop folder${n > 1 ? "s" : ""}` : "No new folders on your Desktop");
  } catch (e) {
    toast(String(e), { error: true });
  }
});

// App picker: a searchable list of everything in /Applications.
let pickerHl = 0;
async function openPicker() {
  state.apps ??= await invoke("list_apps");
  $("picker").hidden = false;
  $("pickerSearch").value = "";
  pickerHl = 0;
  renderPicker();
  $("pickerSearch").focus();
}
function closePicker() {
  $("picker").hidden = true;
}
function pickerMatches() {
  const q = $("pickerSearch").value.trim().toLowerCase();
  return (state.apps ?? []).filter((a) => a.name.toLowerCase().includes(q));
}
function renderPicker() {
  const ul = $("pickerList");
  ul.innerHTML = "";
  pickerMatches().forEach((a, i) => {
    const li = document.createElement("li");
    li.className = i === pickerHl ? "hl" : "";
    li.textContent = a.name;
    if (state.targets.some((t) => t.path === a.path)) {
      const s = document.createElement("span");
      s.className = "added";
      s.textContent = "added";
      li.appendChild(s);
    }
    li.addEventListener("click", () => {
      addTargets([a]);
      closePicker();
    });
    ul.appendChild(li);
  });
  ul.querySelector(".hl")?.scrollIntoView({ block: "nearest" });
}
$("pickerSearch").addEventListener("input", () => {
  pickerHl = 0;
  renderPicker();
});
$("pickerSearch").addEventListener("keydown", (e) => {
  const list = pickerMatches();
  if (e.key === "ArrowDown") pickerHl = Math.min(pickerHl + 1, list.length - 1);
  else if (e.key === "ArrowUp") pickerHl = Math.max(pickerHl - 1, 0);
  else if (e.key === "Enter" && list[pickerHl]) {
    addTargets([list[pickerHl]]);
    closePicker();
    return;
  } else if (e.key === "Escape") return closePicker();
  else return;
  e.preventDefault();
  renderPicker();
});

// ------------------------------------------------------------ importing images

async function importImages(paths) {
  if (!paths.length) return;
  try {
    const added = await invoke("import_images", { paths });
    await loadItems();
    if (added.length) {
      if (state.tab === "preset" || state.tab === "fav") $("tabs").querySelector('[data-tab="all"]').click();
      select(added[0].id);
      toast(`Added ${added.length} image${added.length > 1 ? "s" : ""}`);
    }
  } catch (e) {
    toast(String(e), { error: true });
  }
}

$("addImages").addEventListener("click", async () => importImages(await invoke("pick_images")));

// ------------------------------------------------------------ drag & drop (native paths)

window.__TAURI__.webview.getCurrentWebview().onDragDropEvent(async (event) => {
  const { type } = event.payload;
  $("dropOverlay").classList.toggle("show", type === "enter" || type === "over");
  if (type !== "drop") return;
  const { folders, images } = await invoke("classify_paths", { paths: event.payload.paths });
  if (folders.length) addTargets(folders);
  await importImages(images);
  if (!folders.length && !images.length) toast("Drop folders, apps or image files", { error: true });
});

// ------------------------------------------------------------ keyboard

document.addEventListener("keydown", (e) => {
  if (state.edit && e.target.tagName !== "INPUT") {
    const f = state.edit.fr, step = e.shiftKey ? 0.05 : 0.01;
    const keys = { ArrowLeft: () => (f.x += step), ArrowRight: () => (f.x -= step), ArrowUp: () => (f.y += step), ArrowDown: () => (f.y -= step),
                   "+": () => (f.zoom *= 1.05), "=": () => (f.zoom *= 1.05), "-": () => (f.zoom /= 1.05),
                   Escape: () => endEdit(), Enter: () => endEdit() };
    if (keys[e.key]) { e.preventDefault(); keys[e.key](); if (state.edit) frameChanged(); return; }
  }
  if (e.target.tagName === "INPUT") return;
  if (!$("settings").hidden) {
    if (e.key === "Escape") closeSettings();
    return;
  }
  const cmd = e.metaKey || e.ctrlKey;
  if (cmd && e.key.toLowerCase() === "z") undo();
  else if (cmd && e.key.toLowerCase() === "o") $("addImages").click();
  else if (cmd) return;
  else if (e.key === "ArrowRight") moveSelection(1);
  else if (e.key === "ArrowLeft") moveSelection(-1);
  else if (e.key === "ArrowDown") moveTarget(1);
  else if (e.key === "ArrowUp") moveTarget(-1);
  else if (e.key === "Enter") applyToActive();
  else if (e.key.toLowerCase() === "s") $("shuffle").click();
  else if (e.key === "Escape") closePicker();
  else return;
  e.preventDefault();
});

// ------------------------------------------------------------ 🎁 updates (Settings → Updates)

const up = { info: null, dmg: null, busy: false };
const fmtMB = (n) => (n / 1e6).toFixed(1) + " MB";

function updStatus(msg, err = false) {
  $("updStatus").textContent = msg || "";
  $("updStatus").classList.toggle("err", err);
}

function showUpdate(info) {
  up.info = info;
  $("updateDot").hidden = !(info && info.newer);
  if (!info) return;
  if (!info.newer) {
    $("updateBox").hidden = true;
    updStatus(`You're up to date (latest is ${info.version || info.current}).`);
    return;
  }
  $("updateBox").hidden = false;
  $("updName").textContent = `${info.name} is ready`;
  $("updNotes").textContent = info.notes || "No release notes.";
  $("downloadBtn").hidden = !!up.dmg;
  $("installBtn").hidden = !up.dmg;
  $("downloadBtn").disabled = !info.dmg;
  updStatus(info.dmg ? `Download size: ${fmtMB(info.dmg.size)}` : "This release has no DMG attached: use the release page.");
}

async function checkUpdates(auto = false) {
  if (up.busy) return;
  up.busy = true;
  if (!auto) updStatus("Checking GitHub…");
  try {
    const info = await invoke("update_check", { auto });
    if (info) {
      showUpdate(info);
      if (auto && info.newer) toast(`ProtoArt Fold ${info.version} is available. Open Settings to update.`);
    }
  } catch (e) {
    if (!auto) updStatus(String(e), true);
  }
  up.busy = false;
}

$("checkBtn").addEventListener("click", () => checkUpdates(false));
$("pageBtn").addEventListener("click", () => invoke("update_open_page"));
$("autoCheck").addEventListener("change", (e) => invoke("set_auto_check", { on: e.target.checked }));

$("downloadBtn").addEventListener("click", async () => {
  if (up.busy) return;
  up.busy = true;
  $("downloadBtn").disabled = true;
  $("meter").hidden = false;
  updStatus("Downloading and checking…");
  try {
    const r = await invoke("update_download");
    up.dmg = r.path;
    updStatus("Downloaded and verified ✓ ProtoArt Fold will close, update and open again.");
    $("downloadBtn").hidden = true;
    $("installBtn").hidden = false;
  } catch (e) {
    updStatus(String(e), true);
    $("downloadBtn").disabled = false;
  }
  $("meter").hidden = true;
  up.busy = false;
});

window.__TAURI__.event.listen("update-progress", ({ payload }) => {
  const pct = payload.total ? Math.min(100, (payload.got / payload.total) * 100) : 0;
  $("meterFill").style.width = pct + "%";
  updStatus(`Downloading… ${fmtMB(payload.got)}${payload.total ? " of " + fmtMB(payload.total) : ""}`);
});

$("installBtn").addEventListener("click", async () => {
  if (!up.dmg) return;
  $("installBtn").disabled = true;
  updStatus("Installing… (copying the new version, this takes a few seconds)");
  try {
    const r = await invoke("update_install", { path: up.dmg });
    if (r.installing) return updStatus("Restarting into the new version…");
    const why = {
      "not-installed": "ProtoArt Fold isn't running from Applications, so the installer was opened: drag ProtoArt Fold onto Applications.",
      "no-permission": "ProtoArt Fold can't replace itself here, so the installer was opened: drag ProtoArt Fold onto Applications.",
      "disk-full": "Your Mac is out of space. Free some space (empty the Bin), then press Install again.",
      damaged: "The download was damaged and has been deleted. Press Check now, then Download again.",
    };
    updStatus(why[r.reason] || "The installer was opened.", r.reason === "damaged" || r.reason === "disk-full");
    if (r.reason === "damaged") {
      up.dmg = null;
      $("installBtn").hidden = true;
      $("downloadBtn").hidden = false;
      $("downloadBtn").disabled = false;
    }
  } catch (e) {
    updStatus(String(e), true);
  }
  $("installBtn").disabled = false;
});

async function openSettings() {
  const info = await invoke("app_info");
  $("curVersion").textContent = "v" + info.version;
  $("autoCheck").checked = info.settings.autoCheck === true;
  $("settings").hidden = false;
  if (up.info) showUpdate(up.info);
}
function closeSettings() {
  $("settings").hidden = true;
}
$("settingsBtn").addEventListener("click", openSettings);
$("closeSettings").addEventListener("click", closeSettings);
$("settings").addEventListener("click", (e) => {
  if (e.target === $("settings")) closeSettings();
});

// ♥ donation buttons (Settings → Support ProtoArt); the app opens only its two fixed links
document.querySelectorAll("[data-support]").forEach((b) =>
  b.addEventListener("click", () => invoke("open_support", { which: b.dataset.support }))
);
$("supportLink").addEventListener("click", () => {
  openSettings().then(() => document.querySelector("[data-support]")?.scrollIntoView({ block: "center" }));
});

// Asked once, like Protoart Studio: nothing goes online until the person says yes.
async function answerAsk(on) {
  $("askUpdates").hidden = true;
  await invoke("set_auto_check", { on });
  if (on) checkUpdates(true);
}
$("askYes").addEventListener("click", () => answerAsk(true));
$("askNo").addEventListener("click", () => answerAsk(false));

// ------------------------------------------------------------ start

// ⏱ startup: the window stays hidden until the interface has drawn (Rust shows it after 4 s at the latest)
const logStep = (step) => invoke("ui_ready", { step }).catch(() => {});
// Show the window as soon as the interface is laid out. (Don't wait for a frame: macOS doesn't draw a hidden window,
// so a "drawn" signal would never come until the window is shown.) The first frame after showing is logged too.
const shown = () => {
  logStep("interface ready");
  requestAnimationFrame(() => requestAnimationFrame(() => logStep("interface drawn")));
};
logStep("page loaded");

(async () => {
  // Draw the window first (panels, tabs, empty slots), then fill it in: nothing slow can hold up the window.
  state.loading = true;
  renderGrid();
  renderPanel();
  shown();
  const [targets, items] = await Promise.all([invoke("saved_targets"), invoke("list_items")]);
  state.loading = false;
  state.targets = targets.map((t) => ({ ...t, kind: t.kind === "app" ? "app" : "folder" }));
  state.activePath = visibleTargets()[0]?.path ?? null;
  state.items = items;
  logStep("library and saved folders read");
  renderGrid();
  renderPanel();
  const info = await invoke("app_info");
  if (info.settings.autoCheck == null) setTimeout(() => ($("askUpdates").hidden = false), 1500);
  else checkUpdates(true);
})();
