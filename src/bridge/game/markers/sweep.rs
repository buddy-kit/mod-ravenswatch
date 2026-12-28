//! Interleave regions so a short chapter can sample distant allocations.
//! Split ranges only at slice boundaries, with no per-page allocation.
use super::Region;
use std::collections::VecDeque;

const SLICE: u64 = 256 * 1024;
const LANES: u64 = 16;

#[derive(Default)]
pub(super) struct Sweep {
    lanes: VecDeque<VecDeque<Region>>,
    priority: VecDeque<Region>,
    ordinary_next: bool,
    seeded: bool,
    pub priority_reads: usize,
}

impl Sweep {
    pub fn new(ranges: Vec<Region>) -> Self {
        let slices = |r: &Region| r.end.saturating_sub(r.start).div_ceil(SLICE);
        let width = ranges.iter().map(slices).sum::<u64>().div_ceil(LANES);
        let mut lanes = VecDeque::new();
        let mut lane = VecDeque::new();
        let mut free = width;
        for mut range in ranges.into_iter().rev() {
            while !range.is_empty() {
                let count = slices(&range).min(free);
                let end = (range.start + count * SLICE).min(range.end);
                lane.push_back(range.start..end);
                range.start = end;
                free -= count;
                if free == 0 {
                    lanes.push_back(std::mem::take(&mut lane));
                    free = width;
                }
            }
        }
        if !lane.is_empty() {
            lanes.push_back(lane);
        }
        Self {
            lanes,
            ..Default::default()
        }
    }

    pub fn is_empty(&self) -> bool {
        self.lanes.is_empty() && self.priority.is_empty()
    }

    // Move only unread slices containing confirmed live tiles. Other entities
    // in the same allocation still require full validation and confirmation.
    pub fn prioritize(&mut self, entities: impl Iterator<Item = u64>) {
        if self.seeded || self.lanes.is_empty() {
            return;
        }
        let mut anchors: Vec<_> = entities.collect();
        if anchors.is_empty() {
            return;
        }
        anchors.sort_unstable();
        self.seeded = true;
        for lane in &mut self.lanes {
            let mut rest = VecDeque::new();
            for mut range in lane.drain(..) {
                let first = anchors.partition_point(|&x| x < range.start);
                for &x in &anchors[first..] {
                    if x >= range.end {
                        break;
                    }
                    if x < range.start {
                        continue;
                    }
                    let start = range.start + (x - range.start) / SLICE * SLICE;
                    if start > range.start {
                        rest.push_back(range.start..start);
                    }
                    range.start = (start + SLICE).min(range.end);
                    self.priority.push_back(start..range.start);
                }
                if !range.is_empty() {
                    rest.push_back(range);
                }
            }
            *lane = rest;
        }
        self.lanes.retain(|lane| !lane.is_empty());
    }

    pub fn next_slice(&mut self) -> Option<Region> {
        if (!self.ordinary_next || self.lanes.is_empty())
            && let Some(page) = self.priority.pop_front()
        {
            self.ordinary_next = true;
            self.priority_reads += 1;
            return Some(page);
        }
        self.ordinary_next = false;
        let lane = self.lanes.front_mut()?;
        let range = lane.front_mut()?;
        let end = (range.start + SLICE).min(range.end);
        let slice = range.start..end;
        range.start = end;
        if range.is_empty() {
            lane.pop_front();
        }
        if lane.is_empty() {
            self.lanes.pop_front();
        } else {
            self.lanes.rotate_left(1);
        }
        Some(slice)
    }
}

#[test]
fn distant_pages_arrive_early_without_gaps_overlap_or_extra_reads() {
    let end = (1024 << 20) + 32;
    let mut sweep = Sweep::new(vec![end + 8..end + 104, 0..end]);
    let mut pages = std::iter::from_fn(|| sweep.next_slice()).collect::<Vec<_>>();
    assert_eq!(pages[0], 0..SLICE);
    assert!(pages[..16].iter().any(|r| r.start >= 900 << 20));
    assert_eq!(pages.len(), 4098);
    pages.sort_by_key(|r| r.start);
    assert_eq!(pages.pop(), Some(end + 8..end + 104));
    for (i, page) in pages.into_iter().enumerate() {
        let start = i as u64 * SLICE;
        assert_eq!(page, start..(start + SLICE).min(end));
    }
    assert!(sweep.is_empty());
    assert!(Sweep::new(vec![]).next_slice().is_none());
}

#[test]
fn live_tile_slices_move_forward_once_without_starving_or_rereading() {
    let base = 0x11000;
    let end = base + 128 * SLICE + 24;
    let mut sweep = Sweep::new(std::iter::once(base..end).collect());
    let mut pages = vec![sweep.next_slice().unwrap()];
    let hot = base + 7 * SLICE;
    sweep.prioritize([end, base, hot + 8, end - 1, hot, base - 8].into_iter());
    pages.extend(std::iter::from_fn(|| sweep.next_slice()));
    let mut promoted = [pages[1].clone(), pages[3].clone()];
    promoted.sort_by_key(|r| r.start);
    assert_eq!(promoted, [hot..hot + SLICE, end - 24..end]);
    assert_eq!(sweep.priority_reads, 2);
    assert!(sweep.is_empty());
    pages.sort_by_key(|r| r.start);
    assert_eq!(pages.len(), 129);
    for (i, p) in pages.into_iter().enumerate() {
        let start = base + i as u64 * SLICE;
        assert_eq!(p, start..(start + SLICE).min(end));
    }
}
