use super::*;
mod destination;
mod editor;
mod effects;
mod gallery;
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
    Detail,
    Heroes,
    Runs,
    Imports,
    Edit,
    Picker,
    Effects,
    Rename,
    Delete,
}
#[derive(Default)]
pub(in crate::desktop) struct Planner {
    destination: destination::Destination,
    page: Page,
    picker: editor::Picker,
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
    letter: usize,
    ready: bool,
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
                if !self.saved.is_empty() {
                    self.cursor = LIBRARY_ACTIONS.len();
                }
                self.ready = true
            }
            Err(e) => self.message = format!("Cannot open builds: {e}"),
        }
    }
    fn go(&mut self, page: Page) {
        if page == Page::Library {
            self.parents.clear();
        } else {
            self.parents.push((self.page, self.cursor));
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
    fn commit(&mut self, delete: bool) -> Outcome<()> {
        if !self.ready {
            return Err("Library unavailable".into());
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
        let current = plans::load()?;
        if current != self.saved {
            self.saved = current;
            self.go(Page::Library);
            return Err("Builds changed in another window. Library refreshed.".into());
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
const LETTERS: &[u8] = b" ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-";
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
                        Detail => "Build details",
                        Runs => "Extract from a run",
                        Imports => "Imported builds & replays",
                        Edit => "Edit build",
                        Picker => m.picker.heading(),
                        Effects => "Build effects",
                        Rename => "Name your build",
                        Delete => "Delete this build?",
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
        if matches!(page, Detail | Edit) {
            if let Some(id) = remote {
                let name = self
                    .device_names
                    .get(id)
                    .map(String::as_str)
                    .unwrap_or("Selected device");
                m.destination.poll(ui, id, name, &m.draft.goals.hero);
            } else if !local {
                ui.label(small("Choose a gaming device above to set a target."));
            } else {
                ui.label(small("Target destination · This device"));
            }
        } else {
            m.destination = Default::default();
        }
        if page == Edit {
            return self.edit_slots(ui, input, m);
        }
        if page == Effects {
            effects::show(ui, input, m);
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
            Delete => {
                "Only this local plan will be removed. Your runs and original files stay intact."
            }
            Rename => {
                "Type a name or use Up / Down for letters, Right to append and Left to erase."
            }
            _ => "An active target replaces the previous target for this hero.",
        };
        if !hint.is_empty() {
            ui.label(small(hint));
        }
        if page == Rename {
            ui.add(TextEdit::singleline(&mut m.draft.name).char_limit(80));
            m.letter = (m.letter as i32 + input.row).rem_euclid(LETTERS.len() as i32) as usize;
            ui.horizontal(|ui| {
                if ui.button("Erase").clicked() || input.step < 0 {
                    m.draft.name.pop();
                }
                if (ui
                    .button(format!("Append  [ {} ]", LETTERS[m.letter] as char))
                    .clicked()
                    || input.step > 0)
                    && m.draft.name.chars().count() < 80
                {
                    m.draft.name.push(LETTERS[m.letter] as char)
                }
                if (ui.button("Done").clicked()
                    || input.accept
                    || ui.input(|i| i.key_pressed(Key::Enter)))
                    && !m.draft.name.trim().is_empty()
                {
                    m.original = m.draft.name.clone();
                    m.back();
                }
            });
            return Ok(());
        }
        let fixed: &[&str] = match page {
            Library => LIBRARY_ACTIONS,
            Detail => &[
                if remote.is_some() && !m.destination.ready() {
                    "Refresh target"
                } else if !local && remote.is_none() {
                    "Select device above"
                } else if remote.is_some() && m.destination.active(&m.draft)
                    || local && m.draft.active
                {
                    "Clear target"
                } else {
                    "Set as target"
                },
                "Edit build",
                if m.draft.favorite {
                    "Remove favorite"
                } else {
                    "Favorite"
                },
                "Share build",
                "Delete build",
            ],
            Delete => &["Cancel", "Delete permanently"],
            _ => &[],
        };
        labels.extend(fixed.iter().map(|s| s.to_string()));
        match page {
            Library => labels.extend(order.iter().map(|&i| {
                let p = &m.saved[i];
                format!(
                    "{}{}{} · {}",
                    if p.favorite { "★ " } else { "" },
                    if local && p.active { "Target · " } else { "" },
                    p.goals.hero,
                    p.name
                )
            })),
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
            m.cursor = (m.cursor as i32 + input.row).rem_euclid(labels.len() as i32) as usize;
            let width = (ui.available_width() * 0.26).clamp(265., 360.);
            let mut cols = gallery::split(ui, width);
            {
                ScrollArea::vertical()
                    .id_salt(("choices", page))
                    .show(&mut cols[0], |ui| {
                        for (i, label) in labels.iter().enumerate() {
                            let focus = i == m.cursor;
                            let hit = if page == Library && i >= LIBRARY_ACTIONS.len() {
                                if i == LIBRARY_ACTIONS.len() {
                                    ui.add_space(6.);
                                    gallery::heading(ui, "Saved builds", order.len().to_string());
                                }
                                self.plan_card(
                                    ui,
                                    &m.saved[order[i - LIBRARY_ACTIONS.len()]],
                                    focus,
                                    local,
                                )
                            } else {
                                let button = choice(label, focus);
                                ui.add_sized([ui.available_width(), 40.], button)
                                    .on_hover_text(label)
                            };
                            if hit.clicked() {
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
                    if !local {
                        shown.active =
                            page == Detail && remote.is_some() && m.destination.active(p);
                    }
                    self.plan_preview(ui, &shown);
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
                    m.go(Detail)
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
            Detail => match i {
                0 if remote.is_some() => m.destination.update(&m.draft, true)?,
                0 if !local => m.message = "Select a gaming device first.".into(),
                0 | 2 => {
                    if i == 0 {
                        m.draft.active ^= true
                    } else {
                        m.draft.favorite ^= true
                    }
                    m.commit(false)?
                }
                1 => m.go(Edit),
                3 => {
                    if self.share_task.is_none() {
                        let p = m.draft.clone();
                        self.share_task = Some(std::thread::spawn(move || {
                            plan::share_saved(&p).map_err(|e| e.to_string())
                        }));
                        m.message = "Preparing to share…".into()
                    }
                }
                _ => m.go(Delete),
            },
            Delete => {
                if i == 1 {
                    m.commit(true)?
                } else {
                    m.back();
                }
            }
            Edit | Picker | Effects => unreachable!(),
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
