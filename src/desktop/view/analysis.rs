use super::build::number;
use super::*;
use review::analysis::{Point, Route, chapters};

pub(super) fn show(ui: &mut Ui, run: &Run, index: usize, cursor: u64, scroll: f32) {
    let frames = &run.frames[..=index];
    let chapter = frames[index].trend().chapter;
    let mut route = Route::through(frames, chapter);
    route.focus();
    ScrollArea::vertical()
        .id_salt(("analysis", &run.id, run.offset))
        .show(ui, |ui| {
            content(ui, run, index, cursor, scroll, &route);
        });
}
fn content(ui: &mut Ui, run: &Run, index: usize, cursor: u64, scroll: f32, route: &Route) {
    if scroll != 0. {
        ui.scroll_with_delta(vec2(0., scroll));
    }
    let frames = &run.frames[..=index];
    let chapter = frames[index].trend().chapter;
    let has_route = !route.tracks[0].is_empty();
    if has_route && ui.available_width() >= 715. {
        ui.columns(2, |cols| {
            map(&mut cols[0], route, chapter, cursor);
            charts(&mut cols[1], &run.frames, index, cursor);
        });
    } else {
        if has_route {
            map(ui, route, chapter, cursor);
        }
        charts(ui, &run.frames, index, cursor);
    }
    paper(ui.ctx()).show(ui, |ui| {
        section(ui, "Chapter comparison", None);
        ui.label(small(
            "Your hero · Recorded changes through this point. Gaps and counter resets excluded.",
        ));
        Grid::new("chapter totals")
            .min_col_width((ui.available_width() / 4. - 12.).max(42.))
            .show(ui, |ui| {
                for label in ["Chapter", "Low HP", "Net shards", "Damage gain"] {
                    ui.label(small(label));
                }
                ui.end_row();
                for ch in chapters(frames) {
                    ui.label(title(chapter_label(ch.id), 16.));
                    let dash = || "—".to_string();
                    ui.label(
                        RichText::new(ch.hp_low.map_or_else(dash, |v| v.to_string())).color(MINT),
                    );
                    ui.label(
                        RichText::new(ch.shards.map_or_else(dash, |v| format!("{v:+}")))
                            .color(GOLD),
                    );
                    ui.label(
                        RichText::new(ch.damage.map_or_else(dash, |v| number(v as f64))).color(ICE),
                    );
                    ui.end_row();
                }
            });
    });
    let changes: Vec<_> = run
        .marks
        .iter()
        .filter(|m| {
            matches!(m.kind, Kind::Talent | Kind::Item)
                && m.sample.map_or(m.ms <= frames[index].ms, |s| s <= index)
        })
        .collect();
    if !changes.is_empty() {
        paper(ui.ctx()).show(ui, |ui| {
            section(ui, "Build changes", Some(changes.len()));
            for m in changes.iter().rev() {
                ui.horizontal_wrapped(|ui| {
                    ui.label(small(clock(m.ms)));
                    ui.label(RichText::new(&m.label).color(pin(m.kind)));
                });
            }
        });
    }
}

fn charts(ui: &mut Ui, frames: &[review::Frame], index: usize, cursor: u64) {
    paper(ui.ctx()).show(ui, |ui| {
        section(ui, "Your progress", None);
        let mut any = false;
        for (i, (name, color)) in [("Health", MINT), ("Shards", GOLD), ("Damage", ICE)]
            .into_iter()
            .enumerate()
        {
            let Some(max) = frames
                .iter()
                .filter(|f| !f.gap)
                .filter_map(|f| f.trend().values[i])
                .max()
            else {
                continue;
            };
            any = true;
            let current = (!frames[index].gap)
                .then(|| frames[index].trend().values[i])
                .flatten();
            ui.horizontal(|ui| {
                ui.label(title(name, 17.).color(color));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(title(
                        current.map_or_else(|| "—".into(), |v| number(v as f64)),
                        18.,
                    ));
                    ui.label(small(format!("Peak {}", number(max as f64))));
                });
            });
            let (rect, _) = ui.allocate_exact_size(
                vec2(
                    ui.available_width(),
                    if compact(ui.ctx()) { 69. } else { 88. },
                ),
                Sense::hover(),
            );
            let p = ui.painter();
            p.rect_filled(rect, 3., BG);
            let area = rect.shrink(5.);
            let end = frames.last().unwrap().ms.max(1);
            let x = |ms: u64| area.left() + area.width() * (ms.min(end) as f32 / end as f32);
            let y = |v: u32| area.bottom() - area.height() * v as f32 / max.max(1) as f32;
            let mut line = vec![];
            let mut previous = None;
            let flush = |line: &mut Vec<Pos2>| {
                if line.len() > 1 {
                    p.add(Shape::line(
                        std::mem::take(line),
                        Stroke::new(1.6_f32, color),
                    ));
                } else if let Some(pt) = line.pop() {
                    p.circle_filled(pt, 1.8, color);
                }
            };
            for f in frames {
                let t = f.trend();
                if previous != t.chapter {
                    flush(&mut line);
                    previous = t.chapter;
                }
                let Some(v) = t.values[i].filter(|_| !f.gap) else {
                    flush(&mut line);
                    continue;
                };
                let pt = pos2(x(f.ms), y(v));
                if line
                    .last()
                    .is_none_or(|last: &Pos2| last.distance(pt) >= 0.7)
                {
                    line.push(pt);
                }
            }
            flush(&mut line);
            p.vline(x(cursor), area.y_range(), Stroke::new(1.2_f32, PAPER));
            // Equal-time events share the line but can have different values.
            if let Some(value) = current {
                p.circle(
                    pos2(x(cursor), y(value)),
                    3.5,
                    color,
                    Stroke::new(1.2_f32, BG),
                );
            }
        }
        if !any {
            ui.label(small("No stats recorded yet."));
        }
    });
}

fn trail_stroke(color: Color32, age: u64) -> Stroke {
    let recent = 1. - age.min(180_000) as f32 / 180_000.;
    Stroke::new(1.3 + recent, color.gamma_multiply(0.28 + recent * 0.72))
}

fn map(ui: &mut Ui, route: &Route, chapter: Option<u64>, cursor: u64) {
    paper(ui.ctx()).show(ui, |ui| {
        section(
            ui,
            &format!(
                "Recorded route · {}",
                chapter_label(chapter.unwrap_or_default())
            ),
            None,
        );
        let h = if compact(ui.ctx()) { 234. } else { 288. };
        let (rect, response) =
            ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::hover());
        let p = ui.painter_at(rect);
        p.rect_filled(rect, 4., BG);
        let area = rect.shrink(15.);
        let xy = |[x, z]: Point| pos2(x as f32, -(z as f32));
        let mut bounds = Rect::NOTHING;
        for &v in route
            .tracks
            .iter()
            .flatten()
            .flatten()
            .map(|s| &s.point)
            .chain(route.landmarks.keys())
        {
            bounds.extend_with(xy(v));
        }
        let scale =
            (area.width() / bounds.width().max(1.)).min(area.height() / bounds.height().max(1.));
        let project = |v: Point| area.center() + (xy(v) - bounds.center()) * scale;
        let colors = [MINT, ICE, VIOLET, RED];
        for (track, color) in route.tracks.iter().zip(colors) {
            for line in track {
                // Group adjacent segments by age to avoid a draw call per sample.
                let band = |ms| cursor.saturating_sub(ms).min(180_000) / 10_000;
                if line.len() == 1 {
                    let step = line[0];
                    let stroke = trail_stroke(color, cursor.saturating_sub(step.ms));
                    p.circle_filled(project(step.point), stroke.width, stroke.color);
                }
                let mut start = 0;
                for group in line[1..].chunk_by(|a, b| band(a.ms) == band(b.ms)) {
                    let stroke = trail_stroke(color, band(group[0].ms) * 10_000);
                    let end = start + group.len();
                    p.add(Shape::line(
                        line[start..=end].iter().map(|s| project(s.point)).collect(),
                        stroke,
                    ));
                    start = end;
                }
            }
        }
        let player = |i| {
            if i == 0 {
                "You".to_string()
            } else {
                format!("Ally {i}")
            }
        };
        let mut labels: Vec<_> = route.landmarks.values().copied().collect();
        labels.sort_unstable();
        labels.dedup();
        let mut placed: Vec<_> = route
            .latest
            .iter()
            .flatten()
            .copied()
            .chain(route.downs.iter().map(|(_, step)| step.point))
            .map(project)
            .collect();
        for (&pt, label) in &route.landmarks {
            let origin = project(pt);
            let mut at = origin;
            for radius in [0., 14., 19., 26., 34.] {
                if let Some(place) = (0..12)
                    .map(|i| origin + Vec2::angled(i as f32 * std::f32::consts::TAU / 12.) * radius)
                    .find(|pt| {
                        rect.shrink(9.).contains(*pt)
                            && placed.iter().all(|other| pt.distance(*other) >= 17.)
                    })
                {
                    at = place;
                    break;
                }
            }
            if origin != at {
                p.line_segment([origin, at], Stroke::new(1_f32, GOLD));
                p.circle_filled(origin, 2., GOLD);
            }
            placed.push(at);
            let n = labels.binary_search(label).unwrap() + 1;
            p.circle(at, 8., INK, Stroke::new(1_f32, GOLD));
            p.text(
                at,
                Align2::CENTER_CENTER,
                n.to_string(),
                FontId::proportional(11.),
                GOLD,
            );
            if response
                .hover_pos()
                .is_some_and(|mouse| mouse.distance(at) < 9.)
            {
                response.clone().on_hover_text(*label);
            }
        }
        for (latest, color) in route.latest.iter().zip(colors) {
            if let Some(last) = *latest {
                p.circle(project(last), 4.5, color, Stroke::new(1.5_f32, BG));
            }
        }
        for &(slot, step) in &route.downs {
            let at = project(step.point);
            p.circle(at, 6., INK, Stroke::new(1_f32, colors[slot]));
            for dy in [-3., 3.] {
                let v = vec2(3., dy);
                p.line_segment([at - v, at + v], Stroke::new(2_f32, RED));
            }
            if response
                .hover_pos()
                .is_some_and(|mouse| mouse.distance(at) < 7.)
            {
                response.clone().on_hover_text(format!(
                    "{} · {} · Downed",
                    clock(step.ms),
                    player(slot)
                ));
            }
        }
        ui.horizontal_wrapped(|ui| {
            for (i, track) in route.tracks.iter().enumerate() {
                if !track.is_empty() {
                    ui.label(RichText::new(player(i)).color(colors[i]));
                }
            }
            ui.label(small("Recent movement · 3 min"));
            for &(slot, step) in &route.downs {
                ui.label(
                    small(format!("× {} · {} downed", clock(step.ms), player(slot))).color(RED),
                );
            }
        });
        if !labels.is_empty() {
            ui.label(small("Landmarks shown so far"));
            ui.horizontal_wrapped(|ui| {
                for (i, label) in labels.iter().enumerate() {
                    ui.add(Label::new(small(format!("{}  {label}", i + 1)).color(GOLD)).extend());
                }
            });
        }
    });
}

#[test]
fn recent_trails_fade_into_context() {
    let stroke = |age| trail_stroke(MINT, age);
    assert!(stroke(0).color.a() > stroke(90_000).color.a());
    assert!(stroke(90_000).color.a() > stroke(180_000).color.a());
    assert_eq!(stroke(180_000), stroke(300_000));
    assert_ne!(stroke(300_000).color.a(), 0);
}

#[test]
#[cfg(not(target_arch = "wasm32"))]
fn playback_uses_only_visible_evidence_and_fits_narrow_panels() {
    use serde_json::json;
    let tmp = crate::library::tests::Temp::new();
    let mut body = String::new();
    for i in 0..130 {
        let mut row = json!({"level":2,"chapter":0,"hp":100+i,"shards":100-i/2,
            "hero_name":"Beowulf","combat_run":1,"marker_generation":1,"marker_hero_xyz":[i,0,i]});
        if i == 80 {
            row["marker_probe"] = json!({"id":4,"change":"display_on","sample":{"kind":"chest",
                "asset":"Rare_Chest","xyz":[1,2,3],"display":true,"big":true,"small":true}});
        }
        body.push_str(&format!(
            "{}\n",
            json!({"version":1,"elapsed_ms":i*1000,"snapshot":{"status":"fresh","data":row}})
        ));
    }
    std::fs::write(tmp.recordings().join("test.jsonl"), body).unwrap();
    let run = review::Index::default().scan(&tmp.0).unwrap().remove(0);
    assert_eq!(run.frames[79].trend().values[0], Some(179));
    let ctx = Context::default();
    style(&ctx);
    for width in [420., 680., 760., 1100.] {
        for index in [79, 80] {
            let frame = ctx.run(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(width, 1700.))),
                    ..Default::default()
                },
                |ctx| {
                    CentralPanel::default()
                        .show(ctx, |ui| show(ui, &run, index, run.frames[index].ms, 0.));
                },
            );
            let has = |label: &str| {
                frame
                    .shapes
                    .iter()
                    .any(|s| matches!(&s.shape,Shape::Text(t) if t.galley.text().contains(label)))
            };
            assert_eq!(has("Chest"), index == 80);
            assert!(has("Peak 229"));
            assert!(has(if index == 79 { "179" } else { "180" }));
            assert!(has("Recorded route") && has("Your progress") && has("Chapter comparison"));
            for s in &frame.shapes {
                if let Shape::Rect(r) = &s.shape
                    && r.fill == PANEL
                {
                    assert!(
                        r.rect.right() <= width,
                        "card extends past {width} at {:?}",
                        r.rect
                    );
                }
            }
        }
    }
}
