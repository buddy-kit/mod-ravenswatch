use super::*;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(in crate::desktop) enum Section {
    General,
    Connections,
    Game,
}

impl App {
    pub(super) fn set_section(&mut self, ctx: &Context, section: Section) {
        if self.section == section {
            return;
        }
        ctx.memory_mut(|m| m.stop_text_input());
        #[cfg(all(feature = "buddy-plugin-ui", not(target_arch = "wasm32")))]
        {
            self.network.confirm = None;
        }
        self.section_focus[self.section as usize] = self.setting;
        self.section = section;
        self.setting = self.section_focus[section as usize];
    }

    pub(super) fn settings_tabs(&mut self, ui: &mut Ui, input: &Input) -> bool {
        let tabs = [
            (Section::General, "General"),
            (Section::Connections, "Connections"),
            (Section::Game, "Ravenswatch"),
        ];
        let before = self.section;
        let next = (before as i32 + input.section).rem_euclid(3) as usize;
        self.set_section(ui.ctx(), tabs[next].0);
        let width = ui.available_width().min(660.);
        let (bar, _) = ui.allocate_exact_size(vec2(ui.available_width(), 44.), Sense::hover());
        let device = self.controls.device;
        let mut area = Rect::from_center_size(bar.center(), vec2(width, 40.));
        if device.pad() {
            let (left, right) = device.bumpers().split_once(" / ").unwrap();
            for (p, hint) in [
                (area.left_center() + vec2(20., 0.), left),
                (area.right_center() - vec2(20., 0.), right),
            ] {
                ui.painter().text(
                    p,
                    Align2::CENTER_CENTER,
                    hint,
                    FontId::proportional(14.),
                    GOLD,
                );
            }
            area = area.shrink2(vec2(40., 0.));
        }
        let w = area.width() / 3.;
        for (i, (tab, name)) in tabs.into_iter().enumerate() {
            let rect =
                Rect::from_min_size(area.min + vec2(w * i as f32, 0.), vec2(w, area.height()))
                    .shrink(2.);
            let active = self.section == tab;
            let response = ui
                .interact(rect, ui.id().with(tab), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand);
            if active || response.hovered() {
                ui.painter()
                    .rect_filled(rect, 6., if active { EDGE } else { PANEL });
            }
            ui.painter().text(
                rect.center(),
                Align2::CENTER_CENTER,
                name,
                face(if w < 130. { 16. } else { 19. }),
                if active { GOLD } else { DUST },
            );
            if active {
                ui.painter().hline(
                    rect.x_range().shrink(10.),
                    rect.bottom(),
                    Stroke::new(2.0_f32, GOLD),
                );
            }
            if response.clicked() {
                self.set_section(ui.ctx(), tab);
            }
        }
        ui.add_space(8.);
        before != self.section
    }

    pub(super) fn general_settings(&mut self, ui: &mut Ui, input: &Input) {
        #[cfg(all(feature = "buddy-plugin-ui", not(target_arch = "wasm32")))]
        if buddy_plugin_api::window_mode(ui.ctx()).is_some() {
            let prefs = buddy_plugin_api::general(ui.ctx());
            let games = if prefs.is_some() { 2 } else { 0 };
            self.setting = self
                .setting
                .saturating_add_signed(input.row as isize)
                .min(games);
            paper(ui.ctx()).show(ui, |ui| {
                section(ui, "Buddy", None);
                if let Some(mut prefs) = prefs {
                    for (i, (name, value)) in [
                        ("Interface scale", format!("{}%", prefs.percent())),
                        (
                            "Preview releases",
                            if prefs.prerelease { "On" } else { "Off" }.into(),
                        ),
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        let selected = self.setting == i;
                        let (row, click) = bridge::value_row(ui, name, value, selected, true);
                        if row.clicked() {
                            self.setting = i;
                        }
                        let step = if selected && input.step != 0 {
                            input.step
                        } else {
                            click
                        };
                        if selected && input.row != 0 {
                            row.scroll_to_me(None);
                        }
                        if step != 0 {
                            self.setting = i;
                            if i == 0 {
                                prefs.scale_step =
                                    (prefs.scale_step.saturating_add(step as i8)).clamp(-2, 4);
                            } else {
                                prefs.prerelease = !prefs.prerelease;
                            }
                            buddy_plugin_api::update_general(ui.ctx(), prefs);
                        }
                    }
                    ui.label(small(
                        "Scale adapts to fit the window. Preview releases include early builds.",
                    ));
                    ui.add_space(12.);
                }
                let selected = self.setting == games;
                let b = ui.button(title("Manage games", 17.).color(if selected {
                    GOLD
                } else {
                    PAPER
                }));
                if selected && input.row != 0 {
                    b.scroll_to_me(None);
                }
                if b.clicked() || (selected && input.accept) {
                    buddy_plugin_api::open_games(ui.ctx());
                }
            });
            ui.add_space(10.);
        }
        let _ = input;
        paper(ui.ctx()).show(ui, |ui| {
            section(ui, "About", None);
            ui.label(format!("Ravenswatch Buddy   {}", env!("CARGO_PKG_VERSION")));
            let device = self.controls.device;
            ui.label(small(format!(
                "{}   Pages      {}   Settings tabs",
                device.labels()[4],
                device.bumpers()
            )));
        });
    }
}

#[test]
fn cycling_settings_keeps_each_focus_and_unapplied_edits() {
    let tmp = crate::library::tests::Temp::new();
    let ctx = Context::default();
    let mut fonts = FontDefinitions::default();
    super::add_fonts(&mut fonts);
    ctx.set_fonts(fonts);
    let mut app = App::new(
        &ctx,
        false,
        Source {
            root: tmp.0.clone(),
            local: true,
            all_devices: false,
        },
        None,
        Default::default(),
        Default::default(),
    );
    app.section = Section::Game;
    app.editor.saved = Some(app.editor.draft);
    app.editor.draft.hide_overlay = !app.editor.draft.hide_overlay;
    let draft = app.editor.draft;
    app.setting = 3;
    for (delta, expected, row) in [
        (1, Section::General, 0),
        (1, Section::Connections, 0),
        (1, Section::Game, 3),
        (-1, Section::Connections, 1),
    ] {
        let _ = ctx.run(Default::default(), |ctx| {
            CentralPanel::default().show(ctx, |ui| {
                app.settings_tabs(
                    ui,
                    &Input {
                        section: delta,
                        ..Default::default()
                    },
                );
            });
        });
        assert_eq!(app.section, expected);
        assert_eq!(app.setting, row);
        assert_eq!(app.editor.draft, draft);
        if app.section == Section::Connections {
            app.setting = 1;
        }
    }
}
