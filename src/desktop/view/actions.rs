//! Row actions shared by the three libraries.
use super::*;
use crate::desktop::delete::{Owner, owner};
use Command::*;

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Command {
    Favorite,
    Restore,
    Delete,
    ConfirmDelete,
    ConfirmRestore,
    Cancel,
    #[cfg(all(feature = "buddy-plugin-ui", not(target_arch = "wasm32")))]
    Edit,
    #[cfg(all(feature = "buddy-plugin-ui", not(target_arch = "wasm32")))]
    Share,
    #[cfg(all(feature = "buddy-plugin-ui", not(target_arch = "wasm32")))]
    Replay,
    #[cfg(all(feature = "buddy-plugin-ui", not(target_arch = "wasm32")))]
    FinalBuild,
    #[cfg(all(feature = "buddy-plugin-ui", not(target_arch = "wasm32")))]
    Extract(usize, bool),
    #[cfg(all(feature = "buddy-plugin-ui", not(target_arch = "wasm32")))]
    Target,
    #[cfg(all(feature = "buddy-plugin-ui", not(target_arch = "wasm32")))]
    Device,
    #[cfg(all(feature = "buddy-plugin-ui", not(target_arch = "wasm32")))]
    All,
}

impl Command {
    fn divider(self) -> bool {
        match self {
            Delete => true,
            #[cfg(all(feature = "buddy-plugin-ui", not(target_arch = "wasm32")))]
            Extract(_, true) => true,
            _ => false,
        }
    }
}

pub(in crate::desktop) struct Menu {
    anchor: Rect,
    record: Option<Arc<Run>>,
    rows: Vec<(Command, String)>,
    cursor: usize,
    sub: Option<Command>,
    tooltip: bool,
}

impl Menu {
    fn new(anchor: Rect, favorite: bool) -> Self {
        Self {
            anchor,
            record: None,
            rows: vec![(
                Favorite,
                if favorite { "Unfavorite" } else { "Favorite" }.into(),
            )],
            cursor: 0,
            sub: None,
            tooltip: false,
        }
    }
    #[cfg(all(feature = "buddy-plugin-ui", not(target_arch = "wasm32")))]
    pub(super) fn build(anchor: Rect, favorite: bool) -> Self {
        let mut m = Self::new(anchor, favorite);
        m.rows.insert(0, (Edit, "Edit".into()));
        m.rows.insert(1, (Target, "Set target".into()));
        m.rows.push((Share, "Share".into()));
        m.rows.push((Delete, "Delete".into()));
        m
    }
    fn draw(
        &mut self,
        ui: &mut Ui,
        rows: Vec<(Command, String)>,
        input: &Input,
        active: bool,
    ) -> Option<Command> {
        if active {
            self.move_by(
                if input.row != 0 {
                    input.row
                } else {
                    input.inspect[1]
                },
                rows.len(),
            );
        }
        let accept = input.accept
            && !ui.input(|i| {
                i.events.iter().any(|e| {
                    matches!(
                        e,
                        Event::Key {
                            key: Key::Enter,
                            repeat: true,
                            ..
                        }
                    )
                })
            });
        let mut clicked = None;
        for (i, (cmd, label)) in rows.into_iter().enumerate() {
            if cmd.divider() {
                ui.add_space(5.);
                ui.painter().hline(
                    ui.available_rect_before_wrap().x_range().shrink(8.),
                    ui.cursor().top(),
                    Stroke::new(1_f32, EDGE),
                );
                ui.add_space(6.);
            }
            let size = vec2(ui.available_width(), 43.);
            let (rect, hit) =
                ui.allocate_exact_size(size, Sense::click() - Sense::focusable_noninteractive());
            hit.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, &label));
            if hit.hovered() && ui.input(|p| p.pointer.delta() != Vec2::ZERO) {
                self.cursor = i
            }
            if active && (hit.clicked() || (accept && i == self.cursor)) {
                clicked = Some(cmd)
            }
            paint(
                ui.painter(),
                rect,
                cmd,
                &label,
                i == self.cursor,
                self.record.is_some(),
            );
            hit.on_hover_cursor(CursorIcon::PointingHand);
        }
        clicked
    }

    fn move_by(&mut self, delta: i32, len: usize) {
        self.cursor = (self.cursor as i32 + delta).rem_euclid(len as i32) as usize;
    }
}

impl App {
    pub(super) fn open_record_menu(&mut self, r: &Arc<Run>, anchor: Rect) {
        let mut m = Menu::new(anchor, r.favorite(&self.settings));
        m.record = Some(r.clone());
        m.tooltip = self.challenge_focus.is_some_and(|t| t > Instant::now());
        if r.save.is_some() {
            if self.src.can_restore() {
                m.rows.insert(0, (Restore, "Restore".into()));
            }
        } else {
            #[cfg(all(feature = "buddy-plugin-ui", not(target_arch = "wasm32")))]
            {
                if r.archived && buddy_plugin_api::share::available() && self.share_task.is_none() {
                    m.rows.push((Share, "Share".into()));
                }
                if let Some(last) = r.frames.len().checked_sub(1) {
                    m.rows
                        .push((Extract(last, true), "Extract final build".into()));
                    let i = r.sample_at(self.cursor, self.cursor_event);
                    if i != last {
                        m.rows.push((
                            Extract(i, false),
                            format!("Extract at {}", clock(self.cursor)),
                        ));
                    }
                }
            }
        }
        if owner(&self.src, r).is_some() {
            m.rows.push((Delete, "Delete".into()));
        }
        self.actions = Some(m);
    }

    fn menu_rows(&mut self, ui: &mut Ui, m: &Menu) -> Vec<(Command, String)> {
        match m.sub {
            Some(Restore) => {
                let r = m.record.as_ref().unwrap();
                ui.label(title("Restore this profile?", 22.).color(GOLD));
                ui.label(format!(
                    "{} · {}",
                    outcome(r),
                    r.when.format("%d %b  %H:%M")
                ));
                ui.add_space(6.);
                ui.label(concat!("Close Ravenswatch first. Buddy will back up your current profile, ",
                    "then replace it, including ranks and unlocks. Restore Previous profile to undo."));
                ui.add_space(10.);
                vec![
                    (Cancel, "Cancel".into()),
                    (ConfirmRestore, "Restore profile".into()),
                ]
            }
            Some(Delete) => {
                let (name, detail) = match &m.record {
                    Some(r) => {
                        let name = format!("{} · {}", outcome(r), r.when.format("%d %b  %H:%M"));
                        let source = owner(&self.src, r);
                        if self.src.all_devices {
                            let device = match source {
                                Some(Owner::Paired(id)) => self
                                    .device_names
                                    .get(id)
                                    .map_or("paired device", String::as_str),
                                _ => "this device",
                            };
                            ui.add(
                                Label::new(title(format!("On {device}"), 18.).color(GOLD))
                                    .truncate(),
                            );
                        }
                        let detail = if r.save.is_some() {
                            "Only this backup will be deleted. Your current profile stays intact."
                        } else if matches!(source, Some(Owner::Paired(_))) {
                            "Delete all chapters there and on this viewer. Other copies, saves and builds stay intact."
                        } else {
                            "All chapters of this local recording will be deleted. Saves, builds and paired copies stay intact."
                        };
                        (name, detail)
                    }
                    #[cfg(all(feature = "buddy-plugin-ui", not(target_arch = "wasm32")))]
                    None => (
                        self.planner.selected_name().to_owned(),
                        "Only this local build will be deleted. Runs and original files stay intact.",
                    ),
                    #[cfg(not(all(feature = "buddy-plugin-ui", not(target_arch = "wasm32"))))]
                    None => unreachable!(),
                };
                ui.add_space(6.);
                ui.add(Label::new(title(format!("Delete {name}?"), 21.).color(GOLD)).truncate());
                ui.add_space(6.);
                ui.label(detail);
                ui.add_space(10.);
                vec![(Cancel, "Cancel".into()), (ConfirmDelete, "Delete".into())]
            }
            #[cfg(all(feature = "buddy-plugin-ui", not(target_arch = "wasm32")))]
            Some(Share) => {
                let mut rows = vec![(Replay, "Share replay".into())];
                if let Some(r) = &m.record
                    && !crate::desktop::plugin::plan::preview(r.last()).is_empty()
                {
                    rows.push((FinalBuild, "Share final build".into()));
                }
                rows.push((Cancel, "Back".into()));
                rows
            }
            #[cfg(all(feature = "buddy-plugin-ui", not(target_arch = "wasm32")))]
            Some(Target) => self.target_actions(ui),
            _ => m.rows.clone(),
        }
    }

    pub(super) fn action_menu(&mut self, ctx: &Context, input: &Input, active: bool) {
        let Some(mut m) = self.actions.take() else {
            return;
        };
        if let Some(r) = &m.record
            && !self.matches(r)
        {
            return;
        }
        let bounds = ctx.content_rect().shrink(6.);
        let width = if matches!(m.sub, Some(Delete | Restore)) {
            334.
        } else {
            246f32
        };
        let height = if m.sub.is_some() {
            245.
        } else {
            m.rows.len() as f32 * 43. + 40.
        };
        let at = pos2(m.anchor.right() + 11., m.anchor.top())
            .min(bounds.max - vec2(width, height))
            .max(bounds.min);
        let id = Id::new("library-actions");
        let area = Modal::default_area(id).anchor(Align2::LEFT_TOP, at - ctx.content_rect().min);
        let frame = Frame::popup(&ctx.style())
            .fill(Color32::from_rgb(32, 31, 38))
            .stroke(Stroke::new(1.5_f32, Color32::from_rgb(183, 124, 62)))
            .corner_radius(10)
            .inner_margin(7);
        let popup = Modal::new(id)
            .area(area)
            .backdrop_color(Color32::TRANSPARENT)
            .frame(frame)
            .show(ctx, |ui| {
                ui.set_width(width - 17.);
                ui.spacing_mut().item_spacing.y = 0.;
                let rows = self.menu_rows(ui, &m);
                m.draw(ui, rows, input, active)
            });
        let mut clicked = popup.inner;
        let close = active
            && (popup.backdrop_response.clicked()
                || popup.backdrop_response.secondary_clicked()
                || input.menu);
        if active && input.back {
            clicked = Some(Cancel)
        }
        if !close {
            match clicked {
                Some(Cancel) if m.sub.is_none() => {}
                Some(Cancel) => {
                    m.cursor = m
                        .rows
                        .iter()
                        .position(|(c, _)| Some(*c) == m.sub)
                        .unwrap_or_default();
                    m.sub = None;
                    self.actions = Some(m);
                    return;
                }
                Some(action @ (Delete | Restore)) => {
                    m.sub = Some(action);
                    m.cursor = 0;
                    self.actions = Some(m);
                    return;
                }
                #[cfg(all(feature = "buddy-plugin-ui", not(target_arch = "wasm32")))]
                Some(Share) if m.record.is_some() => {
                    m.sub = Some(Share);
                    m.cursor = 0;
                    self.actions = Some(m);
                    return;
                }
                #[cfg(all(feature = "buddy-plugin-ui", not(target_arch = "wasm32")))]
                Some(Target) => {
                    m.sub = Some(Target);
                    m.cursor = 0;
                    self.actions = Some(m);
                    return;
                }
                None => {
                    self.actions = Some(m);
                    return;
                }
                Some(cmd) => {
                    if let Some(r) = &m.record {
                        match cmd {
                            Favorite => self.favorite(r),
                            ConfirmRestore
                                if self.src.can_restore() && self.ready && self.pending == 0 =>
                            {
                                if let Some(hash) = &r.save {
                                    self.request(Request::Restore(r.file.clone(), hash.clone()));
                                }
                            }
                            ConfirmRestore => self.tell(
                                "Close Ravenswatch and check your local profile before restoring.",
                            ),
                            ConfirmDelete => self.request(Request::Delete(r.clone())),
                            #[cfg(all(feature = "buddy-plugin-ui", not(target_arch = "wasm32")))]
                            Replay | FinalBuild => {
                                use crate::desktop::plugin;
                                let source = self.src.clone();
                                let run = r.clone();
                                self.tell("Preparing to share…");
                                self.share_task = Some(std::thread::spawn(move || {
                                    let result = if cmd == FinalBuild {
                                        plugin::plan::share_build(source, run)
                                    } else {
                                        plugin::share_selected(source, run)
                                    };
                                    result.map_err(|e| e.to_string())
                                }));
                            }
                            #[cfg(all(feature = "buddy-plugin-ui", not(target_arch = "wasm32")))]
                            Extract(i, _) => {
                                let frame = r.frames[i].expanded();
                                let player = frame.selected(self.player.as_ref());
                                if self.player.is_some() && player == 0 {
                                    self.tell("Selected teammate unavailable at this point.");
                                    return;
                                }
                                self.extract_plan(&frame.party[player]);
                            }
                            _ => {}
                        }
                    } else {
                        #[cfg(all(feature = "buddy-plugin-ui", not(target_arch = "wasm32")))]
                        self.build_action(cmd);
                    }
                }
            }
        }
        if m.tooltip && self.tab == Tab::Runs {
            self.challenge_focus = Some(Instant::now() + std::time::Duration::from_secs(4));
        }
        ctx.request_repaint();
    }
}

fn paint(p: &Painter, r: Rect, cmd: Command, label: &str, hot: bool, _record: bool) {
    let danger = matches!(cmd, Delete | ConfirmDelete);
    let red = Color32::from_rgb(255, 146, 132);
    let gold = Color32::from_rgb(255, 194, 102);
    if hot {
        p.rect(
            r,
            5.,
            if danger {
                Color32::from_rgb(87, 43, 40)
            } else {
                Color32::from_rgb(89, 58, 41)
            },
            Stroke::new(2_f32, if danger { red } else { gold }),
            StrokeKind::Inside,
        );
    }
    let c = r.left_center() + vec2(22., 0.);
    let stroke = Stroke::new(1.6_f32, if danger { red } else { gold });
    let point = |x: f32, y: f32| c + vec2(x - 12., y - 12.) * (20. / 24.);
    let line = |points: &[(i32, i32)]| {
        p.add(Shape::line(
            points
                .iter()
                .map(|&(x, y)| point(x as f32, y as f32))
                .collect(),
            stroke,
        ));
    };
    match cmd {
        Favorite => line(&[
            (12, 2),
            (15, 9),
            (22, 9),
            (17, 14),
            (19, 21),
            (12, 17),
            (5, 21),
            (7, 14),
            (2, 9),
            (9, 9),
            (12, 2),
        ]),
        Cancel => {
            line(&[(19, 12), (4, 12)]);
            line(&[(11, 5), (4, 12), (11, 19)])
        }
        Delete | ConfirmDelete => {
            line(&[(3, 6), (21, 6)]);
            line(&[(6, 6), (7, 21), (17, 21), (18, 6)]);
            line(&[(9, 6), (9, 3), (15, 3), (15, 6)]);
            line(&[(10, 10), (10, 17)]);
            line(&[(14, 10), (14, 17)])
        }
        Restore | ConfirmRestore => {
            line(&[(3, 4), (3, 10), (9, 10)]);
            line(&[(12, 7), (12, 12), (16, 14)]);
            p.add(Shape::line(
                (0..32)
                    .map(|i| c + Vec2::angled(3.4 + i as f32 * 0.17) * 7.6)
                    .collect(),
                stroke,
            ));
        }
        #[cfg(all(feature = "buddy-plugin-ui", not(target_arch = "wasm32")))]
        Edit => {
            line(&[(3, 21), (4, 16), (18, 2), (22, 6), (8, 20), (3, 21)]);
            line(&[(15, 5), (19, 9)])
        }
        #[cfg(all(feature = "buddy-plugin-ui", not(target_arch = "wasm32")))]
        Target => {
            for rad in [3.3, 7.5] {
                p.circle_stroke(c, rad, stroke);
            }
            for i in 0..4 {
                let v = Vec2::angled(i as f32 * std::f32::consts::FRAC_PI_2);
                p.line_segment([c + v * 5.8, c + v * 9.2], stroke);
            }
        }
        #[cfg(all(feature = "buddy-plugin-ui", not(target_arch = "wasm32")))]
        Extract(_, false) => {
            p.circle_stroke(c, 8.3, stroke);
            line(&[(12, 6), (12, 12), (16, 14)])
        }
        #[cfg(all(feature = "buddy-plugin-ui", not(target_arch = "wasm32")))]
        Extract(_, true) => line(&[
            (5, 22),
            (5, 4),
            (9, 3),
            (16, 5),
            (21, 4),
            (21, 14),
            (16, 15),
            (9, 13),
            (5, 14),
        ]),
        #[cfg(all(feature = "buddy-plugin-ui", not(target_arch = "wasm32")))]
        Share | Replay | FinalBuild => {
            line(&[(8, 11), (16, 6)]);
            line(&[(8, 13), (16, 18)]);
            for (x, y) in [(5., 12.), (19., 5.), (19., 19.)] {
                p.circle_stroke(point(x, y), 2.5, stroke);
            }
        }
        #[cfg(all(feature = "buddy-plugin-ui", not(target_arch = "wasm32")))]
        Device | All => {
            line(&[(2, 4), (20, 4), (20, 17), (2, 17), (2, 4)]);
            line(&[(11, 17), (11, 21)]);
            line(&[(7, 21), (15, 21)]);
            if cmd == All {
                line(&[(16, 9), (23, 9), (23, 21), (16, 21), (16, 9)])
            }
        }
    }
    p.text(
        r.left_center() + vec2(44., 0.),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(17.),
        if danger {
            red
        } else if hot {
            Color32::from_rgb(255, 214, 155)
        } else {
            PAPER
        },
    );
    let submenu = match cmd {
        #[cfg(all(feature = "buddy-plugin-ui", not(target_arch = "wasm32")))]
        Target => true,
        #[cfg(all(feature = "buddy-plugin-ui", not(target_arch = "wasm32")))]
        Share => _record,
        _ => false,
    };
    if submenu {
        p.text(
            r.right_center() - vec2(12., 0.),
            Align2::RIGHT_CENTER,
            "›",
            FontId::proportional(21.),
            gold,
        );
    }
}

#[cfg(all(test, feature = "buddy-plugin-ui", not(target_arch = "wasm32")))]
mod tests;
