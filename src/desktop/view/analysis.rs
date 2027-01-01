#[cfg(all(feature = "buddy-plugin-ui", not(target_arch = "wasm32")))]
mod target;
use super::build::number;
use super::*;
use review::analysis::{Point, Route, Stop, chapters, rolling_dps};

type Art<'a> = dyn FnMut(&Ui, &str) -> Option<TextureId> + 'a;

pub(super) fn show(ui: &mut Ui, run: &Run, index: usize, cursor: u64, scroll: f32, _source: &crate::desktop::source::Source, art: &mut Art) {
    let frames = &run.frames[..=index];
    let chapter = frames[index].trend().chapter;
    let mut route = Route::through(frames, chapter);
    route.focus();
    let suggestion = route.opportunity().and_then(|stop| match stop.name {
        "Healing Fountain" => Some((stop, "Low HP".to_owned())),
        "Dream Crystal" => Some((stop, "No shards".to_owned())),
        #[cfg(all(feature = "buddy-plugin-ui", not(target_arch = "wasm32")))]
        "Mirror Room" => {
            let frame = frames[index].expanded();
            target::suggest(ui, _source, &route, stop, frame.party.first()?)
        }
        _ => None,
    });
    ScrollArea::vertical()
        .id_salt(("analysis", &run.id, run.offset))
        .show(ui, |ui| {
            content(ui, run, index, cursor, scroll, &route, suggestion.as_ref(), art);
        });
}
fn content(
    ui: &mut Ui,
    run: &Run,
    index: usize,
    cursor: u64,
    scroll: f32,
    route: &Route,
    suggestion: Option<&(Stop, String)>,
    art: &mut Art,
) {
    if scroll != 0. {
        ui.scroll_with_delta(vec2(0., scroll));
    }
    let frames = &run.frames[..=index];
    let chapter = frames[index].trend().chapter;
    if frames[index].expanded().party.first().is_some_and(crate::coach::limited) {
        ui.colored_label(GOLD, "Partial recording · Game resources changed. Advice and automatic backups were paused.");
    }
    let has_route = !route.tracks[0].is_empty();
    if !has_route {
        ui.label(small(if review::analysis::has_map(&run.frames) {
            "No route here. Move the timeline to a recorded part of the map."
        } else {
            "No player positions were recorded for this run."
        }));
    }
    if has_route && ui.available_width() >= 715. {
        ui.columns(2, |cols| {
            map(&mut cols[0], route, chapter, cursor, suggestion, art);
            charts(&mut cols[1], &run.frames, index, cursor);
        });
    } else {
        if has_route {
            map(ui, route, chapter, cursor, suggestion, art);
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
    let key = ui.id().with("combat-summary");
    type Cached = (usize, std::sync::Weak<[Row]>, Vec<review::analysis::Ally>);
    let allies = ui.data_mut(|d| {
        if let Some((at, rows, totals)) = d.get_temp::<Cached>(key)
            && at == index
            && rows
                .upgrade()
                .is_some_and(|r| Arc::ptr_eq(&r, &frames[index].party))
        {
            return totals;
        }
        let totals = review::analysis::allies(frames);
        d.insert_temp(
            key,
            (index, Arc::downgrade(&frames[index].party), totals.clone()),
        );
        totals
    });
    if !allies.is_empty() {
        paper(ui.ctx()).show(ui, |ui| {
            section(ui, "Co-op combat", None);
            ui.label(small(
                "Current party · Recorded gains since each continuous observation began",
            ));
            for a in allies {
                ui.horizontal_wrapped(|ui| {
                    ui.label(title(format!("{} · {}", a.slot, a.hero), 17.).color(ICE));
                    ui.label(small(format!("From {}", clock(a.since))));
                    ui.label(format!(
                        "Low HP  {}",
                        a.low.map_or_else(|| "—".into(), |hp| hp.to_string())
                    ));
                    ui.label(format!(
                        "Damage  {}",
                        a.gain
                            .map_or_else(|| "—".into(), |d| format!("+{}", number(d as f64)))
                    ));
                });
            }
        });
    }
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

// Keep zero on the baseline and small hits distinct without clipping boss bursts.
fn dps_height(value: u32) -> f32 {
    (value as f32 / 25.).ln_1p()
}

fn charts(ui: &mut Ui, frames: &[review::Frame], index: usize, cursor: u64) {
    paper(ui.ctx()).show(ui, |ui| {
        section(ui, "Your progress", None);
        let mut any = false;
        let dps = rolling_dps(frames);
        for (i, (name, color)) in [("Health", MINT), ("Shards", GOLD), ("DPS · 5s · log", ICE)]
            .into_iter()
            .enumerate()
        {
            let value = |n: usize| {
                if i == 2 {
                    dps[n]
                } else if frames[n].gap {
                    None
                } else {
                    frames[n].trend().values[i]
                }
            };
            let Some(max) = (0..frames.len()).filter_map(value).max() else {
                continue;
            };
            any = true;
            let current = value(index);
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
                    if compact(ui.ctx()) { 83. } else { 109. },
                ),
                Sense::hover(),
            );
            let p = ui.painter();
            p.rect_filled(rect, 3., BG);
            let mut area = rect.shrink(6.);
            area.max.y -= 16.;
            let duration = frames.last().unwrap().ms;
            let end = duration.max(1);
            let x = |ms: u64| area.left() + area.width() * (ms.min(end) as f32 / end as f32);
            let height = |v: u32| if i == 2 { dps_height(v) } else { v as f32 };
            let span = height(max.max(1));
            let y = |v| area.bottom() - area.height() * (height(v) / span);
            let tick = |at, align, time, tint| {
                p.text(
                    pos2(at, area.bottom() + 5.),
                    align,
                    clock(time),
                    FontId::proportional(11.),
                    tint,
                );
            };
            let cursor_x = x(cursor);
            let half = area.width().clamp(0., 54.) / 2.;
            let tag = cursor_x.max(area.left() + half).min(area.right() - half);
            if tag - area.left() > 75. {
                tick(area.left(), Align2::LEFT_TOP, 0, DUST);
            }
            if area.right() - tag > 75. {
                tick(area.right(), Align2::RIGHT_TOP, duration, DUST);
            }
            tick(tag, Align2::CENTER_TOP, cursor.min(duration), PAPER);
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
            for (n, f) in frames.iter().enumerate() {
                let t = f.trend();
                if previous != t.chapter {
                    flush(&mut line);
                    previous = t.chapter;
                }
                let Some(v) = value(n) else {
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

// The map axes are the diagonals of the X/Z plane. Each chapter texture
// has different margins. The centers and scales are approximate, in UVs.
fn minimap(chapter: Option<u64>) -> Option<(&'static str, Pos2, f32)> {
    match chapter? {
        0 => Some(("Chapter 1", pos2(0.507, 0.489), 1. / 910.)),
        1 => Some(("Chapter 2", pos2(0.498, 0.486), 1. / 863.)),
        2 => Some(("Chapter 3", pos2(0.505, 0.473), 1. / 920.)),
        _ => None,
    }
}

fn diagonal([x, z]: Point) -> Pos2 {
    pos2((x - z) as f32, (x + z) as f32)
}

fn projection(
    ui: &Ui,
    rect: Rect,
    route: &Route,
    chapter: Option<u64>,
    art: &mut Art,
) -> impl Fn(Point) -> Pos2 + use<> {
    let area = rect.shrink(13.);
    let mut bounds = Rect::NOTHING;
    for &v in route
        .tracks
        .iter()
        .flatten()
        .flatten()
        .map(|s| &s.point)
        .chain(route.landmarks.keys())
    {
        bounds.extend_with(diagonal(v));
    }
    let p = ui.painter_at(rect);
    let uv = Rect::from_min_max(Pos2::ZERO, pos2(1., 1.));
    // Instanced rooms use remote coordinates outside the chapter artwork.
    let (origin, scale) = if let Some((name, center, k)) = minimap(chapter)
        && [bounds.min, bounds.max]
            .into_iter()
            .all(|v| uv.contains(center + v.to_vec2() * k))
        && let Some(id) = art(ui, name)
    {
        // Preserve chapter calibration while leaving space for pins at the edges.
        let extent =
            [bounds.min, bounds.max].map(|v| (center + v.to_vec2() * k - uv.center()).abs());
        let edge = extent[0].max(extent[1]).max(vec2(0.43, 0.43));
        let side = (rect.width().min(rect.height()) * 1.10)
            .min(area.width() / (2. * edge.x))
            .min(area.height() / (2. * edge.y));
        let image = Rect::from_center_size(rect.center(), Vec2::splat(side));
        p.image(id, image, uv, Color32::from_white_alpha(160));
        (image.min + center.to_vec2() * side, k * side)
    } else {
        let scale =
            (area.width() / bounds.width().max(1.)).min(area.height() / bounds.height().max(1.));
        (area.center() - bounds.center().to_vec2() * scale, scale)
    };
    move |point| origin + diagonal(point).to_vec2() * scale
}

fn landmark_pin(p: &Painter, at: Pos2, id: Option<TextureId>, n: usize) {
    if let Some(id) = id {
        p.circle_filled(at, 10., Color32::from_black_alpha(165));
        p.image(
            id,
            Rect::from_center_size(at, Vec2::splat(24.)),
            Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
            Color32::WHITE,
        );
    } else {
        p.circle(at, 8., INK, Stroke::new(1_f32, GOLD));
        p.text(
            at,
            Align2::CENTER_CENTER,
            n.to_string(),
            FontId::proportional(11.),
            GOLD,
        );
    }
}

fn map(ui: &mut Ui, route: &Route, chapter: Option<u64>, cursor: u64, suggestion: Option<&(Stop, String)>, art: &mut Art) {
    paper(ui.ctx()).show(ui, |ui| {
        section(
            ui,
            &format!(
                "Recorded route · {}",
                chapter_label(chapter.unwrap_or_default())
            ),
            None,
        );
        let h = if compact(ui.ctx()) { 272. } else { 342. };
        let (rect, response) =
            ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::hover());
        let p = ui.painter_at(rect);
        p.rect_filled(rect, 4., BG);
        let project = projection(ui, rect, route, chapter, art);
        let colors = [MINT, ICE, VIOLET, RED, GOLD];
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
        let pins: Vec<_> = labels
            .iter()
            .map(|label| {
                let name = match *label {
                    "Gold Room" | "Combat Room" | "Cursed Room" => "Thieves’ Room",
                    name => name,
                };
                art(ui, name)
            })
            .collect();
        let mut placed: Vec<_> = route
            .latest
            .iter()
            .flatten()
            .copied()
            .chain(route.downs.iter().map(|(_, step)| step.point))
            .map(&project)
            .collect();
        for (&pt, label) in &route.landmarks {
            let origin = project(pt);
            let mut at = origin;
            for radius in [0., 21., 27., 34., 42.] {
                if let Some(place) = (0..12)
                    .map(|i| origin + Vec2::angled(i as f32 * std::f32::consts::TAU / 12.) * radius)
                    .find(|pt| {
                        rect.shrink(11.).contains(*pt)
                            && placed.iter().all(|other| pt.distance(*other) >= 20.)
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
            landmark_pin(&p, at, pins[n - 1], n);
            if suggestion.is_some_and(|(stop, _)| stop.point == pt) {
                p.circle_stroke(at, 12., Stroke::new(2_f32, MINT));
            }
            let sighting = route.sightings.get(&pt);
            if sighting.is_some_and(|s|s.hidden.is_some() || s.stale) {
                p.circle_filled(at, 10., Color32::from_black_alpha(155));
            }
            if response
                .hover_pos()
                .is_some_and(|mouse| mouse.distance(at) < 11.)
            {
                let detail = sighting.map_or_else(|| label.to_string(), |s| {
                    let hidden = s.hidden.map_or_else(String::new, |t| format!(" · Hidden {}", clock(t)));
                    let nearby = s.nearby.map_or_else(String::new, |t| format!(" · Within 5 map units {}", clock(t)));
                    let state = match (s.stale, s.activation) {
                        (true, _) => " · State unknown after gap",
                        (_, Some(true)) => " · Last seen active",
                        (_, Some(false)) => " · Last seen inactive",
                        _ => "",
                    };
                    format!("{label} · Seen {}{nearby}{hidden}{state}", clock(s.first))
                });
                response.clone().on_hover_text(detail);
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
                    ui.label(RichText::new(format!("{} · {:.0} units",player(i),route.distance(i))).color(colors[i]));
                }
            }
            ui.label(small("Recent movement · 3 min"));
            for &(slot, step) in &route.downs {
                ui.label(
                    small(format!("× {} · Downed · {}", clock(step.ms), player(slot))).color(RED),
                );
            }
        });
        if !labels.is_empty() {
            if let Some((Stop { name, distance, .. }, reason)) = suggestion {
                ui.label(small(format!("{reason} · Check {name} · {distance:.0} units straight line · Availability unknown")).color(MINT));
            } else if let Some((name, distance, first)) = route.nearest() {
                ui.label(small(format!("Nearest pin · {name} · {distance:.0} units straight line · Seen {}", clock(first))).color(GOLD));
            }
            let hidden = route.sightings.values().filter(|s|s.hidden.is_some()).count();
            let near = route.sightings.values().filter(|s| s.nearby.is_some()).count();
            let stale = route.sightings.values().filter(|s| s.stale).count();
            ui.label(small(format!("{} seen · {near} approached · {hidden} hidden · {stale} uncertain after gaps · Completion unverified",route.landmarks.len())));
            ui.horizontal_wrapped(|ui| {
                for (i, label) in labels.iter().enumerate() {
                    let first = route.landmarks.iter().filter(|(_, name)| *name == label)
                        .filter_map(|(pt, _)| route.sightings.get(pt).map(|s| s.first)).min();
                    let galley = ui.painter().layout_no_wrap(
                        first.map_or_else(|| (*label).to_owned(), |t| format!("{} · {label}", clock(t))),
                        FontId::proportional(12.),
                        GOLD,
                    );
                    let (item, _) =
                        ui.allocate_exact_size(vec2(25. + galley.size().x, 23.), Sense::hover());
                    landmark_pin(
                        ui.painter(),
                        item.left_center() + vec2(11., 0.),
                        pins[i],
                        i + 1,
                    );
                    ui.painter().galley(
                        item.left_center() + vec2(24., -galley.size().y * 0.5),
                        galley,
                        GOLD,
                    );
                }
            });
        }
    });
}

#[test]
fn dps_scale_preserves_zero_and_makes_ordinary_fights_visible_beside_a_burst() {
    let fraction = |v| dps_height(v) / dps_height(4548);
    assert_eq!(fraction(0), 0.);
    assert!(fraction(1) > 0. && fraction(1) < fraction(25));
    assert!((0.29..0.31).contains(&fraction(94)));
    assert!(fraction(94) < fraction(1000) && fraction(1000) < 1.);
    assert_eq!(fraction(4548), 1.);
    assert!(dps_height(u32::MAX).is_finite());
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
            "dealt_attack":i*30,"damage":i*30,"hero_name":"Beowulf","combat_run":1,"marker_generation":1,"marker_hero_xyz":[i,0,i]});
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
                    CentralPanel::default().show(ctx, |ui| {
                        show(ui, &run, index, run.frames[index].ms, 0., &Source {root: tmp.0.clone(), local:false, all_devices:false, peer:None}, &mut |_, _| None)
                    });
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
            assert!(has(&clock(run.frames[index].ms)));
            assert!(has(&clock(run.end())));
            let cursors = frame.shapes.iter().filter(|s| matches!(&s.shape,
                Shape::LineSegment {points,stroke} if stroke.color==PAPER && points[0].x==points[1].x && (points[1].y-points[0].y).abs()>50.
            )).count();
            assert_eq!(cursors, 3);
            assert!(has("DPS · 5s · log") && has("Peak 30"));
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

#[test]
fn chapter_projection_keeps_a_fixed_scale_and_skips_interiors() {
    use review::analysis::Step;
    let ctx = Context::default();
    let _ = ctx.run(RawInput::default(), |ctx| {
        CentralPanel::default().show(ctx, |ui| {
            let rect = Rect::from_min_size(Pos2::ZERO, vec2(320., 320.));
            for chapter in 0..3 {
                let mut route = Route::default();
                route.tracks[0].push(vec![Step {
                    point: [0, 0],
                    ms: 0,
                }]);
                let mut requested = Vec::new();
                let mut art = |_: &Ui, name: &str| {
                    requested.push(name.to_owned());
                    Some(TextureId::User(42))
                };
                let start = projection(ui, rect, &route, Some(chapter), &mut art);
                route.tracks[0][0].push(Step {
                    point: [100, 100],
                    ms: 1000,
                });
                let later = projection(ui, rect, &route, Some(chapter), &mut art);
                assert_eq!(start([0, 0]), later([0, 0]));
                assert!(later([100, 100]).y > later([0, 0]).y);
                assert!(later([100, -100]).x > later([0, 0]).x);
                route.tracks[0][0] = vec![Step {
                    point: [-370, 510],
                    ms: 2000,
                }];
                let inside = projection(ui, rect, &route, Some(chapter), &mut art);
                assert_eq!(inside([-370, 510]), rect.center());
                assert_eq!(requested, vec![chapter_label(chapter); 2]);
            }
        });
    });
}
