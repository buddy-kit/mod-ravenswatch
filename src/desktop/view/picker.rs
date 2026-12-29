use super::*;
use network::Presence;

const MANAGE: &str = "manage://";

fn status_label(name: &str, state: Option<Presence>) -> String {
    state.map_or_else(|| name.to_owned(), |s| format!("{name} · {}", s.label()))
}

impl App {
    fn picker_status(&self, key: &str, disabled: bool) -> Option<Presence> {
        if key.is_empty() {
            return Some(Presence::Local);
        }
        let id = key.strip_prefix("peer://")?;
        Some(if disabled {
            Presence::Disabled
        } else {
            self.network.presence(&self.friends, id)
        })
    }

    pub(super) fn device_picker(&mut self, ui: &mut Ui, input: &mut Input) {
        let mut rows = self.libraries();
        let current = rows.iter().position(|row| row.2);
        let text = current.map(|i| rows[i].0.as_str()).unwrap_or_else(|| {
            if self.src.peer.is_some() {
                "Synced device"
            } else {
                "Local folder"
            }
        });
        let disabled = buddy_plugin_api::network_mode(ui.ctx())
            == Some(buddy_plugin_api::NetworkMode::Disabled);
        let status = current.and_then(|i| self.picker_status(&rows[i].1, disabled));
        let width = ui.available_width().clamp(34., 218.);
        let narrow = width < 92.;
        let mut job = text::LayoutJob::simple_singleline(
            if narrow { String::new() } else { text.into() },
            FontId::proportional(15.),
            PAPER,
        );
        job.wrap = text::TextWrapping::truncate_at_width((width - 60.).max(1.));
        let button = Button::new(ui.painter().layout_job(job))
            .truncate()
            .fill(PANEL)
            .stroke(Stroke::new(1_f32, EDGE))
            .corner_radius(17);
        let anchor = ui
            .add_sized([width.max(34.), 34.], button)
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text(format!("{} · Choose device", status_label(text, status)));
        anchor.widget_info(|| {
            WidgetInfo::labeled(WidgetType::Button, true, status_label(text, status))
        });
        if let Some(state) = status.filter(|_| !narrow || width >= 52.) {
            state.paint(ui.painter(), anchor.rect.left_center() + vec2(16., 0.));
        }
        let c = if narrow && (status.is_none() || width < 52.) {
            anchor.rect.center()
        } else {
            anchor.rect.right_center() - vec2(16., 0.)
        };
        ui.painter().line_segment(
            [c - vec2(4., 2.), c + vec2(0., 2.)],
            Stroke::new(1.6_f32, GOLD),
        );
        ui.painter().line_segment(
            [c + vec2(0., 2.), c + vec2(4., -2.)],
            Stroke::new(1.6_f32, GOLD),
        );

        let shortcut = self.tab != Tab::Options && input.section != 0 && input.tab == 0;
        if !self.can_switch()
            || input.back
            || input.tab != 0
            || (anchor.clicked() && self.picker.is_some())
        {
            if self.picker.take().is_some() && input.back {
                *input = Input::default();
            }
            return;
        }
        let opening = self.picker.is_none();
        if opening {
            if !anchor.clicked() && !shortcut {
                return;
            }
            self.help = Default::default();
            ui.ctx().memory_mut(|m| m.stop_text_input());
        }
        if !host_owns_social(ui.ctx()) { rows.push(("Manage devices…".into(), MANAGE.into(), false)); }
        let mut index = rows
            .iter()
            .position(|r| Some(&r.1) == self.picker.as_ref())
            .or(current)
            .unwrap_or_default();
        let movement = [
            input.row,
            input.step,
            input.inspect[1],
            input.inspect[0],
            input.section,
        ]
        .into_iter()
        .find(|&v| v != 0)
        .unwrap_or(0);
        if !opening {
            index = (index as i32 + movement).rem_euclid(rows.len() as i32) as usize;
        }
        let mut pick = (!opening && input.accept).then_some(index);
        *input = Input::default();
        let mut open = true;
        Popup::from_response(&anchor)
            .open_bool(&mut open)
            .align(RectAlign::BOTTOM_END)
            .width(230.)
            .frame(paper(ui.ctx()).corner_radius(10).inner_margin(6))
            .show(|ui| {
                ui.with_layout(Layout::top_down(Align::Min), |ui| {
                    ui.set_width(230.);
                    ScrollArea::vertical().max_height(280.).show(ui, |ui| {
                        for (i, (name, key, active)) in rows.iter().enumerate() {
                            if key == MANAGE {
                                ui.separator();
                            }
                            let (rect, response) = ui.allocate_exact_size(
                                vec2(ui.available_width(), 35.),
                                Sense::click(),
                            );
                            let response = response.on_hover_cursor(CursorIcon::PointingHand);
                            if (opening || movement != 0) && i == index {
                                response.scroll_to_me(None);
                            }
                            if movement == 0
                                && pick.is_none()
                                && response.hovered()
                                && ui.input(|state| state.pointer.delta() != Vec2::ZERO)
                            {
                                index = i;
                            }
                            if i == index {
                                ui.painter().rect_filled(rect, 5., EDGE);
                            }
                            let state = self.picker_status(key, disabled);
                            response.widget_info(|| {
                                WidgetInfo::labeled(
                                    WidgetType::Button,
                                    true,
                                    status_label(name, state),
                                )
                            });
                            if let Some(state) = state {
                                state.paint(ui.painter(), rect.left_center() + vec2(15., 0.));
                            }
                            if *active {
                                let c = rect.right_center() - vec2(15., 0.);
                                ui.painter().line_segment(
                                    [c - vec2(5., 0.), c + vec2(-1., 4.)],
                                    Stroke::new(2_f32, GOLD),
                                );
                                ui.painter().line_segment(
                                    [c + vec2(-1., 4.), c + vec2(6., -4.)],
                                    Stroke::new(2_f32, GOLD),
                                );
                            }
                            let label = RichText::new(name)
                                .color(if *active || key == MANAGE {
                                    GOLD
                                } else {
                                    PAPER
                                })
                                .size(15.);
                            ui.put(
                                rect.shrink2(vec2(29., 0.)),
                                Label::new(label)
                                    .halign(Align::Min)
                                    .truncate()
                                    .selectable(false)
                                    .sense(Sense::hover()),
                            );
                            if response.clicked() {
                                pick = Some(i);
                            }
                        }
                    });
                });
            });
        self.picker = (open && pick.is_none()).then(|| rows[index].1.clone());
        if let Some(i) = pick {
            let (_, value, active) = &rows[i];
            if value == MANAGE {
                if !host_owns_social(ui.ctx()) {
                    self.tab(Tab::Options);
                    self.set_section(ui.ctx(), Section::Connections);
                }
            } else if !active {
                match Source::new(Some(value)) {
                    Ok(src) => self.switch(src),
                    Err(e) => self.tell(e.to_string()),
                }
            }
        }
    }
}

#[test]
fn handheld_picker_keeps_navigation_inside_the_menu() {
    for (width, height) in [
        (760., 520.),
        (1280., 720.),
        (1280., 800.),
        (1920., 1080.),
        (2560., 1440.),
        (3840., 2160.),
    ] {
        check_picker(vec2(width, height));
    }
}

#[cfg(test)]
fn check_picker(size: Vec2) {
    let tmp = crate::library::tests::Temp::new();
    let ctx = Context::default();
    let mut fonts = FontDefinitions::default();
    add_fonts(&mut fonts);
    ctx.set_fonts(fonts);
    let mut app = App::new(
        &ctx,
        false,
        Source {
            root: tmp.0.clone(),
            local: false,
            all_devices: true,
            peer: None,
        },
        None,
        Default::default(),
        Default::default(),
    );
    app.tab = Tab::Saves;
    app.local_device_name = "Local".into();
    let id = "a".repeat(64);
    app.device_names.insert(id.clone(), "Dingo".into());
    app.sources.push(id.clone());
    assert_eq!(app.picker_status(ALL_DEVICES, false), None);
    assert_eq!(app.picker_status(MANAGE, false), None);
    assert_eq!(app.picker_status("", false), Some(Presence::Local));
    let key = format!("peer://{id}");
    assert_eq!(app.picker_status(&key, true), Some(Presence::Disabled));
    assert_eq!(app.picker_status(&key, false), Some(Presence::Unpaired));
    app.network.paired.insert(id.clone());
    app.network.confirmed.insert(id.clone());
    assert_eq!(app.picker_status(&key, false), Some(Presence::Checking));
    let rows = app.libraries();
    assert_eq!(
        rows.iter().any(|r| r.0 == "Local"),
        !cfg!(target_os = "macos")
    );
    assert_eq!(rows.last().unwrap().1, format!("peer://{id}"));
    let other = "b".repeat(64);
    app.device_names.insert(other.clone(), "DINGO".into());
    app.sources.push(other);
    let peers = app.libraries();
    assert!(peers.iter().any(|r| r.0 == "aaaaaaaa · Dingo"));
    assert!(peers.iter().any(|r| r.0 == "bbbbbbbb · DINGO"));
    let render = |app: &mut App, mut input: Input, events| {
        ctx.run(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                events,
                ..Default::default()
            },
            |ctx| { app.header(ctx, None, &mut input); },
        )
    };
    let output = render(&mut app, Input::default(), vec![]);
    let mut tab = None;
    for shape in output.shapes {
        if let Shape::Text(text) = shape.shape {
            assert_ne!(text.galley.text(), "All Devices");
            if text.galley.text() == "Saved Games" {
                tab = Some(text.pos + text.galley.size() * 0.5);
            }
        }
    }
    let pos = tab.expect("Saved Games tab");
    for pressed in [true, false] {
        render(&mut app, Input::default(), vec![
            Event::PointerMoved(pos),
            Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Default::default(),
            },
        ]);
    }
    assert_eq!(app.picker.as_deref(), Some(ALL_DEVICES));
    render(&mut app, Input { back: true, ..Default::default() }, vec![Event::PointerGone]);
    assert!(app.picker.is_none());
    let frame = |app: &mut App, input: Input| {
        render(app, input, vec![]);
    };
    frame(
        &mut app,
        Input {
            section: 1,
            ..Default::default()
        },
    );
    assert_eq!(app.picker.as_deref(), Some(ALL_DEVICES));
    frame(
        &mut app,
        Input {
            row: -1,
            ..Default::default()
        },
    );
    assert_eq!(app.picker.as_deref(), Some(MANAGE));
    frame(
        &mut app,
        Input {
            back: true,
            ..Default::default()
        },
    );
    assert!(app.picker.is_none() && app.tab == Tab::Saves);
    frame(
        &mut app,
        Input {
            section: -1,
            ..Default::default()
        },
    );
    frame(
        &mut app,
        Input {
            inspect: [0, -1],
            ..Default::default()
        },
    );
    frame(
        &mut app,
        Input {
            accept: true,
            ..Default::default()
        },
    );
    assert!(app.tab == Tab::Options && app.section == Section::Connections);
}
