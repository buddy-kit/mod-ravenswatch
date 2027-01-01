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
