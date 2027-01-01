use super::*;

// Give the list and the canvas independent clipping and scroll positions.
pub(super) fn split(ui: &mut Ui, width: f32) -> [Ui; 2] {
    panes(ui, width.min(ui.available_width() * 0.48))
}

pub(super) fn panes(ui: &mut Ui, width: f32) -> [Ui; 2] {
    let (area, _) = ui.allocate_exact_size(ui.available_size(), Sense::hover());
    let x = area.left() + width;
    ui.painter()
        .vline(x, area.y_range(), Stroke::new(1_f32, EDGE));
    let mut left = area;
    left.set_right(x - 10.);
    let mut right = area;
    right.set_left(x + 10.);
    [left, right].map(|r| {
        let mut pane = ui.new_child(
            UiBuilder::new()
                .max_rect(r)
                .layout(Layout::top_down(Align::Min)),
        );
        pane.set_clip_rect(r.intersect(ui.clip_rect()));
        pane
    })
}

pub(super) fn heading(ui: &mut Ui, label: &str, count: String) {
    ui.horizontal(|ui| {
        ui.label(title(label, 22.).color(GOLD));
        ui.label(small(count));
        let line = ui.available_rect_before_wrap();
        let y = line.top() + 13.;
        ui.painter()
            .hline(line.left()..=line.right() - 5., y, Stroke::new(1_f32, EDGE));
        diamond(ui.painter(), pos2(line.right() - 5., y), 4., BG, GOLD);
    });
}

impl App {
    pub(super) fn plan_card(
        &mut self,
        ui: &mut Ui,
        plan: &Plan,
        focus: bool,
        active: bool,
    ) -> Response {
        let hero = &plan.goals.hero;
        let (r, hit) = ui.allocate_exact_size(
            vec2(ui.available_width(), 76.),
            Sense::click() - Sense::focusable_noninteractive(),
        );
        hit.widget_info(|| {
            WidgetInfo::selected(
                WidgetType::Button,
                true,
                focus,
                if active {
                    format!("{} · Active target", plan.name)
                } else {
                    plan.name.clone()
                },
            )
        });
        if ui.is_rect_visible(r) {
            let paint = ui.painter();
            if active || focus || hit.hovered() {
                paint.rect_filled(
                    r,
                    5.,
                    if active {
                        Color32::from_rgb(26, 52, 48)
                    } else if focus {
                        Color32::from_rgb(63, 47, 37)
                    } else {
                        PANEL
                    },
                );
                paint.rect_filled(
                    Rect::from_min_size(r.min, vec2(3., r.height())),
                    0.,
                    if active {
                        MINT
                    } else if focus {
                        GOLD
                    } else {
                        EDGE
                    },
                );
            }
            let key = self.texture(ui, hero, "@Portrait");
            let center = r.left_center() + vec2(34., 0.);
            if let Some(t) = self.textures.get(&key) {
                roster::portrait(paint, t.id(), center, 52.);
            } else {
                badge(ui, center, hero, GOLD);
            }
            let text = paint.with_clip_rect(Rect::from_min_max(
                r.min + vec2(66., 0.),
                r.max - vec2(7., 0.),
            ));
            let origin = r.min + vec2(66., 5.);
            let star = if plan.favorite { "★ " } else { "" };
            text.text(
                origin,
                Align2::LEFT_TOP,
                format!("{star}{}{}", if plan.sync.as_ref().is_some_and(|r| r.conflict) { "Conflict · " } else if plan.pinned { "Local · " } else { "" }, plan.name),
                face(19.),
                if focus { GOLD } else { PAPER },
            );
            if active {
                let badge = Rect::from_min_size(r.right_top() + vec2(-74., 28.), vec2(67., 20.));
                paint.rect_filled(badge, 4., MINT);
                paint.text(
                    badge.center(),
                    Align2::CENTER_CENTER,
                    "TARGET",
                    FontId::proportional(13.),
                    BG,
                );
                if focus || hit.hovered() {
                    paint.rect_stroke(r, 5., Stroke::new(2_f32, GOLD), StrokeKind::Inside);
                }
            }
            let hero_text = if active {
                text.with_clip_rect(Rect::from_min_max(r.min, r.max - vec2(78., 0.)))
            } else {
                text.clone()
            };
            hero_text.text(
                origin + vec2(0., 24.),
                Align2::LEFT_TOP,
                hero,
                FontId::proportional(15.),
                if active { MINT } else { PAPER },
            );
            text.text(
                origin + vec2(0., 45.),
                Align2::LEFT_TOP,
                format!(
                    "{} talent{}  ·  {} object{}",
                    plan.goals.talents.len(),
                    if plan.goals.talents.len() == 1 {
                        ""
                    } else {
                        "s"
                    },
                    plan.goals.items.len(),
                    if plan.goals.items.len() == 1 { "" } else { "s" }
                ),
                FontId::proportional(13.),
                DUST,
            );
        }
        hit.on_hover_text(&plan.name)
    }

    pub(super) fn hero_gallery(
        &mut self,
        ui: &mut Ui,
        m: &mut Planner,
        input: &Input,
        labels: &[String],
    ) -> bool {
        let cols = ((ui.available_width() / 148.) as usize).clamp(1, 6);
        let rows: Vec<_> = (0..labels.len())
            .step_by(cols)
            .map(|i| i..labels.len().min(i + cols))
            .collect();
        editor::navigate(&mut m.cursor, &rows, input);
        let reveal = std::mem::take(&mut m.reveal) || input.row != 0 || input.step != 0;
        let mut select = input.accept;
        ScrollArea::vertical()
            .id_salt("build heroes")
            .show(ui, |ui| {
                for row in rows {
                    ui.columns(cols, |cells| {
                        for (i, cell) in row.zip(cells) {
                            let name = &labels[i];
                            let focused = m.page == Page::Heroes && m.cursor == i;
                            let (r, hit) = cell.allocate_exact_size(
                                vec2(cell.available_width(), 154.),
                                Sense::click() - Sense::focusable_noninteractive(),
                            );
                            hit.widget_info(|| {
                                WidgetInfo::selected(WidgetType::Button, true, focused, name)
                            });
                            let p = cell.painter();
                            let tint = if focused || hit.hovered() { GOLD } else { EDGE };
                            p.rect(
                                r.shrink(2.),
                                7.,
                                PANEL,
                                Stroke::new(if focused { 2_f32 } else { 1_f32 }, tint),
                                StrokeKind::Inside,
                            );
                            let key = self.texture(cell, name, "@Portrait");
                            let center = r.center() - vec2(0., 14.);
                            if let Some(t) = self.textures.get(&key) {
                                roster::portrait(p, t.id(), center, 105.);
                            } else {
                                badge(cell, center, name, GOLD);
                            }
                            p.text(
                                r.center_bottom() - vec2(0., 11.),
                                Align2::CENTER_BOTTOM,
                                name,
                                face(19.),
                                if focused { GOLD } else { PAPER },
                            );
                            if focused && reveal {
                                hit.scroll_to_me(None);
                            }
                            if hit.clicked() {
                                m.cursor = i;
                                select = true;
                            }
                        }
                    });
                }
            });
        select
    }
}
