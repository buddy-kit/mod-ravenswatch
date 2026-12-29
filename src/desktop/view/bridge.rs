use super::*;
use crate::bridge::preferences::{Output, Preferences, has_vulkan};

use crate::library::Archive;

fn limits(id: usize) -> &'static [u8] {
    if id == 2 {
        Archive::Runs
    } else {
        Archive::Saves
    }
    .limits()
}

fn limit(id: usize, value: u8, step: i32) -> u8 {
    let options = limits(id);
    let i = options.iter().position(|v| *v == value).unwrap_or_default();
    options[(i as i32 + step).rem_euclid(options.len() as i32) as usize]
}
fn change(draft: &mut Preferences, index: usize, step: i32) {
    match index {
        0 => draft.hide_overlay = !draft.hide_overlay,
        1 => draft.backup_saves = !draft.backup_saves,
        2 => draft.keep_runs = limit(index, draft.keep_runs, step),
        3 => draft.keep_saves = limit(index, draft.keep_saves, step),
        4 => {
            draft.screenshots = match (draft.screenshots, step > 0) {
                (None, true) | (Some(false), false) => Some(true),
                (Some(true), true) | (None, false) => Some(false),
                _ => None,
            }
        }
        6 => {
            draft.overlay.opacity =
                (i32::from(draft.overlay.opacity) + 5 * step).clamp(20, 100) as u8
        }
        7 => draft.overlay.scale = (i32::from(draft.overlay.scale) + 5 * step).clamp(70, 150) as u8,
        _ => (),
    }
}

fn renderer(current: Output, step: i32, vulkan: bool) -> Output {
    let list = &[
        Output::Automatic,
        Output::Transparent,
        Output::Gamescope,
        Output::Vulkan,
    ][..if vulkan { 4 } else { 3 }];
    let Some(i) = list.iter().position(|v| *v == current) else {
        return Output::Automatic;
    };
    list[(i as i32 + step).rem_euclid(list.len() as i32) as usize]
}

impl App {
    #[cfg(not(all(feature = "buddy-plugin-ui", target_os = "macos")))]
    pub(super) fn bridge_rows(&self) -> usize {
        if !self.src.configurable() {
            0
        } else if cfg!(target_os = "linux") {
            9
        } else {
            7
        }
    }
    pub(super) fn bridge_panel(&mut self, ui: &mut Ui, input: &Input, rows: usize) {
        if rows == 0 {
            ui.label(small(
                "Select a gaming device to configure its overlay and retention limits.",
            ));
            return;
        }
        let offset = usize::from(self.editor.remote.is_some());
        let device = self
            .editor
            .remote
            .as_ref()
            .and_then(|id| self.device_names.get(id))
            .unwrap_or(&self.local_device_name)
            .clone();
        ui.horizontal(|ui| {
            ui.label(title("Buddy Bridge", 28.));
            if self.editor.busy {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(
                        small(
                            if self.editor.saved.is_some_and(|s| s != self.editor.draft) {
                                "Saving…"
                            } else {
                                "Loading…"
                            },
                        )
                        .color(GOLD),
                    );
                });
            } else if self.editor.saved.is_some_and(|p| p != self.editor.draft) {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(small("Unsaved changes").color(GOLD));
                });
            }
        });
        let status = &self.editor.runtime;
        if !status.text.is_empty() {
            ui.label(small(&status.text).color(if status.active { PAPER } else { DUST }));
        }
        if let Some(warning) = self.editor.compatibility {
            ui.colored_label(GOLD, warning);
        }
        if let Some(error) = &self.editor.error {
            ui.colored_label(RED, error);
        }
        let editable = !self.editor.read_only && !self.editor.busy && self.editor.saved.is_some();
        let retry = !self.editor.busy
            && self.editor.saved.is_none()
            && (!self.editor.read_only || self.editor.remote.is_some());
        let order: &[usize] = match rows {
            8 => &[0, 4, 5, 6, 7, 8, 2, 3],
            6 => &[0, 6, 7, 8, 2, 3],
            4 => &[0, 1, 2, 3],
            3 => &[0, 2, 3],
            9 => &[0, 4, 5, 6, 7, 8, 1, 2, 3],
            7 => &[0, 6, 7, 8, 1, 2, 3],
            5 => &[0, 4, 1, 2, 3],
            _ => &[0, 1, 2, 3],
        };
        let vulkan = if self.editor.remote.is_some() {
            self.editor.vulkan
        } else {
            has_vulkan()
        };
        let revision = self
            .editor
            .saved
            .unwrap_or_default()
            .overlay
            .position_revision;
        let split = ui.available_width() >= 710.;
        let moving = input.row != 0 || input.step != 0;
        ui.add_space(6.);
        let left = if split {
            ui.available_width() * 0.575
        } else {
            ui.available_width()
        };

        let split_at = rows - if order.contains(&1) { 3 } else { 2 };
        let group = ui.horizontal_top(|ui| {
            let mut focus = None;
            let mut edit = |ui: &mut Ui| {
                for (name, range) in [
                    ("Overlay", 0..split_at),
                    ("Run history & saves", split_at..rows),
                ] {
                    if range.start > 0 {
                        ui.add_space(5.);
                    }
                    paper(ui.ctx()).show(ui, |ui| {
                        section(ui, name, None);
                        for i in range {
                            let id = order[i];
                            let selected = self.setting == i + offset;
                            let (response, mouse) = setting_row(
                                ui,
                                id,
                                self.editor.saved.map(|_| self.editor.draft),
                                selected,
                                editable,
                                revision,
                            );
                            if response.hovered() && !self.controls.device.pad() {
                                focus = Some(id);
                            }
                            if selected && moving {
                                response.scroll_to_me(None);
                            }
                            let step = if response.clicked() || response.dragged() {
                                self.setting = i + offset;
                                mouse
                            } else if !selected {
                                0
                            } else if editable
                                && input.accept
                                && self.controls.device.pad()
                                && id != 8
                            {
                                self.nav.choose(bridge_choice(
                                    id,
                                    self.setting,
                                    self.editor.remote.clone(),
                                    self.editor.draft,
                                    vulkan,
                                ));
                                0
                            } else if input.accept {
                                1
                            } else {
                                input.step
                            };
                            if editable && step != 0 {
                                let overlay = &mut self.editor.draft.overlay;
                                match id {
                                    5 => overlay.output = renderer(overlay.output, step, vulkan),
                                    8 => {
                                        overlay.position_revision =
                                            if overlay.position_revision == revision {
                                                revision.wrapping_add(1)
                                            } else {
                                                revision
                                            }
                                    }
                                    _ => change(&mut self.editor.draft, id, step),
                                }
                            }
                        }
                    });
                }
            };
            let height = ui
                .vertical(|ui| {
                    ui.set_width(left);
                    edit(ui);
                })
                .response
                .rect
                .height();
            let id =
                focus.unwrap_or(order[self.setting.saturating_sub(offset).min(order.len() - 1)]);
            if split {
                ui.add_space(6.);
                ui.vertical(|ui| {
                    self.preview(ui, id, height);
                });
            }
            id
        });
        if !split {
            paper(ui.ctx()).show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.label(small(HELP[group.inner].1).color(PAPER));
            });
        }
        if self.editor.read_only {
            if self.editor.saved.is_some() {
                ui.label(small(
                    "Read only · Check Buddy versions and pairing on both devices.",
                ));
            }
            return;
        }
        let dirty = editable && Some(self.editor.draft) != self.editor.saved;
        let pad = self.controls.device;
        let icon = if pad.pad() {
            let key = self.texture(ui, "", pad.sheet());
            self.textures.get(&key).map(|t| t.id())
        } else {
            None
        };
        let remote = self.editor.remote.is_some();
        let mut caption = if retry {
            "Retry".to_owned()
        } else if remote {
            format!("Apply to {device}")
        } else {
            "Apply".to_owned()
        };
        if icon.is_none() {
            caption = format!("{}  ·  {caption}", pad.labels()[2]);
        }
        let notice = if dirty && self.editor.runtime.active {
            "Restart Ravenswatch after applying."
        } else {
            ""
        };
        let caption_width = ui
            .painter()
            .layout_no_wrap(caption.clone(), face(17.), PAPER)
            .size()
            .x;
        let notice_width = ui
            .painter()
            .layout_no_wrap(notice.into(), FontId::proportional(12.), DUST)
            .size()
            .x;
        let width = (caption_width + if icon.is_some() { 62. } else { 26. })
            .max(130.)
            .min(ui.available_width());
        let stacked = !notice.is_empty() && width + notice_width + 36. > ui.available_width();
        if stacked {
            ui.label(small(notice));
        }
        let mut apply = false;
        ui.allocate_ui_with_layout(
            vec2(ui.available_width(), 37.),
            Layout::right_to_left(Align::Center),
            |ui| {
                let button = ui.add_enabled(
                    dirty || retry,
                    Button::new("")
                        .fill(if dirty { GOLD } else { PANEL })
                        .min_size(vec2(width, 37.))
                        .stroke(Stroke::new(1.5_f32, EDGE)),
                );
                let center = button.rect.center();
                let painter = ui.painter_at(button.rect);
                if let Some(t) = icon {
                    commands::draw_cell(
                        &painter,
                        t,
                        center - vec2(caption_width / 2. + 4., 0.),
                        2,
                        32.,
                    );
                }
                painter.text(
                    center + vec2(if icon.is_some() { 18. } else { 0. }, 0.),
                    Align2::CENTER_CENTER,
                    caption,
                    face(17.),
                    if dirty {
                        BG
                    } else if retry {
                        PAPER
                    } else {
                        DUST
                    },
                );
                apply = (dirty || retry) && (button.clicked() || input.action);
                if !stacked && !notice.is_empty() {
                    ui.label(small(notice));
                }
            },
        );
        if apply {
            #[cfg(all(feature = "buddy-plugin-ui", not(target_arch = "wasm32")))]
            if self.editor.remote.is_some() {
                self.fetch_settings(dirty);
                return;
            }
            self.request(Request::Bridge(dirty.then_some(self.editor.draft)));
        }
    }

    fn screenshot_example(&mut self, ui: &Ui, r: Rect) {
        let p = ui.painter_at(r.shrink(6.));
        let scene = r.shrink2(vec2(12., 10.));
        let scene = Rect::from_min_max(scene.min, scene.max - vec2(0., 14.));
        p.rect_filled(scene, 3., Color32::from_rgb(37, 49, 53));
        let side = (scene.height() * 0.43).min(48.);

        let card = |x: f32, y: f32| {
            pos2(
                scene.left() + x * scene.width(),
                scene.top() + y * scene.height(),
            )
        };
        for (x, y) in [(0.04, 0.12), (0.14, 0.8), (0.94, 0.19), (0.68, 0.92)] {
            p.circle_filled(card(x, y), side * 0.52, Color32::from_rgb(29, 40, 44));
        }
        let art = ["Grand Finale", "Stimulant Vibes"];
        for (i, (x, y)) in [(0.31, 0.54), (0.55, 0.54), (0.84, 0.30)]
            .into_iter()
            .enumerate()
        {
            let at = card(x, y);
            let scale = if i == 2 { 0.64 } else { 1. };
            let size = side * scale;
            let key = self.texture(ui, "Pied Piper", art[i % 2]);
            let frame = Rect::from_center_size(at, vec2(size * 1.35, size * 1.53));
            p.rect_filled(frame, 3., INK);
            p.rect_stroke(
                frame,
                3.,
                Stroke::new(1_f32, if i == 1 { DUST } else { GOLD }),
                StrokeKind::Inside,
            );
            if let Some(t) = self.textures.get(&key) {
                p.image(
                    t.id(),
                    Rect::from_center_size(at, Vec2::splat(size * 0.82)),
                    Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                    Color32::WHITE,
                );
            } else {
                diamond(
                    &p,
                    at,
                    size * 0.29,
                    if i == 1 { VIOLET } else { GOLD },
                    PAPER,
                );
            }
            p.hline(
                at.x - size * 0.36..=at.x + size * 0.36,
                at.y + size * 0.57,
                Stroke::new(1.5_f32, GOLD),
            );
        }
        let map = card(0.84, 0.79);
        p.circle_filled(map, side * 0.38, INK);
        p.circle_stroke(map, side * 0.38, Stroke::new(1_f32, DUST));
        diamond(&p, map, 3., MINT, PAPER);
        p.text(
            pos2(card(0.43, 0.).x, scene.top() + 3.),
            Align2::CENTER_TOP,
            "Choose a talent",
            face(13.),
            PAPER,
        );
    }
    fn overlay_example(&mut self, ui: &Ui, area: Rect) {
        const KEY: &str = "@settings/overlay";
        if !self.textures.contains_key(KEY)
            && let Ok(image) = crate::hud::Renderer::settings_example(&mut self.icons)
        {
            let pixels = ColorImage::from_rgba_unmultiplied(
                [image.width() as usize, image.height() as usize],
                image.as_raw(),
            );
            self.textures.insert(
                KEY.into(),
                ui.ctx().load_texture(KEY, pixels, TextureOptions::LINEAR),
            );
        }
        let p = ui.painter();
        if let Some(texture) = self.textures.get(KEY) {
            let fit = area.shrink(8.).size() / texture.size_vec2();
            let size = texture.size_vec2()
                * fit.x.min(fit.y)
                * (f32::from(self.editor.draft.overlay.scale) / 150.);
            p.image(
                texture.id(),
                Rect::from_center_size(area.center(), size),
                Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                Color32::from_white_alpha(
                    (self.editor.draft.overlay.opacity as f32 * 2.55).round() as u8,
                ),
            );
        } else {
            p.text(
                area.center(),
                Align2::CENTER_CENTER,
                "Pied Piper · Grand Finale",
                face(18.),
                PAPER,
            );
        }
    }

    fn library_example(&mut self, ui: &Ui, id: usize, r: Rect) {
        let (hero, detail) = match id {
            1 => ("Sun Wukong", "Chapter 2  ·  Level 6"),
            2 => ("Geppetto", "Victory  ·  52:07"),
            _ => ("The Snow Queen", "Chapter 3  ·  Level 9"),
        };
        let p = ui.painter_at(r);
        let key = self.texture(ui, hero, "@Portrait");
        let portrait = self.textures.get(&key);
        let side = if portrait.is_some() {
            (r.height() - 75.).clamp(34., 110.)
        } else {
            0.
        };
        let top = r.center().y - (side + 54.) / 2.;
        let x = r.center().x;
        if let Some(t) = portrait {
            p.image(
                t.id(),
                Rect::from_center_size(pos2(x, top + side / 2.), Vec2::splat(side)),
                Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                Color32::WHITE,
            );
        }
        p.text(
            pos2(x, top + side + 18.),
            Align2::CENTER_CENTER,
            hero,
            face(24.),
            PAPER,
        );
        p.text(
            pos2(x, top + side + 43.),
            Align2::CENTER_CENTER,
            detail,
            FontId::proportional(16.),
            if id == 2 { MINT } else { GOLD },
        );
    }

    fn preview(&mut self, ui: &mut Ui, id: usize, height: f32) {
        let (name, description) = HELP[id];
        let frame = paper(ui.ctx());
        let inner = height - frame.total_margin().sum().y;
        frame.show(ui, |ui| {
            let top = ui.cursor().top();
            section(ui, name, None);
            let width = ui.available_width();
            let body =
                ui.painter()
                    .layout(description.into(), FontId::proportional(15.), PAPER, width);
            let free = inner
                - (ui.cursor().top() - top)
                - body.size().y
                - ui.spacing().item_spacing.y
                - 10.;
            let (r, _) = ui.allocate_exact_size(vec2(width, free.max(120.)), Sense::hover());
            let p = ui.painter();
            p.rect_filled(r, 4., BG);
            match id {
                0 | 5..=8 => self.overlay_example(ui, r),
                4 => self.screenshot_example(ui, r),
                _ => self.library_example(ui, id, r),
            }
            if id == 4 {
                for corner in [
                    r.left_top(),
                    r.right_top(),
                    r.left_bottom(),
                    r.right_bottom(),
                ] {
                    let v = r.center() - corner;
                    let sign = vec2(v.x.signum(), v.y.signum());
                    let at = corner + sign * 7.;
                    for d in [vec2(sign.x, 0.), vec2(0., sign.y)] {
                        p.line_segment([at, at + d * 12.], Stroke::new(1.5_f32, GOLD));
                    }
                }
                p.text(
                    r.center_bottom() - vec2(0., 15.),
                    Align2::CENTER_CENTER,
                    "Screenshot with Buddy",
                    FontId::proportional(12.),
                    DUST,
                );
            }
            ui.add_space(10.);
            let (text, _) = ui.allocate_exact_size(body.size(), Sense::hover());
            ui.painter().galley(text.min, body, PAPER);
        });
    }
}
const HELP: [(&str, &str); 9] = [
    (
        "Show overlay",
        "Show live suggestions and combat stats above the minimap. Recording continues with the overlay off.",
    ),
    (
        "Back up on Save & Quit",
        "Keep a backup when you use Save & Quit after a solo chapter. Restoring replaces the whole profile, including ranks and unlocks.",
    ),
    (
        "Run history",
        "Choose how many runs to keep. New recordings remove older runs above the limit. Favorites on the gaming device are protected.",
    ),
    (
        "Saved games",
        "Limit automatic backups. Favorites on the gaming device, manual backups and recovery copies are protected.",
    ),
    (
        "Screenshot copies",
        "Save a copy only if Steam missed the overlay. Requires Steam PNG copies. Auto uses your configured folder. On falls back to ~/.screenshots.",
    ),
    (
        "Renderer",
        "Vulkan draws in the game and falls back to the native overlay. Automatic uses the native overlay.",
    ),
    ("Opacity", "Adjust the visibility of the overlay."),
    (
        "Scale",
        "Adjust the size of the overlay. Buddy keeps it within the screen.",
    ),
    (
        "Reset position",
        "Restore the original overlay position on the next launch. Select again to undo before applying.",
    ),
];
fn setting_row(
    ui: &mut Ui,
    id: usize,
    draft: Option<Preferences>,
    selected: bool,
    editable: bool,
    revision: u32,
) -> (Response, i32) {
    let on = |v| if v { "On" } else { "Off" };
    if draft.is_some() && matches!(id, 2 | 3) {
        let value = draft.map(|d| if id == 2 { d.keep_runs } else { d.keep_saves });
        return choices(ui, id, value, selected, editable);
    }
    if let Some(d) = draft
        && matches!(id, 6..=8)
    {
        let (r, response) = ui.allocate_exact_size(
            vec2(ui.available_width(), 36.),
            if id == 8 {
                Sense::click()
            } else {
                Sense::click_and_drag()
            },
        );
        let p = ui.painter();
        row_background(p, r, selected, response.hovered());
        p.text(
            r.left_center() + vec2(12., 0.),
            Align2::LEFT_CENTER,
            HELP[id].0,
            face(17.),
            if selected { GOLD } else { PAPER },
        );
        let right = r.right_center() - vec2(12., 0.);
        if id == 8 {
            let pending = d.overlay.position_revision != revision;
            p.text(
                right,
                Align2::RIGHT_CENTER,
                if pending { "Undo" } else { "Reset" },
                face(17.),
                GOLD,
            );
            let hit = editable
                && response.clicked()
                && response
                    .interact_pointer_pos()
                    .is_some_and(|p| p.x >= right.x - 65.);
            return (response, i32::from(hit));
        }
        let (value, min) = if id == 6 {
            (d.overlay.opacity, 20)
        } else {
            (d.overlay.scale, 70)
        };
        let end = right - vec2(50., 0.);
        let start = end - vec2((r.width() * 0.4 - 62.).clamp(44., 125.), 0.);
        let point = start.lerp(end, (value - min) as f32 / 80.);
        p.line_segment([start, end], Stroke::new(3_f32, DUST));
        p.line_segment([start, point], Stroke::new(3_f32, GOLD));
        diamond(p, point, 5., GOLD, GOLD);
        p.text(
            right,
            Align2::RIGHT_CENTER,
            format!("{value}%"),
            FontId::proportional(14.),
            PAPER,
        );
        let mut step = 0;
        if editable
            && (response.clicked() || response.dragged())
            && let Some(pos) = response.interact_pointer_pos()
            && ui
                .input(|i| i.pointer.press_origin())
                .is_some_and(|pos| pos.x >= start.x - 7. && pos.x <= end.x + 7.)
        {
            step = (((pos.x - start.x) / (end.x - start.x)).clamp(0., 1.) * 16.).round() as i32
                - i32::from(value - min) / 5;
        }
        return (response, step);
    }
    let value = draft.map_or_else(
        || "…".to_string(),
        |draft| match id {
            0 => on(!draft.hide_overlay).to_string(),
            1 => on(draft.backup_saves).to_string(),
            5 => format!("{:?}", draft.overlay.output),
            _ => draft.screenshots.map_or("Auto", on).to_string(),
        },
    );
    value_row(ui, HELP[id].0, value, selected, editable)
}

// Keep one focus stop even when every value is visible.
fn choices(
    ui: &mut Ui,
    id: usize,
    value: Option<u8>,
    selected: bool,
    editable: bool,
) -> (Response, i32) {
    let options = limits(id);
    let current = value.and_then(|v| options.iter().position(|&n| n == v));
    let legacy = value.filter(|_| current.is_none());
    let width = ui.available_width();
    let stacked = width < 360. || legacy.is_some();
    let height = if stacked {
        68.
    } else if compact(ui.ctx()) {
        38.
    } else {
        48.
    };
    let (r, response) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    let p = ui.painter();
    row_background(p, r, selected, response.hovered());
    let label = match legacy {
        Some(n) => format!(
            "{} · {}",
            HELP[id].0,
            if n == 0 {
                "Unlimited".into()
            } else {
                n.to_string()
            }
        ),
        None => HELP[id].0.to_owned(),
    };
    let at = if stacked {
        r.left_top() + vec2(12., 16.)
    } else {
        r.left_center() + vec2(12., 0.)
    };
    p.text(
        at,
        Align2::LEFT_CENTER,
        label,
        face(if width < 410. { 16. } else { 18. }),
        if selected { GOLD } else { PAPER },
    );
    let w = if stacked {
        width - 16.
    } else {
        (width - 134.).min(248.)
    };
    let strip = Rect::from_min_size(
        pos2(
            r.right() - 8. - w,
            if stacked {
                r.bottom() - 36.
            } else {
                r.center().y - 16.
            },
        ),
        vec2(w, 32.),
    );
    p.rect_filled(strip, 4., BG);
    let mut x = strip.left();
    let extra = if options.contains(&0) { 42. } else { 0. };
    let mut step = 0;
    for (i, &n) in options.iter().enumerate() {
        let cell_width = (w - extra) / options.len() as f32 + if n == 0 { extra } else { 0. };
        let cell = Rect::from_min_size(pos2(x, strip.top()), vec2(cell_width, strip.height()));
        x += cell_width;
        let active = Some(i) == current;
        let hover = editable && response.hover_pos().is_some_and(|p| cell.contains(p));
        if active || hover {
            p.rect_filled(cell.shrink(2.), 3., if active { EDGE } else { INK });
        }
        let text = if n == 0 {
            "Unlimited".into()
        } else {
            n.to_string()
        };
        p.text(
            cell.center(),
            Align2::CENTER_CENTER,
            text,
            FontId::proportional(14.),
            if active {
                GOLD
            } else if editable {
                PAPER
            } else {
                DUST
            },
        );
        if editable
            && response.clicked()
            && response
                .interact_pointer_pos()
                .is_some_and(|p| cell.contains(p))
        {
            step = i as i32 - current.unwrap_or(0) as i32;
            if current.is_none() && step == 0 {
                step = options.len() as i32;
            }
        }
    }
    (response, step)
}

fn row_background(p: &Painter, r: Rect, selected: bool, hovered: bool) {
    if selected {
        p.rect_filled(r, 4., Color32::from_rgb(70, 49, 35));
        p.rect_stroke(r, 4., Stroke::new(1_f32, GOLD), StrokeKind::Inside);
        diamond(p, r.left_center(), 4., GOLD, GOLD);
    } else if hovered {
        p.rect_filled(r, 4., INK);
    }
}

pub(super) fn value_row(
    ui: &mut Ui,
    label: &str,
    value: String,
    selected: bool,
    editable: bool,
) -> (Response, i32) {
    let (r, response) = ui.allocate_exact_size(
        vec2(
            ui.available_width(),
            if compact(ui.ctx()) { 38. } else { 48. },
        ),
        Sense::click(),
    );
    let p = ui.painter();
    row_background(p, r, selected, response.hovered());
    let color = if selected { GOLD } else { PAPER };
    let width = (r.width() * 0.42).clamp(120., 184.);
    let start = r.right() - width;
    let text = p.layout(
        label.into(),
        face(if r.width() < 326. { 15. } else { 18. }),
        color,
        (start - r.left() - 14.).max(40.),
    );
    p.galley(
        r.left_center() + vec2(12., -text.size().y / 2.),
        text,
        color,
    );
    let center = pos2(start + width / 2., r.center().y);
    p.text(
        center,
        Align2::CENTER_CENTER,
        value,
        FontId::proportional(15.),
        color,
    );
    if !editable {
        return (response, 0);
    }
    let mut step = 0;
    for direction in [-1, 1] {
        let sign = direction as f32;
        let at = center + vec2(sign * (width / 2. - 12.), 0.);
        let hit = Rect::from_center_size(at, vec2(24., 32.));
        if response.hover_pos().is_some_and(|pos| hit.contains(pos)) {
            p.rect_filled(hit, 4., GOLD.gamma_multiply(0.15));
        }
        if response.clicked()
            && response
                .interact_pointer_pos()
                .is_some_and(|pos| hit.contains(pos))
        {
            step = direction;
        }
        p.add(Shape::line(
            vec![at - vec2(sign * 5., 5.), at, at - vec2(sign * 5., -5.)],
            Stroke::new(1.7_f32, GOLD),
        ));
    }
    (response.on_hover_cursor(CursorIcon::PointingHand), step)
}

#[test]
fn controller_cycles_all_bridge_values_without_applying() {
    let mut p = Preferences::default();
    change(&mut p, 0, 1);
    change(&mut p, 1, 1);
    assert!(p.hide_overlay && !p.backup_saves);
    for n in [10, 50, 100, 0] {
        change(&mut p, 2, 1);
        assert_eq!(p.keep_runs, n);
    }
    change(&mut p, 3, -1);
    assert_eq!(p.keep_saves, 20);
    for v in [Some(true), Some(false), None] {
        change(&mut p, 4, 1);
        assert_eq!(p.screenshots, v);
    }
}

#[test]
fn overlay_controls_respect_device_and_bounds() {
    assert_eq!(renderer(Output::Gamescope, 1, false), Output::Automatic);
    assert_eq!(renderer(Output::Automatic, -1, true), Output::Vulkan);
    assert_eq!(renderer(Output::Vulkan, 1, false), Output::Automatic);
    let mut p = Preferences::default();
    change(&mut p, 6, -20);
    change(&mut p, 7, 20);
    assert_eq!((p.overlay.opacity, p.overlay.scale), (20, 150));
    assert_eq!(
        Preferences::decode(&serde_json::to_vec(&p).unwrap()).unwrap(),
        p
    );
}

fn bridge_choice(
    id: usize,
    setting: usize,
    remote: Option<String>,
    initial: Preferences,
    vulkan: bool,
) -> controller::Choice {
    let mut changes = vec![];
    let mut values = vec![];
    let mut add = |value: Preferences, label: String| {
        changes.push(value);
        values.push(label);
    };
    let mut draft = initial;
    match id {
        0 | 1 | 4 => {
            if id == 4 {
                draft.screenshots = None;
                add(draft, "Auto".into());
            }
            for enabled in [false, true] {
                match id {
                    0 => draft.hide_overlay = !enabled,
                    1 => draft.backup_saves = enabled,
                    _ => draft.screenshots = Some(enabled),
                }
                add(draft, if enabled { "On" } else { "Off" }.into());
            }
        }
        2 | 3 => {
            for &n in limits(id) {
                if id == 2 {
                    draft.keep_runs = n;
                } else {
                    draft.keep_saves = n;
                }
                add(
                    draft,
                    if n == 0 {
                        "Unlimited".into()
                    } else {
                        n.to_string()
                    },
                );
            }
        }
        5 => {
            for output in [
                Output::Automatic,
                Output::Transparent,
                Output::Gamescope,
                Output::Vulkan,
            ] {
                if output != Output::Vulkan || vulkan {
                    draft.overlay.output = output;
                    add(draft, format!("{output:?}"));
                }
            }
        }
        6 | 7 => {
            let start = if id == 6 { 20 } else { 70 };
            for n in (start..=start + 80).step_by(5) {
                if id == 6 {
                    draft.overlay.opacity = n;
                } else {
                    draft.overlay.scale = n;
                }
                add(draft, format!("{n}%"));
            }
        }
        _ => unreachable!(),
    }
    let current = changes
        .iter()
        .position(|v| *v == initial)
        .unwrap_or_else(|| {
            changes.push(initial);
            values.push("Keep existing value".into());
            changes.len() - 1
        });
    controller::Choice {
        values,
        changes,
        initial,
        current,
        label: HELP[id].0.into(),
        setting,
        section: Section::Game,
        remote,
    }
}

#[test]
fn controller_choice_keeps_legacy_limits_and_other_settings() {
    let initial = Preferences {
        keep_runs: 20,
        ..Default::default()
    };
    let c = bridge_choice(2, 7, None, initial, true);
    assert_eq!(c.changes[c.current], initial);
    assert_eq!(
        c.changes[0],
        Preferences {
            keep_runs: 10,
            ..initial
        }
    );
    for id in 0..8 {
        let c = bridge_choice(id, id, None, initial, false);
        assert_eq!(c.changes[c.current], initial);
        assert_eq!(c.values.len(), c.changes.len());
    }
}

#[test]
fn cancel_or_change_device_never_commits_a_controller_choice() {
    let dir = crate::library::tests::Temp::new();
    let ctx = Context::default();
    style(&ctx);
    let mut app = App::new(
        &ctx,
        false,
        Source {
            root: dir.0.clone(),
            local: false,
            all_devices: false,
            peer: None,
        },
        None,
        Default::default(),
        Default::default(),
    );
    app.controls.device = crate::desktop::input::Device::Xbox;
    app.section = Section::Game;
    let initial = Preferences::default();
    app.editor.saved = Some(initial);
    app.editor.draft = initial;
    for (cancel, switch) in [(true, false), (false, true), (false, false)] {
        app.editor.remote = None;
        app.nav.choose(bridge_choice(2, 0, None, initial, true));
        let _ = ctx.run(RawInput::default(), |ctx| {
            if ctx.current_pass_index() == 0 {
                app.controller_panel(
                    ctx,
                    &Input {
                        row: -1,
                        ..Default::default()
                    },
                );
            }
        });
        assert_eq!(app.editor.draft, initial);
        if switch {
            app.editor.remote = Some("other".into());
        }
        let mut input = Input {
            back: cancel,
            accept: !cancel,
            ..Default::default()
        };
        app.route_controller(&ctx, &mut input, false);
        if app.nav.open() {
            let _ = ctx.run(RawInput::default(), |ctx| {
                if app.nav.open() {
                    app.controller_panel(ctx, &input);
                }
            });
        }
        assert!(!app.nav.open());
        assert_eq!(
            app.editor.draft.keep_runs,
            if cancel || switch { 0 } else { 100 }
        );
        assert_eq!(app.editor.saved, Some(initial));
    }
}
