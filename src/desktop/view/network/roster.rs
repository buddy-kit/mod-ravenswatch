use super::*;
use buddy_widgets::connections::{Device, Icon};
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
pub(in crate::desktop::view) enum Presence {
    Unpaired,
    Pending,
    Checking,
    Online,
    Offline,
    Disabled,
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
    pub(in crate::desktop::view) fn label(self) -> &'static str {
        match self {
            Self::Unpaired => "Not paired",
            Self::Pending => "Pairing…",
            Self::Checking => "Checking…",
            Self::Online => "Online",
            Self::Offline => "Offline",
            Self::Disabled => "Networking disabled",
            Self::Local => "This device",
        }
    }
    pub(in crate::desktop::view) fn paint(self, p: &Painter, c: Pos2) {
        let color = match self {
            Self::Online | Self::Local => MINT,
            Self::Pending | Self::Checking => GOLD,
            _ => DUST,
        };
        if self == Self::Unpaired {
            p.circle_stroke(c, 4.5, Stroke::new(1.4_f32, color));
        } else {
            p.circle_filled(
                c,
                5.,
                if matches!(self, Self::Offline | Self::Disabled) {
                    Color32::from_rgb(139, 131, 132)
                } else {
                    color
                },
            );
        }
    }
}

fn roster_row(
    ui: &mut Ui,
    name: &str,
    status: Option<Presence>,
    kind: Option<Device>,
    active: bool,
    focus: bool,
) -> Response {
    let (r, response) = ui.allocate_exact_size(
        vec2(
            ui.available_width(),
            if status.is_some() { 54. } else { 42. },
        ),
        Sense::click(),
    );
    let label = status.map_or_else(|| name.to_owned(), |v| format!("{name} · {}", v.label()));
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, &label));
    let p = ui.painter();
    let hover = focus || response.hovered();
    if status.is_some() || hover {
        p.rect(
            r,
            4.,
            if active {
                Color32::from_rgb(80, 56, 39)
            } else {
                INK
            },
            Stroke::new(1.0_f32, if active || hover { GOLD } else { EDGE }),
            StrokeKind::Inside,
        );
    }
    let y = r.center().y;
    if let Some(state) = status {
        state.paint(p, pos2(r.left() + 17., y));
        let color = if active { GOLD } else { PAPER };
        let center = pos2(r.left() + 55., y);
        if let Some(device) = kind {
            device.paint(p, Rect::from_center_size(center, Vec2::splat(40.)), color);
        } else {
            p.circle(
                center,
                18.,
                Color32::from_rgb(64, 51, 44),
                Stroke::new(1.0_f32, EDGE),
            );
            Icon::Person.paint(p, Rect::from_center_size(center, Vec2::splat(24.)), color);
        }
        let info = p.text(
            pos2(r.right() - 13., y),
            Align2::RIGHT_CENTER,
            state.label(),
            FontId::proportional(13.),
            DUST,
        );
        let x = r.left() + 89.;
        let mut job = text::LayoutJob::simple_singleline(name.into(), face(19.), color);
        job.wrap = text::TextWrapping::truncate_at_width((info.left() - x - 8.).max(1.));
        let galley = ui.fonts_mut(|f| f.layout_job(job));
        p.galley(pos2(x, y - galley.size().y / 2.), galley, color);
    } else {
        p.text(
            pos2(r.left() + 12., y),
            Align2::LEFT_CENTER,
            name,
            face(17.),
            GOLD,
        );
    }
    response
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text(label)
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
        if host_owns_social(ui.ctx()) { return; }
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
        self.friends.check_friends(ui.ctx());
        let start = entries.len();
        if !entries.iter().any(|(e, _)| *e == self.network.entry) {
            self.choose(Entry::Local);
            self.setting = 0;
        }
        let width = ui.available_width();
        let wide = width >= 690.;
        let left = if wide {
            (width * 0.36).clamp(298., 350.)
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
                                Entry::Device(id) => Some(self.network.presence(&self.friends, id)),
                                Entry::Friend(id) => Some(Presence::remote(
                                    true,
                                    true,
                                    self.friends.online(false, id),
                                )),
                                _ => None,
                            };
                            let kind = match entry {
                                Entry::Local => Some(Device::local()),
                                Entry::Device(id) => {
                                    Some(self.friends.kinds.get(id).copied().unwrap_or_default())
                                }
                                _ => None,
                            };
                            let response = roster_row(ui, name, status, kind, active, focus);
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
        if host_owns_social(ui.ctx()) && !id.as_deref().is_some_and(|key| self.friends.platform_verified(key)) {
            return;
        }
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
                if !host_owns_social(ui.ctx()) && action(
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

impl App {
    pub(in crate::desktop) fn game_friend_sharing(&mut self, ui: &mut Ui,input:&Input,start:usize) {
        if buddy_plugin_api::network_mode(ui.ctx()) == Some(buddy_plugin_api::NetworkMode::Disabled) {
            return;
        }
        let options: Vec<_> = self.friends.platform_profiles.iter()
            .map(|(profile, (_, name))| (profile.clone(), name.clone())).collect();
        if options.is_empty() { return; }
        let current = self.friends.selected_platform_profile.as_ref()
            .filter(|id| options.iter().any(|(key, _)| key == *id))
            .cloned().unwrap_or_else(|| options[0].0.clone());
        let mut target = current.clone();
        ui.add_space(6.);
        paper(ui.ctx()).show(ui, |ui| {
            section(ui, "Ravenswatch co-op sharing", None);
            ui.label(small("Optional game feeds. Buddy manages friendship; these permissions are separate."));
            let pos=options.iter().position(|(id,_)|id==&current).unwrap_or_default();
            let (response,click)=super::super::bridge::value_row(ui,"Teammate",options[pos].1.clone(),self.setting==start,options.len()>1);
            if response.clicked(){self.setting=start;}
            if self.setting==start && input.row!=0{response.scroll_to_me(None);}
            let step=click+if self.setting==start{input.step+i32::from(input.accept)}else{0};
            target=options[(pos as i32+step).rem_euclid(options.len() as i32) as usize].0.clone();
        });
        if current != target { self.network.confirm = None; }
        self.friends.selected_platform_profile = Some(target.clone());
        let Some((route, _)) = self.friends.platform_profiles.get(&target).cloned() else { return; };
        self.friend_card(ui, input, start+1, Some(route));
    }
}

#[test]
fn hosted_coop_sharing_shows_profiles_not_legacy_invites_or_routes() {
    let tmp = crate::library::tests::Temp::new();
    let ctx = Context::default();
    let mut fonts = FontDefinitions::default();
    super::super::add_fonts(&mut fonts);
    ctx.set_fonts(fonts);
    ctx.data_mut(|d| d.insert_temp(Id::new("rw.host.social"), true));
    let mut app = App::new(&ctx, false,
        Source { root: tmp.0.clone(), local: true, all_devices: false, peer: None },
        None, Default::default(), Default::default());
    app.friends.contacts.insert("legacy-route".into(), friends::Contact {
        name: "Legacy alias".into(), ..Default::default()
    });
    app.friends.contacts.insert("game-route-private".into(), friends::Contact {
        name: "Profile Fox".into(), platform_friend: true,
        platform_profile: Some("profile-identifier".into()), ..Default::default()
    });
    app.friends.platform_profiles.insert(
        "profile-identifier".into(), ("game-route-private".into(), "Profile Fox".into()));
    app.local_device_name = "Private gaming device".into();
    app.network.entry = Entry::AddFriend;
    let output = ctx.run(Default::default(), |ctx| {
        CentralPanel::default().show(ctx, |ui| {
            app.roster(ui, &Input::default());
            app.network_settings(ui, &Input::default(), 0);
            app.friend_card(ui, &Input::default(), 0, None);
            app.game_friend_sharing(ui,&Input::default(),9);
        });
    });
    let rendered = |text: &str| output.shapes.iter().any(|s| matches!(&s.shape,
        Shape::Text(t) if t.galley.text().contains(text)));
    assert!(rendered("Profile Fox"));
    for forbidden in ["Add friend", "Add device", "Friend code", "Pairing code", "Nickname",
        "Legacy alias", "legacy-route", "game-route-private", "profile-identifier", "Private gaming device"] {
        assert!(!rendered(forbidden), "{forbidden} leaked in the game-specific panel");
    }
}
