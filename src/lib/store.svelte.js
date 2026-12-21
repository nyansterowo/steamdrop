import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { open } from "@tauri-apps/plugin-dialog";
import { enable as enableAutostart } from "@tauri-apps/plugin-autostart";
import { t as tr } from "./i18n.svelte.js";

export const app = $state({
  me: null,
  net: { ok: false, text: "" },
  dir: "",
  defaultDir: "",
  version: "",
  panel: null,
  friends: [],
  avatars: {},
  selected: null,
  search: "",
  files: [],
  drag: false,
  asks: [],
  transfers: [],
  log: [],
  history: loadHistory(),
  unseen: 0,
  tray: localStorage.getItem("tray") !== "0",
  openOnSend: localStorage.getItem("openOnSend") !== "0",
  openOnRecv: localStorage.getItem("openOnRecv") !== "0",
  ping: null,
});

const requested = new Set();

function loadHistory() {
  try {
    return JSON.parse(localStorage.getItem("history") ?? "[]");
  } catch {
    return [];
  }
}

function saveHistory() {
  localStorage.setItem("history", JSON.stringify(app.history));
}

export function clearHistory() {
  app.history = [];
  saveHistory();
}

function syncTray() {
  return invoke("set_tray", { on: app.tray }).catch(() => {});
}

export function syncTexts() {
  const keys = ["tray.open", "tray.quit", "toast.one", "toast.many", "toast.accept", "toast.decline"];
  return invoke("set_texts", { texts: Object.fromEntries(keys.map(k => [k, tr(k)])) }).catch(() => {});
}

export function setTray(on) {
  app.tray = on;
  localStorage.setItem("tray", on ? "1" : "0");
  syncTray();
}

export function setOpenOnSend(on) {
  app.openOnSend = on;
  localStorage.setItem("openOnSend", on ? "1" : "0");
}

export function setOpenOnRecv(on) {
  app.openOnRecv = on;
  localStorage.setItem("openOnRecv", on ? "1" : "0");
}

function showHistory() {
  app.panel = "history";
  app.unseen = 0;
}

export function togglePanel(name) {
  app.panel = app.panel === name ? null : name;
  if (app.panel === "history") app.unseen = 0;
}

export function human(n) {
  if (n >= 1024 ** 3) return (n / 1024 ** 3).toFixed(2) + " " + tr("unit.gb");
  if (n >= 1024 ** 2) return (n / 1024 ** 2).toFixed(1) + " " + tr("unit.mb");
  if (n >= 1024) return Math.round(n / 1024) + " " + tr("unit.kb");
  return n + " " + tr("unit.b");
}

export function eta(left, speed) {
  if (speed < 1) return tr("eta.calc");
  const s = Math.floor(left / speed);
  const pad = v => String(v).padStart(2, "0");
  const time = s >= 3600 ? tr("eta.hm", { h: Math.floor(s / 3600), m: pad(Math.floor((s % 3600) / 60)) }) : `${Math.floor(s / 60)}:${pad(s % 60)}`;
  return tr("eta.left", { t: time });
}

export const netPhase = () => (app.net.ok ? "ok" : app.net.text ? "err" : "wait");

export const isLive = t => t.state === "active" || t.state === "wait";

const keyOf = m => (m.out ? "o" + m.id : "i" + m.peer + ":" + m.id);

function pushLog(text) {
  const d = new Date();
  const time = [d.getHours(), d.getMinutes(), d.getSeconds()].map(v => String(v).padStart(2, "0")).join(":");
  app.log.push({ time, text });
  if (app.log.length > 200) app.log.shift();
}

function addTransfer(t) {
  t.key = keyOf(t);
  app.transfers = [t, ...app.transfers.filter(x => x.key !== t.key)];
  return app.transfers[0];
}

function findTransfer(m) {
  const key = keyOf(m);
  return app.transfers.find(t => t.key === key);
}

function rgbaToUrl(buf) {
  const px = new Uint8ClampedArray(buf);
  const size = Math.round(Math.sqrt(px.length / 4));
  if (!size) return null;
  const c = document.createElement("canvas");
  c.width = c.height = size;
  c.getContext("2d").putImageData(new ImageData(px, size, size), 0, 0);
  return c.toDataURL();
}

async function loadAvatar(id) {
  if (requested.has(id)) return;
  requested.add(id);
  try {
    const url = rgbaToUrl(await invoke("avatar", { id }));
    if (url) app.avatars[id] = url;
    else requested.delete(id);
  } catch {
    requested.delete(id);
  }
}

async function refreshFriends() {
  app.friends = await invoke("friends");
  for (const f of app.friends) loadAvatar(f.id);
  if (app.me) loadAvatar(app.me.id);
}

const handlers = {
  net(m) {
    app.net = { ok: m.ok, text: m.text };
  },
  log(m) {
    pushLog(m.text);
  },
  ask(m) {
    app.asks = [...app.asks.filter(a => !(a.peer === m.peer && a.id === m.id)), m];
    loadAvatar(m.peer);
  },
  openFiles(m) {
    addFiles(m.paths);
  },
  hidden() {
    app.selected = null;
    app.panel = null;
    app.search = "";
    app.files = [];
  },
  toastAnswer(m) {
    for (const a of app.asks.filter(a => a.peer === m.peer && m.ids.includes(a.id))) settle(a, m.accept);
  },
  askGone(m) {
    app.asks = app.asks.filter(a => !(a.peer === m.peer && a.id === m.id));
  },
  progress(m) {
    let t = findTransfer(m);
    if (!t) {
      if (m.out) return;
      t = addTransfer({ out: false, id: m.id, peer: m.peer, who: m.who, name: m.name, total: m.total, pos: 0, speed: 0, state: "active", text: "", textKey: null });
    }
    t.pos = m.pos;
    t.total = m.total;
    t.speed = m.speed;
    if (m.pos >= m.total) {
      t.state = "wait";
      t.textKey = t.out ? "card.verifyOut" : "card.verifyIn";
    } else {
      t.state = "active";
    }
  },
  finished(m) {
    const t = findTransfer(m);
    if (!t) return;
    t.state = m.ok ? "done" : "fail";
    t.text = m.text;
    t.textKey = null;
    if (m.ok) t.pos = t.total;
    app.history = [{ key: t.key + ":" + Date.now(), out: t.out, peer: t.peer, who: t.who, name: t.name, size: t.total, ok: m.ok, text: m.text, at: Date.now(), path: m.path || t.path || "" }, ...app.history].slice(0, 300);
    saveHistory();
    if (app.panel !== "history") app.unseen++;
    app.transfers = app.transfers.filter(x => x.key !== t.key);
    const label = t.out ? `"${t.name}" -> ${t.who}` : `"${t.name}" <- ${t.who}`;
    pushLog(m.ok ? `${label}: ${m.text}` : `${label}: failed: ${m.text}`);
  },
};

export async function start() {
  await listen("sd", e => handlers[e.payload.t]?.(e.payload));
  let init;
  while (!init) {
    init = await invoke("init").catch(() => null);
    if (!init) await new Promise(r => setTimeout(r, 500));
  }
  app.me = init.me;
  app.net = init.net;
  app.dir = init.dir;
  app.files = init.files ?? [];
  app.defaultDir = init.dir;
  app.version = init.version;
  await syncTray();
  await syncTexts();
  if (!localStorage.getItem("autostartInit")) {
    try {
      await enableAutostart();
      localStorage.setItem("autostartInit", "1");
    } catch {}
  }
  requestAnimationFrame(() => invoke("ui_ready", { show: !(init.autostart && app.tray), minimized: init.autostart }));
  const savedDir = localStorage.getItem("dir");
  if (savedDir) {
    try {
      app.dir = await invoke("set_dir", { path: savedDir });
    } catch {
      localStorage.removeItem("dir");
    }
  }
  pushLog(`Received files folder: ${app.dir}`);
  await refreshFriends();
  setInterval(refreshFriends, 4000);
  refreshPing();
  setInterval(refreshPing, 5000);
  window.addEventListener("keydown", onPaste);

  await getCurrentWebview().onDragDropEvent(e => {
    const p = e.payload;
    if (p.type === "enter" || p.type === "over") app.drag = true;
    else if (p.type === "leave") app.drag = false;
    else if (p.type === "drop") {
      app.drag = false;
      if (p.paths?.length) addFiles(p.paths);
    }
  });
}

async function refreshPing() {
  app.ping = app.net.ok ? await invoke("ping").catch(() => null) : null;
}

function stamp() {
  const d = new Date();
  const p = n => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())} ${p(d.getHours())}-${p(d.getMinutes())}-${p(d.getSeconds())}`;
}

async function onPaste(e) {
  if (!(e.ctrlKey || e.metaKey) || e.code !== "KeyV" || e.shiftKey || e.altKey) return;
  if (!app.selected || app.panel || e.target?.closest?.("input, textarea, [contenteditable=true]")) return;
  e.preventDefault();
  const paths = await invoke("clipboard_paste", { stem: `Screenshot ${stamp()}` }).catch(err => {
    pushLog(`Paste failed: ${err}`);
    return [];
  });
  if (paths.length) await addFiles(paths);
}

export async function addFiles(paths) {
  const r = await invoke("stat_files", { paths });
  for (const e of r.errors) pushLog(`Skipped: ${e}`);
  const have = new Set(app.files.map(f => f.path));
  app.files = [...app.files, ...r.files.filter(f => !have.has(f.path))];
}

export async function pickFiles() {
  const paths = await open({ multiple: true, directory: false, title: tr("dialog.title") });
  if (paths?.length) await addFiles(paths);
}

export function removeFile(path) {
  app.files = app.files.filter(f => f.path !== path);
}

export function clearFiles() {
  app.files = [];
}

export async function sendFiles() {
  if (!app.selected || !app.files.length) return;
  const files = app.files;
  app.files = [];
  if (app.openOnSend) showHistory();
  for (const f of files) {
    try {
      const t = await invoke("send", { peer: app.selected, path: f.path });
      addTransfer({ out: true, ...t, pos: 0, speed: 0, state: "wait", text: "", textKey: "card.waitAccept" });
    } catch (e) {
      pushLog(`Send failed: ${f.name}: ${e}`);
    }
  }
}

function settle(a, accept) {
  app.asks = app.asks.filter(x => !(x.peer === a.peer && x.id === a.id));
  if (accept) {
    if (app.openOnRecv) showHistory();
    addTransfer({ out: false, id: a.id, peer: a.peer, who: a.who, name: a.name, total: a.size, pos: 0, speed: 0, state: "wait", text: "", textKey: "card.connecting" });
  }
}

export function answer(a, accept) {
  settle(a, accept);
  invoke("answer", { peer: a.peer, id: a.id, accept });
}

export function cancelOrClose(t) {
  if (isLive(t)) invoke("cancel", { out: t.out, peer: t.peer, id: t.id });
  else app.transfers = app.transfers.filter(x => x.key !== t.key);
}

export function clearLog() {
  app.log.length = 0;
}

export async function reveal(path) {
  try {
    await invoke("reveal", { path });
  } catch (e) {
    pushLog(String(e));
  }
}

export function openDir() {
  invoke("open_dir");
}

export async function setDir(path) {
  try {
    app.dir = await invoke("set_dir", { path });
    if (path === app.defaultDir) localStorage.removeItem("dir");
    else localStorage.setItem("dir", app.dir);
    pushLog(`Received files folder changed: ${app.dir}`);
  } catch (e) {
    pushLog(String(e));
  }
}

export async function pickDir() {
  const path = await open({ directory: true, multiple: false, defaultPath: app.dir, title: tr("set.pickDir") });
  if (path) await setDir(path);
}
