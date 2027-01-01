use super::*;
use crate::peers::targets::{self, Request, State};

#[derive(Default)]
pub(super) struct Destination {
    key: Option<(String, String)>,
    task: Option<std::thread::JoinHandle<Result<State, String>>>,
    state: Option<State>,
    error: Option<String>,
    writing: bool,
}

impl Destination {
    pub(super) fn show_result(&self) -> bool {
        self.writing
    }
    fn send(&mut self, req: Request) {
        let id = self.key.as_ref().unwrap().0.clone();
        self.writing = !matches!(req, Request::Read(_));
        self.error = None;
        self.state = None;
        self.task = Some(std::thread::spawn(move || targets::fetch(&id, req)));
    }
    pub(super) fn poll(&mut self, ui: &mut Ui, id: &str, name: &str, hero: &str) {
        let key = (id.to_owned(), hero.to_owned());
        if self.key.as_ref() != Some(&key) {
            *self = Self {
                key: Some(key),
                ..Default::default()
            };
            self.send(Request::Read(hero.into()));
        }
        if let Some(task) = self.task.take_if(|t| t.is_finished()) {
            match task
                .join()
                .unwrap_or_else(|_| Err("Device unavailable".into()))
            {
                Ok(s) => self.state = Some(s),
                Err(e) => self.error = Some(e),
            }
        }
        let status = match &self.state {
            Some(State::Current(Some((_, name)))) => name.as_str(),
            Some(State::Current(None)) => "No active target",
            Some(State::Denied) => "Editing unavailable on this device",
            Some(State::Conflict) => "Changed elsewhere. Refresh first.",
            None if self.task.is_some() => {
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_millis(100));
                if self.writing {
                    "Confirming…"
                } else {
                    "Reading…"
                }
            }
            _ => self.error.as_deref().unwrap_or("Unknown"),
        };
        let verified = if self.writing && matches!(self.state, Some(State::Current(_))) {
            "Confirmed · "
        } else {
            ""
        };
        ui.label(small(format!("{name} · {hero} · {verified}{status}")));
    }
    pub(super) fn active(&self, p: &Plan) -> bool {
        matches!(&self.state,Some(State::Current(Some((hash,_)))) if *hash==targets::digest(p))
    }
    pub(super) fn ready(&self) -> bool {
        matches!(self.state, Some(State::Current(_)))
    }
    pub(super) fn update(&mut self, p: &Plan, allow_clear: bool) -> Outcome<()> {
        if self.task.is_some() {
            return Ok(());
        }
        if !self.ready() {
            self.send(Request::Read(p.goals.hero.clone()));
            return Ok(());
        }
        p.check()?;
        let expected = match &self.state {
            Some(State::Current(Some((hash, _)))) => Some(hash.clone()),
            _ => None,
        };
        if allow_clear && self.active(p) {
            self.send(Request::Clear(p.goals.hero.clone(), expected.unwrap()));
        } else {
            self.send(Request::Set(expected, p.name.clone(), p.goals.clone()));
        }
        Ok(())
    }
}

// One read per distinct hero. Discard the receiver when the selected device changes.
#[derive(Default)]
pub(super) struct TargetList {
    device: String,
    hashes: std::collections::BTreeMap<String, String>,
    reads: Option<std::sync::mpsc::Receiver<Option<(String, Option<String>)>>>,
    refresh: Option<std::time::Instant>,
}

impl TargetList {
    pub(super) fn poll(&mut self, ui: &Ui, id: &str, plans: &[Plan]) {
        use std::{
            sync::mpsc,
            time::{Duration, Instant},
        };
        if self.device != id {
            *self = Self {
                device: id.into(),
                ..Default::default()
            };
        }
        let now = Instant::now();
        if self.reads.is_none() && self.refresh.is_none_or(|t| t <= now) && !plans.is_empty() {
            let mut heroes = Vec::new();
            for p in plans {
                if !heroes.contains(&p.goals.hero) {
                    heroes.push(p.goals.hero.clone());
                }
            }
            let (send, recv) = mpsc::channel();
            let peer = id.to_owned();
            std::thread::spawn(move || {
                for hero in heroes {
                    let result = targets::fetch(&peer, Request::Read(hero.clone()));
                    let hash = match result {
                        Ok(State::Current(target)) => target.map(|(hash, _)| hash),
                        _ => {
                            let _ = send.send(None);
                            break;
                        }
                    };
                    if send.send(Some((hero, hash))).is_err() {
                        break;
                    }
                }
            });
            self.reads = Some(recv);
        }
        if let Some(recv) = &self.reads {
            loop {
                match recv.try_recv() {
                    Ok(Some((hero, Some(hash)))) => {
                        self.hashes.insert(hero, hash);
                    }
                    Ok(None) => self.hashes.clear(),
                    Ok(Some((hero, None))) => {
                        self.hashes.remove(&hero);
                    }
                    Err(mpsc::TryRecvError::Empty) => {
                        ui.ctx().request_repaint_after(Duration::from_millis(100));
                        break;
                    }
                    Err(mpsc::TryRecvError::Disconnected) => {
                        self.reads = None;
                        self.refresh = Some(now + Duration::from_secs(30));
                        break;
                    }
                }
            }
        }
        if let Some(next) = self.refresh
            && self.reads.is_none()
        {
            ui.ctx()
                .request_repaint_after(next.saturating_duration_since(now));
        }
    }

    pub(super) fn active(&self, plan: &Plan, local: bool, remote: Option<&str>) -> bool {
        match remote {
            None => local && plan.active,
            Some(id) => {
                id == self.device
                    && self
                        .hashes
                        .get(&plan.goals.hero)
                        .is_some_and(|h| *h == targets::digest(plan))
            }
        }
    }
}

#[test]
fn target_badges_match_device_and_exact_build() {
    let mut p = Plan::default();
    p.active = true;
    p.goals.hero = "Beowulf".into();
    let mut list = TargetList {
        device: "selected".into(),
        ..Default::default()
    };
    assert!(list.active(&p, true, None));
    assert!(!list.active(&p, false, None));
    assert!(!list.active(&p, false, Some("selected")));
    list.hashes
        .insert(p.goals.hero.clone(), targets::digest(&p));
    p.active = false;
    assert!(list.active(&p, false, Some("selected")));
    assert!(!list.active(&p, false, Some("other")));
    p.goals.talents.push("Furnace".into());
    assert!(!list.active(&p, false, Some("selected")));
}
