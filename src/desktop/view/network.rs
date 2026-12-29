pub(super) mod friends;
mod roster;
mod backup;
use roster::Entry;
pub(super) use roster::Presence;
use super::*;
use buddy_net::invites::{self, Published};
use buddy_net::replica::Access;
use std::{collections::BTreeSet, thread::JoinHandle, time::Duration};

#[derive(Default)]
pub(in crate::desktop) struct Network {
    entry:Entry,
    backup: backup::Backup,
    loaded: bool,
    trusted: BTreeSet<String>,
    readers: BTreeSet<String>,
    pub(super) paired: BTreeSet<String>,
    pub(super) confirmed: BTreeSet<String>,
    editors: BTreeSet<String>,
    checked: Option<Instant>,
    host_checked: Option<Instant>,
    editing: bool,
    following: BTreeSet<String>,
    code: String,
    target: Option<String>,
    invite: Option<Published>,
    publishing: Option<JoinHandle<anyhow::Result<Published>>>,
    lookup: Option<JoinHandle<anyhow::Result<String>>>,
    invite_error: bool,
    incoming: Option<buddy_net::replica::PairRequest>,
    checking: Option<JoinHandle<Option<buddy_net::replica::PairRequest>>>,
    last_check: Option<Instant>,
    sending: Option<JoinHandle<anyhow::Result<bool>>>,
    names_changed: bool,
    name: String,
    pub(super) confirm: Option<String>,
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
                self.trusted = peer.trusted_devices().unwrap_or_default();
                self.readers = peer.readers();
                self.paired = peer.paired();
                self.confirmed = peer.confirmed_pairs();
                self.editors = peer.settings_editors();
                self.following = peer.followed();
            }
            Err(e) => self.message = e.to_string(),
        }
    }
    fn devices(&self) -> BTreeSet<&String> {
        self.readers.iter().chain(&self.following).chain(&self.trusted).collect()
    }
    pub(super) fn local_only(&mut self){
        if self.entry!=Entry::Local || self.incoming.is_some() || self.invite.is_some() || self.publishing.is_some() {self.reset_page();}
    }
    pub(super) fn reset_page(&mut self) {
        let backup=std::mem::take(&mut self.backup);
        *self=Self{backup,..Default::default()};
    }
    fn has_backup(&self) -> bool {
        match &self.entry {
            Entry::Local => !cfg!(target_os="macos"),
            Entry::Device(id) => self.confirmed.contains(id),
            _=>false,
        }
    }
    pub(super) fn rows(&self) -> usize {
        if self.incoming.is_some() {
            return 2;
        }
        let actions=match &self.entry{
            Entry::Local=>1,
            Entry::Device(id)=>if self.paired.contains(id)&&cfg!(target_os="macos"){2}else{3},
            Entry::AddDevice=>return if self.sending.is_some(){1}else{4},
            Entry::AddFriend=>return 4,
            Entry::Friend(_)=>return 5,
        };
        actions+usize::from(self.has_backup())+if self.editing {3}else{0}
    }
    fn reset_target(&mut self) {
        self.editing = false;
        self.code.clear();
        self.target = None;
        self.lookup = None;
        self.confirm = None;
        self.message.clear();
    }

    fn mode(&self, id: &str) -> &'static str {
        if self.paired.contains(id) {
            return if self.confirmed.contains(id) { "Paired" } else { "Pending" };
        }
        match (self.following.contains(id), self.readers.contains(id)) {
            (true, true) => "Recordings only",
            (true, false) => "Following",
            (false, true) => "Sharing",
            (false, false) => "Trusted",
        }
    }

    pub(super) fn refresh_presence(&mut self, friends: &mut friends::Friends, ctx: &Context) {
        if buddy_plugin_api::network_mode(ctx) == Some(buddy_plugin_api::NetworkMode::Disabled) {
            return;
        }
        if host_owns_social(ctx) && self.host_checked.is_none_or(|t| t.elapsed() >= Duration::from_secs(1)) {
            self.loaded = false;
            self.host_checked = Some(Instant::now());
        }
        if host_owns_social(ctx) { ctx.request_repaint_after(Duration::from_secs(1)); }
        self.load();
        self.check_confirmation(ctx);
        friends.check_devices(&self.confirmed, ctx);
    }

    pub(super) fn presence(&self, friends: &friends::Friends, id: &str) -> Presence {
        Presence::remote(self.paired.contains(id), self.confirmed.contains(id), friends.online(true, id))
    }

    fn check_confirmation(&mut self, ctx: &Context) {
        if !self.paired.is_subset(&self.confirmed) {
            let interval = Duration::from_millis(750);
            if self.checked.is_none_or(|t| t.elapsed() >= interval) {
                if let Ok(peer) = crate::peers::replica() {
                    let confirmed = peer.confirmed_pairs();
                    self.names_changed |= confirmed != self.confirmed;
                    self.confirmed = confirmed;
                }
                self.checked = Some(Instant::now());
            }
            ctx.request_repaint_after(interval);
        }
    }

    pub(super) fn poll(&mut self, ctx: &Context) {
        self.check_confirmation(ctx);
        if let Some(task) = self.publishing.take_if(|job| job.is_finished()) {
            self.invite = task.join().ok().and_then(Result::ok).filter(Published::valid);
            self.invite_error = self.invite.is_none();
        }
        if let Some(task) = self.lookup.take_if(|job| job.is_finished()) {
            self.target = task.join().ok().and_then(Result::ok);
            self.message = if self.target.is_some() {
                "Device found. Confirm to send a pairing request."
            } else {
                "Couldn’t verify code. Check your connection or request a new code."
            }
            .into();
        }
        if let Some(task) = self.sending.take_if(|job| job.is_finished()) {
            self.message = match task.join() {
                Ok(Ok(true)) => {
                    self.loaded = false;
                    self.load();
                    self.names_changed = true;
                    String::new()
                }
                Ok(Ok(false)) => "Pairing declined.".into(),
                Ok(Err(e)) => e.to_string(),
                Err(_) => "Couldn’t send request. Try again.".into(),
            };
        }
        if self.sending.is_some() || self.lookup.is_some() || self.publishing.is_some() {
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
                "Show a code here or enter one below. Codes last 5 minutes."
            }));
        }
    }

    fn change(&mut self, id: &str, access: Access) -> anyhow::Result<()> {
        let peer = crate::peers::replica()?;
        match access {
            Access::Forget => peer.forget_device(id)?,
            Access::Pair if self.trusted.contains(id) => peer.enable_trusted(id)?,
            _ => peer.set(id, access)?,
        }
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
    use buddy_widgets::connections::Icon;
    let icon=match label {
        "Rename"=>Some(Icon::Rename),
        "Forget"|"Remove friend"=>Some(Icon::Forget),
        _=>None,
    };
    let tint=if selected { GOLD } else { PAPER };
    let response = if let Some(icon) = icon {
        let text = ui.painter().layout_no_wrap(label.to_owned(), face(17.), tint);
        let (r, response) = ui.allocate_exact_size(vec2(text.size().x + 55., 36.), Sense::click());
        response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, label));
        let highlight = selected || response.hovered() || response.has_focus();
        let p = ui.painter();
        p.rect(r, 3., if highlight {EDGE} else {INK},
            Stroke::new(1.0_f32, if highlight {GOLD} else {EDGE}), StrokeKind::Inside);
        icon.paint(p, Rect::from_center_size(r.left_center()+vec2(21.,0.),Vec2::splat(20.)), tint);
        p.galley(r.left_center()+vec2(38.,-text.size().y/2.), text, tint);
        response
    } else {
        ui.add(Button::new(title(label, 17.).color(tint))
            .min_size(vec2(94.,34.))
            .fill(if selected { EDGE } else { INK })
            .stroke(Stroke::new(1.0_f32, if selected { GOLD } else { EDGE })))
    }.on_hover_cursor(CursorIcon::PointingHand);
    if selected && (input.row != 0 || input.step != 0) {
        response.scroll_to_me(None);
    }
    response.clicked() || (selected && input.accept)
}

fn sync_line(ui:&mut Ui,label:&str){
    ui.horizontal(|ui|{
        let (r,_)=ui.allocate_exact_size(vec2(14.,14.),Sense::hover());
        let o=r.left_top();
        ui.painter().add(Shape::line(vec![o+vec2(1.,7.),o+vec2(5.,11.),o+vec2(13.,3.)],Stroke::new(1.8_f32,MINT)));
        ui.label(small(label));
    });
}

fn code_input(raw: &str) -> Option<String> {
    let code = raw.trim();
    let valid = code.bytes().enumerate().all(|(i, b)| b.is_ascii_alphanumeric() || (i == 4 && b == b'-'));
    (valid && code.len() <= 8 + usize::from(code.contains('-'))).then(|| code.to_ascii_uppercase())
}

impl App {
    pub(super) fn network_settings(&mut self, ui: &mut Ui, input: &Input, start: usize) {
        if host_owns_social(ui.ctx()) { return; }
        let selected = self.setting;
        let net = &mut self.network;
        let mut change = None;
        if (input.row != 0 || input.step != 0) && net.confirm.take().is_some() {
            net.message.clear();
        }
        paper(ui.ctx()).show(ui, |ui| {
            section(ui, if net.incoming.is_some() {"Pairing request"} else if net.entry==Entry::AddDevice {"Add device"} else {"Device details"}, None);
            ui.add_space(4.);
            net.poll(ui.ctx());
            if std::mem::take(&mut net.names_changed) {
                self.device_names = crate::peers::names();
            }
            let mut request=None;
            if net.invite.as_ref().is_some_and(Published::valid){
                request=net.incoming.clone();
                if let Some(task)=net.checking.take_if(|t|t.is_finished()){
                    request=task.join().ok().flatten();
                }
                if net.checking.is_none() && net.last_check.is_none_or(|t|t.elapsed()>=Duration::from_millis(500)){
                    net.last_check=Some(Instant::now());
                    net.checking=Some(std::thread::spawn(crate::peers::host::pending));
                }
                ui.ctx().request_repaint_after(Duration::from_millis(250));
            }
            let fresh = request != net.incoming;
            net.incoming = request;
            if let Some(req) = net.incoming.clone() {
                if fresh {
                    self.setting = start;
                    net.confirm = None;
                    net.message.clear();
                }
                ui.label(title(format!("{} wants to pair", req.name), 20.).color(GOLD));
                ui.label(small(format!("Check ID {} before sharing runs and saved chapter summaries.", &req.id[..8])));
                let mut answer = None;
                ui.horizontal(|ui| {
                    if action(ui, input, selected == start, "Decline") {
                        answer = Some(false);
                    }
                    if action(ui, input, selected == start + 1, "Accept") {
                        answer = Some(true);
                    }
                });
                ui.ctx().request_repaint_after(Duration::from_millis(500));
                if !fresh && let Some(accept) = answer {
                    net.message = match crate::peers::host::answer(&req,accept) {
                        Ok(()) => {
                            net.invite = None;
                            net.checking=None;
                            net.incoming = None;
                            net.loaded = false;
                            net.load();
                            self.device_names = crate::peers::names();
                            self.setting = start;
                            if accept { "" } else { "Pairing declined." }.into()
                        }
                        Err(e) => e.to_string(),
                    };
                }
                if !net.message.is_empty() { ui.label(small(&net.message)); }
                return;
            }
            if fresh { self.setting = start; return; }
            if net.entry==Entry::AddDevice{
                ui.horizontal_wrapped(|ui| net.show_invite(ui,input,selected==start));
            }
            let mut edit = None;
            ui.add_space(6.);
            let mut idx=start;
            if net.entry==Entry::Local {
                ui.label(title(&self.local_device_name,22.).color(PAPER));
                ui.label(small("This device"));
                if action(ui,input,selected==idx,"Rename"){edit=Some((None,self.local_device_name.clone()));}
                idx+=1;
            }else if net.entry==Entry::AddDevice {idx+=1;}
            let mut upgrade = None;
            if let Entry::Device(ref id)=net.entry.clone() {
                let name = self
                    .device_names
                    .get(id)
                    .cloned()
                    .unwrap_or_else(|| "New device".into());
                let mode = net.mode(id);
                ui.label(title(&name,22.).color(PAPER));
                let state = net.presence(&self.friends, id);
                let status = if mode == "Pending" { state.label().to_string() } else { format!("{} · {mode}",state.label()) };
                ui.label(small(status));
                if net.confirmed.contains(id) {
                    sync_line(ui,"Run history and saved chapters enabled");
                    if state==roster::Presence::Online && let Some(writable)=self.friends.profiles.get(id).and_then(|p|p.writable) {
                        ui.label(small(if writable {"You can edit this device"}else{"View only"}));
                    }
                    if !cfg!(target_os="macos"){
                        ui.label(small(if net.editors.contains(id){"Can edit your settings"}else{"Cannot edit your settings"}));
                    }
                }
                ui.add_space(10.);
                ui.horizontal_wrapped(|ui| {
                    if action(ui, input, selected == idx, "Rename") {
                        edit = Some((Some(id.clone()), name.clone()));
                    }
                    let enable = if net.trusted.contains(id) { "Enable sync" } else { "Pair both ways" };
                    if !net.paired.contains(id) && action(ui, input, selected == idx + 1, enable) {
                        upgrade = Some(id.clone());
                    }
                    let can_manage = !cfg!(target_os = "macos") && net.paired.contains(id);
                    if can_manage {
                        let key = format!("edit-{id}");
                        let confirm_edit = net.confirm.as_ref() == Some(&key);
                        let enabled = net.editors.contains(id);
                        let label = if enabled { "Revoke remote edits" } else if confirm_edit { "Confirm remote edits" } else { "Allow remote edits" };
                        if action(ui, input, selected == idx + 1, label) {
                            if !net.confirmed.contains(id) {
                                net.message = "Finish pairing first.".into();
                            } else if enabled || confirm_edit {
                                net.confirm = None;
                                net.message = match crate::peers::replica().and_then(|p| p.allow_settings(id, !enabled)) {
                                    Ok(()) => {
                                        if enabled { net.editors.remove(id); } else { net.editors.insert(id.clone()); }
                                        if enabled { "Remote edits disabled." } else { "Remote edits enabled." }.into()
                                    }
                                    Err(e) => e.to_string(),
                                };
                            } else {
                                net.confirm = Some(key);
                                net.message = format!("Allow {name} to change this device’s overlay, backups and retention limits?");
                            }
                        }
                    }
                    let confirm = net.confirm.as_ref().is_some_and(|key| key == id);
                    if action(
                        ui,
                        input,
                        selected == idx + 1 + usize::from(can_manage || !net.paired.contains(id)),
                        if confirm { "Confirm forget" } else { "Forget" },
                    ) {
                        if confirm {
                            change = Some((id.clone(), Access::Forget));
                        } else {
                            net.confirm = Some(id.clone());
                            net.message = "Forget this device across Buddy games? Downloaded runs stay here.".into();
                        }
                    }
                });
                idx += if net.paired.contains(id) && cfg!(target_os = "macos") { 2 } else { 3 };
            }
            if !net.paired.is_subset(&net.confirmed) {
                ui.label(small("Pending · Waiting for the first sync. Keep Buddy open on both devices.").color(GOLD));
            }
            if net.trusted.iter().any(|id| !net.paired.contains(id)) {
                ui.label(small("Enable Ravenswatch sync on both devices. No new code needed."));
            }
            if let Some(id) = upgrade {
                net.reset_target();
                net.target = Some(id);
                net.name.clear();
                net.entry=Entry::AddDevice;
                self.setting=start+3;
                return;
            }
            if net.has_backup(){
                ui.add_space(6.);
                let applying = self.editor.busy && self.editor.saved.is_some_and(|s| s != self.editor.draft);
                net.backup_row(ui,input,selected==idx,&self.friends,applying);
                idx+=1;
            }
            let begin_edit = edit.is_some();
            if let Some((id, name)) = edit {
                net.reset_target();
                net.editing = true;
                net.target = id;
                net.name = name;
                self.setting = idx;
            }
            if !net.editing && net.entry!=Entry::AddDevice {
                if !net.message.is_empty(){ui.label(small(&net.message).color(GOLD));}
                return;
            }
            ui.add_space(6.);
            ui.label(
                title(
                    if net.editing {
                        "Rename device"
                    } else {
                        "Connect a device"
                    },
                    17.,
                )
                .color(GOLD),
            );
            let mut field = |ui: &mut Ui, index: usize, text: &mut String, hint: &str, width: f32| {
                let code = index == idx && !net.editing;
                let old = code.then(|| text.clone());
                let mut edit = TextEdit::singleline(text)
                    .hint_text(hint)
                    .vertical_align(Align::Center)
                    .margin(Margin::symmetric(7, 2));
                if !code {
                    edit = edit.char_limit(48);
                }
                let r = ui.add_sized([width, 34.], edit);
                if r.changed() && let Some(old) = old {
                    *text = code_input(text).unwrap_or(old);
                }
                if begin_edit && index == idx {
                    r.scroll_to_me(None);
                    r.request_focus();
                }
                if r.clicked() {
                    self.setting = index;
                }
                if selected == index {
                    if input.accept {
                        r.request_focus();
                    }
                    if input.row != 0 || input.step != 0 {
                        r.scroll_to_me(None);
                    }
                    ui.painter()
                        .rect_stroke(r.rect, 3., Stroke::new(1.0_f32, GOLD), StrokeKind::Outside);
                } else if !r.clicked() && !begin_edit {
                    r.surrender_focus();
                }
                r.changed()
            };

            if net.editing {
                let mut save = false;
                let mut cancel = false;
                ui.horizontal_wrapped(|ui| {
                    let width = (ui.available_width() - 228.).max(120.);
                    field(ui, idx, &mut net.name, "Device name", width);
                    save = action(ui, input, selected == idx + 1, "Save name");
                    cancel = action(ui, input, selected == idx + 2, "Cancel");
                });
                ui.label(small(if net.target.is_some() {
                    "Local nickname. Clear it to use the device’s own name."
                } else {
                    "Paired devices will see this name."
                }));
                if save {
                    match crate::peers::rename(net.target.as_deref(), &net.name) {
                        Ok(()) => {
                            self.local_device_name = crate::peers::local_name();
                            self.device_names = crate::peers::names();
                            cancel = true;
                        }
                        Err(e) => net.message = e.to_string(),
                    }
                }
                if cancel {
                    net.reset_target();
                    net.name.clear();
                    self.setting = start;
                }
            } else if net.sending.is_some() {
                ui.label(small("Waiting for approval on the other device…").color(GOLD));
            } else {
                let mut submit = false;
                ui.horizontal_wrapped(|ui| {
                    let w = (ui.available_width() - 318.).clamp(170., 320.);
                    if field(ui, idx, &mut net.code, "Pairing code", 138.) {
                        net.target = None;
                        net.lookup = None;
                        net.message.clear();
                        net.confirm = None;
                    }
                    field(ui, idx + 1, &mut net.name, "Nickname (optional)", w);
                    if net.lookup.is_some() {
                        ui.label(small("Looking up device…"));
                    } else {
                        let label = match (&net.target, net.code.is_empty()) {
                            (Some(id), true) if net.trusted.contains(id) => "Confirm sync",
                            (Some(_), _) => "Confirm pairing",
                            _ => "Pair device",
                        };
                        submit = action(ui, input, selected == idx + 2, label);
                    }
                });
                if let Some(id) = net.target.clone() {
                    let label = self.device_names.get(&id).map(String::as_str).unwrap_or_else(|| {
                        if net.code.is_empty() {
                            "this device"
                        } else {
                            &net.code
                        }
                    });
                    ui.label(small(format!(
                        "Sync live runs, history and saved chapter summaries with {label}? Profiles stay local."
                    )));
                    if submit {
                        if net.code.is_empty() {
                            change = Some((id, Access::Pair));
                        } else if !net.name.trim().is_empty() && buddy_net::device_identity::normalize(&net.name).is_err() {
                            net.message = "Enter a valid nickname.".into();
                        } else {
                            let code = net.code.clone();
                            let name = std::mem::take(&mut net.name);
                            net.reset_target();
                            if let Ok(local) = crate::peers::replica().and_then(|p| p.id()) {
                                net.message = format!("Your device ID · {}", &local[..8]);
                            }
                            net.sending = Some(std::thread::spawn(move || {
                                let accepted = crate::peers::request_pair(&id, &code)?;
                                if accepted && !name.trim().is_empty() {
                                    crate::peers::rename(Some(&id), &name)?;
                                }
                                Ok(accepted)
                            }));
                            self.setting = start;
                            ui.ctx().request_repaint();
                        }
                    }
                } else if submit {
                    match invites::normalize(&net.code) {
                        Ok(code) if net.invite.as_ref().is_some_and(|v| v.code == code) => {
                            net.message = "Enter the other device’s code.".into()
                        }
                        Ok(code) => {
                            net.message.clear();
                            net.code = code.clone();
                            net.lookup = Some(std::thread::spawn(move || crate::peers::resolve_device(&code)));
                            ui.ctx().request_repaint();
                        }
                        Err(_) => net.message = "Enter 8 letters or digits.".into(),
                    }
                }
            }
            if !net.message.is_empty() {
                ui.label(small(&net.message).color(GOLD));
            }
        });
        if let Some((id, access)) = change {
            let name = net.name.trim().to_string();
            let result = (|| -> anyhow::Result<()> {
                let key = buddy_net::canonical_id(&id)?;
                if matches!(access, Access::Pair) && !name.is_empty() {
                    buddy_net::device_identity::normalize(&name)?;
                }
                net.change(&key, access)?;
                if matches!(access, Access::Forget) {
                    crate::peers::rename(Some(&key), "")?;
                } else if !name.is_empty() {
                    crate::peers::rename(Some(&key), &name)?;
                }
                self.device_names = crate::peers::names();
                Ok(())
            })();
            net.message = match result {
                Ok(()) => match access {
                    Access::Pair => "",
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
    fn controller_can_rename_and_reach_forget_without_removing_a_peer() {
        let tmp = crate::library::tests::Temp::new();
        let ctx = Context::default();
        let mut fonts = FontDefinitions::default();
        add_fonts(&mut fonts);
        ctx.set_fonts(fonts);
        let mut app = App::new(
            &ctx, false,
            Source { root: tmp.0.clone(), local: true, all_devices: false, peer: None },
            None, crate::desktop::input::Controls::default(), Default::default(),
        );
        app.section = Section::Connections;
        app.network.loaded = true;
        app.network.trusted.insert("test".into());
        app.device_names.insert("test".into(), "very long device name ".repeat(20));
        app.friends.contacts.insert("friend".into(), friends::Contact {
            name: "Player".into(), receive_live: false, receive_replay: false,
            replay: None, live: None, platform_friend: false, platform_profile: None,
        });
        let render = |app: &mut App, row, accept| {
            let frame = ctx.run(RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(900., 800.))),
                ..Default::default()
            }, |ctx| {
                CentralPanel::default().show(ctx, |ui| {
                    app.options(ui, &Input { row, accept, ..Default::default() });
                });
            });
            assert!(frame.shapes.iter().any(|s| matches!(&s.shape,
                Shape::Text(t) if t.galley.text() == "Friends")));
        };
        render(&mut app, 0, false);
        render(&mut app, 1, false);
        assert!(matches!(app.network.entry, Entry::Device(_)));
        render(&mut app, 0, true);
        let rename = app.setting;
        render(&mut app, 0, true);
        assert!(app.network.editing);
        app.network.reset_target();
        app.setting = rename;
        render(&mut app, 1, false);
        render(&mut app, 1, false);
        render(&mut app, 0, true);
        assert_eq!(app.network.confirm.as_deref(), Some("test"));
        assert!(app.network.trusted.contains("test"));
        app.network.reset_target();
        app.network.paired.insert("test".into());
        let before = app.network.rows();
        app.network.confirmed.insert("test".into());
        assert_eq!(app.network.rows(), before + 1);
        app.setting = app.roster_len() - 1;
        render(&mut app, 0, true);
        assert!(app.network.confirm.is_none(), "Offline device cannot enable backups");
        assert!(app.network.has_backup());
        app.network.entry = Entry::Friend("friend".into());
        assert!(!app.network.has_backup());
        app.network.entry = Entry::Local;
        assert_eq!(app.network.has_backup(), !cfg!(target_os = "macos"));
    }

    #[test]
    fn code_edits_keep_the_optional_separator_without_truncating_pastes() {
        for s in ["", "ABCD-", "abcd1234", "abcd-1234", " abcd-1234 "] {
            assert_eq!(code_input(s).unwrap(), s.trim().to_ascii_uppercase());
        }
        for s in ["ABCD12345", "ABCD-12345", "ABC-D1234", "ABCD--", "ABCD_123"] {
            assert!(code_input(s).is_none());
        }
    }

    #[test]
    fn waiting_has_no_phantom_code_fields_and_decline_grants_nothing() {
        let mut net = Network { entry: Entry::AddDevice, ..Default::default() };
        assert_eq!(net.rows(), 4);
        let task = std::thread::spawn(|| Ok(false));
        while !task.is_finished() { std::thread::yield_now(); }
        net.sending = Some(task);
        assert_eq!(net.rows(), 1);
        net.poll(&Context::default());
        assert_eq!(net.message, "Pairing declined.");
        net.entry=Entry::AddDevice;
        assert_eq!(net.rows(), 4);
        assert!(net.paired.is_empty());
    }

    #[test]
    fn trust_is_visible_without_granting_a_game_access() {
        let mut net = Network::default();
        net.trusted.insert("shared".into());
        assert_eq!(net.mode("shared"), "Trusted");
        net.entry=Entry::Device("shared".into());
        assert_eq!(net.rows(),3);
        assert!(net.paired.is_empty() && net.editors.is_empty());
        net.following.insert("shared".into());
        net.entry=Entry::Device("shared".into());
        assert_eq!(net.rows(),3);
        assert_eq!(net.mode("shared"), "Following");
    }

    #[test]
    fn approval_waits_for_a_verified_exchange() {
        let mut net = Network::default();
        net.following.insert("peer".into());
        assert_eq!(net.mode("peer"), "Following");
        net.readers.insert("peer".into());
        assert_eq!(net.mode("peer"), "Recordings only");
        net.paired.insert("peer".into());
        assert_eq!(net.mode("peer"), "Pending");
        net.confirmed.insert("peer".into());
        assert_eq!(net.mode("peer"), "Paired");
    }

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
            frame.platform_output.commands.into_iter().find_map(|cmd| match cmd {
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
                peer: None,
            },
            None,
            Default::default(),
            Default::default(),
        );
        app.network.entry=Entry::AddDevice;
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
        app.network.confirm = Some("old".into());
        draw(&mut app, vec![Event::Text("1234".into())], false);
        drop(tx);
        assert!(app.network.lookup.is_none());
        assert!(app.network.confirm.is_none());
        assert!(app.network.target.is_none());
        assert!(app.network.readers.is_empty());
    }
}

impl App {
    pub(in crate::desktop) fn game_device_permissions(&mut self, ui: &mut Ui) {
        if buddy_plugin_api::network_mode(ui.ctx()) == Some(buddy_plugin_api::NetworkMode::Disabled) {
            return;
        }
        self.network.load();
        let grants = self.network.trusted.clone();
        if grants.is_empty() { return; }
        let mut sync = None;
        let mut edit = None;
        paper(ui.ctx()).show(ui, |ui| {
            section(ui, "Ravenswatch data access", None);
            ui.label(small("Devices are trusted in Buddy. Recording sync and remote edits require separate consent for this game."));
            for id in &grants {
                let name = self.device_names.get(id).cloned().unwrap_or_else(|| id.chars().take(8).collect());
                ui.horizontal_wrapped(|ui| {
                    ui.label(small(&name));
                    let paired = self.network.paired.contains(id);
                    if ui.button(if paired { "Disable Ravenswatch sync" } else { "Enable Ravenswatch sync" }).clicked() {
                        sync = Some((id.clone(), paired));
                    }
                    if self.network.confirmed.contains(id) && !cfg!(target_os="macos") {
                        let allowed = self.network.editors.contains(id);
                        let key = format!("rw-edit-{id}");
                        let confirm = self.network.confirm.as_ref() == Some(&key);
                        if ui.button(if allowed { "Revoke remote edits" } else if confirm { "Confirm remote edits" } else { "Allow remote edits" }).clicked() {
                            if allowed || confirm {
                                edit = Some((id.clone(), !allowed));
                                self.network.confirm = None;
                            } else {
                                self.network.confirm = Some(key);
                            }
                        }
                    }
                });
            }
            if !self.network.message.is_empty() { ui.label(small(&self.network.message)); }
        });
        if let Some((id, paired)) = sync {
            // Access::Forget removes only this replica's grant; forget_device
            // revokes platform trust and belongs solely to the host.
            let result = crate::peers::replica().and_then(|p| if paired {
                p.set(&id, Access::Forget)
            } else {
                p.enable_trusted(&id)
            });
            self.network.message = result.err().map(|e| e.to_string()).unwrap_or_default();
            self.network.loaded = false;
            self.network.load();
            crate::peers::background();
        }
        if let Some((id, allow)) = edit {
            let result = crate::peers::replica().and_then(|p| p.allow_settings(&id, allow));
            self.network.message = result.err().map(|e| e.to_string()).unwrap_or_default();
            self.network.loaded = false;
            self.network.load();
        }
    }
}
