use super::*;
mod preview;
const LIBRARY_ACTIONS: &[&str] = &[
    "+ Create build",
    "Extract from run",
    "Import from chat or Downloads",
    "Import from URL",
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
    Link,
    Review,
    Edit,
    Talents,
    Objects,
    Rename,
    Delete,
}
#[derive(Default)]
pub(in crate::desktop) struct Planner {
    page: Page,
    parents: Vec<(Page, usize)>,
    cursor: usize,
    saved: Vec<Plan>,
    index: Option<usize>,
    draft: Plan,
    imports: Vec<(String, Plan)>,
    loading: Option<std::thread::JoinHandle<(Vec<(String, Plan)>, usize)>>,
    link: String,
    fetch: Option<std::thread::JoinHandle<std::result::Result<Plan, String>>>,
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
                    if let Ok((build, _)) = plan::plan(run.last())
                        && let Ok(p) = Plan::import(build)
                    {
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
    fn set_preview(&mut self, mut plan: Plan) {
        let original = plan.name.clone();
        let names: std::collections::HashSet<_> =
            self.saved.iter().map(|p| p.name.as_str()).collect();
        let mut n = 2;
        while names.contains(plan.name.as_str()) {
            let suffix = format!(" ({n})");
            plan.name = original.chars().take(80 - suffix.len()).collect::<String>() + &suffix;
            n += 1;
        }
        self.draft = plan;
        self.index = None;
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
        plans::save(&next)?;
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
        if self.page == Page::Link {
            self.link.clear();
            self.fetch = None;
        }
        if self.page == Page::Rename {
            self.draft.name = self.original.clone();
        }
        if self.page == Page::Edit
            && let Some(i) = self.index
        {
            self.draft = self.saved[i].clone();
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
        let talents = catalog(&m.draft.goals.hero);
        let objects = if page == Objects { objects() } else { vec![] };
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
                        Link => "Import from URL",
                        Review => "Review build",
                        Edit => "Edit build",
                        Talents => "Talents",
                        Objects => "Magical objects",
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
        let g = &m.draft.goals;
        let hint = match page {
            Library => "Targets guide the overlay on this device. Choose one per hero.",
            Link => "Paste a public Ravenswatch Build Maker link or confirm to use the clipboard.",
            Review => "Save a private copy or set it as your target on this device.",
            Imports if m.loading.is_some() => "Reading chat and Downloads…",
            Imports if m.imports.is_empty() => {
                "Import a card in Social or put a .buddybuild file in Downloads."
            }
            Imports => "Choose a build or a downloaded replay to save a local copy.",
            Runs => "Uses the final recorded build from the selected library.",
            Edit => "Save to keep changes. Back discards this edit.",
            Objects => "Select to add a copy. Left removes one. Right adds one.",
            Talents => "Select to toggle a goal. Unlock ranks still apply.",
            Delete => {
                "Only this local plan will be removed. Your runs and original files stay intact."
            }
            Rename => {
                "Type a name or use Up / Down for letters, Right to append and Left to erase."
            }
            _ => "An active target replaces the previous target for this hero.",
        };
        ui.label(small(hint));
        if page == Link {
            if let Some(task) = &m.fetch {
                if task.is_finished() {
                    let plan = m
                        .fetch
                        .take()
                        .unwrap()
                        .join()
                        .map_err(|_| "Download stopped. Retry.")??;
                    m.set_preview(plan);
                    m.go(Review);
                    ui.ctx().request_repaint();
                } else {
                    ui.spinner();
                    ui.label("Loading build…");
                    ui.ctx()
                        .request_repaint_after(std::time::Duration::from_millis(100));
                }
                return Ok(());
            }
            let field = ui.add(
                TextEdit::singleline(&mut m.link)
                    .desired_width(f32::INFINITY)
                    .hint_text("https://buildmaker.ravenswatch.com/build/…")
                    .char_limit(2048),
            );
            if std::mem::take(&mut m.reveal) && !self.controls.device.pad() {
                field.request_focus();
            }
            let clipboard = m.link.trim().is_empty();
            let label = if clipboard {
                "Preview from clipboard"
            } else {
                "Preview build"
            };
            if ui
                .add_sized(
                    [240., 42.],
                    Button::new(RichText::new(label).color(GOLD))
                        .stroke(Stroke::new(1.5_f32, GOLD)),
                )
                .clicked()
                || input.accept
                || ui.input(|i| i.key_pressed(Key::Enter))
            {
                let text = if clipboard {
                    arboard::Clipboard::new()
                        .and_then(|mut c| c.get_text())
                        .map_err(
                            |_| "Clipboard unavailable. Paste a Build Maker link in the field.",
                        )?
                } else {
                    m.link.clone()
                };
                let id = plans::maker::id(&text)?;
                m.link = format!("{}{id}", plans::maker::LINK);
                let url = m.link.clone();
                m.message.clear();
                field.surrender_focus();
                m.fetch = Some(std::thread::spawn(move || plans::maker::fetch(&url)));
                ui.ctx().request_repaint();
            }
            return Ok(());
        }
        if page == Review {
            return self.review_link(ui, input, m);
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
                if m.draft.active {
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
            Edit => &[
                "Save build",
                "Choose talents",
                "Choose magical objects",
                "Rename",
            ],
            Delete => &["Cancel", "Delete permanently"],
            Talents | Objects => &["Done"],
            _ => &[],
        };
        labels.extend(fixed.iter().map(|s| s.to_string()));
        match page {
            Library => labels.extend(order.iter().map(|&i| {
                let p = &m.saved[i];
                format!(
                    "{}{}{} · {}",
                    if p.favorite { "★ " } else { "" },
                    if p.active { "Target · " } else { "" },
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
            Talents => labels.extend(talents.iter().map(|&(n, _, rank)| {
                format!(
                    "{}{} · Rank {rank}",
                    if g.talents.iter().any(|t| t == n) {
                        "✓  "
                    } else {
                        ""
                    },
                    n
                )
            })),
            Objects => labels.extend(objects.iter().map(|id| {
                format!(
                    "{}  {}",
                    items::name(id),
                    g.items
                        .iter()
                        .find(|i| i.id == *id)
                        .map(|v| format!("×{}", v.count))
                        .unwrap_or_default()
                )
            })),
            _ => {}
        }
        if labels.is_empty() {
            ui.label("No entries available");
            return Ok(());
        }
        let last = labels.len() - 1;
        let reveal = std::mem::take(&mut m.reveal);
        m.cursor = (m.cursor as i32 + input.row).rem_euclid(labels.len() as i32) as usize;
        let mut select = input.accept;
        let mut delta = input.step;
        let mut preview = None;
        ui.columns(2, |cols| {
            ScrollArea::vertical()
                .id_salt(("choices", page))
                .show(&mut cols[0], |ui| {
                    for (i, label) in labels.iter().enumerate() {
                        let focus = i == m.cursor;
                        let button = choice(label, focus);
                        let hit = ui
                            .add_sized([ui.available_width(), 40.], button)
                            .on_hover_text(label);
                        if hit.clicked() || (page == Objects && i > 0 && hit.secondary_clicked()) {
                            m.cursor = i;
                            select = true;
                            if hit.secondary_clicked() {
                                delta = -1
                            }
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
                Runs => plan::plan(runs[i].last())
                    .ok()
                    .and_then(|(b, _)| Plan::import(b).ok()),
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
                        Library if i == 3 => (
                            "Ravenswatch Build Maker",
                            "Preview a public build link and save a private copy.",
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
                    return;
                };
                self.plan_preview(ui, p);
            });
        });
        let i = m.cursor;
        if page == Objects && i > 0 && delta != 0 {
            select = true
        }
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
                3 => {
                    m.link.clear();
                    m.go(Link)
                }
                _ => {
                    m.index = Some(order[i - LIBRARY_ACTIONS.len()]);
                    m.draft = preview.unwrap();
                    m.go(Detail)
                }
            },
            Heroes => {
                let hero = heroes::plan_catalog().nth(i).unwrap().0;
                m.edit(Plan {
                    name: format!("{hero} {}", m.saved.len() + 1),
                    goals: plans::Goals {
                        hero: hero.into(),
                        ..Default::default()
                    },
                    ..Default::default()
                })
            }
            Link | Review => unreachable!(),
            Runs | Imports => m.edit(preview.ok_or("No compatible build recorded")?),
            Detail => match i {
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
            Edit => match i {
                0 => m.commit(false)?,
                1 => m.go(Talents),
                2 => m.go(Objects),
                _ => {
                    m.original = m.draft.name.clone();
                    m.go(Rename)
                }
            },
            Delete => {
                if i == 1 {
                    m.commit(true)?
                } else {
                    m.back();
                }
            }
            Talents | Objects if i == 0 => {
                m.back();
            }
            Talents => {
                let name = talents[i - 1].0;
                let list = &mut m.draft.goals.talents;
                if let Some(pos) = list.iter().position(|s| s == name) {
                    list.remove(pos);
                    m.draft.tiers.remove(name);
                } else {
                    list.push(name.into())
                }
            }
            Objects => {
                let id = objects[i - 1];
                let list = &mut m.draft.goals.items;
                if let Some(pos) = list.iter().position(|o| o.id == id) {
                    if delta < 0 {
                        list[pos].count -= 1;
                        if list[pos].count == 0 {
                            list.remove(pos);
                        }
                    } else {
                        list[pos].count = (list[pos].count + 1).min(99)
                    }
                } else if delta >= 0 {
                    list.push(Goal {
                        id: id.into(),
                        count: 1,
                    })
                }
            }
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

#[test]
fn preview_keeps_existing_names_and_targets_on_cancel() {
    let saved = Plan {
        name: "é".repeat(80),
        active: true,
        ..Default::default()
    };
    let mut m = Planner {
        saved: vec![saved.clone()],
        ..Default::default()
    };
    m.go(Page::Link);
    m.set_preview(Plan {
        name: saved.name.clone(),
        ..Default::default()
    });
    m.go(Page::Review);
    assert_eq!(m.draft.name.chars().count(), 80);
    assert!(m.draft.name.ends_with(" (2)"));
    assert!(!m.draft.active);
    m.back();
    m.back();
    assert_eq!(m.page, Page::Library);
    assert_eq!(m.saved, [saved]);
}
