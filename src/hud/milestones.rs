use super::Row;
use crate::items;
use std::{
    collections::BTreeSet,
    time::{Duration, Instant},
};

#[derive(Default)]
pub(super) struct Milestones {
    scope: Option<(u64, u64, String)>,
    seen: BTreeSet<String>,
    grass: crate::grass::Tracker,
    active: Option<(Instant, String)>,
}

impl Milestones {
    pub(super) fn observe(
        &mut self,
        row: &Row,
        enabled: bool,
        quiet: bool,
        now: Instant,
    ) -> Option<String> {
        if !enabled {
            *self = Self::default();
            return None;
        }
        let number = |k: &str| row.get(k)?.as_u64();
        let scope = number("combat_run")
            .zip(number("chapter"))
            .zip(row.get("hero_name").and_then(|v| v.as_str()))
            .map(|((id, ch), hero)| (id, ch, hero.to_owned()));
        if scope.is_none()
            || crate::coach::limited(row)
            || row
                .get("inventory_status")
                .is_none_or(|v| v != "reconciled")
            || row.contains_key("transformed_hero")
            || (crate::coach::party(row) && row.get("local_confirmed").is_none_or(|v| v != true))
        {
            *self = Self::default();
            return None;
        }
        let Some(stacks) = row.get("item_stacks").and_then(|s| s.as_object()) else {
            *self = Self::default();
            return None;
        };
        let initial = self.scope != scope;
        if initial {
            *self = Self {
                scope,
                ..Default::default()
            };
        }
        let allowed = quiet
            && number("is_in_boss_fighting") == Some(0)
            && row
                .get("hp")
                .and_then(|v| v.as_f64())
                .is_some_and(|hp| hp > 0.)
            && !row.contains_key("selection_screen")
            && !row.contains_key("selection_kind")
            && ["item_menu", "skill_menu", "shop", "paused", "chapter_boss"]
                .iter()
                .all(|key| number(key).unwrap_or(0) == 0)
            && matches!(
                crate::screens::classify(row),
                crate::screens::Screen::Normal
            );
        if !allowed
            || self
                .active
                .as_ref()
                .is_some_and(|(t, _)| now.duration_since(*t) >= Duration::from_secs(3))
        {
            self.active = None;
        }
        match self.grass.observe(row, now) {
            Some(true) if allowed => self.active = Some((now, crate::grass::ID.into())),
            None if self
                .active
                .as_ref()
                .is_some_and(|(_, id)| id == crate::grass::ID) =>
            {
                self.active = None;
            }
            _ => {}
        }
        for id in stacks.keys() {
            if !self.seen.contains(id)
                && items::collection_bonus(id).is_some()
                && items::complete(row, id)
            {
                self.seen.insert(id.clone());
                if !initial && allowed && self.active.is_none() {
                    self.active = Some((now, id.clone()));
                }
            }
        }
        let (_, id) = self.active.as_ref()?;
        if id == crate::grass::ID {
            return Some("Hungry Grass reset · collect healing orbs".into());
        }
        items::complete(row, id).then(|| format!("Collection complete · {}", items::name(id)))
    }
}

#[test]
fn only_new_verified_collections_interrupt_a_quiet_hud() {
    let now = Instant::now();
    let mut m = Milestones::default();
    let sample = |n, b| {
        serde_json::json!({"combat_run":1,"chapter":0,"hero_name":"Beowulf","hp":90,
        "is_in_boss_fighting":b,"inventory_status":"reconciled","item_stacks":{"Damage_Attack":n}})
        .as_object()
        .unwrap()
        .clone()
    };
    assert!(m.observe(&sample(4, 0), false, true, now).is_none());
    assert!(m.observe(&sample(4, 0), true, true, now).is_none());
    assert!(m.observe(&sample(2, 0), true, true, now).is_none());
    assert!(m.observe(&sample(4, 0), true, true, now).is_none());
    for (enabled, quiet, boss) in [
        (false, true, 0),
        (true, false, 0),
        (true, true, 1),
        (true, true, 0),
    ] {
        let mut m = Milestones::default();
        assert!(m.observe(&sample(2, 0), enabled, true, now).is_none());
        assert!(m.observe(&sample(3, 0), enabled, true, now).is_none());
        assert_eq!(
            m.observe(&sample(4, boss), enabled, quiet, now).is_some(),
            enabled && quiet && boss == 0
        );
        assert!(
            m.observe(&sample(4, 0), enabled, true, now + Duration::from_secs(4))
                .is_none()
        );
    }
}

#[test]
fn handheld_collection_uses_the_compact_information_panel() {
    let mut renderer = super::Renderer::new(1280, None).unwrap();
    let panel = super::Panel {
        title: format!("Collection complete · {}", items::name("Damage_Attack")),
        kind: crate::coach::AdviceKind::Info,
        ..Default::default()
    };
    let image = renderer.draw(&panel);
    assert!(image.width() < 640 && image.height() < 400);
    assert!(image.pixels().any(|pixel| pixel.0[..3] == super::MINT));
}

#[test]
fn grass_waits_for_local_revival_and_stays_quiet_on_uncertain_evidence() {
    let now = Instant::now();
    let sample = |hp: f64, doors: u64| {
        serde_json::json!({"combat_run":1,"chapter":0,"hero_name":"Beowulf","hp":hp,"hero_count":2,
            "game_session_size":2,"bridge_provider":"native","game_build":"verified",
            "local_confirmed":true, "deathdoor_hero_count":doors, "is_in_boss_fighting":0,
            "inventory_status":"reconciled","item_stacks":{"Temp_Dmg_Per_Health_Globe":1}})
        .as_object()
        .unwrap()
        .clone()
    };
    let up = sample(99.5, 0);
    let ally = sample(99.5, 1);
    let down = sample(0., 1);
    let mut m = Milestones::default();
    for row in [&up, &ally, &up, &down, &down] {
        assert!(m.observe(row, true, true, now).is_none());
    }
    assert!(
        m.observe(&up, true, true, now)
            .unwrap()
            .contains("healing orbs")
    );
    assert!(
        m.observe(&up, true, true, now + Duration::from_secs(3))
            .is_none()
    );
    for key in [
        "local_confirmed",
        "game_build",
        "hp",
        "deathdoor_hero_count",
        "inventory_status",
        "item_stacks",
    ] {
        let mut m = Milestones::default();
        let mut partial = down.clone();
        partial.remove(key);
        for row in [&up, &partial, &down, &up] {
            assert!(m.observe(row, true, true, now).is_none());
        }
    }
    for (delay, quiet) in [(2, true), (0, false)] {
        let mut m = Milestones::default();
        m.observe(&up, true, true, now);
        m.observe(&down, true, true, now);
        let later = now + Duration::from_secs(delay);
        assert!(m.observe(&up, true, quiet, later).is_none());
        assert!(m.observe(&up, true, true, later).is_none());
    }
}

#[test]
fn grass_follows_local_down_through_an_ally_down_but_never_across_gaps() {
    let now = Instant::now();
    let mut m = Milestones::default();
    let mut observe = |hp, doors, epoch, delay| {
        let row = serde_json::json!({"combat_run":1,"chapter":0,"hero_name":"Beowulf",
            "hp":hp,"hero_count":2,"game_session_size":2,"bridge_provider":"native",
            "game_build":"verified","local_confirmed":true,"deathdoor_hero_count":doors,
            "party_epoch":epoch,"is_in_boss_fighting":0,"inventory_status":"reconciled",
            "item_stacks":{"Temp_Dmg_Per_Health_Globe":1}});
        m.observe(
            row.as_object().unwrap(),
            true,
            true,
            now + Duration::from_secs(delay),
        )
        .is_some()
    };
    assert!(!observe(80, 0, 1, 0));
    assert!(!observe(0, 1, 1, 0));
    assert!(!observe(0, 2, 1, 0));
    assert!(observe(40, 1, 1, 0));
    assert!(!observe(40, 1, 1, 2));
    assert!(!observe(0, 2, 1, 2));
    assert!(!observe(40, 1, 2, 2));
}
