use super::*;

// Draw a soft silhouette from the original alpha. No second atlas or texture upload.
pub(super) fn portrait(p: &Painter, texture: TextureId, center: Pos2, size: f32) {
    let uv = Rect::from_min_max(Pos2::ZERO, pos2(1., 1.));
    let rect = Rect::from_center_size(center, Vec2::splat(size));
    for (x, y, alpha) in [
        (0., 1., 46),
        (-1., 1., 30),
        (1., 1., 30),
        (0., 2., 32),
        (-2., 1., 12),
        (2., 1., 12),
        (0., 3., 12),
        (0., 0., 20),
    ] {
        p.image(
            texture,
            rect.translate(vec2(x, y)),
            uv,
            Color32::from_rgba_unmultiplied(18, 17, 23, alpha),
        );
    }
    p.image(texture, rect, uv, Color32::WHITE);
}

fn summary(row: &Row) -> String {
    let totals = combat::damage_totals(row);
    let known = totals
        .verified
        .or((totals.observed > 0.).then_some(totals.combined));
    let mut parts = Vec::new();
    if let Some(hp) = row.get("hp").and_then(Value::as_f64) {
        parts.push(format!("{hp:.0} HP"));
    }
    if let Some(total) = known {
        let label = if row.contains_key("peer_partial") && totals.verified.is_none() {
            "observed"
        } else {
            "damage"
        };
        parts.push(format!("{} {label}", build::number(total)));
    } else if let Some(hits) = num(row, "enemy_hits") {
        parts.push(format!("{hits} hits"));
    }
    if parts.is_empty() {
        return "No stats recorded".into();
    }
    parts.join(" · ")
}

impl App {
    pub(super) fn party_cards(
        &mut self,
        ui: &mut Ui,
        party: &[Row],
        mut selected: usize,
        input: &Input,
    ) -> usize {
        let mut focus = self.party_focus;
        if input.back
            || input.row != 0
            || self.controls.device == super::super::input::Device::Mouse
        {
            focus = false;
        }
        if input.inspect[1] < 0 && !self.inspect_above {
            focus = true;
        }
        if input.inspect[1] > 0 {
            focus = false;
        }
        if focus {
            selected = selected
                .saturating_add_signed(input.inspect[0] as isize)
                .min(party.len() - 1);
        }
        self.party_focus = focus;
        let cols = ((ui.available_width() / 190.) as usize).clamp(1, party.len());
        for (line, group) in party.chunks(cols).enumerate() {
            ui.columns(cols, |cells| {
                for (col, row) in group.iter().enumerate() {
                    let i = line * cols + col;
                    let ui = &mut cells[col];
                    let (r, response) =
                        ui.allocate_exact_size(vec2(ui.available_width(), 52.), Sense::click());
                    if response.clicked() {
                        selected = i;
                    }
                    let name = hero(row);
                    let label = if i == 0 {
                        format!("You · {name}")
                    } else {
                        name.into()
                    };
                    let info = summary(row);
                    response.widget_info(|| {
                        WidgetInfo::labeled(WidgetType::Button, true, format!("{label} · {info}"))
                    });
                    let active = i == selected;
                    let p = ui.painter();
                    let edge = if (active && focus) || response.hovered() {
                        GOLD
                    } else {
                        EDGE
                    };
                    p.rect(
                        r,
                        5.,
                        if active {
                            Color32::from_rgb(63, 49, 39)
                        } else {
                            PANEL
                        },
                        Stroke::new(1.5_f32, edge),
                        StrokeKind::Inside,
                    );
                    let key = self.texture(ui, name, "@Portrait");
                    let center = r.left_center() + vec2(24., 0.);
                    if let Some(t) = self.textures.get(&key) {
                        portrait(p, t.id(), center, 39.);
                    } else {
                        badge(ui, center, name, DUST);
                    }
                    let rect = r.shrink2(vec2(5., 3.));
                    let painter = p.with_clip_rect(rect);
                    let at = rect.left_top() + vec2(44., 2.);
                    painter.text(
                        at,
                        Align2::LEFT_TOP,
                        label,
                        face(17.),
                        if active { GOLD } else { PAPER },
                    );
                    painter.text(
                        at + vec2(0., 22.),
                        Align2::LEFT_TOP,
                        info,
                        FontId::proportional(13.),
                        PAPER,
                    );
                }
            });
        }
        selected
    }
}

#[test]
fn no_invented_ally_damage() {
    let mut row = Row::new();
    row.insert("peer_partial".into(), true.into());
    assert_eq!(summary(&row), "No stats recorded");
    row.insert("enemy_hits".into(), 13.into());
    assert_eq!(summary(&row), "13 hits");
    row.insert("hp".into(), 0.into());
    assert_eq!(summary(&row), "0 HP · 13 hits");
}
