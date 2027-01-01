//! Observations only. Never feed unverified baselines back into recommendations.
use super::{Row, Serialize, Value, number, text};
use crate::heroes;

#[derive(Serialize)]
pub(super) struct Opening {
    hero: &'static str,
    party_size: u64,
    difficulty: Option<u64>,
    game_build_sha256: Option<String>,
    modifier_coverage: Option<String>,
    modifiers: Vec<String>,
    hp: f64,
    max_hp: f64,
    armor: Option<f64>,
    attack_power: Option<f64>,
    crit_chance: Option<f64>,
    crit_damage: Option<f64>,
    attack_speed: Option<f64>,
}

pub(super) fn read(row: &Row) -> Option<Opening> {
    let stat = |key: &str| row.get(key)?.as_f64();
    let party_size = number(row, "hero_count")?;
    let hp = stat("hp")?;
    let max_hp = stat("max_hp")?;
    if number(row, "level") != Some(1)
        || number(row, "chapter") != Some(0)
        || number(row, "play_ms") != Some(0)
        || number(row, "talent_count") != Some(0)
        || stat("vitality") != Some(0.)
        || hp <= 0.
        || hp > max_hp
        || !(1..=4).contains(&party_size)
        || number(row, "game_session_size").is_some_and(|n| n != party_size)
        || text(row, "game_build") != Some("verified")
        || text(row, "inventory_status") != Some("reconciled")
        || text(row, "grant_history") == Some("resumed")
        || row.contains_key("xp") && stat("xp") != Some(0.)
        || row.get("recording_parent").is_some_and(|v| v != "")
        || [
            "resume_chapter",
            "transformed_hero",
            "hero_binding_lost",
            "hero_unresolved",
            "recovered_event",
        ]
        .iter()
        .any(|key| row.contains_key(*key))
        || ["held_talents", "active_items", "item_stacks"]
            .iter()
            .any(|key| {
                row.get(*key).is_some_and(|v| match v {
                    Value::String(s) => !s.is_empty(),
                    Value::Object(o) => !o.is_empty(),
                    Value::Array(a) => !a.is_empty(),
                    _ => !v.is_null(),
                })
            })
    {
        return None;
    }
    let mut modifiers: Vec<_> = crate::modifiers::ids(row).map(str::to_owned).collect();
    modifiers.sort();
    Some(Opening {
        hero: &heroes::identify(row)?.name,
        party_size,
        difficulty: number(row, "game_difficulty"),
        game_build_sha256: text(row, "game_build_sha256")
            .filter(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
            .map(str::to_owned),
        modifier_coverage: text(row, "modifier_coverage")
            .filter(|s| matches!(*s, "partial" | "complete"))
            .map(str::to_owned),
        modifiers,
        hp,
        max_hp,
        armor: stat("armor"),
        attack_power: stat("attack_power"),
        crit_chance: stat("crit_chance"),
        crit_damage: stat("crit_damage"),
        attack_speed: stat("attack_speed"),
    })
}

#[test]
fn separate_opening_health_from_maximum_and_never_promote_later_samples() {
    use serde_json::json;
    let start = json!({"level":1,"recording_parent":"","chapter":0,"play_ms":0,"talent_count":0,"vitality":0,
        "hero_count":2,"game_build":"verified","inventory_status":"reconciled",
        "hero_name":"Aladdin","hp":199.5,"max_hp":200.0,"run_modifiers":"MoreStartingHp"});
    let observed = read(start.as_object().unwrap()).unwrap();
    assert_eq!((observed.hp, observed.max_hp), (199.5, 200.));
    assert_eq!(observed.modifiers, ["MoreStartingHp"]);
    assert!(observed.modifier_coverage.is_none() && observed.attack_speed.is_none());
    for (key, value) in [
        ("recording_parent", json!("earlier")),
        ("level", json!(2)),
        ("play_ms", json!(1)),
        ("grant_history", json!("resumed")),
        ("vitality", json!(5)),
        ("item_stacks", json!({"Damage_Attack":1})),
        ("talent_count", json!(1)),
    ] {
        let mut earlier = start.clone();
        earlier[key] = value;
        let mut input = String::new();
        for row in [earlier, start.clone()] {
            input.push_str(
                &json!({"version":1,"elapsed_ms":0,"snapshot":{"status":"fresh","data":row}})
                    .to_string(),
            );
            input.push('\n');
        }
        assert!(
            super::audit(input.as_bytes()).unwrap().opening.is_none(),
            "{key}"
        );
    }
}
