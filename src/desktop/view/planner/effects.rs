use super::*;
mod assumptions;

pub(super) const MORTAR: &str = "Destroy_Legendary_To_Damage";
const MIRROR: &str = "Convert_Vitality_Into_AP";
const EGG: &str = "AP_For_Dream_Shards_Stack";
const OGRE: &str = "Damage_Per_Vitality";
const GRAIL: &str = "Defense_Heal";
const TEARS: &str = "Healing_Effect";
const HIDE: &str = "Gain_Armor_From_Talents_Rarity";

#[derive(Default)]
pub(super) struct Scenario {
    pub(super) reveal: bool,
    pub(super) focus: Option<usize>,
    spent_groups: Option<u16>,
    lucky: bool,
    solid: bool,
    starting_shards: bool,
    hyperactive: bool,
    inflation: bool,
    disease: bool,
    tortoise: bool,
    lady: bool,
    fountains: Option<u16>,
    idols: Option<u16>,
    hansel: Option<u16>,
    keys: Option<u16>,
    grail_base: Option<u16>,
}

fn legendary(goal: &Goal) -> bool {
    items::catalog_item(&goal.id).is_some_and(|it| it.rarity == "Legendary")
}

pub(super) fn has_mortar(goals: &[Goal]) -> bool {
    copies(goals, MORTAR) > 0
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
    fn vitality(&self) -> f64 {
        self.0
            .get("Hero")
            .and_then(|rows| rows.iter().find(|r| r.0 == "Vitality"))
            .map_or(0., |r| r.1)
    }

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
fn level_ten_hp(plan: &Plan, stats: &Stats, solid: bool) -> Option<u32> {
    let base = match plan.goals.hero.as_str() {
        "Pied Piper" | "Geppetto" => 80.,
        "Juliet" | "The Snow Queen" | "Merlin" | "Melusine" => 90.,
        "Scarlet" | "Aladdin" | "Carmilla" => 100.,
        "Sun Wukong" => 110.,
        "Beowulf" | "Kintaro" => 120.,
        _ => return None,
    };
    let vitality = stats.vitality();
    let base = if solid { base * 2. } else { base };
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
        let consumed = has_mortar(goals);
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
                + f64::from(self.hyperactive && (offensive || group == "Defense"))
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
        let healing = (1. + 0.25 * (n(TEARS) - n("Increase_Vitality_Reduce_Crit_Chance")))
            * if self.disease { 0.5 } else { 1. };
        stats.add("Hero", "Healing", (healing - 1.) * 100., "%");
        stats.add("Hero", "Health per 5s", card("Gain_Passive_Heal"), "%");
        stats.add(
            "Economy",
            "Prices",
            (0.9_f64.powf(n("Reduce_All_DS_Price")) * if self.inflation { 2. } else { 1. } - 1.)
                * 100.,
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
                f64::from(base) * healing,
                "",
            );
        }
        if self.starting_shards {
            stats.add("Economy", "Starting shards", 500., "");
        }
        let amount = |v: Option<u16>| f64::from(v.unwrap_or_default());
        let lake = if self.lady { 2. } else { 1. };
        stats.add(
            "Hero",
            "Move speed",
            if self.tortoise { 20. } else { 0. },
            "%",
        );
        stats.add(
            "Hero",
            "DMG",
            5. * lake * amount(self.idols) + 8. * amount(self.hansel),
            "",
        );
        stats.add(
            "Economy",
            "Key rewards · shards",
            150. * amount(self.keys),
            "",
        );
        stats.add("Hero", "Vitality", 10. * lake * amount(self.fountains), "");
        let v = stats.vitality();
        stats.add(
            "Hero",
            "DMG",
            n(OGRE) * (v / 10.).floor() + n(MIRROR) * v * 0.5,
            "",
        );
        if n(MIRROR) > 0. {
            stats.add("Hero", "HP from Vitality", v * 0.5, "%");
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

fn stat_line(ui: &mut Ui, label: &str, value: String, color: Color32) {
    ui.allocate_ui_with_layout(
        vec2(ui.available_width(), 21.),
        Layout::right_to_left(Align::Center),
        |ui| {
            ui.add(Label::new(RichText::new(value).size(17.).color(color)).extend());
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                ui.add(Label::new(RichText::new(label).size(16.).color(PAPER)).wrap());
            });
        },
    );
}

fn stat_group(
    ui: &mut Ui,
    group: &str,
    texture: Option<TextureId>,
    entries: &[(&str, f64, &str)],
    hp: Option<u32>,
) {
    let narrow = ui.available_width() < 350.;
    let column = if narrow { 108. } else { 132. };
    let mut bounds = ui.available_rect_before_wrap();
    bounds.min.x += column;
    let rows = ui
        .scope_builder(UiBuilder::new().max_rect(bounds), |ui| {
            ui.set_min_height(28.);
            ui.spacing_mut().item_spacing.y = 1.;
            if entries.len() + usize::from(group == "Hero") == 1 {
                ui.add_space(3.);
            }
            if group == "Hero" {
                stat_line(
                    ui,
                    if narrow {
                        "HP · Lv 10"
                    } else {
                        "Max HP · Level 10"
                    },
                    hp.map_or_else(|| "Unknown".into(), |v| format!("≈ {v}")),
                    PAPER,
                );
            }
            for &(label, value, unit) in entries {
                let good = if matches!(label, "Prices" | "Cooldown") {
                    value < 0.
                } else {
                    value > 0.
                };
                let rounded = (value * 100.).round() / 100.;
                stat_line(
                    ui,
                    label,
                    format!("{rounded:+}{unit}"),
                    if good { MINT } else { RED },
                );
            }
        })
        .response
        .rect;
    let mut heading = ui.new_child(
        UiBuilder::new()
            .max_rect(Rect::from_min_size(
                rows.min - vec2(column, 0.),
                vec2(column, rows.height()),
            ))
            .layout(Layout::left_to_right(Align::Center)),
    );
    heading.spacing_mut().item_spacing.x = 7.;
    if let Some(id) = texture {
        heading.image((id, Vec2::splat(28.)));
    }
    heading.label(title(group, if narrow { 18. } else { 20. }).color(GOLD));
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
        let hp = level_ten_hp(p, &stats, s.solid);
        stats.0.entry("Hero").or_default();
        let grail = s.grail_base.is_some() && copies(goals, GRAIL) > 0 && !has_mortar(goals);
        let mut focus = s.focus;
        let entering = std::mem::take(&mut s.reveal);
        let grid = assumptions::Grid::new(s, goals);
        if let Some(i) = &mut focus {
            grid.navigate(i, &stats, input);
        }
        ui.spacing_mut().item_spacing.y = 2.;
        for (index, group) in GROUPS.into_iter().enumerate() {
            let Some(entries) = stats.0.get(group) else {
                continue;
            };
            let icon = match group {
                "Attack" | "Power" | "Special" | "Defense" | "Dash" => format!("@{group}"),
                "Ultimate" => editor::positions(p)[4].clone(),
                "Hero" => "@Portrait".into(),
                _ => String::new(),
            };
            let texture = (!icon.is_empty())
                .then(|| self.texture(ui, &p.goals.hero, &icon))
                .and_then(|key| self.textures.get(&key))
                .map(TextureHandle::id);
            let active = focus == Some(index);
            let frame = Frame::new()
                .inner_margin(Margin::symmetric(5, 5))
                .corner_radius(4)
                .fill(if active { PANEL } else { Color32::TRANSPARENT });
            let r = frame.show(ui, |ui| {
                ui.set_width(ui.available_width());
                stat_group(ui, group, texture, entries, hp);
                if group == "Hero" {
                    ui.label(small(
                        "+10% max HP per level after 10 · observed in replays",
                    ));
                    if p.goals.hero == "Carmilla" {
                        ui.label(small("Based on historical starting HP"));
                    }
                }
            });
            let rect = r.response.rect;
            if active {
                ui.painter()
                    .rect_stroke(rect, 4., Stroke::new(1.5_f32, GOLD), StrokeKind::Inside);
            } else {
                ui.painter()
                    .hline(rect.x_range(), rect.bottom(), Stroke::new(1_f32, EDGE));
            }
            if active && (input.row != 0 || entering) {
                r.response.scroll_to_me(None);
            }
        }
        if grail {
            ui.label(small(
                "¹ Estimated healing before rounding and recipient modifiers.",
            ));
        }
        ui.add_space(10.);
        gallery::heading(ui, "Run assumptions", "Editable".into());
        Frame::new()
            .fill(Color32::from_rgb(23, 38, 42))
            .stroke(Stroke::new(1_f32, MINT))
            .inner_margin(9)
            .corner_radius(6)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                grid.show(self, ui, input, focus, entering);
            });
        s.focus = focus;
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

    #[test]
    fn effect_groups_fit_the_sidebar_without_filling_its_height() {
        let ctx = Context::default();
        style(&ctx);
        for width in [284., 408., 500.] {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(width, 800.))),
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| {
                CentralPanel::default().frame(Frame::NONE).show(ctx, |ui| {
                    for (group, entries) in [
                        (
                            "Power",
                            &[
                                ("Crit", 40., "%"),
                                ("Damage", 80., "%"),
                                ("Cooldown", -43.75, "%"),
                            ][..],
                        ),
                        ("Economy", &[("Key rewards · shards", 450., "")][..]),
                    ] {
                        let r = ui
                            .scope(|ui| stat_group(ui, group, None, entries, None))
                            .response
                            .rect;
                        assert!(
                            r.width() <= width && r.height() <= 72.,
                            "{group} {width} {r:?}"
                        );
                    }
                });
            });
        }
    }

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
    fn run_rewards_feed_vitality_conversions_without_double_counting() {
        let mut p = build(&[(OGRE, 1), (MIRROR, 1)]);
        p.goals.hero = "Scarlet".into();
        let mut s = Scenario {
            lady: true,
            solid: true,
            tortoise: true,
            fountains: Some(2),
            idols: Some(1),
            hansel: Some(2),
            keys: Some(3),
            ..Default::default()
        };
        assert_eq!(value(&s, &p, "Hero", "Vitality"), Some(40.));
        assert_eq!(value(&s, &p, "Hero", "DMG"), Some(50.));
        assert_eq!(value(&s, &p, "Hero", "Move speed"), Some(20.));
        assert_eq!(value(&s, &p, "Economy", "Key rewards · shards"), Some(450.));
        assert_eq!(level_ten_hp(&p, &s.stats(&p), s.solid), Some(566));
        s.fountains = None;
        assert_eq!(value(&s, &p, "Hero", "DMG"), Some(26.));
        assert_eq!(level_ten_hp(&p, &s.stats(&p), s.solid), Some(472));
    }

    #[test]
    fn modifiers_change_ability_charges_healing_and_prices() {
        let p = build(&[
            ("Charge_To_Damage", 1),
            (TEARS, 2),
            (GRAIL, 1),
            ("Reduce_All_DS_Price", 1),
        ]);
        let s = Scenario {
            hyperactive: true,
            disease: true,
            inflation: true,
            grail_base: Some(8),
            ..Default::default()
        };
        assert_eq!(value(&s, &p, "Defense", "Charges"), Some(1.));
        assert_eq!(value(&s, &p, "Power", "Damage"), Some(100.));
        assert_eq!(value(&s, &p, "Special", "Damage"), Some(100.));
        assert_eq!(value(&s, &p, "Hero", "Healing"), Some(-25.));
        assert_eq!(value(&s, &p, "Defense", "Heal per trigger¹"), Some(6.));
        assert_eq!(value(&s, &p, "Economy", "Prices"), Some(80.));
    }

    #[test]
    fn grid_focus_survives_new_cards_and_skips_missing_groups() {
        let p = Plan::default();
        let mut s = Scenario::default();
        let mut cursor = 0;
        for (row, step, expected) in [
            (-1, 0, 19),
            (0, 1, 20),
            (1, 0, 0),
            (1, 0, 9),
            (1, 0, 14),
            (0, 1, 15),
            (0, 0, 15),
            (-1, 0, 10),
            (-1, 0, 4),
        ] {
            if cursor == 15 {
                s.hyperactive = true;
            }
            let mut stats = s.stats(&p);
            stats.0.entry("Hero").or_default();
            assumptions::Grid::new(&mut s, &[]).navigate(
                &mut cursor,
                &stats,
                &Input {
                    row,
                    step,
                    ..Default::default()
                },
            );
            assert_eq!(cursor, expected);
        }
    }
    #[test]
    fn hp_compounds_nine_times_and_uses_total_vitality_once() {
        let mut p = Plan::default();
        let s = Scenario::default();
        assert_eq!(level_ten_hp(&p, &s.stats(&p), false), None);
        p.goals.hero = "Beowulf".into();
        assert_eq!(level_ten_hp(&p, &s.stats(&p), false), Some(283));
        p.goals.items.push(Goal {
            id: TEARS.into(),
            count: 5,
        });
        assert_eq!(level_ten_hp(&p, &s.stats(&p), false), Some(368));
        p.goals.items.push(Goal {
            id: MIRROR.into(),
            count: 1,
        });
        assert_eq!(level_ten_hp(&p, &s.stats(&p), false), Some(325));
        assert_eq!(
            level_ten_hp(
                &p,
                &Scenario {
                    fountains: Some(1),
                    ..Default::default()
                }
                .stats(&p),
                false
            ),
            Some(340)
        );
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
            ("Temp_Dmg_Per_Health_Globe", 1),
            (MIRROR, 1),
            (GRAIL, 1),
            (TEARS, 4),
        ]);
        let mut s = Scenario::default();
        assert_eq!(value(&s, &p, "Hero", "DMG"), None);
        assert_eq!(value(&s, &p, "Defense", "Heal per trigger¹"), None);
        s.grail_base = Some(11);
        assert_eq!(value(&s, &p, "Defense", "Heal per trigger¹"), Some(22.));
        s.spent_groups = Some(4);
        assert_eq!(value(&s, &p, "Hero", "DMG"), Some(8.));
        s.lucky = true;
        assert_eq!(value(&s, &p, "Hero", "DMG"), Some(29.));
        assert_eq!(value(&s, &p, "Hero", "HP from Vitality"), Some(15.));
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
