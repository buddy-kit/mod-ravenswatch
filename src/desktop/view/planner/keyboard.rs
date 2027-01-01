use super::*;
use crate::desktop::input::Device;
use buddy_widgets::keyboard::Pad;

impl Planner {
    pub(super) fn keyboard(&mut self, ui: &mut Ui, input: &Input, device: Device) {
        let [ok, back, erase, shift] = device.labels();
        let width = ui.available_width().min(860.);
        ui.add_space(((ui.available_height() - 425.) * 0.25).max(0.));
        let mut area = ui.available_rect_before_wrap();
        area = area.shrink2(vec2((area.width() - width) * 0.5, 0.));
        let ui = &mut ui.new_child(
            UiBuilder::new()
                .max_rect(area)
                .layout(Layout::top_down(Align::Min)),
        );
        let pad = device.pad().then_some(Pad {
            horizontal: input.step,
            vertical: input.row,
            select: input.accept,
            erase: input.action,
            shift: input.star,
        });
        ui.horizontal(|ui| {
            ui.label(small(if pad.is_some() {
                format!("{ok} · Type    {erase} · Erase    {shift} · Shift    {back} · Cancel")
            } else {
                "Type or tap a key    Enter · Done    Esc · Cancel".into()
            }));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(small(format!("{} / 80", self.draft.name.chars().count())));
            });
        });
        ui.visuals_mut().hyperlink_color = GOLD;
        ui.visuals_mut().selection.bg_fill = Color32::from_rgb(79, 54, 39);
        if self
            .keyboard
            .show(ui, &mut self.draft.name, "Build name", 80, "Done", pad)
        {
            if self.draft.name.trim().is_empty() || self.draft.name.chars().any(char::is_control) {
                self.message = "Enter a build name.".into();
            } else {
                self.original = self.draft.name.clone();
                self.back();
            }
        } else if !self.draft.name.trim().is_empty() {
            self.message.clear();
        }
    }
}

#[test]
fn pad_appends_corrects_and_preserves_the_last_accepted_name() {
    for size in [vec2(720., 310.), vec2(1280., 660.)] {
        let ctx = Context::default();
        let mut m = Planner::default();
        m.page = Page::Edit;
        m.cursor = 1;
        m.draft.name = "Beowulf · ".into();
        m.go(Page::Rename);
        let frame = |m: &mut Planner, mut input: Input| {
            ctx.run(
                eframe::egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                    ..Default::default()
                },
                |ctx| {
                    CentralPanel::default().show(ctx, |ui| m.keyboard(ui, &input, Device::Xbox));
                    input = Input::default();
                },
            )
        };
        let output = frame(
            &mut m,
            Input {
                accept: true,
                ..Default::default()
            },
        );
        assert_eq!(m.draft.name, "Beowulf · ");
        assert!(output.shapes.iter().any(|s|matches!(&s.shape,Shape::Text(t) if t.galley.text()=="Done" && s.clip_rect.contains(t.pos+t.galley.size()))));
        let accept = || Input {
            accept: true,
            ..Default::default()
        };
        let _ = frame(
            &mut m,
            Input {
                star: true,
                ..Default::default()
            },
        );
        let _ = frame(&mut m, accept());
        assert_eq!(m.draft.name, "Beowulf · Q");
        let _ = frame(&mut m, accept());
        assert_eq!(m.draft.name, "Beowulf · Qq");
        let _ = frame(
            &mut m,
            Input {
                action: true,
                ..Default::default()
            },
        );
        assert_eq!(m.draft.name, "Beowulf · Q");
        for (row, step) in [(-1, 0), (-1, 0), (0, -1)] {
            let _ = frame(
                &mut m,
                Input {
                    row,
                    step,
                    ..Default::default()
                },
            );
        }
        let _ = frame(&mut m, accept());
        assert_eq!(m.page, Page::Edit);
        assert_eq!(m.cursor, 1);
        assert_eq!(m.draft.name, "Beowulf · Q");
        m.go(Page::Rename);
        let _ = frame(&mut m, Input::default());
        let _ = frame(&mut m, accept());
        assert_eq!(m.draft.name, "Beowulf · Qq");
        m.back();
        assert_eq!((m.page, m.cursor), (Page::Edit, 1));
        assert_eq!(m.draft.name, "Beowulf · Q");
    }
}

#[test]
fn pointer_and_typed_text_append_to_the_same_draft() {
    let ctx = Context::default();
    let mut m = Planner::default();
    m.page = Page::Edit;
    m.draft.name = "Auto name".into();
    m.go(Page::Rename);
    let frame = |m: &mut Planner, events| {
        ctx.run(
            eframe::egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280., 660.))),
                events,
                ..Default::default()
            },
            |ctx| {
                CentralPanel::default()
                    .show(ctx, |ui| m.keyboard(ui, &Input::default(), Device::Mouse));
            },
        )
    };
    let out = frame(&mut m, vec![]);
    let pos = out
        .shapes
        .into_iter()
        .find_map(|s| match s.shape {
            Shape::Text(t) if t.galley.text() == "a" => Some(t.pos + t.galley.size() * 0.5),
            _ => None,
        })
        .unwrap();
    for pressed in [true, false] {
        let _ = frame(
            &mut m,
            vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Default::default(),
                },
            ],
        );
    }
    assert_eq!(m.draft.name, "Auto namea");
    let _ = frame(&mut m, vec![Event::Text("bc".into())]);
    assert_eq!(m.draft.name, "Auto nameabc");
    let _ = frame(
        &mut m,
        vec![Event::Key {
            key: Key::Enter,
            physical_key: Some(Key::Enter),
            pressed: true,
            repeat: false,
            modifiers: Default::default(),
        }],
    );
    assert_eq!(m.page, Page::Edit);
    assert_eq!(m.draft.name, "Auto nameabc");
}

#[test]
fn pad_can_edit_in_place_and_recover_from_a_blank_name() {
    let ctx = Context::default();
    let mut m = Planner {
        page: Page::Edit,
        ..Default::default()
    };
    m.draft.name = "Beowulf II".into();
    m.go(Page::Rename);
    let frame = |m: &mut Planner, row, step, accept| {
        let mut input = Input {
            row,
            step,
            accept,
            ..Default::default()
        };
        let _ = ctx.run(Default::default(), |ctx| {
            CentralPanel::default().show(ctx, |ui| m.keyboard(ui, &input, Device::Xbox));
            input = Input::default();
        });
    };
    let choose = |m: &mut Planner| frame(m, 0, 0, true);
    frame(&mut m, 0, 0, false);
    // Wrap up from Q to the command row and move the caret before the suffix.
    frame(&mut m, -1, 0, false);
    frame(&mut m, -1, 0, false);
    for _ in 0..2 {
        frame(&mut m, 0, 1, false);
    }
    for _ in 0..3 {
        choose(&mut m);
    }
    frame(&mut m, 0, -1, false);
    choose(&mut m); // Space
    for _ in 0..3 {
        frame(&mut m, 0, 1, false);
    }
    choose(&mut m); // Middle dot
    assert_eq!(m.draft.name, "Beowulf · II");
    for _ in 0..2 {
        frame(&mut m, 0, 1, false);
    }
    choose(&mut m); // Clear
    frame(&mut m, 0, 1, false);
    choose(&mut m); // Done
    assert!(m.draft.name.is_empty());
    assert_eq!(m.page, Page::Rename);
    assert!(!m.message.is_empty());
    frame(&mut m, 1, 0, false);
    choose(&mut m);
    assert_eq!(m.draft.name, "0");
    assert!(m.message.is_empty());
    m.back();
    assert_eq!(m.draft.name, "Beowulf II");
}
