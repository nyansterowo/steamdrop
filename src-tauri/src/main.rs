#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod net;
#[cfg(windows)]
mod toast;
mod transfer;

use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Sender};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use serde_json::{json, Value};
use steamworks::{Client, FriendFlags, FriendState, SteamId};
use tauri::ipc::Response;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, State, UserAttentionType, WindowEvent, Wry};

#[cfg(windows)]
fn known_downloads() -> Option<PathBuf> {
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;
    #[repr(C)]
    struct Guid(u32, u16, u16, [u8; 8]);
    #[link(name = "shell32")]
    unsafe extern "system" {
        fn SHGetKnownFolderPath(id: *const Guid, flags: u32, token: isize, out: *mut *mut u16) -> i32;
    }
    #[link(name = "ole32")]
    unsafe extern "system" {
        fn CoTaskMemFree(p: *mut core::ffi::c_void);
    }
    let id = Guid(0x374de290, 0x123f, 0x4565, [0x91, 0x64, 0x39, 0xc4, 0x92, 0x5e, 0x46, 0x7b]);
    unsafe {
        let mut p: *mut u16 = std::ptr::null_mut();
        if SHGetKnownFolderPath(&id, 0, 0, &mut p) != 0 || p.is_null() {
            return None;
        }
        let len = (0..).take_while(|&i| *p.add(i) != 0).count();
        let path = PathBuf::from(OsString::from_wide(std::slice::from_raw_parts(p, len)));
        CoTaskMemFree(p.cast());
        Some(path)
    }
}

fn downloads_dir() -> PathBuf {
    #[cfg(windows)]
    if let Some(p) = known_downloads() {
        return p;
    }
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(|h| PathBuf::from(h).join("Downloads"))
        .unwrap_or_else(|| PathBuf::from("."))
}

#[cfg(windows)]
mod win_icon {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn LoadImageW(inst: isize, name: *const u16, ty: u32, cx: i32, cy: i32, flags: u32) -> isize;
        fn SendMessageW(hwnd: isize, msg: u32, w: usize, l: isize) -> isize;
        fn GetSystemMetrics(i: i32) -> i32;
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetModuleHandleW(name: *const u16) -> isize;
    }

    pub fn apply(hwnd: isize) {
        unsafe {
            let inst = GetModuleHandleW(std::ptr::null());
            let id = 32512usize as *const u16;
            for (kind, cx, cy) in [(1usize, 11, 12), (0usize, 49, 50)] {
                let icon = LoadImageW(inst, id, 1, GetSystemMetrics(cx), GetSystemMetrics(cy), 0);
                if icon != 0 {
                    SendMessageW(hwnd, 0x80, kind, icon);
                }
            }
        }
    }
}

use net::{Cmd, UiMsg};
use transfer::{human, new_id, Event};

struct Shared {
    client: Arc<Client>,
    me_id: u64,
    cmd: Sender<Cmd>,
    dir: Mutex<PathBuf>,
    files: Vec<(PathBuf, u64)>,
    net: Mutex<(bool, String)>,
    tray: AtomicBool,
    autostart: bool,
    texts: Mutex<HashMap<String, String>>,
    ready: AtomicBool,
    pending: Mutex<HashMap<u64, Vec<(u64, String)>>>,
    marks: Mutex<HashMap<u64, String>>,
    tag_note: Mutex<Option<&'static str>>,
    known: Mutex<HashSet<u64>>,
    known_path: PathBuf,
    alive: Mutex<HashMap<u64, Instant>>,
    pinged: Mutex<HashMap<u64, Instant>>,
}

const PING_EVERY: Duration = Duration::from_secs(60);
const ALIVE_FOR: Duration = Duration::from_secs(150);

impl Shared {
    fn remember(&self, id: u64) {
        let mut k = self.known.lock().unwrap();
        if k.insert(id) {
            let text: String = k.iter().map(|i| format!("{i}\n")).collect();
            if let Some(d) = self.known_path.parent() {
                let _ = std::fs::create_dir_all(d);
            }
            let _ = std::fs::write(&self.known_path, text);
        }
    }

    fn is_alive(&self, id: u64) -> bool {
        self.alive.lock().unwrap().get(&id).is_some_and(|t| t.elapsed() < ALIVE_FOR)
    }

    fn ping_due(&self, id: u64) -> bool {
        let mut p = self.pinged.lock().unwrap();
        if p.get(&id).is_some_and(|t| t.elapsed() < PING_EVERY) {
            return false;
        }
        p.insert(id, Instant::now());
        true
    }
}

struct TrayItems {
    open: MenuItem<Wry>,
    quit: MenuItem<Wry>,
}

fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

#[tauri::command]
fn ui_ready(app: AppHandle, s: State<Shared>, show: bool, minimized: bool) {
    s.ready.store(true, Ordering::Relaxed);
    if let Some(w) = app.get_webview_window("main")
        && show {
            let _ = w.show();
            if minimized {
                let _ = w.minimize();
            } else {
                let _ = w.set_focus();
            }
        }
}

#[tauri::command]
fn set_tray(s: State<Shared>, on: bool) {
    s.tray.store(on, Ordering::Relaxed);
}

#[tauri::command]
fn set_texts(s: State<Shared>, items: State<TrayItems>, texts: HashMap<String, String>) {
    if let Some(v) = texts.get("tray.open") {
        let _ = items.open.set_text(v);
    }
    if let Some(v) = texts.get("tray.quit") {
        let _ = items.quit.set_text(v);
    }
    *s.texts.lock().unwrap() = texts;
}

fn window_shown(app: &AppHandle) -> bool {
    app.get_webview_window("main")
        .map(|w| w.is_visible().unwrap_or(false) && !w.is_minimized().unwrap_or(false))
        .unwrap_or(false)
}

#[cfg(windows)]
fn notify_ask(app: &AppHandle, peer: u64, id: u64, name: String) {
    let s = app.state::<Shared>();
    let first = {
        let mut p = s.pending.lock().unwrap();
        let list = p.entry(peer).or_default();
        list.push((id, name));
        list.len() == 1
    };
    if !first {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(700));
        let s = app.state::<Shared>();
        let Some(batch) = s.pending.lock().unwrap().remove(&peer) else { return };
        let texts = s.texts.lock().unwrap().clone();
        let tx = |k: &str, d: &str| texts.get(k).cloned().unwrap_or_else(|| d.to_string());
        let n = batch.len();
        let line1 = if n == 1 {
            tx("toast.one", "wants to send you a file")
        } else {
            tx("toast.many", "wants to send you files ({n})").replace("{n}", &n.to_string())
        };
        let mut names: Vec<String> = batch.iter().take(3).map(|(_, n)| n.clone()).collect();
        if n > 3 {
            names.push("…".into());
        }
        let ids: Vec<u64> = batch.iter().map(|(id, _)| *id).collect();
        let ask = toast::Ask {
            title: s.name_of(peer),
            line1,
            line2: names.join(", "),
            accept: tx("toast.accept", "Accept"),
            decline: tx("toast.decline", "Decline"),
        };
        let handle = app.clone();
        let res = toast::show(peer, ask, move |action| match action.as_deref() {
            Some(a @ ("accept" | "decline")) => {
                let accept = a == "accept";
                let s = handle.state::<Shared>();
                for id in &ids {
                    let _ = s.cmd.send(Cmd::Answer { peer, id: *id, accept });
                }
                let ids: Vec<String> = ids.iter().map(|i| i.to_string()).collect();
                let _ = handle.emit("sd", json!({ "t": "toastAnswer", "peer": peer.to_string(), "ids": ids, "accept": accept }));
            }
            _ => show_main(&handle),
        });
        if let Err(e) = res {
            let _ = app.emit("sd", json!({ "t": "log", "text": format!("Could not show a notification: {e}") }));
        }
    });
}

impl Shared {
    fn name_of(&self, id: u64) -> String {
        self.client.friends().get_friend(SteamId::from_raw(id)).name()
    }
}

fn parse(s: &str) -> Result<u64, String> {
    s.parse().map_err(|_| format!("bad id: {s}"))
}

fn file_json(p: &Path, size: u64) -> Value {
    json!({
        "path": p.display().to_string(),
        "name": p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
        "size": size,
        "sizeText": human(size),
    })
}

fn read_file(p: PathBuf) -> Result<(PathBuf, u64), String> {
    if !p.is_file() {
        return Err("Only files can be sent (zip a folder first).".to_string());
    }
    let size = std::fs::metadata(&p).map_err(|e| e.to_string())?.len();
    Ok((p, size))
}

#[tauri::command]
fn init(s: State<Shared>) -> Value {
    let net = s.net.lock().unwrap().clone();
    let files: Vec<Value> = s.files.iter().map(|(p, size)| file_json(p, *size)).collect();
    json!({
        "me": { "id": s.me_id.to_string(), "name": s.client.friends().name() },
        "net": { "ok": net.0, "text": net.1 },
        "dir": s.dir.lock().unwrap().display().to_string(),
        "version": env!("CARGO_PKG_VERSION"),
        "files": files,
        "autostart": s.autostart,
    })
}

#[tauri::command]
fn ping() -> Option<i32> {
    use steamworks_sys as sys;
    unsafe {
        let u = sys::SteamAPI_SteamNetworkingUtils_SteamAPI_v004();
        if u.is_null() {
            return None;
        }
        let mut pops = [0 as sys::SteamNetworkingPOPID; 128];
        let n = sys::SteamAPI_ISteamNetworkingUtils_GetPOPList(u, pops.as_mut_ptr(), pops.len() as i32).clamp(0, pops.len() as i32) as usize;
        let direct = pops[..n].iter().map(|&p| sys::SteamAPI_ISteamNetworkingUtils_GetDirectPingToPOP(u, p)).filter(|&ms| ms > 0).min();
        direct.or_else(|| {
            pops[..n]
                .iter()
                .map(|&p| sys::SteamAPI_ISteamNetworkingUtils_GetPingToDataCenter(u, p, std::ptr::null_mut()))
                .filter(|&ms| ms > 0)
                .min()
        })
    }
}

#[tauri::command]
fn clipboard_paste(stem: String) -> Result<Vec<String>, String> {
    #[cfg(windows)]
    {
        use clipboard_win::{formats, get_clipboard, is_format_avail, register_format};
        if is_format_avail(formats::CF_HDROP) {
            return get_clipboard::<Vec<String>, _>(formats::FileList).map_err(|e| e.to_string());
        }
        let stem = transfer::sanitize(&stem);
        let stem = if stem.is_empty() { "Screenshot".to_string() } else { stem };
        let image = match register_format("PNG").map(|f| f.get()).filter(|&f| is_format_avail(f)) {
            Some(png) => get_clipboard::<Vec<u8>, _>(formats::RawData(png)).ok().map(|b| (b, "png")),
            None => None,
        }
        .or_else(|| {
            is_format_avail(formats::CF_BITMAP)
                .then(|| get_clipboard::<Vec<u8>, _>(formats::Bitmap).ok())
                .flatten()
                .map(|b| (b, "bmp"))
        });
        let Some((bytes, ext)) = image.filter(|(b, _)| !b.is_empty()) else { return Ok(Vec::new()) };
        let dir = std::env::temp_dir().join("SteamDrop");
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let path = dir.join(format!("{stem}.{ext}"));
        std::fs::write(&path, bytes).map_err(|e| e.to_string())?;
        Ok(vec![path.display().to_string()])
    }
    #[cfg(not(windows))]
    {
        let _ = stem;
        Ok(Vec::new())
    }
}

use net::MARK_KEY;

fn mark_of(f: &steamworks::Friend) -> Option<Option<String>> {
    if f.game_played().map(|g| g.game.app_id().0) != Some(net::APP_ID) {
        return None;
    }
    let version = f.rich_presence(MARK_KEY).and_then(|v| net::tag_version(&v));
    if version.is_none() {
        unsafe {
            let fr = steamworks_sys::SteamAPI_SteamFriends_v018();
            if !fr.is_null() {
                steamworks_sys::SteamAPI_ISteamFriends_RequestFriendRichPresence(fr, f.id().raw());
            }
        }
    }
    Some(version)
}

#[tauri::command]
fn friends(app: AppHandle, s: State<Shared>) -> Vec<Value> {
    let mut changes: Vec<String> = s.tag_note.lock().unwrap().take().map(str::to_string).into_iter().collect();
    let mut rows: Vec<(u64, String, bool, &str)> = s
        .client
        .friends()
        .get_friends(FriendFlags::IMMEDIATE)
        .into_iter()
        .map(|f| {
            let st = f.state();
            let online = st != FriendState::Offline;
            let mark = mark_of(&f);
            let id = f.id().raw();
            let tagged = matches!(mark, Some(Some(_)));
            if tagged {
                s.remember(id);
            }
            let in_other = online && !tagged && f.game_played().is_some();
            if online && (tagged || (in_other && s.known.lock().unwrap().contains(&id))) && s.ping_due(id) {
                let _ = s.cmd.send(Cmd::Ping(id));
            }
            let alive = in_other && s.is_alive(id);
            {
                let mut marks = s.marks.lock().unwrap();
                let note = match (&mark, f.game_played()) {
                    (Some(Some(ver)), _) => Some(format!("{} has SteamDrop {ver} open", f.name())),
                    (_, Some(g)) if alive => Some(format!("{} has SteamDrop open while playing app {} (answered a direct check)", f.name(), g.game.app_id().0)),
                    (Some(None), _) => Some(format!("{} is in app {} but has no SteamDrop tag (an older SteamDrop or another app)", f.name(), net::APP_ID)),
                    (None, Some(g)) => Some(format!("{} is playing app {} (game id {:#x}), not SteamDrop", f.name(), g.game.app_id().0, g.game.raw())),
                    (None, None) => None,
                };
                match note {
                    Some(n) if marks.get(&id) != Some(&n) => {
                        marks.insert(id, n.clone());
                        changes.push(n);
                    }
                    None => {
                        marks.remove(&id);
                    }
                    _ => {}
                }
            }
            let status = if !online {
                "offline"
            } else if tagged || alive {
                "ready"
            } else if f.game_played().is_some() {
                "game"
            } else if matches!(st, FriendState::Away | FriendState::Snooze) {
                "away"
            } else {
                "online"
            };
            (f.id().raw(), f.name(), online, status)
        })
        .collect();
    for c in changes {
        emit_msg(&app, net::UiMsg::Ev(Event::Log(c)));
    }
    let rank = |r: &(u64, String, bool, &str)| if r.3 == "ready" { 0 } else if r.2 { 1 } else { 2 };
    rows.sort_by(|a, b| rank(a).cmp(&rank(b)).then_with(|| a.1.to_lowercase().cmp(&b.1.to_lowercase())));
    rows.into_iter()
        .map(|(id, name, online, status)| json!({ "id": id.to_string(), "name": name, "online": online, "status": status }))
        .collect()
}

#[tauri::command]
fn avatar(s: State<Shared>, id: String) -> Result<Response, String> {
    let id = parse(&id)?;
    let rgba = s.client.friends().get_friend(SteamId::from_raw(id)).medium_avatar().unwrap_or_default();
    Ok(Response::new(rgba))
}

#[tauri::command]
fn stat_files(paths: Vec<String>) -> Value {
    let mut files = Vec::new();
    let mut errors = Vec::new();
    for p in paths {
        match read_file(PathBuf::from(&p)) {
            Ok((p, size)) => files.push(file_json(&p, size)),
            Err(e) => errors.push(format!("{p}: {e}")),
        }
    }
    json!({ "files": files, "errors": errors })
}

#[tauri::command]
fn send(s: State<Shared>, peer: String, path: String) -> Result<Value, String> {
    let peer = parse(&peer)?;
    let (path, size) = read_file(PathBuf::from(path))?;
    let id = new_id();
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let shown = path.display().to_string();
    s.cmd.send(Cmd::Send { id, peer, path }).map_err(|e| e.to_string())?;
    Ok(json!({ "id": id.to_string(), "peer": peer.to_string(), "who": s.name_of(peer), "name": name, "total": size, "path": shown }))
}

#[tauri::command]
fn answer(s: State<Shared>, peer: String, id: String, accept: bool) -> Result<(), String> {
    let (peer, id) = (parse(&peer)?, parse(&id)?);
    #[cfg(windows)]
    toast::hide_peer(peer);
    s.cmd.send(Cmd::Answer { peer, id, accept }).map_err(|e| e.to_string())
}

#[tauri::command]
fn cancel(s: State<Shared>, out: bool, peer: String, id: String) -> Result<(), String> {
    let id = parse(&id)?;
    let cmd = if out { Cmd::CancelSend(id) } else { Cmd::CancelRecv { peer: parse(&peer)?, id } };
    s.cmd.send(cmd).map_err(|e| e.to_string())
}

#[tauri::command]
fn open_dir(s: State<Shared>) {
    let dir = s.dir.lock().unwrap().clone();
    let _ = std::fs::create_dir_all(&dir);
    let _ = std::process::Command::new("explorer").arg(&dir).spawn();
}

#[tauri::command]
fn reveal(path: String) -> Result<(), String> {
    let p = PathBuf::from(&path);
    if !p.exists() {
        return Err(format!("file not found: {path}"));
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        std::process::Command::new("explorer").raw_arg(format!("/select,\"{}\"", p.display())).spawn().map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command]
fn set_dir(s: State<Shared>, path: String) -> Result<String, String> {
    let dir = PathBuf::from(path);
    std::fs::create_dir_all(&dir).map_err(|e| format!("cannot create the folder {}: {e}", dir.display()))?;
    *s.dir.lock().unwrap() = dir.clone();
    s.cmd.send(Cmd::SetDir(dir.clone())).map_err(|e| e.to_string())?;
    Ok(dir.display().to_string())
}

fn emit_msg(app: &AppHandle, m: UiMsg) {
    let s = app.state::<Shared>();
    let emit = |v: Value| {
        let _ = app.emit("sd", v);
    };
    let e = match m {
        UiMsg::Net(ok, text) => {
            *s.net.lock().unwrap() = (ok, text.clone());
            return emit(json!({ "t": "net", "ok": ok, "text": text }));
        }
        UiMsg::Ev(e) => e,
    };
    match e {
        Event::Log(text) => emit(json!({ "t": "log", "text": text })),
        Event::Alive { peer } => {
            s.alive.lock().unwrap().insert(peer, Instant::now());
            s.remember(peer);
        }
        Event::Ask { peer, id, name, size } => {
            let who = s.name_of(peer);
            if !window_shown(app) {
                #[cfg(windows)]
                notify_ask(app, peer, id, name.clone());
            } else if let Some(w) = app.get_webview_window("main")
                && !w.is_focused().unwrap_or(false) {
                    let _ = w.request_user_attention(Some(UserAttentionType::Critical));
                }
            emit(json!({ "t": "log", "text": format!("{who} wants to send “{name}” ({})", human(size)) }));
            emit(json!({ "t": "ask", "peer": peer.to_string(), "id": id.to_string(), "who": who, "name": name, "size": size, "sizeText": human(size) }));
        }
        Event::AskGone { peer, id } => emit(json!({ "t": "askGone", "peer": peer.to_string(), "id": id.to_string() })),
        Event::SendProgress { id, pos, total, speed } => {
            emit(json!({ "t": "progress", "out": true, "id": id.to_string(), "pos": pos, "total": total, "speed": speed }))
        }
        Event::SendFinished { id, res } => {
            let (ok, text) = match res {
                Ok(t) => (true, t),
                Err(t) => (false, t),
            };
            emit(json!({ "t": "finished", "out": true, "id": id.to_string(), "ok": ok, "text": text }))
        }
        Event::RecvProgress { peer, id, name, pos, total, speed } => emit(json!({
            "t": "progress", "out": false, "peer": peer.to_string(), "id": id.to_string(),
            "who": s.name_of(peer), "name": name, "pos": pos, "total": total, "speed": speed
        })),
        Event::RecvFinished { peer, id, res } => {
            let (ok, text, path) = match res {
                Ok(p) => {
                    emit(json!({ "t": "log", "text": format!("Received: {}", p.display()) }));
                    (true, "saved to the received files folder".to_string(), p.display().to_string())
                }
                Err(t) => (false, t, String::new()),
            };
            emit(json!({ "t": "finished", "out": false, "peer": peer.to_string(), "id": id.to_string(), "ok": ok, "text": text, "path": path }))
        }
    }
}

fn main() {
    let autostart = std::env::args().any(|a| a == "--autostart");

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, argv, _| {
            if argv.iter().any(|a| a == "--autostart") {
                return;
            }
            show_main(app);
            let paths: Vec<String> = argv.into_iter().skip(1).collect();
            if !paths.is_empty() {
                let _ = app.emit("sd", json!({ "t": "openFiles", "paths": paths }));
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_autostart::Builder::new().args(["--autostart"]).build())
        .setup(move |app| {
            let client = loop {
                match Client::init_app(net::APP_ID) {
                    Ok(c) => break Arc::new(c),
                    Err(_) if autostart => std::thread::sleep(std::time::Duration::from_secs(3)),
                    Err(_) => {
                        rfd::MessageDialog::new()
                            .set_title("SteamDrop")
                            .set_level(rfd::MessageLevel::Error)
                            .set_description("Could not connect to Steam.\nStart Steam, sign in and open SteamDrop again.")
                            .show();
                        std::process::exit(0);
                    }
                }
            };

            let dir = downloads_dir();
            let files: Vec<(PathBuf, u64)> = std::env::args_os().skip(1).filter(|a| a != "--autostart").filter_map(|a| read_file(PathBuf::from(a)).ok()).collect();

            let known_path = app.path().app_config_dir().unwrap_or_else(|_| std::env::temp_dir().join("SteamDrop")).join("known.txt");
            let (cmd_tx, cmd_rx) = channel();
            let shared = Shared {
                me_id: client.user().steam_id().raw(),
                client: client.clone(),
                cmd: cmd_tx,
                dir: Mutex::new(dir.clone()),
                files,
                net: Mutex::new((false, String::new())),
                tray: AtomicBool::new(true),
                autostart,
                texts: Mutex::new(HashMap::new()),
                ready: AtomicBool::new(false),
                pending: Mutex::new(HashMap::new()),
                marks: Mutex::new(HashMap::new()),
                tag_note: Mutex::new(None),
                known: Mutex::new(std::fs::read_to_string(&known_path).unwrap_or_default().lines().filter_map(|l| l.trim().parse().ok()).collect()),
                known_path,
                alive: Mutex::new(HashMap::new()),
                pinged: Mutex::new(HashMap::new()),
            };
            let tagged = net::set_tag(&client, false);
            *shared.tag_note.lock().unwrap() = Some(if tagged { "Presence tag set" } else { "Could not set the presence tag" });
            app.manage(shared);

            #[cfg(windows)]
            toast::register();
            #[cfg(windows)]
            if let Some(w) = app.get_webview_window("main")
                && let Ok(h) = w.hwnd() {
                    win_icon::apply(h.0 as isize);
                }
            let fallback = app.handle().clone();
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_secs(6));
                if !fallback.state::<Shared>().ready.load(Ordering::Relaxed) {
                    show_main(&fallback);
                }
            });
            let open = MenuItem::with_id(app, "open", "Open SteamDrop", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&open, &quit])?;
            let mut tray = TrayIconBuilder::with_id("main")
                .tooltip("SteamDrop")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, e| match e.id().as_ref() {
                    "open" => show_main(app),
                    "quit" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|tray, e| {
                    if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                        show_main(tray.app_handle());
                    }
                });
            if let Some(icon) = app.default_window_icon() {
                tray = tray.icon(icon.clone());
            }
            tray.build(app)?;
            app.manage(TrayItems { open, quit });

            let handle = app.handle().clone();
            let notify: net::Notify = Arc::new(move |m| emit_msg(&handle, m));
            std::thread::spawn(move || net::worker(client, dir, cmd_rx, notify));
            Ok(())
        })
        .on_window_event(|w, e| {
            if let WindowEvent::CloseRequested { api, .. } = e
                && w.app_handle().state::<Shared>().tray.load(Ordering::Relaxed) {
                    api.prevent_close();
                    let _ = w.hide();
                    let _ = w.app_handle().emit("sd", json!({ "t": "hidden" }));
                }
        })
        .invoke_handler(tauri::generate_handler![init, friends, avatar, stat_files, send, answer, cancel, open_dir, set_dir, set_tray, set_texts, reveal, ui_ready, ping, clipboard_paste])
        .build(tauri::generate_context!())
        .expect("failed to start SteamDrop")
        .run(|h, ev| {
            if let tauri::RunEvent::Exit = ev {
                net::clear_tag(&h.state::<Shared>().client);
            }
        });
}
