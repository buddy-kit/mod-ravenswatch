use super::*;
use crate::melodies::Melody;

enum Value<'a> {
    Switch(&'a mut bool),
    Points(&'a mut Option<u16>),
}

struct Tile<'a> {
    name: &'static str,
    hint: &'static str,
    art: &'static str,
    value: Value<'a>,
}

impl<'a> Tile<'a> {
    fn new(name: &'static str, hint: &'static str, art: &'static str, value: Value<'a>) -> Self {
        Self {
            name,
            hint,
            art,
            value,
        }
    }

    fn melody(melody: Melody, art: &'static str, value: Value<'a>) -> Self {
        let info = melody.info();
        Self::new(info.name, info.effect, art, value)
    }

    fn state(&self) -> (String, bool) {
        match &self.value {
            Value::Switch(v) => (if **v { "On" } else { "Off" }.into(), **v),
            Value::Points(n) => (n.map_or("—".into(), |v| v.to_string()), n.is_some()),
        }
    }

    fn change(&mut self, step: i32, select: bool) {
        match &mut self.value {
            Value::Switch(v) => **v = if select { !**v } else { step > 0 },
            Value::Points(n) => {
                **n = if select {
                    None
                } else {
                    Some(n.unwrap_or_default().saturating_add_signed(step as i16))
                }
            }
        }
    }
}

pub(super) struct Grid<'a>(Vec<(&'static str, Vec<Tile<'a>>)>);

impl<'a> Grid<'a> {
    pub(super) fn new(s: &'a mut Scenario, goals: &[Goal]) -> Self {
        use Value::*;
        let mut rows = vec![
            (
                "Melodies",
                vec![
                    Tile::melody(Melody::LuckyHans, "@Melody/LuckyHans", Switch(&mut s.lucky)),
                    Tile::melody(Melody::Tortoise, "@Melody/Turtle", Switch(&mut s.tortoise)),
                    Tile::melody(Melody::Lady, "@Melody/LadyLake", Switch(&mut s.lady)),
                    Tile::new(
                        "Hansel and Gretel",
                        "Count 20-second intervals after awakening, before the final fight. Each adds 8 DMG.",
                        "@Melody/Hansel",
                        Points(&mut s.hansel),
                    ),
                    Tile::new(
                        "Merry Men",
                        "Number of keys collected with this melody. Each grants 150 shards.",
                        "@Melody/MerryMen",
                        Points(&mut s.keys),
                    ),
                ],
            ),
            (
                "Game modifiers",
                vec![
                    Tile::new(
                        "Solid Heroes",
                        "Double starting maximum HP.",
                        "@Challenge/MoreStartingHp",
                        Switch(&mut s.solid),
                    ),
                    Tile::new(
                        "Hyperactive",
                        "Add a Power, Special and Defense charge.",
                        "@Challenge/OneMoreAbilityCharge",
                        Switch(&mut s.hyperactive),
                    ),
                    Tile::new(
                        "Disease",
                        "Halve healing.",
                        "@Challenge/LessHealing",
                        Switch(&mut s.disease),
                    ),
                    Tile::new(
                        "Inflation",
                        "Double Dream Shard prices.",
                        "@Challenge/HigherPrices",
                        Switch(&mut s.inflation),
                    ),
                    Tile::new(
                        "Living the Dream",
                        "Start with 500 extra Dream Shards.",
                        "@Challenge/DreamShardsAtStart",
                        Switch(&mut s.starting_shards),
                    ),
                ],
            ),
            (
                "Map and objects",
                vec![
                    Tile::new(
                        "Healing fountains",
                        "Count used fountains. Each grants 10 Vitality, or 20 with Lady of the Lake.",
                        "@Map/Healing Fountain",
                        Points(&mut s.fountains),
                    ),
                    Tile::new(
                        "Sacrificial idols",
                        "Count used idols. Each grants 5 DMG, or 10 with Lady of the Lake.",
                        "@Map/Blood Fountain",
                        Points(&mut s.idols),
                    ),
                ],
            ),
        ];
        let objects = &mut rows[2].1;
        if copies(goals, EGG) > 0 {
            objects.push(Tile::new(
                "Golden Egg",
                "Groups of 150 shards spent. Each adds 1 DMG per egg.",
                items::name(EGG),
                Points(&mut s.spent_groups),
            ));
        }
        if copies(goals, GRAIL) > 0 && !has_mortar(goals) {
            objects.push(Tile::new(
                "Holy Grail",
                "Enter the base heal at your level before healing modifiers.",
                items::name(GRAIL),
                Points(&mut s.grail_base),
            ));
        }
        Self(rows)
    }

    pub(super) fn navigate(&self, cursor: &mut usize, stats: &Stats, input: &Input) {
        let mut rows = GROUPS
            .iter()
            .enumerate()
            .filter(|(_, name)| stats.0.contains_key(**name))
            .map(|(i, _)| i..i + 1)
            .collect::<Vec<_>>();
        let mut start = GROUPS.len();
        for (_, tiles) in &self.0 {
            rows.push(start..start + tiles.len());
            start += tiles.len();
        }
        editor::navigate(cursor, &rows, input);
    }

    pub(super) fn show(
        self,
        app: &mut App,
        ui: &mut Ui,
        input: &Input,
        focus: Option<usize>,
        entering: bool,
    ) {
        let mut i = GROUPS.len();
        let [_, _, less, more] = app.controls.device.labels();
        ui.spacing_mut().item_spacing = vec2(6., 4.);
        let width = ((ui.available_width() - 24.) / 5.).min(78.);
        for (name, tiles) in self.0 {
            ui.label(RichText::new(name).color(MINT).size(15.));
            ui.horizontal(|ui| {
                for mut tile in tiles {
                    let active = focus == Some(i);
                    let (rect, hit) = ui.allocate_exact_size(
                        vec2(width, 58.),
                        Sense::click() - Sense::focusable_noninteractive(),
                    );
                    let hit = hit.on_hover_cursor(CursorIcon::PointingHand);
                    let switch = matches!(tile.value, Value::Switch(_));
                    let select = active && input.accept
                        || hit.clicked() && switch
                        || hit.middle_clicked() && !switch;
                    let step = i32::from(hit.clicked() && !switch)
                        - i32::from(hit.secondary_clicked() && !switch)
                        + if active {
                            i32::from(input.star) - i32::from(input.action)
                        } else {
                            0
                        };
                    if select || step != 0 {
                        tile.change(step, select);
                        ui.ctx().request_repaint();
                    }
                    let (label, on) = tile.state();
                    let highlighted = active || hit.hovered();
                    let edge = if highlighted {
                        GOLD
                    } else if on {
                        MINT
                    } else {
                        EDGE
                    };
                    ui.painter().rect(
                        rect,
                        6.,
                        if on {
                            Color32::from_rgb(28, 66, 59)
                        } else {
                            INK
                        },
                        Stroke::new(if highlighted { 2_f32 } else { 1_f32 }, edge),
                        StrokeKind::Inside,
                    );
                    let c = rect.center_top() + vec2(0., 21.);
                    if let Some(id) = tile.art.strip_prefix("@Challenge/") {
                        if let Some(m) = crate::desktop::challenges::MODIFIERS
                            .iter()
                            .find(|m| m.id == id)
                        {
                            super::super::super::challenges::modifier_badge(
                                ui,
                                m,
                                c,
                                18.,
                                |ui, id, pos, size| app.challenge_icon(ui, id, pos, size),
                            );
                        }
                    } else {
                        let (category, id) = tile.art.split_once('/').unwrap_or(("", tile.art));
                        let key = app.texture(ui, category, id);
                        if let Some(t) = app.textures.get(&key) {
                            ui.painter().image(
                                t.id(),
                                Rect::from_center_size(c, Vec2::splat(38.)),
                                Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                                Color32::WHITE,
                            );
                        } else if category == "@Melody" {
                            melody_icon(ui.painter(), c, id);
                        } else {
                            badge(ui, c, tile.name, if on { MINT } else { GOLD });
                        }
                    }
                    ui.painter().text(
                        rect.center_bottom() - vec2(0., 10.),
                        Align2::CENTER_CENTER,
                        &label,
                        FontId::proportional(14.),
                        if on { MINT } else { PAPER },
                    );
                    hit.widget_info(|| {
                        WidgetInfo::labeled(
                            WidgetType::Button,
                            true,
                            format!("{} · {label}", tile.name),
                        )
                    });
                    if active
                        && (entering
                            || input.row != 0
                            || input.step != 0
                            || !ui.clip_rect().contains_rect(rect))
                    {
                        hit.scroll_to_me(None);
                    }
                    if ui.is_rect_visible(rect)
                        && (hit.hovered()
                            || active && ui.input(|s| s.pointer.hover_pos().is_none()))
                    {
                        Tooltip::for_widget(&hit).show(|ui| {
                            ui.set_max_width(275.);
                            ui.label(title(tile.name, 20.).color(GOLD));
                            ui.label(tile.hint);
                            if switch {
                                ui.label(small("Select to toggle"));
                            } else {
                                ui.label(small(if hit.hovered() {
                                    "Click + · Right-click − · Middle-click reset".into()
                                } else {
                                    format!("{less} −    {more} +    Select resets")
                                }));
                            }
                        });
                    }
                    i += 1;
                }
            });
        }
    }
}

// Melody tiles use compact symbols when no game texture is available.
fn melody_icon(p: &Painter, c: Pos2, id: &str) {
    let line = |a: Vec2, b: Vec2, color| {
        p.line_segment([c + a, c + b], Stroke::new(3_f32, color));
    };
    match id {
        "LuckyHans" => {
            for x in [-6., 6.] {
                for y in [-6., 6.] {
                    p.circle_filled(c + vec2(x, y), 6., MINT);
                }
            }
            p.circle_filled(c, 3., GOLD);
        }
        "Turtle" => {
            for x in [-7., 7.] {
                for y in [-10., 10.] {
                    p.circle_filled(c + vec2(x, y), 3., MINT);
                }
            }
            p.circle_filled(c + vec2(13., 0.), 4., MINT);
            p.circle(
                c,
                10.,
                Color32::from_rgb(39, 112, 86),
                Stroke::new(2_f32, MINT),
            );
            diamond(p, c, 6., INK, MINT);
        }
        "LadyLake" => {
            for y in [-6., 1., 8.] {
                let pts = (-14..=14)
                    .map(|i| c + vec2(i as f32, y + 2.5 * (i as f32 * 0.4).sin()))
                    .collect();
                p.add(Shape::line(
                    pts,
                    Stroke::new(2.5_f32, Color32::from_rgb(113, 200, 255)),
                ));
            }
        }
        "Hansel" => {
            p.circle_filled(c + vec2(0., -9.), 6., GOLD);
            for sign in [-1., 1.] {
                for (y, x) in [(-3., 12.), (12., 7.)] {
                    p.line_segment(
                        [c + vec2(0., 2.), c + vec2(sign * x, y)],
                        Stroke::new(6_f32, GOLD),
                    );
                }
                p.circle_filled(c + vec2(sign * 2., -10.), 1., INK);
            }
            p.circle_filled(c + vec2(0., 2.), 2., INK);
        }
        _ => {
            p.circle_stroke(c + vec2(7., -7.), 6., Stroke::new(3_f32, GOLD));
            line(vec2(3., -3.), vec2(-12., 12.), GOLD);
            line(vec2(-10., 10.), vec2(-14., 6.), GOLD);
            line(vec2(-5., 5.), vec2(-9., 1.), GOLD);
        }
    }
}

#[test]
fn assumptions_use_catalog_art_and_skip_orb_counts() {
    let mut s = Scenario::default();
    let goals = [Goal {
        id: "Temp_Dmg_Per_Health_Globe".into(),
        count: 1,
    }];
    let grid = Grid::new(&mut s, &goals);
    let art = crate::hud::icons::catalog();
    assert_eq!(grid.0.len(), 3);
    for ((_, row), (prefix, count)) in
        grid.0
            .iter()
            .zip([("@Melody/", 5), ("@Challenge/", 5), ("@Map/", 2)])
    {
        assert_eq!(row.len(), count);
        for tile in row {
            assert!(
                tile.art.starts_with(prefix) && art.contains_key(tile.art),
                "{}",
                tile.name
            );
        }
    }
}
