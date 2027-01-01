use super::*;
use crate::plans::{self, Goals, Plan};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
pub(crate) enum Request {
    Read(String),
    Set(Option<String>, String, Goals),
    Clear(String, String),
}

#[derive(Serialize, Deserialize, Debug, PartialEq)]
pub(crate) enum State {
    Current(Option<(String, String)>),
    Denied,
    Conflict,
}

pub(crate) fn digest(plan: &Plan) -> String {
    blake3::hash(&serde_json::to_vec(&(&plan.name, &plan.goals)).unwrap())
        .to_hex()
        .to_string()
}

fn current(list: &[Plan], hero: &str) -> State {
    State::Current(
        list.iter()
            .find(|p| p.active && p.goals.hero == hero && p.check().is_ok())
            .map(|p| (digest(p), p.name.clone())),
    )
}

fn handle(path: &Path, req: Request) -> Result<State> {
    let load = || plans::load_at(path).map_err(|e| anyhow!("{e}"));
    let old = load()?;
    let (hero, expected, value) = match req {
        Request::Read(hero) => return Ok(current(&old, &hero)),
        Request::Clear(hero, expected) => (hero, Some(expected), None),
        Request::Set(expected, name, goals) => {
            let plan = Plan {
                name,
                goals,
                active: true,
                pinned: true,
                ..Default::default()
            };
            plan.check().map_err(|e| anyhow!("{e}"))?;
            (plan.goals.hero.clone(), expected, Some(plan))
        }
    };
    let State::Current(active) = current(&old, &hero) else {
        unreachable!()
    };
    if active.map(|a| a.0) != expected {
        return Ok(State::Conflict);
    }
    let mut next = old.clone();
    for p in &mut next {
        if p.goals.hero == hero {
            p.active = false;
        }
    }
    if let Some(plan) = value {
        if let Some(p) = next
            .iter_mut()
            .find(|p| p.name == plan.name && p.goals == plan.goals)
        {
            p.active = true;
        } else {
            next.push(plan);
        }
    }
    plans::replace_at(path, &old, &next).map_err(|e| anyhow!("{e}"))?;
    let saved = current(&load()?, &hero);
    ensure!(saved == current(&next, &hero), "Target changed");
    Ok(saved)
}

pub(super) fn reply(path: &Path, body: &[u8], allowed: bool) -> Result<Vec<u8>> {
    let state = if allowed {
        handle(path, serde_json::from_slice(body)?)?
    } else {
        State::Denied
    };
    Ok(serde_json::to_vec(&state)?)
}

pub(crate) fn fetch(id: &str, request: Request) -> std::result::Result<State, String> {
    let mut body = b"target-v1:".to_vec();
    body.extend(serde_json::to_vec(&request).map_err(|e| e.to_string())?);
    if body.len() > 1024 {
        return Err("Build exceeds the device message limit".into());
    }
    let send = || -> Result<State> {
        let peer = replica()?;
        let bytes = runtime()?.block_on(async {
            tokio::time::timeout(
                std::time::Duration::from_secs(8),
                host::request(&peer, id, &body),
            )
            .await?
        })?;
        Ok(serde_json::from_slice(&bytes)?)
    };
    send().map_err(|_| "Device offline or incompatible. Target unconfirmed.".into())
}

#[test]
fn targets_are_scoped_and_checked() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let path = tmp.path().join("builds.json");
    let g = Goals {
        hero: "Pied Piper".into(),
        talents: vec!["Virtuoso".into()],
        ..Default::default()
    };
    let set = || Request::Set(None, "Wind".into(), g.clone());
    assert_eq!(
        serde_json::from_slice::<State>(&reply(&path, &serde_json::to_vec(&set())?, false)?)?,
        State::Denied
    );
    assert!(!path.exists());
    let State::Current(Some((hash, _))) = handle(&path, set())? else {
        panic!()
    };
    assert_eq!(handle(&path, set())?, State::Conflict);
    assert_eq!(
        handle(&path, Request::Read("Beowulf".into()))?,
        State::Current(None)
    );
    assert_eq!(
        handle(&tmp.path().join("other"), Request::Read(g.hero.clone()))?,
        State::Current(None)
    );
    assert_eq!(
        handle(&path, Request::Clear(g.hero.clone(), hash))?,
        State::Current(None)
    );
    handle(&path, set())?;
    assert_eq!(plans::load_at(&path).unwrap().len(), 1);
    Ok(())
}
