use super::*;
use serde_json::{Value, json};

fn report(rows: impl IntoIterator<Item = Value>) -> Vec<Observation> {
    let mut visits = Visits::default();
    let mut counts = BTreeMap::new();
    let mut out = vec![];
    for mut row in rows {
        let data = row.as_object_mut().unwrap();
        data.entry("combat_run").or_insert(json!(1));
        data.entry("chapter").or_insert(json!(0));
        if data.contains_key("marker_hero_xyz") || data.contains_key("marker_probe") {
            data.entry("marker_generation").or_insert(json!(1));
        }
        visits.observe(data, &mut counts, &mut out);
    }
    out
}

fn off(kind: &str, asset: &str) -> Value {
    json!({"play_ms":10000,"marker_hero_xyz":[90,0,0],"marker_probe":{"id":4,"change":"display_off",
        "sample":{"kind":kind,"asset":asset,"xyz":[0,0,0],"big":false,"small":false,"display":false}}})
}

#[test]
fn respect_game_time_and_drop_stale_or_cross_map_positions() {
    let start = json!({"play_ms":100,"marker_hero_xyz":[3,4,0]});
    let end = off("chest", "Rare_Chest");
    let results = report([start.clone(), end.clone()]);
    assert_eq!(results[0].near_ms_ago, Some(9900));
    for patch in [
        json!({"chapter":1}),
        json!({"combat_run":2}),
        json!({"marker_generation":2}),
        json!({"play_ms":10101}),
        json!({"play_ms":0}),
    ] {
        let mut row = end.clone();
        row.as_object_mut()
            .unwrap()
            .extend(patch.as_object().unwrap().clone());
        assert_eq!(
            report([start.clone(), row])[0].evidence,
            "native_no_nearby_sample"
        );
    }
    assert_eq!(
        report([start, json!({}), end])[0].evidence,
        "native_no_nearby_sample"
    );
}

#[test]
fn only_link_the_matching_menu_even_when_the_position_arrives_later() {
    let menu = json!({"play_ms":5000,"selection_kind":"item_or_reward","stock_probe":"Power_Up_Grimoire_Damage_Low|other"});
    let near = json!({"play_ms":5400,"marker_hero_xyz":[0,0,5]});
    let result = report([
        json!({"play_ms":4100,"marker_hero_xyz":[0,0,7]}),
        menu,
        near,
        off("chest", "Rare_Chest"),
        off("grimoire", "Grimoire"),
    ]);
    assert_eq!(result[0].evidence, "native_nearby_position");
    assert_eq!(result[1].evidence, "native_nearby_menu");
}

#[test]
fn locked_chest_needs_two_of_an_offered_item() {
    for (stacks, expected) in [
        (json!({"A":3}), Some("A")),
        (json!({"A":2}), None),
        (json!({"C":2}), None),
        (json!({"A":3,"B":2}), None),
    ] {
        let result = report([
            json!({"play_ms":1500,"marker_hero_xyz":[0,0,0],"item_stacks":{"A":1},
            "selection_kind":"item_or_reward","stock_probe":"A|B"}),
            json!({"play_ms":1750,"item_stacks":stacks}),
            off("chest", "Storm_Island_Basic_Chest_Locked_T1"),
        ]);
        assert_eq!(result[0].doubled_item.as_deref(), expected);
    }
}

#[test]
fn track_shards_through_room_exit_even_after_the_marker_vanishes() {
    let result = report([
        json!({"play_ms":1000,"marker_hero_xyz":[2,0,3],"shards":61,"map_tiles":{"entries":[
            {"name":"Storm_Island_Thieves_Stashes_Gold_Room_Underground_01","interior":true,"xyz":[-350,0,175]}]}}),
        json!({"play_ms":2000,"marker_hero_xyz":[-325,2,157],"shards":61}),
        json!({"play_ms":8000,"marker_hero_xyz":[-352,2,184],"shards":361,"marker_probe":{"id":34,"change":"display_off",
            "sample":{"kind":"gold_room","asset":"Gold","xyz":[0,0,0],"display":false,"small":false,"big":false}}}),
        json!({"play_ms":10000,"marker_hero_xyz":[-356,4,173],"shards":416}),
        json!({"play_ms":11000,"marker_hero_xyz":[43,20,-6],"shards":435}),
    ]);
    assert_eq!(result.len(), 2);
    assert_eq!(result[0].evidence, "native_inside_room");
    assert_eq!(result[1].shard_delta, Some(355.));
}

#[test]
fn separate_camp_elevation_boss_cleanup_and_ordinary_healing() {
    let mut boss = off("boss_shrine", "Boss_Shrine_Jinn");
    boss["is_in_boss_fighting"] = json!(1);
    let result = report([
        json!({"play_ms":3000,"marker_hero_xyz":[4,5,0],"selection_kind":"refugee","selection_context":"Finn"}),
        json!({"play_ms":8000,"marker_hero_xyz":[0,0,0],"hp":40,"level":3,"vitality":0.1}),
        json!({"play_ms":8300,"hp":100,"level":3,"vitality":0.1}),
        off("refugee_camp", "Camp"),
        off("health_fountain", "Health_Fountain"),
        boss,
    ]);
    assert_eq!(result[0].evidence, "native_nearby_menu");
    assert_eq!(result[1].evidence, "native_nearby_position");
    assert_eq!(result[2].evidence, "native_boss_transition");
}

#[test]
fn key_transition_requires_matching_watch_position_and_state() {
    let key = "Collectible_Ingredient_Key";
    let start = json!({"play_ms":9000,"marker_hero_xyz":[1,0,1],"marker_probe":{"id":4,"change":"initial",
        "sample":{"asset":key,"xyz":[0,0,0],"big":true,"small":true,"display":true,"state_words":{"detected":1}}}});
    let mut end = off("key", key);
    end["marker_probe"]["sample"]["state_words"] = json!({"detected":0});
    assert_eq!(
        report([start.clone(), end.clone()])[0].evidence,
        "native_nearby_key_transition"
    );
    for (field, value) in [
        ("/id", json!(5)),
        ("/sample/xyz", json!([1, 0, 1])),
        ("/sample/state_words/detected", json!(1)),
    ] {
        let mut changed = end.clone();
        *changed["marker_probe"].pointer_mut(field).unwrap() = value;
        assert_eq!(
            report([start.clone(), changed])[0].evidence,
            "native_nearby_position"
        );
    }
}

#[test]
fn avalon_corridor_counts_only_after_entering_the_room() {
    let surface = json!({"play_ms":1000,"marker_hero_xyz":[-125,26,-88],"shards":1038,"map_tiles":{"entries":[
        {"name":"Avalon_Thieves_Stashes_Combat_Room_Underground_01","interior":true,"xyz":[360,0,750]}]}});
    let corridor = json!({"play_ms":2000,"marker_hero_xyz":[401,0,793],"shards":1038});
    let center = json!({"play_ms":7000,"marker_hero_xyz":[365,0,760],"shards":1083});
    let last = json!({"play_ms":8000,"marker_hero_xyz":[376,0,731],"shards":1123});
    let outside = json!({"play_ms":9000,"marker_hero_xyz":[-125,28,-68],"shards":1139});
    let mut delayed = off("combat_room", "Thieves_Stashes_Combat_Room_Minimap_Marker");
    delayed["marker_probe"]["sample"]["xyz"] = json!([-125, 26, -80]);
    assert!(report([surface.clone(), corridor.clone(), outside.clone()]).is_empty());
    let mut other = delayed.clone();
    other["marker_probe"]["sample"]["xyz"] = json!([100, 0, 100]);
    let result = report([surface, corridor, center, last, outside, other, delayed]);
    assert_eq!(result.len(), 3);
    assert_eq!(result[0].shard_delta, Some(85.));
    assert_eq!(result[1].evidence, "native_no_nearby_sample");
    assert_eq!(result[2].evidence, "native_recent_room_exit");
}
