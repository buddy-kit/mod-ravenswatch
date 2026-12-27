use super::*;
use friends::{Feed, Perspective};

#[derive(Default, Clone, PartialEq)]
pub(super) enum Entry {
    #[default]
    Local,
    Device(String),
    AddDevice,
    Friend(String),
    AddFriend,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Presence {
    Unpaired,
    Pending,
    Checking,
    Online,
    Offline,
    Local,
}

impl Presence {
    pub(super) fn remote(paired: bool, confirmed: bool, reply: Option<bool>) -> Self {
        if !paired {
            return Self::Unpaired;
        }
        if !confirmed {
            return Self::Pending;
        }
        match reply {
            Some(true) => Self::Online,
            Some(false) => Self::Offline,
            None => Self::Checking,
        }
    }
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Unpaired => "Not paired",
            Self::Pending => "Pairing…",
            Self::Checking => "Checking…",
            Self::Online => "Online",
            Self::Offline => "Offline",
            Self::Local => "This device",
        }
    }
    fn paint(self, p: &Painter, c: Pos2) {
        let color = match self {
            Self::Online | Self::Local => MINT,
            Self::Pending | Self::Checking => GOLD,
            _ => DUST,
        };
        p.circle_stroke(c, 5., Stroke::new(1.4_f32, color));
        match self {
            Self::Unpaired => {}
            Self::Online | Self::Local => {
                p.circle_filled(c, 3., color);
            }
            Self::Offline => {
                p.line_segment(
                    [c - vec2(2.5, 0.), c + vec2(2.5, 0.)],
                    Stroke::new(1.5_f32, color),
                );
            }
            Self::Checking | Self::Pending => {
                for x in [-2., 2.] {
                    p.circle_filled(c + vec2(x, 0.), 1., color);
                }
            }
        }
    }
}
impl App {
    fn roster_entries(&self) -> Vec<(Entry, String)> {
        let mut rows = vec![(Entry::Local, self.local_device_name.clone())];
        for id in self.network.devices() {
            let name = self
                .device_names
                .get(id)
                .cloned()
                .unwrap_or_else(|| "New device".into());
            rows.push((Entry::Device(id.clone()), name));
        }
        rows.push((Entry::AddDevice, "+ Add device".into()));
        for (id, c) in &self.friends.contacts {
            rows.push((Entry::Friend(id.clone()), c.name.clone()));
        }
        rows.push((Entry::AddFriend, "+ Add friend".into()));
        rows
    }
    pub(in crate::desktop::view) fn roster_len(&self) -> usize {
        if self.network.incoming.is_some() {
            2
        } else {
            self.roster_entries().len() + self.network.rows()
        }
    }
    fn choose(&mut self, entry: Entry) {
        if self.network.entry != entry {
            self.network.reset_target();
            self.network.name.clear();
            self.network.entry = entry;
            self.friends.message.clear();
        }
    }
    pub(in crate::desktop::view) fn roster_back(&mut self) -> bool {
        if self.network.incoming.is_some() {
            return false;
        }
        let entries = self.roster_entries();
        if self.setting < entries.len() {
            return false;
        }
        self.setting = entries
            .iter()
            .position(|(e, _)| e == &self.network.entry)
            .unwrap_or(0);
        self.network.confirm = None;
        self.network.editing = false;
        true
    }
    pub(in crate::desktop::view) fn roster(&mut self, ui: &mut Ui, input: &Input) {
        if self.network.incoming.is_some()
            || self.network.invite.as_ref().is_some_and(|v| v.valid())
                && crate::peers::replica()
                    .ok()
                    .and_then(|r| r.incoming_pair())
                    .is_some()
        {
            self.network_settings(ui, input, 0);
            return;
        }
        if let Some(id) = self.friends.selected.take() {
            self.choose(Entry::Friend(id));
            self.setting = self
                .roster_entries()
                .iter()
                .position(|(e, _)| e == &self.network.entry)
                .unwrap_or(0);
        }
        let entries = self.roster_entries();
        self.friends.check(&self.network.confirmed, ui.ctx());
        let start = entries.len();
        if !entries.iter().any(|(e, _)| *e == self.network.entry) {
            self.choose(Entry::Local);
            self.setting = 0;
        }
        let width = ui.available_width();
        let wide = width >= 690.;
        let left = if wide {
            (width * 0.31).min(300.)
        } else {
            width
        };
        let content = |ui: &mut Ui| {
            let mut clicked = None;
            ui.vertical(|ui| {
                ui.set_width(left);
                for (title_text, people) in [("My devices", false), ("Friends", true)] {
                    paper(ui.ctx()).show(ui, |ui| {
                        if !people || !self.friends.contacts.is_empty() {
                            section(ui, title_text, None);
                        }
                        for (i, (entry, name)) in entries.iter().enumerate() {
                            if matches!(entry, Entry::Friend(_) | Entry::AddFriend) != people {
                                continue;
                            }
                            let focus = self.setting == i;
                            if focus && (input.row != 0 || input.step != 0) {
                                self.choose(entry.clone());
                            }
                            let active = self.network.entry == *entry;
                            let status = match entry {
                                Entry::Local => Some(Presence::Local),
                                Entry::Device(id) => Some(Presence::remote(
                                    self.network.paired.contains(id),
                                    self.network.confirmed.contains(id),
                                    self.friends.online(true, id),
                                )),
                                Entry::Friend(id) => Some(Presence::remote(
                                    true,
                                    true,
                                    self.friends.online(false, id),
                                )),
                                _ => None,
                            };
                            let padding = ui.spacing().button_padding.x;
                            ui.spacing_mut().button_padding.x = 22.;
                            let response = ui
                                .add_sized(
                                    [ui.available_width(), 36.],
                                    Button::new(title(name, 17.).color(if active {
                                        GOLD
                                    } else {
                                        PAPER
                                    }))
                                    .truncate()
                                    .fill(if active { EDGE } else { INK })
                                    .stroke(Stroke::new(1.0_f32, if focus { GOLD } else { EDGE })),
                                )
                                .on_hover_text(status.map_or_else(
                                    || name.clone(),
                                    |state| format!("{name} · {}", state.label()),
                                ));
                            ui.spacing_mut().button_padding.x = padding;
                            if let Some(state) = status {
                                state.paint(
                                    ui.painter(),
                                    response.rect.left_center() + vec2(12., 0.),
                                );
                            }
                            if focus && (input.row != 0 || input.step != 0) {
                                response.scroll_to_me(None);
                            }
                            if response.clicked() || focus && input.accept {
                                clicked = Some(entry.clone());
                            }
                        }
                    });
                }
            });
            let activated = clicked.is_some();
            if let Some(entry) = clicked {
                self.choose(entry);
                self.setting = start;
            }
            ui.vertical(|ui| {
                ui.set_width(ui.available_width());
                let input = if activated { &Input::default() } else { input };
                match self.network.entry.clone() {
                    Entry::Friend(id) => self.friend_card(ui, input, start, Some(id)),
                    Entry::AddFriend => self.friend_card(ui, input, start, None),
                    _ => self.network_settings(ui, input, start),
                }
            });
        };
        if wide {
            ui.horizontal_top(content);
        } else {
            ui.vertical(content);
        }
    }
    fn friend_card(&mut self, ui: &mut Ui, input: &Input, start: usize, id: Option<String>) {
        let run = self
            .records
            .iter()
            .find(|r| self.matches(r) && Perspective::coop(r))
            .cloned();
        let f = &mut self.friends;
        let pick = self.setting;
        paper(ui.ctx()).show(ui, |ui| {
            if let Some(id) = id {
                let Some(c) = f.contacts.get(&id).cloned() else {
                    return;
                };
                section(ui, &c.name, None);
                ui.label(small(format!(
                    "Friend · {} · No device access",
                    Presence::remote(true, true, f.online(false, &id)).label()
                )));
                if let Some(r) = &run {
                    ui.label(
                        title(
                            format!(
                                "{} · {} · {}",
                                hero(r.last()),
                                r.when.format("%d %b %H:%M"),
                                clock(r.end())
                            ),
                            18.,
                        )
                        .color(GOLD),
                    );
                } else {
                    ui.label(small("Select a co-op run in Run History."));
                }
                section(ui, "Share this run", None);
                ui.label(small("Only share with a teammate who played this run."));
                let live = f.publishing.contains_key(&id);
                let replay = f.offers.contains_key(&id) || f.at_finish.contains_key(&id);
                if input.row != 0 || input.step != 0 {
                    self.network.confirm = None;
                }
                for (i, (feed, on, yes, no)) in [
                    (Feed::Live, live, "Stop live sharing", "Share live stats"),
                    (
                        Feed::Replay,
                        replay,
                        "Stop replay sharing",
                        if run.as_ref().is_some_and(|r| !r.archived) {
                            "Share summary at finish"
                        } else {
                            "Share replay summary · 30 min"
                        },
                    ),
                ]
                .into_iter()
                .enumerate()
                {
                    let key = run
                        .as_ref()
                        .map(|r| format!("{id}-{feed:?}-{}-{}-{:?}", r.id, r.offset, r.file));
                    let confirm = key.is_some() && self.network.confirm == key;
                    if action(
                        ui,
                        input,
                        pick == start + i,
                        if on {
                            yes
                        } else if confirm {
                            "Confirm sharing"
                        } else {
                            no
                        },
                    ) {
                        if on {
                            f.stop(&id, feed);
                            self.network.confirm = None;
                        } else if let Some(r) = &run {
                            if feed == Feed::Live && r.archived {
                                f.message = "Select an active co-op run.".into();
                            } else if confirm {
                                f.share(&id, feed, r);
                                self.network.confirm = None;
                            } else {
                                self.network.confirm = key;
                            }
                        } else {
                            f.message = "Select a co-op run first.".into();
                        }
                    }
                }
                section(ui, "Receive from friend", None);
                for (i, (label, on)) in [
                    ("Receive live stats", c.receive_live),
                    ("Keep latest replay summary", c.receive_replay),
                ]
                .into_iter()
                .enumerate()
                {
                    if action(
                        ui,
                        input,
                        pick == start + 2 + i,
                        &format!("{label}  ·  {}", if on { "On" } else { "Off" }),
                    ) {
                        self.network.confirm = None;
                        let contact = f.contacts.get_mut(&id).unwrap();
                        if i == 0 {
                            contact.receive_live = !on;
                            contact.live = None;
                        } else {
                            contact.receive_replay = !on;
                            if on {
                                contact.replay = None;
                            }
                        }
                        f.save();
                    }
                }
                let confirm = self.network.confirm.as_deref() == Some(&id);
                if action(
                    ui,
                    input,
                    pick == start + 4,
                    if confirm {
                        "Confirm removal"
                    } else {
                        "Remove friend"
                    },
                ) {
                    if confirm {
                        for feed in [Feed::Live, Feed::Replay] {
                            f.stop(&id, feed);
                        }
                        f.contacts.remove(&id);
                        f.save();
                        self.network.confirm = None;
                        self.setting = 0;
                    } else {
                        self.network.confirm = Some(id.clone());
                    }
                }
                if f.at_finish.contains_key(&id) {
                    ui.label(small("Summary queued · Keep Buddy open."));
                }
                if c.receive_live && c.live.is_none() {
                    ui.label(small("Waiting for live stats…"));
                }
                if let Some((_, p)) = &c.live {
                    compare(ui, "Live stats", p, run.as_deref());
                }
                if let Some(p) = &c.replay {
                    compare(ui, "Last shared replay", p, run.as_deref());
                }
            } else {
                section(ui, "Add friend", None);
                ui.label(small(
                    "Exchange friend codes on both sides. Sharing starts off.",
                ));
                let code = f
                    .code
                    .as_ref()
                    .filter(|v| v.valid())
                    .map(|v| v.code.clone());
                if action(
                    ui,
                    input,
                    pick == start,
                    if code.is_some() {
                        "Copy friend code"
                    } else {
                        "Show friend code"
                    },
                ) {
                    if let Some(code) = &code {
                        ui.ctx().copy_text(code.clone());
                    } else {
                        f.invite(true);
                    }
                }
                if let Some(code) = code {
                    ui.label(title(code, 22.).color(GOLD));
                }
                for (i, (s, hint, w)) in [
                    (&mut f.input, "Friend code", 150.),
                    (&mut f.name, "Nickname", 240.),
                ]
                .into_iter()
                .enumerate()
                {
                    let r = ui.add_enabled(
                        !f.pending,
                        TextEdit::singleline(s)
                            .desired_width(w)
                            .hint_text(hint)
                            .char_limit(if i == 0 { 9 } else { 32 })
                            .vertical_align(Align::Center)
                            .margin(Margin::symmetric(8, 7)),
                    );
                    if r.clicked() {
                        self.setting = start + 1 + i;
                    }
                    if pick == start + 1 + i {
                        ui.painter().rect_stroke(
                            r.rect,
                            3.,
                            Stroke::new(1.0_f32, GOLD),
                            StrokeKind::Outside,
                        );
                        if input.accept {
                            r.request_focus();
                        }
                        if input.row != 0 {
                            r.scroll_to_me(None);
                        }
                    } else if !r.clicked() {
                        r.surrender_focus();
                    }
                }
                if action(ui, input, pick == start + 3, "Add friend") {
                    f.invite(false);
                }
            }
            if !f.message.is_empty() {
                ui.label(small(&f.message).color(GOLD));
            }
        });
    }
}
fn compare(ui: &mut Ui, label: &str, p: &Perspective, run: Option<&Run>) {
    let Some(s) = p.samples.last() else { return };
    let run = run.filter(|r| !r.frames.is_empty());
    if p.samples.len() > 1 {
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 48.), Sense::hover());
        let points = p
            .samples
            .iter()
            .filter_map(|s| s.damage.map(|v| (s.ms, v)))
            .collect::<Vec<_>>();
        let local = run
            .map(|r| {
                p.samples
                    .iter()
                    .filter(|s| s.ms <= r.end())
                    .filter_map(|s| {
                        let frame = r.at(s.ms);
                        if frame.gap {
                            return None;
                        }
                        Some((s.ms, friends::damage(frame.row(0)?)?))
                    })
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        let peak = points
            .iter()
            .chain(&local)
            .map(|(_, n)| *n)
            .max()
            .unwrap_or(1)
            .max(1);
        let xy = |(ms, n): (u64, u64)| {
            pos2(
                rect.left() + rect.width() * (ms as f32 / s.ms.max(1) as f32),
                rect.bottom() - rect.height() * (n as f32 / peak as f32),
            )
        };
        for (samples, color) in [(&points, MINT), (&local, GOLD)] {
            for pair in samples.windows(2) {
                ui.painter()
                    .line_segment([xy(pair[0]), xy(pair[1])], Stroke::new(1.5_f32, color));
            }
        }
        if !local.is_empty() {
            ui.horizontal(|ui| {
                ui.label(small("Friend").color(MINT));
                ui.label(small("Selected run").color(GOLD));
                ui.label(small("Damage by elapsed time"));
            });
        }
    }
    ui.add_space(8.);
    ui.label(title(format!("{label} · {} · {}", p.hero, clock(s.ms)), 17.).color(MINT));
    let metric = |v: Option<u64>| v.map(|n| n.to_string()).unwrap_or_else(|| "—".into());
    ui.label(small(format!(
        "Level {}   HP {}   Damage {}",
        metric(s.level),
        metric(s.hp),
        metric(s.damage)
    )));
    if let Some(run) = run {
        let frame = run.at(s.ms.min(run.end()));
        if let Some(row) = frame.row(0) {
            ui.label(small(format!(
                "Selected · {} at {}   Damage {}",
                hero(row),
                clock(frame.ms),
                metric(friends::damage(row))
            )));
        }
    }
    if !p.talents.is_empty() {
        ui.label(small(p.talents.join(" · ")));
    }
    if !p.objects.is_empty() {
        ui.label(small(
            p.objects
                .iter()
                .map(|(name, n)| format!("{name} ×{n}"))
                .collect::<Vec<_>>()
                .join(" · "),
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn presence_never_confuses_permissions_with_reachability() {
        use Presence::*;
        assert_eq!(Presence::remote(false, false, Some(true)), Unpaired);
        assert_eq!(Presence::remote(true, false, Some(false)), Pending);
        assert_eq!(Presence::remote(true, true, None), Checking);
        assert_eq!(Presence::remote(true, true, Some(false)), Offline);
        assert_eq!(Presence::remote(true, true, Some(true)), Online);
    }

    #[test]
    fn controller_enters_and_leaves_friend_without_inviting_or_sharing() {
        let temp = crate::library::tests::Temp::new();
        let ctx = Context::default();
        let mut fonts = FontDefinitions::default();
        add_fonts(&mut fonts);
        ctx.set_fonts(fonts);
        let mut app = App::new(
            &ctx,
            false,
            Source {
                root: temp.0.clone(),
                local: true,
                all_devices: false,
                peer: None,
            },
            None,
            Default::default(),
            Default::default(),
        );
        app.friends.contacts.insert(
            "friend".into(),
            friends::Contact {
                name: "Fox".into(),
                ..Default::default()
            },
        );
        let draw = |app: &mut App, accept, width| {
            let _ = ctx.run(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(width, 800.))),
                    ..Default::default()
                },
                |ctx| {
                    CentralPanel::default().show(ctx, |ui| {
                        app.roster(
                            ui,
                            &Input {
                                accept,
                                ..Default::default()
                            },
                        );
                        assert!(ui.min_rect().right() <= width + 1.);
                    });
                },
            );
        };
        for width in [480., 740., 1280.] {
            app.setting = 2;
            draw(&mut app, true, width);
            assert!(app.network.entry == Entry::Friend("friend".into()));
            assert_eq!(app.setting, 4);
            assert!(app.roster_back());
            assert_eq!(app.setting, 2);
            assert!(!app.friends.contacts["friend"].receive_live);
            assert!(
                app.network.publishing.is_none()
                    && app.friends.publishing.is_empty()
                    && app.friends.offers.is_empty()
            );
        }
    }
}
