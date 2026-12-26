use super::*;
use buddy_net::invites::{self, Published};
use buddy_net::replica::Access;
use std::{collections::BTreeSet, thread::JoinHandle, time::Duration};

#[derive(Default)]
pub(in crate::desktop) struct Network {
    loaded: bool,
    readers: BTreeSet<String>,
    following: BTreeSet<String>,
    code: String,
    target: Option<String>,
    invite: Option<Published>,
    publishing: Option<JoinHandle<anyhow::Result<Published>>>,
    lookup: Option<JoinHandle<anyhow::Result<String>>>,
    invite_error: bool,
    name: String,
    confirm: Option<(String, bool)>,
    message: String,
}

impl Network {
    pub(super) fn load(&mut self) {
        if self.loaded {
            return;
        }
        self.loaded = true;
        match crate::peers::replica() {
            Ok(peer) => {
                self.readers = peer.readers();
                self.following = peer.followed();
            }
            Err(e) => self.message = e.to_string(),
        }
    }
    pub(super) fn rows(&self, ctx: &Context) -> usize {
        4 + usize::from(self.target.is_some())
            + self.readers.union(&self.following).count() * 2
            + usize::from(buddy_plugin_api::window_mode(ctx).is_some())
    }
    fn reset_target(&mut self) {
        self.code.clear();
        self.target = None;
        self.lookup = None;
        self.confirm = None;
        self.message.clear();
    }

    fn poll(&mut self, ctx: &Context) {
        if let Some(task) = self.publishing.take_if(|job| job.is_finished()) {
            self.invite = task
                .join()
                .ok()
                .and_then(Result::ok)
                .filter(Published::valid);
            self.invite_error = self.invite.is_none();
        }
        if let Some(task) = self.lookup.take_if(|job| job.is_finished()) {
            self.target = task.join().ok().and_then(Result::ok);
            self.message = if self.target.is_some() {
                "Device found. Choose Follow or Share."
            } else {
                "Couldn’t verify code. Check your connection or request a new code."
            }
            .into();
        }
        if self.lookup.is_some() || self.publishing.is_some() {
            ctx.request_repaint_after(Duration::from_millis(150));
        }
    }

    fn show_invite(&mut self, ui: &mut Ui, input: &Input, selected: bool) {
        if let Some(invite) = self.invite.as_ref().filter(|v| v.valid()) {
            let left = invite.expires.saturating_sub(invites::now());
            if action(ui, input, selected, "Copy code") {
                ui.ctx().copy_text(invite.code.clone());
            }
            ui.label(title(&invite.code, 22.).color(GOLD));
            ui.label(small(format!("Expires in {}:{:02}", left / 60, left % 60)));
            ui.ctx().request_repaint_after(Duration::from_secs(1));
        } else if self.publishing.is_some() {
            ui.label(small("Creating pairing code…"));
        } else {
            if action(ui, input, selected, "Show pairing code") {
                self.invite_error = false;
                self.publishing = Some(std::thread::spawn(crate::peers::invite));
                ui.ctx().request_repaint();
            }
            ui.label(small(if self.invite_error {
                "Couldn’t create code. Check your connection and retry."
            } else if self.invite.is_some() {
                "Code expired. Create a new one."
            } else {
                "Exchange codes on both devices. Codes last 5 minutes."
            }));
        }
    }

    fn change(&mut self, id: &str, access: Access) -> anyhow::Result<()> {
        let peer = crate::peers::replica()?;
        peer.set(id, access)?;
        self.loaded = false;
        self.load();
        self.confirm = None;
        self.reset_target();
        self.name.clear();
        crate::peers::background();
        Ok(())
    }
}

fn action(ui: &mut Ui, input: &Input, selected: bool, label: &str) -> bool {
    let button = Button::new(title(label, 17.).color(if selected { GOLD } else { PAPER }))
        .fill(if selected { EDGE } else { INK })
        .stroke(Stroke::new(1.0_f32, if selected { GOLD } else { EDGE }))
        .min_size(vec2(94., 34.));
    let response = ui.add(button).on_hover_cursor(CursorIcon::PointingHand);
    if selected && (input.row != 0 || input.step != 0) {
        response.scroll_to_me(None);
    }
    response.clicked() || (selected && input.accept)
}

impl App {
    pub(super) fn network_settings(&mut self, ui: &mut Ui, input: &Input, start: usize) {
        let selected = self.setting;
        let net = &mut self.network;
        let mut change = None;
        ui.add_space(10.);
        paper(ui.ctx()).show(ui, |ui| {
            section(ui, "Device sync", None);
            ui.add_space(4.);
            ui.horizontal_wrapped(|ui| {
                net.poll(ui.ctx());
                net.show_invite(ui, input, selected == start);
            });
            let ids: Vec<_> = net.readers.union(&net.following).cloned().collect();
            for (i, id) in ids.iter().enumerate() {
                let name = self
                    .device_names
                    .get(id)
                    .cloned()
                    .unwrap_or_else(|| format!("Device {}", i + 1));
                let mode = match (net.following.contains(id), net.readers.contains(id)) {
                    (true, true) => "Two-way",
                    (true, _) => "Following",
                    _ => "Sharing",
                };
                let idx = start + 1 + i * 2;
                ui.horizontal_wrapped(|ui| {
                    if action(ui, input, selected == idx, &name) {
                        net.reset_target();
                        net.target = Some(id.clone());
                        net.name = self.device_names.get(id).cloned().unwrap_or_default();
                        net.confirm = None;
                        net.message =
                            "Choose Follow or Share to update the name and access.".into();
                    }
                    ui.label(small(mode).color(MINT));
                    let confirm = net
                        .confirm
                        .as_ref()
                        .is_some_and(|(key, share)| key == id && !share);
                    if action(
                        ui,
                        input,
                        selected == idx + 1,
                        if confirm { "Confirm forget" } else { "Forget" },
                    ) {
                        if confirm {
                            change = Some((id.clone(), Access::Forget));
                        } else {
                            net.confirm = Some((id.clone(), false));
                            net.message =
                                "Stop syncing this device? Downloaded runs stay here.".into();
                        }
                    }
                });
            }
            let idx = start + 1 + ids.len() * 2;
            ui.add_space(6.);
            ui.label(title("Connect a device", 17.).color(GOLD));
            ui.horizontal(|ui| {
                let width = ui.available_width();
                for (i, (field, hint, size)) in [
                    (&mut net.code, "Other device’s code", width * 0.46),
                    (&mut net.name, "Name (optional)", width * 0.46),
                ]
                .into_iter()
                .enumerate()
                {
                    let r = ui.add_sized(
                        [size, 30.],
                        TextEdit::singleline(field)
                            .hint_text(hint)
                            .char_limit(if i == 0 { 128 } else { 32 }),
                    );
                    if r.changed() {
                        if i == 0 {
                            net.target = None;
                            net.lookup = None;
                        }
                        net.confirm = None;
                        net.message.clear();
                    }
                    if r.clicked() {
                        self.setting = idx + i;
                    }
                    if selected == idx + i {
                        if input.accept {
                            r.request_focus();
                        }
                        if input.row != 0 || input.step != 0 {
                            r.scroll_to_me(None);
                        }
                        ui.painter().rect_stroke(
                            r.rect,
                            3.,
                            Stroke::new(1.0_f32, GOLD),
                            StrokeKind::Outside,
                        );
                    } else if !r.clicked() {
                        r.surrender_focus();
                    }
                }
            });
            ui.horizontal_wrapped(|ui| {
                let Some(id) = net.target.clone() else {
                    if net.lookup.is_some() {
                        ui.label(small("Looking up device…"));
                    } else if action(ui, input, selected == idx + 2, "Pair device") {
                        match invites::normalize(&net.code) {
                            Ok(code) if net.invite.as_ref().is_some_and(|v| v.code == code) => {
                                net.message = "Enter the other device’s code.".into();
                            }
                            Ok(code) => {
                                net.message.clear();
                                net.code = code.clone();
                                net.lookup = Some(std::thread::spawn(move || {
                                    crate::peers::resolve_device(&code)
                                }));
                                ui.ctx().request_repaint();
                            }
                            Err(_) => net.message = "Enter 8 letters or digits.".into(),
                        }
                    }
                    return;
                };
                let label = self
                    .device_names
                    .get(&id)
                    .map(String::as_str)
                    .or_else(|| {
                        if net.code.is_empty() {
                            None
                        } else {
                            Some(net.code.as_str())
                        }
                    })
                    .unwrap_or("selected device");
                ui.label(small(label));
                if action(ui, input, selected == idx + 2, "Follow") {
                    change = Some((id.clone(), Access::Follow));
                }
                let confirm = net
                    .confirm
                    .as_ref()
                    .is_some_and(|(key, share)| key == &id && *share);
                if action(
                    ui,
                    input,
                    selected == idx + 3,
                    if confirm { "Confirm sharing" } else { "Share" },
                ) {
                    if confirm {
                        change = Some((id, Access::Share));
                    } else {
                        net.message = format!("Share all live and recorded runs with {label}?");
                        net.confirm = Some((id, true));
                    }
                }
                ui.label(small(
                    "To watch a run, follow here and share on the gaming device.",
                ));
            });
            if !net.message.is_empty() {
                ui.label(small(&net.message).color(GOLD));
            }
        });
        if buddy_plugin_api::window_mode(ui.ctx()).is_some() {
            ui.add_space(8.);
            let games = start + net.rows(ui.ctx()) - 1;
            if action(ui, input, selected == games, "Manage games") {
                buddy_plugin_api::open_games(ui.ctx());
            }
        }
        if let Some((id, access)) = change {
            let name = net.name.trim().to_string();
            let result = (|| -> anyhow::Result<()> {
                let key = buddy_net::canonical_id(&id)?;
                net.change(&key, access)?;
                if matches!(access, Access::Forget) {
                    self.device_names.remove(&key);
                } else if !name.is_empty() {
                    self.device_names.insert(key, name);
                }
                let root = crate::plugin::data_root().map_err(|e| anyhow::anyhow!("{e}"))?;
                crate::library::atomic(
                    &root.join("peer-labels.json"),
                    &serde_json::to_vec(&self.device_names)?,
                )
                .map_err(|e| anyhow::anyhow!("Access updated. Could not save device name ({e})"))?;
                Ok(())
            })();
            net.message = match result {
                Ok(()) => match access {
                    Access::Follow => "Following device · Open All Devices for synced runs.",
                    Access::Share => "Recording access granted.",
                    Access::Forget => "Device forgotten.",
                }
                .into(),
                Err(e) => e.to_string(),
            };
            self.setting = start;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copy_only_a_live_code_on_explicit_activation() {
        let ctx = Context::default();
        let mut fonts = FontDefinitions::default();
        add_fonts(&mut fonts);
        ctx.set_fonts(fonts);
        let mut net = Network {
            invite: Some(Published {
                code: "ABCD-1234".into(),
                expires: invites::now() + 300,
            }),
            ..Default::default()
        };
        let draw = |net: &mut Network, accept| {
            let frame = ctx.run(Default::default(), |ctx| {
                CentralPanel::default().show(ctx, |ui| {
                    net.show_invite(
                        ui,
                        &Input {
                            accept,
                            ..Default::default()
                        },
                        true,
                    );
                });
            });
            frame
                .platform_output
                .commands
                .into_iter()
                .find_map(|cmd| match cmd {
                    OutputCommand::CopyText(text) => Some(text),
                    _ => None,
                })
        };
        assert_eq!(draw(&mut net, false), None);
        assert_eq!(draw(&mut net, true).as_deref(), Some("ABCD-1234"));
        net.invite.as_mut().unwrap().expires = invites::now();
        assert_eq!(draw(&mut net, false), None);
        assert!(net.publishing.is_none());
    }

    #[test]
    fn editing_a_code_discards_lookup_and_sharing_confirmation() {
        let tmp = crate::library::tests::Temp::new();
        let ctx = Context::default();
        let mut fonts = FontDefinitions::default();
        add_fonts(&mut fonts);
        ctx.set_fonts(fonts);
        let mut app = App::new(
            &ctx,
            false,
            Source {
                root: tmp.0.clone(),
                local: true,
                all_devices: false,
            },
            None,
            Default::default(),
            Default::default(),
        );
        app.setting = 1;
        app.network.code = "ABCD".into();
        let draw = |app: &mut App, events, accept| {
            let _ = ctx.run(
                RawInput {
                    events,
                    ..Default::default()
                },
                |ctx| {
                    CentralPanel::default().show(ctx, |ui| {
                        app.network_settings(
                            ui,
                            &Input {
                                accept,
                                ..Default::default()
                            },
                            0,
                        )
                    });
                },
            );
        };
        draw(&mut app, vec![], true);
        let (tx, rx) = std::sync::mpsc::channel::<()>();
        app.network.lookup = Some(std::thread::spawn(move || {
            let _ = rx.recv();
            Ok("old".into())
        }));
        app.network.confirm = Some(("old".into(), true));
        draw(&mut app, vec![Event::Text("1234".into())], false);
        drop(tx);
        assert!(app.network.lookup.is_none());
        assert!(app.network.confirm.is_none());
        assert!(app.network.target.is_none());
        assert!(app.network.readers.is_empty());
    }
}
