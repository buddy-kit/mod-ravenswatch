//! Read-only marker diagnostics for the verified image. Component activity
//! alone does not establish that the player can see or use a POI.
use super::{Image, Region, menus, resource, valid};
use crate::coach::Row;
use std::{
    collections::VecDeque,
    time::{Duration, Instant},
};

const LIMIT: usize = 64;
const STEP: Duration = Duration::from_millis(100);

#[derive(Clone, PartialEq, serde::Serialize)]
struct Observation {
    // Internal only. A recycled entity at the same coordinates starts a new watch.
    #[serde(skip)]
    identity: (u64, u64, usize, Vec<(usize, u64, u64)>),
    asset: String,
    xyz: [i32; 3],
    big: Option<bool>,
    small: Option<bool>,
    display: Option<bool>,
    detected: Option<bool>,
    activated: Option<bool>,
}

fn read(g: &impl Image, entity: u64) -> Option<Observation> {
    let template = g.ptr(entity + 0x28)?;
    let asset = resource(g, entity)?;
    if asset.len() > 120 || !asset.to_ascii_lowercase().contains("minimap_marker") {
        return None;
    }
    let array = g.ptr(entity + 0x190)?;
    let parts = menus::members(g, entity)?;
    let mut xyz = [0; 3];
    for (i, coord) in xyz.iter_mut().enumerate() {
        let v = g.float(entity + 0x2e0 + i as u64 * 4)?;
        if v.abs() > 1_000_000. {
            return None;
        }
        *coord = v.round() as i32;
    }
    let mut obs = Observation {
        identity: (template, array, parts.len(), Vec::new()),
        asset,
        xyz,
        big: None,
        small: None,
        display: None,
        detected: None,
        activated: None,
    };
    for (i, &part) in parts.iter().enumerate() {
        if !valid(part) || g.ptr(part + 8) != Some(entity) {
            continue;
        }
        let Some(settings) = g.ptr(part + 0x10) else {
            continue;
        };
        let Some(name) = g.label(settings + 0xe8) else {
            continue;
        };
        let slot = match name.as_str() {
            "Hero Presence Big Minimap Marker" | "Minimap Big Marker" => &mut obs.big,
            "Hero Presence Small Minimap Marker" | "Minimap Small Marker" => &mut obs.small,
            "State Minimap Marker Displayed" => &mut obs.display,
            "State Hero Presence Detected" => &mut obs.detected,
            "State Teleporter Activated" => &mut obs.activated,
            _ => continue,
        };
        obs.identity.3.push((i, part, settings));
        let enabled = g.bytes::<1>(part + 0x64)?[0] & 8 != 0;
        if slot.replace(enabled).is_some()
            || g.ptr(array + i as u64 * 8)? != part
            || g.ptr(part + 0x10)? != settings
            || g.ptr(part + 8)? != entity
        {
            return None;
        }
    }
    if obs.big.is_none() && obs.small.is_none() {
        return None;
    }
    (g.ptr(entity + 0x28)? == template
        && g.ptr(entity + 0x190)? == array
        && g.word(entity + 0x198)? as usize == parts.len())
    .then_some(obs)
}

struct Watch {
    entity: u64,
    id: u64,
    last: Observation,
    confirmed: Option<Observation>,
}

#[derive(Default)]
pub(super) struct Probe {
    last: Option<Instant>,
    restart: Option<Instant>,
    pages: Vec<Region>,
    buffer: Vec<u8>,
    candidates: VecDeque<u64>,
    watches: VecDeque<Watch>,
    sequence: u64,
    ticks: u64,
    scanned: u64,
}

impl Probe {
    fn discover(&mut self, g: &impl Image, hero: u64, now: Instant) {
        if self.pages.is_empty() {
            if self.restart.is_some_and(|t| now < t) {
                return;
            }
            self.pages = menus::search_order(g.regions(), Some(hero));
            self.restart = Some(now + Duration::from_secs(30));
        }
        let Some(page) = self.pages.last_mut() else {
            return;
        };
        let start = page.start;
        let n = (page.end - start).min(256 * 1024) as usize;
        page.start += n as u64;
        if page.is_empty() {
            self.pages.pop();
        }
        self.buffer.resize(n, 0);
        if !g.copy(start, &mut self.buffer) {
            return;
        }
        self.scanned += n as u64;
        let needle = (g.base() + super::ENTITY).to_le_bytes();
        for offset in memchr::memmem::find_iter(&self.buffer, &needle) {
            let entity = start + offset as u64;
            if valid(entity) && !self.watches.iter().any(|w| w.entity == entity) {
                self.candidates.push_back(entity);
                if self.candidates.len() >= 256 {
                    break;
                }
            }
        }
    }

    pub(super) fn observe(&mut self, g: &impl Image, hero: u64, row: &mut Row, now: Instant) {
        if self.last.is_some_and(|t| now.duration_since(t) < STEP) {
            return;
        }
        self.last = Some(now);
        let start = Instant::now();
        self.ticks += 1;
        if self.ticks % 100 == 1 {
            row.insert(
                "marker_scan".into(),
                serde_json::json!({
                    "bytes": self.scanned, "tracked": self.watches.len(), "candidates":self.sequence
                }),
            );
        }
        if let Some(mut watch) = self.watches.pop_front()
            && let Some(next) = read(g, watch.entity)
            && next.identity == watch.last.identity
            && next.asset == watch.last.asset
            && next.xyz == watch.last.xyz
        {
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
            watch.last = next;
            self.watches.push_back(watch);
        }
        if self.watches.len() >= LIMIT || start.elapsed() >= Duration::from_millis(1) {
            return;
        }
        if self.candidates.is_empty() {
            self.discover(g, hero, now);
        }
        for i in 0..24 {
            if i > 0 && start.elapsed() >= Duration::from_millis(1) {
                break;
            }
            let Some(entity) = self.candidates.pop_front() else {
                break;
            };
            if let Some(last) = read(g, entity) {
                self.sequence += 1;
                self.watches.push_back(Watch {
                    entity,
                    id: self.sequence,
                    last,
                    confirmed: None,
                });
                break;
            }
        }
    }
}
