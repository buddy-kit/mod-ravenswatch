// Archived probes repeat a rolling window. Attribute a display transition
// only to the same tracked marker within one chapter generation.
use super::{BTreeMap, Row, number, text};

#[derive(Default)]
pub(super) struct Markers {
    generation: Option<(u64, u64)>,
    last: u64,
    pending: BTreeMap<u64, String>,
}

impl Markers {
    pub fn observe(&mut self, row: &Row, counts: &mut BTreeMap<&'static str, usize>) {
        // Native samples describe component activity, separate from historical reveal events.
        if let Some(probe) = row.get("marker_probe")
            && let Some(sample) = probe.get("sample")
        {
            let marker = sample["big"].is_boolean() || sample["small"].is_boolean();
            let location = sample["kind"].is_string()
                && sample["asset"].is_string()
                && sample["xyz"].as_array().is_some_and(|xyz| {
                    xyz.len() == 3
                        && xyz
                            .iter()
                            .all(|v| v.as_i64().is_some_and(|n| n.unsigned_abs() <= 1_000_000))
                });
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
