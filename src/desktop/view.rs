#[cfg(all(feature = "buddy-plugin-ui", not(target_arch = "wasm32")))]
pub(super) use network::friends::Friends as NetworkFriends;
#[cfg(all(feature = "buddy-plugin-ui", not(target_arch = "wasm32")))]
mod network;
#[cfg(all(feature = "buddy-plugin-ui", not(target_arch = "wasm32")))]
pub(super) use network::Network;
pub(super) mod notes;
pub(super) mod diagnostic;
mod bridge;
#[cfg(all(feature = "buddy-plugin-ui", not(target_arch = "wasm32")))]
mod remote;
mod analysis;
#[cfg(all(feature="buddy-plugin-ui",not(target_arch="wasm32")))]
pub(super) mod planner;
mod build;
mod roster;
mod challenges;
mod commands;
#[cfg(all(feature="buddy-plugin-ui",not(target_arch="wasm32")))]
pub(super) mod sharing;
mod header;
#[cfg(all(feature = "buddy-plugin-ui", not(target_arch = "wasm32")))]
mod picker;
pub(super) use header::Help;
mod settings;
pub(super) use settings::Section;
mod stats;
use super::{
    App, Request, Tab,
    input::Input,
    review::{self, Kind, Run, clock, hero, num, text},
};
#[cfg(any(test, all(feature = "buddy-plugin-ui", not(target_arch = "wasm32"))))]
use super::source::Source;
#[cfg(all(feature = "buddy-plugin-ui", not(target_arch = "wasm32")))]
use super::source::ALL_DEVICES;
use crate::{coach::Row, combat, items};
use eframe::egui::{Frame, *};
use serde_json::Value;
use std::sync::Arc;
use web_time::Instant;

const SECTION_SIZE: f32 = 20.;
const BG: Color32 = Color32::from_rgb(19, 19, 25);
const INK: Color32 = Color32::from_rgb(29, 28, 34);
const PANEL: Color32 = Color32::from_rgb(37, 34, 37);
const EDGE: Color32 = Color32::from_rgb(82, 68, 55);
const GOLD: Color32 = Color32::from_rgb(234, 187, 110);
const PAPER: Color32 = Color32::from_rgb(248, 231, 198);
const DUST: Color32 = Color32::from_rgb(182, 170, 155);
const MINT: Color32 = Color32::from_rgb(117, 205, 177);
const RED: Color32 = Color32::from_rgb(239, 131, 109);
const ICE: Color32 = Color32::from_rgb(126, 199, 232);
const VIOLET: Color32 = Color32::from_rgb(200, 158, 228);

fn chapter_label(chapter: u64) -> String {
    if chapter == 3 {
        "Epilogue".into()
    } else {
        format!("Chapter {}", chapter.saturating_add(1))
    }
}

fn face(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("Chronicle".into()))
}
fn title(s: impl Into<String>, size: f32) -> RichText {
    RichText::new(s).font(face(size)).color(PAPER)
}
fn small(s: impl Into<String>) -> RichText {
    RichText::new(s).size(12.).color(DUST)
}
fn input_box(ui: &mut Ui, value: &mut String, hint: &str, reserve: f32) -> Response {
    ui.add_sized(
        [ui.available_width() - reserve, 26.],
        TextEdit::singleline(value)
            .hint_text(hint)
            .vertical_align(Align::Center)
            .margin(Margin::symmetric(7, 2)),
    )
}

fn compact(ctx: &Context) -> bool {
    ctx.content_rect().height() < 840.
}

fn paper(ctx: &Context) -> Frame {
    Frame::new()
        .fill(PANEL)
        .inner_margin(Margin::symmetric(14, if compact(ctx) { 8 } else { 14 }))
        .stroke(Stroke::new(1_f32, EDGE))
        .corner_radius(3)
}
fn color(tier: &str) -> Color32 {
    match tier {
        "Rare" => ICE,
        "Epic" => VIOLET,
        "Legendary" | "Ultimate" => GOLD,
        "Cursed" => RED,
        _ => PAPER,
    }
}
fn pin(k: Kind) -> Color32 {
    match k {
        Kind::Chapter | Kind::Result => GOLD,
        Kind::Level | Kind::Boss => PAPER,
        Kind::Item => MINT,
        Kind::Choice => VIOLET,
        Kind::Loss => RED,
        Kind::Gap => DUST,
        Kind::Talent => ICE,
        Kind::Bookmark => Color32::from_rgb(255,154,200),
    }
}
fn diamond(p: &Painter, c: Pos2, r: f32, fill: Color32, border: Color32) {
    p.add(Shape::convex_polygon(
        vec![
            c - vec2(0., r),
            c + vec2(r, 0.),
            c + vec2(0., r),
            c - vec2(r, 0.),
        ],
        fill,
        Stroke::new(1_f32, border),
    ));
}
fn crest(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(48., 42.), Sense::hover());
    #[cfg(all(feature="buddy-plugin-ui",not(target_arch="wasm32")))]
    if buddy_plugin_api::window_mode(ui.ctx()) == Some(true)
        && ui.interact(rect,ui.id().with("choose_game"),Sense::click()).on_hover_text("Switch game").clicked(){
        buddy_plugin_api::open_games(ui.ctx());
    }
    let p = ui.painter();
    let c = rect.center();
    for sign in [-1., 1.] {
        for i in 0..3 {
            let d = i as f32 * 5.;
            p.add(Shape::convex_polygon(
                vec![
                    c + vec2(sign * 4., d),
                    c + vec2(sign * (23. - d * 0.55), d - 14.),
                    c + vec2(sign * (17. - d * 0.55), d - 5.),
                ],
                GOLD,
                Stroke::NONE,
            ));
        }
    }
    diamond(p, c, 11., BG, GOLD);
    diamond(p, c, 5., GOLD, GOLD);
}
fn section(ui: &mut Ui, name: &str, count: Option<usize>) {
    section_with_note(ui, name, count.map(|n| n.to_string()).as_deref());
}
fn section_with_note(ui: &mut Ui, name: &str, note: Option<&str>) {
    ui.horizontal(|ui| {
        ui.label(title(name, SECTION_SIZE).color(GOLD));
        if let Some(note) = note {
            ui.label(small(note));
        }
        let (r, _) =
            ui.allocate_exact_size(vec2(ui.available_width().max(0.), 10.), Sense::hover());
        if r.width() > 10. {
            ui.painter()
                .hline(r.x_range(), r.center().y, Stroke::new(1_f32, EDGE));
            diamond(
                ui.painter(),
                r.right_center() - vec2(4., 0.),
                3.,
                EDGE,
                GOLD,
            );
        }
    });
    ui.add_space(5.);
}
pub fn style(ctx: &Context) {
    let mut fonts = FontDefinitions::default();
    add_fonts(&mut fonts);
    ctx.set_fonts(fonts);
    theme(ctx);
}

pub(crate) fn add_fonts(fonts: &mut FontDefinitions) {
    fonts.font_data.insert(
        "Germania".into(),
        Arc::new(FontData::from_static(include_bytes!(
            "../../data/germania-one/GermaniaOne-Regular.ttf"
        ))),
    );
    let mut family = vec!["Germania".into()];
    family.extend(fonts.families[&FontFamily::Proportional].clone());
    fonts
        .families
        .insert(FontFamily::Name("Chronicle".into()), family);
}

pub(crate) fn theme(ctx: &Context) {
    ctx.style_mut(review_theme);
}
fn review_theme(style: &mut Style) {
    let mut v = Visuals::dark();
    v.panel_fill = BG;
    v.window_fill = INK;
    v.override_text_color = Some(PAPER);
    v.selection.bg_fill = EDGE;
    v.selection.stroke = Stroke::new(1_f32, GOLD);
    v.extreme_bg_color = BG;
    v.widgets.inactive.weak_bg_fill = PANEL;
    v.widgets.hovered.weak_bg_fill = EDGE;
    v.widgets.active.weak_bg_fill = EDGE;
    v.widgets.hovered.bg_stroke = Stroke::new(1_f32, GOLD);
    style.visuals = v;
    style.spacing.item_spacing = vec2(9., 7.);
    style.spacing.button_padding = vec2(11., 6.);
    style.animation_time = 0.1;
}

fn recovery_badge(p: &Painter, c: Pos2, tint: Color32) {
    diamond(p, c, 19., BG, tint);
    let arc = (0..=32)
        .map(|step| c + Vec2::angled((-135.0 + 285.0 * step as f32 / 32.0).to_radians()) * 8.)
        .collect();
    p.add(Shape::line(arc, Stroke::new(2_f32, tint)));
    p.add(Shape::convex_polygon(
        vec![c + vec2(-9., -2.), c + vec2(-8., -10.), c + vec2(-1., -3.)],
        tint,
        Stroke::NONE,
    ));
}

fn badge(ui: &Ui, c: Pos2, name: &str, tint: Color32) {
    let p = ui.painter();
    diamond(p, c, 19., BG, tint);
    let initials: String = name
        .split_whitespace()
        .filter(|s| *s != "The")
        .take(2)
        .filter_map(|s| s.chars().next())
        .collect();
    p.text(c, Align2::CENTER_CENTER, initials, face(15.), tint);
}
fn result_color(s: &str) -> Color32 {
    match s {
        "Victory" | "Saved" => MINT,
        "Defeat" => RED,
        "Recovery" => VIOLET,
        _ => DUST,
    }
}
fn outcome(r: &Run) -> &str {
    if r.result == "Recovery" && !r.last().contains_key("hero_name") {
        "Previous profile"
    } else {
        hero(r.last())
    }
}

// Buddy owns the social UI, including legacy embedded frame-only requests.
fn host_owns_social(ctx: &Context) -> bool {
    #[cfg(all(feature = "buddy-plugin-ui", not(target_arch = "wasm32")))]
    {
        return ctx.data(|d| d.get_temp::<bool>(Id::new("rw.host.social")))
            .unwrap_or(false)
            || (buddy_plugin_api::window_mode(ctx).is_some() && std::env::var_os("BUDDY_PERSONAL_GROUP").is_some());
    }
    #[cfg(not(all(feature = "buddy-plugin-ui", not(target_arch = "wasm32"))))]
    { let _ = ctx; false }
}

const PAGES: &[(Tab,&str)] = &[
    (Tab::Runs, "Run History"),
    #[cfg(all(feature="buddy-plugin-ui",not(target_arch="wasm32")))]
    (Tab::Builds,"Builds"),
    (Tab::Saves, "Saved Games"),
    (Tab::Options,"Settings"),
];
impl App {
    pub(super) fn planning(&self)->bool {
        #[cfg(all(feature="buddy-plugin-ui",not(target_arch="wasm32")))]
        if self.tab==Tab::Builds { return true; }
        false
    }
    fn tab(&mut self, tab: Tab) {
        if self.tab != tab {
            if tab == Tab::Options {
                self.previous_page = self.tab;
                self.select_settings(Section::Game);
                #[cfg(all(feature = "buddy-plugin-ui", not(target_arch = "wasm32")))]
                { self.network.reset_page(); }
            } else if self.tab != Tab::Options || self.previous_page != tab {
                self.selected = None;
                self.search.clear();
                self.starred = false;
            }
            #[cfg(all(feature="buddy-plugin-ui",not(target_arch="wasm32")))]
            if tab==Tab::Builds {self.planner.enter();}
            self.tab = tab;
            #[cfg(all(feature = "buddy-plugin-ui", target_os = "macos"))]
            if tab == Tab::Options { self.editor.checked = None; }
            if tab == Tab::Options && self.src.configurable() && !self.editor.busy
                && !self.editor.saved.is_some_and(|p| p != self.editor.draft) {
                self.editor = Default::default();
                self.request(Request::Bridge(None));
            }
        }
    }
    fn favorite(&mut self, run: &Run) {
        let star = !run.favorite(&self.settings);
        if !star {
            for id in &run.parts {
                self.settings.favorites.remove(id);
            }
        } else {
            self.settings.favorites.insert(run.id.clone());
        }
        self.request(Request::Favorite(run.parts.clone(), star));
    }
    fn list(&mut self, ctx: &Context, input: &Input) -> Option<Arc<Run>> {
        let mut pick = None;
        let w = if compact(ctx) {
            232.
        } else {
            (ctx.content_rect().width() * 0.209).clamp(232., 284.)
        };
        SidePanel::left("library")
            .resizable(false)
            .exact_width(w)
            .frame(Frame::new().fill(INK).inner_margin(11))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let hint = if self.src.all_devices {
                        "Hero, device or date"
                    } else {
                        "Search heroes or dates"
                    };
                    let r = input_box(ui, &mut self.search, hint, 42.);
                    if input.back {
                        r.surrender_focus();
                    }
                    if ui
                        .selectable_label(self.starred, RichText::new("★").color(GOLD))
                        .on_hover_text("Favorites only")
                        .clicked()
                    {
                        self.starred = !self.starred;
                    }
                });
                let term = self.search.to_lowercase();
                let list: Vec<_> = self
                    .records
                    .iter()
                    .filter(|r| {
                        r.save.is_some() == (self.tab == Tab::Saves)
                            && (!self.starred || r.favorite(&self.settings))
                            && (term.is_empty()
                                || (self.src.all_devices
                                    && r.devices_named(
                                        &self.local_device_name,
                                        &self.device_names,
                                    )
                                    .to_lowercase()
                                    .contains(&term))
                                || format!(
                                    "{} {} {}",
                                    outcome(r),
                                    r.result,
                                    r.when.format("%Y-%m-%d")
                                )
                                .to_lowercase()
                                .contains(&term))
                    })
                    .cloned()
                    .collect();
                ui.label(small(format!("{}  /  NEWEST FIRST", list.len())));
                if list.is_empty() {
                    return;
                }
                let current = list
                    .iter()
                    .position(|r| self.matches(r))
                    .unwrap_or_default();
                let index = current
                    .saturating_add_signed(input.row as isize)
                    .min(list.len() - 1);
                if !self.matches(&list[index]) {
                    self.select(&list[index]);
                }
                if self.tab == Tab::Runs && (input.action || input.row != 0) {
                    self.challenge_focus = Some(Instant::now() + std::time::Duration::from_secs(4));
                } else if input.back
                    || input.step != 0
                    || input.accept
                    || input.inspect != [0, 0]
                    || self.controls.device == super::input::Device::Mouse
                {
                    self.challenge_focus = None;
                }
                pick = Some(list[index].clone());
                ScrollArea::vertical()
                    .id_salt(("entries", self.tab == Tab::Runs))
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        for r in &list {
                            let chosen = self.matches(r);
                            let (rect, response) = ui.allocate_exact_size(
                                vec2(ui.available_width(), 76.),
                                Sense::click(),
                            );
                            if chosen && self.scroll {
                                response.scroll_to_me(Some(Align::Center));
                                self.scroll = false;
                            }
                            if !ui.is_rect_visible(rect) {
                                continue;
                            }
                            let star = r.favorite(&self.settings);
                            let p = ui.painter();
                            let bg = if chosen {
                                Color32::from_rgb(63, 49, 39)
                            } else if response.hovered() {
                                PANEL
                            } else {
                                INK
                            };
                            p.rect_filled(rect, 3., bg);
                            if chosen {
                                p.rect_stroke(
                                    rect,
                                    3.,
                                    Stroke::new(1_f32, EDGE),
                                    StrokeKind::Inside,
                                );
                                p.vline(rect.left() + 1., rect.y_range(), Stroke::new(3_f32, GOLD));
                            }
                            let center = rect.left_center() + vec2(27., 0.);
                            let key = self.texture(ui, outcome(r), "@Portrait");
                            if r.result == "Recovery" && !r.last().contains_key("hero_name") {
                                recovery_badge(p, center, if chosen { GOLD } else { VIOLET });
                            } else if let Some(texture) = self.textures.get(&key) {
                                roster::portrait(p, texture.id(), center, 44.);
                            } else {
                                badge(
                                    ui,
                                    rect.left_center() + vec2(27., 0.),
                                    outcome(r),
                                    if chosen { GOLD } else { DUST },
                                );
                            }
                            if let Some(size) = r.coop_size() {
                                let key = self.texture(ui, "@Party", &size.to_string());
                                let pos = rect.left_bottom() + vec2(27., -12.);
                                if let Some(texture) = self.textures.get(&key) {
                                    p.image(texture.id(), Rect::from_center_size(pos, Vec2::splat(18.5)),
                                        Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)), Color32::WHITE);
                                } else {
                                    p.text(pos, Align2::CENTER_CENTER, format!("{size}P"),
                                        FontId::proportional(12.), GOLD);
                                }
                            }
                            if star {
                                p.text(
                                    rect.right_top() + vec2(-5., 8.),
                                    Align2::RIGHT_TOP,
                                    "★",
                                    FontId::proportional(14.),
                                    GOLD,
                                );
                            }
                            let label = if r.save.is_none() {
                                format!("{}   ·   {}", r.result, clock(r.end()))
                            } else if r.result == "Recovery"
                                && let Some(ch) = num(r.last(), "chapter")
                            {
                                if ch == 3 {
                                    "Previous profile · Epilogue".into()
                                } else {
                                    format!("Previous profile · Ch. {}", ch.saturating_add(1))
                                }
                            } else if let Some(ch) = num(r.last(), "chapter") {
                                format!(
                                    "{}   ·   Level {}",
                                    chapter_label(ch),
                                    num(r.last(), "level").unwrap_or(1)
                                )
                            } else {
                                "Recovery".to_string()
                            };
                            challenges::row_text(p, rect, r, star, chosen, label);
                            if r.save.is_none() {
                                self.run_badges(ui, &response, &r.challenges, chosen);
                            }
                            if response.clicked() {
                                self.select(r);
                                pick = Some(r.clone());
                            }
                        }
                    });
            });
        pick
    }
    fn timeline(&mut self, ui: &mut Ui, r: &Run, input: &Input) -> bool {
        let bookmark = self.cursor_event.and_then(|i| r.marks.get(i))
            .filter(|m| m.ms == self.cursor && !self.report_only)
            .and_then(|m| m.note.clone());
        let open_note = input.accept && bookmark.is_some();
        if open_note { self.note = bookmark.clone(); }
        let mut jump = input.accept && !open_note;
        let end = r.end().max(1);
        if input.accept && !open_note {
            self.follow = true;
        }
        if self.follow {
            self.cursor_event = None;
            self.cursor = r.end();
        }
        self.cursor = self.cursor.min(r.end());
        if input.step != 0 {
            (self.cursor, self.cursor_event) = r.step_event(self.cursor, self.cursor_event, input.step > 0);
            self.follow = false;
        }
        ui.horizontal(|ui| {
            ui.label(title(clock(self.cursor), 22.).color(GOLD));
            let reason = match r.timing {
                review::Timing::Game => "Based on game clock samples.",
                review::Timing::Estimated => {
                    "Estimated from recorded pauses and chapter transitions."
                }
                review::Timing::Recorded => "Game time unavailable. Includes idle time.",
            };
            ui.label(small(format!("/  {}", clock(r.end()))))
                .on_hover_text(format!("{reason} Recording length {}", clock(r.wall_ms)));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let action = |ui: &mut Ui, label, active| {
                    ui.add_sized([78., 28.], Button::new(label).selected(active))
                };
                if !self.report_only {
                    let mark = action(ui, if bookmark.is_some() { "Edit mark" } else { "Mark" }, false).on_hover_text("Bookmark this moment · M");
                    if mark.clicked() || input.bookmark {
                        self.mark(r);
                    }
                }
                let toggle = action(ui, "Analysis", self.analysis)
                    .on_hover_text("Review the recorded route and stats · I");
                if input.back {
                    self.analysis = false;
                } else if toggle.clicked() || input.analysis {
                    self.analysis = !self.analysis;
                }
                if ui.available_width() > 130. {
                    ui.label(small(format!("{} events", r.marks.len())));
                }
            });
        });
        let (rect, resp) = ui.allocate_exact_size(
            vec2(
                ui.available_width(),
                if compact(ui.ctx()) { 40. } else { 51. },
            ),
            Sense::click_and_drag(),
        );
        let bar = rect.shrink2(vec2(7., 0.));
        let x = |ms| bar.left() + bar.width() * (ms as f32 / end as f32);
        let y = bar.center().y + 6.;
        let p = ui.painter();
        p.hline(bar.x_range(), y, Stroke::new(3_f32, EDGE));
        p.hline(bar.left()..=x(self.cursor), y, Stroke::new(3_f32, GOLD));
        for w in r.frames.windows(2).filter(|w| w[0].gap) {
            p.hline(
                x(w[0].ms)..=x(w[1].ms),
                y,
                Stroke::new(5_f32, Color32::from_gray(75)),
            );
        }
        let mut label_end = f32::NEG_INFINITY;
        let mut chapter_hover = None;
        for m in &r.marks {
            let pos = pos2(x(m.ms), y);
            if matches!(
                m.kind,
                Kind::Level | Kind::Boss | Kind::Chapter | Kind::Result | Kind::Loss | Kind::Bookmark
            ) {
                diamond(p, pos, 5., pin(m.kind), BG);
            } else {
                p.circle_filled(pos, 3., pin(m.kind));
            }
            if m.kind == Kind::Chapter && pos.x > label_end + 8. {
                let galley = p.layout_no_wrap(m.label.clone(), face(14.), GOLD);
                let label = Rect::from_min_size(pos2(pos.x, bar.top()), galley.size());
                if label.right() > bar.right() {
                    continue;
                }
                p.galley(label.min, galley, GOLD);
                if resp
                    .hover_pos()
                    .is_some_and(|pt| label.expand(2.).contains(pt))
                {
                    chapter_hover = Some(m);
                }
                label_end = label.right();
            }
        }
        if let Some(pos) = resp.interact_pointer_pos().or_else(|| resp.hover_pos()) {
            let ms =
                (((pos.x - bar.left()) / bar.width()).clamp(0., 1.) * end as f32).round() as u64;
            let nearby = chapter_hover.or_else(|| {
                r.marks
                    .iter()
                    .min_by_key(|m| m.ms.abs_diff(ms))
                    .filter(|m| (x(m.ms) - pos.x).abs() < 6.)
            });
            let latest = pos.distance(pos2(bar.right(), y)) <= 10.;
            if resp.clicked() && latest {
                jump = true;
                self.follow = true;
                self.cursor_event = None;
                self.cursor = r.end();
            } else if resp.clicked() || resp.dragged() {
                self.cursor_event = nearby.filter(|_| resp.clicked())
                    .and_then(|m| r.marks.iter().position(|mark| std::ptr::eq(mark, m)));
                self.cursor = if resp.clicked() {
                    nearby.map_or(ms, |m| m.ms)
                } else {
                    ms
                };
                self.follow = false;
            }
            if latest {
                resp.on_hover_cursor(CursorIcon::PointingHand)
                    .on_hover_text("Jump to latest event");
            } else {
                resp.on_hover_text_at_pointer(
                    nearby.map_or_else(|| clock(ms), |m| format!("{}   {}", clock(m.ms), m.label)),
                );
            }
        }
        p.circle(
            pos2(bar.right(), y),
            6.,
            if self.follow { GOLD } else { INK },
            Stroke::new(2_f32, GOLD),
        );
        p.vline(x(self.cursor), bar.y_range(), Stroke::new(1.5_f32, PAPER));
        diamond(p, pos2(x(self.cursor), y), 7., GOLD, PAPER);
        jump
    }
}

impl App {
    fn texture(&mut self, ui: &Ui, hero: &str, name: &str) -> String {
        let key = format!("{hero}/{name}");
        if !self.textures.contains_key(&key)
            && let Some((img, _)) = self.icons.get(hero, name)
        {
            let mut tinted;
            let img = if matches!(name, "@Dash" | "@Other") {
                tinted = img.clone();
                crate::hud::damage::tint_symbol(&mut tinted, name);
                &tinted
            } else {
                img
            };
            let pixels = ColorImage::from_rgba_unmultiplied(
                [img.width() as usize, img.height() as usize],
                img.as_raw(),
            );
            let options = if matches!(hero, "@Challenge" | "@Map" | "@Party") {
                TextureOptions::LINEAR.with_mipmap_mode(Some(TextureFilter::Linear))
            } else {
                TextureOptions::LINEAR
            };
            let texture = ui.ctx().load_texture(&key, pixels, options);
            self.textures.insert(key.clone(), texture);
        }
        key
    }
    pub(super) fn report_detail(&mut self, ui: &mut Ui, r: &Arc<Run>) {
        let ctx = ui.ctx().clone();
        ui.scope(|ui| {
            review_theme(ui.style_mut());
            Frame::new().fill(BG).inner_margin(if compact(&ctx) { 10 } else { 18 }).show(ui, |ui| {
                if compact(&ctx) { ui.spacing_mut().item_spacing.y = 4.; }
                let input = self.controls.read(&ctx, false);
                self.detail(ui, r, &input);
            });
        });
    }
    pub(super) fn detail(&mut self, ui: &mut Ui, r: &Arc<Run>, input: &Input) {
        let saved = r.save.is_some();
        let star = r.favorite(&self.settings);
        let can_restore = self.ready && self.pending == 0;
        let mut restore = input.action && saved && can_restore;
        let mut stamp = format!(
            "{}   /   {}",
            r.when.format("%d %b %Y   %H:%M"),
            if r.result == "Recovery" {
                "PREVIOUS PROFILE".into()
            } else {
                r.result.to_uppercase()
            }
        );
        if self.src.all_devices {
            stamp = format!(
                "{}   ·   {stamp}",
                r.devices_named(&self.local_device_name, &self.device_names)
            );
        }
        let compact = ui.available_width() < if self.src.all_devices { 860. } else { 620. };
        ui.horizontal(|ui| {
            ui.label(title(outcome(r), if compact { 24. } else { 30. }));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let favorite = Button::new(
                    RichText::new(if star { "★" } else { "☆" })
                        .size(18.)
                        .color(GOLD),
                )
                .min_size(vec2(34., 32.));
                #[cfg(all(feature = "buddy-plugin-ui", not(target_arch = "wasm32")))]
                if !self.report_only && !saved && r.archived && buddy_plugin_api::share::available()
                    && self.share_task.is_none()
                {
                    self.share_button(ui, r, input);
                }
                if !self.report_only && self.report_enabled && !saved && r.archived
                    && ui.small_button("↗").on_hover_text("Upload finished recording to Report Server").clicked()
                {
                    self.report_request = Some(r.clone());
                }
                if !self.report_only && (ui
                    .add(favorite)
                    .on_hover_text(if self.src.all_devices {
                        "Viewer favorite for All Devices"
                    } else {
                        "Favorite · protected from cleanup"
                    })
                    .clicked()
                    || input.star)
                {
                    self.favorite(r);
                }
                if saved && self.src.can_restore() {
                    restore |= ui
                        .add_enabled(can_restore, Button::new("Restore").min_size(vec2(88., 32.)))
                        .on_disabled_hover_text("Close Ravenswatch and use a single local profile")
                        .clicked();
                }
                if !compact {
                    ui.add(Label::new(small(&stamp)).truncate());
                }
            });
        });
        if compact {
            ui.add(Label::new(small(&stamp)).truncate());
        }
        if saved && self.src.all_devices {
            ui.label(small("Read-only · Restore from the local library on the original device."));
        }
        if restore {
            self.confirm = Some(r.clone());
        }
        ui.add_space(5.);
        let jump = !saved
            && paper(ui.ctx())
                .show(ui, |ui| self.timeline(ui, r, input))
                .inner;
        let index = r.sample_at(self.cursor, self.cursor_event);
        if self.analysis && !saved {
            analysis::show(ui, r, index, self.cursor, input.scroll, &self.src.clone(), &mut |ui, name| {
                let key = self.texture(ui, "@Map", name);
                self.textures.get(&key).map(TextureHandle::id)
            });
            return;
        }
        let frame = r.frames[index].expanded();
        let local = &frame.party[0];
        if frame.party.len() < 2 { self.party_focus = false; }
        let mut selected = frame.selected(self.player.as_ref());
        if let Some(size) = crate::party::size(local)
            .or_else(|| (frame.party.len() > 1).then_some(frame.party.len()))
        {
            if frame.party.len() > 1 {
                selected = self.party_cards(ui, &frame.party, selected, input);
            }
            if frame.party.len() < size || crate::party::down(local).unwrap_or(0) > 0 {
                ui.horizontal_wrapped(|ui| {
                    ui.label(title(format!("Party of {size}"), 16.).color(GOLD));
                    if let Some(picks) = crate::party::picks(local)
                        && (1..size).any(|i| crate::party::matched_pick(local, i).is_none())
                    {
                        ui.label(small(format!("Lobby picks · {}", picks.join(" / "))));
                    }
                    if let Some(down @ 1..) = crate::party::down(local) {
                        ui.label(small(format!("Death’s Door · {down}")).color(RED));
                    }
                });
            }
        }
        self.player = frame.member(selected);
        self.inspect_above = false;
        let row = &frame.party[selected];
        let scroll_id = (&r.id, r.offset, selected);
        let area = ui.available_rect_before_wrap();
        let sidebar = chronicle_rect(area, saved);
        let side = sidebar.is_some();
        let mut left = area;
        if let Some(right) = sidebar {
            left.max.x = right.left() - 10.;
            ui.scope_builder(UiBuilder::new().max_rect(right), |ui| {
                self.events(ui, r, input, true, jump)
            });
        }
        let visible = selected == 0 && !saved && !frame.offers.is_empty();
        if visible && input.compare { self.original_advice ^= true; }
        let mut offer = visible.then(|| {
            let (mode, advice) = if self.original_advice {
                ("Original", row.get("recording_advice").and_then(Value::as_str)
                    .unwrap_or("Unavailable in this recording"))
            } else {
                ("Current", frame.advice.as_str())
            };
            let hint = if self.controls.device.pad() { "Right stick ← →" } else { "C" };
            let body = if advice.is_empty() { "No recommendation" } else { advice };
            OfferCard::new(ui, left.width(), &frame.offers, &format!("{mode} advice · {hint} to switch · {body}"))
        });
        if let Some(card) = &offer
            && let Some(dock) = offer_rect(left, card.height(ui))
        {
            left.max.y = dock.top() - ui.spacing().item_spacing.y.max(8.);
            ui.scope_builder(UiBuilder::new().max_rect(dock), |ui| card.show(ui, &mut self.original_advice));
            offer = None;
        }
        ui.scope_builder(UiBuilder::new().id_salt("build").max_rect(left), |ui| {
            let details = |ui: &mut Ui| {
                    if !side && input.scroll != 0. {
                        ui.scroll_with_delta(vec2(0., input.scroll));
                    }
                    if input.back || input.accept || jump || (side && input.step != 0) {
                        ui.scroll_to_cursor(Some(Align::TOP));
                    }
                    if self.report_only {
                        challenges::report_summary(ui, &r.challenges);
                        if crate::coach::limited(local) {
                            ui.colored_label(GOLD, "Partial recording · Advice and automatic backups were paused.");
                        }
                    }
                    if r.result == "Recovered" {
                        ui.label(small(match r.timing {
                            review::Timing::Estimated => "Partial history from logs · Known breaks excluded · Other idle time may remain",
                            review::Timing::Recorded => "Partial history from logs · Last known build · Elapsed time includes breaks",
                            review::Timing::Game => "Partial history from logs · Game clock",
                        }));
                    }
                    if saved && self.src.can_restore() {
                        ui.label(small("Whole profile restore · Buddy backs up your current ranks and unlocks under Previous profile before switching."));
                        ui.add_space(5.);
                    }
                    if r.result == "Recovery" && !row.contains_key("level") {
                        ui.label("Safety copy of your profile before a restore. No saved chapter.");
                        return;
                    }
                    if selected != 0 && row.get("observed_health").and_then(|v| v.as_bool()) == Some(true) {
                        stats::show(ui, row);
                        if !row.contains_key("damage") {
                            ui.label(small("Ally damage unavailable on this device"));
                        }
                    } else if selected != 0 && row.contains_key("peer_partial") {
                        ui.horizontal_wrapped(|ui|{
                            ui.label(small("Observed locally"));
                            if let Some(hits) = num(row,"enemy_hits") {
                                ui.label(title(format!("{hits} hits"),16.).color(ICE));
                            }
                            if let Some(kills) = num(row,"enemy_kills") {
                                ui.label(title(format!("{kills} kills"),16.).color(MINT));
                            }
                        });
                        if combat::damage_totals(row).observed < 1. {
                            ui.label(small("No confirmed enemy damage yet"));
                        }
                    } else {
                        stats::show(ui, row);
                    }
                    self.damage(ui, row);
                    if !row.contains_key("peer_partial") {
                        self.build(ui, row, input);
                    }
                    if let Some(card) = offer {
                        card.show(ui, &mut self.original_advice);
                    }
                    if !side && !saved { self.events(ui, r, input, false, false); }
            };
            ScrollArea::vertical()
                .id_salt(scroll_id)
                .auto_shrink([false, false])
                .show(ui, details);
        });
    }

    fn events(&mut self, ui: &mut Ui, r: &Run, input: &Input, sidebar: bool, jump: bool) {
        paper(ui.ctx()).show(ui, |ui| {
            section(
                ui,
                if self.player.is_some() {
                    "Your Chronicle"
                } else {
                    "Chronicle"
                },
                Some(r.marks.len()),
            );
            let index = r.event_at(self.cursor, self.cursor_event).map_or(0, |i| i + 1);
            let id = ui.id().with(("chronicle", &r.id, r.offset));
            let selection = (index, sidebar, ui.available_height().round() as i32);
            let changed = ui.data_mut(|d| {
                let old = d.get_temp::<(usize, bool, i32)>(id);
                d.insert_temp(id, selection);
                old != Some(selection)
            });
            let follow = if sidebar {
                changed || jump
            } else {
                input.step != 0
            };
            let mut rows = |ui: &mut Ui| {
                if sidebar && input.scroll != 0. {
                    ui.scroll_with_delta(vec2(0., input.scroll));
                }
                ui.spacing_mut().item_spacing.y = 0.;
                for (i, m) in r.marks.iter().enumerate() {
                    let detail = m.theft.filter(|_| i + 1 == index || m.ms == self.cursor);
                    let height = if detail.is_some() { 44. } else { 24. };
                    let (area, response) =
                        ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click());
                    let rect = Rect::from_min_size(area.min, vec2(area.width(), 24.));
                    let p = ui.painter();
                    if input.scroll == 0. && follow && i + 1 == index.max(1) {
                        response.scroll_to_me(Some(Align::Center));
                    }
                    if !ui.is_rect_visible(area) {
                        continue;
                    }
                    if response.hovered() || i + 1 == index {
                        p.rect_filled(area, 2., EDGE);
                    }
                    if let Some([hits, span]) = detail {
                        let text = if hits == 1 { "1 hit".into() } else { format!("{hits} hits · {}", clock(span)) };
                        p.text(area.left_top() + vec2(63., 32.), Align2::LEFT_CENTER, text, FontId::proportional(12.), GOLD);
                    }
                    let c = rect.left_center() + vec2(6., 0.);
                    p.vline(c.x, rect.y_range(), Stroke::new(1_f32, EDGE));
                    diamond(p, c, 4., pin(m.kind), pin(m.kind));
                    p.text(
                        c + vec2(10., 0.),
                        Align2::LEFT_CENTER,
                        clock(m.ms),
                        FontId::monospace(11.),
                        DUST,
                    );
                    let mut job = text::LayoutJob::simple_singleline(
                        m.label.clone(),
                        FontId::proportional(12.),
                        if i >= index { DUST } else { PAPER },
                    );
                    job.wrap.max_rows = 1;
                    job.wrap.break_anywhere = true;
                    job.wrap.max_width = (rect.width() - 66.).max(20.);
                    let galley = p.layout_job(job);
                    p.galley(
                        rect.left_center() + vec2(63., -galley.size().y / 2.),
                        galley,
                        PAPER,
                    );
                    if response.clicked() {
                        self.cursor = m.ms;
                        self.cursor_event = Some(i);
                        if m.kind==Kind::Bookmark { self.note=m.note.clone(); }
                        self.follow = false;
                    }
                }
            };
            if sidebar {
                ScrollArea::vertical()
                    .id_salt(id)
                    .auto_shrink([false, false])
                    .show(ui, rows);
            } else {
                rows(ui);
            }
        });
    }
}

struct OfferCard {
    choices: Arc<Galley>,
    advice: Option<Arc<Galley>>,
}

impl OfferCard {
    const GAP: f32 = 4.;

    fn new(ui: &Ui, width: f32, offers: &str, advice: &str) -> Self {
        let width = width - paper(ui.ctx()).total_margin().sum().x;
        let mut job = text::LayoutJob::default();
        job.wrap.max_width = width;
        job.append("Offered", 0., TextFormat::simple(face(SECTION_SIZE), GOLD));
        let mut body = TextFormat::simple(TextStyle::Body.resolve(ui.style()), PAPER);
        body.valign = Align::Center;
        job.append(offers, 10., body);
        let choices = ui.painter().layout_job(job);
        let advice = (!advice.is_empty()).then(|| {
            ui.painter().layout(
                advice.to_owned(),
                FontId::proportional(12.),
                DUST,
                width,
            )
        });
        Self { choices, advice }
    }

    fn height(&self, ui: &Ui) -> f32 {
        paper(ui.ctx()).total_margin().sum().y
            + self.choices.size().y
            + self
                .advice
                .as_ref()
                .map_or(0., |text| Self::GAP + text.size().y)
    }

    fn show(&self, ui: &mut Ui, original: &mut bool) {
        paper(ui.ctx()).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = Self::GAP;
            ui.label(self.choices.clone());
            if let Some(advice) = &self.advice {
                if ui.add(Label::new(advice.clone()).sense(Sense::click()))
                    .on_hover_text("Switch between recorded and current advice").clicked() {
                    *original ^= true;
                }
            }
        });
    }
}

fn offer_rect(area: Rect, height: f32) -> Option<Rect> {
    // Let unusually long offers scroll with the build on short screens.
    (height <= area.height() / 2.).then(|| {
        Rect::from_min_max(
            pos2(area.left(), area.bottom() - height),
            area.right_bottom(),
        )
    })
}

#[test]
fn docked_offers_leave_the_build_origin_and_width_unchanged() {
    let area = Rect::from_min_size(pos2(24., 100.), vec2(475., 300.));
    for height in [50., 85., 140.] {
        let dock = offer_rect(area, height).unwrap();
        assert_eq!(dock.x_range(), area.x_range());
        assert_eq!(dock.bottom(), area.bottom());
        assert_eq!(dock.height(), height);
    }
    assert!(offer_rect(area, 160.).is_none());
}

fn chronicle_rect(area: Rect, saved: bool) -> Option<Rect> {
    if saved || area.width() < 675. {
        return None;
    }
    // Keep four damage sources per row when both panels fit.
    let width = (area.width() - 634.).clamp(293., 448.);
    Some(Rect::from_min_max(
        area.right_top() - vec2(width, 0.),
        area.right_bottom(),
    ))
}

#[test]
fn chronicle_stops_growing_on_wide_windows() {
    let area = |w| Rect::from_min_size(pos2(24., 100.), vec2(w, 500.));
    assert!(chronicle_rect(area(674.), false).is_none());
    assert!(chronicle_rect(area(1600.), true).is_none());
    let deck = area(947.);
    let side = chronicle_rect(deck, false).unwrap();
    assert!(side.left() - deck.left() - 10. >= 4. * 144. + 30.);
    for w in [675., 900., 1100., 2400.] {
        let rect = chronicle_rect(area(w), false).unwrap();
        assert_eq!(rect.right_bottom(), area(w).right_bottom());
        assert_eq!(rect.height(), 500.);
        assert!((293. ..=448.).contains(&rect.width()));
        assert_eq!(rect.width() == 448., w >= 1100.);
    }
}

fn setting_index(current: usize, last: usize, input: &Input) -> usize {
    if input.step != 0 {
        (current as i32 + input.step).rem_euclid(last as i32 + 1) as usize
    } else {
        current.saturating_add_signed(input.row as isize).min(last)
    }
}

#[cfg(all(feature = "buddy-plugin-ui", not(target_arch = "wasm32")))]
#[test]
fn connections_cards_never_overlap_at_handheld_and_wide_sizes() {
    use eframe::egui;
    let tmp = crate::library::tests::Temp::new();
    let ctx = egui::Context::default();
    let mut fonts = egui::FontDefinitions::default();
    add_fonts(&mut fonts);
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
        super::input::Controls::default(),
        Default::default(),
    );
    app.section = Section::Connections;
    for width in [480., 580., 725., 726., 760., 900., 1280., 1600., 2560.] {
        let output = ctx.run(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(width, 1700.))),
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| app.options(ui, &Input::default()));
            },
        );
        let cards: Vec<_> = output
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                egui::Shape::Rect(r) if r.fill == PANEL && r.rect.height() > 48. => Some(r.rect),
                _ => None,
            })
            .collect();
        assert_eq!(cards.len(), 3, "{cards:?}");
        let rendered = |label: &str| output.shapes.iter().any(|s| matches!(&s.shape,
            egui::Shape::Text(t) if t.galley.text() == label));
        assert!(!rendered("Friends"));
        assert!(rendered("+ Add friend"));
        let bounds = cards.iter().copied().reduce(Rect::union).unwrap();
        assert!(bounds.width() <= 1041. && (bounds.center().x - width / 2.).abs() < 1., "{cards:?}");
        for (i, card) in cards.iter().enumerate() {
            assert!(cards[..i].iter().all(|other| !card.intersects(*other)), "{cards:?}");
        }
        if bounds.width() >= 690. {
            assert_eq!(cards[0].top(), cards[2].top());
            assert_eq!(cards[0].right(), cards[1].right());
        } else {
            assert!(cards.iter().all(|r| r.left() == bounds.left()));
        }
    }
}

#[cfg(target_os = "linux")]
#[test]
fn settings_mouse_only_changes_values_at_the_arrows() {
    use eframe::egui;
    let tmp = crate::library::tests::Temp::new();
    let ctx = egui::Context::default();
    let mut fonts = FontDefinitions::default();
    add_fonts(&mut fonts);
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
        super::input::Controls::default(),
        Default::default(),
    );
    app.editor.busy = true;
    let before = app.editor.draft;
    let pending = ctx.run(egui::RawInput::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            app.options(
                ui,
                &Input {
                    step: 1,
                    action: true,
                    ..Default::default()
                },
            );
        });
    });
    let visible = |name: &str| {
        pending
            .shapes
            .iter()
            .any(|s| matches!(&s.shape, egui::Shape::Text(t) if t.galley.text()==name))
    };
    assert!(visible("Screenshot copies") && visible("Saved games") && visible("…"));
    assert!(!visible("Unlimited"));
    assert_eq!(before, app.editor.draft);
    app.editor.saved = Some(Default::default());
    app.editor.busy = false;
    let mut frame = |events| {
        let mut row = Rect::NOTHING;
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1000., 700.))),
                events,
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    app.options(ui, &Input::default());
                    ui.ctx().graphics(|g| {
                        for shape in g.get(ui.layer_id()).unwrap().all_entries() {
                            if let eframe::egui::Shape::Text(t) = &shape.shape
                                && t.galley.text() == "Screenshot copies"
                                && t.pos.x < 500.
                            {
                                row = t.visual_bounding_rect();
                            }
                        }
                    });
                });
            },
        );
        (row, app.setting, app.editor.draft)
    };
    let (label, _, _) = frame(vec![]);
    let mut click = |pos| {
        let button = |pressed| egui::Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        frame(vec![egui::Event::PointerMoved(pos), button(true)]);
        frame(vec![button(false)])
    };
    let at = label.center();
    for x in [at.x, 260., 460.] {
        let (_, index, draft) = click(pos2(x, at.y));
        assert_eq!(index, 1);
        assert_eq!(draft, crate::bridge::preferences::Preferences::default());
    }
    assert_eq!(click(pos2(547., at.y)).2.screenshots, Some(true));
    assert_eq!(click(pos2(387., at.y)).2.screenshots, None);
}

#[cfg(target_os = "linux")]
#[test]
fn screenshot_copies_require_explicit_device_apply() {
    use eframe::egui;
    let tmp = crate::library::tests::Temp::new();
    let ctx = egui::Context::default();
    let mut fonts = FontDefinitions::default();
    add_fonts(&mut fonts);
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
        super::input::Controls::default(),
        Default::default(),
    );
    let (send, requests) = std::sync::mpsc::channel();
    app.send = send;
    app.editor.saved = Some(Default::default());
    app.editor.busy = false;
    let mut frame = |row, step, action| {
        let mut input = Input {
            row,
            step,
            action,
            ..Default::default()
        };
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(760., 520.))),
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| app.options(ui, &input));
                input = Input::default();
            },
        );
    };
    frame(0, 0, false);
    frame(1, 0, false);
    frame(0, -1, false);
    for _ in 0..8 {
        frame(1, 0, false);
    }
    assert!(requests.try_recv().is_err());
    frame(0, 0, true);
    let Ok(Request::Bridge(Some(settings))) = requests.try_recv() else {
        panic!("missing Apply")
    };
    assert_eq!(app.setting, app.bridge_rows() - 1);
    assert!(app.textures.contains_key("@settings/overlay"));
    assert_eq!(settings.screenshots, Some(false));
    assert!(settings.backup_saves);
    assert!(requests.try_recv().is_err());
}

#[test]
fn settings_navigation_clamps_rows_and_wraps_horizontal_steps() {
    let down = Input {
        row: 1,
        ..Default::default()
    };
    let left = Input {
        step: -1,
        ..Default::default()
    };
    assert_eq!(setting_index(0, 1, &down), 1);
    assert_eq!(setting_index(0, 3, &left), 3);
    assert_eq!(setting_index(3, 3, &down), 3);
    assert_eq!(setting_index(3, 3, &left), 2);
}

impl App {
    fn library_notice(&self) -> bool {
        self.library_warning.is_some()
    }

    pub(super) fn options(&mut self, ui: &mut Ui, input: &Input) {
        let width = ui.available_width().min(1040.);
        ui.horizontal_top(|ui| {
            ui.add_space(((ui.available_width() - width) / 2.).max(0.));
            ui.vertical(|ui| {
                ui.set_width(width);
                self.settings_content(ui, input);
            });
        });
    }

    fn sharing_rows(&self,ctx:&Context)->usize{
        #[cfg(all(feature="buddy-plugin-ui",not(target_arch="wasm32")))]
        if host_owns_social(ctx) && !self.friends.platform_profiles.is_empty()
            && buddy_plugin_api::network_mode(ctx)!=Some(buddy_plugin_api::NetworkMode::Disabled){
            return 5;
        }
        let _=ctx;
        0
    }

    fn settings_content(&mut self, ui: &mut Ui, input: &Input) {
        if let Some(warning) = &self.library_warning {
            paper(ui.ctx()).show(ui, |ui| {
                section(ui, "Library details", None);
                ui.add(Label::new(warning).wrap().selectable(true));
            });
            ui.add_space(10.);
        }
        if self.section == Section::Connections && !host_owns_social(ui.ctx()) {
            return self.connections(ui, input);
        }
        #[cfg(all(feature = "buddy-plugin-ui", target_os = "macos"))]
        self.remote_bridge(ui, input);

        #[cfg(not(all(feature = "buddy-plugin-ui", target_os = "macos")))]
        {
            #[cfg(all(feature="buddy-plugin-ui",not(target_arch="wasm32")))]
            if self.src.peer.is_some() && host_owns_social(ui.ctx()) {
                self.remote_bridge(ui,input);
            } else {
                self.local_bridge(ui,input);
            }
            #[cfg(any(not(feature="buddy-plugin-ui"),target_arch="wasm32"))]
            self.local_bridge(ui,input);
        }

        #[cfg(all(feature = "buddy-plugin-ui", not(target_arch = "wasm32")))]
        if self.sharing_rows(ui.ctx())>0 {
            #[cfg(target_os="macos")]
            let start=if self.editor.remote.is_some(){self.editor.remote_rows()+1}else{8};
            #[cfg(not(target_os="macos"))]
            let start=if self.src.peer.is_some(){
                if self.editor.remote.is_some(){self.editor.remote_rows()+1}else{8}
            } else {
                self.bridge_rows()+usize::from(cfg!(windows)&&self.src.configurable()&&!self.editor.runtime.active)
            };
            self.game_friend_sharing(ui,input,start);
        }
    }

    #[cfg(not(all(feature = "buddy-plugin-ui", target_os = "macos")))]
    fn local_bridge(&mut self, ui: &mut Ui, input: &Input) {
        let fields = self.bridge_rows();
        if fields == 0 {
            ui.label(small("Configure the overlay and backups on the gaming device."));
            return;
        }
        #[cfg(windows)]
        let moving = input.step != 0 || input.row != 0;
        let launch = cfg!(windows) && self.src.configurable() && !self.editor.runtime.active;
        let last = fields - 1 + usize::from(launch) + self.sharing_rows(ui.ctx());
        self.setting = self.setting.min(last);
        if input.step == 0 {
            self.setting = setting_index(self.setting, last, input);
        }
        if fields > 0 { self.bridge_panel(ui, input, fields); }
        #[cfg(windows)]
        if self.src.configurable() {
            let selected = self.setting == fields;
            let runtime = &self.editor.runtime;
            let name = if runtime.active {
                "Bridge running"
            } else if runtime.game {
                "Start Buddy Bridge"
            } else {
                "Launch Ravenswatch"
            };
            let response = ui.add_enabled(
                !runtime.active,
                eframe::egui::Button::new(title(name, 17.).color(if selected {
                    GOLD
                } else {
                    DUST
                })),
            );
            if selected && moving {
                response.scroll_to_me(None);
            }
            if !runtime.active && (response.clicked() || (selected && input.accept)) {
                self.editor.checked = None;
                match super::bridge_settings::start() {
                    Ok(()) => self.tell("Starting Buddy Bridge…"),
                    Err(e) => self.tell(e.to_string()),
                }
            }
        }
    }

    #[cfg(all(feature = "buddy-plugin-ui", not(target_arch = "wasm32")))]
    fn libraries(&self) -> Vec<(String, String, bool)> {
        let mut rows = vec![("All Devices".into(), ALL_DEVICES.into(), self.src.combined())];
        if !cfg!(target_os = "macos") {
            rows.push((self.local_device_name.clone(), String::new(), self.src.local));
        }
        let mut named: Vec<_> = self.sources.iter().filter_map(|id| {
            let name = self.device_names.get(id)?;
            Some((name.to_lowercase(), name, id))
        }).collect();
        named.sort_unstable();
        let peers = named.iter().enumerate().map(|(i, (key, name, id))| {
            let ambiguous = (i > 0 && named[i - 1].0 == *key)
                || named.get(i + 1).is_some_and(|next| next.0 == *key)
                || key == &self.local_device_name.to_lowercase()
                || matches!(key.as_str(), "all devices" | "manage devices…" | "local folder");
            // Keep the distinguishing part visible even when the name is clipped.
            let label = if ambiguous {
                format!("{} · {name}", id.get(..8).unwrap_or(id))
            } else {
                name.to_string()
            };
            (label, format!("peer://{id}"), self.src.peer.as_ref() == Some(*id))
        });
        rows.extend(peers);
        rows
    }

    fn connections(&mut self, ui: &mut Ui, _input: &Input) {
        if host_owns_social(ui.ctx()) { return; }
        #[cfg(all(feature = "buddy-plugin-ui", not(target_arch = "wasm32")))]
        {
            if buddy_plugin_api::network_mode(ui.ctx())==Some(buddy_plugin_api::NetworkMode::Disabled){
                paper(ui.ctx()).show(ui,|ui|{
                    section(ui,"Networking is disabled",None);
                    ui.label(small("Saved pairings and downloaded runs stay on this device."));
                    let b=ui.button(title("Networking settings",17.).color(if self.setting==0||cfg!(target_os="macos"){GOLD}else{PAPER}));
                    if b.clicked()||(_input.accept && (self.setting==0||cfg!(target_os="macos"))){buddy_plugin_api::open_network(ui.ctx());}
                });
                if !cfg!(target_os="macos"){
                    self.network.local_only();
                    self.setting=setting_index(self.setting.min(self.network.rows()),self.network.rows(),_input);
                    self.network_settings(ui,_input,1);
                }
                return;
            }
            self.network.load();
            let last = self.roster_len().saturating_sub(1);
            self.setting = setting_index(self.setting.min(last), last, _input);
            self.roster(ui, _input);
        }
        #[cfg(not(all(feature = "buddy-plugin-ui", not(target_arch = "wasm32"))))]
        ui.label(small("Open the Buddy app to manage connections."));
    }

    fn modal(&mut self, ctx: &Context, input: &Input) {
        let mut accept = false;
        let mut cancel = input.back;
        let device = self.controls.device;
        let Some(r) = self.confirm.clone() else {
            return;
        };
        Modal::new(Id::new("confirm")).frame(paper(ctx).inner_margin(26)).show(ctx, |ui| {
            ui.set_width(430.);
            ui.spacing_mut().item_spacing.y=10.;
            ui.label(title("Restore this profile?", 26.));
            let chapter=num(r.last(),"chapter").map(|n|format!("   ·   {}",chapter_label(n))).unwrap_or_default();
            ui.label(format!("{}{chapter}   ·   {}", outcome(&r), r.when.format("%d %b %Y  %H:%M")));
            ui.label(title("Your current profile will be backed up",19.).color(GOLD));
            ui.label("Buddy verifies a recovery copy before switching profiles. If the backup fails, nothing changes.");
            ui.label("You’ll play with the ranks and unlocks from this save. To switch back, restore Previous profile in Saved Games. Progress from the two profiles stays separate.");
            ui.label(small("Keep the game closed until restoration completes."));
            ui.add_space(6.);
            let sheet=self.texture(ui,"",device.sheet());
            let texture=self.textures.get(&sheet).map(|t|t.id());
            let [back, ok] = commands::confirm_buttons(ui, device, texture);
            cancel |= back;
            accept = ok || input.accept;
        });
        if cancel {
            self.confirm = None;
        } else if accept {
            let run = self.confirm.take().unwrap();
            self.request(Request::Restore(
                run.file.clone(),
                run.save.clone().unwrap(),
            ));
        }
    }
    pub(super) fn show(&mut self, ctx: &Context, switcher: Option<&mut dyn FnMut(&mut Ui)>) {
        #[cfg(all(feature="buddy-plugin-ui",not(target_arch="wasm32")))]
        self.poll_backup(ctx);
        #[cfg(all(feature = "buddy-plugin-ui", not(target_arch = "wasm32")))]
        {
            self.friends.tick(ctx, &self.records);
            self.network.refresh_presence(&mut self.friends, ctx);
        }
        #[cfg(all(feature="buddy-plugin-ui",not(target_arch="wasm32")))]
        let sharing = self.share_choice.is_some();
        #[cfg(not(all(feature="buddy-plugin-ui",not(target_arch="wasm32"))))]
        let sharing = false;
        let blocked = !sharing && self.note.is_none() && self.confirm.is_none() && ctx.memory(|m| m.top_modal_layer().is_some());
        let mut raw = if blocked {
            Input::default()
        } else {
            self.controls.read(ctx, self.tab == Tab::Options || self.planning())
        };
        if self.confirm.is_some() {
            ctx.memory_mut(|m| m.move_focus(FocusDirection::None));
        }
        let modal = sharing || self.note.is_some() || self.confirm.is_some() || blocked;
        #[cfg(all(feature = "buddy-plugin-ui", not(target_arch = "wasm32")))]
        if self.can_switch() && buddy_plugin_api::window_mode(ctx).is_some() && ctx.input(|i| i.events.iter().any(|e| matches!(e, Event::Key {
            key: Key::Comma, pressed: true, repeat: false, modifiers, ..
        } if modifiers.command))){
            self.tab(Tab::Options);
        }
        let help_button = self.header(ctx, switcher, &mut raw);
        let visible = self.help.update(&help_button, &mut raw, modal);
        if raw.tab != 0 {
            ctx.memory_mut(|m| m.stop_text_input());
        }
        let input = if modal { &Input::default() } else { &raw };
        if input.tab != 0 {
            let idx = PAGES.iter().position(|&(t,_)| t == self.tab).unwrap();
            self.tab(PAGES[(idx as i32 + input.tab).rem_euclid(PAGES.len() as i32) as usize].0);
        }
        // Do not carry a simultaneous section change or action into the next page.
        let input = if input.tab != 0 { &Input::default() } else { input };
        if input.back && self.tab != Tab::Runs && !self.planning() {
            #[cfg(all(feature="buddy-plugin-ui",not(target_arch="wasm32")))]
            let returned=!host_owns_social(ctx) && self.tab==Tab::Options && self.section==Section::Connections && !ctx.wants_keyboard_input() && self.roster_back();
            #[cfg(not(all(feature="buddy-plugin-ui",not(target_arch="wasm32"))))]
            let returned=false;
            if returned {ctx.request_repaint();}else if self.tab == Tab::Options && ctx.wants_keyboard_input() {
                ctx.memory_mut(|m| m.stop_text_input());
            } else {
                self.tab(if self.tab == Tab::Options { self.previous_page } else { Tab::Runs });
            }
        }

        let pick = if self.tab == Tab::Options || self.planning() {
            None
        } else {
            self.list(ctx, input)
        };
        CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(BG)
                    .inner_margin(if compact(ctx) { 10 } else { 18 }),
            )
            .show(ctx, |ui| {
                if compact(ctx) {
                    ui.spacing_mut().item_spacing.y = 4.;
                }
                #[cfg(all(feature="buddy-plugin-ui",not(target_arch="wasm32")))]
                if self.planning() {self.plans_ui(ui,input); return;}
                if self.tab == Tab::Options {
                    ScrollArea::vertical().id_salt(self.section).show(ui, |ui| {
                        if input.scroll != 0. {
                            ui.scroll_with_delta(vec2(0., input.scroll));
                        }
                        self.options(ui, input)
                    });
                } else if let Some(r) = &pick {
                    self.detail(ui, r, input);
                } else {
                    ui.vertical_centered(|ui| {
                        #[cfg(windows)]
                        if (self.src.local || self.src.all_devices)
                            && self.tab == Tab::Runs
                            && self.records.is_empty()
                        {
                            ui.label(title("Run History", 28.));
                            ui.label(small(
                                "Select All Devices above or start recording here.",
                            ));
                            ui.add_space(12.);
                            self.integration.panel(ui, true);
                            return;
                        }
                        ui.add_space(ui.available_height() * 0.32);
                        crest(ui);
                        let (heading, reason) = if self.pending != 0 {
                            (
                                "Opening the archives…",
                                "Reading the library in the background.",
                            )
                        } else if self.starred || !self.search.is_empty() {
                            ("No matches", "Clear the search or favorites filter.")
                        } else if self.tab == Tab::Saves && self.src.all_devices {
                            (
                                "No saved chapters",
                                if self.device_names.is_empty() {
                                    if host_owns_social(ctx) { "Use Buddy to pair devices, then enable Ravenswatch sync in game settings." } else { "Choose Manage devices in the library picker to pair both devices." }
                                } else {
                                    "Check pairing and Save & Quit backups on the gaming device."
                                },
                            )
                        } else if self.tab == Tab::Saves {
                            (
                                "No saved chapters",
                                if self.device_names.is_empty() {
                                    if host_owns_social(ctx) { "Enable Ravenswatch data access in game settings to see backups from the gaming device." } else { "Open Connections and select the gaming device to enable Save & Quit backups." }
                                } else {
                                    "Choose All Devices in the library picker for paired saves."
                                },
                            )
                        } else {
                            (
                                "Your story begins here",
                                "Play a run with Buddy or connect to a library in Settings.",
                            )
                        };
                        ui.label(title(heading, 30.));
                        ui.label(small(reason));
                    });
                }
            });
        #[cfg(all(feature="buddy-plugin-ui",not(target_arch="wasm32")))]
        if self.share_choice.is_some() {
            self.share_menu(ctx, &raw, sharing);
            return;
        }
        if self.note.is_some() {
            self.note_editor(ctx,&raw);
        } else if modal {
            self.modal(ctx, &raw);
        } else if visible && self.confirm.is_none() {
            self.help_panel(ctx, &help_button);
        }
        // Host presentation replaces the local toast only after explicit negotiation.
        #[cfg(all(feature = "buddy-plugin-ui", not(target_arch = "wasm32")))]
        if buddy_plugin_api::notifications::available(ctx) {
            if let Some((note,until))=self.toast.take() {
                if Instant::now()<until {
                    use buddy_plugin_api::notifications::{self, Kind, Notice};
                    notifications::send(ctx,Notice::new(Kind::Info,note));
                }
            }
        }
        if let Some((note, until)) = &self.toast
            && Instant::now() < *until
        {
            Area::new(Id::new("toast"))
                .order(Order::Foreground)
                .anchor(Align2::CENTER_BOTTOM, [0., -50.])
                .show(ctx, |ui| {
                    paper(ui.ctx()).show(ui, |ui| {
                        ui.set_max_width(500.);
                        ui.label(note);
                    });
                });
        }
    }
}
