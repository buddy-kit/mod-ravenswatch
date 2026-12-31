use super::*;

struct Tile<'a> {
    name: &'a str,
    tier: &'a str,
    count: u64,
}

impl App {
    pub(super) fn review_link(
        &mut self,
        ui: &mut Ui,
        input: &Input,
        m: &mut Planner,
    ) -> Outcome<()> {
        let actions = ["Import", "Import & set as target", "Cancel"];
        let change = if input.step != 0 {
            input.step
        } else {
            input.row
        };
        m.cursor = (m.cursor as i32 + change).rem_euclid(actions.len() as i32) as usize;
        let mut select = input.accept;
        ui.vertical_centered(|ui| {
            ui.set_max_width(ui.available_width().min(860.));
            ui.add_space(12.);
            eframe::egui::Frame::new()
                .fill(INK)
                .stroke(Stroke::new(1_f32, EDGE))
                .corner_radius(10)
                .inner_margin(18)
                .show(ui, |ui| {
                    let mut area = ScrollArea::vertical()
                        .id_salt("maker_review")
                        .max_height((ui.available_height() - 84.).max(60.))
                        .auto_shrink([false, true]);
                    if std::mem::take(&mut m.reveal) {
                        area = area.vertical_scroll_offset(0.);
                    }
                    area.show(ui, |ui| {
                        if input.scroll != 0. {
                            ui.scroll_with_delta(vec2(0., input.scroll));
                        }
                        self.plan_preview(ui, &m.draft);
                    });
                    ui.add_space(14.);
                    ui.separator();
                    ui.add_space(8.);
                    ui.columns(actions.len(), |cells| {
                        for (i, (cell, label)) in cells.iter_mut().zip(actions).enumerate() {
                            if cell
                                .add_sized(
                                    [cell.available_width(), 44.],
                                    choice(label, m.cursor == i),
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
        if select {
            if m.cursor == 2 {
                m.back();
                m.back();
            } else {
                m.draft.active = m.cursor == 1;
                m.commit(false)?;
                m.link.clear();
            }
        }
        Ok(())
    }

    pub(super) fn plan_preview(&mut self, ui: &mut Ui, p: &Plan) {
        let g = &p.goals;
        let key = self.texture(ui, &g.hero, "@Portrait");
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(68., 72.), Sense::hover());
            if let Some(t) = self.textures.get(&key) {
                roster::portrait(ui.painter(), t.id(), r.center(), 66.);
            } else {
                badge(ui, r.center(), &g.hero, GOLD);
            }
            ui.vertical(|ui| {
                ui.label(title(&p.name, 24.).color(PAPER));
                ui.label(
                    RichText::new(if p.active {
                        format!("{}  ·  Active target", g.hero)
                    } else {
                        g.hero.clone()
                    })
                    .size(16.)
                    .color(if p.active { MINT } else { GOLD }),
                );
            });
        });
        if let Err(e) = p.check() {
            ui.colored_label(GOLD, e.to_string());
        }
        let talents = g
            .talents
            .iter()
            .map(|name| Tile {
                name,
                tier: p.tiers.get(name).map(String::as_str).unwrap_or(""),
                count: 1,
            })
            .collect::<Vec<_>>();
        let objects = g
            .items
            .iter()
            .map(|o| Tile {
                name: items::name(&o.id),
                tier: items::catalog_item(&o.id).map_or("", |i| i.rarity.as_str()),
                count: o.count,
            })
            .collect::<Vec<_>>();
        for (heading, hero, tiles) in [
            ("Talents", g.hero.as_str(), talents),
            ("Magical objects", "", objects),
        ] {
            if tiles.is_empty() {
                continue;
            }
            ui.add_space(5.);
            ui.horizontal(|ui| {
                ui.label(title(heading, 20.).color(GOLD));
                ui.label(small(tiles.len().to_string()));
                let r = ui.available_rect_before_wrap();
                ui.painter().hline(
                    r.x_range(),
                    ui.cursor().min.y + 12.,
                    Stroke::new(1_f32, EDGE),
                );
            });
            let cols = if hero.is_empty() {
                ((ui.available_width() / 98.) as usize)
                    .clamp(1, 8)
                    .min(tiles.len())
            } else {
                columns(ui.available_width())
            };
            for row in tiles.chunks(cols) {
                ui.columns(cols, |cells| {
                    for (tile, cell) in row.iter().zip(cells) {
                        cell.vertical_centered(|ui| {
                            let side = ui.available_width().clamp(28., 68.);
                            let (r, hit) = ui.allocate_exact_size(vec2(side, side), Sense::hover());
                            let tint = if tile.tier.is_empty() {
                                EDGE
                            } else {
                                color(tile.tier)
                            };
                            let key = self.texture(ui, hero, tile.name);
                            let painter = ui.painter();
                            if hero.is_empty() {
                                diamond(painter, r.center(), side * 0.5, BG, tint);
                            } else {
                                painter.rect_filled(r, 5., BG);
                            }
                            if let Some(tex) = self.textures.get(&key) {
                                painter.image(
                                    tex.id(),
                                    r.shrink(2.),
                                    Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                                    Color32::WHITE,
                                );
                            } else {
                                badge(ui, r.center(), tile.name, PAPER);
                            }
                            if !hero.is_empty() {
                                painter.rect_stroke(
                                    r,
                                    5.,
                                    Stroke::new(2_f32, tint),
                                    StrokeKind::Inside,
                                );
                            }
                            if tile.count > 1 {
                                let rect = Rect::from_min_size(
                                    r.right_bottom() - vec2(30., 18.),
                                    vec2(30., 18.),
                                );
                                painter.rect_filled(rect, 4., BG);
                                painter.text(
                                    rect.center(),
                                    Align2::CENTER_CENTER,
                                    format!("×{}", tile.count),
                                    face(14.),
                                    PAPER,
                                );
                            }
                            if !tile.tier.is_empty() {
                                hit.on_hover_text(format!("{} · {}", tile.name, tile.tier));
                            }
                            ui.add(
                                Label::new(RichText::new(tile.name).size(14.).color(PAPER)).wrap(),
                            );
                        });
                    }
                });
                ui.add_space(5.);
            }
        }
    }
}

fn columns(width: f32) -> usize {
    ((width / 86.) as usize).clamp(1, 5)
}

#[test]
fn grid_adapts_to_the_preview_pane() {
    assert_eq!(columns(590.), 5);
    assert_eq!(columns(350.), 4);
    assert_eq!(columns(65.), 1);
}
