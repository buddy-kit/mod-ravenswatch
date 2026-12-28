//! Replay diagnostics only. Proximity is evidence of a visit, never proof of a clear.
use super::{BTreeMap, Row, markers::coordinates, number, text};
use serde::Serialize;
use std::collections::VecDeque;

type Point = [i64; 3];
const WINDOW: u64 = 10_000;
const ACTION_TOLERANCE: u64 = 1500;

#[derive(Default)]
pub(super) struct Visits {
    scope: Option<(u64, u64, u64)>,
    recent: VecDeque<(u64, Point)>,
    actions: VecDeque<(u64, &'static str)>,
    keys: BTreeMap<u64, Point>,
    hand: Option<Hand>,
    doubles: VecDeque<(u64, String)>,
    previous: Option<Stats>,
    last_time: Option<u64>,
    keepers: BTreeMap<Point, bool>,
    interiors: Vec<(Point, &'static str)>,
    inside: Option<Interior>,
    exit: Option<(u64, &'static str, Point)>,
}

struct Hand {
    time: u64,
    stacks: Vec<(String, u64)>,
}

struct Interior {
    kind: &'static str,
    center: Point,
    entry: u64,
    surface: Option<Point>,
    reached_center: bool,
    entry_shards: Option<f64>,
    last_inside: Option<f64>,
}

#[derive(Serialize)]
pub(super) struct Observation {
    chapter: u64,
    play_ms: u64,
    asset: String,
    evidence: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    near_ms_ago: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    shard_delta: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    doubled_item: Option<String>,
}

struct Stats {
    hp: Option<f64>,
    vitality: Option<f64>,
    power: Option<f64>,
    shards: Option<f64>,
    level: Option<u64>,
}

impl Stats {
    fn read(row: &Row) -> Self {
        let stat = |k| row.get(k).and_then(|v| v.as_f64());
        Self {
            hp: stat("hp"),
            vitality: stat("vitality"),
            power: stat("attack_power"),
            shards: stat("shards"),
            level: number(row, "level"),
        }
    }

    fn interaction(&self, before: &Self) -> Option<&'static str> {
        let delta = |a: Option<f64>, b: Option<f64>| a.zip(b).map(|(x, y)| x - y);
        if delta(self.hp, before.hp).is_some_and(|x| x < 0.)
            && delta(self.power, before.power).is_some_and(|x| (x - 0.05).abs() < 0.001)
        {
            return Some("blood_fountain");
        }
        if self.level.is_some()
            && self.level == before.level
            && delta(self.hp, before.hp).is_some_and(|x| x > 0.)
            && delta(self.vitality, before.vitality).is_some_and(|x| (x - 0.10).abs() < 0.001)
        {
            return Some("health_fountain");
        }
        if delta(self.shards, before.shards).is_some_and(|x| x > 0.) {
            return Some("dream_crystal");
        }
        None
    }
}

fn menu(row: &Row) -> Option<&'static str> {
    match text(row, "selection_kind")? {
        "refugee" if text(row, "selection_context").is_some() => Some("refugee_camp"),
        "item_or_reward" => {
            let cards = text(row, "stock_probe")?;
            if cards.starts_with("Power_Up_Grimoire_") {
                Some("grimoire")
            } else if cards.starts_with("Power_Up_Astral_") {
                Some("astral_shrine")
            } else if cards.split('|').count() >= 2 {
                Some("chest")
            } else {
                None
            }
        }
        _ => None,
    }
}

fn distance(a: Point, b: Point) -> i64 {
    a.into_iter().zip(b).map(|(x, y)| (x - y).pow(2)).sum()
}

fn near(a: Point, b: Point, kind: &str) -> bool {
    if kind == "refugee_camp" {
        return (a[1] - b[1]).abs() <= 6 && (a[0] - b[0]).pow(2) + (a[2] - b[2]).pow(2) <= 100;
    }
    distance(a, b) <= 25
}

fn interior(tile: &serde_json::Value) -> Option<(Point, &'static str)> {
    if tile["interior"] != true {
        return None;
    }
    let name = tile["name"].as_str()?;
    if name == "Underground_Tree_Quest_Round_Table_Room" {
        return Some((coordinates(&tile["xyz"])?, "round_table_entrance"));
    }
    let (_, room) = name.split_once("_Thieves_Stashes_")?;
    let (label, _) = room.split_once("_Room_Underground_")?;
    let kind = match label {
        "Gold" => "gold_room",
        "Mirror" => "mirror_room",
        "Combat" => "combat_room",
        "Cursed" => "cursed_room",
        _ => return None,
    };
    Some((coordinates(&tile["xyz"])?, kind))
}

impl Visits {
    // Only count two copies when the confirmed hand and the actual inventory delta agree.
    fn rewards(&mut self, now: u64, row: &Row) {
        self.doubles.retain(|(t, _)| now - *t <= WINDOW);
        let Some(stacks) = row.get("item_stacks").and_then(|v| v.as_object()) else {
            self.hand = None;
            return;
        };
        let count = |id: &str| match stacks.get(id) {
            Some(v) => v.as_u64(),
            None => Some(0),
        };
        if let Some(Hand {
            time: t,
            stacks: hand,
        }) = self.hand.take()
            && now - t <= ACTION_TOLERANCE
        {
            let mut gained = hand
                .iter()
                .filter(|(id, n)| count(id).and_then(|v| v.checked_sub(*n)) == Some(2));
            if let Some((id, _)) = gained.next()
                && gained.next().is_none()
            {
                if self.doubles.len() == 8 {
                    self.doubles.pop_front();
                }
                self.doubles.push_back((t, id.clone()));
            }
        }
        if menu(row) == Some("chest")
            && let Some(cards) = text(row, "stock_probe")
        {
            let hand = cards
                .split('|')
                .take(6)
                .filter(|id| !id.is_empty() && id.len() <= 120)
                .filter_map(|id| Some((id.to_owned(), count(id)?)))
                .collect();
            self.hand = Some(Hand {
                time: now,
                stacks: hand,
            });
        }
    }

    pub fn observe(
        &mut self,
        row: &Row,
        counts: &mut BTreeMap<&'static str, usize>,
        out: &mut Vec<Observation>,
    ) {
        let (Some(run), Some(chapter), Some(now)) = (
            number(row, "combat_run"),
            number(row, "chapter"),
            number(row, "play_ms"),
        ) else {
            *self = Self::default();
            return;
        };
        let generation = number(row, "marker_generation");
        if self
            .scope
            .is_some_and(|(r, c, g)| r != run || c != chapter || generation.is_some_and(|v| v != g))
            || self.last_time.is_some_and(|t| now < t || now - t > WINDOW)
        {
            *self = Self::default();
        }
        if let Some(g) = generation {
            self.scope = Some((run, chapter, g));
        }
        if self.scope.is_none() {
            return;
        }
        self.last_time = Some(now);
        if let Some(tiles) = row.get("map_tiles").and_then(|m| m["entries"].as_array()) {
            self.interiors = tiles.iter().take(512).filter_map(interior).collect();
            for tile in tiles.iter().take(512) {
                if tile["interior"] == false
                    && tile["name"]
                        .as_str()
                        .is_some_and(|s| s.ends_with("_Key_Keeper"))
                    && let Some(center) = coordinates(&tile["xyz"])
                    && self.keepers.len() < 64
                {
                    self.keepers.entry(center).or_default();
                }
            }
        }
        self.recent.retain(|(t, _)| now - *t <= WINDOW);
        self.actions.retain(|(t, _)| now - *t <= WINDOW);
        self.rewards(now, row);
        let stats = Stats::read(row);
        if let Some(p) = row
            .get("marker_hero_xyz")
            .and_then(coordinates)
            .filter(|_| generation.is_some())
        {
            if self.recent.len() == 128 {
                self.recent.pop_front();
            }
            self.room(now, p, chapter, stats.shards, counts, out);
            self.recent.push_back((now, p));
            for (&center, seen) in &mut self.keepers {
                if !*seen
                    && distance(p, center) <= 100
                    && self
                        .recent
                        .iter()
                        .any(|(t, q)| now - *t >= 1000 && distance(*q, center) <= 100)
                {
                    *seen = true;
                    *counts.entry("native_near_key_keeper").or_default() += 1;
                    out.push(Observation {
                        chapter,
                        play_ms: now,
                        asset: "key_keeper".into(),
                        evidence: "native_near_key_keeper",
                        near_ms_ago: Some(0),
                        shard_delta: None,
                        doubled_item: None,
                    });
                }
            }
        }
        let action = menu(row).or_else(|| {
            self.previous
                .as_ref()
                .and_then(|prev| stats.interaction(prev))
        });
        if let Some(kind) = action
            && self.actions.back() != Some(&(now, kind))
        {
            if self.actions.len() == 128 {
                self.actions.pop_front();
            }
            self.actions.push_back((now, kind));
        }
        self.previous = Some(stats);
        if generation.is_some()
            && let Some(probe) = row.get("marker_probe")
        {
            self.marker(row, probe, chapter, now, counts, out);
        }
    }

    fn marker(
        &mut self,
        row: &Row,
        probe: &serde_json::Value,
        chapter: u64,
        now: u64,
        counts: &mut BTreeMap<&'static str, usize>,
        out: &mut Vec<Observation>,
    ) {
        let sample = &probe["sample"];
        let (Some(asset), Some(xyz)) = (
            sample["asset"]
                .as_str()
                .filter(|s| !s.is_empty() && s.len() <= 120),
            coordinates(&sample["xyz"]),
        ) else {
            return;
        };
        let Some(id) = probe["id"].as_u64().filter(|id| *id != 0) else {
            return;
        };
        let prior_key = self.keys.remove(&id);
        let is_key = asset == "Collectible_Ingredient_Key";
        if is_key
            && sample["state_words"]["detected"] == 1
            && sample["display"] == true
            && sample["big"] == true
            && sample["small"] == true
            && self.keys.len() < 64
        {
            self.keys.insert(id, xyz);
        }
        if probe["change"] != "display_off"
            || sample["display"] != false
            || sample["big"] != false
            || sample["small"] != false
        {
            return;
        }
        let kind = sample["kind"].as_str().unwrap_or("");
        let proximity = self
            .recent
            .iter()
            .rev()
            .find(|(_, p)| near(*p, xyz, kind))
            .map(|(t, _)| now - *t);
        let evidence = if number(row, "is_in_boss_fighting") == Some(1)
            || number(row, "is_boss_awake") == Some(1)
        {
            "native_boss_transition"
        } else if self
            .inside
            .as_ref()
            .is_some_and(|room| room.reached_center && room.kind == kind)
        {
            "native_inside_room"
        } else if self.exit.is_some_and(|(t, k, entrance)| {
            k == kind && now - t <= 2 * WINDOW && distance(entrance, xyz) <= 12 * 12
        }) {
            self.exit = None;
            "native_recent_room_exit"
        } else if proximity.is_none() {
            "native_no_nearby_sample"
        } else if is_key && prior_key == Some(xyz) && sample["state_words"]["detected"] == 0 {
            "native_nearby_key_transition"
        } else if self.actions.iter().any(|(t, k)| {
            *k == kind
                && self
                    .recent
                    .iter()
                    .any(|(u, p)| t.abs_diff(*u) <= ACTION_TOLERANCE && near(*p, xyz, kind))
        }) {
            match kind {
                "blood_fountain" | "health_fountain" => "native_nearby_stat_change",
                "dream_crystal" => "native_nearby_shard_gain",
                _ => "native_nearby_menu",
            }
        } else {
            "native_nearby_position"
        };
        let mut doubled_item = None;
        if evidence == "native_nearby_menu"
            && kind == "chest"
            && asset.contains("_Basic_Chest_Locked_")
            // The one-second position sample can precede the hand, then the inventory settles.
            && let Some(index) = self.doubles.iter().position(|(t, _)| {
                self.recent
                    .iter()
                    .any(|(u, p)| t.abs_diff(*u) <= ACTION_TOLERANCE + 1000 && near(*p, xyz, kind))
            })
        {
            doubled_item = self.doubles.remove(index).map(|(_, item)| item);
            *counts.entry("native_locked_chest_double").or_default() += 1;
        }
        *counts.entry(evidence).or_default() += 1;
        out.push(Observation {
            chapter,
            play_ms: now,
            asset: asset.into(),
            evidence,
            near_ms_ago: proximity,
            shard_delta: None,
            doubled_item,
        });
    }

    fn room(
        &mut self,
        now: u64,
        p: Point,
        chapter: u64,
        shards: Option<f64>,
        counts: &mut BTreeMap<&'static str, usize>,
        out: &mut Vec<Observation>,
    ) {
        if let Some(room) = &mut self.inside
            && distance(room.center, p) <= 80 * 80
        {
            room.reached_center |= distance(room.center, p) <= 40 * 40;
            room.last_inside = shards;
            return;
        }
        if let Some(room) = self.inside.take()
            && room.reached_center
            && now > room.entry
        {
            self.exit = room.surface.map(|entrance| (now, room.kind, entrance));
            *counts.entry("native_interior_exit").or_default() += 1;
            out.push(Observation {
                chapter,
                play_ms: now,
                asset: room.kind.into(),
                evidence: "native_interior_exit",
                near_ms_ago: None,
                doubled_item: None,
                shard_delta: room
                    .last_inside
                    .zip(room.entry_shards)
                    .map(|(end, start)| end - start),
            });
        }
        // A teleport can land in the approach corridor. Keep its balance only
        // if a later position confirms the room and the entrance was unique.
        let surface = self.recent.back().and_then(|&(t, prev)| {
            (now - t <= 3000 && distance(prev, p) > 160 * 160).then_some(prev)
        });
        let mut candidates = self
            .interiors
            .iter()
            .filter(|(q, _)| distance(*q, p) <= 80 * 80);
        if let Some(&(center, kind)) = candidates.next()
            && candidates.next().is_none()
        {
            let reached_center = distance(center, p) <= 40 * 40;
            if reached_center || surface.is_some() {
                self.exit = None;
                self.inside = Some(Interior {
                    center,
                    kind,
                    entry: now,
                    surface,
                    reached_center,
                    entry_shards: shards,
                    last_inside: None,
                });
            }
        }
    }
}

#[cfg(test)]
mod tests;
