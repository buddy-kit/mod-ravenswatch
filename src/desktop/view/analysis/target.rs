//! Compare this moment with the selected device's current target. Keep plans out of recordings.
use super::{Route, Row, Source, Stop, Ui};
use crate::{
    peers::targets::{self, Request, State},
    plans::{self, Goals, Plan},
};
use std::{
    sync::{Arc, OnceLock},
    time::{Duration, Instant},
};

#[derive(Clone)]
struct Lookup {
    peer: Option<String>,
    hero: String,
    started: Instant,
    goals: Arc<OnceLock<Option<Goals>>>,
}

fn select(plans: Vec<Plan>, hero: &str, digest: Option<&str>) -> Option<Goals> {
    plans
        .into_iter()
        .find(|p| {
            p.goals.hero == hero
                && p.check().is_ok()
                && digest.map_or(p.active, |hash| targets::digest(p) == hash)
        })
        .map(|p| p.goals)
}

fn load(peer: Option<&str>, hero: &str) -> Option<Goals> {
    let digest = if let Some(id) = peer {
        let State::Current(Some((hash, _))) =
            targets::fetch(id, Request::Read(hero.into())).ok()?
        else {
            return None;
        };
        Some(hash)
    } else {
        None
    };
    select(plans::load().ok()?, hero, digest.as_deref())
}

pub(super) fn suggest(
    ui: &Ui,
    src: &Source,
    route: &Route,
    mirror: Stop,
    row: &Row,
) -> Option<(Stop, String)> {
    if src.peer.is_none() && (!src.local || cfg!(target_os = "macos")) {
        return None;
    }
    let hero = crate::heroes::identify(row)?.name.as_str();
    let key = ui.id().with("route-target");
    let lookup = ui.data_mut(|data| {
        let cached = data.get_temp_mut_or_default::<Option<Lookup>>(key);
        if cached.as_ref().is_none_or(|old| {
            old.peer != src.peer
                || old.hero != hero
                || old.started.elapsed() >= Duration::from_secs(15)
        }) {
            let lookup = Lookup {
                peer: src.peer.clone(),
                hero: hero.into(),
                started: Instant::now(),
                goals: Arc::default(),
            };
            *cached = Some(lookup.clone());
            let ctx = ui.ctx().clone();
            std::thread::spawn(move || {
                let goals = load(lookup.peer.as_deref(), &lookup.hero);
                let _ = lookup.goals.set(goals);
                ctx.request_repaint();
            });
        }
        cached.clone()
    })?;
    let goals = lookup.goals.get()?.as_ref()?;
    choose(row, goals, mirror, route.candidate("Dream Crystal"))
}

fn choose(row: &Row, goals: &Goals, mirror: Stop, crystal: Option<Stop>) -> Option<(Stop, String)> {
    let plans::MirrorTarget {
        name, cost, shards, ..
    } = plans::mirror_target(row, goals)?;
    if shards < cost {
        let crystal = crystal?;
        Some((
            crystal,
            format!(
                "Current target · {name} · ~{} shards short for a Mirror copy",
                cost - shards
            ),
        ))
    } else {
        Some((
            mirror,
            format!("Current target · {name} · ~{cost} shards if offered"),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plans::Goal;
    use serde_json::json;

    #[test]
    fn selected_device_never_falls_back_to_another_active_plan() {
        let local = Plan {
            name: "Local example".into(),
            active: true,
            goals: Goals {
                hero: "Beowulf".into(),
                items: vec![Goal {
                    id: "Damage_Attack".into(),
                    count: 2,
                }],
                ..Default::default()
            },
            ..Default::default()
        };
        let mut remote = local.clone();
        remote.name = "Remote example".into();
        remote.active = false;
        remote.goals.items[0].count = 3;
        let plans = vec![local.clone(), remote.clone()];
        assert!(select(plans.clone(), "Beowulf", Some("unknown")).is_none());
        assert_eq!(select(plans.clone(), "Beowulf", None).unwrap(), local.goals);
        let goals = select(plans, "Beowulf", Some(&targets::digest(&remote))).unwrap();
        assert_eq!(goals, remote.goals);
        let mut row = json!({"hero_name":"Beowulf","hp":90,"max_hp":100,"shards":100,"inventory_status":"reconciled",
            "item_stacks":{"Damage_Attack":2},"reduce_all_dream_shard_prices":0.81,
            "reduce_sandman_dream_shard_prices":0.5,"dream_shard_costs_modifier":1});
        let price = |r: &serde_json::Value| {
            plans::mirror_target(r.as_object().unwrap(), &goals).map(|t| (t.cost, t.shards))
        };
        assert_eq!(price(&row), Some((122, 100)));
        let mirror = Stop {
            name: "Mirror Room",
            point: [18, 0],
            distance: 18.,
        };
        let crystal = Stop {
            name: "Dream Crystal",
            point: [20, 0],
            distance: 20.,
        };
        let next = |r: &serde_json::Value, supply| {
            choose(r.as_object().unwrap(), &goals, mirror, supply).map(|(stop, _)| stop.name)
        };
        assert!(next(&row, None).is_none());
        assert_eq!(next(&row, Some(crystal)), Some("Dream Crystal"));
        row["shards"] = json!(150);
        assert_eq!(next(&row, Some(crystal)), Some("Mirror Room"));
        assert_eq!(price(&row), Some((122, 150)));
        for (key, value) in [
            ("inventory_status", json!("partial")),
            ("review_inventory_unknown", json!(true)),
            ("coverage", json!("layout_only")),
            ("review_stacks", json!({})),
            ("review_stacks", json!({"Damage_Attack":1})),
        ] {
            let mut disputed = row.clone();
            disputed[key] = value;
            assert!(next(&disputed, Some(crystal)).is_none(), "{key}");
        }
        row["hero_name"] = json!("Scarlet");
        assert_eq!(price(&row), None);
        row["hero_name"] = json!("Beowulf");
        for count in [0, 3] {
            row["item_stacks"]["Damage_Attack"] = json!(count);
            assert_eq!(price(&row), None);
        }
    }
}
