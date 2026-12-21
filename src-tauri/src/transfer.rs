use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::thread::sleep;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub const CHUNK: usize = 128 * 1024;
const SEND_BUDGET: Duration = Duration::from_millis(30);

pub enum SendError {
    Full,
    Fatal(String),
}

pub trait Link {
    fn send(&mut self, peer: u64, data: &[u8]) -> Result<(), SendError>;
    fn poll(&mut self) -> Vec<(u64, Vec<u8>)>;
    fn check_alive(&mut self, _peer: u64) -> Result<(), String> {
        Ok(())
    }
    fn session(&mut self, _peer: u64) -> Session {
        Session::Up
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Session {
    Up,
    Pending,
    Down,
}

const OFFER_RETRY: Duration = Duration::from_millis(if cfg!(test) { 40 } else { 5000 });

#[derive(Debug, Clone, PartialEq)]
pub enum Msg {
    Offer { id: u64, size: u64, hash: [u8; 32], name: String },
    Accept { id: u64, offset: u64 },
    Reject { id: u64 },
    Data { id: u64, offset: u64, bytes: Vec<u8> },
    Done { id: u64 },
    Result { id: u64, ok: bool },
    Ping { id: u64 },
    Pong { id: u64 },
}

impl Msg {
    pub fn encode(&self) -> Vec<u8> {
        let mut v = Vec::with_capacity(32);
        match self {
            Msg::Offer { id, size, hash, name } => {
                v.push(1);
                v.extend(id.to_le_bytes());
                v.extend(size.to_le_bytes());
                v.extend(hash);
                v.extend(name.as_bytes());
            }
            Msg::Accept { id, offset } => {
                v.push(2);
                v.extend(id.to_le_bytes());
                v.extend(offset.to_le_bytes());
            }
            Msg::Reject { id } => {
                v.push(3);
                v.extend(id.to_le_bytes());
            }
            Msg::Data { id, offset, bytes } => {
                v.reserve(bytes.len());
                v.push(4);
                v.extend(id.to_le_bytes());
                v.extend(offset.to_le_bytes());
                v.extend(bytes);
            }
            Msg::Done { id } => {
                v.push(5);
                v.extend(id.to_le_bytes());
            }
            Msg::Result { id, ok } => {
                v.push(6);
                v.extend(id.to_le_bytes());
                v.push(*ok as u8);
            }
            Msg::Ping { id } => {
                v.push(7);
                v.extend(id.to_le_bytes());
            }
            Msg::Pong { id } => {
                v.push(8);
                v.extend(id.to_le_bytes());
            }
        }
        v
    }

    pub fn decode(b: &[u8]) -> Option<Msg> {
        let u64_at = |i: usize| -> Option<u64> { Some(u64::from_le_bytes(b.get(i..i + 8)?.try_into().ok()?)) };
        let id = u64_at(1)?;
        Some(match *b.first()? {
            1 => {
                let hash: [u8; 32] = b.get(17..49)?.try_into().ok()?;
                let name = String::from_utf8_lossy(b.get(49..)?).into_owned();
                Msg::Offer { id, size: u64_at(9)?, hash, name }
            }
            2 => Msg::Accept { id, offset: u64_at(9)? },
            3 => Msg::Reject { id },
            4 => Msg::Data { id, offset: u64_at(9)?, bytes: b.get(17..)?.to_vec() },
            5 => Msg::Done { id },
            6 => Msg::Result { id, ok: *b.get(9)? != 0 },
            7 => Msg::Ping { id },
            8 => Msg::Pong { id },
            _ => return None,
        })
    }
}

pub fn human(n: u64) -> String {
    let u = ["B", "KB", "MB", "GB"];
    let f = n as f64;
    if f >= 1024.0 * 1024.0 * 1024.0 {
        format!("{:.2} {}", f / 1024.0 / 1024.0 / 1024.0, u[3])
    } else if f >= 1024.0 * 1024.0 {
        format!("{:.1} {}", f / 1024.0 / 1024.0, u[2])
    } else if f >= 1024.0 {
        format!("{:.0} {}", f / 1024.0, u[1])
    } else {
        format!("{n} {}", u[0])
    }
}

pub fn new_id() -> u64 {
    static N: AtomicU64 = AtomicU64::new(1);
    let t = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(1);
    t ^ N.fetch_add(1, Ordering::Relaxed).wrapping_mul(0x9E37_79B9_7F4A_7C15)
}

pub fn hash_file(path: &Path) -> io::Result<[u8; 32]> {
    let mut f = File::open(path)?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1024 * 1024];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(h.finalize().into())
}

fn send_ctrl(link: &mut impl Link, peer: u64, msg: &Msg) -> Result<(), String> {
    let data = msg.encode();
    let start = Instant::now();
    loop {
        match link.send(peer, &data) {
            Ok(()) => return Ok(()),
            Err(SendError::Full) => {
                link.check_alive(peer)?;
                if start.elapsed() > Duration::from_secs(60) {
                    return Err("the channel is clogged, the message does not go through".to_string());
                }
                sleep(Duration::from_millis(3));
            }
            Err(SendError::Fatal(e)) => return Err(e),
        }
    }
}

pub fn sanitize(name: &str) -> String {
    let base = name.rsplit(['/', '\\']).next().unwrap_or("");
    let mut s: String = base
        .chars()
        .map(|c| if c.is_control() || "<>:\"/\\|?*".contains(c) { '_' } else { c })
        .collect();
    s = s.trim().trim_end_matches('.').to_string();
    if s.is_empty() || s == "." || s == ".." {
        s = "file".into();
    }
    s.chars().take(150).collect()
}

fn unique_path(dir: &Path, name: &str) -> PathBuf {
    let p = dir.join(name);
    if !p.exists() {
        return p;
    }
    let (stem, ext) = match name.rfind('.') {
        Some(i) if i > 0 => (&name[..i], &name[i..]),
        _ => (name, ""),
    };
    (1..)
        .map(|i| dir.join(format!("{stem} ({i}){ext}")))
        .find(|p| !p.exists())
        .unwrap()
}

fn part_path(dir: &Path, name: &str, hash: &[u8; 32]) -> PathBuf {
    let hex: String = hash[..4].iter().map(|b| format!("{b:02x}")).collect();
    dir.join(format!("{name}.{hex}.part"))
}

#[derive(Debug, Clone)]
pub enum Event {
    Log(String),
    Ask { peer: u64, id: u64, name: String, size: u64 },
    AskGone { peer: u64, id: u64 },
    SendProgress { id: u64, pos: u64, total: u64, speed: f64 },
    SendFinished { id: u64, res: Result<String, String> },
    RecvProgress { peer: u64, id: u64, name: String, pos: u64, total: u64, speed: f64 },
    RecvFinished { peer: u64, id: u64, res: Result<PathBuf, String> },
    Alive { peer: u64 },
}

struct Speed {
    start_pos: u64,
    started: Instant,
    last_emit: Instant,
}

impl Speed {
    fn new(pos: u64) -> Self {
        let now = Instant::now();
        Speed { start_pos: pos, started: now, last_emit: now - Duration::from_secs(1) }
    }
    fn get(&self, pos: u64) -> f64 {
        pos.saturating_sub(self.start_pos) as f64 / self.started.elapsed().as_secs_f64().max(0.001)
    }
    fn due(&mut self) -> bool {
        if self.last_emit.elapsed() >= Duration::from_millis(250) {
            self.last_emit = Instant::now();
            true
        } else {
            false
        }
    }
}

enum Stage {
    Hashing(Receiver<io::Result<[u8; 32]>>),
    AwaitAccept { since: Instant, last: Instant, hash: [u8; 32] },
    Sending,
    AwaitResult,
}

struct Outgoing {
    peer: u64,
    name: String,
    size: u64,
    file: File,
    pos: u64,
    stage: Stage,
    stuck: Option<Vec<u8>>,
    speed: Speed,
}

struct Pending {
    size: u64,
    hash: [u8; 32],
    name: String,
}

struct Incoming {
    dir: PathBuf,
    size: u64,
    hash: [u8; 32],
    name: String,
    part: PathBuf,
    file: File,
    pos: u64,
    speed: Speed,
    last_data: Instant,
    warned: bool,
}

type Key = (u64, u64);

pub struct Engine {
    dir: PathBuf,
    out: HashMap<u64, Outgoing>,
    pending: HashMap<Key, Pending>,
    inc: HashMap<Key, Incoming>,
    seen: HashSet<Key>,
}

impl Engine {
    pub fn new(dir: PathBuf) -> Self {
        Engine { dir, out: HashMap::new(), pending: HashMap::new(), inc: HashMap::new(), seen: HashSet::new() }
    }

    pub fn set_dir(&mut self, dir: PathBuf) {
        self.dir = dir;
    }

    pub fn send(&mut self, id: u64, peer: u64, path: &Path, emit: &mut impl FnMut(Event)) -> Result<(), String> {
        if self.out.contains_key(&id) {
            return Err("this transfer is already running".to_string());
        }
        let size = fs::metadata(path).map_err(|e| format!("cannot open the file: {e}"))?.len();
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "file".into());
        let file = File::open(path).map_err(|e| format!("cannot open the file: {e}"))?;
        if size > 50 * 1024 * 1024 {
            emit(Event::Log(format!("Computing the checksum of “{name}”...")));
        }
        let (tx, rx) = channel();
        let p = path.to_path_buf();
        std::thread::spawn(move || {
            let _ = tx.send(hash_file(&p));
        });
        self.out.insert(
            id,
            Outgoing { peer, name, size, file, pos: 0, stage: Stage::Hashing(rx), stuck: None, speed: Speed::new(0) },
        );
        Ok(())
    }

    pub fn cancel_send(&mut self, link: &mut impl Link, id: u64, emit: &mut impl FnMut(Event)) {
        if let Some(o) = self.out.remove(&id) {
            if !matches!(o.stage, Stage::Hashing(_)) {
                let _ = send_ctrl(link, o.peer, &Msg::Reject { id });
            }
            emit(Event::SendFinished { id, res: Err("cancelled".to_string()) });
        }
    }

    pub fn cancel_recv(&mut self, link: &mut impl Link, peer: u64, id: u64, emit: &mut impl FnMut(Event)) {
        if self.inc.remove(&(peer, id)).is_some() {
            let _ = send_ctrl(link, peer, &Msg::Reject { id });
            emit(Event::RecvFinished { peer, id, res: Err("cancelled".to_string()) });
        }
    }

    pub fn answer(&mut self, link: &mut impl Link, peer: u64, id: u64, accept: bool, emit: &mut impl FnMut(Event)) {
        let Some(p) = self.pending.remove(&(peer, id)) else { return };
        if !accept {
            let _ = send_ctrl(link, peer, &Msg::Reject { id });
            emit(Event::Log(format!("Declined “{}”.", p.name)));
            return;
        }
        let part = part_path(&self.dir, &p.name, &p.hash);
        if self.inc.values().any(|c| c.part == part) {
            let _ = send_ctrl(link, peer, &Msg::Reject { id });
            emit(Event::RecvFinished { peer, id, res: Err("the same file is already being received from another friend".to_string()) });
            return;
        }
        match self.open_incoming(p, part) {
            Ok(inc) => {
                if inc.pos > 0 {
                    emit(Event::Log(format!("Resuming “{}”: already have {}", inc.name, human(inc.pos))));
                }
                let pos = inc.pos;
                self.inc.insert((peer, id), inc);
                if let Err(e) = send_ctrl(link, peer, &Msg::Accept { id, offset: pos }) {
                    self.inc.remove(&(peer, id));
                    emit(Event::RecvFinished { peer, id, res: Err(e) });
                }
            }
            Err(e) => emit(Event::RecvFinished { peer, id, res: Err(e) }),
        }
    }

    fn open_incoming(&self, p: Pending, part: PathBuf) -> Result<Incoming, String> {
        fs::create_dir_all(&self.dir).map_err(|e| format!("cannot create the folder {}: {e}", self.dir.display()))?;
        let mut file = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(&part)
            .map_err(|e| format!("cannot create {}: {e}", part.display()))?;
        let have = file.metadata().map(|m| m.len()).unwrap_or(0).min(p.size);
        let offset = have - have % CHUNK as u64;
        file.set_len(offset).map_err(|e| e.to_string())?;
        file.seek(SeekFrom::Start(offset)).map_err(|e| e.to_string())?;
        Ok(Incoming {
            dir: self.dir.clone(),
            size: p.size,
            hash: p.hash,
            name: p.name,
            part,
            file,
            pos: offset,
            speed: Speed::new(offset),
            last_data: Instant::now(),
            warned: false,
        })
    }

    pub fn tick(&mut self, link: &mut impl Link, emit: &mut impl FnMut(Event)) -> bool {
        let msgs = link.poll();
        let mut busy = !msgs.is_empty();
        for (peer, data) in msgs {
            if let Some(m) = Msg::decode(&data) {
                self.handle(link, peer, m, emit);
            }
        }
        busy |= self.pump_send(link, emit);

        for c in self.inc.values_mut() {
            if !c.warned && c.last_data.elapsed() > Duration::from_secs(30) {
                c.warned = true;
                emit(Event::Log(format!("“{}”: no data for 30 s. If the connection dropped, ask the friend to send the file again — \
                     it will resume where it stopped.",
                    c.name
                )));
            }
        }
        busy
    }

    fn handle(&mut self, link: &mut impl Link, peer: u64, msg: Msg, emit: &mut impl FnMut(Event)) {
        match msg {
            Msg::Offer { id, size, hash, name } => {
                if !self.seen.insert((peer, id)) {
                    return;
                }
                let stale: Vec<Key> = self.pending.iter().filter(|(k, p)| k.0 == peer && p.hash == hash).map(|(k, _)| *k).collect();
                for k in stale {
                    self.pending.remove(&k);
                    emit(Event::AskGone { peer: k.0, id: k.1 });
                }
                let stale: Vec<Key> = self.inc.iter().filter(|(k, c)| k.0 == peer && c.hash == hash).map(|(k, _)| *k).collect();
                for k in stale {
                    self.inc.remove(&k);
                    emit(Event::RecvFinished { peer, id: k.1, res: Err("the friend restarted the transfer".to_string()) });
                }
                let name = sanitize(&name);
                self.pending.insert((peer, id), Pending { size, hash, name: name.clone() });
                emit(Event::Ask { peer, id, name, size });
            }
            Msg::Data { id, offset, bytes } => {
                let Some(c) = self.inc.get_mut(&(peer, id)) else { return };
                let err = if offset != c.pos {
                    Some("data arrived out of order, ask to send it again".to_string())
                } else if let Err(e) = c.file.write_all(&bytes) {
                    Some(format!("disk write error: {e}"))
                } else {
                    None
                };
                if let Some(e) = err {
                    self.inc.remove(&(peer, id));
                    let _ = send_ctrl(link, peer, &Msg::Reject { id });
                    emit(Event::RecvFinished { peer, id, res: Err(e) });
                    return;
                }
                c.pos += bytes.len() as u64;
                c.last_data = Instant::now();
                c.warned = false;
                if c.speed.due() {
                    emit(Event::RecvProgress { peer, id, name: c.name.clone(), pos: c.pos, total: c.size, speed: c.speed.get(c.pos) });
                }
            }
            Msg::Done { id } => {
                let Some(c) = self.inc.remove(&(peer, id)) else { return };
                emit(Event::RecvProgress { peer, id, name: c.name.clone(), pos: c.pos, total: c.size, speed: c.speed.get(c.pos) });
                drop(c.file);
                let ok = c.pos == c.size && hash_file(&c.part).map(|h| h == c.hash).unwrap_or(false);
                let res = if ok {
                    let dest = unique_path(&c.dir, &c.name);
                    fs::rename(&c.part, &dest).map(|_| dest).map_err(|e| format!("cannot rename the file: {e}"))
                } else {
                    let _ = fs::remove_file(&c.part);
                    Err("the file is corrupted (checksum mismatch), ask to send it again".to_string())
                };
                let _ = send_ctrl(link, peer, &Msg::Result { id, ok: res.is_ok() });
                emit(Event::RecvFinished { peer, id, res });
            }
            Msg::Accept { id, offset } => {
                let Some(o) = self.out.get_mut(&id) else { return };
                if o.peer != peer || !matches!(o.stage, Stage::AwaitAccept { .. }) {
                    return;
                }
                let offset = offset.min(o.size);
                if let Err(e) = o.file.seek(SeekFrom::Start(offset)) {
                    self.out.remove(&id);
                    emit(Event::SendFinished { id, res: Err(e.to_string()) });
                    return;
                }
                if offset > 0 {
                    emit(Event::Log(format!("“{}”: the friend already has {} — resuming from there.", o.name, human(offset))));
                }
                o.pos = offset;
                o.speed = Speed::new(offset);
                o.stage = Stage::Sending;
            }
            Msg::Reject { id } => {
                if self.out.get(&id).is_some_and(|o| o.peer == peer) {
                    let o = self.out.remove(&id).unwrap();
                    let why = if matches!(o.stage, Stage::AwaitAccept { .. }) { "the friend declined the file".to_string() } else { "the friend cancelled receiving".to_string() };
                    emit(Event::SendFinished { id, res: Err(why) });
                }
                if self.inc.remove(&(peer, id)).is_some() {
                    emit(Event::RecvFinished { peer, id, res: Err("the sender cancelled the transfer".to_string()) });
                }
                if let Some(p) = self.pending.remove(&(peer, id)) {
                    emit(Event::AskGone { peer, id });
                    emit(Event::Log(format!("The sender changed their mind about “{}”.", p.name)));
                }
            }
            Msg::Result { id, ok } => {
                if self.out.get(&id).is_some_and(|o| o.peer == peer) {
                    self.out.remove(&id);
                    let res = if ok {
                        Ok("delivered and verified".to_string())
                    } else {
                        Err("the friend's copy failed the checksum, send it again".to_string())
                    };
                    emit(Event::SendFinished { id, res });
                }
            }
            Msg::Ping { id } => {
                let _ = link.send(peer, &Msg::Pong { id }.encode());
                emit(Event::Alive { peer });
            }
            Msg::Pong { .. } => emit(Event::Alive { peer }),
        }
    }

    fn pump_send(&mut self, link: &mut impl Link, emit: &mut impl FnMut(Event)) -> bool {
        if self.out.is_empty() {
            return false;
        }
        let sending = self.out.values().filter(|o| matches!(o.stage, Stage::Sending)).count().max(1) as u32;
        let budget = SEND_BUDGET / sending;
        let ids: Vec<u64> = self.out.keys().copied().collect();
        let mut busy = false;
        for id in ids {
            match self.step_out(link, id, budget, emit) {
                Ok(b) => busy |= b,
                Err(e) => {
                    self.out.remove(&id);
                    emit(Event::SendFinished { id, res: Err(e) });
                }
            }
        }
        busy
    }

    fn step_out(&mut self, link: &mut impl Link, id: u64, budget: Duration, emit: &mut impl FnMut(Event)) -> Result<bool, String> {
        let Some(o) = self.out.get_mut(&id) else { return Ok(false) };

        if let Stage::Hashing(rx) = &o.stage {
            let hash = match rx.try_recv() {
                Ok(Ok(h)) => h,
                Ok(Err(e)) => return Err(format!("read error: {e}")),
                Err(TryRecvError::Empty) => return Ok(false),
                Err(TryRecvError::Disconnected) => return Err("could not compute the checksum".to_string()),
            };
            send_ctrl(link, o.peer, &Msg::Offer { id, size: o.size, hash, name: o.name.clone() })?;
            emit(Event::Log(format!("Offering “{}” ({}), waiting for an answer...", o.name, human(o.size))));
            let now = Instant::now();
            o.stage = Stage::AwaitAccept { since: now, last: now, hash };
            return Ok(true);
        }

        match o.stage {
            Stage::Hashing(_) => Ok(false),
            Stage::AwaitResult => {
                link.check_alive(o.peer)?;
                Ok(false)
            }
            Stage::AwaitAccept { since, last, hash } => {
                if since.elapsed() > Duration::from_secs(300) {
                    return Err("the friend did not answer in 5 minutes (is SteamDrop open on their side?)".to_string());
                }
                if last.elapsed() > OFFER_RETRY && link.session(o.peer) != Session::Up {
                    let _ = link.send(o.peer, &Msg::Offer { id, size: o.size, hash, name: o.name.clone() }.encode());
                    o.stage = Stage::AwaitAccept { since, last: Instant::now(), hash };
                }
                Ok(false)
            }
            Stage::Sending => {
                link.check_alive(o.peer)?;
                let started = Instant::now();
                let mut buf = vec![0u8; CHUNK];
                let mut progressed = false;
                while started.elapsed() < budget {
                    let data = match o.stuck.take() {
                        Some(d) => d,
                        None => {
                            if o.pos >= o.size {
                                break;
                            }
                            let want = ((o.size - o.pos) as usize).min(CHUNK);
                            o.file.read_exact(&mut buf[..want]).map_err(|e| format!("read error: {e}"))?;
                            let m = Msg::Data { id, offset: o.pos, bytes: buf[..want].to_vec() }.encode();
                            o.pos += want as u64;
                            m
                        }
                    };
                    match link.send(o.peer, &data) {
                        Ok(()) => progressed = true,
                        Err(SendError::Full) => {
                            o.stuck = Some(data);
                            break;
                        }
                        Err(SendError::Fatal(e)) => return Err(e),
                    }
                }
                let finished = o.pos >= o.size && o.stuck.is_none();
                if o.speed.due() || finished {
                    emit(Event::SendProgress { id, pos: o.pos, total: o.size, speed: o.speed.get(o.pos) });
                }
                if finished {
                    send_ctrl(link, o.peer, &Msg::Done { id })?;
                    o.stage = Stage::AwaitResult;
                    emit(Event::Log(format!("“{}”: everything sent, the friend is verifying the file...", o.name)));
                }
                Ok(progressed)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::Sender;

    struct MemLink {
        me: u64,
        peers: HashMap<u64, Sender<(u64, Vec<u8>)>>,
        rx: Receiver<(u64, Vec<u8>)>,
        n: usize,
        state: Session,
    }

    impl Link for MemLink {
        fn send(&mut self, peer: u64, data: &[u8]) -> Result<(), SendError> {
            self.n += 1;
            if self.state == Session::Down {
                return Ok(());
            }
            if self.n % 7 == 0 {
                return Err(SendError::Full);
            }
            let tx = self.peers.get(&peer).ok_or_else(|| SendError::Fatal("no such peer".into()))?;
            tx.send((self.me, data.to_vec())).map_err(|e| SendError::Fatal(e.to_string()))
        }
        fn poll(&mut self) -> Vec<(u64, Vec<u8>)> {
            self.rx.try_iter().collect()
        }
        fn session(&mut self, _peer: u64) -> Session {
            self.state
        }
    }

    fn mesh(ids: &[u64]) -> Vec<MemLink> {
        let chans: Vec<_> = ids.iter().map(|_| channel()).collect();
        let txs: HashMap<u64, Sender<(u64, Vec<u8>)>> = ids.iter().zip(&chans).map(|(id, (tx, _))| (*id, tx.clone())).collect();
        ids.iter()
            .zip(chans)
            .map(|(id, (_, rx))| MemLink { me: *id, peers: txs.clone(), rx, n: 0, state: Session::Up })
            .collect()
    }

    fn pair() -> (MemLink, MemLink) {
        let mut v = mesh(&[1, 2]);
        let b = v.pop().unwrap();
        (v.pop().unwrap(), b)
    }

    fn tmpdir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("steamdrop_test_{tag}_{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn roundtrip_msgs() {
        let ms = [
            Msg::Offer { id: 7, size: 99, hash: [3; 32], name: "hello world.txt".into() },
            Msg::Accept { id: 7, offset: 5 },
            Msg::Reject { id: 7 },
            Msg::Data { id: 7, offset: 1, bytes: vec![1, 2, 3] },
            Msg::Done { id: 7 },
            Msg::Result { id: 7, ok: true },
            Msg::Ping { id: 0 },
            Msg::Pong { id: 9 },
        ];
        for m in ms {
            assert_eq!(Msg::decode(&m.encode()), Some(m));
        }
        assert_eq!(Msg::decode(&[4, 1]), None);
    }

    #[test]
    fn sanitize_names() {
        assert_eq!(sanitize("..\\..\\Windows\\evil.exe"), "evil.exe");
        assert_eq!(sanitize("../../etc/passwd"), "passwd");
        assert_eq!(sanitize("a:b?.txt"), "a_b_.txt");
        assert_eq!(sanitize(".."), "file");
        assert_eq!(sanitize(""), "file");
    }

    #[test]
    fn ids_are_unique() {
        let ids: std::collections::HashSet<u64> = (0..1000).map(|_| new_id()).collect();
        assert_eq!(ids.len(), 1000);
    }

    fn run(
        a: &mut Engine,
        la: &mut MemLink,
        b: &mut Engine,
        lb: &mut MemLink,
        src: &Path,
        accept: bool,
    ) -> (Result<String, String>, Option<Result<PathBuf, String>>) {
        let mut ea = Vec::new();
        let sid = new_id();
        a.send(sid, 2, src, &mut |e| ea.push(e)).unwrap();
        let mut recv_res = None;
        for _ in 0..100_000 {
            a.tick(la, &mut |e| ea.push(e));
            let mut eb = Vec::new();
            b.tick(lb, &mut |e| eb.push(e));
            for e in eb {
                match e {
                    Event::Ask { peer, id, .. } => b.answer(lb, peer, id, accept, &mut |_| {}),
                    Event::RecvFinished { res, .. } => recv_res = Some(res),
                    _ => {}
                }
            }
            if let Some(r) = ea.iter().find_map(|e| match e {
                Event::SendFinished { id, res } if *id == sid => Some(res.clone()),
                _ => None,
            }) {
                return (r, recv_res);
            }
            std::thread::yield_now();
        }
        panic!("transfer did not finish");
    }

    #[test]
    fn transfer_resume_and_corruption() {
        let dir = tmpdir("eng");
        let out = dir.join("out");
        let (mut la, mut lb) = pair();
        let mut a = Engine::new(dir.join("a_in"));
        let mut b = Engine::new(out.clone());

        let src = dir.join("src.bin");
        let data: Vec<u8> = (0..(CHUNK * 5 + 1234)).map(|i| (i * 31 % 251) as u8).collect();
        fs::write(&src, &data).unwrap();

        let (r, rr) = run(&mut a, &mut la, &mut b, &mut lb, &src, true);
        r.unwrap();
        assert_eq!(rr.unwrap().unwrap(), out.join("src.bin"));
        assert_eq!(fs::read(out.join("src.bin")).unwrap(), data);

        let hash = hash_file(&src).unwrap();
        let part = part_path(&out, "src.bin", &hash);
        fs::write(&part, &data[..CHUNK * 2 + CHUNK / 2]).unwrap();
        run(&mut a, &mut la, &mut b, &mut lb, &src, true).0.unwrap();
        assert_eq!(fs::read(out.join("src (1).bin")).unwrap(), data);
        assert!(!part.exists());

        fs::write(&part, vec![0xAA; CHUNK]).unwrap();
        assert!(run(&mut a, &mut la, &mut b, &mut lb, &src, true).0.is_err());
        run(&mut a, &mut la, &mut b, &mut lb, &src, true).0.unwrap();
        assert_eq!(fs::read(out.join("src (2).bin")).unwrap(), data);

        let (r, _) = run(&mut a, &mut la, &mut b, &mut lb, &src, false);
        assert!(r.unwrap_err().contains("declined"));

        let empty = dir.join("empty.txt");
        fs::write(&empty, b"").unwrap();
        run(&mut a, &mut la, &mut b, &mut lb, &empty, true).0.unwrap();
        assert_eq!(fs::read(out.join("empty.txt")).unwrap().len(), 0);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn offer_reaches_friend_who_comes_online_later() {
        let dir = tmpdir("late");
        let (mut la, mut lb) = pair();
        let mut a = Engine::new(dir.join("a_in"));
        let mut b = Engine::new(dir.join("out"));
        let src = dir.join("late.bin");
        fs::write(&src, vec![7u8; 1000]).unwrap();

        la.state = Session::Down;
        a.send(42, 2, &src, &mut |_| {}).unwrap();
        let t = Instant::now();
        while t.elapsed() < Duration::from_millis(200) {
            a.tick(&mut la, &mut |_| {});
            sleep(Duration::from_millis(5));
        }
        let mut asks = 0;
        b.tick(&mut lb, &mut |e| asks += matches!(e, Event::Ask { .. }) as usize);
        assert_eq!(asks, 0);

        la.state = Session::Pending;
        let t = Instant::now();
        while t.elapsed() < Duration::from_millis(300) {
            a.tick(&mut la, &mut |_| {});
            b.tick(&mut lb, &mut |e| asks += matches!(e, Event::Ask { .. }) as usize);
            sleep(Duration::from_millis(5));
        }
        assert_eq!(asks, 1);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn many_transfers_at_once() {
        let dir = tmpdir("many");
        let mut links = mesh(&[1, 2, 3]);
        let mut engines: Vec<Engine> = [1, 2, 3].iter().map(|n| Engine::new(dir.join(format!("in{n}")))).collect();

        let mk = |name: &str, len: usize, k: usize| {
            let p = dir.join(name);
            let d: Vec<u8> = (0..len).map(|i| (i * k % 251) as u8).collect();
            fs::write(&p, &d).unwrap();
            (p, d)
        };
        let (f12, d12) = mk("a_to_b.bin", CHUNK * 4 + 11, 7);
        let (f13, d13) = mk("a_to_c.bin", CHUNK * 3 + 5, 13);
        let (f32_, d32) = mk("c_to_b.bin", CHUNK * 2 + 77, 17);
        let (f21, d21) = mk("b_to_a.bin", CHUNK * 5 + 3, 19);

        let jobs = [(0usize, 2u64, &f12), (0, 3, &f13), (2, 2, &f32_), (1, 1, &f21)];
        let mut waiting: HashMap<u64, Option<Result<String, String>>> = HashMap::new();
        for (from, to, path) in jobs {
            let id = new_id();
            engines[from].send(id, to, path, &mut |_| {}).unwrap();
            waiting.insert(id, None);
        }

        for _ in 0..200_000 {
            for (eng, link) in engines.iter_mut().zip(links.iter_mut()) {
                let mut evs = Vec::new();
                eng.tick(link, &mut |e| evs.push(e));
                for e in evs {
                    match e {
                        Event::Ask { peer, id, .. } => eng.answer(link, peer, id, true, &mut |_| {}),
                        Event::SendFinished { id, res } => {
                            waiting.insert(id, Some(res));
                        }
                        _ => {}
                    }
                }
            }
            if waiting.values().all(Option::is_some) {
                break;
            }
            std::thread::yield_now();
        }
        for r in waiting.into_values() {
            r.expect("transfer did not finish").unwrap();
        }
        assert_eq!(fs::read(dir.join("in2/a_to_b.bin")).unwrap(), d12);
        assert_eq!(fs::read(dir.join("in3/a_to_c.bin")).unwrap(), d13);
        assert_eq!(fs::read(dir.join("in2/c_to_b.bin")).unwrap(), d32);
        assert_eq!(fs::read(dir.join("in1/b_to_a.bin")).unwrap(), d21);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn cancel_one_keeps_others() {
        let dir = tmpdir("cancel");
        let mut links = mesh(&[1, 2, 3]);
        let mut engines: Vec<Engine> = [1, 2, 3].iter().map(|n| Engine::new(dir.join(format!("in{n}")))).collect();
        let src = dir.join("big.bin");
        let data: Vec<u8> = (0..CHUNK * 6).map(|i| (i % 249) as u8).collect();
        fs::write(&src, &data).unwrap();

        let keep = new_id();
        let drop_id = new_id();
        engines[0].send(keep, 2, &src, &mut |_| {}).unwrap();
        engines[0].send(drop_id, 3, &src, &mut |_| {}).unwrap();

        let mut results: HashMap<u64, Result<String, String>> = HashMap::new();
        let mut recv3 = None;
        let mut cancelled = false;
        for _ in 0..200_000 {
            for (i, (eng, link)) in engines.iter_mut().zip(links.iter_mut()).enumerate() {
                let mut evs = Vec::new();
                eng.tick(link, &mut |e| evs.push(e));
                for e in evs {
                    match e {
                        Event::Ask { peer, id, .. } => {
                            eng.answer(link, peer, id, true, &mut |_| {});
                            if i == 2 {
                                cancelled = true;
                            }
                        }
                        Event::SendFinished { id, res } => {
                            results.insert(id, res);
                        }
                        Event::RecvFinished { res, .. } if i == 2 => recv3 = Some(res),
                        _ => {}
                    }
                }
            }
            if cancelled && !results.contains_key(&drop_id) {
                engines[0].cancel_send(&mut links[0], drop_id, &mut |e| {
                    if let Event::SendFinished { id, res } = e {
                        results.insert(id, res);
                    }
                });
            }
            if results.contains_key(&keep) && results.contains_key(&drop_id) && recv3.is_some() {
                break;
            }
            std::thread::yield_now();
        }
        results[&keep].clone().unwrap();
        assert_eq!(results[&drop_id].clone().unwrap_err(), "cancelled");
        assert!(recv3.unwrap().is_err());
        assert_eq!(fs::read(dir.join("in2/big.bin")).unwrap(), data);
        let _ = fs::remove_dir_all(&dir);
    }
}
