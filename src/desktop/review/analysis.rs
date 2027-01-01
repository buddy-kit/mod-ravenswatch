//! Local replay data only. Keep the compact samples outside portable reports.
use super::*;
use crate::bridge::poi::coordinates;

pub type Point = [i64; 2];
type Scope = [u64; 3];
// Local history is index zero. Remote seat IDs can be sparse, including seat four.
const TRACKS: usize = 5;

pub struct Position {
    scope: Scope,
    play_ms: Option<u64>,
    players: [Option<(u64, Point)>; TRACKS],
    standing: [Option<bool>; TRACKS],
    doors: Option<u64>,
    deaths: Option<u64>,
    landmark: Option<(Point, &'static str, u64)>,
    hidden: Option<(Point, u64)>,
    activated: Option<bool>,
    need: Option<&'static str>,
}

fn point(value: &Value) -> Option<Point> {
    let [x, _, z] = coordinates(value)?;
    Some([x, z])
}

fn landmark(probe: &Value) -> Option<(Point, &'static str)> {
    let ([x, _, z], family) = crate::bridge::poi::displayed(probe)?;
    let asset = probe["sample"]["asset"].as_str()?;
    let label = match family? {
        "teleporter" => "Teleporter",
        "stairs" if asset.ends_with("_Right") => "Stairs right",
        "stairs" => "Stairs",
        "orchard" => "Orchard",
        "well" => "Wishing Well",
        "mirror_room" => "Mirror Room",
        "stingy_jack_reward" => "Stingy Jack",
        "roc_cave" => "Roc Cave",
        "nightmare_tumor" => "Nightmare Tumor",
        "chest" if asset.contains("_Locked") => "Locked Chest",
        "chest" => "Chest",
        "dream_crystal" => "Dream Crystal",
        "watchtower" => "Vision Tower",
        "health_fountain" => "Healing Fountain",
        "blood_fountain" => "Blood Fountain",
        "key" => "Key",
        "key_keeper" => "Key Keeper",
        "grimoire" => "Grimoire",
        "leprechaun_cauldron" => "Cauldron",
        "hero_altar" => "Hero Altar",
        "refugee_camp" => "Refugee Camp",
        "cursed_room" => "Cursed Room",
        "gold_room" => "Gold Room",
        "combat_room" => "Combat Room",
        "astral_shrine" => "Astral Shrine",
        "boss_shrine" => "Boss Shrine",
        "round_table_entrance" => "Round Table",
        "ruin" => "Ruin",
        _ => return None,
    };
    Some(([x, z], label))
}

// A nearby opportunity, never a promised path or purchase.
fn objective(row: &Row) -> Option<&'static str> {
    let seconds = row.get("current_hourglass_time")?.as_f64()?;
    if !(60.0..=86400.).contains(&seconds)
        || crate::coach::limited(row)
        || row.contains_key("hero_binding_lost")
        || ["chapter_boss", "is_in_overtime"].iter().any(|key| {
            row.get(*key).is_some_and(|v| v != false && v != 0)
        })
    {
        return None;
    }
    let hp = row.get("hp")?.as_f64()?;
    let max = row.get("max_hp")?.as_f64()?;
    if hp <= 0. || hp > max {
        return None;
    }
    if hp <= max / 2. {
        return Some("Healing Fountain");
    }
    if row.get("shards")?.as_f64()? == 0. {
        return Some("Dream Crystal");
    }
    (row.get("inventory_status")? == "reconciled"
        && !row.contains_key("review_inventory_unknown")
        && row.get("item_stacks")?.is_object()
        && crate::items::balance(row).is_some()
        && crate::items::global_price_factor(row).is_some())
        .then_some("Mirror Room")
}

impl Position {
    pub(super) fn read(row: &Row) -> Option<Self> {
        let scope = [
            num(row, "marker_generation")?,
            num(row, "chapter")?,
            num(row, "combat_run")?,
        ];
        let hp = |r: &Row| r.get("hp")?.as_f64().filter(|v| *v >= 0.).map(|v| v > 0.);
        let mut standing = [None; TRACKS];
        standing[0] = hp(row);
        let mut players = [None; TRACKS];
        players[0] = Some((0, point(row.get("marker_hero_xyz")?)?));
        if let Some(party) = row.get("party_rows").and_then(Value::as_array) {
            for peer in party.iter().skip(1).take(3) {
                if let Some(slot @ 1..=4) = peer["slot"].as_u64()
                    && party.iter().skip(1).filter(|p| p["slot"] == slot).count() == 1
                    && peer.get("hero_binding_lost").is_none()
                    && peer.get("transformed_hero").is_none()
                    && peer.get("hero_unresolved").is_none()
                    && let Some(epoch) = peer["epoch"].as_u64()
                    && let Some(pos) = point(&peer["marker_hero_xyz"])
                {
                    let slot = slot as usize;
                    players[slot] = Some((epoch, pos));
                    if peer["observed_health"] == true {
                        standing[slot] = peer.as_object().and_then(hp);
                    }
                }
            }
        }
        Some(Self {
            scope,
            players,
            standing,
            play_ms: num(row, "play_ms"),
            doors: num(row, "deathdoor_hero_count").filter(|&n| n <= 4),
            deaths: num(row, "hero_deaths"),
            landmark: row.get("marker_probe").and_then(|probe| {
                let (point, name) = landmark(probe)?;
                Some((point, name, probe["id"].as_u64()?))
            }),
            need: objective(row),
            activated: row
                .get("marker_probe")
                .and_then(|v| v["sample"]["activated"].as_bool()),
            hidden: row.get("marker_probe").and_then(|probe| {
                let sample = &probe["sample"];
                let inactive = probe["change"] == "activity"
                    && sample["activated"] == false
                    && sample["display"].is_null()
                    && crate::bridge::poi::kind(sample["asset"].as_str()?) == Some("teleporter")
                    && (sample["kind"].is_null() || sample["kind"] == "teleporter");
                if !(inactive || (probe["change"] == "display_off" && sample["display"] == false))
                    || !["small", "big"].iter().all(|k| sample[*k] == false)
                {
                    return None;
                }
                Some((point(&sample["xyz"])?, probe["id"].as_u64()?))
            }),
        })
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Step {
    pub point: Point,
    pub ms: u64,
}

#[derive(Clone, Copy, Debug)]
pub struct Sighting {
    id: u64,
    pub first: u64,
    pub hidden: Option<u64>,
    pub nearby: Option<u64>,
    pub activation: Option<bool>,
    pub stale: bool,
}

#[derive(Clone, Copy)]
pub struct Stop {
    pub name: &'static str,
    pub point: Point,
    pub distance: f64,
}

#[derive(Default)]
pub struct Route {
    pub tracks: [Vec<Vec<Step>>; TRACKS],
    pub downs: Vec<(usize, Step)>,
    pub sightings: BTreeMap<Point, Sighting>,
    pub landmarks: BTreeMap<Point, &'static str>,
    pub latest: [Option<Point>; TRACKS],
    need: Option<&'static str>,
}

pub(crate) fn has_map(frames: &[Frame]) -> bool {
    frames.iter().any(|f| !f.gap && f.route.is_some())
}

impl Route {
    pub fn through(frames: &[Frame], chapter: Option<u64>) -> Self {
        let mut route = Self::default();
        let mut scope = None;
        let mut last_time = None;
        let mut previous: Option<&Position> = None;
        for frame in frames {
            route.need = None;
            if frame.gap {
                route.latest = [None; TRACKS];
                previous = None;
                for s in route.sightings.values_mut() {
                    s.stale = true;
                }
                last_time = None;
                continue;
            }
            let Some(p) = &frame.route else { continue };
            if Some(p.scope[1]) != chapter {
                continue;
            }
            let time = frame.anchor.as_ref().map_or(frame.ms, |a| a.1);
            let part = frame.anchor.as_ref().map(|a| a.0.as_ref());
            if scope != Some((part, p.scope)) {
                route = Self::default();
                scope = Some((part, p.scope));
                last_time = None;
            }
            let contiguous =
                last_time.is_some_and(|t| time.checked_sub(t).is_some_and(|dt| dt <= 2500));
            // A stopped game clock can explain a long pause at the same local point.
            let stationary_resume = !contiguous
                && last_time.is_some_and(|t| time > t)
                && previous.is_some_and(|old| {
                    old.players[0] == p.players[0]
                        && old.standing[0] == Some(true)
                        && p.standing[0] == Some(true)
                        && old.deaths == p.deaths
                        && old.doors == p.doors
                        && p.play_ms
                            .zip(old.play_ms)
                            .and_then(|(now, then)| now.checked_sub(then))
                            .is_some_and(|dt| dt <= 2500)
                });
            if !contiguous && !stationary_resume {
                for s in route.sightings.values_mut() {
                    s.stale = true;
                }
            }
            last_time = Some(time);
            route.need = p.need;
            route.latest = p.players.map(|s| s.map(|(_, point)| point));
            let prior = previous.filter(|_| contiguous);
            previous = Some(p);
            for (i, sample) in p.players.iter().enumerate() {
                let Some((epoch, pos)) = *sample else {
                    continue;
                };
                let step = Step {
                    point: pos,
                    ms: frame.ms,
                };
                let track = &mut route.tracks[i];
                if i == 0 && stationary_resume {
                    continue;
                }
                let prior =
                    prior.filter(|old| old.players[i].is_some_and(|(owner, _)| owner == epoch));
                // A party counter alone cannot identify who fell. A down can end
                // in an ally revival without ever spending a feather.
                if let Some(old) = prior
                    && old.standing[i] == Some(true)
                    && p.standing[i] == Some(false)
                    && (p.doors.zip(old.doors).is_some_and(|(a, b)| a > b)
                        || p.deaths.zip(old.deaths).is_some_and(|(a, b)| a > b))
                {
                    route.downs.push((i, step));
                }
                if prior.is_some_and(|old| old.standing[i] != Some(false))
                    && let Some(line) = track.last_mut()
                    && let Some(&Step { point: [x, z], .. }) = line.last()
                    && (x - pos[0]).pow(2) + (z - pos[1]).pow(2) <= 40 * 40
                {
                    if pos != [x, z] {
                        line.push(step);
                    }
                } else if prior.is_none_or(|old| {
                    old.standing[i] != Some(false)
                        || old.players[i] != *sample
                        || p.standing[i] != Some(false)
                }) {
                    track.push(vec![step]);
                }
            }
            if let Some((pos, id)) = p.hidden
                && let Some(s) = route.sightings.get_mut(&pos)
                && s.id == id
            {
                s.hidden = Some(frame.ms);
            }
            if let Some((pos, label, id)) = p.landmark {
                let old = route
                    .sightings
                    .get(&pos)
                    .filter(|s| s.id == id && route.landmarks.get(&pos) == Some(&label))
                    .copied();
                route.sightings.insert(
                    pos,
                    Sighting {
                        id,
                        first: old.map_or(frame.ms, |s| s.first),
                        nearby: old.and_then(|s| s.nearby),
                        activation: if label == "Teleporter" {
                            p.activated
                        } else {
                            None
                        },
                        stale: false,
                        hidden: None,
                    },
                );
                route.landmarks.insert(pos, label);
            }
            // Horizontal proximity alone says nothing about interaction or floor.
            if let Some([x, z]) = route.latest[0] {
                for (&[a, b], s) in &mut route.sightings {
                    if !s.stale
                        && s.hidden.is_none()
                        && s.nearby.is_none()
                        && (a - x).pow(2) + (b - z).pow(2) <= 25
                    {
                        s.nearby = Some(frame.ms);
                    }
                }
            }
        }
        route
    }

    // Interiors can be hundreds of units off the main map. Keep connected
    // occupied cells around the current player without joining path segments.
    pub fn focus(&mut self) {
        use std::collections::BTreeSet;
        let Some(here) = self.latest[0] else {
            return;
        };
        let cell = |p: Point| p.map(|v| v.div_euclid(64));
        let mut occupied: BTreeSet<_> = self
            .tracks
            .iter()
            .flatten()
            .flatten()
            .map(|step| &step.point)
            .chain(self.landmarks.keys())
            .copied()
            .map(cell)
            .collect();
        let mut queue = vec![cell(here)];
        while let Some([x, z]) = queue.pop() {
            if occupied.remove(&[x, z]) {
                for dx in -1..=1 {
                    for dz in -1..=1 {
                        queue.push([x + dx, z + dz]);
                    }
                }
            }
        }
        let visible = |p: Point| !occupied.contains(&cell(p));
        for (latest, lines) in self.latest.iter_mut().zip(&mut self.tracks) {
            *latest = latest.filter(|&p| visible(p));
            lines.retain(|line| visible(line[0].point));
        }
        self.downs.retain(|(_, s)| visible(s.point));
        self.landmarks.retain(|p, _| visible(*p));
        self.sightings.retain(|p, _| visible(*p));
    }

    pub fn candidate(&self, need: &'static str) -> Option<Stop> {
        let [x, z] = self.latest[0]?;
        self.landmarks
            .iter()
            .filter_map(|(pt, &label)| {
                let s = self.sightings.get(pt)?;
                if label != need || s.hidden.is_some() || s.stale || s.nearby.is_some() {
                    return None;
                }
                let d = ((pt[0] - x) as f64).hypot((pt[1] - z) as f64);
                (d <= 40.).then_some(Stop { name: need, point: *pt, distance: d })
            })
            .min_by(|a, b| a.distance.total_cmp(&b.distance))
    }

    pub fn opportunity(&self) -> Option<Stop> {
        self.candidate(self.need?)
    }

    pub fn nearest(&self) -> Option<(&'static str, f64, u64)> {
        let [x, z] = self.latest[0]?;
        self.landmarks
            .iter()
            .filter_map(|(point, &name)| {
                let sighting = self.sightings.get(point)?;
                if sighting.stale
                    || sighting.hidden.is_some()
                    || (name == "Teleporter" && sighting.activation != Some(true))
                {
                    return None;
                }
                let distance = ((point[0] - x) as f64).hypot((point[1] - z) as f64);
                Some((name, distance, sighting.first))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
    }

    pub fn distance(&self, slot: usize) -> f64 {
        self.tracks[slot]
            .iter()
            .flat_map(|line| line.windows(2))
            .map(|pair| {
                let [x, z] = pair[0].point;
                let [a, b] = pair[1].point;
                ((a - x) as f64).hypot((b - z) as f64)
            })
            .sum()
    }
}

#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Trend {
    pub chapter: Option<u64>,
    pub values: [Option<u32>; 3],
}

impl Trend {
    pub(super) fn read(row: &Row) -> Self {
        let value = |n: f64| (0.0..=u32::MAX as f64).contains(&n).then_some(n as u32);
        let stat = |key: &str| row.get(key)?.as_f64().and_then(value);
        let totals = combat::damage_totals(row);
        let saved = row
            .get("saved_damage")
            .and_then(Value::as_object)
            .or(totals.saved.filter(|_| totals.verified.is_some()));
        let total = totals.observed
            + saved.map_or(0., |s| {
                combat::KINDS
                    .iter()
                    .filter_map(|&k| s.get(k)?.as_f64())
                    .sum::<f64>()
            });
        let damage = row
            .get("damage")
            .and_then(Value::as_f64)
            .and_then(|n| combat::game_total(n, total))
            .or_else(|| (total > 0.).then_some(total))
            .and_then(value);
        Self {
            chapter: num(row, "chapter"),
            values: [stat("hp"), stat("shards"), damage],
        }
    }
}

impl Frame {
    pub fn trend(&self) -> Trend {
        self.trend
            .unwrap_or_else(|| self.row(0).map(Trend::read).unwrap_or_default())
    }
}

/// A trailing five-second rate. Never borrow damage from a later cursor position.
pub fn rolling_dps(frames: &[Frame]) -> Vec<Option<u32>> {
    const WINDOW: u64 = 5_000;
    let mut result = vec![None; frames.len()];
    let mut start = 0;
    for (i, f) in frames.iter().enumerate() {
        let t = f.trend();
        let Some(total) = t.values[2].filter(|_| !f.gap && t.chapter.is_some()) else {
            start = i + 1;
            continue;
        };
        if start == i {
            continue;
        }
        let prev = &frames[i - 1];
        let last = prev.trend();
        if last.chapter != t.chapter
            || last.values[2] > Some(total)
            || f.ms < prev.ms
            || f.ms - prev.ms > WINDOW
        {
            start = i;
            continue;
        }
        let Some(cutoff) = f.ms.checked_sub(WINDOW) else {
            continue;
        };
        if frames[start].ms > cutoff {
            continue;
        }
        // Advance once per sample, including duplicate timestamps at the boundary.
        while frames[start + 1].ms <= cutoff {
            start += 1;
        }
        let a = &frames[start];
        let b = &frames[start + 1];
        if let (Some(lo), Some(hi)) = (a.trend().values[2], b.trend().values[2]) {
            let fraction = (cutoff - a.ms) as f64 / (b.ms - a.ms) as f64;
            let gain = f64::from(total - lo) - fraction * f64::from(hi - lo);
            result[i] = Some((gain * 1000. / WINDOW as f64).round() as u32);
        }
    }
    result
}

#[derive(Default, Debug)]
pub struct Chapter {
    pub id: u64,
    pub hp_low: Option<u32>,
    pub shards: Option<i64>,
    pub damage: Option<i64>,
}

pub fn chapters(frames: &[Frame]) -> Vec<Chapter> {
    let mut list: Vec<Chapter> = vec![];
    let mut previous: Option<Trend> = None;
    for frame in frames {
        let curr = frame.trend();
        let Some(id) = curr.chapter.filter(|_| !frame.gap) else {
            previous = None;
            continue;
        };
        if list.last().is_none_or(|c| c.id != id) {
            list.push(Chapter {
                id,
                ..Default::default()
            });
        }
        let ch = list.last_mut().unwrap();
        if let Some(hp) = curr.values[0] {
            ch.hp_low = Some(ch.hp_low.map_or(hp, |low| low.min(hp)));
        }
        if let Some(prev) = previous.filter(|p| p.chapter == curr.chapter) {
            let delta = |i: usize| Some(i64::from(curr.values[i]?) - i64::from(prev.values[i]?));
            if let Some(d) = delta(1) {
                *ch.shards.get_or_insert(0) += d;
            }
            if let Some(d) = delta(2).filter(|n| *n >= 0) {
                *ch.damage.get_or_insert(0) += d;
            }
        }
        previous = Some(curr);
    }
    list
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn frame(ms: u64, x: i64) -> Frame {
        let row = json!({"chapter":0,"combat_run":1,"marker_generation":1,
            "marker_hero_xyz":[x,2,0],"party_rows":[{},{"slot":1,"epoch":1,"marker_hero_xyz":[x,0,3]}],
            "marker_probe":{"change":"display_on","id":9,"sample":{"xyz":[5,1,7],"kind":"chest",
                "asset":"Rare_Chest","display":true,"small":true,"big":true}}});
        snapshot(
            row.as_object().unwrap().clone(),
            ms,
            &mut Default::default(),
        )
    }
    #[test]
    fn stationary_pause_only_preserves_the_local_track_with_clock_evidence() {
        let mut frames = [frame(0, 0), frame(60000, 0), frame(60100, 1)];
        let segments = |f: &[Frame]| Route::through(f, Some(0)).tracks.map(|t| t.len());
        assert_eq!(segments(&frames)[0], 2);
        for f in &mut frames {
            let at = Arc::get_mut(f.route.as_mut().unwrap()).unwrap();
            at.standing[0] = Some(true);
            at.play_ms = Some(400);
        }
        assert_eq!(segments(&frames), [1, 2, 0, 0, 0]);
        for time in [None, Some(399), Some(2901)] {
            Arc::get_mut(frames[1].route.as_mut().unwrap())
                .unwrap()
                .play_ms = time;
            assert_eq!(segments(&frames)[0], 2);
        }
        let at = Arc::get_mut(frames[1].route.as_mut().unwrap()).unwrap();
        at.play_ms = Some(400);
        at.players[0] = Some((0, [1, 0]));
        assert_eq!(segments(&frames)[0], 2);
        Arc::get_mut(frames[1].route.as_mut().unwrap())
            .unwrap()
            .players[0] = Some((0, [0, 0]));
        let mut gap = frame(100, 0);
        gap.gap = true;
        let mut interrupted = frames.to_vec();
        interrupted.insert(1, gap);
        assert_eq!(segments(&interrupted)[0], 2);
    }

    #[test]
    fn map_badge_requires_a_recorded_player_position() {
        let mut sample = frame(0, 0);
        assert!(has_map(std::slice::from_ref(&sample)));
        sample.gap = true;
        assert!(!has_map(std::slice::from_ref(&sample)));
        sample.gap = false;
        sample.route = None;
        assert!(!has_map(&[sample]));
    }

    #[test]
    fn native_map_samples_keep_fractional_health_and_decimal_balances() {
        let mut row = json!({"combat_run":1,"chapter":0,"marker_generation":1,
            "marker_hero_xyz":[0,0,0],"current_hourglass_time":120.0,
            "hero_name":"Beowulf","hp":50.25,"max_hp":100.5,"shards":0.0,
            "inventory_status":"reconciled","item_stacks":{"Damage_Attack":1},
            "dream_shard_costs_modifier":1,"reduce_all_dream_shard_prices":1.0});
        let need = |r: &Value| Position::read(r.as_object().unwrap()).unwrap().need;
        assert_eq!(need(&row), Some("Healing Fountain"));
        row["hp"] = json!(50.3);
        assert_eq!(need(&row), Some("Dream Crystal"));
        row["shards"] = json!(200.0);
        assert_eq!(need(&row), Some("Mirror Room"));
        for hp in [json!(-0.1), json!(0.0), json!(100.6), Value::Null] {
            row["hp"] = hp;
            assert_eq!(need(&row), None);
        }
    }

    #[test]
    fn opportunity_needs_clock_resources_and_a_fresh_unapproached_pin() {
        let mut row = json!({"current_hourglass_time":120,"hp":70,"max_hp":100,"shards":0});
        let mut route = Route::through(&[frame(0, 0)], Some(0));
        route.need = objective(row.as_object().unwrap());
        assert_eq!(route.need, Some("Dream Crystal"));
        route.landmarks.insert([5, 7], "Wishing Well");
        assert!(route.opportunity().is_none());
        route.landmarks.insert([5, 7], "Dream Crystal");
        assert!(route.opportunity().is_some());
        route.sightings.get_mut(&[5, 7]).unwrap().nearby = Some(1);
        assert!(route.opportunity().is_none());
        row["hp"] = json!(30);
        assert_eq!(
            objective(row.as_object().unwrap()),
            Some("Healing Fountain")
        );
        for time in [json!(10), Value::Null] {
            row["current_hourglass_time"] = time;
            assert_eq!(objective(row.as_object().unwrap()), None);
        }
    }

    #[test]
    fn target_stop_needs_verified_prices_and_a_visible_pin_in_this_chapter() {
        let mut row = json!({"current_hourglass_time":120,"hp":70,"max_hp":100,"shards":200,
            "hero_name":"Beowulf","inventory_status":"reconciled","item_stacks":{"Damage_Attack":1},
            "dream_shard_costs_modifier":1,"reduce_all_dream_shard_prices":1});
        let mut frames = [frame(0, 0), frame(500, 0)];
        let p = Arc::get_mut(frames[0].route.as_mut().unwrap()).unwrap();
        p.need = objective(row.as_object().unwrap());
        p.landmark = Some(([12, 0], "Mirror Room", 9));
        let next = |f: &[Frame]| Route::through(f, Some(0)).opportunity();
        assert_eq!(next(&frames[..1]).unwrap().point, [12, 0]);
        let p = Arc::get_mut(frames[1].route.as_mut().unwrap()).unwrap();
        p.need = Some("Mirror Room");
        p.landmark = None;
        p.hidden = Some(([12, 0], 9));
        assert!(next(&frames).is_none());
        let p = Arc::get_mut(frames[1].route.as_mut().unwrap()).unwrap();
        p.scope[1] = 1;
        p.hidden = None;
        assert!(Route::through(&frames, Some(1)).opportunity().is_none());
        for key in ["inventory_status", "dream_shard_costs_modifier", "shards", "item_stacks"] {
            let mut missing = row.clone();
            missing.as_object_mut().unwrap().remove(key);
            assert!(objective(missing.as_object().unwrap()).is_none());
        }
        for flag in ["is_in_overtime", "chapter_boss"] {
            row[flag] = json!(true);
            assert!(objective(row.as_object().unwrap()).is_none());
            row[flag] = json!(false);
        }
        row["coverage"] = json!("layout_only");
        assert!(objective(row.as_object().unwrap()).is_none());
    }

    #[test]
    fn approach_and_activation_require_separate_evidence() {
        let mut frames = [frame(0, 0), frame(500, 5), frame(5000, 6)];
        for f in &mut frames {
            let p = Arc::get_mut(f.route.as_mut().unwrap()).unwrap();
            p.landmark = Some(([5, 0], "Teleporter", 42));
        }
        let first = Route::through(&frames[..1], Some(0));
        assert!(first.nearest().is_none());
        assert_eq!(first.sightings[&[5, 0]].nearby, Some(0));
        Arc::get_mut(frames[1].route.as_mut().unwrap())
            .unwrap()
            .activated = Some(true);
        assert!(Route::through(&frames[..2], Some(0)).nearest().is_some());
        Arc::get_mut(frames[2].route.as_mut().unwrap())
            .unwrap()
            .landmark = None;
        let after = Route::through(&frames, Some(0));
        assert!(after.sightings[&[5, 0]].stale);
        assert!(after.nearest().is_none());
        assert!(Route::through(&frames, Some(1)).sightings.is_empty());
    }
    #[test]
    fn visibility_is_bound_to_the_same_marker_and_cursor() {
        let mut frames = [frame(0, 0), frame(1000, 1), frame(2000, 2), frame(3000, 3)];
        for (i, id) in [(1, 10), (2, 9)] {
            let p = Arc::get_mut(frames[i].route.as_mut().unwrap()).unwrap();
            p.landmark = None;
            p.hidden = Some(([5, 7], id));
        }
        let status = |n| Route::through(&frames[..n], Some(0)).sightings[&[5, 7]];
        assert_eq!(
            Route::through(&frames[..2], Some(0)).nearest().unwrap().0,
            "Chest"
        );
        assert!(Route::through(&frames[..3], Some(0)).nearest().is_none());
        assert_eq!(status(2).hidden, None);
        assert_eq!(status(3).hidden, Some(2000));
        assert_eq!(status(4).hidden, None);
        assert_eq!(status(4).first, 0);
    }
    #[test]
    fn route_breaks_at_holes_teleports_and_controller_replacements() {
        let mut frames = [
            frame(0, 0),
            frame(1000, 1),
            frame(2000, 110),
            frame(6000, 111),
        ];
        Arc::get_mut(frames[1].route.as_mut().unwrap())
            .unwrap()
            .players[1]
            .as_mut()
            .unwrap()
            .0 = 2;
        let r = Route::through(&frames, Some(0));
        assert_eq!(r.tracks[0].len(), 3);
        assert_eq!(r.distance(0), 1.);
        assert_eq!(r.tracks[1].len(), 4);
        assert_eq!(r.landmarks.len(), 1);
        assert!(Route::through(&frames, Some(1)).tracks[0].is_empty());
        Arc::get_mut(frames[3].route.as_mut().unwrap())
            .unwrap()
            .scope[0] = 2;
        assert_eq!(
            Route::through(&frames, Some(0)).tracks[0],
            vec![vec![Step {
                point: [111, 0],
                ms: 6000
            }]]
        );
    }
    #[test]
    fn map_follows_unique_seats_through_reordering() {
        let sample = |ms, seats: [u64; 2]| {
            let peer = |slot| json!({"slot":slot,"epoch":1,"marker_hero_xyz":[slot,0,ms]});
            let row = json!({"chapter":0,"combat_run":1,"marker_generation":1,
                "marker_hero_xyz":[0,0,0],"party_rows":[{},peer(seats[0]),peer(seats[1])]});
            snapshot(row.as_object().unwrap().clone(), ms, &mut Default::default())
        };
        let frames = [sample(0,[4,2]),sample(1,[2,4]),sample(2,[4,4])];
        let r = Route::through(&frames[..2], Some(0));
        assert_eq!(r.distance(4), 1.);
        assert_eq!(r.distance(2), 1.);
        assert!(r.tracks[1].is_empty());
        assert!(Route::through(&frames,Some(0)).latest[4].is_none());
    }

    #[test]
    fn pin_only_observed_downs_and_split_after_revival() {
        let mut frames = [frame(0, 0), frame(1000, 1), frame(2000, 1), frame(3000, 3)];
        for (f, up) in frames.iter_mut().zip([true, false, false, true]) {
            let at = Arc::get_mut(f.route.as_mut().unwrap()).unwrap();
            at.standing[0] = Some(true);
            at.standing[1] = Some(up);
            at.doors = Some(u64::from(!up));
        }
        let route = Route::through(&frames, Some(0));
        assert_eq!(
            route.downs,
            [(
                1,
                Step {
                    point: [1, 3],
                    ms: 1000
                }
            )]
        );
        assert_eq!(route.tracks[1].len(), 2);
        assert!(Route::through(&frames[..1], Some(0)).downs.is_empty());
        Arc::get_mut(frames[0].route.as_mut().unwrap())
            .unwrap()
            .players[1]
            .as_mut()
            .unwrap()
            .0 = 8;
        assert!(Route::through(&frames, Some(0)).downs.is_empty());
        frames[0].gap = true;
        assert!(Route::through(&frames, Some(0)).downs.is_empty());
    }
    #[test]
    fn viewport_follows_separate_interiors_both_ways() {
        let frames = [
            frame(0, 0),
            frame(1000, 1),
            frame(2000, 450),
            frame(3000, 10),
        ];
        let mut inside = Route::through(&frames[..3], Some(0));
        inside.focus();
        assert_eq!(
            inside.tracks[0],
            vec![vec![Step {
                point: [450, 0],
                ms: 2000
            }]]
        );
        assert!(inside.landmarks.is_empty());
        let mut outside = Route::through(&frames, Some(0));
        outside.focus();
        assert_eq!(outside.tracks[0].len(), 2);
        assert_eq!(outside.landmarks.len(), 1);
    }

    #[test]
    fn no_hidden_or_unverified_locations() {
        let mut probe = json!({"id":4,"change":"initial","sample":{"kind":"chest","asset":"Rare_Chest",
            "xyz":[1,2,3],"display":true,"big":true,"small":false}});
        assert!(landmark(&probe).is_none());
        probe["sample"]["small"] = json!(true);
        assert!(landmark(&probe).is_some());
        probe["sample"]["xyz"] = json!([1, 0, 1000001]);
        assert!(landmark(&probe).is_none());
        let row = json!({"combat_run":1,"chapter":0,"marker_generation":1,"marker_hero_xyz":[0,0,0],
            "party_rows":[{},{"slot":2,"epoch":0,"marker_hero_xyz":[1,1,1]}]});
        assert!(Position::read(row.as_object().unwrap()).unwrap().players[1].is_none());
    }
    #[test]
    fn dps_uses_elapsed_time_and_never_looks_ahead() {
        let mut frames = vec![];
        for (ms, total) in [
            (0, 100),
            (2000, 300),
            (5000, 600),
            (5000, 700),
            (6000, 700),
            (10000, 700),
        ] {
            let mut f = frame(ms, 0);
            f.trend = Some(Trend {
                chapter: Some(0),
                values: [None, None, Some(total)],
            });
            frames.push(f);
        }
        let rates = rolling_dps(&frames);
        assert_eq!(
            rates,
            [None, None, Some(100), Some(120), Some(100), Some(0)]
        );
        assert_eq!(rates[..3], rolling_dps(&frames[..3]));
        assert_eq!(chapters(&frames)[0].damage, Some(600));
    }

    #[test]
    fn dps_restarts_after_discontinuities() {
        for reason in 0..6 {
            let mut frames: Vec<_> = (0..=12)
                .map(|i| {
                    let mut f = frame(i * 1000, 0);
                    f.trend = Some(Trend {
                        chapter: Some(0),
                        values: [None, None, Some(100 + i as u32)],
                    });
                    f
                })
                .collect();
            match reason {
                0 => frames[6].gap = true,
                1 => frames[6].trend.as_mut().unwrap().values[2] = None,
                2 => frames[6].trend.as_mut().unwrap().values[2] = Some(0),
                3 => frames[6].trend.as_mut().unwrap().chapter = Some(1),
                4 => frames[6].ms = 0,
                _ => frames[6].ms = 20_000,
            }
            let rates = rolling_dps(&frames);
            assert_eq!(rates[5], Some(1));
            assert!(rates[6..11].iter().all(Option::is_none));
            assert_eq!(rates[12], Some(1));
        }
    }

    #[test]
    fn chapter_changes_ignore_gaps_missing_readings_and_resets() {
        let mut frames: Vec<_> = (0..6).map(|i| frame(i, 0)).collect();
        for (f, (chapter, shards, damage)) in frames.iter_mut().zip([
            (0, Some(100), 100),
            (0, Some(75), 210),
            (0, Some(1000), 300),
            (0, None, 400),
            (0, Some(80), 40),
            (1, Some(200), 500),
        ]) {
            f.trend = Some(Trend {
                chapter: Some(chapter),
                values: [Some(56), shards, Some(damage)],
            });
        }
        frames[2].gap = true;
        let list = chapters(&frames);
        assert_eq!((list[0].shards, list[0].damage), (Some(-25), Some(110)));
        assert_eq!((list[1].shards, list[1].damage), (None, None));
        assert_eq!(list[1].hp_low, Some(56));
    }
}
#[derive(Clone, Default)]
pub struct Ally {
    pub slot: u64,
    pub hero: String,
    pub low: Option<u32>,
    pub gain: Option<u64>,
    pub since: u64,
    previous: Option<u32>,
}

// Work backwards from the visible party. A seat is only valid for a single binding.
pub fn allies(frames: &[Frame]) -> Vec<Ally> {
    let Some(last) = frames.last().filter(|f| !f.gap) else {
        return vec![];
    };
    let mut list = vec![];
    for i in 1..last.party.len().min(4) {
        let Some(key) = last.member(i) else { continue };
        let row = &last.party[i];
        let Some(slot) = num(row, "slot").filter(|n| (1..=4).contains(n)) else {
            continue;
        };
        if num(row, "epoch").is_none() || last.selected(Some(&key)) != i {
            continue;
        }
        let mut a = Ally {
            slot,
            hero: hero(row).to_owned(),
            ..Default::default()
        };
        for f in frames.iter().rev() {
            if f.gap {
                break;
            }
            let index = f.selected(Some(&key));
            if index == 0 {
                break;
            }
            let peer = &f.party[index];
            if hero(peer) != a.hero {
                break;
            }
            a.since = f.ms;
            let trend = Trend::read(peer);
            if peer.get("observed_health").is_some_and(|v| v == true)
                && let Some(hp) = trend.values[0]
            {
                a.low = Some(a.low.map_or(hp, |low| low.min(hp)));
            }
            if let Some((later, earlier)) = a.previous.zip(trend.values[2])
                && later >= earlier
            {
                *a.gain.get_or_insert(0) += u64::from(later - earlier);
            }
            a.previous = trend.values[2];
        }
        list.push(a);
    }
    list
}

#[test]
fn ally_damage_is_not_joined_across_seat_replacements() {
    let sample = |ms, epoch, damage| {
        let mut f = snapshot(
            serde_json::json!({"chapter":0})
                .as_object()
                .unwrap()
                .clone(),
            ms,
            &mut Default::default(),
        );
        f.party=Arc::from([f.party[0].clone(),serde_json::json!({"hero_name":"Beowulf","slot":1,"epoch":epoch,"hp":42,"observed_health":true,"damage":damage,"dealt_attack":damage}).as_object().unwrap().clone()]);
        f
    };
    let frames = [sample(0, 1, 1), sample(100, 2, 100), sample(200, 2, 140)];
    let ally = allies(&frames).remove(0);
    assert_eq!((ally.since, ally.low, ally.gain), (100, Some(42), Some(40)));
}

#[test]
fn same_hero_allies_follow_their_slots_across_reordering_only_within_one_recording() {
    let sample = |ms, part: &str, values: [(u64, u64); 2]| {
        let mut f = snapshot(
            serde_json::json!({"chapter":0,"combat_run":2})
                .as_object()
                .unwrap()
                .clone(),
            ms,
            &mut Default::default(),
        );
        f.anchor = Some((Arc::from(part), ms));
        let peer =
            |(slot, damage)| {
                serde_json::json!({
            "hero_name":"Beowulf","slot":slot,"epoch":1,"damage":damage,"dealt_attack":damage
        }).as_object().unwrap().clone()
            };
        f.party = Arc::from([f.party[0].clone(), peer(values[0]), peer(values[1])]);
        f
    };
    let frames = [
        sample(0, "first", [(4, 10), (2, 20)]),
        sample(100, "second", [(2, 50), (4, 110)]),
        sample(200, "second", [(4, 170), (2, 60)]),
    ];
    let rows = allies(&frames);
    assert_eq!(rows.len(), 2);
    assert_eq!(
        (rows[0].slot, rows[0].since, rows[0].gain),
        (4, 100, Some(60))
    );
    assert_eq!((rows[1].slot, rows[1].gain), (2, Some(10)));
    assert_eq!(frames[2].selected(frames[0].member(1).as_ref()), 0);
    assert!(allies(&[sample(0, "same", [(4, 10), (4, 20)])]).is_empty());
}
