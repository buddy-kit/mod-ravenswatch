use super::*;
use buddy_net::replica::Access;
use std::collections::BTreeSet;

#[derive(Default)]
pub(in crate::desktop) struct Network {
    loaded: bool,
    readers: BTreeSet<String>,
    following: BTreeSet<String>,
    id: String,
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
        5 + self.readers.union(&self.following).count() * 2
            + usize::from(buddy_plugin_api::window_mode(ctx).is_some())
    }
    fn change(&mut self, id: &str, access: Access) -> anyhow::Result<()> {
        let peer = crate::peers::replica()?;
        peer.set(id, access)?;
        self.loaded = false;
        self.load();
        self.confirm = None;
        self.id.clear();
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
                if action(ui, input, selected == start, "Copy my ID") {
                    match crate::peers::replica().and_then(|r| r.id()) {
                        Ok(id) => {
                            ui.ctx().copy_text(id);
                            net.message = "Device ID copied".into();
                        }
                        Err(e) => net.message = e.to_string(),
                    }
                }
                ui.label(small(
                    "Exchange IDs with a trusted device. Only recordings are shared.",
                ));
            });
            let ids: Vec<_> = net.readers.union(&net.following).cloned().collect();
            for (i, id) in ids.iter().enumerate() {
                let name = self
                    .device_names
                    .get(id)
                    .cloned()
                    .unwrap_or_else(|| format!("Device · {}", &id[..8]));
                let mode = match (net.following.contains(id), net.readers.contains(id)) {
                    (true, true) => "Two-way",
                    (true, _) => "Following",
                    _ => "Sharing",
                };
                let idx = start + 1 + i * 2;
                ui.horizontal_wrapped(|ui| {
                    if action(ui, input, selected == idx, &name) {
                        net.id = id.clone();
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
                    (&mut net.id, "Other device ID", width * 0.63),
                    (&mut net.name, "Name (optional)", width * 0.32),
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
                let id = net.id.trim().to_owned();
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
                    if buddy_net::canonical_id(&id).is_err() {
                        net.message = "Enter a valid device ID.".into();
                    } else if confirm {
                        change = Some((id, Access::Share));
                    } else {
                        net.message =
                            format!("Share all live and recorded runs with {}…?", &id[..8]);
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
            let games = start + 4 + net.readers.union(&net.following).count() * 2;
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
