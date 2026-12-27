//! Interleave regions so a short chapter can sample distant allocations.
//! Split ranges only at slice boundaries, with no per-page allocation.
use super::Region;
use std::collections::VecDeque;

const SLICE: u64 = 256 * 1024;
const LANES: u64 = 16;

#[derive(Default)]
pub(super) struct Sweep(VecDeque<VecDeque<Region>>);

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
        Self(lanes)
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn next_slice(&mut self) -> Option<Region> {
        let lane = self.0.front_mut()?;
        let range = lane.front_mut()?;
        let end = (range.start + SLICE).min(range.end);
        let slice = range.start..end;
        range.start = end;
        if range.is_empty() {
            lane.pop_front();
        }
        if lane.is_empty() {
            self.0.pop_front();
        } else {
            self.0.rotate_left(1);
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
