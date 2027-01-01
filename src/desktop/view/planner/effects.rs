use super::*;

pub(super) const MORTAR: &str = "Destroy_Legendary_To_Damage";
const MIRROR: &str = "Convert_Vitality_Into_AP";
const EGG: &str = "AP_For_Dream_Shards_Stack";
const OGRE: &str = "Damage_Per_Vitality";
const GRAIL: &str = "Defense_Heal";
const TEARS: &str = "Healing_Effect";
const HIDE: &str = "Gain_Armor_From_Talents_Rarity";
const GRASS: &str = "Temp_Dmg_Per_Health_Globe";

#[derive(Default)]
pub(super) struct Scenario {
    pub(super) reveal: bool,
    pub(super) focus: Option<usize>,
    vitality: Option<u16>,
    orbs: Option<u16>,
    spent_groups: Option<u16>,
    lucky: bool,
    grail_base: Option<u16>,
}

fn legendary(goal: &Goal) -> bool {
    items::catalog_item(&goal.id).is_some_and(|it| it.rarity == "Legendary")
}

pub(super) fn mortar(goals: &[Goal]) -> Option<String> {
    if !goals.iter().any(|o| o.id == MORTAR) {
        return None;
    }
    let n = goals.iter().filter(|o| legendary(o)).count();
    Some(format!(
        "Mortar · {n} planned Legendaries destroyed · +{} DMG",
        50 * n
    ))
}

fn copies(goals: &[Goal], id: &str) -> u64 {
    goals.iter().find(|o| o.id == id).map_or(0, |o| o.count)
}

fn hide_armor(plan: &Plan) -> Option<(u64, usize)> {
    let count = copies(&plan.goals.items, HIDE);
    if count == 0 {
        return None;
    }
    let talents = catalog(&plan.goals.hero);
    let mut armor = 0;
    let mut unknown = 0;
    for name in &plan.goals.talents {
        if talents.iter().any(|&(n, stage, _)| n == name && stage == 2) {
            continue;
        }
        match plan.tiers.get(name).map(String::as_str) {
            Some("Common") => armor += 1,
            Some("Rare") => armor += 2,
            Some("Epic") => armor += 3,
            Some("Legendary") => armor += 4,
            _ => unknown += 1,
        }
    }
    Some((count.saturating_mul(armor), unknown))
}

pub(super) fn crossed(ui: &Ui, r: Rect) {
    let d = r.width() * 0.26;
    for sign in [-1., 1.] {
        let v = vec2(d, d * sign);
        let segment = [r.center() - v, r.center() + v];
        ui.painter().line_segment(segment, Stroke::new(6_f32, BG));
        ui.painter().line_segment(segment, Stroke::new(3_f32, RED));
    }
}

#[derive(Default)]
struct Stats(std::collections::BTreeMap<&'static str, Vec<(&'static str, f64, &'static str)>>);

impl Stats {
    fn add(&mut self, group: &'static str, label: &'static str, value: f64, unit: &'static str) {
        if value == 0. {
            return;
        }
        let rows = self.0.entry(group).or_default();
        if let Some(row) = rows.iter_mut().find(|row| row.0 == label && row.2 == unit) {
            row.1 += value;
        } else {
            rows.push((label, value, unit));
        }
    }
}

const GROUPS: [&str; 9] = [
    "Hero",
    "Attack",
    "Power",
    "Special",
    "Defense",
    "Dash",
    "Ultimate",
    "Economy",
    "Conditional",
];

// Standard starts and replay scaling are documented under Builds in the README.
fn level_ten_hp(plan: &Plan, stats: &Stats, total_vitality: Option<u16>) -> Option<u32> {
    let base = match plan.goals.hero.as_str() {
        "Pied Piper" | "Geppetto" => 80.,
        "Juliet" | "The Snow Queen" | "Merlin" | "Melusine" => 90.,
        "Scarlet" | "Aladdin" | "Carmilla" => 100.,
        "Sun Wukong" => 110.,
        "Beowulf" | "Kintaro" => 120.,
        _ => return None,
    };
    let vitality = total_vitality.map(f64::from).unwrap_or_else(|| {
        stats
            .0
            .get("Hero")
            .and_then(|rows| rows.iter().find(|r| r.0 == "Vitality"))
            .map_or(0., |r| r.1)
    });
    let rate = if copies(&plan.goals.items, MIRROR) > 0 {
        0.005
    } else {
        0.01
    };
    Some((base * 1.1_f64.powi(9) * (1. + rate * vitality)).round() as u32)
}

impl Scenario {
    fn stats(&self, p: &Plan) -> Stats {
        let goals = &p.goals.items;
        let consumed = copies(goals, MORTAR) > 0;
        let n = |id: &str| {
            goals
                .iter()
                .find(|o| o.id == id && !(consumed && legendary(o)))
                .map_or(0., |o| o.count as f64)
        };
        let legendary_count = goals.iter().filter(|o| legendary(o)).count() as f64;
        let set = |id: &str| -> bool {
            items::catalog_item(id)
                .and_then(|it| items::set_size(&it.rarity, self.lucky))
                .is_some_and(|size| n(id) >= size as f64)
        };
        let mut stats = Stats::default();
        for name in &p.goals.talents {
            let Some(tier) = p
                .tiers
                .get(name)
                .and_then(|t| editor::TIERS.iter().position(|k| k == t))
            else {
                continue;
            };
            if let Some((sources, label, value)) =
                heroes::projection::planned_bonus(&p.goals.hero, name, tier)
            {
                for source in sources {
                    if let Some(&group) = GROUPS.iter().find(|g| *g == source) {
                        stats.add(group, label, value, "%");
                    }
                }
            }
        }
        let joker = n("Copy_Card");
        let card = |id: &str| if n(id) > 0. { n(id) + joker } else { 0. };
        let balor = n("Charge_To_Damage") > 0.;
        for (group, damage, charge, cd, curse) in [
            ("Attack", "Damage_Attack", "", "", ""),
            (
                "Power",
                "Damage_Power",
                "Primary_Gain_Charge",
                "Reduce_Primary_CD",
                "Curse_Increase_Power_Damage_And_Cooldown",
            ),
            (
                "Special",
                "Damage_Special",
                "Secondary_Gain_Charge",
                "Reduce_Secondary_CD",
                "Curse_Increase_Special_Damage_And_Cooldown",
            ),
            (
                "Defense",
                "",
                "Defensive_Gain_Charge",
                "Reduce_Defensive_CD",
                "",
            ),
            ("Dash", "", "Dash_Gain_Charge", "Reduce_Dash_CD", ""),
            (
                "Ultimate",
                "",
                "Ultimate_Gain_Charge",
                "Reduce_CD_And_Buff_Ultimate",
                "",
            ),
        ] {
            let offensive = matches!(group, "Power" | "Special");
            let charges = n(charge)
                + if offensive {
                    n("All_Abilities_Gain_Charge")
                } else {
                    0.
                };
            if balor && offensive {
                stats.add(group, "Damage", charges * 100., "%");
            } else {
                stats.add(group, "Charges", charges, "");
            }
            stats.add(group, "Damage", card(damage) * 20. + n(curse) * 100., "%");
            if set(damage) {
                if offensive {
                    stats.add(group, "Crit", 40., "%");
                } else {
                    stats.add(group, "Speed", 15., "%");
                }
            }
            if set(cd) && (offensive || group == "Ultimate") {
                stats.add(group, "Damage", 40., "%");
            }
            let hourglass = if offensive || group == "Defense" {
                n("Reduce_All_Abilities_CD")
            } else {
                0.
            };
            let factor = 0.75_f64.powf(n(cd)) * (1. - 0.2 * hourglass) * (1. + n(curse) * 0.5);
            stats.add(group, "Cooldown", (factor - 1.) * 100., "%");
        }
        stats.add("Attack", "Lifesteal", 5. * n("Curse_Life_On_Hit"), "%");
        stats.add("Dash", "Hit damage", 40. * n("Dash_Deal_Damage"), "");
        stats.add(
            "Conditional",
            "Crit · 2s after Dash",
            10. * n("Dash_Crit_Chance"),
            "%",
        );
        stats.add(
            "Conditional",
            "Boss damage",
            15. * n("Increase_Damage_To_Boss_And_Ignore_Resistance"),
            "%",
        );
        if set("Defense_To_Damage") {
            stats.add("Defense", "Damage", 50., "%");
        }
        if set("Reduce_Defensive_CD") {
            stats.add("Hero", "Armor", 40., "");
        }
        if set("Reduce_Dash_CD") {
            stats.add("Hero", "Move speed", 15., "%");
        }
        if set("Dash_Crit_Chance") {
            stats.add("Hero", "Crit damage", 50., "%");
        }
        if set(OGRE) {
            stats.add("Hero", "Crit", 20., "%");
        }
        if set(TEARS) {
            stats.add("Hero", "Vitality", 30., "");
        }
        if set(EGG) {
            stats.add("Economy", "Shard gains", 30., "%");
        }
        if set("Spawn_Consumables") {
            stats.add("Hero", "Armor", 20., "");
            stats.add("Hero", "Vitality", 20., "");
            stats.add("Hero", "DMG", 10., "");
        }
        let rarity_count = |tier: &str| {
            goals
                .iter()
                .filter(|o| items::catalog_item(&o.id).is_some_and(|it| it.rarity == tier))
                .map(|o| n(&o.id))
                .sum::<f64>()
        };
        let armor_items = rarity_count("Common")
            + if set("Armor_Per_Object") {
                rarity_count("Rare")
            } else {
                0.
            };
        stats.add(
            "Hero",
            "Armor",
            2. * armor_items * n("Armor_Per_Object"),
            "",
        );
        let oni = n("Damage_Per_Cursed_Over_Legendary");
        stats.add("Hero", "DMG", 15. * oni * rarity_count("Cursed"), "");
        stats.add("Hero", "Armor", -10. * oni * rarity_count("Legendary"), "");
        let prophecy = n("Collection_To_Damage");
        let sets = goals
            .iter()
            .filter(|o| {
                set(&o.id)
                    && items::catalog_item(&o.id)
                        .is_some_and(|it| it.rarity != "Epic" || set("Collection_To_Damage"))
            })
            .count();
        stats.add("Hero", "DMG", 6. * prophecy * sets as f64, "");
        stats.add(
            "Economy",
            "Stars of Fate",
            prophecy + 2. * n("Extra_MO_Choice"),
            "",
        );
        if consumed {
            stats.add("Hero", "DMG", 50. * legendary_count, "");
        }
        stats.add("Hero", "DMG", 70. * n("Curse_Lose_Life_Gain_Damage"), "");
        stats.add(
            "Hero",
            "DMG",
            10. * n("Damage_Per_Legendary_Skill")
                * p.tiers.values().filter(|v| *v == "Legendary").count() as f64,
            "",
        );
        stats.add(
            "Hero",
            "Vitality",
            25. * n("Avoid_Death_Once_Per_Chapter")
                + 60. * n("Increase_Vitality_Reduce_Crit_Chance"),
            "",
        );
        stats.add(
            "Hero",
            "Move speed",
            20. * n("Move_Speed_Reduced_Armor"),
            "%",
        );
        stats.add("Hero", "Armor", -10. * n("Move_Speed_Reduced_Armor"), "");
        stats.add(
            "Hero",
            "Healing",
            25. * n(TEARS) - 25. * n("Increase_Vitality_Reduce_Crit_Chance"),
            "%",
        );
        stats.add("Hero", "Health per 5s", card("Gain_Passive_Heal"), "%");
        stats.add(
            "Economy",
            "Prices",
            (0.9_f64.powf(n("Reduce_All_DS_Price")) - 1.) * 100.,
            "%",
        );
        stats.add(
            "Economy",
            "Shards per Star spent",
            25. * n("Reroll_To_Dream_Shards"),
            "",
        );
        stats.add("Economy", "Shard gains", 50. * n("Double_Shard"), "%");
        if let Some((armor, _)) = hide_armor(p) {
            stats.add("Hero", "Armor", armor as f64, "");
        }
        if let Some(base) = self.grail_base
            && n(GRAIL) > 0.
        {
            stats.add(
                "Defense",
                "Heal per trigger¹",
                f64::from(base) * (1. + n(TEARS) * 0.25),
                "",
            );
        }
        if let Some(v) = self.vitality {
            stats.add(
                "Hero",
                "DMG",
                n(OGRE) * f64::from(v / 10) + n(MIRROR) * f64::from(v) * 0.5,
                "",
            );
            if n(MIRROR) > 0. {
                stats.add("Hero", "HP from Vitality", f64::from(v) * 0.5, "%");
            }
        }
        if let Some(v) = self.orbs {
            stats.add("Hero", "DMG", n(GRASS) * f64::from(v), "");
        }
        if let Some(v) = self.spent_groups {
            stats.add("Hero", "DMG", n(EGG) * f64::from(v), "");
        }
        stats.0.retain(|_, rows| {
            rows.retain(|row| row.1 != 0.);
            rows.sort_by_key(|row| match row.0 {
                "Crit" => 0,
                "Speed" => 1,
                "Damage" => 2,
                _ => 3,
            });
            !rows.is_empty()
        });
        stats
    }
}
impl App {
    pub(super) fn effect_cards(&mut self, ui: &mut Ui, input: &Input, m: &mut Planner) {
        let p = &m.draft;
        let s = &mut m.scenario;
        gallery::heading(
            ui,
            "Effects",
            if s.focus.is_some() {
                "Back to edit".into()
            } else {
                "Planned bonuses".into()
            },
        );
        ScrollArea::vertical()
            .id_salt("planned effects")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if input.scroll != 0. {
                    ui.scroll_with_delta(vec2(0., input.scroll));
                }
                self.effect_rows(ui, input, s, p);
            });
    }

    fn effect_rows(&mut self, ui: &mut Ui, input: &Input, s: &mut Scenario, p: &Plan) {
        let goals = &p.goals.items;
        let mut stats = s.stats(p);
        let hp = level_ten_hp(p, &stats, s.vitality);
        stats.0.entry("Hero").or_default();
        let mut fields = Vec::new();
        if goals.iter().any(|o| matches!(o.id.as_str(), MIRROR | OGRE)) {
            fields.push(("Total Vitality", &mut s.vitality));
        }
        if copies(goals, GRASS) > 0 {
            fields.push(("Orbs since last Death’s Door", &mut s.orbs));
        }
        if copies(goals, EGG) > 0 {
            fields.push(("Shards spent · groups of 150", &mut s.spent_groups));
        }
        if copies(goals, GRAIL) > 0 && copies(goals, MORTAR) == 0 {
            fields.push(("Grail base at your level", &mut s.grail_base));
        }
        let lucky = fields.len() + 1;
        let count = lucky + stats.0.len();
        if let Some(i) = &mut s.focus {
            *i = (*i as i32 + input.row).rem_euclid(count as i32) as usize;
        }
        let focus = s.focus;
        let entering = std::mem::take(&mut s.reveal);
        let reveal = |r: Response, i: usize| {
            if focus == Some(i) && (input.row != 0 || entering) {
                r.scroll_to_me(None);
            }
        };
        let mut draw_card = |ui: &mut Ui, group: &'static str, index: usize| {
            let entries = &stats.0[group];
            ui.add_space(5.);
            let active = focus == Some(index);
            let card = Frame::new()
                .fill(PANEL)
                .stroke(Stroke::new(1_f32, if active { GOLD } else { EDGE }))
                .corner_radius(6)
                .inner_margin(10);
            let r = card.show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    let icon = match group {
                        "Attack" | "Power" | "Special" | "Defense" | "Dash" => format!("@{group}"),
                        "Ultimate" => editor::positions(p)[4].clone(),
                        "Hero" => "@Portrait".into(),
                        _ => String::new(),
                    };
                    if !icon.is_empty() {
                        let key = self.texture(ui, &p.goals.hero, &icon);
                        if let Some(t) = self.textures.get(&key) {
                            ui.image((t.id(), Vec2::splat(30.)));
                        }
                    }
                    ui.label(title(group, 21.).color(GOLD));
                });
                if group == "Hero" {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Max HP · Level 10").size(16.).color(PAPER));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(
                                RichText::new(
                                    hp.map_or_else(|| "Unknown".into(), |v| format!("≈ {v}")),
                                )
                                .size(17.)
                                .color(PAPER),
                            );
                        });
                    });
                    ui.label(small(
                        "+10% max HP per level after 10 · observed in replays",
                    ));
                    if p.goals.hero == "Carmilla" {
                        ui.label(small("Based on historical starting HP"));
                    }
                }
                for &(label, value, unit) in entries {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(label).size(16.).color(PAPER));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let good = if matches!(label, "Prices" | "Cooldown") {
                                value < 0.
                            } else {
                                value > 0.
                            };
                            let rounded = (value * 100.).round() / 100.;
                            ui.label(
                                RichText::new(format!("{rounded:+}{unit}"))
                                    .size(17.)
                                    .color(if good { MINT } else { RED }),
                            );
                        });
                    });
                }
            });
            reveal(r.response, index);
        };
        draw_card(ui, GROUPS[0], 0);
        ui.add_space(5.);
        for (i, (label, value)) in fields.into_iter().enumerate() {
            let i = i + 1;
            let active = focus == Some(i);
            let r = ui.horizontal_wrapped(|ui| {
                ui.colored_label(if active { GOLD } else { PAPER }, label);
                let less = ui.add_sized([34., 32.], choice("−", false)).clicked();
                let reset = ui
                    .add_sized(
                        [64., 32.],
                        choice(&value.map_or("—".into(), |v| v.to_string()), active),
                    )
                    .on_hover_text("Reset to unknown")
                    .clicked();
                let more = ui.add_sized([34., 32.], choice("+", false)).clicked();
                let step = if active { input.step } else { 0 } + i32::from(more) - i32::from(less);
                if reset || active && input.accept {
                    *value = None;
                } else if step != 0 {
                    *value = Some(value.map_or(0, |v| v.saturating_add_signed(step as i16)));
                }
            });
            reveal(r.response, i);
        }
        let active = focus == Some(lucky);
        let toggle = ui.add_sized(
            [ui.available_width(), 32.],
            choice(
                if s.lucky {
                    "Lucky Hans · Complete"
                } else {
                    "Lucky Hans · Off"
                },
                active,
            ),
        );
        if toggle.clicked() || active && (input.accept || input.step != 0) {
            s.lucky = !s.lucky;
        }
        reveal(toggle, lucky);
        if focus.is_some() {
            ui.label(small(
                "Up / Down browse · Left / Right adjust · Select resets or toggles",
            ));
        }
        let mut index = lucky + 1;
        for group in GROUPS.into_iter().skip(1) {
            if stats.0.contains_key(group) {
                draw_card(ui, group, index);
                index += 1;
            }
        }
        if s.grail_base.is_some() && copies(goals, GRAIL) > 0 && copies(goals, MORTAR) == 0 {
            ui.label(small(
                "¹ Provider healing before rounding and recipient modifiers.",
            ));
        }
        ui.label(small("Estimated changes only. Inspect slots for triggers and unmodeled effects. Assumptions reset on exit."));
    }
}
#[test]
fn hide_uses_rated_slots_and_excludes_the_ultimate() {
    let mut p = Plan::default();
    p.goals.hero = "Beowulf".into();
    p.goals.items.push(Goal {
        id: HIDE.into(),
        count: 2,
    });
    for stage in [0, 1, 2, 3] {
        let name = catalog("Beowulf")
            .into_iter()
            .find(|t| t.1 == stage)
            .unwrap()
            .0;
        p.goals.talents.push(name.into());
        if stage != 1 {
            p.tiers.insert(name.into(), "Epic".into());
        }
    }
    assert_eq!(hide_armor(&p), Some((12, 1)));
}

#[cfg(test)]
mod tests {
    use super::*;
    fn build(items: &[(&str, u64)]) -> Plan {
        let mut p = Plan::default();
        p.goals.items = items
            .iter()
            .map(|&(id, count)| Goal {
                id: id.into(),
                count,
            })
            .collect();
        p
    }
    #[test]
    fn hp_compounds_nine_times_and_uses_total_vitality_once() {
        let mut p = Plan::default();
        let s = Scenario::default();
        assert_eq!(level_ten_hp(&p, &s.stats(&p), None), None);
        p.goals.hero = "Beowulf".into();
        assert_eq!(level_ten_hp(&p, &s.stats(&p), None), Some(283));
        p.goals.items.push(Goal {
            id: TEARS.into(),
            count: 5,
        });
        assert_eq!(level_ten_hp(&p, &s.stats(&p), None), Some(368));
        p.goals.items.push(Goal {
            id: MIRROR.into(),
            count: 1,
        });
        assert_eq!(level_ten_hp(&p, &s.stats(&p), None), Some(325));
        assert_eq!(level_ten_hp(&p, &s.stats(&p), Some(40)), Some(340));
    }
    fn value(s: &Scenario, p: &Plan, group: &str, label: &str) -> Option<f64> {
        s.stats(p)
            .0
            .get(group)?
            .iter()
            .find(|row| row.0 == label)
            .map(|row| row.1)
    }
    #[test]
    fn mortar_excludes_every_legendary_in_either_order() {
        let s = Scenario {
            grail_base: Some(11),
            ..Default::default()
        };
        for item in crate::inventory::CATALOG
            .values()
            .filter(|i| i.rarity == "Legendary")
        {
            let mut p = build(&[(&item.id, 1), (MORTAR, 1)]);
            p.tiers.insert("Example".into(), "Legendary".into());
            for _ in 0..2 {
                let stats = s.stats(&p);
                assert_eq!(stats.0.len(), 1, "{}", item.id);
                assert_eq!(stats.0["Hero"], [("DMG", 50., "")], "{}", item.id);
                p.goals.items.reverse();
            }
        }
    }
    #[test]
    fn only_fixed_and_specified_bonuses_combine() {
        let p = build(&[
            (OGRE, 2),
            (EGG, 2),
            (GRASS, 1),
            (MIRROR, 1),
            (GRAIL, 1),
            (TEARS, 4),
        ]);
        let mut s = Scenario::default();
        assert_eq!(value(&s, &p, "Hero", "DMG"), None);
        assert_eq!(value(&s, &p, "Defense", "Heal per trigger¹"), None);
        s.grail_base = Some(11);
        assert_eq!(value(&s, &p, "Defense", "Heal per trigger¹"), Some(22.));
        s.vitality = Some(31);
        s.spent_groups = Some(4);
        s.orbs = Some(3);
        assert_eq!(value(&s, &p, "Hero", "DMG"), Some(32.5));
        assert_eq!(value(&s, &p, "Hero", "HP from Vitality"), Some(15.5));
        s.lucky = true;
        assert_eq!(value(&s, &p, "Hero", "Vitality"), Some(30.));
    }
    #[test]
    fn ability_totals_respect_sets_cooldown_and_conditions() {
        let mut p = build(&[
            ("Damage_Attack", 4),
            ("Damage_Power", 4),
            ("Reduce_Primary_CD", 2),
        ]);
        let s = Scenario::default();
        assert_eq!(
            s.stats(&p).0["Attack"],
            [("Speed", 15., "%"), ("Damage", 80., "%")]
        );
        assert_eq!(value(&s, &p, "Power", "Cooldown"), Some(-43.75));
        assert_eq!(value(&s, &p, "Power", "Crit"), Some(40.));
        p.goals.hero = "Scarlet".into();
        p.goals.talents.push("Wide Attacks".into());
        p.tiers.insert("Wide Attacks".into(), "Epic".into());
        assert_eq!(value(&s, &p, "Attack", "Damage"), Some(110.));
        assert!(heroes::projection::planned_bonus("Aladdin", "Air Dash", 0).is_none());
    }
}
