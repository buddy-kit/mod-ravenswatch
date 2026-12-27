//! Map resource families from recorded reveal, visit and activation events.
//! Match whole tokens so effects, loot and unrelated controllers stay out.
pub(super) fn kind(asset: &str) -> Option<&'static str> {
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
        "Rare_Chest" => "chest",
        "Health_Fountain" => "health_fountain",
        "Baba_Yaga_Eye" => "watchtower",
        "Baba_Yaga_Flock" => "teleporter",
        "Ruin_Model" => "ruin",
        "Refugee_Camp_Controller" => "refugee_camp",
        "Boss_Shrine_Jinn" => "boss_shrine",
        "Nightmare_Tumor_Live_Ops_1" => "nightmare_tumor",
        "Collectible_Ingredient_Key" => "key",
        "DreamCrystal_Big" => "dream_crystal",
        _ => return None,
    })
}
