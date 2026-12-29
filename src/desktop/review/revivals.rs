use super::*;

// Read one recording part after its replay clock has been normalized.
pub(super) fn collect(run: &mut Run, start: usize) {
    let mut changes = Vec::new();
    let before = run.marks.len();
    for (i, pair) in run.frames[start..].windows(2).enumerate() {
        let [prev_frame, frame] = pair else {
            unreachable!()
        };
        let prev = &prev_frame.party[0];
        let r = &frame.party[0];
        if prev_frame.gap
            || frame.gap
            || r.contains_key("recovered_event")
            || num(prev, "chapter") != num(r, "chapter")
            || num(prev, "combat_run") != num(r, "combat_run")
        {
            continue;
        }
        let increased =
            |field| matches!((num(prev, field), num(r, field)), (Some(a), Some(b)) if b > a);
        let down = increased("deathdoor_hero_count");
        let multiplayer = frame.party.len() > 1 || crate::coach::party(r);
        let solo = num(r, "hero_count") == Some(1)
            && !multiplayer
            && num(r, "game_session_size").is_none_or(|n| n == 1);
        let partner = || party::standing_partner(prev_frame, frame);
        let transition = party::health_transition(prev_frame, frame);
        if down && let Some(name) = transition.or_else(partner) {
            changes.push((Kind::Loss, format!("{name} entered Death’s Door")));
        } else if down {
            changes.push((
                Kind::Loss,
                if solo {
                    "Entered Death’s Door"
                } else {
                    "Party member entered Death’s Door"
                }
                .into(),
            ));
        }
        if increased("hero_deaths") && !(down && (solo || multiplayer)) {
            let label = if multiplayer {
                "Party member died"
            } else {
                "Hero death"
            };
            changes.push((Kind::Loss, label.into()));
        }
        let token = increased("token_revives");
        let altar = increased("altar_revives");
        if !token
            && !altar
            && !down
            && let Some(name) =
                transition.or_else(|| increased("hero_revives").then(partner).flatten())
        {
            changes.push((Kind::Loss, format!("{name} revived")));
        } else if increased("hero_revives") && !token && !altar {
            let label = if multiplayer {
                "Party member revived"
            } else {
                "Hero revived"
            };
            changes.push((Kind::Loss, label.into()));
        }
        if altar {
            changes.push((Kind::Loss, "Altar revival".into()));
        }
        if token {
            changes.push((Kind::Loss, "Feather revival".into()));
        } else if let Some(n) = num(r, "revives")
            && num(prev, "revives").is_some_and(|old| n < old)
        {
            let label = if multiplayer {
                "Shared feathers"
            } else {
                "Feathers remaining"
            };
            changes.push((Kind::Loss, format!("{label} · {n}")));
        }

        for (kind, label) in changes.drain(..) {
            run.marks.push(Mark {
                sample: Some(start + i + 1),
                note: None,
                ms: frame.ms,
                kind,
                label,
                theft: None,
            });
        }
    }
    if before != run.marks.len() {
        run.marks
            .sort_by_key(|m| (m.ms, m.sample, m.kind == Kind::Result));
    }
}
