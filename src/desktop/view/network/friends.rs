//! Friend-only protocol. No recording paths, device grants or raw frame maps.
use super::*;
use crate::peers::settings::Profile;
use anyhow::Result;
use buddy_net::{Transport, invites::Scope};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    path::PathBuf,
    sync::{Mutex, mpsc},
};

const PROTOCOL: &[u8] = b"buddy/ravenswatch/friends/1";
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(in crate::desktop) struct Sample {
    pub ms: u64,
    pub level: Option<u64>,
    pub chapter: Option<u64>,
    pub hp: Option<u64>,
    pub damage: Option<u64>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(in crate::desktop) struct Perspective {
    pub hero: String,
    pub samples: Vec<Sample>,
    pub talents: Vec<String>,
    pub objects: Vec<(String, u64)>,
}
fn label(s: &str) -> bool {
    !s.trim().is_empty() && s.len() <= 96 && !s.chars().any(char::is_control)
}
pub(super) fn damage(row: &Row) -> Option<u64> {
    let totals = combat::damage_totals(row);
    totals
        .verified
        .or_else(|| (totals.combined > 0.).then_some(totals.combined))
        .or_else(|| row.get("damage")?.as_f64().filter(|n| *n >= 0.))
        .map(|n| n as u64)
}

impl Perspective {
    fn valid(&self) -> bool {
        label(&self.hero)
            && (1..=121).contains(&self.samples.len())
            && self.samples.windows(2).all(|s| s[0].ms <= s[1].ms)
            && self.talents.len() <= 32
            && self.talents.iter().all(|s| label(s))
            && self.objects.len() <= 64
            && self.objects.iter().all(|(s, _)| label(s))
    }
    pub(super) fn coop(run: &Run) -> bool {
        run.save.is_none()
            && run.frames.iter().rev().any(|f| {
                f.row(0).is_some_and(|r| {
                    matches!(
                        num(r, "game_session_size").or_else(|| num(r, "reported_players")),
                        Some(2..=4)
                    )
                })
            })
    }

    pub fn from_run(run: &Run, archive: bool) -> Option<Self> {
        if run.save.is_some() || run.archived != archive || run.frames.is_empty() {
            return None;
        }
        let end = run.end();
        let last = run.at(end);
        let row = last.row(0)?;
        // An ally label or a transient extra actor alone cannot authorize an export.
        if !Self::coop(run) {
            return None;
        }
        let mut samples = vec![];
        let count = if archive {
            run.frames.len().min(121)
        } else {
            1
        };
        for i in 0..count {
            let at = if count == 1 {
                end
            } else {
                end.saturating_mul(i as u64) / (count - 1) as u64
            };
            let f = run.at(at);
            if f.gap && i + 1 < count {
                continue;
            }
            let r = f.row(0)?;
            samples.push(Sample {
                ms: f.ms,
                level: num(r, "level"),
                chapter: num(r, "chapter"),
                // Keep the integer wire format without reporting a living hero as down.
                hp: r.get("hp")
                    .and_then(serde_json::Value::as_f64)
                    .filter(|hp| (0.0..=u32::MAX as f64).contains(hp))
                    .map(|hp| hp.ceil() as u64),
                damage: damage(r),
            });
        }
        let p = Self {
            hero: hero(row).into(),
            samples,
            talents: review::talents(row).into_iter().map(|t| t.0).collect(),
            objects: review::stacks(row).into_iter().collect(),
        };
        p.valid().then_some(p)
    }
}
#[derive(Default, Serialize, Deserialize, Clone)]
pub(super) struct Contact {
    pub name: String,
    #[serde(default)]
    pub platform_friend: bool,
    #[serde(default)]
    pub platform_profile: Option<String>,
    #[serde(skip)]
    pub last_live: Option<Instant>,
    pub replay: Option<Perspective>,
    #[serde(skip)]
    pub live: Option<(Instant, Perspective)>,
}
#[derive(Copy, Clone, Serialize, Deserialize, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(in crate::desktop) enum Feed {
    Live,
    Replay,
}
type Shares = BTreeMap<(String, Feed), (Instant, Perspective)>;
fn response(shares: &Shares, peer: &str, request: &[u8]) -> Vec<u8> {
    let value = serde_json::from_slice::<Feed>(request)
        .ok()
        .and_then(|feed| {
            let (since, p) = shares.get(&(peer.to_owned(), feed))?;
            (since.elapsed() < Duration::from_secs(if feed == Feed::Live { 10 } else { 1800 }))
                .then_some(p)
        });
    serde_json::to_vec(&value)
        .ok()
        .filter(|v| v.len() <= 30 * 1024)
        .unwrap_or_else(|| b"null".to_vec())
}
enum Command {
    CheckDevice(String, u64),
    CheckFriend(String, u64),
    Publish,
    Resolve(String),
    Read(String, Feed, u64),
}
enum Event {
    Checked(String, bool, u64, Option<Profile>),
    Code(Option<Published>),
    Found(Option<String>),
    Received(String, Feed, u64, Option<Perspective>),
    Failed,
}
struct Worker {
    tx: mpsc::SyncSender<Command>,
    rx: mpsc::Receiver<Event>,
    shares: Arc<Mutex<Shares>>,
}
impl Worker {
    fn start(dir: PathBuf, listen: bool, hosted: bool) -> Self {
        let (tx, commands) = mpsc::sync_channel(64);
        let (events, rx) = mpsc::sync_channel(64);
        let shares = Arc::new(Mutex::new(Shares::new()));
        let copy = shares.clone();
        std::thread::spawn(move || {
            let result = (|| -> Result<()> {
                std::fs::create_dir_all(&dir)?;
                let rt = tokio::runtime::Builder::new_multi_thread()
                    .worker_threads(2)
                    .enable_all()
                    .build()?;
                // A header status check needs only the private device service.
                let connect = || -> Result<Transport> {
                    let copy = copy.clone();
                    let (net, mut incoming) =
                        rt.block_on(Transport::open_protocol(&dir, PROTOCOL, "rw-friends"))?;
                    if hosted {
                        // Share only our game-specific social endpoint, never
                        // the private device grant or the recording worker key.
                        buddy_net::social::Store::current()?.set_game_peer("ravenswatch", &net.local_id())?;
                    }
                    rt.spawn(async move {
                        while let Some(req) = incoming.recv().await {
                            let bytes = response(&copy.lock().unwrap(), &req.peer, &req.bytes);
                            let _ = req.reply.send(bytes);
                        }
                    });
                    Ok(net)
                };
                let mut social = listen.then(&connect).transpose()?;
                while let Ok(cmd) = commands.recv() {
                    let events = events.clone();
                    if let Command::CheckDevice(id, epoch) = cmd {
                        rt.spawn(async move {
                            let profile = tokio::time::timeout(
                                Duration::from_secs(6),
                                crate::peers::settings::profile(&id),
                            )
                            .await
                            .unwrap_or_default();
                            let _ = events.try_send(Event::Checked(id, true, epoch, profile));
                        });
                        continue;
                    }
                    if hosted && matches!(&cmd, Command::Publish | Command::Resolve(_)) {
                        continue;
                    }
                    if social.is_none() {
                        social = Some(connect()?);
                    }
                    let net = social.as_ref().unwrap().clone();
                    rt.spawn(async move {
                        let event = match cmd {
                            Command::CheckDevice(..) => unreachable!(),
                            Command::CheckFriend(id, epoch) => {
                                // Unknown requests return null on the v1 protocol, without granting a feed.
                                let ok = tokio::time::timeout(
                                    Duration::from_secs(6),
                                    buddy_net::request_json::<_, ()>(&net, &id, &"Presence"),
                                )
                                .await
                                .ok()
                                .and_then(Result::ok)
                                .map(|_| Profile::default());
                                Event::Checked(id, false, epoch, ok)
                            }
                            Command::Publish => Event::Code(
                                invites::publish(Scope::Friend, net.endpoint().secret_key())
                                    .await
                                    .ok(),
                            ),
                            Command::Resolve(code) => Event::Found(
                                invites::resolve(Scope::Friend, &code)
                                    .await
                                    .ok()
                                    .filter(|id| *id != net.local_id()),
                            ),
                            Command::Read(id, feed, epoch) => {
                                let reply = tokio::time::timeout(
                                    Duration::from_secs(8),
                                    buddy_net::request_json::<_, Option<Perspective>>(
                                        &net, &id, &feed,
                                    ),
                                )
                                .await
                                .ok()
                                .and_then(Result::ok)
                                .flatten()
                                .filter(|p| {
                                    p.valid() && (feed != Feed::Live || p.samples.len() == 1)
                                });
                                Event::Received(id, feed, epoch, reply)
                            }
                        };
                        let _ = events.try_send(event);
                    });
                }
                rt.shutdown_background();
                Ok(())
            })();
            if result.is_err() {
                let _ = events.try_send(Event::Failed);
            }
        });
        Self { tx, rx, shares }
    }
}
// Only publish local recordings. A selected remote library or chat replay
// must never be treated as the player's own live session.
pub(in crate::desktop) fn latest(runs: &[Arc<Run>], recordings: &std::path::Path) -> Vec<(Feed, Perspective)> {
    let mut feeds = Vec::new();
    for (feed, archive) in [(Feed::Live, false), (Feed::Replay, true)] {
        let candidate = runs.iter()
            .filter(|r| r.file.parent() == Some(recordings) && r.archived == archive
                && r.save.is_none() && !r.frames.is_empty())
            .filter(|r| !archive || Perspective::coop(r))
            .max_by_key(|r| r.when);
        if let Some(run) = candidate {
            if !archive && !run.file.metadata().ok().and_then(|m| m.modified().ok())
                .and_then(|t| t.elapsed().ok()).is_some_and(|age| age.as_secs() < 30) {
                continue;
            }
            if let Some(p) = Perspective::from_run(run, archive) {
                feeds.push((feed,p));
            }
        }
    }
    feeds
}

#[derive(Default)]
pub(in crate::desktop) struct Friends {
    worker: Option<Worker>,
    disabled: bool,
    hosted: bool,
    platform_checked: Option<Instant>,
    // Only profiles confirmed by the current host snapshot. Route IDs are
    // internal; only the profile display name reaches the hosted game UI.
    pub(in crate::desktop::view) platform_profiles: BTreeMap<String, (String, String)>,
    pub(super) selected_platform_profile: Option<String>,
    root: Option<PathBuf>,
    pub(super) contacts: BTreeMap<String, Contact>,
    pub(super) code: Option<Published>,
    pub(super) name: String,
    pub(super) input: String,
    pub(super) message: String,
    pub(super) pending: bool,
    pub(super) selected: Option<String>,
    pub(in crate::desktop) scanned: Option<Instant>,
    pub(in crate::desktop) local_feeds: Vec<(Feed, Perspective)>,
    pub(super) kinds: BTreeMap<String, buddy_widgets::connections::Device>,
    pub(super) profiles: BTreeMap<String, Profile>,
    presence: BTreeMap<(bool, String), (Instant, bool)>,
    checked: Option<Instant>,
    friends_checked: Option<Instant>,
    epoch: u64,
    next: Option<Instant>,
    next_summary: Option<Instant>,
    busy: BTreeMap<(String, Feed), Instant>,
}
impl Friends {
    fn ensure_worker(&mut self) -> Option<&Worker> {
        if self.disabled {
            return None;
        }
        let dir = self.root.as_ref()?.clone();
        let managed = self.hosted && crate::peers::host::managed();
        let listen = managed || (!self.hosted && !self.contacts.is_empty());
        Some(self.worker.get_or_insert_with(|| Worker::start(dir, listen, managed)))
    }
    pub(super) fn load(&mut self) {
        if self.root.is_some() {
            return;
        }
        #[cfg(test)]
        if std::env::var_os("RW_BUDDY_HOME").is_none() {
            return;
        }
        let Ok(root) = crate::plugin::data_root() else {
            return;
        };
        self.kinds = std::fs::read(root.join("device-icons.json"))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        let root = root.join("friends");
        let p = root.join("contacts.json");
        if p.exists() {
            let Some(saved) = std::fs::read(p)
                .ok()
                .and_then(|v| serde_json::from_slice::<BTreeMap<String, Contact>>(&v).ok())
            else {
                self.message = "Cannot read contacts.".into();
                return;
            };
            self.contacts = saved;
        }
        self.root = Some(root);
        if !self.contacts.is_empty() {
            self.ensure_worker();
        }
    }
    fn save_kinds(&self) {
        if let Some(dir) = self.root.as_deref().and_then(|d| d.parent())
            && let Ok(bytes) = serde_json::to_vec(&self.kinds)
        {
            let _ = crate::library::atomic(&dir.join("device-icons.json"), &bytes);
        }
    }
    pub(super) fn refresh_profile(&mut self, id: &str) {
        self.profiles.remove(id);
        self.checked = None;
    }
    pub(super) fn check_friends(&mut self, ctx: &Context) {
        if self.disabled || self.contacts.is_empty() {
            return;
        }
        ctx.request_repaint_after(Duration::from_secs(1));
        if self
            .friends_checked
            .is_some_and(|t| t.elapsed() < Duration::from_secs(12))
        {
            return;
        }
        self.friends_checked = Some(Instant::now());
        let epoch = self.epoch;
        let peers: Vec<_> = self.contacts.keys()
            .filter(|id| !self.hosted || self.platform_verified(id)).cloned().collect();
        if let Some(worker) = self.ensure_worker() {
            for id in peers {
                let _ = worker.tx.try_send(Command::CheckFriend(id, epoch));
            }
        }
    }

    pub(super) fn check_devices(&mut self, devices: &BTreeSet<String>, ctx: &Context) {
        if self.disabled || self.root.is_none() {
            return;
        }
        if self
            .checked
            .is_some_and(|t| t.elapsed() < Duration::from_secs(12))
        {
            return;
        }
        self.checked = Some(Instant::now());
        self.profiles.retain(|id, _| devices.contains(id));
        self.presence
            .retain(|(device, id), _| !device || devices.contains(id));
        let count = self.kinds.len();
        self.kinds.retain(|id, _| devices.contains(id));
        if count != self.kinds.len() {
            self.save_kinds();
        }
        if devices.is_empty() {
            return;
        }
        ctx.request_repaint_after(Duration::from_secs(1));
        let epoch = self.epoch;
        if let Some(worker) = self.ensure_worker() {
            for id in devices {
                let _ = worker.tx.try_send(Command::CheckDevice(id.clone(), epoch));
            }
        }
    }
    pub(super) fn online(&self, device: bool, id: &str) -> Option<bool> {
        if !device
            && self
                .contacts
                .get(id)?
                .live
                .as_ref()
                .is_some_and(|(t, _)| t.elapsed() < Duration::from_secs(12))
        {
            return Some(true);
        }
        self.presence
            .get(&(device, id.to_owned()))
            .filter(|(at, _)| at.elapsed() < Duration::from_secs(24))
            .map(|(_, online)| *online)
    }
    pub(super) fn save(&mut self) {
        self.checked = None;
        self.friends_checked = None;
        self.presence
            .retain(|(device, id), _| *device || self.contacts.contains_key(id));
        self.epoch += 1;
        self.busy.clear();
        self.next = None;
        self.next_summary = None;
        self.persist();
    }
    fn persist(&mut self) {
        let ok = self.root.as_ref().is_some_and(|root| {
            std::fs::create_dir_all(root).is_ok()
                && serde_json::to_vec(&self.contacts).is_ok_and(|bytes| {
                    crate::library::atomic(&root.join("contacts.json"), &bytes).is_ok()
                })
        });
        if !ok {
            self.message = "Couldn’t save contacts.".into();
        }
    }
    pub(super) fn invite(&mut self, show: bool) {
        if self.hosted || self.pending {
            return;
        }
        let cmd = if show {
            Command::Publish
        } else {
            let Ok(code) = invites::normalize(&self.input) else {
                self.message = "Enter a friend code.".into();
                return;
            };
            if !label(&self.name) {
                self.message = "Enter a nickname.".into();
                return;
            }
            Command::Resolve(code)
        };
        self.pending = self
            .ensure_worker()
            .is_some_and(|w| w.tx.try_send(cmd).is_ok());
        self.message = if self.pending {
            "Connecting…"
        } else {
            "Couldn’t start sharing."
        }
        .into();
    }
    fn publish(&self) {
        let Some(worker) = &self.worker else { return };
        let mut shares = Shares::new();
        let now = Instant::now();
        for (id, _) in self.platform_profiles.values() {
            for (feed, p) in &self.local_feeds {
                if *feed == Feed::Live && self.scanned.is_none_or(|t| t.elapsed().as_secs() > 15) {
                    continue;
                }
                shares.insert((id.clone(), *feed), (now, p.clone()));
            }
        }
        *worker.shares.lock().unwrap() = shares;
    }

    fn invalidate(&mut self) {
        self.epoch += 1;
        self.busy.clear();
        self.next = None;
        self.next_summary = None;
        if let Some(worker) = &self.worker {
            worker.shares.lock().unwrap().clear();
        }
        for contact in self.contacts.values_mut() {
            contact.live = None;
            contact.last_live = None;
        }
    }

    pub(super) fn platform_verified(&self, endpoint: &str) -> bool {
        self.platform_profiles.values().any(|(id, _)| id == endpoint)
    }

    fn apply_platform_friends(&mut self, roster: BTreeMap<String, buddy_net::social::Friend>) {
        let mut claims = BTreeMap::new();
        for friend in roster.values() {
            if let Some(endpoint) = friend.game_peers.get("ravenswatch") {
                *claims.entry(endpoint.clone()).or_insert(0usize) += 1;
            }
        }
        // Ambiguous routes are never offered. A profile is the selected
        // person; the game endpoint is just its current transport route.
        let profiles: BTreeMap<_, _> = roster.into_iter().filter_map(|(profile_id, friend)| {
            let endpoint = friend.game_peers.get("ravenswatch")?;
            (claims.get(endpoint) == Some(&1)).then(|| (profile_id, (endpoint.clone(), friend.name)))
        }).collect();
        if profiles != self.platform_profiles {
            self.invalidate();
        }
        let endpoints: BTreeMap<_, _> = profiles.iter()
            .map(|(profile, (route, name))| (route.clone(), (profile.clone(), name.clone()))).collect();
        let removed: Vec<_> = self.contacts.iter().filter(|(id, c)| {
            c.platform_friend && endpoints.get(*id).is_none_or(|(profile, _)| {
                c.platform_profile.as_ref().is_some_and(|previous| previous != profile)
            })
        }).map(|(id, _)| id.clone()).collect();
        let mut changed = !removed.is_empty();
        for id in removed {
            self.contacts.remove(&id);
        }
        for (id, (profile, name)) in endpoints {
            let contact = self.contacts.entry(id).or_default();
            changed |= !contact.platform_friend || contact.name != name
                || contact.platform_profile.as_ref() != Some(&profile);
            contact.platform_friend = true;
            contact.platform_profile = Some(profile);
            contact.name = name;
        }
        self.platform_profiles = profiles;
        if changed { self.save(); }
    }

    pub(in crate::desktop) fn tick(&mut self, ctx: &Context) {
        let hosted = host_owns_social(ctx);
        if self.hosted != hosted {
            self.invalidate();
            self.worker = None;
            self.platform_profiles.clear();
            self.platform_checked = None;
            self.hosted = hosted;
        }
        let disabled =
            buddy_plugin_api::network_mode(ctx) == Some(buddy_plugin_api::NetworkMode::Disabled);
        if disabled && !self.disabled {
            if let Some(worker) = self.worker.take() {
                worker.shares.lock().unwrap().clear();
            }
            self.presence.clear();
            self.profiles.clear();
            self.checked = None;
            self.friends_checked = None;
            self.platform_checked = None;
            self.platform_profiles.clear();
            self.busy.clear();
            self.code = None;
            self.pending = false;
            self.invalidate();
        }
        self.disabled = disabled;
        self.load();
        if disabled {
            return;
        }
        if self.hosted && crate::peers::host::managed() {
            // Poll the atomic local snapshot; no network requests or blocking
            // DHT lookups are performed on the UI thread.
            if self.platform_checked.is_none_or(|t| t.elapsed() >= Duration::from_secs(1)) {
                self.platform_checked = Some(Instant::now());
                match buddy_net::social::Store::current().and_then(|s| s.friends()) {
                    Ok(roster) => self.apply_platform_friends(roster),
                    Err(_) => {
                        // Fail closed on an unreadable snapshot, keeping
                        // saved preferences for a later valid refresh.
                        self.platform_profiles.clear();
                        self.invalidate();
                    }
                }
                self.ensure_worker();
            }
            ctx.request_repaint_after(Duration::from_secs(1));
        }
        if self.next.is_none_or(|t| Instant::now() >= t) {
            self.next = Some(Instant::now() + Duration::from_secs(3));
            self.publish();
            let mut reads = vec![];
            let summary_due = self.next_summary.is_none_or(|t| Instant::now() >= t);
            if summary_due { self.next_summary = Some(Instant::now() + Duration::from_secs(30)); }
            let approved: BTreeSet<_> = self.platform_profiles.values().map(|(id, _)| id.clone()).collect();
            for (id, c) in &mut self.contacts {
                if !approved.contains(id) {
                    c.live = None;
                    continue;
                }
                if c.live
                    .as_ref()
                    .is_some_and(|(t, _)| t.elapsed() > Duration::from_secs(12))
                {
                    c.live = None;
                }
                reads.push((id.clone(), Feed::Live));
                if summary_due { reads.push((id.clone(), Feed::Replay)); }
            }
            for key in reads {
                if self
                    .busy
                    .get(&key)
                    .is_some_and(|t| t.elapsed().as_secs() < 10)
                {
                    continue;
                }
                let cmd = Command::Read(key.0.clone(), key.1, self.epoch);
                if self
                    .ensure_worker()
                    .is_some_and(|w| w.tx.try_send(cmd).is_ok())
                {
                    self.busy.insert(key, Instant::now());
                }
            }
        }
        if self.worker.is_none() {
            return;
        }
        ctx.request_repaint_after(Duration::from_millis(if self.pending { 200 } else { 1000 }));
        while let Some(event) = self.worker.as_ref().and_then(|w| w.rx.try_recv().ok()) {
            match event {
                Event::Checked(id, device, epoch, online) => {
                    if epoch == self.epoch {
                        if device && let Some(profile) = online {
                            if profile.device != buddy_widgets::connections::Device::Unknown
                                && self.kinds.insert(id.clone(), profile.device)
                                    != Some(profile.device)
                            {
                                self.save_kinds();
                            }
                            self.profiles.insert(id.clone(), profile);
                        }
                        self.presence
                            .insert((device, id), (Instant::now(), online.is_some()));
                    }
                }
                Event::Failed => {
                    self.worker = None;
                    self.invalidate();
                    self.pending = false;
                    self.message = "Friend connection unavailable.".into();
                }
                Event::Code(code) => {
                    self.pending = false;
                    if self.hosted { self.code = None; continue; }
                    self.message = if code.is_some() {
                        ""
                    } else {
                        "Couldn’t publish code."
                    }
                    .into();
                    self.code = code;
                }
                Event::Found(found) => {
                    self.pending = false;
                    if self.hosted { continue; }
                    if let Some(id) = found {
                        if self.contacts.iter().any(|(key, c)| {
                            key != &id && c.name.eq_ignore_ascii_case(self.name.trim())
                        }) {
                            self.message = "Choose a distinct nickname.".into();
                            continue;
                        }
                        self.contacts.entry(id.clone()).or_default().name =
                            self.name.trim().to_owned();
                        self.name.clear();
                        self.input.clear();
                        self.selected = Some(id);
                        self.message.clear();
                        self.save();
                    } else {
                        self.message = "Check the friend code and try again.".into();
                    }
                }
                Event::Received(id, feed, epoch, p) => {
                    if epoch != self.epoch || !self.platform_verified(&id) {
                        continue;
                    }
                    self.busy.remove(&(id.clone(), feed));
                    let Some(c) = self.contacts.get_mut(&id) else {
                        continue;
                    };
                    if let Some(p) = p {
                        match feed {
                            Feed::Live => {
                                let now = Instant::now();
                                c.last_live = Some(now);
                                c.live = Some((now, p));
                            }
                            Feed::Replay if c.replay.as_ref() != Some(&p) => {
                                c.replay = Some(p);
                                self.persist();
                            }
                            _ => {}
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn header_checks_only_confirmed_devices_and_shares_results_with_connections() {
        let tmp = crate::library::tests::Temp::new();
        let ctx = Context::default();
        let (tx, commands) = mpsc::sync_channel(4);
        let (events, rx) = mpsc::sync_channel(4);
        let mut f = Friends {
            worker: Some(Worker {
                tx,
                rx,
                shares: Default::default(),
            }),
            root: Some(tmp.0.clone()),
            ..Default::default()
        };
        let mut network = Network {
            loaded: true,
            ..Default::default()
        };
        network
            .paired
            .extend(["deck".to_owned(), "pending".to_owned()]);
        network.confirmed.insert("deck".to_owned());
        network.checked = Some(Instant::now());
        network.refresh_presence(&mut f, &ctx);
        network.refresh_presence(&mut f, &ctx);
        assert!(matches!(commands.try_recv(), Ok(Command::CheckDevice(id, 0)) if id == "deck"));
        assert!(commands.try_recv().is_err());
        assert_eq!(network.presence(&f, "deck"), Presence::Checking);
        assert_eq!(network.presence(&f, "pending"), Presence::Pending);
        for (profile, expected) in [
            (Some(Profile::default()), Presence::Online),
            (None, Presence::Offline),
        ] {
            events
                .try_send(Event::Checked("deck".into(), true, 0, profile))
                .unwrap();
            f.tick(&ctx);
            assert_eq!(network.presence(&f, "deck"), expected);
        }
        f.disabled = true;
        f.checked = None;
        network.refresh_presence(&mut f, &ctx);
        assert!(commands.try_recv().is_err());
    }

    fn run(n: usize) -> Run {
        let dir = crate::library::tests::Temp::new();
        let data=(0..150).map(|i|serde_json::json!({"version":1,"elapsed_ms":i*1000,"snapshot":{"status":"fresh","data":{"hero_name":"Scarlet","party_1_label":"secret","game_session_size":n,"level":3,"chapter":0,"hp":0.25,"damage":10+i}}}).to_string()).collect::<Vec<_>>().join("\n");
        std::fs::write(dir.recordings().join("clock.jsonl"), data).unwrap();
        (*review::Index::default().scan(&dir.0).unwrap().remove(0)).clone()
    }
    #[test]
    fn presence_is_ephemeral_and_never_grants_a_feed() {
        let mut f = Friends::default();
        f.contacts.insert("friend".into(), Contact::default());
        let key = (false, "friend".to_string());
        f.presence.insert(key.clone(), (Instant::now(), true));
        assert_eq!(f.online(false, "friend"), Some(true));
        assert_eq!(f.online(true, "friend"), None);
        f.presence
            .insert(key, (Instant::now() - Duration::from_secs(30), true));
        assert_eq!(f.online(false, "friend"), None);
        assert_eq!(
            response(&Shares::new(), "friend", br#""Presence""#),
            b"null"
        );
    }

    #[test]
    fn compared_damage_uses_the_same_breakdown_as_history() {
        let row = serde_json::json!({"dealt_attack":35.5,"dealt_power":10.});
        assert_eq!(damage(row.as_object().unwrap()), Some(45));
        assert_eq!(damage(&Row::new()), None);
    }

    #[test]
    fn only_selected_coop_stats_cross_the_boundary() {
        let mut r = run(1);
        r.archived = false;
        assert!(Perspective::from_run(&r, false).is_none());
        let mut r = run(2);
        r.archived = false;
        let p = Perspective::from_run(&r, false).unwrap();
        assert_eq!(p.samples.len(), 1);
        assert_eq!(p.samples[0].hp, Some(1));
        assert!(Perspective::from_run(&r, true).is_none());
        let mut shares = Shares::new();
        shares.insert(("a".into(), Feed::Live), (Instant::now(), p.clone()));
        let read = |s: &Shares, id, feed| response(s, id, &serde_json::to_vec(&feed).unwrap());
        assert_eq!(read(&shares, "b", Feed::Live), b"null");
        assert_eq!(read(&shares, "a", Feed::Replay), b"null");
        let bytes = read(&shares, "a", Feed::Live);
        assert_eq!(serde_json::from_slice::<Perspective>(&bytes).unwrap(), p);
        assert!(!String::from_utf8(bytes).unwrap().contains("secret"));
        shares.values_mut().next().unwrap().0 -= Duration::from_secs(11);
        assert_eq!(read(&shares, "a", Feed::Live), b"null");
        r.archived = true;
        let p = Perspective::from_run(&r, true).unwrap();
        assert!((2..=121).contains(&p.samples.len()));
        assert_eq!(p.samples.last().unwrap().ms, r.end());
        assert!(p.samples.iter().all(|s| s.hp == Some(1)));
        r.save = Some("private".into());
        assert!(Perspective::from_run(&r, true).is_none());
    }
    #[test]
    fn grants_never_persist_in_contacts() {
        let dir = crate::library::tests::Temp::new();
        let mut f = Friends {
            root: Some(dir.0.clone()),
            ..Default::default()
        };
        let mut r = run(2);
        r.archived = false;
        f.contacts.insert(
            "friend".into(),
            Contact {
                name: "Fox".into(),
                live: Some((Instant::now(), Perspective::from_run(&r, false).unwrap())),
                ..Default::default()
            },
        );

        f.save();
        let data = std::fs::read_to_string(dir.0.join("contacts.json")).unwrap();
        assert!(!data.contains("private") && !data.contains("Scarlet"));
        let c: BTreeMap<String, Contact> = serde_json::from_str(&data).unwrap();
        assert!(c["friend"].live.is_none());
        assert!(!data.contains("receive_live"));
    }

    #[test]
    fn legacy_flags_do_not_block_verified_friends_and_revocation_clears_feeds() {
        let mut f = Friends { hosted:true, ..Default::default() };
        let (tx, _) = mpsc::sync_channel(4);
        let (_, rx) = mpsc::sync_channel(4);
        f.worker = Some(Worker {tx,rx,shares:Default::default()});
        f.contacts.insert("friend".into(), serde_json::from_str(
            r#"{"name":"Fox","receive_live":false,"receive_replay":false,"replay":null}"#
        ).unwrap());
        let mut r = run(2);
        r.archived = false;
        let p = Perspective::from_run(&r,false).unwrap();
        f.scanned=Some(Instant::now());
        f.local_feeds.push((Feed::Live,p.clone()));
        f.publish();
        assert!(f.worker.as_ref().unwrap().shares.lock().unwrap().is_empty());
        let friend = buddy_net::social::Friend { name:"Fox".into(),
            game_peers:[("ravenswatch".into(),"friend".into())].into(),..Default::default() };
        f.apply_platform_friends([("profile".into(),friend)].into());
        f.publish();
        assert_eq!(f.worker.as_ref().unwrap().shares.lock().unwrap().len(),1);
        let epoch=f.epoch;
        f.scanned=None;
        f.publish();
        assert!(f.worker.as_ref().unwrap().shares.lock().unwrap().is_empty());
        f.scanned=Some(Instant::now());
        f.publish();
        f.contacts.get_mut("friend").unwrap().live=Some((Instant::now(),p));
        f.apply_platform_friends(Default::default());
        assert!(f.epoch>epoch && !f.contacts.contains_key("friend"));
        assert!(f.worker.as_ref().unwrap().shares.lock().unwrap().is_empty());
    }

    #[test]
    fn automatic_feeds_follow_local_coop_and_finish_without_remote_reexport() {
        let home = crate::library::tests::Temp::new();
        let dir = home.recordings();
        let mut r = run(2);
        r.archived=false;
        r.file=dir.join("session.jsonl");
        std::fs::write(&r.file, b"").unwrap();
        let mut runs=vec![Arc::new(r)];
        assert_eq!(latest(&runs,&dir)[0].0,Feed::Live);
        Arc::make_mut(&mut runs[0]).archived=true;
        assert_eq!(latest(&runs,&dir)[0].0,Feed::Replay);
        assert!(latest(&runs,&dir.join("other")).is_empty());
    }
    #[tokio::test]
    #[ignore = "requires local peer discovery"]
    async fn two_profiles_exchange_only_the_granted_feed() {
        let a = crate::library::tests::Temp::new();
        let b = crate::library::tests::Temp::new();
        let (server, mut rx) = Transport::open_protocol(&a.0, PROTOCOL, "rw-friends")
            .await
            .unwrap();
        let (client, _) = Transport::open_protocol(&b.0, PROTOCOL, "rw-friends")
            .await
            .unwrap();
        let mut run = run(2);
        run.archived = false;
        let p = Perspective::from_run(&run, false).unwrap();
        let mut shares = Shares::new();
        shares.insert((client.local_id(), Feed::Live), (Instant::now(), p.clone()));
        tokio::spawn(async move {
            while let Some(req) = rx.recv().await {
                let _ = req.reply.send(response(&shares, &req.peer, &req.bytes));
                shares.clear();
            }
        });
        tokio::time::sleep(Duration::from_secs(2)).await;
        for expected in [Some(p), None] {
            let got: Option<Perspective> =
                buddy_net::request_json(&client, &server.local_id(), &Feed::Live)
                    .await
                    .unwrap();
            assert_eq!(got, expected);
        }
        client.close().await;
        server.close().await;
    }
}

#[test]
fn confirmed_platform_contacts_follow_only_unique_routes() {
    let mut f = Friends { hosted: true, ..Default::default() };
    f.contacts.insert("legacy-endpoint".into(), Contact { name: "Legacy nickname".into(), ..Default::default() });
    let friend = buddy_net::social::Friend {
        name: "Fox".into(),
        game_peers: [("ravenswatch".into(), "game-endpoint".into())].into(),
        ..Default::default()
    };
    f.apply_platform_friends([("host-id".into(), friend.clone())].into());
    assert!(!f.contacts.contains_key("host-id"));
    let c = &f.contacts["game-endpoint"];
    assert!(c.platform_friend);
    assert_eq!(c.platform_profile.as_deref(), Some("host-id"));
    assert!(f.platform_verified("game-endpoint"));
    assert!(!f.platform_verified("legacy-endpoint"));

    f.apply_platform_friends([("host-id".into(), friend.clone())].into());
    assert!(f.platform_verified("game-endpoint"));
    // Handoff: same person, new route. No previous route grants transfer.
    let mut moved = friend.clone();
    moved.game_peers.insert("ravenswatch".into(), "new-route".into());
    f.apply_platform_friends([("host-id".into(), moved)].into());
    assert!(!f.contacts.contains_key("game-endpoint"));
    assert!(f.platform_verified("new-route"));
    // Refuse ambiguous game endpoint ownership, rather than picking a profile.
    f.apply_platform_friends([("host-id".into(), friend.clone()), ("other-id".into(), friend)].into());
    assert!(f.platform_profiles.is_empty());
    assert!(!f.contacts.contains_key("new-route"));
    f.apply_platform_friends(BTreeMap::new());
    assert!(!f.contacts.contains_key("game-endpoint"));
    assert!(f.contacts.contains_key("legacy-endpoint"));
    assert!(f.platform_profiles.is_empty());
}
