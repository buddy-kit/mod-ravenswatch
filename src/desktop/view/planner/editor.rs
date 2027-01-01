use super::*;

const TIERS: [&str; 4] = ["Common", "Rare", "Epic", "Legendary"];
const STAGES: [u8; 10] = [0, 1, 1, 1, 2, 1, 1, 1, 1, 3];
const HEADINGS: [&str; 4] = ["Starting talent", "Talent", "Ultimate", "Ultimate upgrade"];
const ACTIONS: [&str; 6] = [
    "Save build",
    "Rename",
    "Change hero",
    "Cancel",
    "Effects",
    "Save & target",
];
const FIRST: usize = ACTIONS.len();
const OBJECT: usize = FIRST + 10;

fn rarity(id: &str) -> &'static str {
    items::catalog_item(id).map_or("", |i| i.rarity.as_str())
}

fn positions(p: &Plan) -> [String; 10] {
    let mut slots = std::array::from_fn(|_| String::new());
    let list = catalog(&p.goals.hero);
    for name in &p.goals.talents {
        let Some(&(_, stage, _)) = list.iter().find(|t| t.0 == name) else {
            continue;
        };
        let valid = |&i: &usize| STAGES.get(i) == Some(&stage) && slots[i].is_empty();
        if let Some(i) = p
            .slots
            .get(name)
            .and_then(|n| n.checked_sub(1))
            .map(usize::from)
            .filter(valid)
            .or_else(|| (0..10).find(valid))
        {
            slots[i] = name.clone();
        }
    }
    slots
}

#[derive(Default)]
pub(super) struct Picker {
    slot: usize,
    options: Vec<String>,
    current: String,
    pending: u64,
}
impl Picker {
    pub(super) fn heading(&self) -> &'static str {
        STAGES
            .get(self.slot)
            .map_or("Magical objects", |s| HEADINGS[*s as usize])
    }
    fn open(p: &Plan, slot: usize) -> Self {
        let g = &p.goals;
        let (current, mut options) = if slot < 10 {
            let slots = positions(p);
            let options = catalog(&g.hero)
                .into_iter()
                .filter(|&(name, stage, _)| {
                    stage == STAGES[slot]
                        && (stage != 3 || heroes::upgrade_for(&g.hero, &slots[4], name))
                        && (name == slots[slot] || !g.talents.iter().any(|t| t == name))
                })
                .map(|t| t.0.to_owned())
                .collect();
            (slots[slot].clone(), options)
        } else {
            let current = g
                .items
                .get(slot - 10)
                .map(|o| o.id.clone())
                .unwrap_or_default();
            let mut list: Vec<_> = objects()
                .into_iter()
                .filter(|&id| id == current || !g.items.iter().any(|o| o.id == id))
                .map(str::to_owned)
                .collect();
            list.sort_by_key(|id| TIERS.iter().position(|&t| t == rarity(id)).unwrap_or(4));
            (current, list)
        };
        if !current.is_empty() {
            options.push(String::new())
        }
        Self {
            slot,
            current,
            options,
            pending: 1,
        }
    }
    fn adjustable(&self, id: &str) -> bool {
        !id.is_empty() && self.slot != 4 && (self.slot < 10 || !items::unique_object(id))
    }
    fn reset(&mut self, p: &Plan, i: usize) {
        let id = &self.options[i];
        self.pending = if id.is_empty() {
            0
        } else if !self.adjustable(id) {
            1
        } else if self.slot < 10 {
            p.tiers
                .get(id)
                .and_then(|t| TIERS.iter().position(|s| s == t))
                .map_or(1, |i| i as u64 + 1)
        } else {
            p.goals
                .items
                .iter()
                .find(|o| o.id == *id)
                .map_or(1, |o| o.count.clamp(1, 99))
        };
    }
    fn adjust(&mut self, i: usize, delta: i32) {
        let id = &self.options[i];
        if self.adjustable(id) {
            let min = u64::from(self.slot < 10 || id != &self.current);
            self.pending = self
                .pending
                .saturating_add_signed(delta.into())
                .clamp(min, if self.slot < 10 { 4 } else { 99 });
        }
    }
    fn apply(&self, p: &mut Plan, i: usize) {
        let id = &self.options[i];
        if self.slot >= 10 {
            let j = self.slot - 10;
            if j < p.goals.items.len() {
                p.goals.items.remove(j);
            }
            if self.pending > 0 {
                p.goals.items.insert(
                    j,
                    Goal {
                        id: id.clone(),
                        count: self.pending,
                    },
                );
            }
            return;
        }
        let mut slots = positions(p);
        if self.slot == 4 && id != &slots[4] {
            p.tiers.remove(&slots[9]);
            slots[9].clear();
        }
        p.tiers.remove(&slots[self.slot]);
        slots[self.slot] = id.clone();
        if self.adjustable(id) {
            p.tiers
                .insert(id.clone(), TIERS[self.pending as usize - 1].into());
        }
        p.slots.clear();
        p.goals.talents.clear();
        for (i, name) in slots.into_iter().enumerate().filter(|(_, n)| !n.is_empty()) {
            p.slots.insert(name.clone(), i as u8 + 1);
            p.goals.talents.push(name);
        }
    }
}

fn navigate(cursor: &mut usize, rows: &[std::ops::Range<usize>], input: &Input) {
    let Some(r) = rows.iter().position(|row| row.contains(cursor)) else {
        *cursor = 0;
        return;
    };
    let col = *cursor - rows[r].start;
    let next = &rows[(r as i32 + input.row).rem_euclid(rows.len() as i32) as usize];
    *cursor = next.start
        + (col.min(next.len() - 1) as i32 + input.step).rem_euclid(next.len() as i32) as usize;
}

impl App {
    fn plan_icon(
        &mut self,
        ui: &mut Ui,
        hero: &str,
        id: &str,
        tier: &str,
        count: u64,
        focus: bool,
        side: f32,
    ) -> Response {
        let (r, hit) = ui.allocate_exact_size(
            vec2(side, side),
            Sense::click() - Sense::focusable_noninteractive(),
        );
        let inner = r.shrink(5.);
        if id.is_empty() {
            if hero.is_empty() {
                diamond(ui.painter(), r.center(), inner.width() * 0.5, BG, EDGE);
            } else {
                ui.painter()
                    .rect_stroke(inner, 4., Stroke::new(1_f32, EDGE), StrokeKind::Inside);
            }
            ui.painter().text(
                r.center(),
                Align2::CENTER_CENTER,
                "+",
                FontId::proportional(26.),
                PAPER,
            );
        } else if hero.is_empty() {
            self.object_tile(ui, inner, items::name(id), color(tier), count);
        } else {
            let key = self.texture(ui, hero, id);
            if let Some(tex) = self.textures.get(&key) {
                ui.painter().image(
                    tex.id(),
                    inner,
                    Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                    Color32::WHITE,
                );
            } else {
                badge(ui, r.center(), id, PAPER);
            }
            ui.painter().rect_stroke(
                inner,
                3.,
                Stroke::new(2_f32, color(tier)),
                StrokeKind::Inside,
            );
        }
        if focus || hit.hovered() {
            ui.painter()
                .rect_stroke(r, 5., Stroke::new(2_f32, GOLD), StrokeKind::Inside);
        }
        hit
    }
    pub(super) fn edit_slots(
        &mut self,
        ui: &mut Ui,
        input: &Input,
        m: &mut Planner,
    ) -> Outcome<()> {
        let p = &m.draft;
        let g = &p.goals;
        let slots = positions(p);
        let end = OBJECT + g.items.len() + 1;
        let mut rows = vec![0..FIRST, FIRST..OBJECT];
        rows.extend((OBJECT..end).step_by(10).map(|i| i..end.min(i + 10)));
        navigate(&mut m.cursor, &rows, input);
        let mut select = input.accept;
        let key = self.texture(ui, &g.hero, "@Portrait");
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(68., 72.), Sense::hover());
            if let Some(t) = self.textures.get(&key) {
                roster::portrait(ui.painter(), t.id(), r.center(), 66.);
            }
            ui.vertical(|ui| {
                ui.label(title(&format!("{} · {}", g.hero, p.name), 23.).color(PAPER));
                ui.horizontal_wrapped(|ui| {
                    for (i, label) in ACTIONS.iter().enumerate() {
                        if ui
                            .add_sized([124., 36.], choice(label, m.cursor == i))
                            .clicked()
                        {
                            m.cursor = i;
                            select = true;
                        }
                    }
                });
            });
        });
        let reveal = std::mem::take(&mut m.reveal) || input.row != 0 || input.step != 0;
        let mut detail = String::new();
        ui.label(small(
            "Select a slot to edit it. Save keeps your changes. Cancel discards them.",
        ));
        let side =
            ((ui.available_width() - 9. * ui.spacing().item_spacing.x) / 10.).clamp(24., 80.);
        ScrollArea::vertical()
            .id_salt("build slots")
            .show(ui, |ui| {
                ui.label(title("Talents", 22.).color(GOLD));
                for row in &rows[1..] {
                    if row.start == OBJECT {
                        ui.label(title("Magical objects", 22.).color(GOLD));
                        if let Some(summary) = effects::mortar(&g.items) {
                            ui.colored_label(GOLD, summary);
                        }
                    }
                    ui.horizontal(|ui| {
                        for i in row.clone() {
                            let (hero, id, tier, count, label) = if i < OBJECT {
                                let s = i - FIRST;
                                let id = &slots[s];
                                let tier = if s == 4 {
                                    "Ultimate"
                                } else {
                                    p.tiers.get(id).map_or("", String::as_str)
                                };
                                (
                                    g.hero.as_str(),
                                    id.as_str(),
                                    tier,
                                    1,
                                    format!(
                                        "{} · {}   {}  {}",
                                        s + 1,
                                        HEADINGS[STAGES[s] as usize],
                                        id,
                                        tier
                                    ),
                                )
                            } else if let Some(o) = g.items.get(i - OBJECT) {
                                (
                                    "",
                                    o.id.as_str(),
                                    rarity(&o.id),
                                    o.count,
                                    format!("{} ×{}", items::name(&o.id), o.count),
                                )
                            } else {
                                ("", "", "", 1, "Add magical object".into())
                            };
                            let hit =
                                self.plan_icon(ui, hero, id, tier, count, m.cursor == i, side);
                            if hit.clicked() {
                                m.cursor = i;
                                select = true;
                            }
                            if m.cursor == i && reveal {
                                hit.scroll_to_me(None);
                            }
                            if hit.hovered() || m.cursor == i && detail.is_empty() {
                                detail = label;
                            }
                        }
                    });
                }
                ui.label(detail);
            });
        if select {
            match m.cursor {
                0 => m.commit(false)?,
                1 => {
                    m.original = m.draft.name.clone();
                    m.go(Page::Rename)
                }
                2 => m.go(Page::Heroes),
                3 => {
                    m.back();
                }
                4 => {
                    m.scenario = Default::default();
                    m.go(Page::Effects);
                }
                5 => {
                    if self.src.peer.is_some() {
                        if !m.destination.ready() {
                            m.destination.update(&m.draft, false)?;
                            return Ok(());
                        }
                        // An edited local target must remain intact when targeting another device.
                        if m.draft.active && m.index.is_some_and(|i| m.saved[i] != m.draft) {
                            m.index = None;
                            m.draft.active = false;
                        }
                        m.commit(false)?;
                        m.index = Some(m.index.unwrap_or(m.saved.len() - 1));
                        m.go(Page::Detail);
                        m.destination.update(&m.draft, false)?;
                    } else if self.src.local && !cfg!(target_os = "macos") {
                        m.draft.active = true;
                        m.commit(false)?;
                    } else {
                        return Err("Choose a gaming device above first.".into());
                    }
                }
                i => {
                    if i < OBJECT
                        && slots.iter().filter(|n| !n.is_empty()).count() != g.talents.len()
                    {
                        return Err("This imported talent list exceeds the available slots. Change hero to reset talents.".into());
                    }
                    let mut picker = Picker::open(p, i - FIRST);
                    if picker.options.is_empty() {
                        return Err(if i == FIRST + 9 {
                            "Choose an Ultimate in slot 5 first."
                        } else {
                            "No available choices."
                        }
                        .into());
                    }
                    let cursor = picker
                        .options
                        .iter()
                        .position(|n| n == &picker.current)
                        .unwrap_or(0);
                    picker.reset(p, cursor);
                    m.go(Page::Picker);
                    m.cursor = cursor;
                    m.picker = picker;
                }
            }
        }
        Ok(())
    }
}

impl App {
    pub(super) fn pick_slot(&mut self, ui: &mut Ui, input: &Input, m: &mut Planner) {
        let picker = &mut m.picker;
        let hero = if picker.slot < 10 {
            m.draft.goals.hero.as_str()
        } else {
            ""
        };
        let group = |id: &str| {
            if id.is_empty() {
                "Remove"
            } else if hero.is_empty() {
                rarity(id)
            } else {
                ""
            }
        };
        let cols = ((ui.available_width() / 78.) as usize).clamp(1, 12);
        let mut rows = vec![];
        let mut start = 0;
        while start < picker.options.len() {
            let n = picker.options[start..]
                .iter()
                .take(cols)
                .take_while(|id| group(id) == group(&picker.options[start]))
                .count();
            rows.push(start..start + n);
            start += n;
        }
        let old = m.cursor;
        navigate(&mut m.cursor, &rows, input);
        let reveal = std::mem::take(&mut m.reveal) || old != m.cursor;
        let mut select = input.accept;
        let mut hovered = None;
        ScrollArea::vertical()
            .id_salt(("build picker", picker.slot))
            .auto_shrink([false, true])
            .max_height((ui.available_height() - 150.).max(90.))
            .show(ui, |ui| {
                if input.scroll != 0. {
                    ui.scroll_with_delta(vec2(0., input.scroll));
                }
                let mut previous = "";
                for row in rows {
                    let heading = group(&picker.options[row.start]);
                    if heading != previous && heading != "Remove" {
                        ui.label(title(heading, 19.).color(color(heading)));
                    }
                    previous = heading;
                    ui.horizontal(|ui| {
                        for i in row {
                            let id = &picker.options[i];
                            let hit = if id.is_empty() {
                                ui.add_sized([120., 38.], choice("Remove", m.cursor == i))
                            } else {
                                self.plan_icon(
                                    ui,
                                    hero,
                                    id,
                                    if hero.is_empty() {
                                        rarity(id)
                                    } else {
                                        "Common"
                                    },
                                    1,
                                    m.cursor == i,
                                    66.,
                                )
                            };
                            if hit.hovered() && !reveal {
                                hovered = Some(i);
                            }
                            if hit.clicked() {
                                m.cursor = i;
                                select = true;
                            }
                            if reveal && m.cursor == i {
                                hit.scroll_to_me(None);
                            }
                        }
                    });
                }
            });
        if m.cursor != old {
            picker.reset(&m.draft, m.cursor);
        }
        let i = m.cursor;
        let adjustable = picker.adjustable(&picker.options[i]);
        let mut cancel = false;
        let [ok, back, down, up] = self.controls.device.labels();
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            if adjustable {
                let (lower, higher) = if hero.is_empty() {
                    ("Decrease", "Increase")
                } else {
                    ("Downgrade", "Upgrade")
                };
                let less = ui
                    .add_sized([135., 36.], choice(&format!("− {lower} · {down}"), false))
                    .clicked()
                    || input.action;
                let more = ui
                    .add_sized([135., 36.], choice(&format!("+ {higher} · {up}"), false))
                    .clicked()
                    || input.star;
                picker.adjust(i, i32::from(more) - i32::from(less));
                if picker.pending > 0 {
                    if hero.is_empty() {
                        ui.label(format!("×{}", picker.pending));
                    } else {
                        let t = TIERS[picker.pending as usize - 1];
                        ui.colored_label(color(t), t);
                    }
                }
            }
            select |= ui
                .add_sized(
                    [115., 36.],
                    choice(
                        &format!(
                            "{} · {ok}",
                            if picker.pending == 0 {
                                "Remove"
                            } else {
                                "Confirm"
                            }
                        ),
                        true,
                    ),
                )
                .clicked();
            cancel = ui
                .add_sized([100., 36.], choice(&format!("Cancel · {back}"), false))
                .clicked();
        });
        let id = &picker.options[hovered.unwrap_or(i)];
        if !id.is_empty() {
            let (label, info) = if hero.is_empty() {
                (
                    items::name(id).to_string(),
                    crate::descriptions::item(items::name(id)),
                )
            } else {
                let rank = catalog(hero)
                    .into_iter()
                    .find(|t| t.0 == id)
                    .map_or(0, |t| t.2);
                (
                    format!("{id} · Rank {rank}"),
                    crate::descriptions::talent(hero, id),
                )
            };
            ui.label(title(&label, 20.).color(GOLD));
            if let Some(lines) = info
                && let Some(line) = lines
                    .get(picker.pending.saturating_sub(1) as usize)
                    .filter(|_| !hero.is_empty())
                    .or(lines.first())
            {
                ui.label(line);
            }
        }
        if cancel {
            m.back();
        } else if select {
            let removed = picker.slot >= 10 && picker.pending == 0;
            picker.apply(&mut m.draft, i);
            m.back();
            if removed {
                m.cursor = OBJECT + m.draft.goals.items.len();
            }
        }
    }
}

#[test]
fn ultimate_branches_and_sparse_slots_round_trip() {
    for (hero, _) in heroes::plan_catalog() {
        let mut p = Plan::default();
        p.goals.hero = hero.into();
        assert!(Picker::open(&p, 9).options.is_empty());
        let ult = Picker::open(&p, 4);
        assert_eq!(ult.options.len(), 2, "{hero}");
        assert!(!ult.adjustable(&ult.options[0]));
        ult.apply(&mut p, 0);
        let mut upgrade = Picker::open(&p, 9);
        assert_eq!(upgrade.options.len(), 2, "{hero}");
        upgrade.adjust(0, 2);
        upgrade.apply(&mut p, 0);
        Picker::open(&p, 8).apply(&mut p, 0);
        let mut p: Plan = serde_json::from_slice(&serde_json::to_vec(&p).unwrap()).unwrap();
        let slots = positions(&p);
        assert!(slots[1].is_empty() && !slots[8].is_empty());
        assert_eq!(p.tiers[&slots[9]], "Epic");
        ult.apply(&mut p, 0);
        assert_eq!(slots, positions(&p));
        ult.apply(&mut p, 1);
        assert!(positions(&p)[9].is_empty() && !p.tiers.contains_key(&slots[9]));
        let other = Picker::open(&p, 9);
        assert_eq!(other.options.len(), 2);
        assert!(other.options.iter().all(|n| !upgrade.options.contains(n)));
        other.apply(&mut p, 0);
        let remove = Picker::open(&p, 4);
        remove.apply(&mut p, remove.options.len() - 1);
        assert!(positions(&p)[9].is_empty());
    }
}

#[test]
fn stack_removal_is_pending_and_unique_objects_never_repeat() {
    let mut p = Plan::default();
    for tier in ["Common", "Legendary", "Cursed"] {
        let mut add = Picker::open(&p, 10);
        let i = add
            .options
            .iter()
            .position(|id| rarity(id) == tier)
            .unwrap();
        let id = add.options[i].clone();
        add.adjust(i, 1);
        assert_eq!(add.pending, if tier == "Common" { 2 } else { 1 });
        add.apply(&mut p, i);
        assert!(!Picker::open(&p, 11).options.contains(&id));
        let mut edit = Picker::open(&p, 10);
        edit.reset(&p, i);
        edit.adjust(i, -2);
        assert_eq!(p.goals.items.len(), 1);
        if tier == "Common" {
            assert_eq!(edit.pending, 0);
            edit.apply(&mut p, i)
        } else {
            assert_eq!(edit.pending, 1);
            let remove = edit.options.len() - 1;
            edit.reset(&p, remove);
            edit.apply(&mut p, remove);
        }
        assert!(p.goals.items.is_empty());
    }
}

#[test]
fn handheld_and_desktop_picker_restore_focus_and_cancel_edits() {
    use crate::desktop::input::Device;
    let tmp = crate::library::tests::Temp::new();
    for (device, size) in [
        (Device::DualSense, vec2(1280., 800.)),
        (Device::Xbox, vec2(1920., 1080.)),
    ] {
        let ctx = Context::default();
        let mut fonts = FontDefinitions::default();
        crate::desktop::view::add_fonts(&mut fonts);
        ctx.set_fonts(fonts);
        let mut app = App::new(
            &ctx,
            false,
            Source {
                root: tmp.0.clone(),
                local: true,
                all_devices: false,
                peer: None,
            },
            None,
            Default::default(),
            Default::default(),
        );
        app.controls.device = device;
        let mut saved = Plan::default();
        saved.name = "Test".into();
        saved.goals.hero = "Beowulf".into();
        Picker::open(&saved, 0).apply(&mut saved, 0);
        let m = &mut app.planner;
        m.ready = true;
        m.saved = vec![saved.clone()];
        m.cursor = LIBRARY_ACTIONS.len();
        let frame = |app: &mut App, mut input: Input| {
            let _ = ctx.run(
                eframe::egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                    ..Default::default()
                },
                |ctx| {
                    CentralPanel::default().show(ctx, |ui| app.plans_ui(ui, &input));
                    input = Input::default();
                },
            );
        };
        let accept = || Input {
            accept: true,
            ..Default::default()
        };
        let down = || Input {
            row: 1,
            ..Default::default()
        };
        let back = || Input {
            back: true,
            ..Default::default()
        };
        let up_tier = || Input {
            star: true,
            ..Default::default()
        };
        for input in [
            accept(),
            down(),
            accept(),
            down(),
            accept(),
            up_tier(),
            back(),
        ] {
            frame(&mut app, input);
        }
        assert_eq!((app.planner.page, app.planner.cursor), (Page::Edit, FIRST));
        assert_eq!(app.planner.draft, saved);
        for input in [down(), accept(), up_tier(), accept()] {
            frame(&mut app, input);
        }
        assert_eq!(app.planner.draft.goals.items[0].count, 2);
        assert_eq!(app.planner.cursor, OBJECT);
        frame(&mut app, back());
        assert_eq!(
            (app.planner.page, app.planner.cursor),
            (Page::Library, LIBRARY_ACTIONS.len())
        );
        assert_eq!(app.planner.saved, [saved]);
    }
}
