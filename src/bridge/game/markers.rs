//! Read-only marker diagnostics for the verified image. Component activity
//! alone does not establish that the player can see or use a POI.
use crate::bridge::poi;
mod sweep;
use super::{Image, Region, menus, resource, valid};
use crate::coach::Row;
use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    time::{Duration, Instant},
};

const BUDGET: Duration = Duration::from_millis(1);
const SLICES_PER_TICK: usize = 6;
const INSPECTIONS_PER_TICK: usize = 48;
const LIMIT: usize = 64;
const LOCATION_LIMIT: usize = 128;
const STEP: Duration = Duration::from_millis(100);

#[derive(Clone, PartialEq, serde::Serialize)]
struct Observation {
    // Internal only. A recycled entity at the same coordinates starts a new watch.
    #[serde(skip)]
    identity: (u64, u64, usize, Vec<(usize, u64, u64)>),
    asset: String,
    kind: Option<&'static str>,
    xyz: [i32; 3],
    big: Option<bool>,
    small: Option<bool>,
    display: Option<bool>,
    detected: Option<bool>,
    activated: Option<bool>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    state_words: BTreeMap<&'static str, u32>,
}

pub(super) fn position(g: &impl Image, entity: u64) -> Option<[i32; 3]> {
    let bytes = g.bytes::<12>(entity + 0x2e0)?;
    let mut xyz = [0; 3];
    for (coord, chunk) in xyz.iter_mut().zip(bytes.as_chunks::<4>().0) {
        let v = f32::from_le_bytes(*chunk);
        if !v.is_finite() || v.abs() > 1_000_000. {
            return None;
        }
        *coord = v.round() as i32;
    }
    Some(xyz)
}

pub(super) fn local_position(g: &impl Image, hero: u64) -> Option<[i32; 3]> {
    let bound = super::binding(g, hero)?;
    let xyz = position(g, bound.entity)?;
    (super::binding(g, hero) == Some(bound)).then_some(xyz)
}

fn read(g: &impl Image, entity: u64) -> Result<Observation, &'static str> {
    if !g.typed(entity, super::ENTITY) {
        return Err("stale");
    }
    let template = g.ptr(entity + 0x28).ok_or("template")?;
    let asset = resource(g, entity).ok_or("resource")?;
    let kind = poi::kind(&asset);
    if asset.len() > 120 || (kind.is_none() && !poi::may_have_marker(&asset)) {
        return Err("unrelated");
    }
    let array = g.ptr(entity + 0x190).ok_or("components")?;
    let parts = menus::members(g, entity).ok_or("components")?;
    let xyz = position(g, entity).ok_or("position")?;
    let mut obs = Observation {
        identity: (template, array, parts.len(), Vec::new()),
        asset,
        kind,
        xyz,
        big: None,
        small: None,
        display: None,
        detected: None,
        activated: None,
        state_words: BTreeMap::new(),
    };
    let mut owner = None;
    for (i, &part) in parts.iter().enumerate() {
        if !valid(part) || g.ptr(part + 8) != Some(entity) {
            continue;
        }
        let Some(settings) = g.ptr(part + 0x10) else {
            continue;
        };
        owner.get_or_insert((i, part, settings));
        let Some(name) = g.label(settings + 0xe8) else {
            continue;
        };
        let (slot, role) = match name.as_str() {
            "Hero Presence Big Minimap Marker" | "Minimap Big Marker" => (&mut obs.big, "big"),
            "Hero Presence Small Minimap Marker" | "Minimap Small Marker" => {
                (&mut obs.small, "small")
            }
            "State Minimap Marker Displayed" => (&mut obs.display, "display"),
            "State Hero Presence Detected" => (&mut obs.detected, "detected"),
            "State Teleporter Activated" => (&mut obs.activated, "activated"),
            _ => continue,
        };
        // The component's active bit and its state value may diverge.
        // Preserve only binary samples, without assuming polarity.
        if role != "big"
            && role != "small"
            && g.typed(part, 0xf32fa8)
            && let Some(value @ 0..=1) = g.word(part + 0x48)
        {
            obs.state_words.insert(role, value);
        }
        obs.identity.3.push((i, part, settings));
        let enabled = g.bytes::<1>(part + 0x64).ok_or("state")?[0] & 8 != 0;
        if slot.replace(enabled).is_some() {
            return Err("duplicate_state");
        }
    }
    let anchor = owner.ok_or("owner")?;
    if obs.big.is_none() && obs.small.is_none() {
        if kind.is_none() {
            return Err("no_marker");
        }
        // Location-only objects still need a stable owned component.
        if obs.identity.3.is_empty() {
            obs.identity.3.push(anchor);
        }
    }
    if g.ptr(entity + 0x28) != Some(template)
        || g.ptr(entity + 0x190) != Some(array)
        || g.word(entity + 0x198) != Some(parts.len() as u32)
        || obs.identity.3.iter().any(|&(i, part, settings)| {
            g.ptr(array + i as u64 * 8) != Some(part)
                || g.ptr(part + 0x10) != Some(settings)
                || g.ptr(part + 8) != Some(entity)
        })
    {
        return Err("changed");
    }
    Ok(obs)
}

impl Observation {
    fn has_signal(&self) -> bool {
        self.big.is_some()
            || self.small.is_some()
            || self.detected.is_some()
            || self.display.is_some()
            || self.activated.is_some()
    }
}

struct Watch {
    entity: u64,
    id: u64,
    last: Observation,
    confirmed: Option<Observation>,
    checked: u64,
}

#[derive(Default)]
pub(super) struct Probe {
    last: Option<Instant>,
    restart: Option<Instant>,
    last_position: Option<(Instant, [i32; 3])>,
    last_sample: Option<Instant>,
    tiles: super::tiles::Probe,
    pages: sweep::Sweep,
    buffer: Vec<u8>,
    buffer_start: u64,
    prime_pending: bool,
    cursor: usize,
    pass_bytes: u64,
    pass_attempted: u64,
    watches: VecDeque<Watch>,
    locations: BTreeSet<(String, [i32; 3])>,
    sequence: u64,
    ticks: u64,
    scanned: u64,
    inspected: u64,
    rejected: BTreeMap<&'static str, u64>,
    lost: u64,
    failed_pages: u64,
    passes: u64,
    finished: u64,
}

impl Probe {
    fn finish_if_drained(&mut self) {
        if self.pages.is_empty() && self.cursor == self.buffer.len() {
            self.finished = self.passes;
        }
    }

    fn load_slice(&mut self, g: &impl Image, hero: u64, now: Instant) -> bool {
        if self.pages.is_empty() {
            // A long pass can restart within this same tick.
            self.finish_if_drained();
            if self.restart.is_some_and(|t| now < t) {
                return false;
            }
            let ranges = menus::search_order(g.regions(), Some(hero));
            self.restart = Some(now + Duration::from_secs(30));
            if ranges.is_empty() {
                return false;
            }
            self.pass_bytes = ranges.iter().map(|r| r.end - r.start).sum();
            self.pass_attempted = 0;
            self.passes += 1;
            self.pages = sweep::Sweep::new(ranges);
        }
        self.pages.prioritize(self.tiles.live_entities());
        let Some(page) = self.pages.next_slice() else {
            return false;
        };
        let n = page.end - page.start;
        self.pass_attempted += n;
        self.buffer_start = page.start;
        self.cursor = 0;
        self.buffer.resize(n as usize, 0);
        if g.copy(page.start, &mut self.buffer) {
            self.scanned += n;
            self.prime_pending = true;
        } else {
            self.failed_pages += 1;
            self.buffer.clear();
        }
        true
    }

    fn discover(
        &mut self,
        g: &impl Image,
        hero: u64,
        now: Instant,
        start: Instant,
        menus: &mut menus::Menus,
    ) {
        let needle = (g.base() + super::ENTITY).to_le_bytes();
        let find = memchr::memmem::Finder::new(&needle);
        let mut slices = 0;
        let mut inspected = 0;
        while inspected < INSPECTIONS_PER_TICK && start.elapsed() < BUDGET {
            if self.cursor == self.buffer.len() {
                if slices == SLICES_PER_TICK || !self.load_slice(g, hero, now) {
                    break;
                }
                slices += 1;
                continue;
            }
            // If copying exhausted the budget, prime the retained slice next tick.
            if std::mem::take(&mut self.prime_pending) {
                menus.prime_selection(g, self.buffer_start, &self.buffer);
                continue;
            }
            // Resume dense pages next tick. A buffered match is only a hint.
            let Some(offset) = find.find(&self.buffer[self.cursor..]) else {
                self.cursor = self.buffer.len();
                continue;
            };
            self.cursor += offset;
            let entity = self.buffer_start + self.cursor as u64;
            self.cursor += needle.len();
            if !valid(entity) || self.watches.iter().any(|w| w.entity == entity) {
                continue;
            }
            inspected += 1;
            self.inspected += 1;
            let last = match read(g, entity) {
                Ok(obs) => obs,
                Err(reason) => {
                    *self.rejected.entry(reason).or_default() += 1;
                    continue;
                }
            };
            if !last.has_signal() {
                let key = (last.asset.clone(), last.xyz);
                if self.locations.contains(&key)
                    || self.watches.iter().any(|w| {
                        !w.last.has_signal() && w.last.asset == last.asset && w.last.xyz == last.xyz
                    })
                {
                    continue;
                }
                if self.locations.len()
                    + self.watches.iter().filter(|w| !w.last.has_signal()).count()
                    >= LOCATION_LIMIT
                {
                    *self.rejected.entry("location_limit").or_default() += 1;
                    continue;
                }
            }
            if self.watches.len() >= LIMIT {
                *self.rejected.entry("watch_limit").or_default() += 1;
                continue;
            }
            self.sequence += 1;
            self.watches.push_back(Watch {
                entity,
                id: self.sequence,
                last,
                confirmed: None,
                checked: self.ticks,
            });
            break;
        }
    }

    pub(super) fn observe(
        &mut self,
        g: &impl Image,
        hero: u64,
        row: &mut Row,
        now: Instant,
        menus: &mut menus::Menus,
    ) {
        if self.last.is_some_and(|t| now.duration_since(t) < STEP) {
            return;
        }
        self.last = Some(now);
        let start = Instant::now();
        self.ticks += 1;
        self.prioritize_watch(now);
        // A watch must never confirm itself twice in the same poll.
        for i in 0..self.watches.len().min(4) {
            if i > 0 && start.elapsed() >= BUDGET / 2 {
                break;
            }
            self.refresh(g, row);
            if row.contains_key("marker_probe") {
                break;
            }
        }
        if start.elapsed() < BUDGET / 2 {
            self.tiles.observe(g, hero, row, now, start);
        }
        let event = row.contains_key("marker_probe")
            || row.contains_key("map_tiles")
            || self.ticks % 100 == 1;
        if (event
            || self
                .last_position
                .is_none_or(|(t, _)| now.duration_since(t) >= Duration::from_millis(500)))
            && let Some(xyz) = local_position(g, hero)
        {
            // A stationary heartbeat keeps the route continuous without bridging missing reads.
            if event
                || self.last_sample.is_none_or(|t| {
                    let seconds = if row.contains_key("party_rows") { 1 } else { 2 };
                    now.duration_since(t) >= Duration::from_secs(seconds)
                })
                || self.last_position.is_none_or(|(_, last)| last != xyz)
            {
                self.last_sample = Some(now);
                row.insert("marker_hero_xyz".into(), xyz.into());
            }
            self.last_position = Some((now, xyz));
        }
        self.discover(g, hero, now, start, menus);
        self.finish_if_drained();
        if self.ticks % 100 == 1 {
            row.insert(
                "marker_scan".into(),
                serde_json::json!({
                    "bytes": self.scanned, "tracked": self.watches.len(), "candidates":self.sequence,
                    "capacity": LIMIT, "locations": self.locations.len(), "passes_finished": self.finished,
                    "inspected":self.inspected, "rejected": self.rejected, "lost":self.lost,
                    "failed_pages":self.failed_pages, "passes_started":self.passes,
                    "tile_slices": self.pages.priority_reads,
                    "pass_bytes": self.pass_bytes, "pass_attempted": self.pass_attempted
                }),
            );
        }
    }

    // Leave the first slot in round-robin order. Promote at most one watch
    // before polling, so it cannot confirm twice in a single tick.
    fn prioritize_watch(&mut self, now: Instant) {
        if self.watches.len() <= 4 {
            return;
        }
        let hero = self
            .last_position
            .filter(|(t, _)| now.duration_since(*t) <= Duration::from_secs(2));
        let next = self
            .watches
            .iter()
            .enumerate()
            .skip(1)
            .filter_map(|(i, w)| {
                let pending = w.confirmed.as_ref() != Some(&w.last);
                let near = hero.is_some_and(|(_, xyz)| {
                    xyz.into_iter()
                        .zip(w.last.xyz)
                        .map(|(a, b)| i64::from(a - b).pow(2))
                        .sum::<i64>()
                        <= 32 * 32
                });
                (pending || near).then_some((!pending, w.checked, i))
            })
            .min();
        if let Some((_, _, i)) = next
            && i > 1
        {
            let watch = self.watches.remove(i).unwrap();
            self.watches.insert(1, watch);
        }
    }

    fn refresh(&mut self, g: &impl Image, row: &mut Row) {
        if let Some(mut watch) = self.watches.pop_front() {
            let Ok(next) = read(g, watch.entity) else {
                self.lost += 1;
                return;
            };
            if next.identity != watch.last.identity
                || next.asset != watch.last.asset
                || next.xyz != watch.last.xyz
            {
                self.lost += 1;
                return;
            }
            if next == watch.last && watch.confirmed.as_ref() != Some(&next) {
                let change = match (
                    watch.confirmed.as_ref().and_then(|o| o.display),
                    next.display,
                ) {
                    (Some(false), Some(true)) => "display_on",
                    (Some(true), Some(false)) => "display_off",
                    _ if watch.confirmed.is_none() => "initial",
                    _ => "activity",
                };
                watch.confirmed = Some(next.clone());
                row.insert(
                    "marker_probe".into(),
                    serde_json::json!({"id":watch.id,"change":change,"sample":next}),
                );
            }
            // A confirmed coordinate cannot report activity. Rediscover changes on later passes.
            if watch.confirmed.is_some() && !next.has_signal() {
                self.locations.insert((next.asset, next.xyz));
                return;
            }
            watch.checked = self.ticks;
            watch.last = next;
            self.watches.push_back(watch);
        }
    }
}

#[test]
fn rollover_counts_the_previous_pass_only_after_draining_its_last_slice() {
    struct Pages;
    impl Image for Pages {
        fn base(&self) -> u64 {
            0x140000000
        }
        fn regions(&self) -> Vec<Region> {
            std::iter::once(0x10000..0x100000).collect()
        }
        fn copy(&self, _: u64, _: &mut [u8]) -> bool {
            true
        }
    }
    let mut probe = Probe::default();
    let now = Instant::now();
    loop {
        assert!(probe.load_slice(&Pages, 0x11000, now));
        if probe.pages.is_empty() {
            break;
        }
        probe.cursor = probe.buffer.len();
    }
    probe.finish_if_drained();
    assert_eq!(probe.finished, 0);
    probe.cursor = probe.buffer.len();
    assert!(probe.load_slice(&Pages, 0x11000, now + Duration::from_secs(31)));
    assert_eq!((probe.passes, probe.finished), (2, 1));
}
