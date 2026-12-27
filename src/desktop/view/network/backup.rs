use super::*;
use crate::{
    bridge::preferences::Preferences,
    peers::settings::{self, Response as Reply},
};

#[derive(Default)]
pub(super) struct Backup {
    local: Option<(Instant, bool)>,
    pending: Option<(Entry, bool, JoinHandle<anyhow::Result<bool>>)>,
}

fn read_local() -> anyhow::Result<Preferences> {
    let dir = &crate::paths::current()
        .map_err(|e| anyhow::anyhow!("{e}"))?
        .config;
    Preferences::read(dir).map_err(|e| anyhow::anyhow!("{e}"))
}

fn save(target: Entry, expected: bool) -> anyhow::Result<bool> {
    let conflict =
        || anyhow::anyhow!("Backup settings changed. Check the current value and retry.");
    let denied = || anyhow::anyhow!("Allow remote edits on the gaming device first.");
    match target {
        Entry::Local if !cfg!(target_os = "macos") => {
            let mut value = read_local()?;
            anyhow::ensure!(value.backup_saves == expected, conflict());
            value.backup_saves = !expected;
            let dir = &crate::paths::current()
                .map_err(|e| anyhow::anyhow!("{e}"))?
                .config;
            value.write(dir).map_err(|e| anyhow::anyhow!("{e}"))?;
            anyhow::ensure!(read_local()? == value, conflict());
            Ok(crate::library::root()
                .ok()
                .and_then(|d| d.join(".bridge-status").metadata().ok())
                .and_then(|m| m.modified().ok()?.elapsed().ok())
                .is_some_and(|age| age < Duration::from_secs(10)))
        }
        Entry::Device(id) => {
            let Reply::Current {
                settings,
                writable: true,
                ..
            } = settings::fetch(&id, None)?
            else {
                return Err(denied());
            };
            anyhow::ensure!(settings.backup_saves == expected, conflict());
            let next = Preferences {
                backup_saves: !expected,
                ..settings
            };
            match settings::fetch(&id, Some((settings, next)))? {
                Reply::Current {
                    settings, running, ..
                } if settings == next => Ok(running),
                Reply::Denied => Err(denied()),
                _ => Err(conflict()),
            }
        }
        _ => Err(denied()),
    }
}

impl Network {
    pub(super) fn backup_row(
        &mut self,
        ui: &mut Ui,
        input: &Input,
        selected: bool,
        friends: &friends::Friends,
        busy: bool,
    ) {
        let (current, allowed) = match &self.entry {
            Entry::Local => {
                if self
                    .backup
                    .local
                    .is_none_or(|(t, _)| t.elapsed() > Duration::from_secs(5))
                {
                    self.backup.local = read_local().ok().map(|p| (Instant::now(), p.backup_saves));
                }
                (self.backup.local.map(|(_, v)| v), true)
            }
            Entry::Device(id) if friends.online(true, id) == Some(true) => {
                let p = friends.profiles.get(id);
                (
                    p.and_then(|v| v.backup),
                    p.is_some_and(|v| v.writable == Some(true)),
                )
            }
            _ => (None, false),
        };
        let saving = self.backup.pending.is_some();
        let enabled = current.is_some() && allowed && !saving && !busy;
        let value = match current {
            Some(true) => "On",
            Some(false) => "Off",
            None => "—",
        };
        let (r, step) = bridge::value_row(
            ui,
            "Back up on Save & Quit",
            value.into(),
            selected,
            enabled,
        );
        if selected && (input.row != 0 || input.step != 0) {
            r.scroll_to_me(None);
        }
        let Some(old) = current else { return };
        if !enabled {
            return;
        }
        let key = format!("backup-{old}");
        if self.confirm.as_ref() == Some(&key) {
            if action(ui, input, selected, "Apply") {
                self.confirm = None;
                let entry = self.entry.clone();
                self.backup.pending = Some((
                    entry.clone(),
                    !old,
                    std::thread::spawn(move || save(entry, old)),
                ));
                self.message = "Saving…".into();
                ui.ctx().request_repaint();
            }
        } else if step != 0 || (selected && input.accept) {
            self.confirm = Some(key);
            self.message = if old {
                "Turn off automatic solo backups?"
            } else {
                "Turn on automatic solo backups?"
            }
            .into();
        }
    }
}

impl App {
    pub(in crate::desktop::view) fn poll_backup(&mut self, ctx: &Context) {
        let net = &mut self.network;
        let Some((_, _, task)) = &net.backup.pending else {
            return;
        };
        if !task.is_finished() {
            ctx.request_repaint_after(Duration::from_millis(100));
            return;
        }
        let (entry, value, task) = net.backup.pending.take().unwrap();
        let result = task
            .join()
            .unwrap_or_else(|_| Err(anyhow::anyhow!("Save failed.")));
        net.backup.local = None;
        if let Entry::Device(id) = &entry {
            self.friends.refresh_profile(id);
            if self.editor.remote.as_ref() == Some(id) {
                self.editor.checked = None;
            }
        }
        let same_target = match &entry {
            Entry::Local => self.editor.remote.is_none(),
            Entry::Device(id) => self.editor.remote.as_ref() == Some(id),
            _ => false,
        };
        if same_target && result.is_ok() {
            if let Some(saved) = &mut self.editor.saved {
                saved.backup_saves = value;
            }
            self.editor.draft.backup_saves = value;
        }
        if net.entry == entry {
            net.message = match result {
                Ok(true) => "Saved. Restart Ravenswatch to apply.".into(),
                Ok(false) => "Backup setting saved.".into(),
                Err(e) => format!("Couldn’t save. {e}"),
            };
        }
    }
}
