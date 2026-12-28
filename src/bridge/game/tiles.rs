//! Read the current scene's generated tile slots, independently of map visibility.
//! Layout references and live validation limits are in BUDDY-PLUGIN.md.
use super::{Image, menus, valid};
use crate::coach::Row;
use std::time::{Duration, Instant};

const SPAWNER_GO: u64 = 0xf7a3e8;
const SPAWNER: u64 = 0xf0e1b8;
const RESOURCE: u64 = 0xf77860;
const MAX_SLOTS: usize = 512;
const STRIDE: u64 = 0x58;
type Read<T> = Result<T, &'static str>;

#[derive(Clone, Copy, PartialEq)]
struct List {
    data: u64,
    count: usize,
}

fn list(g: &impl Image, address: u64, limit: usize) -> Read<List> {
    let count = g.word(address + 8).ok_or("list")? as usize;
    if count > limit {
        return Err("limit");
    }
    let data = if count == 0 {
        0
    } else {
        g.ptr(address).ok_or("list")?
    };
    Ok(List { data, count })
}

#[derive(PartialEq, serde::Serialize)]
struct Tile {
    #[serde(skip)]
    entity: Option<u64>,
    name: String,
    interior: bool,
    live: bool,
    weight: f32,
    #[serde(skip_serializing_if = "Option::is_none")]
    entity_xyz: Option<[i32; 3]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    xyz: Option<[i32; 3]>,
}

fn position(g: &impl Image, field: u64) -> Option<[i32; 3]> {
    let bytes = g.bytes::<12>(field)?;
    let mut xyz = [0; 3];
    for (out, chunk) in xyz.iter_mut().zip(bytes.as_chunks::<4>().0) {
        let v = f32::from_le_bytes(*chunk);
        if !v.is_finite() || v.abs() > 100_000. || (v != 0. && v.abs() < 1e-6) {
            return None;
        }
        *out = v.round() as i32;
    }
    Some(xyz)
}

fn tile(g: &impl Image, addr: u64, interior: bool) -> Read<Option<Tile>> {
    let raw = g.bytes::<0x24>(addr).ok_or("slot")?;
    let ptr = |i: usize| u64::from_le_bytes(raw[i..i + 8].try_into().unwrap());
    let resource = ptr(0x10);
    let weight = f32::from_le_bytes(raw[0x20..].try_into().unwrap());
    if resource == 0 || weight == -1. {
        return Ok(None);
    }
    if !weight.is_finite() || !valid(resource) || !g.typed(resource, RESOURCE) {
        return Err("resource");
    }
    let label = g.label(resource + 0xa0).ok_or("name")?;
    let leaf = label.rsplit(['/', '\\']).next().ok_or("name")?;
    let name = leaf.strip_suffix(".entity.ot").unwrap_or(leaf);
    if !(3..=128).contains(&name.len())
        || !name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b" _-.".contains(&b))
    {
        return Err("name");
    }
    let entity = ptr(0x18);
    let settings = ptr(8);
    let live = valid(entity) && g.typed(entity, super::ENTITY);
    Ok(Some(Tile {
        entity: live.then_some(entity),
        name: name.into(),
        interior,
        live,
        weight,
        entity_xyz: live.then(|| position(g, entity + 0x2e0)).flatten(),
        xyz: valid(settings)
            .then(|| position(g, settings + 0x10))
            .flatten(),
    }))
}

#[derive(Default, PartialEq)]
struct Census {
    scene: u64,
    head: u64,
    spawner: u64,
    lists: Vec<List>,
    tiles: Vec<Tile>,
    skipped: usize,
    issue: Option<&'static str>,
}

fn slots(g: &impl Image, spawner: u64) -> Read<Vec<List>> {
    let groups = list(g, spawner + 0x110, 32)?;
    let mut lists = Vec::new();
    let mut left = MAX_SLOTS;
    for i in 0..groups.count {
        let group = list(g, groups.data + i as u64 * 16, left)?;
        left -= group.count;
        lists.push(group);
    }
    lists.push(list(g, spawner + 0x120, left)?);
    Ok(lists)
}

#[derive(Default)]
struct Walk {
    census: Census,
    levels: Vec<u64>,
    found_go: bool,
    group: usize,
    index: usize,
}

impl Walk {
    // Follow one loaded level per step. Only a typed component owned by this
    // level's spawner entity can supply the placement lists.
    fn level(&mut self, g: &impl Image) -> Read<()> {
        let level = match self.levels.last() {
            None => self.census.head,
            Some(last) => g.ptr(last + 0x10).ok_or(if self.found_go {
                "no_component"
            } else {
                "no_spawner"
            })?,
        };
        if self.levels.len() >= 50 || self.levels.contains(&level) {
            return Err("levels");
        }
        self.levels.push(level);
        let count = g.word(level + 0x88).ok_or("objects")?.min(64);
        if count == 0 {
            return Ok(());
        }
        let objects = g.ptr(level + 0x80).ok_or("objects")?;
        for i in 0..count {
            let Some(go) = g.ptr(objects + u64::from(i) * 8) else {
                continue;
            };
            // A level can hold the secondary interface, 16 bytes into the object.
            let go = if g.typed(go, SPAWNER_GO) {
                go
            } else if g.typed(go, 0xf791d0) && g.typed(go - 16, SPAWNER_GO) {
                go - 16
            } else {
                continue;
            };
            self.found_go = true;
            let Some(entity) = g.ptr(go + 0x128) else {
                continue;
            };
            let Some(parts) = menus::members(g, entity) else {
                continue;
            };
            if let Some(part) = parts
                .into_iter()
                .find(|&p| valid(p) && g.typed(p, SPAWNER) && g.ptr(p + 8) == Some(entity))
            {
                self.census.lists = slots(g, part)?;
                self.census.spawner = part;
                break;
            }
        }
        Ok(())
    }

    fn step(&mut self, g: &impl Image, hero: u64, start: Instant) -> Read<bool> {
        let scene = menus::client_scene(g, hero).ok_or("scene")?;
        let head = g.ptr(scene + 0x658).ok_or("head")?;
        let c = &mut self.census;
        if c.scene == 0 {
            c.scene = scene;
            c.head = head;
        } else if (scene, head) != (c.scene, c.head) {
            return Err("changed");
        }
        if c.spawner == 0 {
            self.level(g)?;
            return Ok(false);
        }
        if !g.typed(c.spawner, SPAWNER) {
            return Err("changed");
        }
        for _ in 0..12 {
            let Some(group) = c.lists.get(self.group) else {
                if slots(g, c.spawner)? != c.lists {
                    return Err("changed");
                }
                if c.tiles.is_empty() {
                    return Err(c.issue.unwrap_or("empty"));
                }
                return Ok(true);
            };
            if self.index == group.count {
                self.group += 1;
                self.index = 0;
                continue;
            }
            let addr = group.data + self.index as u64 * STRIDE;
            match tile(g, addr, self.group + 1 == c.lists.len()) {
                Ok(Some(tile)) => c.tiles.push(tile),
                Ok(None) => {}
                Err(reason) => {
                    c.skipped += 1;
                    c.issue = Some(reason);
                }
            }
            self.index += 1;
            if start.elapsed() >= Duration::from_micros(500) {
                break;
            }
        }
        Ok(false)
    }
}

#[derive(Default)]
pub(super) struct Probe {
    walk: Walk,
    previous: Option<Census>,
    published: bool,
    retry: Option<Instant>,
    status: Option<&'static str>,
}

impl Probe {
    // Allocator hints only. These addresses never enter the recording.
    pub(super) fn live_entities(&self) -> impl Iterator<Item = u64> + '_ {
        self.previous
            .iter()
            .filter(|_| self.published)
            .flat_map(|c| &c.tiles)
            .filter_map(|t| {
                t.entity
                    .filter(|_| t.entity_xyz.is_some() && t.entity_xyz == t.xyz)
            })
    }

    pub(super) fn observe(
        &mut self,
        g: &impl Image,
        hero: u64,
        row: &mut Row,
        now: Instant,
        start: Instant,
    ) {
        if self.retry.is_some_and(|t| now < t) {
            return;
        }
        let result = self.walk.step(g, hero, start);
        if matches!(result, Ok(false)) {
            return;
        }
        let c = std::mem::take(&mut self.walk).census;
        let status = match result {
            Err(reason) => {
                self.previous = None;
                self.published = false;
                reason
            }
            Ok(_) if self.previous.as_ref() != Some(&c) => {
                self.previous = Some(c);
                self.published = false;
                return;
            }
            Ok(_) => {
                if !self.published {
                    row.insert(
                        "map_tiles".into(),
                        serde_json::json!({
                            "entries": c.tiles, "skipped": c.skipped, "issue": c.issue
                        }),
                    );
                    self.published = true;
                }
                "confirmed"
            }
        };
        if self.status != Some(status) {
            row.insert("tile_probe_status".into(), status.into());
            self.status = Some(status);
        }
        self.retry = Some(now + Duration::from_secs(if self.published { 30 } else { 5 }));
    }
}
