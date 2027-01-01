use super::*;
mod all_targets;
mod destination;
mod editor;
mod effects;
mod gallery;
mod keyboard;
mod preview;
const LIBRARY_ACTIONS: &[&str] = &[
    "+ Create build",
    "Extract from run",
    "Import from chat or Downloads",
];
use crate::{
    Result as Outcome,
    desktop::plugin::{plan, share},
    heroes,
    plans::{self, Goal, Plan},
};
use buddy_plugin_api::build::Build;
use std::path::PathBuf;

#[derive(Default, Clone, Copy, PartialEq, Debug, Hash)]
enum Page {
    #[default]
    Library,
    Targets,
    Heroes,
    Runs,
    Imports,
    Edit,
    Picker,
    Rename,
}
#[derive(Default)]
pub(in crate::desktop) struct Planner {
    destination: destination::Destination,
    batch: all_targets::Batch,
    targets: destination::TargetList,
    page: Page,
    picker: editor::Picker,
    slot_hover: Option<(usize, f64)>,
    inspect: Option<usize>,
    scenario: effects::Scenario,
    parents: Vec<(Page, usize)>,
    cursor: usize,
    saved: Vec<Plan>,
    index: Option<usize>,
    draft: Plan,
    imports: Vec<(String, Plan)>,
    loading: Option<std::thread::JoinHandle<(Vec<(String, Plan)>, usize)>>,
    message: String,
    original: String,
    keyboard: buddy_widgets::keyboard::Keyboard,
    ready: bool,
    refreshed: Option<std::time::Instant>,
    reveal: bool,
}

fn imports() -> (Vec<(String, Plan)>, usize) {
    scan(
        std::env::var_os("BUDDY_DATA_DIR").map(PathBuf::from),
        directories::UserDirs::new().and_then(|u| u.download_dir().map(PathBuf::from)),
    )
}
fn scan(root: Option<PathBuf>, downloads: Option<PathBuf>) -> (Vec<(String, Plan)>, usize) {
    let mut found = vec![];
    let mut skipped = 0;
    let files = |dir: PathBuf| {
        std::fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .take(1000)
    };
    let mut dirs = vec![];
    if let Some(root) = root {
        dirs.push(("Chat", root.join("builds/ravenswatch")));
        for peer in files(root.join("social/chat/downloads")) {
            if !peer.file_type().is_ok_and(|t| t.is_dir()) {
                continue;
            }
            let dir = peer.path().join("ravenswatch");
            if dir.is_symlink() {
                continue;
            }
            for file in files(dir) {
                let path = file.path();
                if path.extension().is_none_or(|x| x != "bin") {
                    continue;
                }
                if let Ok(build) = Build::read(&path, "ravenswatch") {
                    match Plan::import(build) {
                        Ok(p) => found.push(("Chat".into(), p)),
                        Err(_) => skipped += 1,
                    }
                } else if let Ok(run) = share::read_review(&path) {
                    if let Ok(p) = plan::extract(run.last()) {
                        found.push((format!("Replay · {}", run.when.format("%b %d %H:%M")), p));
                    } else {
                        skipped += 1;
                    }
                }
            }
        }
    }
    if let Some(d) = downloads {
        dirs.push(("Downloads", d.to_owned()))
    }
    for (source, dir) in dirs {
        for file in files(dir) {
            let path = file.path();
            if path.extension().is_none_or(|x| x != "buddybuild") {
                continue;
            }
            match Build::read(&path, "ravenswatch")
                .map_err(Into::into)
                .and_then(Plan::import)
            {
                Ok(p) => found.push((source.into(), p)),
                Err(_) => skipped += 1,
            }
        }
    }
    found.sort_by(|a, b| (&a.0, &a.1.name).cmp(&(&b.0, &b.1.name)));
    let mut seen = std::collections::HashSet::new();
    found.retain(|(_, plan)| {
        seen.insert((plan.name.clone(), serde_json::to_string(&plan.goals).ok()))
    });
    (found, skipped)
}

impl Planner {
    pub(super) fn enter(&mut self) {
        if self.ready {
            return;
        }
        match plans::load() {
            Ok(v) => {
                self.saved = v;
                self.refreshed = Some(std::time::Instant::now());
                if !self.saved.is_empty() {
                    self.cursor = LIBRARY_ACTIONS.len();
                }
                self.ready = true
            }
            Err(e) => self.message = format!("Cannot open builds: {e}"),
        }
    }
    fn go(&mut self, page: Page) {
        self.slot_hover = None;
        self.inspect = None;
        if page == Page::Library {
            self.parents.clear();
        } else {
            self.parents.push((self.page, self.cursor));
        }
        if page == Page::Rename {
            self.original = self.draft.name.clone();
            self.keyboard = Default::default();
        }
        if page == Page::Edit {
            self.scenario = Default::default();
        }
        self.page = page;
        self.cursor = 0;
        self.reveal = true;
        self.message.clear()
    }
    fn create(&mut self, hero: &str) {
        self.edit(Plan {
            name: format!("{hero} {}", self.saved.len() + 1),
            goals: plans::Goals {
                hero: hero.into(),
                ..Default::default()
            },
            ..Default::default()
        })
    }
    fn edit(&mut self, p: Plan) {
        self.index = None;
        self.draft = p;
        self.go(Page::Edit)
    }
    fn save_before_targeting(&mut self) -> Outcome<()> {
        // Preserve the local target until its replacement is confirmed.
        if self.draft.active && self.index.is_some_and(|i| self.saved[i] != self.draft) {
            self.index = None;
            self.draft.active = false;
        }
        self.commit(false)?;
        self.index = Some(self.index.unwrap_or(self.saved.len() - 1));
        Ok(())
    }

    fn commit(&mut self, delete: bool) -> Outcome<()> {
        if !self.ready {
            return Err("Library unavailable".into());
        }
        let current = plans::load()?;
        if current != self.saved {
            if let Some(i) = self.index {
                let old = &self.saved[i];
                let same = current.iter().position(|p| p == old || old.sync.is_none() &&
                    Plan { sync: None, ..p.clone() } == *old);
                if let Some(j) = same {
                    self.index = Some(j);
                    self.draft.sync = current[j].sync.clone();
                } else if self.page == Page::Edit && !delete {
                    self.index = None;
                    self.draft.active = false;
                    self.saved = current;
                    return Err("Build changed on another device. Save again to keep a copy.".into());
                } else {
                    self.saved = current;
                    self.go(Page::Library);
                    return Err("Build changed. Choose it again.".into());
                }
            }
            self.saved = current;
        }
        if self.index.is_none() || self.draft.pinned && self.page == Page::Edit {
            self.draft.sync = None;
            self.draft.pinned = false;
        }
        let mut next = self.saved.clone();
        if delete {
            next.remove(self.index.ok_or("No build selected")?);
        } else {
            self.draft.check()?;
            if self.draft.active {
                for p in &mut next {
                    if p.goals.hero == self.draft.goals.hero {
                        p.active = false
                    }
                }
            }
            if let Some(i) = self.index {
                next[i] = self.draft.clone()
            } else {
                next.push(self.draft.clone())
            }
        }
        plans::replace(&self.saved, &next)?;
        self.saved = next;
        self.go(Page::Library);
        if !delete {
            self.cursor = LIBRARY_ACTIONS.len()
                + self
                    .order()
                    .iter()
                    .position(|&i| i == self.index.unwrap_or(self.saved.len() - 1))
                    .unwrap();
            self.message = if self.draft.active {
                format!("Target set for {} on this device", self.draft.goals.hero)
            } else {
                "Build saved".into()
            };
        }
        Ok(())
    }
    fn order(&self) -> Vec<usize> {
        let mut ids: Vec<_> = (0..self.saved.len()).collect();
        ids.sort_by_key(|&i| (!self.saved[i].favorite, !self.saved[i].active));
        ids
    }
    fn back(&mut self) -> bool {
        if self.page == Page::Edit && self.scenario.focus.take().is_some() {
            return false;
        }
        if self.inspect.take().is_some() {
            return false;
        }
        let Some((parent, cursor)) = self.parents.pop() else {
            return true;
        };
        if self.page == Page::Rename {
            self.draft.name = self.original.clone();
        }
        if self.page == Page::Edit {
            self.draft = self
                .index
                .and_then(|i| self.saved.get(i))
                .cloned()
                .unwrap_or_default();
            self.cursor = self.parents.first().map_or(cursor, |p| p.1);
            self.parents.clear();
            self.page = Page::Library;
            self.message.clear();
            self.reveal = true;
            return false;
        }
        self.page = parent;
        self.cursor = cursor;
        self.reveal = true;
        self.message.clear();
        false
    }
}
fn catalog(hero: &str) -> Vec<(&'static str, u8, u64)> {
    let mut list = heroes::plan_catalog()
        .find(|(h, _)| *h == hero)
        .map(|(_, it)| it.collect::<Vec<_>>())
        .unwrap_or_default();
    list.sort_by_key(|&(name, stage, rank)| (stage, rank, name));
    list
}
fn objects() -> Vec<&'static str> {
    let mut list = crate::inventory::CATALOG
        .values()
        .filter(|v| v.rarity != "Powerups" && v.name.is_some())
        .map(|v| v.id.as_str())
        .collect::<Vec<_>>();
    list.sort_by_key(|id| items::name(id));
    list
}
fn choice(label: &str, focus: bool) -> Button<'static> {
    let color = if focus { GOLD } else { PAPER };
    Button::new(RichText::new(label).size(16.).color(color))
        .truncate()
        .fill(if focus {
            Color32::from_rgb(79, 54, 39)
        } else {
            PANEL
        })
        .stroke(Stroke::new(
            if focus { 2_f32 } else { 1_f32 },
            if focus { GOLD } else { EDGE },
        ))
        .corner_radius(7)
        .sense(Sense::click() - Sense::focusable_noninteractive())
}
impl App {
    pub(super) fn plans_ui(&mut self, ui: &mut Ui, input: &Input) {
        let mut model = std::mem::take(&mut self.planner);
        if input.back {
            ui.ctx().memory_mut(|m| m.stop_text_input());
            if model.back() {
                self.tab(Tab::Runs)
            }
        } else if let Err(e) = self.draw_plans(ui, input, &mut model) {
            model.message = e.to_string()
        }
        self.planner = model;
    }
    fn draw_plans(&mut self, ui: &mut Ui, input: &Input, m: &mut Planner) -> Outcome<()> {
        use Page::*;
        if m.loading.is_some() {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(100));
        }
        if m.loading.as_ref().is_some_and(|t| t.is_finished()) {
            let (plans, bad) = m
                .loading
                .take()
                .unwrap()
                .join()
                .map_err(|_| "Could not read imports")?;
            m.imports = plans;
            if m.page == Imports && bad > 0 {
                m.message = format!("Skipped {bad} files without compatible goals")
            }
        }
        if m.page == Library && self.actions.is_none() && m.ready
            && m.refreshed.is_some_and(|t| t.elapsed().as_secs() >= 2)
        {
            m.refreshed = Some(std::time::Instant::now());
            let saved = plans::load()?;
            if saved != m.saved {
                let selected = m.cursor.checked_sub(LIBRARY_ACTIONS.len())
                    .and_then(|i|m.order().get(i).copied()).map(|i|m.saved[i].clone());
                m.saved = saved;
                if let Some(plan) = selected {
                    m.cursor = m.order().iter().position(|&i|m.saved[i]==plan)
                        .map_or(0, |i|i+LIBRARY_ACTIONS.len());
                }
            }
        }
        let page = m.page;
        let order = m.order();
        let runs: Vec<_> = self
            .records
            .iter()
            .filter(|r| page == Runs && r.save.is_none() && !r.frames.is_empty())
            .cloned()
            .collect();
        let mut labels = vec![];
        let mut exit = false;
        ui.horizontal(|ui| {
            if page != Library {
                exit = ui.button("‹ Back").clicked()
            }
            ui.label(
                title(
                    match page {
                        Library => "Builds",
                        Heroes => "Choose a hero",
                        Targets => "Target on all devices",
                        Runs => "Extract from a run",
                        Imports => "Imported builds & replays",
                        Edit => "Edit build",
                        Picker => m.picker.heading(),
                        Rename => "Name your build",
                    },
                    26.,
                )
                .color(GOLD),
            );
        });
        if exit {
            m.back();
            return Ok(());
        }
        if !m.message.is_empty() {
            ui.label(RichText::new(&m.message).color(GOLD));
        }
        if !m.ready {
            return Ok(());
        }
        let local = self.src.local && !cfg!(target_os = "macos");
        let peer = self.src.peer.clone();
        let remote = peer.as_deref();
        if page == Library
            && let Some(id) = remote
        {
            m.targets.poll(ui, id, &m.saved);
        } else {
            m.targets = Default::default();
        }
        if page == Edit
            || (page == Library && m.destination.show_result() && self.actions.is_none())
        {
            if let Some(id) = remote {
                let name = self
                    .device_names
                    .get(id)
                    .map(String::as_str)
                    .unwrap_or("Selected device");
                m.destination.poll(ui, id, name, &m.draft.goals.hero);
            } else if !local {
                ui.label(small("Review all gaming devices before applying a target."));
            } else {
                ui.label(small("Target destination · This device"));
            }
        } else if self.actions.is_none() {
            m.destination = Default::default();
        }
        if page == Targets {
            return self.target_panel(ui, input, m);
        }
        if page == Edit {
            let width = ui.available_width();
            let [mut left, mut right] = gallery::panes(
                ui,
                width - (width * 0.34).clamp(314., 520.).min(width * 0.43),
            );
            let idle = Input::default();
            let focused = m.scenario.focus.is_some();
            self.edit_slots(&mut left, if focused { &idle } else { input }, m)?;
            if m.page == Edit {
                self.effect_cards(&mut right, if focused { input } else { &idle }, m);
            }
            return Ok(());
        }
        if page == Picker {
            self.pick_slot(ui, input, m);
            return Ok(());
        }
        let hint = match page {
            Heroes if matches!(m.parents.last(), Some((Edit, _))) => {
                "Changing hero clears talents and targeting. Magical objects stay."
            }
            Library | Heroes => "",
            Imports if m.loading.is_some() => "Reading chat and Downloads…",
            Imports if m.imports.is_empty() => {
                "Import a card in Social or put a .buddybuild file in Downloads."
            }
            Imports => "Choose a build or a downloaded replay to save a local copy.",
            Runs => "Uses the final recorded build from the selected library.",
            Rename => "",
            _ => "An active target replaces the previous target for this hero.",
        };
        if !hint.is_empty() {
            ui.label(small(hint));
        }
        if page == Rename {
            m.keyboard(ui, input, self.controls.device);
            return Ok(());
        }
        let fixed: &[&str] = match page {
            Library => LIBRARY_ACTIONS,
            _ => &[],
        };
        labels.extend(fixed.iter().map(|s| s.to_string()));
        match page {
            Library => labels.extend(order.iter().map(|&i| m.saved[i].name.clone())),
            Heroes => labels.extend(heroes::plan_catalog().map(|(h, _)| h.into())),
            Runs => labels.extend(runs.iter().map(|r| {
                format!(
                    "{} · {} · {}",
                    hero(r.last()),
                    r.when.format("%b %d %H:%M"),
                    r.result
                )
            })),
            Imports => labels.extend(
                m.imports
                    .iter()
                    .map(|(src, p)| format!("{src} · {}", p.name)),
            ),
            _ => {}
        }
        if labels.is_empty() {
            ui.label("No entries available");
            return Ok(());
        }
        let mut preview = None;
        let mut select = input.accept;
        if page == Heroes {
            select = self.hero_gallery(ui, m, input, &labels);
        } else {
            let last = labels.len() - 1;
            let reveal = std::mem::take(&mut m.reveal);
            let inspecting = m.inspect.is_some();
            if inspecting {
                select = false;
            } else {
                m.cursor = (m.cursor as i32 + input.row).rem_euclid(labels.len() as i32) as usize;
            }
            let width = (ui.available_width() * 0.26).clamp(265., 360.);
            let mut cols = gallery::split(ui, width);
            {
                ScrollArea::vertical()
                    .id_salt(("choices", page))
                    .show(&mut cols[0], |ui| {
                        for (i, label) in labels.iter().enumerate() {
                            let focus = !inspecting && i == m.cursor;
                            let hit = if page == Library && i >= LIBRARY_ACTIONS.len() {
                                if i == LIBRARY_ACTIONS.len() {
                                    ui.add_space(6.);
                                    gallery::heading(ui, "Saved builds", order.len().to_string());
                                }
                                let plan = &m.saved[order[i - LIBRARY_ACTIONS.len()]];
                                self.plan_card(
                                    ui,
                                    plan,
                                    focus,
                                    m.targets.active(plan, local, remote),
                                )
                            } else {
                                let button = choice(label, focus);
                                ui.add_sized([ui.available_width(), 40.], button)
                                    .on_hover_text(label)
                            };
                            if page == Library
                                && i >= LIBRARY_ACTIONS.len()
                                && (hit.secondary_clicked() || (focus && input.menu))
                            {
                                m.inspect = None;
                                m.cursor = i;
                                m.index = Some(order[i - LIBRARY_ACTIONS.len()]);
                                m.draft = m.saved[m.index.unwrap()].clone();
                                self.actions =
                                    Some(actions::Menu::build(hit.rect, m.draft.favorite));
                                select = false;
                            } else if hit.clicked() {
                                m.cursor = i;
                                select = true;
                            }
                            if focus && (reveal || input.row != 0) {
                                hit.scroll_to_me(None)
                            }
                        }
                    });
                let i = m.cursor.min(last);
                preview = match page {
                    Library if i >= LIBRARY_ACTIONS.len() => {
                        Some(m.saved[order[i - LIBRARY_ACTIONS.len()]].clone())
                    }
                    Runs => plan::extract(runs[i].last()).ok(),
                    Imports => Some(m.imports[i].1.clone()),
                    Heroes => None,
                    Library => None,
                    _ => Some(m.draft.clone()),
                };
                let pane = &mut cols[1];
                let preview_scroll = ScrollArea::vertical()
                    .id_salt(("preview", page))
                    .auto_shrink([false, false]);
                preview_scroll.show(pane, |ui| {
                    if input.scroll != 0. {
                        ui.scroll_with_delta(vec2(0., input.scroll))
                    }
                    let Some(p) = preview.as_ref() else {
                        let (heading, copy) = match page {
                            Library if i == 0 => (
                                "Start with a hero",
                                "Pick talents and objects for your next run.",
                            ),
                            Library if i == 1 => (
                                "Keep a favorite run",
                                "Copy the final talents and objects from a run.",
                            ),
                            Library => (
                                "Bring in a build",
                                "Import from Social or save a .buddybuild in Downloads.",
                            ),
                            Heroes => (
                                heroes::plan_catalog().nth(i).unwrap().0,
                                "Select to start a new build.",
                            ),
                            _ => ("No compatible build", "No known goals in this recording."),
                        };
                        ui.label(title(heading, 23.).color(GOLD));
                        ui.label(copy);
                        if page == Library && i == 0 {
                            ui.add_space(12.);
                            let heroes: Vec<String> =
                                heroes::plan_catalog().map(|(h, _)| h.into()).collect();
                            let mut gallery = Planner::default();
                            if self.hero_gallery(ui, &mut gallery, &Input::default(), &heroes) {
                                m.create(&heroes[gallery.cursor]);
                            }
                        }
                        return;
                    };
                    let mut shown = p.clone();
                    if page == Library {
                        shown.active = m.targets.active(p, local, remote);
                    } else if !local {
                        shown.active = false;
                    }
                    self.plan_preview(ui, &shown, &mut m.inspect, input);
                });
            }
        }
        let i = m.cursor;
        if !select {
            return Ok(());
        }
        match page {
            Library => match i {
                0 => m.go(Heroes),
                1 => m.go(Runs),
                2 => {
                    m.go(Imports);
                    m.imports.clear();
                    if m.loading.is_none() {
                        m.loading = Some(std::thread::spawn(imports))
                    }
                }
                _ => {
                    m.index = Some(order[i - LIBRARY_ACTIONS.len()]);
                    m.draft = preview.unwrap();
                    m.go(Edit)
                }
            },
            Heroes => {
                let hero = heroes::plan_catalog().nth(i).unwrap().0;
                if matches!(m.parents.last(), Some((Edit, _))) {
                    m.back();
                    if m.draft.goals.hero != hero {
                        if m.draft.name == format!("{} {}", m.draft.goals.hero, m.saved.len() + 1) {
                            m.draft.name = format!("{hero} {}", m.saved.len() + 1);
                        }
                        m.draft.goals.hero = hero.into();
                        m.draft.goals.talents.clear();
                        m.draft.slots.clear();
                        m.draft.tiers.clear();
                        m.draft.active = false;
                    }
                    return Ok(());
                }
                m.create(hero)
            }
            Runs | Imports => m.edit(preview.ok_or("No compatible build recorded")?),
            Edit | Picker | Targets => unreachable!(),
            Rename => {}
        }
        Ok(())
    }
}

#[test]
fn shared_build_is_available_once_before_and_after_host_import() {
    let dir = tempfile::tempdir().unwrap();
    let chat = dir.path().join("social/chat/downloads/peer/ravenswatch");
    let inbox = dir.path().join("builds/ravenswatch");
    let data = br#"{"format":"buddy.build","version":1,"plugin":"ravenswatch","build_version":1,"name":"Wind","build":{"hero":"Pied Piper","talents":["Virtuoso"],"items":[]}}"#;
    for file in [chat.join("attachment.bin"), inbox.join("saved.buddybuild")] {
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, data).unwrap();
        let (found, skipped) = scan(Some(dir.path().into()), None);
        assert_eq!((found.len(), skipped), (1, 0));
    }
}

impl Planner {
    pub(super) fn selected_name(&self) -> &str {
        &self.draft.name
    }
}

impl App {
    pub(super) fn extract_plan(&mut self, row: &Row) {
        match plan::extract(row) {
            Ok(p) => {
                if self.planner.page != Page::Library {
                    self.tell("Finish editing the current build first.");
                    return;
                }
                self.tab(Tab::Builds);
                self.planner.edit(p);
            }
            Err(e) => self.tell(e.to_string()),
        }
    }

    pub(super) fn target_actions(&mut self, ui: &mut Ui) -> Vec<(actions::Command, String)> {
        use actions::Command::*;
        let m = &mut self.planner;
        let mut rows = Vec::new();
        if let Some(id) = self.src.peer.as_deref() {
            let name = self
                .device_names
                .get(id)
                .map(String::as_str)
                .unwrap_or("Selected device");
            m.destination.poll(ui, id, name, &m.draft.goals.hero);
            let label = if !m.destination.ready() {
                "Refresh target"
            } else if m.destination.active(&m.draft) {
                "Clear target"
            } else {
                "Selected device"
            };
            rows.push((Device, label.into()));
        } else if self.src.local && !cfg!(target_os = "macos") {
            rows.push((
                Device,
                if m.draft.active {
                    "Clear target"
                } else {
                    "This device"
                }
                .into(),
            ));
        }
        rows.push((All, "All devices".into()));
        rows.push((Cancel, "Back".into()));
        rows
    }

    pub(super) fn build_action(&mut self, cmd: actions::Command) {
        use actions::Command::*;
        let mut m = std::mem::take(&mut self.planner);
        let result = match cmd {
            Edit => {
                m.go(Page::Edit);
                Ok(())
            }
            Favorite => {
                m.draft.favorite ^= true;
                m.commit(false)
            }
            ConfirmDelete => m.commit(true),
            Device if self.src.peer.is_some() => {
                m.targets = Default::default();
                m.destination.update(&m.draft, true)
            }
            Device if self.src.local && !cfg!(target_os = "macos") => {
                m.draft.active ^= true;
                m.commit(false)
            }
            All => self.all_targets(&mut m),
            Share => {
                if self.share_task.is_none() {
                    let p = m.draft.clone();
                    self.share_task = Some(std::thread::spawn(move || {
                        plan::share_saved(&p).map_err(|e| e.to_string())
                    }));
                    self.tell("Preparing to share…");
                }
                Ok(())
            }
            _ => Ok(()),
        };
        if let Err(e) = result {
            m.message = e.to_string();
        }
        self.planner = m;
    }
}
