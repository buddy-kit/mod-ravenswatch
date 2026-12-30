use super::super::plugin;
use super::*;

pub(in crate::desktop) struct Choice {
    source: Source,
    run: Arc<Run>,
    goals: Vec<String>,
    build: bool,
}

impl App {
    pub(super) fn share_button(&mut self, ui: &mut Ui, run: &Arc<Run>, input: &Input) {
        let device = self.controls.device;
        let key = self.texture(ui, "", device.sheet());
        let texture = self.textures.get(&key).map(|t| t.id());
        let (bar, hit) = ui.allocate_exact_size(vec2(96., 32.), Sense::click());
        let hit = hit
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text("Share a replay or build with a friend");
        let p = ui.painter();
        p.rect(
            bar,
            5.,
            if hit.hovered() { EDGE } else { INK },
            Stroke::new(1_f32, GOLD),
            StrokeKind::Inside,
        );
        commands::share_key(p, bar.left_center() + vec2(20., 0.), device, texture);
        p.text(
            bar.center() + vec2(14., 0.),
            Align2::CENTER_CENTER,
            "Share",
            face(18.),
            GOLD,
        );
        if hit.clicked() || input.action {
            self.share_choice = Some(Choice {
                source: self.src.clone(),
                run: run.clone(),
                goals: plugin::plan::preview(run.last()),
                build: false,
            });
        }
    }

    pub(super) fn share_menu(&mut self, ctx: &Context, input: &Input, active: bool) {
        let Some(choice) = &mut self.share_choice else {
            return;
        };
        if active && (input.row != 0 || input.step != 0) && !choice.goals.is_empty() {
            choice.build = !choice.build;
        }
        let mut accept = active && input.accept;
        let mut cancel = input.back;
        let run = &choice.run;
        let replay = format!(
            "{}   ·   {} events   ·   {}",
            run.result,
            run.marks.len(),
            clock(run.end())
        );
        let goals = if choice.goals.is_empty() {
            "No recorded talents or items".into()
        } else {
            choice.goals.join("   ·   ")
        };
        let response = Modal::new(Id::new("share-choice"))
            .frame(paper(ctx).inner_margin(18).corner_radius(10))
            .show(ctx, |ui| {
                let width = (ctx.content_rect().width() - 60.).clamp(280., 410.);
                ui.set_width(width);
                ui.spacing_mut().item_spacing.y = 9.;
                ui.horizontal(|ui| {
                    ui.label(title("Share", 26.).color(GOLD));
                    ui.separator();
                    ui.label(title(outcome(run), 22.));
                    ui.label(small(run.when.format("%d %b  %H:%M").to_string()));
                });
                for (build, label, detail) in [(false, "Replay", replay), (true, "Build", goals)] {
                    let enabled = !build || !choice.goals.is_empty();
                    let selected = build == choice.build;
                    let (rect, hit) = ui.allocate_exact_size(
                        vec2(width, 68.),
                        if enabled {
                            Sense::click() - Sense::focusable_noninteractive()
                        } else {
                            Sense::hover()
                        },
                    );
                    let p = ui.painter();
                    let edge = if selected { GOLD } else { EDGE };
                    let fill = if selected {
                        Color32::from_rgb(79, 54, 39)
                    } else if enabled && hit.hovered() {
                        EDGE
                    } else {
                        INK
                    };
                    p.rect(
                        rect,
                        7.,
                        fill,
                        Stroke::new(if selected { 2_f32 } else { 1_f32 }, edge),
                        StrokeKind::Inside,
                    );
                    if selected {
                        diamond(p, rect.left_center(), 6., GOLD, GOLD);
                    }
                    let text = if !enabled {
                        DUST
                    } else if selected {
                        GOLD
                    } else {
                        PAPER
                    };
                    p.text(
                        rect.left_top() + vec2(18., 9.),
                        Align2::LEFT_TOP,
                        label,
                        face(21.),
                        text,
                    );
                    let subtitle = p.layout(
                        detail,
                        FontId::proportional(14.),
                        if enabled { PAPER } else { DUST },
                        width - 36.,
                    );
                    p.with_clip_rect(rect.shrink(4.)).galley(
                        rect.left_top() + vec2(18., 36.),
                        subtitle,
                        PAPER,
                    );
                    if enabled && hit.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                        choice.build = build;
                        accept = true;
                    }
                }
                ui.label(small(if choice.build {
                    "Only the hero, talents and magical objects are shared."
                } else {
                    "Share the timeline and stats. Private bookmarks stay here."
                }));
                ui.horizontal(|ui| {
                    let w = (width - ui.spacing().item_spacing.x) / 2.;
                    let button = |s| {
                        Button::new(s).sense(Sense::click() - Sense::focusable_noninteractive())
                    };
                    cancel |= ui.add_sized([w, 38.], button("Cancel")).clicked();
                    accept |= ui
                        .add_sized([w, 38.], button("Choose friend").selected(true))
                        .clicked();
                });
            });
        if cancel || response.backdrop_response.clicked() {
            self.share_choice = None;
        } else if accept {
            let Choice {
                source, run, build, ..
            } = self.share_choice.take().unwrap();
            self.tell("Preparing to share…");
            self.share_task = Some(std::thread::spawn(move || {
                let result = if build {
                    plugin::plan::share_build(source, run)
                } else {
                    plugin::share_selected(source, run)
                };
                result.map_err(|e| e.to_string())
            }));
        }
    }
}
