use super::*;
use Command::*;

type Rows = Vec<(String, Command)>;

fn move_to(index: usize, step: i32, count: usize) -> usize {
    index
        .saturating_add_signed(step as isize)
        .min(count.saturating_sub(1))
}
fn tile(ui: &mut Ui, label: &str, selected: bool, width: f32) -> Response {
    let (r, response) = ui.allocate_exact_size(vec2(width, 34.), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, label));
    let p = ui.painter();
    p.rect_filled(
        r,
        5.,
        if selected {
            Color32::from_rgb(79, 52, 34)
        } else if response.hovered() {
            EDGE
        } else {
            INK
        },
    );
    if selected {
        outline(ui, r);
    }
    let text = p.layout(
        label.into(),
        face(17.),
        if selected { GOLD } else { PAPER },
        f32::INFINITY,
    );
    let at = r.left_center()
        + vec2(
            ((r.width() - text.size().x) * 0.5).max(5.),
            -text.size().y * 0.5,
        );
    p.with_clip_rect(r.shrink(2.).intersect(ui.clip_rect()))
        .galley(at, text, PAPER);
    response.on_hover_cursor(CursorIcon::PointingHand)
}

fn list(
    ui: &mut Ui,
    rows: &Rows,
    layer: &mut Layer,
    input: &Input,
    height: f32,
) -> Option<Command> {
    let mut result = None;
    layer.index = move_to(layer.index, input.row, rows.len());
    ScrollArea::vertical()
        .id_salt(("choices", layer.page as u8, layer.tab))
        .max_height(height)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            for (i, (label, cmd)) in rows.iter().enumerate() {
                let focus = !layer.tabs && layer.index == i;
                let response = tile(ui, label, focus, ui.available_width());
                if focus && (input.row != 0 || !ui.clip_rect().contains_rect(response.rect)) {
                    response.scroll_to_me(None);
                }
                if response.clicked() || (focus && input.accept) {
                    layer.index = i;
                    result = Some(*cmd);
                }
            }
        });
    result
}
fn heading(page: Page) -> &'static str {
    match page {
        Page::Center => "Control Center",
        Page::Actions => "Actions",
        Page::Library => "Library",
        Page::Settings => "Settings",
        Page::Social => "Social",
        Page::Plugins => "Plugin Manager",
        Page::Details => "Details",
        Page::Chat => "Conversation",
        Page::Replies => "Quick replies",
        Page::Help => "Controls",
        Page::Keyboard => "Keyboard",
        Page::Choice => "Choose a value",
        Page::Forget => "Forget device? · Preview",
        Page::Versions => "Versions · Preview",
        Page::ConfirmDelete => "Delete bookmark?",
        Page::ConfirmUpload => "Upload this run to Report Server?",
    }
}

impl App {
    fn menu_rows(&self, ctx: &Context, layer: &Layer) -> Rows {
        use Page::*;
        let mut rows = Vec::new();
        let mut add = |name: &str, cmd| rows.push((name.to_owned(), cmd));
        match layer.page {
            Center => {
                add("Social", Open(Social));
                add("Library", Open(Library));
                add("Plugins", Open(Plugins));
                add("Settings", Open(Settings));
                add("Actions", Open(Actions));
                add("Help", Open(Help));
            }
            Library => {
                add("Run History", Runs);
                add("Saved Games", Saves);
                #[cfg(all(feature = "buddy-plugin-ui", not(target_arch = "wasm32")))]
                if self.tab != Tab::Options && self.can_switch() {
                    add("Choose device", Picker);
                }
                add("Refresh", Refresh);
            }
            Settings => {
                add("General", General);
                if !host_owns_social(ctx) {
                    add("Connections", Connections);
                }
                add("Ravenswatch", Game);
                #[cfg(all(feature = "buddy-plugin-ui", not(target_arch = "wasm32")))]
                if buddy_plugin_api::network_mode(ctx).is_some() {
                    add("Networking in Buddy", Network);
                }
            }
            Actions if self.tab == Tab::Options => {
                if self.section == Section::Game {
                    add("Apply changes", Apply);
                }
                add("Settings sections", Open(Settings));
                add("Library", Open(Library));
            }
            Actions => {
                if let Some(run) = self
                    .records
                    .iter()
                    .find(|r| self.matches(r) && r.save.is_some() == (self.tab == Tab::Saves))
                {
                    if self.tab == Tab::Runs {
                        add(
                            if self.analysis {
                                "Close analysis"
                            } else {
                                "Analysis"
                            },
                            Analysis,
                        );
                        add("Bookmark", Mark);
                        add("Latest event", Latest);
                        if run.frames[run.sample_at(self.cursor, self.cursor_event)]
                            .expanded()
                            .party
                            .len()
                            > 1
                        {
                            add("Switch player", Player);
                        }
                        #[cfg(all(feature = "buddy-plugin-ui", not(target_arch = "wasm32")))]
                        if run.archived
                            && buddy_plugin_api::share::available()
                            && self.share_task.is_none()
                        {
                            add("Share through Buddy", Share);
                        }
                        if run.archived && self.report_enabled {
                            add("Upload report…", Open(ConfirmUpload));
                        }
                    } else if self.src.can_restore() && self.ready && self.pending == 0 {
                        add("Restore…", Restore);
                    }
                    add("Inspect build", Inspect);
                    add(
                        if run.favorite(&self.settings) {
                            "Remove favorite"
                        } else {
                            "Favorite"
                        },
                        Favorite,
                    );
                }
                add("Search", Search);
                add(
                    if self.starred {
                        "Show all"
                    } else {
                        "Favorites only"
                    },
                    Filter,
                );
                add("Library", Open(Library));
            }
            Social => {
                if layer.tab == 1 {
                    add(
                        &format!("{} · This device", self.local_device_name),
                        Open(Details),
                    );
                    #[cfg(all(feature = "buddy-plugin-ui", not(target_arch = "wasm32")))]
                    for id in &self.network.paired {
                        let name = self.device_names.get(id).map_or("Device", String::as_str);
                        add(
                            &format!(
                                "{name} · {}",
                                self.network.presence(&self.friends, id).label()
                            ),
                            Open(Details),
                        );
                    }
                } else {
                    #[cfg(all(feature = "buddy-plugin-ui", not(target_arch = "wasm32")))]
                    for (_, name) in self.friends.platform_profiles.values() {
                        add(name, Open(Chat));
                    }
                    if !self.has_contacts() {
                        add("Example teammate", Open(Chat));
                    }
                }
            }
            Plugins => {
                if layer.tab == 0 {
                    add("Ravenswatch", Open(Details));
                } else {
                    add("Example plugin", Open(Details));
                }
                #[cfg(all(feature = "buddy-plugin-ui", not(target_arch = "wasm32")))]
                if buddy_plugin_api::window_mode(ctx).is_some() && self.can_switch() {
                    add("Open Buddy manager", Games);
                }
            }
            Details => {
                if self.nav.stack.iter().any(|l| l.page == Plugins) {
                    if layer.name == "Ravenswatch" {
                        add("Run History", Runs);
                        add("Ravenswatch settings", Game);
                    }
                    add("Versions", Open(Versions));
                    add(
                        if self.nav.mock_autostart {
                            "Auto-start · On"
                        } else {
                            "Auto-start · Off"
                        },
                        AutoStart,
                    );
                    if layer.name != "Ravenswatch" {
                        add("Install", Preview);
                    }
                } else {
                    add("Rename", Rename);
                    if !layer.name.ends_with(" · This device") {
                        add("Forget device", Open(Forget));
                    }
                }
            }
            Chat => {
                add("Quick replies", Open(Replies));
                add("Write message", Compose);
                add("Shared replays", Preview);
                add("Shared builds", Preview);
            }
            Replies => {
                for msg in [
                    "Ready when you are",
                    "One more run?",
                    "Be right there",
                    "Great game!",
                ] {
                    add(msg, Preview);
                }
            }
            Forget => {
                add("Cancel", Cancel);
                add("Forget · Preview only", Preview);
            }
            Versions => {
                add(
                    concat!("v", env!("CARGO_PKG_VERSION"), " · Installed"),
                    Cancel,
                );
                add("v0.6.0 · Example", Preview);
            }
            ConfirmDelete => {
                add("Cancel", Cancel);
                add("Delete bookmark", RemoveNote);
            }
            ConfirmUpload => {
                add("Cancel", Cancel);
                add("Upload", Upload);
            }
            Choice => {
                if let Some(c) = &self.nav.choice {
                    for (i, name) in c.values.iter().enumerate() {
                        add(
                            &if i == c.current {
                                format!("{name}  ·  Current")
                            } else {
                                name.clone()
                            },
                            Done,
                        );
                    }
                }
            }
            _ => (),
        }
        rows
    }
    fn has_contacts(&self) -> bool {
        #[cfg(all(feature = "buddy-plugin-ui", not(target_arch = "wasm32")))]
        return !self.friends.platform_profiles.is_empty();
        #[cfg(not(all(feature = "buddy-plugin-ui", not(target_arch = "wasm32"))))]
        false
    }

    pub(in crate::desktop::view) fn controller_panel(&mut self, ctx: &Context, input: &Input) {
        let d = self.controls.device;
        let mut layer = self.nav.stack.pop().unwrap();
        let page = layer.page;
        let center = page == Page::Center;
        let bounds = ctx.content_rect().size();
        let roster = matches!(page, Page::Plugins | Page::Social);
        let details = matches!(page, Page::Chat | Page::Details);
        let wide = (roster || details) && bounds.x >= 700.;
        let w = (bounds.x - 56.).min(if center {
            780.
        } else if wide {
            810.
        } else if page == Page::Keyboard {
            580.
        } else {
            490.
        });
        let id = Id::new(("rw-controller", page as u8));
        let mut panel = Modal::new(id).frame(paper(ctx).inner_margin(14).corner_radius(10));
        if center {
            panel =
                panel.area(Modal::default_area(id).anchor(Align2::CENTER_BOTTOM, vec2(0., -8.)));
        }
        let mut cmd = None;
        let mut chosen = String::new();

        let res = panel.show(ctx, |ui| {
            ui.set_width(w);
            ui.spacing_mut().item_spacing = vec2(6., 5.);
            let heading = match page {
                Page::Choice => self
                    .nav
                    .choice
                    .as_ref()
                    .map_or("Value", |c| c.label.as_str()),
                Page::Chat | Page::Details => &layer.name,
                Page::Keyboard if self.nav.stack.iter().any(|l| l.page == Page::Details) => {
                    "Rename · Preview"
                }
                Page::Keyboard if self.nav.note => "Edit bookmark",
                Page::Keyboard if self.nav.stack.iter().any(|l| l.page == Page::Chat) => {
                    "Preview message"
                }
                Page::Keyboard => "Search runs and saves",
                _ => heading(page),
            };
            ui.add(Label::new(title(heading, 23.).color(GOLD)).truncate());
            if roster {
                let tabs = if page == Page::Social {
                    ["Friends", "Devices"]
                } else {
                    ["Installed", "Available"]
                };
                let old = layer.tab;
                layer.tab = move_to(layer.tab, input.tab, 2);
                if input.row < 0 && layer.index == 0 {
                    layer.tabs = true;
                }
                if layer.tabs {
                    layer.tab = move_to(layer.tab, input.step, 2);
                    if input.row > 0 || input.accept {
                        layer.tabs = false;
                        layer.entered = true;
                    }
                }
                ui.horizontal(|ui| {
                    for (i, t) in tabs.iter().enumerate() {
                        let button = ui.add_sized(
                            [(w - 6.) / 2., 30.],
                            Button::new(title(*t, 17.)).selected(i == layer.tab),
                        );
                        if layer.tabs && i == layer.tab {
                            outline(ui, button.rect);
                        }
                        if button.clicked() {
                            layer.tab = i;
                            layer.tabs = false;
                        }
                    }
                });
                if old != layer.tab {
                    layer.index = 0;
                    layer.name.clear();
                }
            }
            if matches!(
                page,
                Page::Social | Page::Plugins | Page::Chat | Page::Replies | Page::Details
            ) {
                ui.label(small(
                    "Preview only · Buddy handles messages, pairing and installation.",
                ));
            }
            let rows = self.menu_rows(ctx, &layer);
            if center {
                let cols = if w >= 600. { 6 } else { 3 };
                layer.index = move_to(
                    layer.index,
                    input.step + input.row * cols as i32,
                    rows.len(),
                );
                for (line, group) in rows.chunks(cols).enumerate() {
                    ui.horizontal(|ui| {
                        for (i, (label, c)) in group.iter().enumerate() {
                            let index = line * cols + i;
                            let selected = layer.index == index;
                            if tile(ui, label, selected, (w + 6.) / cols as f32 - 6.).clicked()
                                || (selected && input.accept)
                            {
                                layer.index = index;
                                cmd = Some(*c);
                            }
                        }
                    });
                }
                self.nav.last_tile = layer.index;
            } else if page == Page::Keyboard {
                if keyboard(ui, &mut layer, &mut self.nav, input, w) {
                    cmd = Some(Done);
                }
            } else if page == Page::Help {
                controls(ui, d);
                if input.accept {
                    cmd = Some(Cancel);
                }
            } else {
                if page == Page::Details && layer.name == "Ravenswatch" {
                    ui.label(format!("Installed   v{}", env!("CARGO_PKG_VERSION")));
                }
                if roster
                    && !layer.name.is_empty()
                    && let Some(index) = rows.iter().position(|(name, _)| name == &layer.name)
                {
                    layer.index = index;
                }
                let height = (bounds.y - 222.).clamp(80., 360.);
                let mut nav_input = Input::default();
                if !layer.tabs && !layer.entered {
                    nav_input.row = input.row;
                    nav_input.accept = input.accept
                        || (roster
                            && input.step > 0
                            && matches!(rows.get(layer.index), Some((_, Open(_)))));
                }
                layer.entered = false;
                if wide {
                    ui.columns(2, |cols| {
                        let (left, right) = cols.split_at_mut(1);
                        let left = &mut left[0];
                        let right = &mut right[0];
                        if roster {
                            cmd = list(left, &rows, &mut layer, &nav_input, height);
                            let name = rows.get(layer.index).map_or("", |r| r.0.as_str());
                            summary(right, name, page, layer.tab);
                        } else {
                            if let Some(parent) = self.nav.stack.last() {
                                summary(left, &layer.name, parent.page, parent.tab);
                            }
                            cmd = list(right, &rows, &mut layer, &nav_input, height);
                        }
                    });
                } else {
                    cmd = list(ui, &rows, &mut layer, &nav_input, height);
                }
                if details && input.step < 0 {
                    cmd = Some(Cancel);
                }
                if let Some((name, _)) = rows.get(layer.index) {
                    chosen = name.clone();
                }
                if matches!(page, Page::Social | Page::Plugins) {
                    layer.name = chosen.clone();
                }
                if matches!(page, Page::Chat | Page::Details | Page::Replies)
                    && !self.nav.preview.is_empty()
                {
                    ui.add(Label::new(RichText::new(&self.nav.preview).color(MINT)).truncate());
                }
            }
            ui.separator();
            let [a, b, ..] = d.labels();
            let help = if page == Page::Keyboard && d.pad() {
                format!(
                    "{}   Delete     {}   Shift     ",
                    d.labels()[2],
                    d.labels()[3]
                )
            } else if roster {
                format!("{}   Tabs     ", d.navigation_labels().0)
            } else {
                String::new()
            };
            ui.label(
                RichText::new(format!("{help}{a}   Select      {b}   Back"))
                    .color(PAPER)
                    .size(14.),
            );
        });
        self.nav.stack.push(layer);
        if res.backdrop_response.clicked() {
            cmd = Some(Cancel);
        }
        if let Some(command) = cmd {
            match command {
                Open(p) => {
                    self.nav.preview.clear();
                    self.nav.push(p);
                    if matches!(p, Page::Chat | Page::Details) {
                        self.nav.stack.last_mut().unwrap().name = chosen;
                    }
                }
                Search => self.nav.edit(&self.search, false),
                Cancel => self.nav.pop(),
                RemoveNote => {
                    if let Some(mut n) = self.note.take() {
                        n.deleted = true;
                        n.text.clear();
                        self.save_note(n);
                    }
                    self.nav.dismiss();
                }
                Compose => self.nav.edit("", false),
                Rename => {
                    let name = self
                        .nav
                        .stack
                        .last()
                        .unwrap()
                        .name
                        .split(" · ")
                        .next()
                        .unwrap_or_default()
                        .to_owned();
                    self.nav.edit(&name, false);
                }
                AutoStart => self.nav.mock_autostart = !self.nav.mock_autostart,
                Preview => {
                    self.nav.preview = format!("Preview · {chosen}");
                    if matches!(page, Page::Replies | Page::Forget | Page::Versions) {
                        self.nav.pop();
                    }
                }
                Done if page == Page::Choice => {
                    let index = self.nav.stack.last().unwrap().index;
                    if let Some(choice) = self.nav.choice.take() {
                        self.commit_choice(ctx, choice, index);
                    }
                    self.nav.dismiss();
                }
                Done => {
                    let draft = std::mem::take(&mut self.nav.draft);
                    if self
                        .nav
                        .stack
                        .iter()
                        .any(|l| matches!(l.page, Page::Chat | Page::Details))
                    {
                        self.nav.preview = format!("Draft · {draft}");
                        self.nav.pop();
                    } else {
                        if self.nav.note {
                            if let Some(n) = &mut self.note {
                                n.text = draft;
                            }
                        } else {
                            self.search = draft;
                        }
                        self.nav.dismiss();
                    }
                }
                c => {
                    self.nav.dismiss();
                    self.nav.pending = Some(c);
                }
            }

            ctx.request_repaint();
        }
    }
}

fn controls(ui: &mut Ui, d: Device) {
    let [a, b, x, y] = d.labels();
    let (tabs, sections) = d.navigation_labels();
    for (key, description) in [
        ("D-pad / LS", "Move · Right opens timeline"),
        (a, "Open / confirm · Latest on timeline"),
        (b, "Back / cancel"),
        (y, "Actions · Bookmark, share, favorite"),
        (x, "Analysis / Restore / Apply"),
        (tabs, "Pages"),
        (sections, "Library / settings tabs"),
        ("Down", "Timeline to Chronicle · Left to inspect"),
        (if d.pad() { d.menu() } else { "F2" }, "Control Center"),
    ] {
        ui.horizontal(|ui| {
            ui.add_sized([118., 21.], Label::new(RichText::new(key).color(GOLD)));
            ui.label(description);
        });
    }
}
const KEYS: [&str; 4] = ["1234567890", "qwertyuiop", "asdfghjkl-", "zxcvbnm.,?"];
fn keyboard(ui: &mut Ui, layer: &mut Layer, nav: &mut Navigation, input: &Input, w: f32) -> bool {
    let limit = if nav.note { 120 } else { 80 };
    let mut done = false;
    let max_chars = (w / 12.) as usize;
    let start = nav.draft.chars().count().saturating_sub(max_chars);
    let tail = nav.draft.chars().skip(start).collect::<String>();
    ui.add_sized(
        [w, 30.],
        Label::new(RichText::new(format!("{tail}▏")).color(PAPER).size(17.)).truncate(),
    );
    let mut index = layer.index;
    if input.row < 0 && index < 10 { /* top edge */
    } else if input.row > 0 && (30..40).contains(&index) {
        index = 40 + index % 10 * 4 / 10;
    } else if input.row < 0 && index >= 40 {
        index = 30 + (index - 40) * 10 / 4;
    } else if index < 40 {
        index = move_to(index, input.row * 10, 40);
    }
    let start = if index >= 40 { 40 } else { index / 10 * 10 };
    index = start + move_to(index - start, input.step, if start == 40 { 4 } else { 10 });
    if input.action {
        nav.draft.pop();
    }
    if input.actions {
        nav.uppercase = !nav.uppercase;
    }
    for (row, line) in KEYS.iter().enumerate() {
        ui.horizontal(|ui| {
            for (i, mut ch) in line.chars().enumerate() {
                if nav.uppercase {
                    ch = ch.to_ascii_uppercase();
                }
                let j = 10 * row + i;
                if tile(ui, &ch.to_string(), index == j, (w + 6.) / 10. - 6.).clicked()
                    || (input.accept && index == j)
                {
                    if nav.draft.chars().count() < limit {
                        nav.draft.push(ch);
                    }
                    index = j;
                }
            }
        });
    }
    ui.horizontal(|ui| {
        for (i, key) in ["Shift", "Space", "Delete", "Done"].iter().enumerate() {
            if tile(ui, key, index == 40 + i, (w + 6.) / 4. - 6.).clicked()
                || (input.accept && index == 40 + i)
            {
                match i {
                    0 => nav.uppercase = !nav.uppercase,
                    1 if nav.draft.chars().count() < limit => nav.draft.push(' '),
                    2 => {
                        nav.draft.pop();
                    }
                    3 => done = true,
                    _ => (),
                }
                index = 40 + i;
            }
        }
    });
    layer.index = index;
    done
}

fn summary(ui: &mut Ui, name: &str, page: Page, tab: usize) {
    Frame::new()
        .fill(INK)
        .corner_radius(6)
        .inner_margin(12)
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.add(Label::new(title(name, 20.).color(GOLD)).truncate());
            ui.add_space(4.);
            let description = match (page, tab) {
                (Page::Social, 0) => "Conversation · Quick replies\nReplays and builds",
                (Page::Social, _) => "Personal device\nPairing is managed in Buddy.",
                _ if name == "Ravenswatch" => concat!(
                    "Installed · ",
                    env!("CARGO_PKG_VERSION"),
                    "\nRun history and saved chapters"
                ),
                _ if name == "Open Buddy manager" => {
                    "Leave the preview to manage your installed games in Buddy."
                }
                _ => "Try the install and version controls without downloading anything.",
            };
            ui.label(RichText::new(description).size(15.).color(PAPER));
        });
}
