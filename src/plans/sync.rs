//! Reconcile the editor's v1 file with the private device collection under one lock.
use super::{Plan, load_at};
use anyhow::{Result, anyhow, ensure};
use buddy_net::collections::Collection;
use serde::{Deserialize, Serialize};
use std::{fs, path::Path};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Revision {
    id: String,
    rev: String,
    pub conflict: bool,
}

fn payload(p: &Plan) -> Result<serde_json::Value> {
    p.check().map_err(|e| anyhow!("{e}"))?;
    let mut plan = p.clone();
    plan.sync = None;
    plan.active = false;
    plan.pinned = false;
    Ok(serde_json::to_value(plan)?)
}

fn reconcile(
    c: &mut Collection,
    mut plans: Vec<Plan>,
    incoming: Option<Collection>,
) -> Result<Vec<Plan>> {
    let old: Vec<_> = c
        .entries()
        .map(|(id, rev, _, _)| (id.to_owned(), rev.to_owned()))
        .collect();
    for (id, rev) in old {
        if !plans
            .iter()
            .any(|p| p.sync.as_ref().is_some_and(|s| s.id == id && s.rev == rev))
        {
            c.remove(&id, &rev)?;
        }
    }
    for p in &mut plans {
        if p.pinned {
            continue;
        }
        let data = payload(p)?;
        let (id, rev) = if let Some(s) = &p.sync {
            let current = c
                .entries()
                .find(|(id, r, _, _)| (*id, *r) == (&s.id, &s.rev))
                .ok_or_else(|| anyhow!("Build revision missing"))?
                .2;
            if *current == data {
                continue;
            }
            c.edit(&s.id, &s.rev, data)?
        } else {
            c.insert(data)?
        };
        p.sync = Some(Revision {
            id,
            rev,
            conflict: false,
        });
    }
    if let Some(remote) = incoming {
        c.merge(remote)?;
    }
    c.validate()?;
    let mut remaining = std::collections::BTreeMap::new();
    for (id, rev, v, conflict) in c.entries() {
        let mut p: Plan = serde_json::from_value(v.clone())?;
        ensure!(payload(&p)? == *v, "Invalid private build");
        p.sync = Some(Revision {
            id: id.into(),
            rev: rev.into(),
            conflict,
        });
        remaining.insert((id.to_owned(), rev.to_owned()), p);
    }
    plans.retain_mut(|p| {
        if let Some(s) = &p.sync
            && let Some(mut fresh) = remaining.remove(&(s.id.clone(), s.rev.clone()))
        {
            fresh.active = p.active;
            *p = fresh;
            return true;
        }
        // An external revision must never change guidance mid-run.
        p.pinned = true;
        p.sync = None;
        p.active
    });
    for p in remaining.into_values() {
        if let Some(target) = plans.iter_mut().find(|t| {
            t.pinned
                && t.name == p.name
                && t.favorite == p.favorite
                && t.goals == p.goals
                && t.slots == p.slots
                && t.tiers == p.tiers
        }) {
            *target = Plan { active: true, ..p };
        } else {
            plans.push(p)
        }
    }
    Ok(plans)
}

fn write(path: &Path, bytes: &[u8]) -> Result<()> {
    crate::library::atomic(path, bytes).map_err(|e| anyhow!("{e}"))
}

pub(super) fn recover(path: &Path) -> Result<()> {
    let pending = path.with_extension("pending");
    if pending.try_exists()? {
        let (state, plans): (Collection, Vec<Plan>) = serde_json::from_slice(&fs::read(&pending)?)?;
        write(&path.with_extension("sync"), &serde_json::to_vec(&state)?)?;
        write(path, &serde_json::to_vec(&plans)?)?;
        fs::remove_file(pending)?;
    }
    Ok(())
}

pub fn update(path: &Path, incoming: Option<Collection>) -> Result<Collection> {
    fs::create_dir_all(path.parent().unwrap())?;
    let lock = fs::File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(path.with_extension("lock"))?;
    lock.try_lock()?;
    recover(path)?;
    let history = path.with_extension("sync");
    let mut state: Collection = if history.try_exists()? {
        serde_json::from_slice(&fs::read(&history)?)?
    } else {
        Collection::default()
    };
    state.validate()?;
    let current = load_at(path).map_err(|e| anyhow!("{e}"))?;
    let before = state.clone();
    let next = reconcile(&mut state, current.clone(), incoming)?;
    if next != current || state != before {
        ensure!(
            serde_json::to_vec(&next)?.len() <= 4 << 20,
            "Build library full"
        );
        write(
            &path.with_extension("pending"),
            &serde_json::to_vec(&(&state, &next))?,
        )?;
        recover(path)?;
    }
    Ok(state)
}

#[test]
fn same_name_conflicts_retry_and_local_target() -> Result<()> {
    use super::{Goal, Goals};
    let plan = Plan {
        name: "Night".into(),
        goals: Goals {
            hero: "Beowulf".into(),
            items: vec![Goal {
                id: "Damage_Attack".into(),
                count: 2,
            }],
            ..Default::default()
        },
        ..Default::default()
    };
    let (mut a, mut b) = (Collection::default(), Collection::default());
    let mut aa = reconcile(
        &mut a,
        vec![Plan {
            active: true,
            ..plan.clone()
        }],
        None,
    )?;
    let mut bb = reconcile(
        &mut b,
        vec![Plan {
            favorite: true,
            ..plan
        }],
        Some(a.clone()),
    )?;
    assert_eq!(bb.len(), 2);
    assert!(!bb.iter().any(|p| p.active));
    bb[1].name = "New".into();
    bb[1].goals.items[0].count = 3;
    bb = reconcile(&mut b, bb, None)?;
    aa = reconcile(&mut a, aa, Some(b.clone()))?;
    assert!(aa[0].active && aa[0].pinned);
    assert_eq!(aa.len(), 3);
    assert_eq!(aa, reconcile(&mut a, aa.clone(), Some(b.clone()))?);
    aa.retain(|p| p.name != "New");
    bb[1].name = "Offline".into();
    aa = reconcile(&mut a, aa, None)?;
    bb = reconcile(&mut b, bb, Some(a.clone()))?;
    aa = reconcile(&mut a, aa, Some(b.clone()))?;
    assert_eq!(a, b);
    assert!(
        aa.iter()
            .any(|p| p.name == "Offline" && p.sync.as_ref().unwrap().conflict)
    );
    assert_eq!(bb.len(), 2);
    assert!(aa[0].active);
    Ok(())
}

#[test]
fn separate_libraries_recover_interrupted_commit_and_converge() -> Result<()> {
    let dir = crate::library::tests::Temp::new();
    let a = dir.0.join("a.json");
    let b = dir.0.join("b.json");
    let plan = Plan {
        name: "Tune".into(),
        active: true,
        goals: super::Goals {
            hero: "Pied Piper".into(),
            talents: vec!["Virtuoso".into()],
            items: vec![],
        },
        tiers: [("Virtuoso".into(), "Epic".into())].into(),
        ..Default::default()
    };
    fs::write(&a, serde_json::to_vec(&[plan])?)?;
    let original = update(&a, None)?;
    let replica = update(&b, Some(original.clone()))?;
    let mut rows = load_at(&b).unwrap();
    assert!(!rows[0].active);
    assert_eq!(rows[0].tiers["Virtuoso"], "Epic");
    rows[0].name = "Edited".into();
    let mut state = replica;
    let next = reconcile(&mut state, rows, None)?;
    write(
        &b.with_extension("pending"),
        &serde_json::to_vec(&(&state, &next))?,
    )?;
    assert_eq!(update(&b, Some(original))?, state);
    assert_eq!(update(&a, Some(state.clone()))?, state);
    let rows = load_at(&a).unwrap();
    assert!(rows.iter().any(|p| p.active && p.name == "Tune"));
    assert!(rows.iter().any(|p| !p.active && p.name == "Edited"));
    Ok(())
}
