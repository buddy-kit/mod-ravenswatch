// Archived probes repeat a rolling window. Attribute a display transition
// only to the same tracked marker within one chapter generation.
use super::{BTreeMap, Row, number, text};

#[derive(Default)]
pub(super) struct Markers {
    native_generation: Option<(u64, u64, u64)>,
    // Last complete display state by watch, including asset and position.
    displays: BTreeMap<u64, (String, [i64; 3], bool)>,
    generation: Option<(u64, u64)>,
    last: u64,
    pending: BTreeMap<u64, String>,
}

pub(super) use crate::bridge::poi::coordinates;

impl Markers {
    pub fn gap(&mut self) {
        self.displays.clear();
        self.pending.clear();
    }

    fn native_display(&mut self, row: &Row, counts: &mut BTreeMap<&'static str, usize>) {
        let Some(generation) = number(row, "marker_generation") else {
            return;
        };
        let (Some(run), Some(chapter)) = (number(row, "combat_run"), number(row, "chapter")) else {
            self.displays.clear();
            return;
        };
        let scope = (run, chapter, generation);
        if self.native_generation != Some(scope) {
            self.native_generation = Some(scope);
            self.displays.clear();
        }
        let Some(probe) = row.get("marker_probe") else {
            return;
        };
        let Some(id) = probe["id"].as_u64().filter(|id| *id != 0) else {
            return;
        };
        let sample = &probe["sample"];
        let prior = self.displays.remove(&id);
        let (Some(asset), Some(xyz), Some(on)) = (
            sample["asset"]
                .as_str()
                .filter(|s| !s.is_empty() && s.len() <= 120),
            coordinates(&sample["xyz"]),
            sample["display"].as_bool(),
        ) else {
            return;
        };
        if sample["big"] != on || sample["small"] != on {
            return;
        }
        let previous = prior
            .filter(|(name, pos, _)| name == asset && *pos == xyz)
            .map(|(_, _, shown)| shown);
        match (probe["change"].as_str(), on, previous) {
            (Some("initial"), true, _) => {
                *counts.entry("native_first_seen_displayed").or_default() += 1;
                return;
            }
            (Some("initial"), false, _) | (Some("display_on"), true, Some(false)) => {}
            (Some("display_off"), false, Some(true)) => {
                *counts.entry("native_display_cycle").or_default() += 1;
            }
            (Some("activity"), _, Some(last)) if last == on => {}
            _ => return,
        }
        if self.displays.len() < 64 {
            self.displays.insert(id, (asset.into(), xyz, on));
        }
    }

    pub fn observe(&mut self, row: &Row, counts: &mut BTreeMap<&'static str, usize>) {
        self.native_display(row, counts);
        // Native samples describe component activity, separate from historical reveal events.
        if let Some(probe) = row.get("marker_probe")
            && let Some(sample) = probe.get("sample")
        {
            if number(row, "combat_run").is_some()
                && number(row, "chapter").is_some()
                && number(row, "marker_generation").is_some()
                && row.get("marker_hero_xyz").and_then(coordinates).is_some()
                && let Some((_, family)) = crate::bridge::poi::displayed(probe)
            {
                let key = if family.is_some() {
                    "native_route_named_samples"
                } else {
                    "native_route_unknown_samples"
                };
                *counts.entry(key).or_default() += 1;
            }
            let marker = sample["big"].is_boolean() || sample["small"].is_boolean();
            let location = sample["kind"].is_string()
                && sample["asset"].is_string()
                && coordinates(&sample["xyz"]).is_some();
            let key = match probe["change"].as_str() {
                _ if !marker && !location => None,
                Some("initial") if !marker => Some("native_poi_location"),
                Some("initial") => Some("native_initial"),
                Some("display_on") if sample["display"] == true => Some("native_display_on"),
                Some("display_off") if sample["display"] == false => Some("native_display_off"),
                Some("activity") => Some("native_activity"),
                _ => None,
            };
            if let Some(key) = key {
                *counts.entry(key).or_default() += 1;
            }
        }
        let (Some(run), Some(map), Some(events)) = (
            number(row, "combat_run"),
            number(row, "map_generation"),
            text(row, "map_signals"),
        ) else {
            self.pending.clear();
            return;
        };
        if self.generation != Some((run, map)) {
            self.generation = Some((run, map));
            self.pending.clear();
            self.last = 0;
        }
        if ["map_probe_lost", "map_signal_drops"]
            .iter()
            .any(|k| number(row, k).is_some_and(|n| n > 0))
        {
            self.pending.clear();
            return;
        }
        for event in events.split('|').take(128) {
            let mut fields = event.split(':');
            let [
                Some(serial),
                Some(kind),
                Some(owner),
                Some(_),
                Some(_),
                Some(probe),
                Some(asset),
                Some(bits),
                Some(_),
                Some(_),
            ] = std::array::from_fn(|_| fields.next())
            else {
                continue;
            };
            let (Ok(serial), Ok(owner)) = (serial.parse::<u64>(), owner.parse::<u64>()) else {
                continue;
            };
            if serial <= self.last {
                continue;
            }
            if serial != self.last + 1 {
                self.pending.clear();
            }
            self.last = serial;
            if fields.next().is_some() || owner == 0 || asset.len() > 160 {
                self.pending.remove(&owner);
                continue;
            }
            match kind {
                "reveal" => {
                    self.pending.remove(&owner);
                    if probe == "tracking"
                        && asset != "-"
                        && !asset.is_empty()
                        && self.pending.len() < 128
                        && bits == "big-,small-,display-,detected-"
                    {
                        self.pending.insert(owner, asset.into());
                    }
                }
                "state" => {
                    let expected = self.pending.remove(&owner);
                    let label = match bits {
                        "big+,small+,display+,detected-" if expected.as_deref() == Some(asset) => {
                            let room = match asset {
                                "Thieves_Stashes_Mirror_Room_Minimap_Marker" => {
                                    Some("mirror_reveals")
                                }
                                "Thieves_Stashes_Gold_Room_Minimap_Marker" => {
                                    Some("gold_room_reveals")
                                }
                                "Thieves_Stashes_Combat_Room_Minimap_Marker" => {
                                    Some("combat_room_reveals")
                                }
                                "Thieves_Stashes_Cursed_Room_Minimap_Marker" => {
                                    Some("cursed_room_reveals")
                                }
                                _ => None,
                            };
                            if let Some(key) = room {
                                *counts.entry(key).or_default() += 1;
                            }
                            "named_reveals"
                        }
                        "big-,small-,display-,detected-" if asset != "-" && !asset.is_empty() => {
                            "named_hidden"
                        }
                        _ => continue,
                    };
                    *counts.entry(label).or_default() += 1;
                }
                _ => {}
            }
        }
    }
}

#[test]
fn display_needs_matching_owner_asset_and_generation() {
    let mirror = "Thieves_Stashes_Mirror_Room_Minimap_Marker";
    let sample = |generation, events: String| serde_json::json!({"combat_run":2,"map_generation":generation,"map_signals":events});
    let reveal = sample(
        1,
        format!("10:reveal:7:79057:6:tracking:{mirror}:big-,small-,display-,detected-:-:-"),
    );
    let show = |generation, owner, asset| {
        sample(
            generation,
            format!("11:state:{owner}:-:-:-:{asset}:big+,small+,display+,detected-:-:-"),
        )
    };
    for (event, expected) in [
        (show(1, 7, mirror), 1),
        (show(2, 7, mirror), 0),
        (show(1, 8, mirror), 0),
        (show(1, 7, "Other"), 0),
    ] {
        let mut state = Markers::default();
        let mut counts = BTreeMap::new();
        for row in [&reveal, &event, &event] {
            state.observe(row.as_object().unwrap(), &mut counts);
        }
        assert_eq!(
            counts.get("mirror_reveals").copied().unwrap_or_default(),
            expected
        );
    }
}

#[test]
fn room_types_require_a_complete_transition() {
    for (room, key) in [
        ("Gold", "gold_room_reveals"),
        ("Combat", "combat_room_reveals"),
        ("Cursed", "cursed_room_reveals"),
    ] {
        let asset = format!("Thieves_Stashes_{room}_Room_Minimap_Marker");
        let mut state = Markers::default();
        let mut counts = BTreeMap::new();
        let events = format!(
            "1:reveal:8:-:-:tracking:{asset}:big-,small-,display-,detected-:-:-|2:state:8:-:-:-:{asset}:big+,small+,display+,detected-:-:-"
        );
        for drops in [1, 0, 0] {
            let row = serde_json::json!({"combat_run":1,"map_generation":1,"map_signals":events,"map_signal_drops":drops});
            state.observe(row.as_object().unwrap(), &mut counts);
            assert_eq!(
                counts.get(key).copied().unwrap_or_default(),
                usize::from(drops == 0)
            );
        }
        assert_eq!(counts["named_reveals"], 1);
        assert!(!counts.contains_key("mirror_reveals"));
    }
}

#[test]
fn native_display_activity_never_counts_as_a_reveal() {
    let mut state = Markers::default();
    let mut counts = BTreeMap::new();
    for change in ["initial", "display_on", "display_off", "unknown"] {
        let row = serde_json::json!({"marker_probe":{"change":change,"sample":{"big":true,"display":true}}});
        state.observe(row.as_object().unwrap(), &mut counts);
    }
    assert_eq!(
        counts,
        BTreeMap::from([("native_initial", 1), ("native_display_on", 1)])
    );
}

#[test]
fn location_only_samples_never_count_as_map_reveals() {
    let mut state = Markers::default();
    let mut counts = BTreeMap::new();
    for xyz in [
        serde_json::json!([8, 0, -4]),
        serde_json::json!([8, null, 3]),
    ] {
        let row = serde_json::json!({"marker_probe": {
            "change":"initial",
            "sample":{"kind":"well","asset":"Wishing_Well_Avalon_T2","xyz":xyz}
        }});
        state.observe(row.as_object().unwrap(), &mut counts);
    }
    assert_eq!(counts, BTreeMap::from([("native_poi_location", 1)]));
}

#[test]
fn native_cycles_require_the_same_marker_from_hidden_to_displayed_and_back() {
    let probe = |change: &str, shown: bool| {
        serde_json::json!({
            "combat_run":1, "chapter":0, "marker_generation":1,
            "marker_probe":{"id":1, "change":change, "sample":{
                "asset":"Thieves_Stashes_Cursed_Room_Minimap_Marker", "xyz":[9,0,-66],
                "big":shown, "small":shown, "display":shown, "detected":false
            }}
        })
    };
    let initial = probe("initial", false);
    let on = probe("display_on", true);
    let off = probe("display_off", false);
    for field in [
        "same",
        "gap",
        "combat_run",
        "chapter",
        "marker_generation",
        "id",
        "asset",
        "xyz",
        "big",
        "small",
        "initial",
    ] {
        let mut state = Markers::default();
        let mut counts = BTreeMap::new();
        let mut middle = on.clone();
        match field {
            "same" | "gap" => {}
            "id" => middle["marker_probe"]["id"] = 2.into(),
            "initial" => middle["marker_probe"]["change"] = "initial".into(),
            "asset" => middle["marker_probe"]["sample"]["asset"] = "Other".into(),
            "xyz" => middle["marker_probe"]["sample"]["xyz"] = serde_json::json!([8, 0, -66]),
            "big" | "small" => middle["marker_probe"]["sample"][field] = false.into(),
            _ => middle[field] = 2.into(),
        }
        for row in [&initial, &middle] {
            state.observe(row.as_object().unwrap(), &mut counts);
        }
        if field == "gap" {
            state.gap();
        }
        for row in [&probe("activity", true), &off, &off] {
            state.observe(row.as_object().unwrap(), &mut counts);
        }
        assert_eq!(
            counts
                .get("native_display_cycle")
                .copied()
                .unwrap_or_default(),
            usize::from(field == "same"),
            "{field}"
        );
        assert_eq!(
            counts.contains_key("native_first_seen_displayed"),
            field == "initial"
        );
        assert!(!counts.contains_key("cursed_room_reveals"));
    }
}

#[test]
fn route_counts_require_positions_and_matching_visible_assets() {
    let mut row = serde_json::json!({
        "combat_run":1, "chapter":1, "marker_generation":1,
        "marker_probe":{"id":1, "change":"initial","sample":{
            "asset":"Roc_Cave_Minimap_Marker_Location", "xyz":[10,0,-12],
            "big":true,"small":true,"display":true
        }}
    });
    let mut state = Markers::default();
    let mut counts = BTreeMap::new();
    state.observe(row.as_object().unwrap(), &mut counts);
    row["marker_hero_xyz"] = serde_json::json!([2,0,6]);
    state.observe(row.as_object().unwrap(), &mut counts);
    row["marker_probe"]["sample"]["kind"] = "well".into();
    state.observe(row.as_object().unwrap(), &mut counts);
    row["marker_probe"]["sample"]["big"] = false.into();
    state.observe(row.as_object().unwrap(), &mut counts);
    assert_eq!(counts["native_route_named_samples"], 1);
    assert_eq!(counts["native_route_unknown_samples"], 1);
    assert!(!counts.contains_key("named_reveals"));
}
