use super::*;
use std::time::{Duration, Instant};

const SCENE: u64 = 0x4b000;
const LEVEL_HEAD: u64 = 0x30000;
const GO: u64 = 0x31000;
const COMPONENT: u64 = 0x32000;
const GROUPS: u64 = 0x33000;
const SLOT: u64 = 0x34000;
const INTERIOR: u64 = 0x35000;
const LABEL: u64 = 0x36000;

fn map() -> Fixture {
    let mut g = reward_menu(1);
    bind_client(&mut g);
    g.q(SCENE + 0x658, LEVEL_HEAD);
    g.q(LEVEL_HEAD + 0x10, 0x30400);
    g.q(0x30480, 0x30600);
    g.q(0x30488, 2);
    g.q(0x30608, GO);
    g.q(GO, g.base() + 0xf7a3e8);
    g.q(GO + 0x128, 0x31800);
    g.member(COMPONENT, 0xf0e1b8, 0x31800);
    g.q(COMPONENT + 0x110, GROUPS);
    g.q(COMPONENT + 0x118, 6);
    g.q(GROUPS + 0x50, SLOT);
    g.q(GROUPS + 0x58, 3);
    g.q(COMPONENT + 0x120, INTERIOR);
    g.q(COMPONENT + 0x128, 1);
    for (slot, resource, label, name) in [
        (SLOT, 0x37000, LABEL, "Tiles/40x40_Camp.entity.ot"),
        (INTERIOR, 0x38000, 0x39000, "Thieves_Stashes_Combat_Room"),
    ] {
        g.q(slot + 0x10, resource);
        g.q(resource, g.base() + 0xf77860);
        g.q(resource + 0xa0, label);
        g.put(label, format!("{name}\0").as_bytes());
        g.f(slot + 0x20, 0.5);
    }
    // A cached resource with an explicitly unplaced slot, then an empty slot.
    g.q(SLOT + 0x58 + 0x10, 0x37000);
    g.f(SLOT + 0x58 + 0x20, -1.);
    g.q(SLOT + 8, 0x3a000);
    g.f(0x3a010, -40.2);
    g.f(0x3a014, -4.);
    g.f(0x3a018, 29.7);
    g.q(SLOT + 0x18, 0x3b000);
    g.q(0x3b000, g.base() + ENTITY);
    g.f(0x3b2e0, -38.);
    g.f(0x3b2e8, 33.);
    g
}

fn step(p: &mut tiles::Probe, g: &Fixture, now: Instant) -> crate::coach::Row {
    let mut row = crate::coach::Row::new();
    p.observe(g, LOCAL, &mut row, now, Instant::now());
    row
}

fn sample(p: &mut tiles::Probe, g: &Fixture, now: Instant) -> crate::coach::Row {
    for _ in 0..60 {
        let row = step(p, g, now);
        if !row.is_empty() {
            return row;
        }
    }
    crate::coach::Row::new()
}

#[test]
fn confirms_current_tiles_without_exposing_addresses_or_guessing_visibility() {
    let mut g = map();
    let mut p = tiles::Probe::default();
    let now = Instant::now();
    for _ in 0..3 {
        assert!(step(&mut p, &g, now).is_empty());
    }
    let row = sample(&mut p, &g, now);
    assert_eq!(row["tile_probe_status"], "confirmed");
    assert_eq!(
        row["map_tiles"],
        json!({
            "entries":[
                {"name":"40x40_Camp","interior":false,"live":true,"weight":0.5,
                 "xyz":[-40,-4,30],"entity_xyz":[-38,0,33]},
                {"name":"Thieves_Stashes_Combat_Room","interior":true,"live":false,"weight":0.5}
            ],"skipped":0,"issue":null
        })
    );
    assert!(!row.contains_key("marker_probe"));
    assert!(sample(&mut p, &g, now + Duration::from_secs(31)).is_empty());
    g.put(LABEL, b"Changed_Camp\0");
    let changed = sample(&mut p, &g, now + Duration::from_secs(62));
    assert_eq!(changed["map_tiles"]["entries"][0]["name"], "Changed_Camp");
}

#[test]
fn rejects_stale_ownership_cycles_and_oversized_vectors() {
    for (at, value, reason) in [
        (SCENE + 0x230, 0, "scene"),
        (LEVEL_HEAD + 0x10, LEVEL_HEAD, "levels"),
        (COMPONENT + 8, BODY, "no_component"),
        (COMPONENT + 0x118, 33, "limit"),
        (GROUPS + 0x58, 512, "limit"),
        (GO + 0x128, 0, "no_component"),
    ] {
        let mut g = map();
        g.q(at, value);
        let row = sample(&mut tiles::Probe::default(), &g, Instant::now());
        assert_eq!(row.get("tile_probe_status"), Some(&json!(reason)));
        assert!(!row.contains_key("map_tiles"));
    }
}

#[test]
fn accepts_secondary_interface_and_omits_bad_coordinates_and_resources() {
    let mut g = map();
    g.q(0x30608, GO + 16);
    g.q(GO + 16, g.base() + 0xf791d0);
    g.f(0x3a014, f32::NAN);
    g.q(0x38000, 0);
    let row = sample(&mut tiles::Probe::default(), &g, Instant::now());
    let tiles = &row["map_tiles"];
    assert_eq!(tiles["skipped"], 1);
    assert_eq!(tiles["issue"], "resource");
    assert!(tiles["entries"][0].get("xyz").is_none());
    assert_eq!(tiles["entries"][0]["entity_xyz"], json!([-38, 0, 33]));
}

#[test]
fn scene_switch_interrupts_confirmation_and_recovers() {
    let mut g = map();
    let mut p = tiles::Probe::default();
    let now = Instant::now();
    assert!(step(&mut p, &g, now).is_empty());
    g.q(SCENE + 0x658, 0x30400);
    assert_eq!(step(&mut p, &g, now)["tile_probe_status"], "changed");
    assert!(step(&mut p, &g, now).is_empty());
    assert!(sample(&mut p, &g, now + Duration::from_secs(6)).contains_key("map_tiles"));
}

#[test]
fn a_large_roster_spans_ticks_and_requires_a_second_matching_pass() {
    let mut g = map();
    let mut p = tiles::Probe::default();
    let now = Instant::now();
    g.0.resize(0x60000, 0);
    g.q(GROUPS + 0x50, 0x51000);
    g.q(GROUPS + 0x58, 150);
    for i in 0..150 {
        g.q(0x51000 + i * 0x58 + 0x10, 0x37000);
    }
    for _ in 0..24 {
        assert!(step(&mut p, &g, now).is_empty());
    }
    // A changed final slot must not be published with the preceding layout.
    g.q(0x51000 + 149 * 0x58 + 0x10, 0x38000);
    for _ in 0..8 {
        assert!(step(&mut p, &g, now).is_empty());
    }
    let row = sample(&mut p, &g, now);
    let entries = row["map_tiles"]["entries"].as_array().unwrap();
    assert_eq!(entries.len(), 151);
    assert_eq!(entries[149]["name"], "Thieves_Stashes_Combat_Room");
}

#[test]
fn only_stable_live_entities_at_the_placed_position_seed_search() {
    let mut g = map();
    let mut p = tiles::Probe::default();
    let now = Instant::now();
    sample(&mut p, &g, now);
    assert!(p.live_entities().next().is_none());
    g.f(0x3b2e0, -40.);
    g.f(0x3b2e4, -4.);
    g.f(0x3b2e8, 30.);
    sample(&mut p, &g, now + Duration::from_secs(31));
    assert_eq!(p.live_entities().collect::<Vec<_>>(), [0x3b000]);
    g.q(COMPONENT + 8, BODY);
    sample(&mut p, &g, now + Duration::from_secs(62));
    assert!(p.live_entities().next().is_none());
}
