//! Infer theft only from a contiguous damage sample with the observed debit.
use super::{Row, num, text};

#[derive(Default)]
pub(super) struct Tracker {
    previous: Option<Sample>,
    last_combat: Option<u64>,
    group: Option<Group>,
}

struct Sample {
    ms: u64,
    chapter: u64,
    shards: u64,
    hp: f64,
    damage: Option<f64>,
    play: Option<u64>,
}

struct Group {
    start: u64,
    last: u64,
    play: Option<u64>,
    total: u64,
    hits: u64,
}

impl Sample {
    fn read(ms: u64, row: &Row) -> Option<Self> {
        let amount = row.get("shards")?.as_f64()?;
        if amount < 0.
            || amount.fract() != 0.
            || !text(row, "selection_kind").is_empty()
            || !text(row, "selection_screen").is_empty()
            || ["shop", "shards_lost_instead_of_life", "shards_on_damage"]
                .iter()
                .any(|k| {
                    row.get(*k)
                        .is_some_and(|v| v.as_f64() != Some(0.) && v.as_bool() != Some(false))
                })
        {
            return None;
        }
        Some(Self {
            ms,
            chapter: num(row, "chapter")?,
            shards: amount as u64,
            hp: row.get("hp")?.as_f64()?,
            damage: row.get("damage").and_then(|v| v.as_f64()),
            play: num(row, "play_ms"),
        })
    }
}

impl Tracker {
    pub(super) fn observe(&mut self, ms: u64, row: &Row) -> Option<[u64; 3]> {
        let current = Sample::read(ms, row);
        let old = std::mem::replace(&mut self.previous, current);
        let (Some(a), Some(b)) = (old, self.previous.as_ref()) else {
            self.group = None;
            return None;
        };
        if a.chapter != b.chapter
            || a.hp <= 0.
            || ms < a.ms
            || ms.saturating_sub(a.ms) > 1500
            || a.play.zip(b.play).is_some_and(|(x, y)| y < x)
        {
            self.group = None;
            return None;
        }
        // Pickups between waves do not end a fight. Time without combat does.
        if self
            .last_combat
            .is_none_or(|t| ms.saturating_sub(t) > 20_000)
            || self
                .group
                .as_ref()
                .is_some_and(|g| ms.saturating_sub(g.last) > 40_000)
        {
            self.group = None;
        }
        let hit = b.hp < a.hp;
        if hit || a.damage.zip(b.damage).is_some_and(|(x, y)| y > x) {
            self.last_combat = Some(ms);
        }
        if b.shards >= a.shards {
            return None;
        }
        let loss = a.shards - b.shards;
        if !hit || loss != a.shards.min(10) || (loss < 10 && self.group.is_none()) {
            self.group = None;
            return None;
        }
        let group = self.group.get_or_insert(Group {
            start: ms,
            last: ms,
            play: b.play,
            total: 0,
            hits: 0,
        });
        group.total += loss;
        group.hits += 1;
        group.last = ms;
        let duration = group
            .play
            .zip(b.play)
            .and_then(|(x, y)| y.checked_sub(x))
            .unwrap_or(ms - group.start);
        Some([group.total, group.hits, duration])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn sample(shards: u64, hp: u64) -> Row {
        json!({"shards":shards as f64,"hp":hp,"chapter":1,"level":6,"damage":500})
            .as_object()
            .unwrap()
            .clone()
    }

    #[test]
    fn pickups_between_waves_preserve_the_first_hit_and_count_the_final_partial_debit() {
        let mut tracker = Tracker::default();
        let mut shards = 35;
        let mut hp = 310;
        let mut result = None;
        for sec in 0..=68 {
            match sec {
                1 | 2 | 13 | 46 | 47 | 66 | 67 | 68 => {
                    shards = u64::saturating_sub(shards, 10);
                    hp -= 30;
                }
                27 => shards += 43,
                _ => {}
            }
            let mut r = sample(shards, hp);
            if sec >= 30 {
                r.insert("damage".into(), json!(700));
            }
            result = tracker.observe(sec * 1000, &r);
        }
        assert_eq!(result, Some([78, 8, 67000]));
    }

    #[test]
    fn spending_conversion_and_gaps_are_not_theft() {
        for flag in [
            json!({"shop":1}),
            json!({"selection_kind":"refugee"}),
            json!({"shards_on_damage":2}),
            json!({"shards_lost_instead_of_life":1}),
            json!({"chapter":2}),
            json!({"hp":300}),
            json!({"shards":5}),
        ] {
            let mut t = Tracker::default();
            t.observe(0, &sample(30, 300));
            let mut row = sample(20, 270);
            row.extend(flag.as_object().unwrap().clone());
            assert_eq!(t.observe(200, &row), None);
        }
        let mut t = Tracker::default();
        t.observe(0, &sample(30, 300));
        assert_eq!(t.observe(3000, &sample(20, 270)), None);
        assert_eq!(t.observe(3200, &sample(10, 240)), Some([10, 1, 0]));
        for i in 4..26 {
            t.observe(i * 1000, &sample(10, 240));
        }
        assert_eq!(t.observe(26000, &sample(0, 200)), Some([10, 1, 0]));
    }

    #[test]
    fn chronicle_groups_on_the_first_frame_and_survives_chapter_join() {
        let tmp = crate::library::tests::Temp::new();
        let data = [
            sample(25, 300),
            sample(15, 270),
            sample(5, 240),
            sample(0, 210),
        ]
        .into_iter()
        .enumerate()
        .map(|(i, data)| {
            json!({"version":1,"elapsed_ms":i*1000,"snapshot":{"status":"fresh","data":data}})
                .to_string()
        })
        .collect::<Vec<_>>()
        .join("\n");
        std::fs::write(tmp.recordings().join("chapter.jsonl"), data).unwrap();
        let r = super::super::Index::default()
            .scan(&tmp.0)
            .unwrap()
            .remove(0);
        let mut joined = (*r).clone();
        joined.append(&r, &[]);
        let losses: Vec<_> = joined.marks.iter().filter(|m| m.theft.is_some()).collect();
        assert_eq!(losses.len(), 2);
        assert_eq!(losses[0].ms, 1000);
        for m in losses {
            assert_eq!(m.label, "Shards stolen · 25");
            assert_eq!(m.theft, Some([3, 2000]));
        }
    }
}
