use super::*;
use crate::desktop::input::Device;
use eframe::egui::text::{CCursor, CCursorRange};

const ROWS: [&str; 4] = ["1234567890", "qwertyuiop", "asdfghjkl'", "zxcvbnm-._"];
const ACTIONS: [&str; 5] = ["Shift", "Space", "Erase", "Clear", "Done"];

fn replace(name: &mut String, selection: CCursorRange, key: &str) -> CCursorRange {
    let len = name.chars().count();
    let mut start = selection
        .primary
        .index
        .min(selection.secondary.index)
        .min(len);
    let end = selection
        .primary
        .index
        .max(selection.secondary.index)
        .min(len);
    let value = match key {
        "Clear" => {
            name.clear();
            return CCursorRange::one(CCursor::new(0));
        }
        "Erase" => {
            if start == end {
                start = start.saturating_sub(1);
            }
            ""
        }
        "Space" => " ",
        _ => key,
    };
    if len - (end - start) + value.chars().count() > 80 {
        return selection;
    }
    let byte = |index| {
        name.char_indices()
            .nth(index)
            .map_or(name.len(), |(i, _)| i)
    };
    name.replace_range(byte(start)..byte(end), value);
    CCursorRange::one(CCursor::new(start + value.chars().count()))
}

impl Planner {
    pub(super) fn keyboard(&mut self, ui: &mut Ui, input: &Input, device: Device) {
        let first = std::mem::take(&mut self.reveal);
        let pad = device.pad();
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
        if first {
            self.cursor = 10;
        }
        let mut field = TextEdit::singleline(&mut self.draft.name)
            .id_salt("build name")
            .char_limit(80)
            .hint_text("Build name")
            .font(FontId::proportional(22.))
            .desired_width(f32::INFINITY)
            .show(ui);
        if first {
            field.response.request_focus();
            field.state.cursor.set_char_range(Some(CCursorRange::two(
                CCursor::new(0),
                CCursor::new(self.draft.name.chars().count()),
            )));
            field.state.clone().store(ui.ctx(), field.response.id);
        }
        ui.horizontal(|ui| {
            ui.label(small(if pad {
                format!("{ok} · Type    {erase} · Erase    {shift} · Shift    {back} · Cancel")
            } else {
                "Type or tap a key    Enter · Done    Esc · Cancel".into()
            }));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(small(format!("{} / 80", self.draft.name.chars().count())));
            });
        });
        let row = self.cursor / 10;
        let col = self.cursor % 10;
        let next = (row as i32 + input.row).rem_euclid(5) as usize;
        let col = match (row == 4, next == 4) {
            (false, true) => col / 2,
            (true, false) => col * 2,
            _ => col,
        };
        self.cursor = next * 10
            + (col as i32 + input.step).rem_euclid(if next == 4 { 5 } else { 10 }) as usize;
        let mut key = None;
        let height =
            ((ui.available_height() - 5. * ui.spacing().item_spacing.y) / 5.).clamp(28., 60.);
        for r in 0..5 {
            let n = if r == 4 { 5 } else { 10 };
            let w =
                (ui.available_width() - (n - 1) as f32 * ui.spacing().item_spacing.x) / n as f32;
            ui.horizontal(|ui| {
                for c in 0..n {
                    let label = if r == 4 {
                        ACTIONS[c].to_string()
                    } else {
                        let ch = ROWS[r].as_bytes()[c] as char;
                        if self.shift {
                            ch.to_ascii_uppercase()
                        } else {
                            ch
                        }
                        .to_string()
                    };
                    let index = r * 10 + c;
                    let selected = index == self.cursor;
                    let mut button = choice(&label, selected && pad);
                    if (!selected || !pad) && (label == "Done" || label == "Shift" && self.shift) {
                        button = button.stroke(Stroke::new(1_f32, GOLD));
                    }
                    if ui.add_sized([w, height], button).clicked()
                        || (selected && pad && input.accept)
                    {
                        key = Some(label);
                        self.cursor = index;
                    }
                }
            });
        }
        if pad && input.action {
            key = Some("Erase".into());
        }
        if pad && input.star {
            key = Some("Shift".into());
        }
        if !first && !pad && ui.input(|i| i.key_pressed(Key::Enter)) {
            key = Some("Done".into());
        }
        let Some(key) = key else { return };
        if key == "Done" {
            if self.draft.name.trim().is_empty() || self.draft.name.chars().any(char::is_control) {
                self.message = "Enter a build name.".into();
                field.response.request_focus();
            } else {
                field.response.surrender_focus();
                self.original = self.draft.name.clone();
                self.back();
            }
            return;
        }
        self.message.clear();
        if key == "Shift" {
            self.shift = !self.shift;
        } else {
            let range = field.state.cursor.char_range().unwrap_or_else(|| {
                CCursorRange::one(CCursor::new(self.draft.name.chars().count()))
            });
            let cursor = replace(&mut self.draft.name, range, &key);
            field.state.cursor.set_char_range(Some(cursor));
            if key.len() == 1 {
                self.shift = false;
            }
        }
        field.state.store(ui.ctx(), field.response.id);
        field.response.request_focus();
        ui.ctx().request_repaint();
    }
}

#[test]
fn edits_use_character_positions_and_allow_replacement_at_the_limit() {
    let mut name = "Éclair 🐉".to_string();
    let range = replace(&mut name, CCursorRange::one(CCursor::new(8)), "Erase");
    assert_eq!(name, "Éclair ");
    replace(&mut name, range, "Z");
    assert_eq!(name, "Éclair Z");
    name = "a".repeat(80);
    replace(&mut name, CCursorRange::one(CCursor::new(80)), "x");
    assert_eq!(name.chars().count(), 80);
    replace(
        &mut name,
        CCursorRange::two(CCursor::new(80), CCursor::new(0)),
        "Q",
    );
    assert_eq!(name, "Q");
}

#[test]
fn pad_can_replace_correct_and_finish_without_a_physical_keyboard() {
    for size in [vec2(720., 310.), vec2(1280., 660.)] {
        let ctx = Context::default();
        let mut m = Planner::default();
        m.page = Page::Edit;
        m.original = "Old name".into();
        m.draft.name = m.original.clone();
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
        let output = frame(&mut m, Input::default());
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
        assert_eq!(m.draft.name, "Q");
        let _ = frame(&mut m, accept());
        assert_eq!(m.draft.name, "Qq");
        let _ = frame(
            &mut m,
            Input {
                action: true,
                ..Default::default()
            },
        );
        assert_eq!(m.draft.name, "Q");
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
        assert_eq!(m.draft.name, "Q");
        m.go(Page::Rename);
        let _ = frame(&mut m, Input::default());
        let _ = frame(&mut m, accept());
        m.back();
        assert_eq!(m.draft.name, "Q");
    }
}

#[test]
fn pointer_and_typed_text_share_the_selection() {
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
    assert_eq!(m.draft.name, "a");
    let _ = frame(&mut m, vec![Event::Text("bc".into())]);
    assert_eq!(m.draft.name, "abc");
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
    assert_eq!(m.draft.name, "abc");
}
