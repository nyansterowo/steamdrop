use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::Arc;
use std::thread::sleep;
use std::time::{Duration, Instant};

use steamworks::networking_messages::NetworkingMessages;
use steamworks::networking_types::{NetworkingAvailability, NetworkingAvailabilityError, NetworkingConnectionState, NetworkingIdentity, SendFlags};
use steamworks::{Client, FriendFlags, SteamError, SteamId};
use steamworks_sys as sys;

use crate::transfer::{Engine, Event, Link, Msg, SendError, Session};

pub const APP_ID: u32 = 480;
pub const MARK_KEY: &str = "k7";
pub const MARK_TAG: &str = "a91f";
const TAG_EVERY: Duration = Duration::from_secs(120);

pub fn unix_min() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() / 60).unwrap_or(0)
}

pub fn set_tag(client: &Client, refresh: bool) -> bool {
    let f = client.friends();
    if refresh {
        f.set_rich_presence(MARK_KEY, None);
    }
    f.set_rich_presence(MARK_KEY, Some(&format!("{MARK_TAG}.{}.{}", env!("CARGO_PKG_VERSION"), unix_min())))
}

pub fn clear_tag(client: &Client) {
    client.friends().set_rich_presence(MARK_KEY, None);
}

pub fn tag_version(v: &str) -> Option<String> {
    let rest = v.strip_prefix(&format!("{MARK_TAG}."))?;
    match rest.rsplit_once('.') {
        Some((ver, m)) if m.parse::<u64>().is_ok_and(|m| m > 1_000_000) => {
            (unix_min().abs_diff(m.parse::<u64>().unwrap()) <= 6).then(|| ver.to_string())
        }
        _ => Some(rest.to_string()),
    }
}
const CHANNEL: u32 = 0;

pub enum Cmd {
    Send { id: u64, peer: u64, path: PathBuf },
    Answer { peer: u64, id: u64, accept: bool },
    CancelSend(u64),
    CancelRecv { peer: u64, id: u64 },
    SetDir(PathBuf),
    Ping(u64),
}

pub enum UiMsg {
    Net(bool, String),
    Ev(Event),
}

struct SteamLink {
    client: Arc<Client>,
    nm: NetworkingMessages,
    connected: HashSet<u64>,
}

fn ident(peer: u64) -> NetworkingIdentity {
    NetworkingIdentity::new_steam_id(SteamId::from_raw(peer))
}

impl SteamLink {
    fn reset(&mut self, peer: u64) {
        self.connected.remove(&peer);
        unsafe {
            let nm = sys::SteamAPI_SteamNetworkingMessages_SteamAPI_v002();
            if nm.is_null() {
                return;
            }
            let mut id: sys::SteamNetworkingIdentity = std::mem::zeroed();
            sys::SteamAPI_SteamNetworkingIdentity_SetSteamID64(&mut id, peer);
            sys::SteamAPI_ISteamNetworkingMessages_CloseSessionWithUser(nm, &id);
        }
    }
}

impl Link for SteamLink {
    fn send(&mut self, peer: u64, data: &[u8]) -> Result<(), SendError> {
        match self.nm.send_message_to_user(ident(peer), SendFlags::RELIABLE | SendFlags::AUTO_RESTART_BROKEN_SESSION, data, CHANNEL) {
            Ok(()) => Ok(()),
            Err(SteamError::LimitExceeded) => Err(SendError::Full),
            Err(e) => Err(SendError::Fatal(format!("Steam could not send data: {e}"))),
        }
    }

    fn poll(&mut self) -> Vec<(u64, Vec<u8>)> {
        self.client.run_callbacks();
        self.nm
            .receive_messages_on_channel(CHANNEL, 256)
            .into_iter()
            .filter_map(|m| Some((m.identity_peer().steam_id()?.raw(), m.data().to_vec())))
            .collect()
    }

    fn check_alive(&mut self, peer: u64) -> Result<(), String> {
        let (state, info, _) = self.nm.get_session_connection_info(&ident(peer));
        match state {
            NetworkingConnectionState::Connected => {
                self.connected.insert(peer);
                Ok(())
            }
            NetworkingConnectionState::ClosedByPeer | NetworkingConnectionState::ProblemDetectedLocally => {
                self.reset(peer);
                let why = info.and_then(|i| i.end_reason()).map(|r| format!(" ({r:?})")).unwrap_or_default();
                Err(format!("connection lost{why}. Make sure SteamDrop is open on the friend's side and send again — \
                     it will resume where it stopped"
                ))
            }
            NetworkingConnectionState::None if self.connected.remove(&peer) => {
                Err("the connection closed. Send again — it will resume where it stopped".to_string())
            }
            _ => Ok(()),
        }
    }

    fn session(&mut self, peer: u64) -> Session {
        let (state, _, _) = self.nm.get_session_connection_info(&ident(peer));
        match state {
            NetworkingConnectionState::Connected => {
                self.connected.insert(peer);
                Session::Up
            }
            NetworkingConnectionState::ClosedByPeer | NetworkingConnectionState::ProblemDetectedLocally => {
                self.reset(peer);
                Session::Down
            }
            NetworkingConnectionState::None => {
                self.connected.remove(&peer);
                Session::Down
            }
            _ => Session::Pending,
        }
    }
}

fn tune_network() {
    unsafe {
        let u = sys::SteamAPI_SteamNetworkingUtils_SteamAPI_v004();
        if !u.is_null() {
            use sys::ESteamNetworkingConfigValue as C;
            sys::SteamAPI_ISteamNetworkingUtils_SetGlobalConfigValueInt32(u, C::k_ESteamNetworkingConfig_SendRateMax, 32 * 1024 * 1024);
            sys::SteamAPI_ISteamNetworkingUtils_SetGlobalConfigValueInt32(u, C::k_ESteamNetworkingConfig_SendBufferSize, 4 * 1024 * 1024);
        }
    }
}

pub type Notify = Arc<dyn Fn(UiMsg) + Send + Sync>;

pub fn worker(client: Arc<Client>, dir: PathBuf, cmds: Receiver<Cmd>, notify: Notify) {
    let post = |m: UiMsg| notify(m);
    let mut emit = |e: Event| post(UiMsg::Ev(e));

    tune_network();
    let started = Instant::now();
    let nu = client.networking_utils();
    nu.init_relay_network_access();

    let nm = client.networking_messages();
    let friends: HashSet<u64> = client.friends().get_friends(FriendFlags::IMMEDIATE).iter().map(|f| f.id().raw()).collect();
    let notify2 = notify.clone();
    nm.session_request_callback(move |req| {
        let id = req.remote().steam_id().map(|s| s.raw());
        if id.is_some_and(|i| friends.contains(&i)) {
            req.accept();
        } else {
            notify2(UiMsg::Ev(Event::Log(format!("Rejected a connection from a non-friend {}", id.unwrap_or(0)))));
            req.reject();
        }
    });

    let mut link = SteamLink { client: client.clone(), nm, connected: HashSet::new() };
    let mut eng = Engine::new(dir);
    let mut net_ok = false;
    let mut net_label = String::new();
    let mut was_ready = false;
    let mut last_net = Instant::now() - Duration::from_secs(10);
    let mut last_tag: Option<Instant> = None;

    loop {
        if last_net.elapsed() > Duration::from_millis(if net_ok { 1000 } else { 400 }) {
            last_net = Instant::now();
            let (ok, err, label) = match nu.relay_network_status() {
                Ok(NetworkingAvailability::Current) => (true, false, "Current".to_string()),
                Ok(a) => (false, false, format!("{a:?}")),
                Err(NetworkingAvailabilityError::Retrying) => (false, false, "Retrying".to_string()),
                Err(e) => (false, true, format!("{e:?}")),
            };
            if label != net_label {
                if ok && !was_ready {
                    was_ready = true;
                    post(UiMsg::Ev(Event::Log(format!("Steam relay network ready in {:.1}s", started.elapsed().as_secs_f32()))));
                } else {
                    post(UiMsg::Ev(Event::Log(format!("Steam relay network: {label}"))));
                }
                net_label = label.clone();
                net_ok = ok;
                post(UiMsg::Net(ok, if err { label } else { String::new() }));
            }
        }

        if net_ok && last_tag.is_none_or(|t| t.elapsed() > TAG_EVERY) {
            last_tag = Some(Instant::now());
            set_tag(&client, true);
        }

        loop {
            match cmds.try_recv() {
                Ok(Cmd::Send { id, peer, path }) => {
                    if let Err(e) = eng.send(id, peer, &path, &mut emit) {
                        emit(Event::SendFinished { id, res: Err(e) });
                    }
                }
                Ok(Cmd::Answer { peer, id, accept }) => eng.answer(&mut link, peer, id, accept, &mut emit),
                Ok(Cmd::CancelSend(id)) => eng.cancel_send(&mut link, id, &mut emit),
                Ok(Cmd::CancelRecv { peer, id }) => eng.cancel_recv(&mut link, peer, id, &mut emit),
                Ok(Cmd::SetDir(d)) => eng.set_dir(d),
                Ok(Cmd::Ping(peer)) => {
                    let _ = link.send(peer, &Msg::Ping { id: 0 }.encode());
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => return,
            }
        }

        if !eng.tick(&mut link, &mut emit) {
            sleep(Duration::from_millis(4));
        }
    }
}