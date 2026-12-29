use super::build::number;
use super::*;
use review::analysis::{Point, Route, chapters};

pub(super) fn show(ui: &mut Ui, run: &Run, index: usize, scroll: f32) {
    let frames = &run.frames[..=index];
    let chapter = frames[index].trend().chapter;
    let route = Route::through(frames, chapter);
    ScrollArea::vertical()
        .id_salt(("analysis", &run.id, run.offset))
        .show(ui, |ui| {
            content(ui, run, index, scroll, frames, chapter, &route);
        });
}
fn content(
    ui: &mut Ui,
    run: &Run,
    index: usize,
    scroll: f32,
    frames: &[review::Frame],
    chapter: Option<u64>,
    route: &Route,
) {
    if scroll != 0. {
        ui.scroll_with_delta(vec2(0., scroll));
    }
    let has_route = !route.tracks[0].is_empty();
    if has_route && ui.available_width() >= 715. {
        ui.columns(2, |cols| {
            map(&mut cols[0], route, chapter);
            charts(&mut cols[1], frames);
        });
    } else {
        if has_route {
            map(ui, route, chapter);
        }
        charts(ui, frames);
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

fn charts(ui: &mut Ui, frames: &[review::Frame]) {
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
            ui.horizontal(|ui| {
                ui.label(title(name, 17.).color(color));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let current = frames
                        .last()
                        .filter(|f| !f.gap)
                        .and_then(|f| f.trend().values[i]);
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
                    if compact(ui.ctx()) { 40. } else { 58. },
                ),
                Sense::hover(),
            );
            let p = ui.painter();
            p.rect_filled(rect, 3., BG);
            let area = rect.shrink(5.);
            let end = frames.last().unwrap().ms.max(1);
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
                let pt = pos2(
                    area.left() + area.width() * f.ms as f32 / end as f32,
                    area.bottom() - area.height() * v as f32 / max.max(1) as f32,
                );
                if line
                    .last()
                    .is_none_or(|last: &Pos2| last.distance(pt) >= 0.7)
                {
                    line.push(pt);
                }
            }
            if let Some(&pt) = line.last() {
                p.circle_filled(pt, 3., color);
            }
            flush(&mut line);
        }
        if !any {
            ui.label(small("No stats recorded yet."));
        }
    });
}

fn map(ui: &mut Ui, route: &Route, chapter: Option<u64>) {
    paper(ui.ctx()).show(ui, |ui| {
        section(
            ui,
            &format!(
                "Recorded route · {}",
                chapter_label(chapter.unwrap_or_default())
            ),
            None,
        );
        let h = if compact(ui.ctx()) { 180. } else { 236. };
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
                if line.len() == 1 {
                    p.circle_filled(project(line[0]), 1.8, color);
                } else {
                    p.add(Shape::line(
                        line.iter().copied().map(project).collect(),
                        Stroke::new(1.7_f32, color.gamma_multiply(0.82)),
                    ));
                }
            }
        }
        let mut labels: Vec<_> = route.landmarks.values().copied().collect();
        labels.sort_unstable();
        labels.dedup();
        for (&pt, label) in &route.landmarks {
            let at = project(pt);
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
        for (track, color) in route.tracks.iter().zip(colors) {
            if let Some(&last) = track.last().and_then(|l| l.last()) {
                p.circle(project(last), 4.5, color, Stroke::new(1.5_f32, BG));
            }
        }
        ui.horizontal_wrapped(|ui| {
            for (i, track) in route.tracks.iter().enumerate() {
                if !track.is_empty() {
                    ui.label(
                        RichText::new(if i == 0 {
                            "You".into()
                        } else {
                            format!("Ally {i}")
                        })
                        .color(colors[i]),
                    );
                }
            }
            ui.label(small("Last recorded positions"));
        });
        if !labels.is_empty() {
            ui.label(small("Landmarks shown so far"));
            ui.horizontal_wrapped(|ui| {
                for (i, label) in labels.iter().enumerate() {
                    ui.label(small(format!("{}  {label}", i + 1)).color(GOLD));
                }
            });
        }
    });
}
