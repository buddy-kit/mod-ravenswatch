use super::*;
use crate::peers::settings::{Response, fetch};
use std::time::Duration;

impl App {
    pub(super) fn fetch_settings(&mut self, apply: bool) {
        let Some(id) = self.editor.remote.clone() else {
            return;
        };
        let change = if apply {
            let Some(saved) = self.editor.saved else {
                return;
            };
            Some((saved, self.editor.draft))
        } else {
            None
        };
        self.editor.busy = true;
        self.editor.task = Some(std::thread::spawn(move || fetch(&id, change)));
    }

    pub(super) fn remote_bridge(&mut self, ui: &mut Ui, input: &Input) {
        if buddy_plugin_api::network_mode(ui.ctx()) == Some(buddy_plugin_api::NetworkMode::Disabled)
        {
            ui.label(small(
                "Enable networking in Buddy settings to change a gaming device’s settings.",
            ));
            return;
        }
        self.network.load();
        self.network.poll(ui.ctx());
        let mut peers = self.network.confirmed.clone();
        if let Some(id) = &self.src.peer {
            peers.retain(|p| p == id);
        } else if !self.sources.is_empty() {
            peers.retain(|p| self.sources.contains(p));
        }
        if peers.is_empty() {
            self.editor = Default::default();
            self.editor.read_only = true;
            let last = 7 + self.sharing_rows(ui.ctx());
            if input.step == 0 {
                self.setting = setting_index(self.setting.min(last), last, input);
            }
            ui.label(small(if self.network.paired.is_empty() {
                if host_owns_social(ui.ctx()) {
                    "Add a gaming device in Buddy Social."
                } else {
                    "Choose Manage devices in the library picker to pair a gaming device."
                }
            } else {
                "Waiting for a paired gaming device. Keep Buddy open on both devices."
            }));
            self.bridge_panel(ui, input, 8);
            return;
        }
        let current = self
            .editor
            .remote
            .as_ref()
            .and_then(|id| peers.iter().position(|p| p == id))
            .unwrap_or(0);
        let id = peers.iter().nth(current).unwrap();
        let name = self
            .device_names
            .get(id)
            .cloned()
            .unwrap_or_else(|| "New device".into());
        let rows = self.editor.remote_rows();
        self.setting = self
            .setting
            .saturating_add_signed(input.row as isize)
            .min(rows + self.sharing_rows(ui.ctx()));
        let dirty = self.editor.saved.is_some_and(|s| s != self.editor.draft);
        let switch = peers.len() > 1 && !dirty && !self.editor.busy;
        let (r, click) = bridge::value_row(
            ui,
            "Gaming device",
            name.chars().take(17).collect(),
            self.setting == 0,
            switch,
        );
        if r.clicked() {
            self.setting = 0;
        }
        if dirty
            && !self.editor.busy
            && peers.len() > 1
            && (ui.button("Discard changes").clicked() || (self.setting == 0 && input.accept))
        {
            self.editor.draft = self.editor.saved.unwrap();
        }
        if self.setting == 0 && input.row != 0 {
            r.scroll_to_me(None);
        }
        let step = if self.setting == 0 && switch {
            click + input.step + i32::from(input.accept)
        } else {
            0
        };
        let next = (current as i32 + step).rem_euclid(peers.len() as i32) as usize;
        let target = peers.iter().nth(next).cloned();
        if self.editor.remote != target {
            self.editor = Default::default();
            self.editor.remote = target;
            self.editor.screenshots = true;
            self.editor.overlay_controls = true;
            self.setting = 0;
        }
        if let Some(task) = self.editor.task.take_if(|t| t.is_finished()) {
            self.editor.busy = false;
            self.editor.checked = Some(Instant::now());
            self.editor.error = None;
            self.editor.compatibility = None;
            self.editor.saved = None;
            self.editor.read_only = false;
            match task.join().ok().and_then(Result::ok) {
                Some(Response::Current {
                    settings,
                    writable,
                    screenshots,
                    overlay_controls,
                    alerts,
                    vulkan,
                    running,
                    compatibility,
                    ..
                }) => {
                    self.editor.compatibility = compatibility.as_deref()
                        .and_then(|v| crate::desktop::bridge_settings::notice(v.as_bytes()));
                    self.editor.saved = Some(settings);
                    self.editor.draft = settings;
                    self.editor.read_only = !writable;
                    self.editor.screenshots = screenshots;
                    self.editor.overlay_controls = overlay_controls;
                    self.editor.alerts = alerts;
                    self.editor.vulkan = vulkan;
                    self.editor.runtime.active = running;
                }
                Some(Response::Conflict) => {
                    self.editor.error =
                        Some("Settings changed on the device. Retry to reload.".into())
                }
                Some(Response::Denied) => {
                    self.editor.error = Some("Editing permission changed. Retry to reload.".into())
                }
                Some(Response::Viewer) => {
                    self.editor.error = Some("Choose a device running Ravenswatch.".into())
                }
                None => self.editor.error = Some(
                    "Can’t reach Bridge. Check pairing and open the latest Buddy on both devices."
                        .into(),
                ),
            }
        }
        if !self.editor.busy
            && !dirty
            && (self.editor.saved.is_none()
                || self.editor.read_only
                || self.editor.checked.is_none())
            && self
                .editor
                .checked
                .is_none_or(|t| t.elapsed() >= Duration::from_secs(15))
        {
            self.fetch_settings(false);
        }
        if self.editor.busy {
            ui.ctx().request_repaint_after(Duration::from_millis(150));
        }
        let rows = self.editor.remote_rows();
        self.setting = self.setting.min(rows + self.sharing_rows(ui.ctx()));
        self.bridge_panel(ui, input, rows);
    }
}
