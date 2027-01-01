use super::*;
use crate::peers::{
    self, settings,
    targets::{self, Request, State},
};
use std::{thread, time::Duration};

#[derive(Clone, Debug, PartialEq)]
enum Status {
    Ready(Option<(String, String)>),
    Confirmed,
    Viewer,
    Denied,
    Changed,
    Failed(String),
}

impl Status {
    fn from_read(state: State, plan: &Plan) -> Self {
        match state {
            State::Current(Some((hash, _))) if hash == targets::digest(plan) => Self::Confirmed,
            State::Current(current) => Self::Ready(current),
            State::Conflict => Self::Changed,
            State::Denied => Self::Denied,
        }
    }

    fn actionable(&self) -> bool {
        matches!(self, Self::Ready(_) | Self::Failed(_))
    }

    fn label(&self) -> &str {
        match self {
            Self::Ready(Some((_, name))) => name,
            Self::Ready(None) => "No active target",
            Self::Confirmed => "Confirmed",
            Self::Viewer => "Viewer only · skipped",
            Self::Denied => "Editing unavailable · skipped",
            Self::Changed => "Changed elsewhere · refresh to review",
            Self::Failed(message) => message,
        }
    }
}

fn transfer(
    p: &Plan,
    previous: Option<&Status>,
    mut send: impl FnMut(Request) -> Result<State, String>,
) -> Result<Status, String> {
    if previous.is_some_and(|s| !s.actionable()) {
        return Err("Refresh before retrying".into());
    }
    let state = Status::from_read(send(Request::Read(p.goals.hero.clone()))?, p);
    let Status::Ready(current) = &state else {
        return Ok(state);
    };
    let Some(previous) = previous else {
        return Ok(state);
    };
    if let Status::Ready(expected) = previous
        && current != expected
    {
        return Ok(Status::Changed);
    }
    let hash = current.as_ref().map(|(h, _)| h.clone());
    let reply = send(Request::Set(hash, p.name.clone(), p.goals.clone()))?;
    Ok(match Status::from_read(reply, p) {
        Status::Ready(_) => Status::Changed,
        status => status,
    })
}

struct Device {
    id: Option<String>,
    name: String,
    status: Status,
    task: Option<thread::JoinHandle<Status>>,
    reviewed: Option<Status>,
}

impl Device {
    fn run(&mut self, plan: &Plan, apply: bool) {
        let Some(id) = self.id.clone() else { return };
        let plan = plan.clone();
        // A timeout must not erase the target the user reviewed.
        if apply && matches!(self.status, Status::Ready(_)) {
            self.reviewed = Some(self.status.clone());
        }
        let prior = self.reviewed.clone().unwrap_or_else(|| self.status.clone());
        self.task = Some(thread::spawn(move || {
            if !peers::replica().is_ok_and(|peer| peer.confirmed_pairs().contains(&id)) {
                return Status::Denied;
            }
            let result = transfer(&plan, apply.then_some(&prior), |request| {
                targets::fetch(&id, request)
            });
            match result {
                Ok(Status::Denied)
                    if matches!(settings::fetch(&id, None), Ok(settings::Response::Viewer)) =>
                {
                    Status::Viewer
                }
                Ok(status) => status,
                Err(message) => Status::Failed(message),
            }
        }));
    }
}

#[derive(Default)]
pub(super) struct Batch {
    devices: Vec<Device>,
    applied: bool,
    error: bool,
}

fn local_status(saved: &[Plan], plan: &Plan) -> Status {
    let current = saved
        .iter()
        .find(|p| p.active && p.goals.hero == plan.goals.hero)
        .map(|p| (targets::digest(p), p.name.clone()));
    Status::from_read(State::Current(current), plan)
}

fn activate(saved: &[Plan], index: usize) -> Vec<Plan> {
    let mut next = saved.to_vec();
    for (i, p) in next.iter_mut().enumerate() {
        if p.goals.hero == saved[index].goals.hero {
            p.active = i == index;
        }
    }
    next
}

impl App {
    pub(super) fn all_targets(&self, m: &mut Planner) -> Outcome<()> {
        m.draft.check()?;
        let mut batch = Batch::default();
        if !cfg!(target_os = "macos") {
            batch.devices.push(Device {
                id: None,
                name: format!("{} · This device", self.local_device_name),
                status: local_status(&m.saved, &m.draft),
                task: None,
                reviewed: None,
            });
        }
        match peers::replica() {
            Ok(peer) => {
                let names = self.libraries();
                let mut remote = Vec::new();
                for id in peer.confirmed_pairs() {
                    let name = names
                        .iter()
                        .find(|(_, key, _)| key.strip_prefix("peer://") == Some(id.as_str()))
                        .map(|r| r.0.clone())
                        .or_else(|| self.device_names.get(&id).cloned())
                        .unwrap_or_else(|| format!("Paired device {}", remote.len() + 1));
                    let mut d = Device {
                        id: Some(id),
                        name,
                        status: Status::Denied,
                        task: None,
                        reviewed: None,
                    };
                    d.run(&m.draft, false);
                    remote.push(d);
                }
                remote.sort_by_key(|d| d.name.to_lowercase());
                batch.devices.extend(remote);
            }
            Err(_) => batch.error = true,
        }
        m.batch = batch;
        if m.page == Page::Targets {
            m.cursor = 0;
        } else {
            m.go(Page::Targets);
        }
        Ok(())
    }

    pub(super) fn target_panel(&self, ui: &mut Ui, input: &Input, m: &mut Planner) -> Outcome<()> {
        let batch = &mut m.batch;
        for d in &mut batch.devices {
            if let Some(task) = d.task.take_if(|t| t.is_finished()) {
                d.status = task
                    .join()
                    .unwrap_or_else(|_| Status::Failed("Device unavailable".into()));
            }
        }
        let busy = batch.devices.iter().any(|d| d.task.is_some());
        if busy {
            ui.ctx().request_repaint_after(Duration::from_millis(100));
        }
        let can_apply = batch.devices.iter().any(|d| d.status.actionable());
        ui.add(Label::new(title(&m.draft.name, 24.).color(PAPER)).truncate());
        ui.label(format!(
            "Replaces the {} target on each available gaming device. Other heroes keep their targets.",
            m.draft.goals.hero
        ));
        if batch.error {
            ui.colored_label(RED, "Could not read paired devices. Refresh to try again.");
        } else if batch.devices.is_empty() {
            ui.label("No paired gaming devices. Pair a device in Social.");
        }
        let action = if busy {
            if batch.applied {
                "Applying…"
            } else {
                "Checking…"
            }
        } else if !can_apply {
            "Apply to all"
        } else if batch.applied {
            "Retry failed"
        } else {
            "Apply to all"
        };
        m.cursor = (m.cursor as i32 + input.step).rem_euclid(2) as usize;
        if !busy && !can_apply {
            m.cursor = 1;
        }
        let mut apply = false;
        let mut refresh = false;
        ui.horizontal(|ui| {
            apply = ui
                .add_enabled_ui(!busy && can_apply, |ui| {
                    ui.add_sized([174., 40.], choice(action, m.cursor == 0))
                })
                .inner
                .clicked();
            refresh = ui
                .add_enabled_ui(!busy, |ui| {
                    ui.add_sized([140., 40.], choice("Refresh", m.cursor == 1))
                })
                .inner
                .clicked();
        });
        let confirmed = batch
            .devices
            .iter()
            .filter(|d| d.status == Status::Confirmed)
            .count();
        gallery::heading(ui, "Devices", format!("{confirmed} confirmed"));
        ScrollArea::vertical()
            .id_salt("target devices")
            .show(ui, |ui| {
                ui.scroll_with_delta(vec2(0., input.scroll - 54. * input.row as f32));
                for d in &batch.devices {
                    let (text, color) = if d.task.is_some() {
                        (action, DUST)
                    } else {
                        let color = match d.status {
                            Status::Confirmed => MINT,
                            Status::Ready(_) => PAPER,
                            Status::Denied | Status::Viewer => DUST,
                            _ => RED,
                        };
                        (d.status.label(), color)
                    };
                    ui.columns(2, |cols| {
                        cols[0].label(RichText::new(&d.name).color(GOLD).size(17.));
                        cols[1].label(RichText::new(text).color(color).size(17.));
                    });
                    ui.separator();
                }
                ui.label(small(
                    "Retry skips confirmed targets. Offline devices receive no automatic updates.",
                ));
            });
        if busy {
            return Ok(());
        }
        if refresh || input.accept && m.cursor == 1 {
            return self.all_targets(m);
        }
        if can_apply && (apply || input.accept && m.cursor == 0) {
            batch.applied = true;
            for d in &mut batch.devices {
                if !d.status.actionable() {
                    continue;
                }
                if d.id.is_some() {
                    d.run(&m.draft, true);
                } else if let Some(i) = m.index.filter(|&i| m.saved.get(i) == Some(&m.draft)) {
                    let next = activate(&m.saved, i);
                    d.status = match plans::replace(&m.saved, &next) {
                        Ok(()) => {
                            m.draft = next[i].clone();
                            m.saved = next;
                            Status::Confirmed
                        }
                        Err(e) => Status::Failed(e.to_string()),
                    };
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn build(hero: &str, name: &str, active: bool) -> Plan {
        Plan {
            name: name.into(),
            active,
            goals: plans::Goals {
                hero: hero.into(),
                ..Default::default()
            },
            ..Default::default()
        }
    }

    #[test]
    fn local_override_preserves_other_heroes_and_metadata() {
        let mut saved = vec![
            build("Beowulf", "First", true),
            build("Beowulf", "Second", false),
            build("Scarlet", "Keep", true),
        ];
        saved[0].favorite = true;
        let next = activate(&saved, 1);
        assert!(next[0].favorite && !next[0].active);
        assert_eq!(next[2], saved[2]);
        assert_eq!(local_status(&next, &saved[1]), Status::Confirmed);
    }

    #[test]
    fn mixed_results_retry_only_unconfirmed_devices() {
        let plan = build("Beowulf", "New", false);
        let matched = || State::Current(Some((targets::digest(&plan), plan.name.clone())));
        let offline = transfer(&plan, None, |_| Err("Offline".into())).unwrap_err();
        let confirmed = transfer(&plan, None, |req| {
            assert!(matches!(req, Request::Read(_)));
            Ok(matched())
        })
        .unwrap();
        assert_eq!(confirmed, Status::Confirmed);
        for skip in [confirmed, Status::Viewer, Status::Denied, Status::Changed] {
            assert!(!skip.actionable());
            assert!(transfer(&plan, Some(&skip), |_| panic!("unexpected request")).is_err());
        }
        let mut writes = 0;
        let retried = transfer(&plan, Some(&Status::Failed(offline)), |req| match req {
            Request::Read(hero) => {
                assert_eq!(hero, "Beowulf");
                Ok(State::Current(None))
            }
            Request::Set(None, name, goals) => {
                writes += 1;
                assert_eq!(goals, plan.goals);
                assert_eq!(name, plan.name);
                Ok(matched())
            }
            _ => panic!("unexpected mutation"),
        })
        .unwrap();
        assert_eq!((writes, retried), (1, Status::Confirmed));
    }

    #[test]
    fn concurrent_override_and_denied_reads_never_write() {
        let plan = build("Scarlet", "New", false);
        for (reply, expected) in [
            (
                State::Current(Some(("updated".into(), "Other".into()))),
                Status::Changed,
            ),
            (State::Denied, Status::Denied),
        ] {
            let mut response = Some(reply);
            let result = transfer(&plan, Some(&Status::Ready(None)), |req| {
                assert!(matches!(req, Request::Read(_)));
                Ok(response.take().unwrap())
            });
            assert_eq!(result, Ok(expected));
        }
    }
}
