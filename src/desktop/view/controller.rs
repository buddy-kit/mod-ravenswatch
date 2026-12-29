//! Local controller experiment. Host-owned operations stay with Buddy.
use super::super::input::Device;
use super::*;
mod panel;

#[derive(Default, Debug, PartialEq, Clone, Copy)]
pub(super) enum Focus {
    #[default]
    Library,
    Timeline,
    Chronicle,
    Build,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Page {
    Center,
    Actions,
    Library,
    Settings,
    Social,
    Plugins,
    Details,
    Chat,
    Replies,
    Help,
    Keyboard,
    Choice,
    ConfirmDelete,
    ConfirmUpload,
    Forget,
    Versions,
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum Command {
    Open(Page),
    Runs,
    Saves,
    Game,
    General,
    Connections,
    Apply,
    Filter,
    Search,
    Refresh,
    Latest,
    Inspect,
    Player,
    Analysis,
    Favorite,
    Mark,
    Restore,
    Upload,
    Done,
    RemoveNote,
    Cancel,
    Preview,
    Rename,
    Compose,
    AutoStart,
    #[cfg(all(feature = "buddy-plugin-ui", not(target_arch = "wasm32")))]
    Picker,
    #[cfg(all(feature = "buddy-plugin-ui", not(target_arch = "wasm32")))]
    Share,
    #[cfg(all(feature = "buddy-plugin-ui", not(target_arch = "wasm32")))]
    Games,
    #[cfg(all(feature = "buddy-plugin-ui", not(target_arch = "wasm32")))]
    Network,
}
struct Layer {
    page: Page,
    index: usize,
    tab: usize,
    name: String,
    tabs: bool,
    entered: bool,
}
#[derive(Default)]
pub(in crate::desktop) struct Navigation {
    pub(super) focus: Focus,
    stack: Vec<Layer>,
    last_tile: usize,
    pending: Option<Command>,
    draft: String,
    note: bool,
    uppercase: bool,
    preview: String,
    mock_autostart: bool,
    choice: Option<Choice>,
    target: Option<(String, u64)>,
    other_page: PageMemory,
}
#[derive(Default)]
struct PageMemory {
    selected: Option<(String, u64)>,
    search: String,
    starred: bool,
    cursor: u64,
    event: Option<usize>,
    analysis: bool,
    player: Option<review::Member>,
    follow: bool,
}

pub(super) struct Choice {
    pub label: String,
    pub values: Vec<String>,
    pub current: usize,
    pub changes: Vec<crate::bridge::preferences::Preferences>,
    pub initial: crate::bridge::preferences::Preferences,
    pub setting: usize,
    pub section: Section,
    pub remote: Option<String>,
}
impl Navigation {
    pub(super) fn pending(&self) -> bool {
        self.pending.is_some()
    }
    pub(super) fn open(&self) -> bool {
        !self.stack.is_empty()
    }
    fn push(&mut self, page: Page) {
        let index = if page == Page::Center {
            self.last_tile
        } else {
            0
        };
        self.stack.push(Layer {
            page,
            index,
            tab: 0,
            name: String::new(),
            tabs: false,
            entered: false,
        });
    }
    pub(super) fn choose(&mut self, choice: Choice) {
        self.push(Page::Choice);
        self.stack.last_mut().unwrap().index = choice.current;
        self.choice = Some(choice);
    }
    fn dismiss(&mut self) {
        self.stack.clear();
        self.choice = None;
        self.draft.clear();
        self.preview.clear();
        self.mock_autostart = false;
    }
    fn pop(&mut self) {
        self.stack.pop();
        if !self.open() {
            self.dismiss();
        }
    }
    fn edit(&mut self, value: &str, note: bool) {
        self.draft = value.into();
        self.uppercase = false;
        self.note = note;
        self.push(Page::Keyboard);
    }
    fn browse(&mut self, raw: &mut Input, saved: bool, analysis: bool) {
        if raw.back {
            if analysis {
                self.focus = Focus::Timeline;
            } else if self.focus != Focus::Library {
                self.focus = match self.focus {
                    Focus::Build if !saved => Focus::Chronicle,
                    Focus::Chronicle => Focus::Timeline,
                    _ => Focus::Library,
                };
                *raw = Input::default();
            }
            return;
        }
        let enter = raw.accept || raw.step > 0;
        match self.focus {
            Focus::Library if enter => {
                self.focus = if saved { Focus::Build } else { Focus::Timeline };
                *raw = Input::default();
            }
            Focus::Library => raw.step = 0,
            Focus::Timeline if analysis => {
                if raw.row != 0 {
                    raw.scroll = -64. * raw.row as f32;
                    raw.row = 0;
                }
            }
            Focus::Timeline => {
                if raw.row < 0 {
                    self.focus = Focus::Library;
                }
                if raw.row > 0 {
                    self.focus = Focus::Chronicle;
                }
                raw.row = 0;
            }
            Focus::Chronicle => {
                if raw.step < 0 {
                    self.focus = Focus::Build;
                }
                raw.step = raw.row;
                raw.row = 0;
            }
            Focus::Build => {
                raw.inspect = [raw.step, raw.row];
                raw.row = 0;
                raw.step = 0;
                raw.accept = false;
            }
        }
    }
}

pub(super) fn outline(ui: &Ui, rect: Rect) {
    ui.painter()
        .rect_stroke(rect, 5., Stroke::new(2_f32, GOLD), StrokeKind::Inside);
}

impl App {
    pub(super) fn swap_library_page(&mut self) {
        use std::mem::swap;
        let old = &mut self.nav.other_page;
        swap(&mut self.selected, &mut old.selected);
        swap(&mut self.search, &mut old.search);
        swap(&mut self.starred, &mut old.starred);
        swap(&mut self.cursor, &mut old.cursor);
        swap(&mut self.cursor_event, &mut old.event);
        swap(&mut self.player, &mut old.player);
        swap(&mut self.analysis, &mut old.analysis);
        swap(&mut self.follow, &mut old.follow);
        self.scroll = true;
    }
    fn commit_choice(&mut self, _ctx: &Context, choice: Choice, index: usize) {
        if choice.setting != self.setting
            || choice.section != self.section
            || choice.remote != self.editor.remote
        {
            return;
        }
        if choice.section == Section::General {
            #[cfg(all(feature = "buddy-plugin-ui", not(target_arch = "wasm32")))]
            if let Some(mut prefs) = buddy_plugin_api::general(_ctx) {
                if self.setting == 0 {
                    prefs.scale_step = index as i8 - 2;
                } else {
                    prefs.prerelease = index == 1;
                }
                buddy_plugin_api::update_general(_ctx, prefs);
            }
        } else if self.editor.draft == choice.initial
            && self.editor.saved.is_some()
            && !self.editor.read_only
            && !self.editor.busy
        {
            self.editor.draft = choice.changes[index];
        } else {
            self.tell("Settings changed. Choose again.");
        }
    }

    fn run_command(&mut self, ctx: &Context, cmd: Command, raw: &mut Input) {
        use Command::*;
        match cmd {
            Runs => self.tab(Tab::Runs),
            Saves => self.tab(Tab::Saves),
            General | Game | Connections => {
                self.tab(Tab::Options);
                self.set_section(
                    ctx,
                    match cmd {
                        Game => Section::Game,
                        Connections => Section::Connections,
                        _ => Section::General,
                    },
                );
            }
            Apply => raw.action = true,
            #[cfg(all(feature = "buddy-plugin-ui", not(target_arch = "wasm32")))]
            Picker => raw.section = 1,
            Filter => self.starred = !self.starred,
            Refresh => self.request(Request::Scan),
            #[cfg(all(feature = "buddy-plugin-ui", not(target_arch = "wasm32")))]
            Games | Network => {
                if cmd == Games {
                    buddy_plugin_api::open_games(ctx)
                } else {
                    buddy_plugin_api::open_network(ctx)
                }
            }
            _ => {
                if self.selected != self.nav.target || !self.records.iter().any(|r| self.matches(r))
                {
                    self.tell("Recording changed. Select it again.");
                    return;
                }
                match cmd {
                    Latest => {
                        self.nav.focus = Focus::Timeline;
                        raw.accept = true;
                    }
                    Inspect => {
                        self.analysis = false;
                        self.nav.focus = Focus::Build;
                    }
                    Player => raw.player = true,
                    Analysis => {
                        self.nav.focus = Focus::Timeline;
                        raw.analysis = true;
                    }
                    Favorite => raw.star = true,
                    Mark => raw.bookmark = true,
                    Restore => raw.action = true,
                    #[cfg(all(feature = "buddy-plugin-ui", not(target_arch = "wasm32")))]
                    Share => raw.share = true,
                    Upload => raw.upload = true,
                    _ => unreachable!(),
                }
            }
        }
    }

    pub(super) fn route_controller(&mut self, ctx: &Context, raw: &mut Input, blocked: bool) {
        if let Some(cmd) = self.nav.pending.take() {
            *raw = Input::default();
            self.run_command(ctx, cmd, raw);
            return;
        }
        if self.nav.open() {
            if raw.menu
                || raw.back
                || (raw.actions && self.nav.stack.last().unwrap().page != Page::Keyboard)
            {
                if raw.menu {
                    self.nav.dismiss()
                } else {
                    self.nav.pop()
                }
                *raw = Input::default();
                ctx.request_repaint();
            }
            return;
        }
        if self.confirm.is_some() || blocked {
            return;
        }
        if let Some(n) = &self.note {
            if self.controls.device.pad() && (raw.action || raw.actions) {
                if raw.action {
                    self.nav.edit(&n.text, true)
                } else {
                    self.nav.push(Page::ConfirmDelete);
                }
                *raw = Input::default();
            }
            return;
        }
        #[cfg(all(feature = "buddy-plugin-ui", not(target_arch = "wasm32")))]
        if self.picker.is_some() {
            if !raw.menu {
                return;
            }
            self.picker = None;
        }
        if raw.menu || raw.actions {
            ctx.memory_mut(|m| m.stop_text_input());
            self.help.close();
            self.nav.target = self.selected.clone();
            self.nav.push(if raw.menu {
                Page::Center
            } else {
                Page::Actions
            });
            *raw = Input::default();
            return;
        }
        if !self.controls.device.pad() {
            if self.controls.device == Device::Mouse {
                self.nav.focus = Focus::Library;
            }
            return;
        }
        if self.help.pinned || self.tab == Tab::Options {
            return;
        }
        if raw.action && self.tab == Tab::Runs && self.selected.is_some() {
            raw.action = false;
            raw.analysis = true;
            self.nav.focus = Focus::Timeline;
        }
        if self.analysis && self.nav.focus == Focus::Library {
            self.nav.focus = Focus::Timeline;
        }
        if self.selected.is_some() {
            self.nav.browse(raw, self.tab == Tab::Saves, self.analysis);
        }
    }

    pub(super) fn controller_prompts(&mut self, ctx: &Context) {
        let d = self.controls.device;
        if !d.pad() || self.nav.open() || self.note.is_some() || self.confirm.is_some() {
            return;
        }
        let [a, b, x, y] = d.labels();
        let hint = if self.tab == Tab::Options {
            format!("{a} Select    {b} Back")
        } else {
            match self.nav.focus {
                _ if self.selected.is_none() => format!("{a} Select    {b} Back"),
                Focus::Library if self.tab == Tab::Saves => format!("{a} Inspect    {b} Back"),
                Focus::Library => format!("{a} Timeline    {x} Analysis"),
                Focus::Timeline if self.analysis => {
                    format!("Analysis    Left / Right · Event    {b} Back")
                }
                Focus::Timeline => {
                    format!("Timeline    {a} Latest    Down · Chronicle    {b} Back")
                }
                Focus::Chronicle => format!("Chronicle    Left · Build    {b} Back"),
                Focus::Build => format!("Inspect build    {b} Back"),
            }
        };
        TopBottomPanel::bottom("controller-hints")
            .frame(
                Frame::new()
                    .fill(INK)
                    .inner_margin(Margin::symmetric(12, 4)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let key = self.texture(ui, "", d.sheet());
                    let glyphs = self.textures.get(&key).map(|t| t.id());
                    for (cell, label, fallback) in
                        [(16, "Control Center", d.menu()), (3, "Actions", y)]
                    {
                        if cell == 3 {
                            ui.separator();
                        }
                        if let Some(texture) = glyphs {
                            let (area, _) =
                                ui.allocate_exact_size(Vec2::splat(22.), Sense::hover());
                            commands::draw_cell(ui.painter(), texture, area.center(), cell, 24.);
                        } else {
                            ui.label(RichText::new(fallback).size(14.).color(GOLD));
                        }
                        ui.label(RichText::new(label).size(14.).color(PAPER));
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.add(Label::new(RichText::new(hint).color(DUST).size(14.)).truncate());
                    });
                });
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn app() -> App {
        let (send, _) = std::sync::mpsc::channel();
        let (_, recv) = std::sync::mpsc::channel();
        let mut app = App::with_channels_mode(
            false,
            Source {
                root: Default::default(),
                local: false,
                all_devices: false,
                peer: None,
            },
            Default::default(),
            Default::default(),
            send,
            recv,
            true,
        );
        app.controls.device = Device::Xbox;
        app
    }
    fn frame(ctx: &Context, app: &mut App, size: Vec2, mut raw: Input) {
        let _ = ctx.run(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                ..Default::default()
            },
            |ctx| {
                if ctx.current_pass_index() == 0 {
                    app.route_controller(ctx, &mut raw, false);
                } else {
                    raw = Input::default();
                }
                if app.nav.open() {
                    app.controller_panel(ctx, &raw);
                }
            },
        );
    }
    #[test]
    fn center_preserves_cursor_and_does_not_send_preview_messages() {
        for size in [
            vec2(640., 480.),
            vec2(720., 412.),
            vec2(1280., 800.),
            vec2(1920., 1080.),
        ] {
            let mut app = app();
            app.cursor = 25300;
            app.follow = false;
            app.nav.focus = Focus::Timeline;
            let ctx = Context::default();
            style(&ctx);
            let press = |app: &mut App, input: Input| frame(&ctx, app, size, input);
            press(
                &mut app,
                Input {
                    menu: true,
                    ..Default::default()
                },
            );
            for page in [Page::Center, Page::Social, Page::Chat, Page::Replies] {
                assert_eq!(app.nav.stack.last().unwrap().page, page);
                press(
                    &mut app,
                    Input {
                        accept: true,
                        ..Default::default()
                    },
                );
            }
            assert!(app.nav.preview.starts_with("Preview"));
            press(
                &mut app,
                Input {
                    back: true,
                    ..Default::default()
                },
            );
            press(
                &mut app,
                Input {
                    tab: 1,
                    ..Default::default()
                },
            );
            assert_eq!(app.nav.stack.last().unwrap().tab, 1);
            press(
                &mut app,
                Input {
                    step: 1,
                    ..Default::default()
                },
            );
            assert_eq!(app.nav.stack.last().unwrap().page, Page::Details);
            press(
                &mut app,
                Input {
                    menu: true,
                    ..Default::default()
                },
            );
            assert!(!app.nav.open() && !app.nav.pending());
            assert_eq!(app.cursor, 25300);
            assert_eq!(app.nav.focus, Focus::Timeline);
        }
    }

    #[test]
    fn plugin_preview_exits_at_same_tile_and_keyboard_cancels() {
        let ctx = Context::default();
        style(&ctx);
        let mut app = app();
        let mut press = |input| frame(&ctx, &mut app, vec2(1280., 800.), input);
        press(Input {
            menu: true,
            ..Default::default()
        });
        for _ in 0..2 {
            press(Input {
                step: 1,
                ..Default::default()
            });
        }
        press(Input {
            accept: true,
            ..Default::default()
        });
        press(Input {
            accept: true,
            ..Default::default()
        });
        for _ in 0..2 {
            press(Input {
                back: true,
                ..Default::default()
            });
        }
        assert_eq!(app.nav.stack.last().unwrap().index, 2);
        app.nav.dismiss();
        app.search = "keep".into();
        app.nav.edit("keep", false);
        frame(
            &ctx,
            &mut app,
            vec2(720., 412.),
            Input {
                accept: true,
                ..Default::default()
            },
        );
        assert_eq!(app.nav.draft, "keep1");
        frame(
            &ctx,
            &mut app,
            vec2(720., 412.),
            Input {
                back: true,
                ..Default::default()
            },
        );
        assert_eq!(app.search, "keep");
        assert!(!app.nav.open());
    }

    #[test]
    fn page_switch_remembers_run_event_and_search() {
        let mut app = app();
        app.selected = Some(("sample".into(), 4));
        app.cursor = 377;
        app.cursor_event = Some(2);
        app.search = "Hero".into();
        app.tab(Tab::Saves);
        assert!(app.search.is_empty() && app.selected.is_none());
        app.tab(Tab::Options);
        app.tab(Tab::Runs);
        assert_eq!(app.search, "Hero");
        assert_eq!(app.selected, Some(("sample".into(), 4)));
        assert_eq!((app.cursor, app.cursor_event), (377, Some(2)));
    }

    #[test]
    fn a_direction_moves_only_the_active_section() {
        let mut nav = Navigation::default();
        let mut step = |row, step| {
            let mut i = Input {
                row,
                step,
                ..Default::default()
            };
            nav.browse(&mut i, false, false);
            (nav.focus, i.row, i.step, i.inspect)
        };
        assert_eq!(step(0, 1), (Focus::Timeline, 0, 0, [0, 0]));
        assert_eq!(step(0, -1), (Focus::Timeline, 0, -1, [0, 0]));
        assert_eq!(step(1, 0), (Focus::Chronicle, 0, 0, [0, 0]));
        assert_eq!(step(-1, 0), (Focus::Chronicle, 0, -1, [0, 0]));
        assert_eq!(step(0, -1), (Focus::Build, 0, 0, [0, 0]));
        assert_eq!(step(1, 0), (Focus::Build, 0, 0, [0, 1]));
    }
}
