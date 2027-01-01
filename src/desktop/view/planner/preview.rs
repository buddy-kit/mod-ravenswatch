use super::*;

struct Tile<'a> {
    name: &'a str,
    id: &'a str,
    tier: &'a str,
    count: u64,
}

impl App {
    pub(super) fn plan_preview(
        &mut self,
        ui: &mut Ui,
        p: &Plan,
        focus: &mut Option<usize>,
        input: &Input,
    ) {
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
                id: name,
                tier: p.tiers.get(name).map(String::as_str).unwrap_or(""),
                count: 1,
            })
            .collect::<Vec<_>>();
        let objects = g
            .items
            .iter()
            .map(|o| Tile {
                id: &o.id,
                name: items::name(&o.id),
                tier: items::catalog_item(&o.id).map_or("", |i| i.rarity.as_str()),
                count: o.count,
            })
            .collect::<Vec<_>>();
        let talent_cols = columns(ui.available_width());
        let item_cols = ((ui.available_width() / 98.) as usize)
            .clamp(1, 8)
            .min(objects.len().max(1));
        let mut rows = vec![];
        for (start, end, cols) in [
            (0, talents.len(), talent_cols),
            (talents.len(), talents.len() + objects.len(), item_cols),
        ] {
            rows.extend((start..end).step_by(cols).map(|i| i..end.min(i + cols)));
        }
        if !rows.is_empty() {
            if let Some(i) = focus {
                if input.step < 0 && rows.iter().any(|r| r.start == *i) {
                    *focus = None;
                } else {
                    editor::navigate(i, &rows, input);
                }
            } else if input.step > 0 {
                *focus = Some(0);
            }
            ui.label(small(if focus.is_some() {
                "Back to return to the list"
            } else {
                "Right to inspect talents and objects"
            }));
        } else {
            *focus = None;
        }
        let mortar = effects::mortar(&g.items);
        let mut index = 0;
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
                item_cols
            } else {
                talent_cols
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
                            if hero.is_empty() {
                                self.object_tile(ui, r, tile.name, tint, tile.count);
                                if mortar.is_some() && tile.tier == "Legendary" {
                                    effects::crossed(ui, r);
                                }
                            } else {
                                let key = self.texture(ui, hero, tile.name);
                                let painter = ui.painter();
                                painter.rect_filled(r, 5., BG);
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
                                painter.rect_stroke(
                                    r,
                                    5.,
                                    Stroke::new(2_f32, tint),
                                    StrokeKind::Inside,
                                );
                            }
                            let selected = *focus == Some(index);
                            index += 1;
                            if selected {
                                if input.step != 0 || input.row != 0 {
                                    hit.scroll_to_me(None);
                                }
                                if hero.is_empty() {
                                    for extra in [3., 4.] {
                                        diamond(
                                            ui.painter(),
                                            r.center(),
                                            side * 0.5 + extra,
                                            Color32::TRANSPARENT,
                                            GOLD,
                                        );
                                    }
                                } else {
                                    ui.painter().rect_stroke(
                                        r.expand(3.),
                                        4.,
                                        Stroke::new(2_f32, GOLD),
                                        StrokeKind::Outside,
                                    );
                                }
                            }
                            if ui.is_rect_visible(r)
                                && (hit.hovered()
                                    || selected && ui.input(|s| s.pointer.hover_pos().is_none()))
                            {
                                Tooltip::for_widget(&hit).show(|ui| {
                                    ui.set_max_width(320.);
                                    if hero.is_empty()
                                        && mortar.is_some()
                                        && tile.tier == "Legendary"
                                    {
                                        ui.colored_label(RED, "Destroyed by the Mortar · inactive");
                                    }
                                    super::super::build::planned_tooltip(
                                        ui, hero, tile.id, tile.tier, tile.count,
                                    )
                                });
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
        if let Some(summary) = mortar {
            ui.colored_label(GOLD, summary);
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
