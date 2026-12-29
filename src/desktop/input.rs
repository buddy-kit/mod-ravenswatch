use eframe::egui::{self, Key};
#[cfg(target_os = "macos")]
mod macos;
#[cfg(not(any(windows, target_os = "macos", target_arch = "wasm32")))]
mod sdl;
#[cfg(windows)]
mod xinput;
#[cfg(target_os = "macos")]
use macos::Controller;
#[cfg(not(any(windows, target_os = "macos", target_arch = "wasm32")))]
use sdl::Controller;
use std::time::Duration;
use web_time::Instant;
#[cfg(windows)]
use xinput::Controller;

#[derive(Clone, Copy, PartialEq, Default)]
#[cfg_attr(
    all(windows, not(test)),
    expect(
        dead_code,
        reason = "XInput reports Xbox-style controls for every device"
    )
)]
pub enum Device {
    #[default]
    Mouse,
    Keys,
    Xbox,
    PlayStation,
    DualSense,
    Switch,
}

impl Device {
    pub fn labels(self) -> [&'static str; 4] {
        match self {
            Self::PlayStation | Self::DualSense => ["Cross", "Circle", "Square", "Triangle"],
            Self::Switch => ["A", "B", "Y", "X"],
            Self::Xbox => ["A", "B", "X", "Y"],
            _ => ["Enter", "Esc", "R", "F"],
        }
    }
    pub fn navigation_labels(self) -> (&'static str, &'static str) {
        match self {
            Self::PlayStation | Self::DualSense => ("L1 / R1", "L2 / R2"),
            Self::Switch => ("L / R", "ZL / ZR"),
            Self::Xbox => ("LB / RB", "LT / RT"),
            _ => ("Tab", "PgUp / PgDn"),
        }
    }
    pub fn pad(self) -> bool {
        !matches!(self, Self::Mouse | Self::Keys)
    }
}

#[derive(Default)]
pub struct Input {
    pub inspect: [i32; 2],
    pub row: i32,
    pub scroll: f32,
    pub step: i32,
    pub tab: i32,
    pub section: i32,
    pub accept: bool,
    pub back: bool,
    pub action: bool,
    pub star: bool,
    pub player: bool,
    pub bookmark: bool,
    pub analysis: bool,
    pub help: bool,
    pub menu: bool,
    pub actions: bool,
    #[cfg(all(feature = "buddy-plugin-ui", not(target_arch = "wasm32")))]
    pub share: bool,
    pub upload: bool,
}

impl Input {
    #[cfg(any(test, not(target_arch = "wasm32")))]
    fn shoulders(&mut self, pressed: impl Fn(usize) -> bool, section: i32) {
        self.tab = i32::from(pressed(10)) - i32::from(pressed(9));
        self.section = if self.tab == 0 { section } else { 0 };
    }

    fn navigate(&mut self) {
        if self.row == 0 && self.step == 0 {
            [self.step, self.row] = self.inspect;
        }
        self.inspect = [0, 0];
    }
}

#[test]
fn settings_accept_the_stick_and_prioritize_the_dpad() {
    let mut input = Input {
        inspect: [0, 1],
        ..Default::default()
    };
    input.navigate();
    assert_eq!((input.row, input.step, input.inspect), (1, 0, [0, 0]));
    input.inspect = [-1, 0];
    input.navigate();
    assert_eq!((input.row, input.step), (1, 0));
    input.row = 0;
    input.inspect = [-1, 0];
    input.navigate();
    assert_eq!((input.row, input.step), (0, -1));
}

#[cfg(not(target_arch = "wasm32"))]
struct Sample {
    keys: [bool; 15],
    x: i16,
    y: i16,
    right_y: i16,
    triggers: [i16; 2],
    family: Device,
}

#[cfg(not(target_arch = "wasm32"))]
struct Pad {
    controller: Controller,
    connected: bool,
    held: [bool; 2],
    previous: [bool; 15],
    previous_direction: [i32; 2],
    repeat: Instant,
}
#[cfg(not(target_arch = "wasm32"))]
impl Pad {
    fn new() -> Option<Self> {
        Some(Self {
            controller: Controller::new()?,
            connected: false,
            held: [false; 2],
            previous: [false; 15],
            previous_direction: [0, 0],
            repeat: Instant::now(),
        })
    }

    fn poll(&mut self, device: &mut Device, input: &mut Input, focused: bool) {
        let Some(Sample {
            keys,
            x,
            y,
            right_y,
            triggers,
            family,
        }) = self.controller.sample()
        else {
            self.connected = false;
            if device.pad() {
                *device = Device::Keys;
            }
            self.previous.fill(false);
            self.held.fill(false);
            self.previous_direction = [0, 0];
            return;
        };
        let now = Instant::now();
        self.connected = true;
        let old = self.previous;
        let section = trigger_edges(&mut self.held, triggers);
        self.previous = keys;
        if !focused {
            return;
        }
        let direction = stick_direction(x, y);
        let right = f32::from(right_y) / 32768.;
        if right.abs() > 0.3 {
            input.scroll = -right * 16.;
        }
        let edge = |i: usize| keys[i] && !old[i];
        let fresh = section != 0
            || (0..keys.len()).any(edge)
            || (direction != [0, 0] && self.previous_direction != direction);
        self.previous_direction = direction;
        if direction == [0, 0]
            && input.scroll == 0.
            && !fresh
            && (now < self.repeat || !keys[11..].iter().any(|b| *b))
        {
            return;
        }

        *device = family;
        if !fresh && now < self.repeat {
            return;
        }
        self.repeat = now + Duration::from_millis(if fresh { 320 } else { 95 });
        let delta = |a: usize, b: usize| i32::from(keys[b]) - i32::from(keys[a]);
        input.inspect = direction;
        input.row = delta(11, 12);
        input.step = delta(13, 14);
        input.shoulders(edge, section);
        input.pad_buttons(family, edge);
    }
}
impl Input {
    #[cfg(any(test, not(target_arch = "wasm32")))]
    fn pad_buttons(&mut self, family: Device, edge: impl Fn(usize) -> bool) {
        let input = self;
        let confirm = usize::from(family == Device::Switch);
        input.accept = edge(confirm);
        input.back = edge(1 - confirm);
        input.action = edge(2);
        input.actions = edge(3);
        input.player = edge(4);
        input.menu = edge(6);
        if input.accept || input.action || input.player {
            input.row = 0;
            input.step = 0;
            input.inspect = [0, 0];
            if input.accept {
                input.action = false;
                input.player = false;
            }
        }
        if input.menu || input.back || input.tab != 0 || input.section != 0 || input.actions {
            *input = if input.menu {
                Input {
                    menu: true,
                    ..Default::default()
                }
            } else if input.back {
                Input {
                    back: true,
                    ..Default::default()
                }
            } else if input.actions {
                Input {
                    actions: true,
                    ..Default::default()
                }
            } else {
                Input {
                    tab: input.tab,
                    section: input.section,
                    ..Default::default()
                }
            };
        }
    }
}
#[derive(Default)]
pub struct Controls {
    pub device: Device,
    #[cfg(not(target_arch = "wasm32"))]
    pad: Option<Pad>,
}
impl Controls {
    pub fn polling(&self) -> bool {
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.pad.as_ref().is_some_and(|p| p.connected)
        }
        #[cfg(target_arch = "wasm32")]
        {
            false
        }
    }
    pub fn clear_stale_hover(&self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        // Steam can keep the last cursor position after switching to a controller.
        if self.device != Device::Mouse
            && ctx.input(|i| i.pointer.hover_pos().is_some() && !i.pointer.any_down())
            && !raw.events.iter().any(mouse_event)
        {
            raw.events.push(egui::Event::PointerGone);
        }
    }

    pub fn new() -> Self {
        Self {
            device: Device::Mouse,
            #[cfg(not(target_arch = "wasm32"))]
            pad: Pad::new(),
        }
    }
    pub fn read(&mut self, ctx: &egui::Context, settings: bool) -> Input {
        use egui::Event;
        ctx.input(|i| {
            for event in &i.events {
                match event {
                    e if mouse_event(e) => self.device = Device::Mouse,
                    Event::Key { pressed: true, .. } => self.device = Device::Keys,
                    _ => continue,
                }
            }
        });
        let mut input = Input::default();
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(pad) = &mut self.pad {
            pad.poll(&mut self.device, &mut input, ctx.input(|i| i.focused));
        }
        if self.device.pad() {
            input.navigate();
            if input.row != 0 {
                input.step = 0;
            }
            return input;
        }
        let typing = ctx.wants_keyboard_input();
        ctx.input(|i| {
            let p = |k| i.key_pressed(k);
            let help = i.focused
                && i.events.iter().any(|e| match e {
                    Event::Key {
                        key: Key::F1,
                        pressed: true,
                        repeat: false,
                        ..
                    } => true,
                    Event::Key {
                        key: Key::Questionmark,
                        pressed: true,
                        repeat: false,
                        ..
                    } => !typing,
                    Event::Text(text) => !typing && text == "?",
                    _ => false,
                });
            if typing || !i.focused {
                return Input {
                    back: p(Key::Escape),
                    help,
                    ..Default::default()
                };
            }
            let shortcut = |expected| {
                i.modifiers.is_none()
                    && i.events.iter().any(|e| {
                        matches!(e, Event::Key {
                    key, pressed: true, repeat: false, modifiers, ..
                } if *key == expected && modifiers.is_none())
                    })
            };
            let delta = |a, b| i32::from(p(b)) - i32::from(p(a));
            Input {
                inspect: if settings {
                    [0, 0]
                } else {
                    [delta(Key::A, Key::D), delta(Key::W, Key::S)]
                },
                scroll: 0.,
                row: delta(Key::ArrowUp, Key::ArrowDown),
                step: delta(Key::ArrowLeft, Key::ArrowRight),
                section: delta(Key::PageUp, Key::PageDown),
                tab: if p(Key::Tab) {
                    if i.modifiers.shift { -1 } else { 1 }
                } else {
                    0
                },
                accept: p(Key::Enter),
                back: p(Key::Escape),
                action: p(Key::R),
                star: p(Key::F),
                player: p(Key::P),
                analysis: shortcut(Key::I),
                bookmark: shortcut(Key::M),
                help,
                menu: shortcut(Key::F2),
                actions: shortcut(Key::F3),
                ..Default::default()
            }
        })
    }
}

fn mouse_event(event: &egui::Event) -> bool {
    use egui::Event;
    matches!(
        event,
        Event::PointerMoved(_) | Event::PointerButton { .. } | Event::MouseWheel { .. }
    )
}

#[test]
fn navigation_clears_parked_hover_until_the_mouse_returns() {
    let ctx = egui::Context::default();
    let mut controls = Controls::default();
    let pos = egui::pos2(32., 24.);
    let frame = |controls: &mut Controls, events| {
        let mut raw = egui::RawInput {
            events,
            ..Default::default()
        };
        controls.clear_stale_hover(&ctx, &mut raw);
        let _ = ctx.run(raw, |ctx| {
            controls.read(ctx, false);
        });
        ctx.pointer_hover_pos()
    };
    for device in [
        Device::DualSense,
        Device::Xbox,
        Device::Switch,
        Device::Keys,
    ] {
        assert_eq!(
            frame(&mut controls, vec![egui::Event::PointerMoved(pos)]),
            Some(pos)
        );
        assert!(controls.device == Device::Mouse);
        assert_eq!(frame(&mut controls, vec![]), Some(pos));
        controls.device = device;
        assert_eq!(frame(&mut controls, vec![]), None);
    }
}

fn stick_direction(x: i16, y: i16) -> [i32; 2] {
    if x.unsigned_abs().max(y.unsigned_abs()) < 18500 {
        return [0, 0];
    }
    if x.unsigned_abs() > y.unsigned_abs() {
        [i32::from(x.signum()), 0]
    } else {
        [0, i32::from(y.signum())]
    }
}

#[cfg(test)]
#[test]
fn left_stick_selects_one_grid_direction_and_ignores_drift() {
    assert_eq!(stick_direction(5000, 2000), [0, 0]);
    assert_eq!(stick_direction(-20000, 32767), [0, 1]);
    assert_eq!(stick_direction(i16::MIN, 1000), [-1, 0]);
    assert_eq!(stick_direction(19000, 0), [1, 0]);
    assert_eq!(stick_direction(0, -19000), [0, -1]);
}

#[test]
fn timeline_shortcuts_ignore_repeats_modifiers_and_typing() {
    let press = |key, repeat, modifiers, typing| {
        let ctx = egui::Context::default();
        let mut input = Input::default();
        let event = egui::RawInput {
            events: vec![egui::Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers,
            }],
            ..Default::default()
        };
        // egui derives repeats from keys held across frames.
        if repeat {
            let _ = ctx.run(event.clone(), |_| {});
        }
        let _ = ctx.run(event, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                if typing {
                    ui.text_edit_singleline(&mut String::new()).request_focus();
                }
                input = Controls::default().read(ctx, false);
            });
        });
        (input.analysis, input.bookmark)
    };
    for key in [Key::I, Key::M] {
        assert_eq!(
            press(key, false, egui::Modifiers::NONE, false),
            (key == Key::I, key == Key::M)
        );
        assert_eq!(
            press(key, true, egui::Modifiers::NONE, false),
            (false, false)
        );
        assert_eq!(
            press(key, false, egui::Modifiers::COMMAND, false),
            (false, false)
        );
        assert_eq!(
            press(key, false, egui::Modifiers::NONE, true),
            (false, false)
        );
    }
}

#[test]
fn help_respects_typing_and_key_repeats() {
    let ctx = egui::Context::default();
    let mut controls = Controls::default();
    let f1 = |repeat| egui::Event::Key {
        key: Key::F1,
        physical_key: None,
        pressed: true,
        repeat,
        modifiers: egui::Modifiers::NONE,
    };
    let mut frame = |event, typing| {
        let mut help = false;
        let _ = ctx.run(
            egui::RawInput {
                events: vec![event],
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    if typing {
                        ui.text_edit_singleline(&mut String::new()).request_focus();
                    }
                    help = controls.read(ctx, false).help;
                });
            },
        );
        help
    };
    assert!(frame(egui::Event::Text("?".into()), false));
    assert!(!frame(egui::Event::Text("?".into()), true));
    assert!(frame(f1(false), true));
    assert!(!frame(f1(true), true));
}

#[cfg(any(test, not(target_arch = "wasm32")))]
fn trigger_edges(held: &mut [bool; 2], triggers: [i16; 2]) -> i32 {
    let mut delta = 0;
    for (i, (down, value)) in held.iter_mut().zip(triggers).enumerate() {
        let pressed = value > if *down { 8000 } else { 16000 };
        if pressed && !*down {
            delta += if i == 0 { -1 } else { 1 };
        }
        *down = pressed;
    }
    delta
}

#[test]
fn bumpers_switch_pages_and_triggers_stay_on_the_current_page() {
    let mut held = [false; 2];
    let mut previous = [false; 2];
    for (buttons, triggers, expected) in [
        ([true, false], [0, 0], (-1, 0)),
        ([true, false], [0, 0], (0, 0)),
        ([false, true], [20000, 0], (1, 0)),
        ([false, false], [20000, 0], (0, 0)),
        ([false, false], [0, 20000], (0, 1)),
        ([false, false], [20000, 0], (0, -1)),
        ([true, true], [0, 0], (0, 0)),
    ] {
        let mut input = Input::default();
        input.shoulders(
            |i| buttons[i - 9] && !previous[i - 9],
            trigger_edges(&mut held, triggers),
        );
        assert_eq!((input.tab, input.section), expected);
        previous = buttons;
    }
}

#[test]
fn trigger_navigation_requires_release_before_repeating() {
    let mut held = [false; 2];
    for (sample, expected) in [
        ([0, 20000], 1),
        ([0, 12000], 0),
        ([0, 32000], 0),
        ([0, 0], 0),
        ([20000, 0], -1),
    ] {
        assert_eq!(trigger_edges(&mut held, sample), expected);
    }
}

#[test]
fn pad_shortcuts_do_not_activate_the_destination() {
    for device in [Device::Xbox, Device::DualSense, Device::Switch] {
        let confirm = usize::from(device == Device::Switch);
        for button in [confirm, 1 - confirm, 3, 6] {
            let mut input = Input::default();
            input.pad_buttons(device, |b| b == button);
            assert_eq!(input.accept, button == confirm);
            assert_eq!(input.back, button == 1 - confirm);
            assert_eq!(input.actions, button == 3);
            assert_eq!(input.menu, button == 6);
        }
        let mut simultaneous = Input::default();
        simultaneous.pad_buttons(device, |b| b == confirm || b == 6);
        assert!(simultaneous.menu && !simultaneous.accept);
    }
}
