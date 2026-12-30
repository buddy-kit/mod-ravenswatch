//! Map resource families from recorded reveal, visit and activation events.
//! Match whole tokens so effects, loot and unrelated controllers stay out.
pub(crate) fn kind(asset: &str) -> Option<&'static str> {
    let name = asset
        .strip_suffix("_T1")
        .or_else(|| asset.strip_suffix("_T2"))
        .or_else(|| asset.strip_suffix("_T3"))
        .unwrap_or(asset);
    for chapter in ["Dark_Hills", "Storm_Island", "Avalon"] {
        if let Some(local) = name.strip_prefix(chapter).and_then(|s| s.strip_prefix('_')) {
            return match local {
                "Basic_Chest" | "Basic_Chest_Locked" => Some("chest"),
                "Astrolab" => Some("astral_shrine"),
                "Grimoire_Of_Monsters"
                | "Grimoire_Of_Monsters_01"
                | "Grimoire_Of_Monsters_02"
                | "Grimoire_Of_Monsters_03" => Some("grimoire"),
                "Key_Keeper" => Some("key_keeper"),
                _ => None,
            };
        }
        if let Some(local) = name.strip_suffix(chapter).and_then(|s| s.strip_suffix('_')) {
            return match local {
                "Wishing_Well" => Some("well"),
                "Altar_Of_Heroes" => Some("hero_altar"),
                "Blood_Fountain" => Some("blood_fountain"),
                "Health_Fountain" => Some("health_fountain"),
                "Baba_Yaga_Eye" => Some("watchtower"),
                "Teleporter" | "Teleporter_Start" | "Teleporter_Pig_Houses" => Some("teleporter"),
                "Ruin" => Some("ruin"),
                "Stingy_Jack_Reward" => Some("stingy_jack_reward"),
                _ => None,
            };
        }
    }
    Some(match asset {
        "Thieves_Stashes_Mirror_Room_Minimap_Marker" => "mirror_room",
        "Thieves_Stashes_Gold_Room_Minimap_Marker" => "gold_room",
        "Thieves_Stashes_Combat_Room_Minimap_Marker" => "combat_room",
        "Thieves_Stashes_Cursed_Room_Minimap_Marker" => "cursed_room",
        "Stairs_Location_Minimap_Marker_Left" | "Stairs_Location_Minimap_Marker_Right" => "stairs",
        "Leprechaun_Cauldron_Minimap_Marker" => "leprechaun_cauldron",
        "Orchard_Minimap_Marker" => "orchard",
        "Roc_Cave_Minimap_Marker_Location" => "roc_cave",
        "Round_Table_Room_Entrance_Minimap_Marker" => "round_table_entrance",
        "Rare_Chest" => "chest",
        "Health_Fountain" => "health_fountain",
        "Blood_Fountain_DarkHills" => "blood_fountain",
        "Baba_Yaga_Eye" => "watchtower",
        "Baba_Yaga_Flock" | "6x6_Teleporter_01" => "teleporter",
        "Ruin_Model" => "ruin",
        "Refugee_Camp_Controller" => "refugee_camp",
        "Boss_Shrine_Jinn" => "boss_shrine",
        "Nightmare_Tumor_Live_Ops_1" => "nightmare_tumor",
        "Collectible_Ingredient_Key" => "key",
        "DreamCrystal_Big" => "dream_crystal",
        _ => return None,
    })
}

pub(crate) fn coordinates(value: &serde_json::Value) -> Option<[i64; 3]> {
    let [x, y, z] = value.as_array()?.as_slice() else {
        return None;
    };
    let xyz = [x.as_i64()?, y.as_i64()?, z.as_i64()?];
    xyz.iter()
        .all(|n| n.unsigned_abs() <= 1_000_000)
        .then_some(xyz)
}

// Count complete display samples separately from transitions and completions.
// A recorded family can be missing on older clients. Reject conflicting tags.
pub(crate) fn displayed(probe: &serde_json::Value) -> Option<([i64; 3], Option<&'static str>)> {
    let sample = &probe["sample"];
    if probe["id"].as_u64()? == 0
        || !matches!(
            probe["change"].as_str()?,
            "initial" | "display_on" | "activity"
        )
        || !["small", "big"].iter().all(|k| sample[*k] == true)
    {
        return None;
    }
    let asset = sample["asset"]
        .as_str()
        .filter(|s| (1..=120).contains(&s.len()))?;
    let family = kind(asset).filter(|k| sample["kind"].is_null() || sample["kind"] == *k);
    // Teleporter controllers may supply activation instead of a display component.
    if sample["display"] != true
        && !(sample["display"].is_null()
            && family == Some("teleporter")
            && sample["activated"] == true)
    {
        return None;
    }
    Some((coordinates(&sample["xyz"])?, family))
}

// Only widen the search for marker components. A name hint alone never
// grants a location-only watch or assigns a family.
#[cfg(any(test, windows, target_os = "linux"))]
pub(super) fn may_have_marker(asset: &str) -> bool {
    let name = asset.to_ascii_lowercase();
    if name.ends_with("_fx") {
        return false;
    }
    name.contains("minimap_marker")
        || name.split('_').any(|token| {
            matches!(
                token,
                "harp"
                    | "idol"
                    | "fountain"
                    | "tumor"
                    | "cauldron"
                    | "dreamcrystal"
                    | "watchtower"
                    | "grimoire"
                    | "teleporter"
                    | "astrolab"
                    | "altar"
                    | "well"
                    | "key"
                    | "chest"
                    | "quest"
                    | "refugee"
                    | "corpse"
            )
        })
        || name.contains("baba_yaga_eye")
        || name.contains("dream_crystal")
}

#[test]
fn recorded_landmarks_match_only_the_exact_resource() {
    for (asset, family) in [
        ("Leprechaun_Cauldron_Minimap_Marker", "leprechaun_cauldron"),
        ("Orchard_Minimap_Marker", "orchard"),
        ("Roc_Cave_Minimap_Marker_Location", "roc_cave"),
        (
            "Round_Table_Room_Entrance_Minimap_Marker",
            "round_table_entrance",
        ),
    ] {
        assert_eq!(kind(asset), Some(family));
        assert_eq!(kind(&format!("{asset}_FX")), None);
    }
    assert!(!may_have_marker("Keyframe_Harpoon_Shield"));
}

#[test]
fn archived_reveal_names_preserve_their_resource_families() {
    for (name, family) in [
        ("Altar_Of_Heroes_Dark_Hills", "hero_altar"),
        ("Altar_Of_Heroes_Storm_Island", "hero_altar"),
        ("Avalon_Basic_Chest_T2", "chest"),
        ("Avalon_Basic_Chest_T3", "chest"),
        ("Baba_Yaga_Eye", "watchtower"),
        ("Baba_Yaga_Eye_Avalon", "watchtower"),
        ("Blood_Fountain_Avalon", "blood_fountain"),
        ("Blood_Fountain_DarkHills", "blood_fountain"),
        ("Blood_Fountain_Storm_Island", "blood_fountain"),
        ("Boss_Shrine_Jinn", "boss_shrine"),
        ("Collectible_Ingredient_Key", "key"),
        ("Dark_Hills_Astrolab_T2", "astral_shrine"),
        ("Dark_Hills_Basic_Chest_Locked_T2", "chest"),
        ("Dark_Hills_Basic_Chest_T2", "chest"),
        ("Dark_Hills_Grimoire_Of_Monsters_01", "grimoire"),
        ("DreamCrystal_Big", "dream_crystal"),
        ("Health_Fountain", "health_fountain"),
        ("Health_Fountain_Avalon", "health_fountain"),
        ("Health_Fountain_Storm_Island", "health_fountain"),
        ("Nightmare_Tumor_Live_Ops_1", "nightmare_tumor"),
        ("Refugee_Camp_Controller", "refugee_camp"),
        ("Ruin_Model", "ruin"),
        ("Ruin_Storm_Island", "ruin"),
        ("Stingy_Jack_Reward_Avalon_T1", "stingy_jack_reward"),
        ("Stingy_Jack_Reward_Storm_Island_T3", "stingy_jack_reward"),
        ("Storm_Island_Astrolab_T2", "astral_shrine"),
        ("Storm_Island_Basic_Chest_T2", "chest"),
        ("Storm_Island_Grimoire_Of_Monsters_T1", "grimoire"),
        ("Storm_Island_Grimoire_Of_Monsters_T2", "grimoire"),
        ("Storm_Island_Grimoire_Of_Monsters_T3", "grimoire"),
        ("Thieves_Stashes_Combat_Room_Minimap_Marker", "combat_room"),
        ("Thieves_Stashes_Cursed_Room_Minimap_Marker", "cursed_room"),
        ("Thieves_Stashes_Gold_Room_Minimap_Marker", "gold_room"),
        ("Thieves_Stashes_Mirror_Room_Minimap_Marker", "mirror_room"),
        ("Wishing_Well_Avalon_T2", "well"),
    ] {
        assert_eq!(kind(name), Some(family), "{name}");
    }
    for name in [
        "Avalon_Basic_Chest_T1_FX",
        "Wishing_Well_Avalon_T30",
        "Chest_Key_Lock",
    ] {
        assert_eq!(kind(name), None, "{name}");
    }
}

#[test]
fn avalon_staircases_are_not_room_entrances() {
    for side in ["Left", "Right"] {
        assert_eq!(
            kind(&format!("Stairs_Location_Minimap_Marker_{side}")),
            Some("stairs")
        );
    }
}

#[test]
fn activated_teleporters_need_both_map_flags_and_a_matching_resource() {
    use serde_json::json;
    let probe = json!({"id":8,"change":"activity","sample":{"kind":"teleporter",
        "asset":"Teleporter_Avalon","activated":true,"small":true,"big":true,"xyz":[1,2,3]}});
    assert_eq!(displayed(&probe), Some(([1, 2, 3], Some("teleporter"))));
    for (field, value) in [
        ("activated", json!(false)),
        ("big", json!(false)),
        ("small", json!(null)),
        ("display", json!(false)),
        ("kind", json!("chest")),
        ("asset", json!("Unknown")),
    ] {
        let mut bad = probe.clone();
        bad["sample"][field] = value;
        assert!(displayed(&bad).is_none(), "{field}");
    }
}
