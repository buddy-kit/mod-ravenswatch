use super::{super::input::Device, *};
use Action::*;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Action {
    Bookmark,
    Analysis,
    Pages,
    Browse,
    #[cfg(all(feature="buddy-plugin-ui",not(target_arch="wasm32")))]
    Builds,
    Events,
    Latest,
    ContextMenu,
    Scroll,
    Inspect,
    Social,
    HelpKey,
    Setting,
    Change,
    Apply,
    Select,
    Devices,
    Back,
}
const SETTINGS: &[Action] = &[
    Pages, Setting, Change, Select, Apply, Scroll, Back,
];
const RUNS: &[Action] = &[Pages, Browse, Events, Latest, Inspect, ContextMenu, Bookmark, Analysis, Scroll];
const SAVES: &[Action] = &[Pages, Browse, Inspect, ContextMenu, Scroll];
fn actions_for(tab: Tab) -> &'static [Action] {
    match tab {
        Tab::Runs => RUNS,
        #[cfg(all(feature="buddy-plugin-ui",not(target_arch="wasm32")))]
        Tab::Builds => &[Pages, Builds, ContextMenu, Change, Select, Back, Scroll],
        Tab::Saves => SAVES,
        Tab::Options => SETTINGS,
    }
}

impl Action {
    fn prompt(self, device: Device, saved: bool) -> (&'static str, &'static str, &'static [usize]) {
        let [a, b, x, y] = device.labels();
        let (pages, sections) = device.navigation_labels();
        let pad = device.pad();
        match self {
            Bookmark => ("Bookmark", "M", &[0]),
            Analysis if pad => ("Toggle analysis", "Press LS", &[19]),
            Analysis => ("Toggle analysis", "I", &[0]),
            Social if pad => ("Social", device.menu(), &[16]),
            Social => ("Social", "F7", &[0]),
            HelpKey if pad => ("Toggle help", "Press RS", &[20]),
            HelpKey => ("Toggle help  (or ?)", "F1", &[0]),
            Inspect if pad => ("Inspect build", "LS", &[8]),
            Inspect => ("Inspect build", "WASD", &[0, 0, 0, 0]),
            Pages => ("Switch page", pages, if pad { &[6, 7] } else { &[20] }),
            #[cfg(all(feature="buddy-plugin-ui",not(target_arch="wasm32")))]
            Builds => ("Browse builds", "Up / Down", if pad { &[10,11] } else { &[8,9] }),
            Browse | Setting => (
                if self == Setting {
                    "Select setting"
                } else if saved {
                    "Browse saves"
                } else {
                    "Browse runs"
                },
                "Up / Down",
                if pad { &[10, 11] } else { &[8, 9] },
            ),
            Events | Change => (
                if self == Change {
                    "Change value"
                } else {
                    "Browse events"
                },
                "Left / Right",
                if pad { &[12, 13] } else { &[10, 11] },
            ),
            Back => ("Back", b, if pad { &[1] } else { &[0] }),
            Select => ("Select", a, if pad { &[0] } else { &[17] }),
            Devices => (
                "Devices",
                sections,
                if pad { &[4, 5] } else { &[12, 13] },
            ),
            Apply => ("Apply", x, if pad { &[2] } else { &[0] }),
            Latest => ("Latest event", a, if pad { &[0] } else { &[17] }),
            ContextMenu if pad => ("Context Menu", y, &[3]),
            ContextMenu => ("Context Menu  (or right-click)", "Y", &[0]),
            Scroll => (
                "Scroll",
                if pad { "RS" } else { "Wheel" },
                if pad { &[9] } else { &[6, 7] },
            ),
        }
    }
}
impl Device {
    fn menu(self) -> &'static str {
        match self {
            Device::PlayStation | Device::DualSense => "Options",
            Device::Switch => "+",
            _ => "Menu",
        }
    }
    pub(super) fn sheet(self) -> &'static str {
        match self {
            Device::PlayStation => "@ButtonsPS4",
            Device::DualSense => "@ButtonsPS5",
            Device::Xbox => "@ButtonsXbox",
            Device::Switch => "@ButtonsSwitch",
            _ => "@ButtonsPC",
        }
    }
}

pub(super) fn draw_cell(p: &Painter, t: TextureId, center: Pos2, cell: usize, size: f32) {
    let uv = Rect::from_min_size(
        pos2((cell % 8) as f32 / 8., (cell / 8) as f32 / 4.),
        vec2(0.125, 0.25),
    )
    .shrink(0.0007);
    p.image(
        t,
        Rect::from_center_size(center, Vec2::splat(size)),
        uv,
        Color32::WHITE,
    );
}

#[test]
fn shoulder_prompts_match_controller_sheets() {
    for (device, bumpers, triggers) in [
        (Device::Xbox, "LB / RB", "LT / RT"),
        (Device::DualSense, "L1 / R1", "L2 / R2"),
        (Device::PlayStation, "L1 / R1", "L2 / R2"),
        (Device::Switch, "L / R", "ZL / ZR"),
    ] {
        let (_, text, glyphs) = Pages.prompt(device, false);
        assert_eq!(text, bumpers);
        assert_eq!(glyphs, &[6, 7]);
        let (_, text, glyphs) = Devices.prompt(device, false);
        assert_eq!(text, triggers);
        assert_eq!(glyphs, &[4, 5]);
    }
}

#[test]
fn keyboard_page_keys_use_the_game_sheet_for_tabs_and_devices() {
    let (_, fallback, cells) = Pages.prompt(Device::Keys, false);
    assert_eq!(fallback, "Tab");
    assert_eq!(cells, &[20]);
    let (_, fallback, cells) = Devices.prompt(Device::Keys, false);
    assert_eq!(fallback, "PgUp / PgDn");
    assert_eq!(cells, &[12, 13]);
}

pub(super) fn keycaps(
    p: &Painter,
    c: Pos2,
    texture: Option<TextureId>,
    device: Device,
    hint: &str,
    keys: &[usize],
) {
    let Some(t) = texture.filter(|_| !keys.is_empty()) else {
        let font = FontId::proportional(13.);
        let width = p.layout_no_wrap(hint.into(), font.clone(), PAPER).size().x + 14.;
        p.rect(
            Rect::from_center_size(c, vec2(width.max(24.), 23.)),
            5.,
            BG,
            Stroke::new(1_f32, EDGE),
            StrokeKind::Inside,
        );
        p.text(c, Align2::CENTER_CENTER, hint, font, GOLD);
        return;
    };
    for (j, cell) in keys.iter().enumerate() {
        let center = c + vec2((j as f32 - (keys.len() - 1) as f32 / 2.) * 26., 0.);
        draw_cell(p, t, center, *cell, 26.);
        if !device.pad() && *cell == 0 {
            let text = if keys.len() > 1 {
                &hint[j..j + 1]
            } else {
                hint
            };
            p.text(
                center,
                Align2::CENTER_CENTER,
                text,
                face(if text.len() > 1 { 11. } else { 15. }),
                PAPER,
            );
        }
    }
}

pub(super) fn help_key(p: &Painter, c: Pos2, device: Device, texture: Option<TextureId>) {
    let (_, label, keys) = HelpKey.prompt(device, false);
    keycaps(p, c, texture, device, label, keys);
}

impl App {
    pub(super) fn help_panel(&mut self, ctx: &Context, button: &Response) {
        let device = self.controls.device;
        let mut close = false;
        let shown = Area::new(Id::new("controls"))
            .order(Order::Foreground)
            .movable(false)
            .pivot(Align2::RIGHT_TOP)
            .fixed_pos(button.rect.right_bottom() + vec2(0., 16.))
            .show(ctx, |ui| {
                paper(ctx)
                    .corner_radius(10)
                    .inner_margin(15)
                    .show(ui, |ui| {
                        ui.set_width(300.);
                        ui.spacing_mut().item_spacing.y = 2.;
                        ui.horizontal(|ui| {
                            ui.label(title("Controls", 22.).color(GOLD));
                            ui.label(small(match self.tab {
                                #[cfg(all(feature="buddy-plugin-ui",not(target_arch="wasm32")))]
                                Tab::Builds => "Builds",
                                Tab::Runs => "Run History",
                                Tab::Saves => "Saved Games",
                                Tab::Options => "Settings",
                            }));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if self.help.pinned {
                                    close = ui
                                        .add(Button::new(RichText::new("×").size(21.)).frame(false))
                                        .on_hover_text("Close controls")
                                        .clicked();
                                }
                            });
                        });
                        let (rule, _) =
                            ui.allocate_exact_size(vec2(ui.available_width(), 13.), Sense::hover());
                        ui.painter().hline(
                            rule.x_range(),
                            rule.center().y,
                            Stroke::new(1_f32, EDGE),
                        );
                        diamond(
                            ui.painter(),
                            rule.right_center() - vec2(4., 0.),
                            3.,
                            EDGE,
                            GOLD,
                        );
                        let texture = self.texture(ui, "", device.sheet());
                        let texture = self.textures.get(&texture).map(|t| t.id());
                        let actions = actions_for(self.tab);
                        for action in actions
                            .iter()
                            .copied()
                            .filter(|action| !device.pad() || *action != Bookmark)
                            .chain((cfg!(feature = "buddy-plugin-ui") && self.tab != Tab::Options).then_some(Devices))
                            .chain((cfg!(feature = "buddy-plugin-ui")).then_some(Social))
                            .chain([HelpKey])
                        {
                            let (mut label, hint, keys) =
                                action.prompt(device, self.tab == Tab::Saves);
                            if action == Scroll && self.tab == Tab::Runs && !self.analysis {
                                label = "Scroll Chronicle";
                            }
                            let (rect, _) = ui.allocate_exact_size(
                                vec2(ui.available_width(), 32.),
                                Sense::hover(),
                            );
                            let p = ui.painter();
                            keycaps(
                                p,
                                rect.left_center() + vec2(52., 0.),
                                if keys.is_empty() { None } else { texture },
                                device,
                                hint,
                                keys,
                            );
                            p.text(
                                rect.left_center() + vec2(123., 0.),
                                Align2::LEFT_CENTER,
                                label,
                                FontId::proportional(15.),
                                PAPER,
                            );
                        }
                    });
            });
        if close || (button.clicked_elsewhere() && shown.response.clicked_elsewhere()) {
            self.help.close();
            ctx.request_repaint();
        }
    }
}

#[test]
fn help_matches_available_commands() {
    let (_, label, cells) = Bookmark.prompt(Device::Keys, false);
    assert_eq!(label, "M");
    assert_eq!(cells, ContextMenu.prompt(Device::Keys, false).2);
    assert_eq!(cells, &[0]);
    assert!(actions_for(Tab::Saves).contains(&ContextMenu));
    assert!(actions_for(Tab::Runs).contains(&ContextMenu));
    assert!(RUNS.contains(&Latest) && !SAVES.contains(&Latest));
    for page in [RUNS, SAVES, SETTINGS] {
        assert!(page.contains(&Pages) && page.contains(&Scroll));
        assert_eq!(page.contains(&Inspect), page != SETTINGS);
    }
    for device in [
        Device::Keys,
        Device::DualSense,
        Device::PlayStation,
        Device::Xbox,
        Device::Switch,
    ] {

        if device.pad() {
            assert_eq!(ContextMenu.prompt(device, false).1, device.labels()[3]);
            assert_eq!(Analysis.prompt(device, false).2, &[19]);
            assert_eq!(HelpKey.prompt(device, false).2, &[20]);
            assert_eq!(Social.prompt(device, false).2, &[16]);
        }
    }
}

#[cfg(all(test, feature = "buddy-plugin-ui", not(target_arch = "wasm32")))]
mod coverage {
    use super::*;
    use crate::desktop::social_prompts::{EXTRA, PAD, PC, SHEETS, strip};

    const INPUTS: [Device; 6] = [
        Device::Keys,
        Device::Mouse,
        Device::PlayStation,
        Device::DualSense,
        Device::Xbox,
        Device::Switch,
    ];

    fn cells(device: Device) -> std::collections::BTreeMap<usize, Vec<String>> {
        let mut used = std::collections::BTreeMap::<usize, Vec<String>>::new();
        for action in RUNS
            .iter()
            .chain(SAVES)
            .chain(SETTINGS)
            .chain(&[Back, Select, Social, HelpKey, Devices])
            .copied()
            .filter(|a| !device.pad() || *a != Bookmark)
        {
            for saved in [true, false] {
                let (_, label, slots) = action.prompt(device, saved);
                assert!(!slots.is_empty() && !label.is_empty(), "{action:?}");
                for &slot in slots {
                    let labels = used.entry(slot).or_default();
                    if !labels.iter().any(|key| key == label) {
                        labels.push(label.to_owned());
                    }
                }
            }
        }
        used
    }

    #[test]
    fn all_prompt_mappings_use_fetchable_sheets_and_known_slots() {
        let catalog = crate::hud::icons::catalog();
        let names = crate::paths::artwork::names();
        for (i, device) in INPUTS.into_iter().enumerate() {
            let sheet = device.sheet();
            assert_eq!(SHEETS[i.saturating_sub(1)], sheet);
            assert!(names.contains(&format!("Ui/{}.png.Texture.dxt", catalog[sheet])));
            let used = cells(device);
            let expected: &[usize] = if device.pad() {
                &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 16, 19, 20]
            } else {
                &[0, 6, 7, 8, 9, 10, 11, 12, 13, 17, 20]
            };
            assert_eq!(
                used.keys().copied().collect::<Vec<_>>(),
                expected,
                "{sheet}"
            );
            for &slot in if device.pad() { PAD } else { PC }
                .iter()
                .chain(if device.pad() { EXTRA } else { &[] })
            {
                assert!(used.contains_key(&(slot as usize)), "{sheet} slot {slot}");
            }
        }
    }

    #[test]
    #[ignore = "requires local game artwork or a complete synced cache"]
    fn verify_local_control_artwork() {
        let cache = crate::paths::current().unwrap().artwork();
        let game = std::env::var_os("RW_BUDDY_GAME_DIR").map(std::path::PathBuf::from);
        let mut icons = crate::hud::icons::Icons::combined(game.into_iter(), &cache);
        let mut errors = Vec::new();
        for device in INPUTS {
            let key = device.sheet();
            let Some((sheet, _)) = icons.get("", key) else {
                errors.push(format!("{key} missing or undecodable"));
                continue;
            };
            if sheet.dimensions() != (1024, 512) {
                errors.push(format!("{key} unexpected size {:?}", sheet.dimensions()));
                continue;
            }
            let used = cells(device);
            for (&slot, labels) in &used {
                let x = slot as u32 % 8 * 128;
                let y = slot as u32 / 8 * 128;
                if slot >= 32
                    || image::imageops::crop_imm(sheet, x, y, 128, 128)
                        .to_image()
                        .pixels()
                        .filter(|pixel| pixel[3] > 32)
                        .count()
                        < 64
                {
                    errors.push(format!("{key} slot {slot} empty for {}", labels.join(", ")));
                }
            }
            if strip(sheet, if device.pad() { PAD } else { PC }).is_none()
                || device.pad() && strip(sheet, EXTRA).is_none()
            {
                errors.push(format!("{key} failed Buddy prompt export"));
            }
            eprintln!("{key} checked {} cells", used.len());
        }
        assert!(errors.is_empty(), "{}", errors.join("\n"));
    }
}
