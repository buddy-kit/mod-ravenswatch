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
            && number("hp").is_some_and(|hp| hp > 0)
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
        items::complete(row, id).then(|| items::name(id).to_owned())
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
