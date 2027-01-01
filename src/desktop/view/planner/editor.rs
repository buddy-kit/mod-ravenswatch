use super::*;

pub(super) const TIERS: [&str; 4] = ["Common", "Rare", "Epic", "Legendary"];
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

pub(super) fn positions(p: &Plan) -> [String; 10] {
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

fn adjust_controls(
    ui: &mut Ui,
    object: bool,
    tier: &str,
    count: u64,
    adjustable: bool,
    device: crate::desktop::input::Device,
    texture: Option<TextureId>,
) -> i32 {
    let mut delta = 0;
    ui.vertical_centered(|ui| {
        if !adjustable {
            ui.label(small(if object {
                "Unique object"
            } else {
                "Fixed Ultimate"
            }));
            return;
        }
        ui.label(
            title(
                if object {
                    format!("Quantity ×{count}")
                } else {
                    format!("Rarity · {}", if tier.is_empty() { "Common" } else { tier })
                },
                19.,
            )
            .color(GOLD),
        );
        ui.horizontal(|ui| {
            let width = (ui.available_width() - ui.spacing().item_spacing.x) * 0.5;
            for (caption, change, blocked) in [
                (
                    if object { "Less" } else { "Lower" },
                    -1,
                    !object && (tier == "Common" || tier.is_empty()),
                ),
                (
                    if object { "More" } else { "Raise" },
                    1,
                    if object {
                        count >= 99
                    } else {
                        tier == "Legendary"
                    },
                ),
            ] {
                if ui
                    .add_enabled_ui(!blocked, |ui| {
                        let hit = ui.add_sized([width, 40.], choice("", false));
                        let key = if change < 0 { 2 } else { 3 };
                        let hint = device.labels()[key];
                        let inset = if texture.is_none() && device.pad() {
                            38.
                        } else {
                            20.
                        };
                        commands::keycaps(
                            ui.painter(),
                            hit.rect.left_center() + vec2(inset, 0.),
                            texture,
                            device,
                            hint,
                            &[if device.pad() { key } else { 0 }],
                        );
                        ui.painter().text(
                            hit.rect.center() + vec2(inset - 4., 0.),
                            Align2::CENTER_CENTER,
                            caption,
                            FontId::proportional(16.),
                            PAPER,
                        );
                        hit.widget_info(|| {
                            WidgetInfo::labeled(WidgetType::Button, ui.is_enabled(), caption)
                        });
                        hit
                    })
                    .inner
                    .clicked()
                {
                    delta = change;
                }
            }
        });
    });
    delta
}

fn adjust_slot(p: &mut Plan, slot: usize, delta: i32) {
    if slot < 10 {
        let id = &positions(p)[slot];
        if slot != 4 && !id.is_empty() {
            let tier = p.tiers.entry(id.clone()).or_default();
            let index = TIERS.iter().position(|t| t == tier).unwrap_or_default();
            *tier = TIERS[(index as i32 + delta).clamp(0, 3) as usize].into();
        }
    } else if let Some(item) = p.goals.items.get_mut(slot - 10)
        && !items::unique_object(&item.id)
    {
        item.count = item.count.saturating_add_signed(delta.into()).clamp(1, 99);
    }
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
        self.pending = self.value(p, i);
    }
    fn value(&self, p: &Plan, i: usize) -> u64 {
        let id = &self.options[i];
        if id.is_empty() {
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

pub(super) fn navigate(cursor: &mut usize, rows: &[std::ops::Range<usize>], input: &Input) {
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
                let border = if focus { GOLD } else { EDGE };
                diamond(ui.painter(), r.center(), inner.width() * 0.5, PANEL, border);
                let frame = Rect::from_center_size(r.center(), inner.size() * 0.75);
                ui.painter().rect(
                    frame,
                    2.,
                    BG,
                    Stroke::new(2_f32, border),
                    StrokeKind::Inside,
                );
            }
            ui.painter().text(
                r.center(),
                Align2::CENTER_CENTER,
                if hero.is_empty() { "+" } else { "?" },
                face(26.),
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
            if hero.is_empty() {
                diamond(
                    ui.painter(),
                    r.center(),
                    r.width() * 0.5 - 1.,
                    Color32::TRANSPARENT,
                    GOLD,
                );
                diamond(
                    ui.painter(),
                    r.center(),
                    r.width() * 0.5 - 2.,
                    Color32::TRANSPARENT,
                    GOLD,
                );
            } else {
                ui.painter()
                    .rect_stroke(r, 5., Stroke::new(2_f32, GOLD), StrokeKind::Inside);
            }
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
        let mortar = effects::mortar(&g.items).is_some();
        let end = OBJECT + g.items.len() + 1;
        let mut rows = vec![0..FIRST, FIRST..OBJECT];
        rows.extend((OBJECT..end).step_by(10).map(|i| i..end.min(i + 10)));
        navigate(&mut m.cursor, &rows, input);
        let mut select = input.accept;
        let focused = m.scenario.focus.is_none();
        let key = self.texture(ui, &g.hero, "@Portrait");
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(102., 106.), Sense::hover());
            if let Some(t) = self.textures.get(&key) {
                roster::portrait(ui.painter(), t.id(), r.center(), 98.);
            }
            ui.vertical(|ui| {
                ui.add(Label::new(title(&p.name, 28.)).truncate())
                    .on_hover_text(&p.name);
                ui.label(RichText::new(&g.hero).size(16.).color(GOLD));
                ui.horizontal_wrapped(|ui| {
                    for (i, label) in ACTIONS.iter().enumerate() {
                        if ui
                            .add_sized(
                                [[100., 88., 126., 78., 84., 135.][i], 36.],
                                choice(label, focused && m.cursor == i),
                            )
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
        let mut hover = None;
        let mut detail = None;
        let height = ui.available_height();
        let info_height = (height * 0.34).clamp(140., 210.).min(height * 0.48);
        let grid_height = (height - info_height - 24.).max(60.);
        let mut delta = i32::from(input.star) - i32::from(input.action);
        let mut remove = false;
        ui.add_space(12.);
        let side =
            ((ui.available_width() - 9. * ui.spacing().item_spacing.x) / 10.).clamp(24., 104.);
        ScrollArea::vertical()
            .id_salt("build slots")
            .max_height(grid_height)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                gallery::heading(ui, "Talents", format!("{} / 10", g.talents.len()));
                for row in &rows[1..] {
                    if row.start == OBJECT {
                        ui.add_space(12.);
                        gallery::heading(ui, "Magical objects", g.items.len().to_string());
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
                            let destroyed = mortar && i >= OBJECT && tier == "Legendary";
                            let adjustable = !id.is_empty()
                                && i != FIRST + 4
                                && (i < OBJECT || !items::unique_object(id));
                            let hit = ui
                                .allocate_ui_with_layout(
                                    vec2(side, side + 24.),
                                    Layout::top_down(Align::Center),
                                    |ui| {
                                        let hit = self.plan_icon(
                                            ui,
                                            hero,
                                            id,
                                            tier,
                                            count,
                                            focused && m.cursor == i,
                                            side,
                                        );
                                        if destroyed {
                                            effects::crossed(ui, hit.rect.shrink(5.));
                                        }
                                        let caption = if i < OBJECT {
                                            let slot = i - FIRST;
                                            match slot {
                                                0 => "1 · Start".to_string(),
                                                4 => "5 · Ult".to_string(),
                                                9 => "10 · Upgrade".to_string(),
                                                _ => (slot + 1).to_string(),
                                            }
                                        } else if id.is_empty() {
                                            "Add".into()
                                        } else {
                                            String::new()
                                        };
                                        ui.add(
                                            Label::new(small(caption).color(if i == m.cursor {
                                                GOLD
                                            } else {
                                                DUST
                                            }))
                                            .truncate(),
                                        );
                                        hit
                                    },
                                )
                                .inner;
                            hit.widget_info(|| {
                                WidgetInfo::selected(
                                    WidgetType::Button,
                                    true,
                                    m.cursor == i,
                                    &label,
                                )
                            });
                            if hit.clicked() {
                                m.cursor = i;
                                select = true;
                            }
                            if m.cursor == i && reveal {
                                hit.scroll_to_me(None);
                            }
                            if hit.hovered() && !id.is_empty() {
                                hover = Some(i);
                            }
                            if m.cursor == i {
                                detail =
                                    Some((hero, id, tier, count, label, destroyed, adjustable));
                            }
                        }
                    });
                }
            });
        // Ignore slots crossed on the way to the shared controls.
        let (now, moved) = ui.input(|s| (s.time, s.pointer.delta() != Vec2::ZERO));
        if reveal || select || !focused || delta != 0 || hover.is_none() {
            m.slot_hover = None;
        } else if let Some(i) = hover {
            if moved && m.slot_hover.map(|h| h.0) != Some(i) {
                m.slot_hover = Some((i, now));
            }
            if let Some((candidate, start)) = m.slot_hover
                && candidate == i
                && m.cursor != i
            {
                if now - start >= 0.12 {
                    m.cursor = i;
                    ui.ctx().request_repaint();
                } else {
                    ui.ctx()
                        .request_repaint_after(std::time::Duration::from_millis(40));
                }
            }
        }
        ui.separator();
        if let Some((hero, id, tier, count, label, destroyed, adjustable)) = detail {
            if id.is_empty() {
                ui.label(label);
            } else {
                let device = self.controls.device;
                let sheet = self.texture(ui, "", device.sheet());
                let texture = self.textures.get(&sheet).map(|t| t.id());
                let width = if texture.is_none() && device.pad() {
                    282.
                } else {
                    218.
                };
                let [mut info, mut controls] = gallery::panes(ui, ui.available_width() - width);
                ScrollArea::vertical()
                    .id_salt(("slot info", id))
                    .show(&mut info, |ui| {
                        super::super::build::planned_tooltip(ui, hero, id, tier, count);
                    });
                if destroyed {
                    controls.colored_label(RED, "Destroyed by the Mortar · inactive");
                }
                let adjustment = adjust_controls(
                    &mut controls,
                    hero.is_empty(),
                    tier,
                    count,
                    adjustable,
                    device,
                    texture,
                );
                if adjustment != 0 {
                    delta = adjustment;
                }
            }
        } else {
            ui.label(small(
                "Highlight a talent or magical object to see its effects.",
            ));
        }
        if select || delta != 0 {
            m.scenario.focus = None;
        }
        if delta != 0 && m.cursor >= FIRST {
            remove = delta < 0
                && m.cursor >= OBJECT
                && g.items
                    .get(m.cursor - OBJECT)
                    .is_some_and(|o| o.count == 1 && !items::unique_object(&o.id));
            if !remove {
                adjust_slot(&mut m.draft, m.cursor - FIRST, delta);
                return Ok(());
            }
        }
        if select || remove {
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
                    m.scenario.focus = Some(0);
                    m.scenario.reveal = true;
                }
                5 => {
                    if self.src.peer.is_some() {
                        if !m.destination.ready() {
                            m.destination.update(&m.draft, false)?;
                            return Ok(());
                        }
                        m.save_before_targeting()?;
                        m.destination.update(&m.draft, false)?;
                    } else if self.src.local && !cfg!(target_os = "macos") {
                        m.draft.active = true;
                        m.commit(false)?;
                    } else if self.src.combined() || cfg!(target_os = "macos") {
                        m.save_before_targeting()?;
                        self.all_targets(m)?;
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
                        .position(|n| {
                            if remove {
                                n.is_empty()
                            } else {
                                n == &picker.current
                            }
                        })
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
        let gap = ui.spacing().item_spacing;
        let height = ui.available_height();
        let side = ((ui.available_width() - 9. * gap.x) / 10.)
            .clamp(24., 86.)
            .min(height * 0.16);
        let info_height = (height * 0.17).clamp(92., 124.);
        let grid_height = (height - side - info_height - 40. - 3. * gap.y).max(72.);
        let icon = (ui.available_width() / 12.).clamp(84., 112.);
        let cols = (((ui.available_width() - 16. + gap.x) / (icon + gap.x)) as usize).max(1);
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
            .auto_shrink([false, false])
            .max_height(grid_height)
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
                                    icon,
                                )
                            };
                            let name = if id.is_empty() {
                                "Remove"
                            } else if hero.is_empty() {
                                items::name(id)
                            } else {
                                id.as_str()
                            };
                            hit.widget_info(|| {
                                WidgetInfo::selected(WidgetType::Button, true, m.cursor == i, name)
                            });
                            if hit.hovered() && !reveal {
                                hovered = Some(i);
                            }
                            if hit.clicked() {
                                m.cursor = i;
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
        let draft = &m.draft;
        let [ok, back, _, _] = self.controls.device.labels();
        let display = hovered.unwrap_or(i);
        let id = &picker.options[display];
        let pending = picker.value(draft, display);
        let line = ui.available_rect_before_wrap();
        ui.painter()
            .hline(line.x_range(), line.top(), Stroke::new(1_f32, EDGE));
        ScrollArea::vertical()
            .id_salt(("selection info", display))
            .auto_shrink([false, false])
            .max_height(info_height)
            .show(ui, |ui| {
                if id.is_empty() {
                    let name = if hero.is_empty() {
                        items::name(&picker.current)
                    } else {
                        &picker.current
                    };
                    ui.label(title(&format!("Remove {name}"), 23.));
                    return;
                }
                let (name, tier, info) = if hero.is_empty() {
                    (
                        items::name(id).to_string(),
                        rarity(id),
                        crate::descriptions::item(items::name(id)),
                    )
                } else {
                    let rank = catalog(hero)
                        .into_iter()
                        .find(|t| t.0 == id)
                        .map_or(0, |t| t.2);
                    let tier = if picker.slot == 4 {
                        "Ultimate"
                    } else {
                        TIERS[pending as usize - 1]
                    };
                    (
                        format!("{id} · Rank {rank}"),
                        tier,
                        crate::descriptions::talent(hero, id),
                    )
                };
                ui.horizontal(|ui| {
                    ui.label(title(&name, 23.).color(PAPER));
                    ui.colored_label(color(tier), tier);
                    if display != i {
                        ui.label(small("Preview"));
                    }
                });
                if let Some(lines) = info
                    && let Some(line) = lines
                        .get(pending as usize - 1)
                        .filter(|_| !hero.is_empty())
                        .or(lines.first())
                {
                    ui.label(RichText::new(line).size(16.));
                }
                if hero.is_empty() {
                    super::super::build::planned_set(ui, id, pending);
                }
            });
        let slots = positions(draft);
        let mortar = picker.options[i] == effects::MORTAR
            || draft
                .goals
                .items
                .iter()
                .enumerate()
                .any(|(j, o)| j + 10 != picker.slot && o.id == effects::MORTAR);
        ui.horizontal(|ui| {
            let first = if hero.is_empty() {
                10 + ((picker.slot - 10) / 10) * 10
            } else {
                0
            };
            for slot in first..first + 10 {
                let (id, tier, count) = if slot == picker.slot {
                    let id = picker.options[i].as_str();
                    if picker.pending == 0 {
                        ("", "", 1)
                    } else if hero.is_empty() {
                        (id, rarity(id), picker.pending)
                    } else if slot == 4 {
                        (id, "Ultimate", 1)
                    } else {
                        (id, TIERS[picker.pending as usize - 1], 1)
                    }
                } else if slot < 10 {
                    let id = slots[slot].as_str();
                    (id, draft.tiers.get(id).map_or("", String::as_str), 1)
                } else if let Some(item) = draft.goals.items.get(slot - 10) {
                    (item.id.as_str(), rarity(&item.id), item.count)
                } else {
                    break;
                };
                let hit = self.plan_icon(ui, hero, id, tier, count, slot == picker.slot, side);
                if slot >= 10 && mortar && tier == "Legendary" {
                    effects::crossed(ui, hit.rect.shrink(5.));
                }
            }
        });
        let mut cancel = false;
        ui.horizontal_wrapped(|ui| {
            select |= ui
                .add_sized(
                    [165., 40.],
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
                .add_sized([155., 40.], choice(&format!("Cancel · {back}"), false))
                .clicked();
        });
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
        let upgrade = Picker::open(&p, 9);
        assert_eq!(upgrade.options.len(), 2, "{hero}");
        upgrade.apply(&mut p, 0);
        adjust_slot(&mut p, 9, 2);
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
        let add = Picker::open(&p, 10);
        let i = add
            .options
            .iter()
            .position(|id| rarity(id) == tier)
            .unwrap();
        let id = add.options[i].clone();
        add.apply(&mut p, i);
        adjust_slot(&mut p, 10, 1);
        assert_eq!(p.goals.items[0].count, if tier == "Common" { 2 } else { 1 });
        assert!(!Picker::open(&p, 11).options.contains(&id));
        adjust_slot(&mut p, 10, -2);
        assert_eq!(p.goals.items[0].count, 1);
        let mut edit = Picker::open(&p, 10);
        let remove = edit.options.len() - 1;
        edit.reset(&p, remove);
        assert_eq!(edit.pending, 0);
        assert_eq!(p.goals.items.len(), 1);
        edit.apply(&mut p, remove);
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
        for input in [down(), accept(), accept(), up_tier()] {
            frame(&mut app, input);
        }
        assert_eq!(app.planner.draft.goals.items[0].count, 2);
        assert_eq!(app.planner.cursor, OBJECT);
        for _ in 0..2 {
            frame(
                &mut app,
                Input {
                    action: true,
                    ..Default::default()
                },
            );
        }
        assert_eq!(app.planner.page, Page::Picker);
        assert_eq!(app.planner.picker.pending, 0);
        frame(&mut app, back());
        assert_eq!(app.planner.draft.goals.items[0].count, 1);
        frame(&mut app, back());
        assert_eq!(
            (app.planner.page, app.planner.cursor),
            (Page::Library, LIBRARY_ACTIONS.len())
        );
        assert_eq!(app.planner.saved, [saved]);
        frame(
            &mut app,
            Input {
                step: 1,
                ..Default::default()
            },
        );
        assert_eq!(app.planner.inspect, Some(0));
        frame(&mut app, accept());
        assert_eq!(app.planner.page, Page::Library);
        frame(&mut app, back());
        assert_eq!(app.planner.inspect, None);
        assert_eq!(app.planner.cursor, LIBRARY_ACTIONS.len());
    }
}

#[test]
fn pointer_selects_a_pending_talent_before_confirming() {
    let tmp = crate::library::tests::Temp::new();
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
    app.planner.ready = true;
    let render = |app: &mut App, events| {
        ctx.run(
            eframe::egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280., 660.))),
                events,
                ..Default::default()
            },
            |ctx| {
                CentralPanel::default().show(ctx, |ui| app.plans_ui(ui, &Input::default()));
            },
        )
    };
    let click = |app: &mut App, pos| {
        for pressed in [true, false] {
            render(
                app,
                vec![
                    Event::PointerMoved(pos),
                    Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: Default::default(),
                    },
                ],
            );
        }
    };
    let choose = |app: &mut App, s: &str| {
        let pos = render(app, vec![])
            .shapes
            .into_iter()
            .find_map(|shape| {
                if let Shape::Text(t) = shape.shape
                    && t.galley.text().starts_with(s)
                {
                    let center = t.pos + t.galley.size() * 0.5;
                    assert!(shape.clip_rect.contains(center), "{s} clipped");
                    Some(center)
                } else {
                    None
                }
            })
            .unwrap_or_else(|| panic!("missing {s}"));
        click(app, pos);
    };
    choose(&mut app, "+ Create");
    choose(&mut app, "Beowulf");
    choose(&mut app, "?");
    assert_eq!(app.planner.page, Page::Picker);
    let second = render(&mut app, vec![])
        .shapes
        .into_iter()
        .filter_map(|s| match s.shape {
            Shape::Rect(r)
                if r.stroke.color == color("Common")
                    && r.rect.width() > 73.
                    && (r.rect.height() - r.rect.width()).abs() < 0.1 =>
            {
                Some(r.rect.center())
            }
            _ => None,
        })
        .nth(1)
        .unwrap();
    click(&mut app, second);
    assert_eq!(app.planner.cursor, 1);
    assert!(app.planner.draft.goals.talents.is_empty());
    let talent = app.planner.picker.options[1].clone();
    choose(&mut app, "Confirm");
    choose(&mut app, "Raise");
    assert_eq!(app.planner.page, Page::Edit);
    assert_eq!(app.planner.draft.tiers[&talent], "Rare");
    choose(&mut app, "Raise");
    assert_eq!(app.planner.draft.tiers[&talent], "Epic");
    choose(&mut app, "+");
    assert_eq!(app.planner.page, Page::Picker);
    let id = &app.planner.picker.options[0];
    let bonus = items::collection_bonus(id).unwrap();
    let output = render(&mut app, vec![]);
    assert!(
        output
            .shapes
            .iter()
            .any(|s| matches!(&s.shape, Shape::Text(t)
        if t.galley.text().contains("Set effect · 1/5") && t.galley.text().contains(bonus)
        && s.clip_rect.contains(t.pos + t.galley.size() * 0.5)))
    );
    choose(&mut app, "Cancel");
    let mut origin = None;
    for (slot, tier) in ["Common", "Cursed", "Legendary"].into_iter().enumerate() {
        let picker = Picker::open(&app.planner.draft, 10 + slot);
        let index = picker
            .options
            .iter()
            .position(|id| rarity(id) == tier)
            .unwrap();
        picker.apply(&mut app.planner.draft, index);
        app.planner.cursor = OBJECT + slot;
        let name = items::name(&app.planner.draft.goals.items[slot].id).to_string();
        let frame = render(&mut app, vec![]);
        let mut more = false;
        let mut pos = None;
        for shape in frame.shapes {
            if let Shape::Text(t) = shape.shape {
                more |= t.galley.text() == "More";
                if t.galley.text() == name {
                    pos = Some(t.pos);
                }
            }
        }
        assert_eq!(more, slot == 0);
        assert_eq!(*origin.get_or_insert(pos.unwrap()), pos.unwrap());
        if slot == 0 {
            choose(&mut app, "More");
            assert_eq!(app.planner.draft.goals.items[0].count, 2);
            choose(&mut app, "Less");
            assert_eq!(app.planner.draft.goals.items[0].count, 1);
        }
    }
    choose(&mut app, "Cancel");
    assert!(app.planner.saved.is_empty());
}

#[test]
fn adjustment_glyphs_follow_the_active_device_and_align_with_labels() {
    use crate::desktop::input::Device;
    let sheet = TextureId::User(123);
    for device in [
        Device::DualSense,
        Device::Xbox,
        Device::Switch,
        Device::Keys,
    ] {
        let ctx = Context::default();
        let mut fonts = FontDefinitions::default();
        crate::desktop::view::add_fonts(&mut fonts);
        ctx.set_fonts(fonts);
        let frame = ctx.run(Default::default(), |ctx| {
            CentralPanel::default().show(ctx, |ui| {
                ui.set_width(208.);
                adjust_controls(ui, true, "Common", 2, true, device, Some(sheet));
            });
        });
        let mut icons = vec![];
        let mut captions = vec![];
        for shape in frame.shapes {
            match shape.shape {
                Shape::Mesh(m) if m.texture_id == sheet => {
                    icons.push((m.calc_bounds().center(), (m.vertices[0].uv.x * 8.) as usize));
                }
                Shape::Text(t) if matches!(t.galley.text(), "Less" | "More") => {
                    captions.push(t.pos + t.galley.size() * 0.5);
                }
                _ => {}
            }
        }
        assert_eq!((icons.len(), captions.len()), (2, 2));
        for (i, ((icon, cell), label)) in icons.into_iter().zip(captions).enumerate() {
            assert_eq!(cell, if device.pad() { i + 2 } else { 0 });
            assert!(icon.x < label.x && (icon.y - label.y).abs() <= 1.);
        }
    }
}
