//! Hungry Grass ownership survives Death's Door. Health gains and total
//! damage are not evidence of orb pickups.
use crate::{coach, coach::Row, party};

pub(crate) const ID: &str = "Temp_Dmg_Per_Health_Globe";

pub(crate) struct Sample {
    run: u64,
    chapter: u64,
    hero: String,
    size: u64,
    epoch: Option<u64>,
    doors: u64,
    up: bool,
}

impl Sample {
    pub(crate) fn read(row: &Row) -> Option<Self> {
        if row.get("item_stacks")?.get(ID)?.as_u64()? != 1
            || row.get("inventory_status")? != "reconciled"
            || row.get("bridge_provider")? != "native"
            || row.get("game_build")? != "verified"
            || coach::limited(row)
            || [
                "transformed_hero",
                "hero_unresolved",
                "hero_binding_lost",
                "recovered_event",
                "review_inventory_unknown",
            ]
            .iter()
            .any(|k| row.contains_key(*k))
        {
            return None;
        }
        let size = row.get("hero_count")?.as_u64()?;
        let doors = row.get("deathdoor_hero_count")?.as_u64()?;
        let hp = row.get("hp")?.as_f64()?;
        if !(1..=4).contains(&size)
            || row.get("game_session_size")?.as_u64()? != size
            || (size == 1 && coach::party(row))
            || (size > 1 && !party::confirmed_local(row))
            || doors > size
            || hp < 0.
            || (hp > 0. && doors == size)
        {
            return None;
        }
        Some(Self {
            run: row.get("combat_run")?.as_u64()?,
            chapter: row.get("chapter")?.as_u64()?,
            hero: row.get("hero_name")?.as_str()?.to_owned(),
            size,
            epoch: row.get("party_epoch").and_then(|v| v.as_u64()),
            doors,
            up: hp > 0.,
        })
    }

    fn same_owner(&self, before: &Self) -> bool {
        self.run == before.run
            && self.chapter == before.chapter
            && self.hero == before.hero
            && self.size == before.size
            && self.epoch == before.epoch
    }

    pub(crate) fn reset_from(&self, before: &Self) -> bool {
        self.same_owner(before) && before.up && !self.up && before.doors + 1 == self.doors
    }
}

#[cfg(any(windows, target_os = "linux", test))]
#[derive(Default)]
pub(crate) struct Tracker {
    last: Option<(std::time::Instant, Sample)>,
    pending: bool,
}

#[cfg(any(windows, target_os = "linux", test))]
impl Tracker {
    // Defer the notice until standing again. Never carry it through a gap.
    pub(crate) fn observe(&mut self, row: &Row, now: std::time::Instant) -> Option<bool> {
        let Some(next) = Sample::read(row) else {
            *self = Self::default();
            return None;
        };
        let prior = self.last.as_ref().filter(|(at, old)| {
            now.checked_duration_since(*at)
                .is_some_and(|dt| dt <= std::time::Duration::from_millis(1500))
                && next.same_owner(old)
        });
        let notify =
            self.pending && next.up && prior.is_some_and(|(_, old)| old.doors == next.doors + 1);
        self.pending = !next.up
            && prior
                .is_some_and(|(_, old)| next.reset_from(old) || (self.pending && next.doors > 0));
        let result = prior.map(|_| notify);
        self.last = Some((now, next));
        result
    }
}
