//! Annotations use the original sample clock, before pauses and chapter joins.
use crate::{Result, library};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
};
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(deny_unknown_fields)]
pub struct Note {
    pub revision: i64,
    pub part: String,
    pub elapsed: u64,
    pub text: String,
    pub deleted: bool,
}
impl Note {
    pub fn new(part: String, elapsed: u64, text: &str) -> Self {
        Self {
            revision: chrono::Utc::now().timestamp_micros(),
            part,
            elapsed,
            text: text.into(),
            deleted: false,
        }
    }
    fn valid(&self) -> bool {
        self.part.len() == 26
            && library::continuity::id(Path::new(&format!("{}.jsonl", self.part))).is_some()
            && self.revision > 0
            && self.revision <= chrono::Utc::now().timestamp_micros() + 300_000_000
            && self.text.len() <= 512
            && !self.text.chars().any(char::is_control)
    }
    pub fn write(&self, root: &Path) -> Result<()> {
        if !self.valid() {
            return Err("Invalid recording or note".into());
        }
        let dir = root.join("bookmarks");
        fs::create_dir_all(&dir)?;
        library::atomic(
            &dir.join(format!("{}-{}.json", self.part, self.elapsed)),
            &serde_json::to_vec(self)?,
        )
    }
}
#[cfg(any(feature = "desktop", test))]
pub fn read(root: &Path) -> Vec<Note> {
    fs::read_dir(root.join("bookmarks"))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            if !e.file_type().ok()?.is_file() || e.metadata().ok()?.len() > 1024 {
                return None;
            }
            let n: Note = serde_json::from_slice(&fs::read(e.path()).ok()?).ok()?;
            n.valid().then_some(n)
        })
        .collect()
}

#[cfg(any(feature = "desktop", test))]
#[derive(Default)]
pub struct Hold {
    since: Option<std::time::Instant>,
    fired: bool,
}
#[cfg(any(feature = "desktop", test))]
impl Hold {
    pub fn pressed(&mut self, down: bool) -> bool {
        if !down {
            *self = Self::default();
            return false;
        }
        if self
            .since
            .get_or_insert_with(std::time::Instant::now)
            .elapsed()
            .as_millis()
            >= 650
            && !self.fired
        {
            self.fired = true;
            return true;
        }
        false
    }
}
pub static LAST: std::sync::Mutex<Option<std::time::Instant>> = std::sync::Mutex::new(None);
pub fn recent() -> bool {
    LAST.lock()
        .is_ok_and(|at| at.is_some_and(|t| t.elapsed().as_millis() < 1400))
}
pub static SHOT: AtomicBool = AtomicBool::new(false);
pub fn screenshot() -> bool {
    SHOT.swap(false, Ordering::Relaxed)
}

#[test]
fn edits_are_separate_and_chord_requires_release() {
    let tmp = library::tests::Temp::new();
    let mut n = Note::new("run-20261227-031929-803475".into(), 400, "Screenshot");
    n.write(&tmp.0).unwrap();
    n.text = "Test".into();
    n.write(&tmp.0).unwrap();
    assert_eq!(read(&tmp.0), [n.clone()]);
    n.part = "../bad".into();
    assert!(n.write(&tmp.0).is_err());
    let mut h = Hold::default();
    assert!(!h.pressed(true));
    h.since = Some(std::time::Instant::now() - std::time::Duration::from_secs(1));
    assert!(h.pressed(true));
    assert!(!h.pressed(true));
    assert!(!h.pressed(false));
    assert!(!h.pressed(true));
}
