use super::*;

struct Down<'a> {
    mark: usize,
    hero: Option<&'a str>,
    debit: Option<usize>,
}

fn summary(hero: Option<&str>, duration: u64, feather: bool, altar: bool) -> String {
    let who = hero.map_or_else(|| "Revived".into(), |name| format!("{name} revived"));
    let how = if altar {
        " at altar"
    } else if feather {
        " by a feather"
    } else {
        ""
    };
    let seconds = duration.saturating_add(500) / 1000;
    if seconds == 0 {
        format!("{who}{how}")
    } else {
        format!("{who}{how} in {seconds}s")
    }
}

fn continuous(a: &Frame, b: &Frame) -> bool {
    let clock = |f: &Frame| f.anchor.as_ref().map_or(f.ms, |(_, ms)| *ms);
    clock(b).checked_sub(clock(a)).is_some_and(|dt| dt <= 2500)
        && a.party.len() == b.party.len()
        && a.party.iter().zip(b.party.iter()).all(|(x, y)| {
            hero(x) == hero(y)
                && num(x, "epoch") == num(y, "epoch")
                && num(x, "slot") == num(y, "slot")
        })
        && [
            "hero_count",
            "game_session_size",
            "party_epoch",
            "is_connected_to_session",
        ]
        .iter()
        .all(|key| a.party[0].get(*key) == b.party[0].get(*key))
}

// One recording part at a time, after its replay clock has been normalized.
pub(super) fn collect(run: &mut Run, start: usize) {
    let mut pending: Vec<Down> = Vec::new();
    let mut losses = Vec::new();
    let mut consumed = std::collections::BTreeSet::new();
    for i in start + 1..run.frames.len() {
        let prev_frame = &run.frames[i - 1];
        let frame = &run.frames[i];
        let prev = &prev_frame.party[0];
        let r = &frame.party[0];
        if prev_frame.gap
            || frame.gap
            || r.contains_key("recovered_event")
            || num(prev, "chapter") != num(r, "chapter")
            || num(prev, "combat_run") != num(r, "combat_run")
        {
            pending.clear();
            continue;
        }
        let increased = |key| matches!((num(prev, key), num(r, key)), (Some(a), Some(b)) if b > a);
        let doors = (
            num(prev, "deathdoor_hero_count"),
            num(r, "deathdoor_hero_count"),
        );
        let down = increased("deathdoor_hero_count");
        let death = increased("hero_deaths");
        let token = increased("token_revives");
        let altar = increased("altar_revives");
        let revived = increased("hero_revives");
        let debit = num(r, "revives").filter(|&n| num(prev, "revives").is_some_and(|old| n < old));
        let changed = doors.0 != doors.1 || death || token || altar || revived || debit.is_some();
        if pending.is_empty() && !changed {
            continue;
        }
        let linked = continuous(prev_frame, frame)
            && doors.0.zip(doors.1).is_none_or(|(a, b)| a.abs_diff(b) <= 1);
        if !linked {
            pending.clear();
        }
        if !changed {
            continue;
        }
        let multiplayer = frame.party.len() > 1 || crate::coach::party(r);
        let solo = num(r, "hero_count") == Some(1)
            && !multiplayer
            && num(r, "game_session_size").is_none_or(|n| n == 1);
        let transition = party::health_transition(prev_frame, frame);
        let partner = || party::standing_partner(prev_frame, frame);
        let mark = |label| Mark {
            sample: Some(i),
            note: None,
            ms: frame.ms,
            kind: Kind::Loss,
            label,
            theft: None,
        };

        if down || death {
            let name = if down {
                transition.or_else(partner)
            } else {
                None
            };
            let label = if down {
                match name {
                    Some(name) => format!("{name} entered Death’s Door"),
                    None if solo => "Entered Death’s Door".into(),
                    None => "Party member entered Death’s Door".into(),
                }
            } else if multiplayer {
                "Party member died".into()
            } else {
                "Hero death".into()
            };
            // A party count cannot identify a player. Keep ambiguous events separate.
            if linked && (!multiplayer || name.is_some()) && !pending.iter().any(|d| d.hero == name)
            {
                pending.push(Down {
                    mark: losses.len(),
                    hero: name,
                    debit: None,
                });
            } else {
                pending.clear();
            }
            losses.push(mark(label));
            if linked && down
                && (solo || transition == Some(hero(r)))
                && let Some(after) = crate::grass::Sample::read(r)
                && let Some(before) = crate::grass::Sample::read(prev)
                && after.reset_from(&before)
            {
                losses.push(mark("Hungry Grass · damage bonus reset".into()));
            }
        }
        // Keep the debit visible until the same player is seen standing again.
        if let Some(n) = debit.filter(|_| !token) {
            if let [only] = pending.as_mut_slice()
                && only.debit.is_none()
                && num(prev, "revives") == n.checked_add(1)
                && (!multiplayer || matches!(doors, (Some(1), Some(1 | 0)) | (Some(0), Some(1))))
            {
                only.debit = Some(losses.len());
            }
            let label = if multiplayer {
                "Shared feathers"
            } else {
                "Feathers remaining"
            };
            losses.push(mark(format!("{label} · {n}")));
        }
        if down && !(token || altar || revived) {
            continue;
        }
        let name = if down {
            // A simultaneous revival must belong to a different incident.
            pending.clear();
            None
        } else {
            transition.or_else(|| revived.then(partner).flatten())
        };
        let stood_up = solo
            && doors == (Some(1), Some(0))
            && prev.get("hp").and_then(Value::as_f64) == Some(0.)
            && r.get("hp")
                .and_then(Value::as_f64)
                .is_some_and(|hp| hp > 0.);
        if token || altar || revived || name.is_some() || stood_up {
            if !death
                && let Some(index) = pending.iter().position(|d| d.hero == name)
                && !(token && altar)
            {
                let d = pending.remove(index);
                let elapsed = frame.ms.saturating_sub(losses[d.mark].ms);
                // Prefer explicit legacy counters over a change in the shared balance.
                let feather = token || (d.debit.is_some() && !r.contains_key("token_revives"));
                losses[d.mark].label = summary(name, elapsed, feather, altar);
                if let Some(debit) = d.debit.filter(|_| feather && !altar) {
                    consumed.insert(debit);
                }
            } else {
                let label = if token {
                    "Feather revival".into()
                } else if altar {
                    "Altar revival".into()
                } else if let Some(name) = name {
                    format!("{name} revived")
                } else if multiplayer {
                    "Party member revived".into()
                } else {
                    "Hero revived".into()
                };
                losses.push(mark(label));
            }
        }
        // A timer expiring at zero health is not a revival.
        if doors == (Some(1), Some(0)) || (doors.0 != doors.1 && name.is_none()) {
            pending.clear();
        }
    }
    if !losses.is_empty() {
        run.marks.extend(
            losses
                .into_iter()
                .enumerate()
                .filter_map(|(i, m)| (!consumed.contains(&i)).then_some(m)),
        );
        run.marks
            .sort_by_key(|m| (m.ms, m.sample, m.kind == Kind::Result));
    }
}
