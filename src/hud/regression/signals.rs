// Presence in a recording is evidence for review, not a count of events or proof of accuracy.
use super::{BTreeSet, Row, number, text};

pub(super) fn observe(row: &Row, seen: &mut BTreeSet<&'static str>) {
    if let Some(status) = text(row, "tile_probe_status")
        && status != "confirmed"
    {
        seen.insert("native_tile_probe_gap");
    }
    if let Some(entries) = row.get("map_tiles").and_then(|v| v["entries"].as_array()) {
        for tile in entries {
            if !tile["name"].as_str().is_some_and(|s| !s.is_empty()) {
                continue;
            }
            seen.insert("native_tile_layout");
            if tile["interior"] == true {
                seen.insert("native_tile_interior");
            }
            if super::markers::coordinates(&tile["xyz"]).is_some() {
                seen.insert("native_tile_position");
            }
            if tile["live"] == true && super::markers::coordinates(&tile["entity_xyz"]).is_some() {
                seen.insert("native_tile_entity_position");
            }
        }
        if row["map_tiles"]["skipped"].as_u64().unwrap_or_default() > 0 {
            seen.insert("native_tile_partial");
        }
    }
    if row
        .get("marker_scan")
        .is_some_and(|s| s["bytes"].as_u64().is_some_and(|n| n > 0))
    {
        seen.insert("native_marker_scan");
    }
    if row
        .get("marker_hero_xyz")
        .and_then(super::markers::coordinates)
        .is_some()
    {
        seen.insert("native_hero_position");
        if row
            .get("party_rows")
            .and_then(|p| p.as_array())
            .is_some_and(|peers| {
                peers.iter().enumerate().skip(1).take(3).any(|(slot, p)| {
                    p["slot"] == slot
                        && p["epoch"].is_u64()
                        && super::markers::coordinates(&p["marker_hero_xyz"]).is_some()
                })
            })
        {
            seen.insert("native_ally_position");
        }
    }
    if let Some(scan) = row.get("marker_scan") {
        if scan["pass_bytes"]
            .as_u64()
            .is_some_and(|n| n > 0 && scan["pass_attempted"].as_u64() == Some(n))
            || scan["passes_started"].as_u64().is_some_and(|n| n > 1)
        {
            seen.insert("native_scan_pass_attempted");
        }
        if scan["capacity"]
            .as_u64()
            .is_some_and(|n| n > 0 && scan["tracked"] == n)
            || scan["rejected"]["watch_limit"]
                .as_u64()
                .is_some_and(|n| n > 0)
        {
            seen.insert("native_marker_capacity_reached");
        }
        for (field, label) in [
            ("tile_slices", "native_prioritized_tiles"),
            ("passes_finished", "native_scan_pass_finished"),
            ("locations", "native_cached_locations"),
            ("inspected", "native_entities_inspected"),
            ("candidates", "native_marker_candidates"),
            ("lost", "native_marker_watch_lost"),
            ("failed_pages", "native_marker_read_failures"),
        ] {
            if scan[field].as_u64().is_some_and(|n| n > 0) {
                seen.insert(label);
            }
        }
    }
    let n = |k| number(row, k).unwrap_or_default();
    let positive = |k: &str| row.get(k).and_then(|v| v.as_f64()).is_some_and(|x| x > 0.);
    for key in [
        "shield_amount",
        "chapter_reports",
        "down_signals",
        "token_loss_signals",
        "modifier_signals",
        "observed_gain_shards",
        "observed_gain_rerolls",
        "damage_taken",
        "discarded_hits",
        "engine_best_hit",
        "map_prior_reveal_matches",
        "map_teleporter_reveal",
        "map_teleporter_activation",
        "map_probe_owners",
        "map_probe_changes",
        "map_probe_lost",
        "map_signal_drops",
        "marker_changes",
        "grant_unresolved",
        "is_in_boss_fighting",
        "is_in_overtime",
    ] {
        if positive(key) {
            seen.insert(key);
        }
    }
    if text(row, "unrecognized_scenario").is_some() {
        seen.insert("unrecognized_scenario");
    }
    if text(row, "selection_kind") == Some("refugee")
        && let Some(id) = text(row, "selection_context")
    {
        if crate::history::corpse::Corpse::parse(id).is_some() {
            seen.insert("corpse_offer");
        } else if crate::history::scenario_name(id).is_some() {
            seen.insert("camp_offer");
        }
    }
    if crate::coach::party(row) {
        seen.insert("party");
    } else if n("hero_count") == 1 {
        seen.insert("solo");
    }
    if n("chapter_reports") > 0 && row.contains_key("chapter_report_damage_dealt") {
        seen.insert("chapter_damage");
    }
    if row
        .keys()
        .any(|key| key.starts_with("enemy_kills_") && positive(key))
    {
        seen.insert("enemy_kill");
    }
    if n("grant_object_types") > 0 && n("grant_object_copies") > n("grant_object_types") {
        seen.insert("repeated_object");
    }
    if text(row, "interaction_source").is_some() && text(row, "interaction_match") == Some("actor")
    {
        seen.insert("interaction_via_actor");
    }
    if row.get("selection_blocked").and_then(|v| v.as_bool()) == Some(true) {
        return;
    }
    if text(row, "selection_screen") == Some("SandmanMenu")
        && text(row, "shop_slots_status") == Some("sampled")
        && let Some(slots) = text(row, "shop_slots").and_then(crate::items::slots)
    {
        seen.insert("six_shop_slots");
        if slots.iter().any(|(_, sold)| *sold) {
            seen.insert("sold_shop_slot");
        }
    }
    if text(row, "selection_screen") == Some("SelectionMenu")
        && n("roll_index") > 1
        && let (Some(a), Some(b)) = (
            number(row, "roll_stars_before"),
            number(row, "roll_stars_after"),
        )
    {
        seen.insert(match a.checked_sub(b) {
            Some(0) => "replacement_same_stars",
            Some(1) => "replacement_one_star_less",
            Some(2) => "replacement_two_stars_less",
            _ => "replacement_other_balance",
        });
    }
}

pub(super) fn recovered_partial(row: &Row) -> bool {
    use super::{Value, items};
    // Reconstructed timelines contain only witnessed stacks, never a full loadout.
    text(row, "inventory_status") == Some("partial")
        && !row.contains_key("grant_totals")
        && !row.contains_key("active_items")
        && !row.contains_key("bridge_provider")
        && text(row, "recovered_event").is_some_and(|s| !s.is_empty())
        && text(row, "recovered_kind").is_some()
        && row
            .get("item_stacks")
            .and_then(Value::as_object)
            .is_some_and(|m| {
                !m.is_empty()
                    && m.iter().all(|(id, n)| {
                        items::catalog_item(id).is_some()
                            && n.as_u64()
                                .is_some_and(|v| (1..=u32::MAX as u64).contains(&v))
                    })
            })
}

#[derive(serde::Serialize)]
pub(super) struct InventoryGap {
    elapsed_ms: u64,
    chapter: Option<u64>,
    grants: Option<u64>,
    registrations: Option<u64>,
    flagged: Option<u64>,
    transformed: bool,
}
impl InventoryGap {
    pub(super) fn new(row: &Row, elapsed_ms: u64) -> Self {
        let grants = text(row, "grant_totals").and_then(|raw| {
            raw.split('|')
                .filter(|_| !raw.is_empty())
                .try_fold(0u64, |sum, p| {
                    sum.checked_add(p.split_once('=')?.1.parse().ok()?)
                })
        });
        Self {
            elapsed_ms,
            chapter: number(row, "chapter"),
            grants,
            registrations: number(row, "item_registrations"),
            flagged: number(row, "item_registrations_flagged"),
            transformed: row.contains_key("transformed_hero")
                || row.get("wukong_form").is_some_and(|v| v == true),
        }
    }
}

#[test]
fn scan_progress_and_hero_positions_require_valid_samples() {
    for (attempted, xyz, expected) in [
        (0, serde_json::json!([1, 2]), false),
        (70, serde_json::json!([1, 2, 1_000_001]), false),
        (100, serde_json::json!([-78, 4, -16]), true),
    ] {
        let row = serde_json::json!({
            "marker_scan":{"pass_bytes":100, "pass_attempted":attempted},
            "marker_hero_xyz":xyz
        });
        let mut seen = BTreeSet::new();
        observe(row.as_object().unwrap(), &mut seen);
        assert_eq!(seen.contains("native_hero_position"), expected);
        assert_eq!(seen.contains("native_scan_pass_attempted"), expected);
    }
}

#[test]
fn placement_diagnostics_do_not_count_as_reveals() {
    let mut seen = BTreeSet::new();
    for row in [
        serde_json::json!({"tile_probe_status":"no_spawner"}),
        serde_json::json!({"tile_probe_status":"confirmed","map_tiles":{"skipped":1,"entries":[
            {"name":"Camp","live":true,"entity_xyz":[-30,0,45],"xyz":[1,2]},
            {"name":"Interior","interior":true,"live":false},
            {"xyz":[0,0,0]}
        ]}}),
    ] {
        observe(row.as_object().unwrap(), &mut seen);
    }
    assert_eq!(
        seen,
        BTreeSet::from([
            "native_tile_probe_gap",
            "native_tile_partial",
            "native_tile_layout",
            "native_tile_interior",
            "native_tile_entity_position"
        ])
    );
}

#[test]
fn ally_routes_need_a_valid_slot_epoch_and_matching_local_sample() {
    let mut row =
        serde_json::json!({"party_rows":[{},{"slot":1,"epoch":0,"marker_hero_xyz":[5,1,7]}]});
    let found = |r: &serde_json::Value| {
        let mut seen = BTreeSet::new();
        observe(r.as_object().unwrap(), &mut seen);
        seen.contains("native_ally_position")
    };
    assert!(!found(&row));
    row["marker_hero_xyz"] = serde_json::json!([7, 0, 1]);
    assert!(found(&row));
    row["party_rows"][1]["slot"] = 2.into();
    assert!(!found(&row));
    row["party_rows"][1]["slot"] = 1.into();
    row["party_rows"][1]["epoch"] = serde_json::Value::Null;
    assert!(!found(&row));
}
