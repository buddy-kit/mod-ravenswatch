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
        let mut tabs = vec![(Section::General, "General")];
        if !host_owns_social(ui.ctx()) {
            tabs.push((Section::Connections, "Connections"));
        }
        tabs.push((Section::Game, "Ravenswatch"));
        let before = self.section;
        let current = tabs.iter().position(|(s, _)| *s == before).unwrap_or(0);
        let next = (current as i32 + input.section).rem_euclid(tabs.len() as i32) as usize;
        self.set_section(ui.ctx(), tabs[next].0);
        let width = ui.available_width().min(660.);
        let (bar, _) = ui.allocate_exact_size(vec2(ui.available_width(), 44.), Sense::hover());
        let device = self.controls.device;
        let mut area = Rect::from_center_size(bar.center(), vec2(width, 40.));
        if device.pad() {
            let texture = self.texture(ui, "", device.sheet());
            let texture = self.textures.get(&texture).map(|t| t.id());
            area = commands::section_keys(ui, area, device, texture);
        }
        let w = area.width() / tabs.len() as f32;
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
            let network = (!host_owns_social(ui.ctx())).then(|| buddy_plugin_api::network_mode(ui.ctx())).flatten();
            let games = if prefs.is_some() {
                2 + usize::from(network.is_some())
            } else {
                0
            };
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
                            "Include beta versions",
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
                        if selected && input.accept && self.controls.device.pad() {
                            let (values,current) = if i==0 {
                                ((-2..=4).map(|step|format!("{}%", 100+step*5)).collect(),(prefs.scale_step.clamp(-2,4)+2) as usize)
                            } else {
                                (vec!["Off".into(),"On".into()], usize::from(prefs.prerelease))
                            };
                            self.nav.choose(controller::Choice {
                                values, current, setting:i, section:self.section, label:name.into(),
                                changes:vec![], initial:self.editor.draft, remote:self.editor.remote.clone()
                            });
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
                            if buddy_plugin_api::general(ui.ctx()) != Some(prefs) {
                                buddy_plugin_api::update_general(ui.ctx(), prefs);
                            }
                        }
                    }
                    if let Some(mode) = network {
                        let selected = self.setting == 2;
                        let button = ui.button(
                            title(format!("Networking  ·  {}", mode.label()), 17.)
                                .color(if selected { GOLD } else { PAPER }),
                        );
                        if selected && input.row != 0 {
                            button.scroll_to_me(None);
                        }
                        if button.clicked() || (selected && input.accept) {
                            buddy_plugin_api::open_network(ui.ctx());
                        }
                    }
                    ui.label(small(match self.setting {
                        0 => "Adjust text and controls. Buddy scales down to fit smaller windows.",
                        1 => "Show early plugin builds alongside stable releases in Manage games.",
                        2 if network.is_some() => {
                            "Choose when Buddy connects to devices and friends."
                        }
                        _ => "Install, update or switch game plugins.",
                    }));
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
            if host_owns_social(ui.ctx()) {
                ui.label(small("Friends and device pairing are managed in the Buddy footer."));
                if let Some(warning) = &self.library_warning {
                    ui.add_space(6.);
                    section(ui, "Library details", None);
                    ui.add(Label::new(warning).wrap().selectable(true));
                }
            }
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
            peer: None,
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

#[cfg(all(feature = "buddy-plugin-ui", not(target_arch = "wasm32")))]
#[test]
fn embedded_settings_never_render_connection_management() {
    let tmp = crate::library::tests::Temp::new();
    let ctx = Context::default();
    let mut fonts = FontDefinitions::default();
    super::add_fonts(&mut fonts);
    ctx.set_fonts(fonts);
    ctx.data_mut(|d| d.insert_temp(Id::new("rw.host.social"), true));
    let mut app = App::new(&ctx, false,
        Source { root: tmp.0.clone(), local: true, all_devices: false, peer: None },
        None, Default::default(), Default::default());
    app.section = Section::General;
    let frame = ctx.run(Default::default(), |ctx| {
        CentralPanel::default().show(ctx, |ui| {
            app.settings_tabs(ui, &Input { section: 1, ..Default::default() });
        });
    });
    assert_eq!(app.section, Section::Game);
    assert!(frame.shapes.iter().all(|shape| !matches!(&shape.shape,
        Shape::Text(t) if t.galley.text() == "Connections")));
    // Existing startup paths may select Connections before the SDK sets the flag.
    app.section = Section::Connections;
    let frame = ctx.run(Default::default(), |ctx| {
        CentralPanel::default().show(ctx, |ui| app.options(ui, &Input::default()));
    });
    assert!(frame.shapes.iter().all(|shape| !matches!(&shape.shape,
        Shape::Text(t) if matches!(t.galley.text(), "+ Add friend" | "+ Add device" | "Device details"))));
}
