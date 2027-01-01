use super::*;
use crate::desktop::source::archived_prefix;

// Avoid parsing a large recording twice when several devices contain it.
// Compare bytes only for equal names and lengths, once per file revision.
#[derive(Default)]
pub(in crate::desktop::review) struct Aliases(HashMap<PathBuf, (FileStamp, blake3::Hash)>);

impl Aliases {
    pub(in crate::desktop::review) fn prune(&mut self, files: &mut Vec<PathBuf>) {
        let mut candidates = BTreeMap::<_, Vec<_>>::new();
        for path in files.iter() {
            // Profile names repeat across different saves with their own summaries.
            if path
                .extension()
                .is_some_and(|ext| ext == "ob" || ext == "bin")
            {
                continue;
            }
            if let Ok(meta) = path.metadata()
                && let Some(stamp) = file_stamp(path, &meta)
            {
                candidates
                    .entry((path.file_name(), meta.len()))
                    .or_default()
                    .push((path, stamp));
            }
        }
        let mut skip = std::collections::HashSet::new();
        let present: std::collections::HashSet<_> = files.iter().collect();
        self.0.retain(|p, _| present.contains(p));
        for copies in candidates.values().filter(|v| v.len() > 1) {
            let mut seen = std::collections::HashSet::new();
            for &(path, stamp) in copies {
                let key = if let Some(hash) = stamp.3 {
                    hash
                } else if let Some((old, hash)) = self.0.get(path)
                    && *old == stamp
                {
                    *hash
                } else {
                    let mut hasher = blake3::Hasher::new();
                    let Ok(mut file) = std::fs::File::open(path) else {
                        continue;
                    };
                    if std::io::copy(&mut file, &mut hasher).ok() != Some(stamp.1) {
                        continue;
                    }
                    let hash = hasher.finalize();
                    self.0.insert(path.clone(), (stamp, hash));
                    hash
                };
                // Identical recovered files may have different pause logs. Validate
                // those against the recording clock before choosing a copy.
                if timing::pause_path(path).is_some_and(|p| p.is_file()) {
                    continue;
                }
                if !seen.insert(key) {
                    skip.insert(path.clone());
                }
            }
        }
        files.retain(|p| !skip.contains(p));
    }
}

impl Run {
    #[cfg(test)]
    pub fn devices(&self) -> String {
        self.devices_named("Local", &BTreeMap::new())
    }

    #[cfg(any(feature = "desktop", test))]
    pub fn devices_named(&self, local: &str, labels: &BTreeMap<String, String>) -> String {
        let mut names = Vec::new();
        let mut previous = None;
        for part in &self.parts {
            let device = part
                .strip_prefix("remote/")
                .and_then(|p| p.split_once('/'))
                .map(|(name, _)| name);
            if previous == Some(device) {
                continue;
            }
            previous = Some(device);
            let name = match device {
                None => local,
                Some(id) if labels.contains_key(id) => labels[id].as_str(),
                Some(id) if id.len() == 64 && id.bytes().all(|b| b.is_ascii_hexdigit()) => {
                    "Archived device"
                }
                Some(id) => id,
            };
            names.push(name);
        }
        names.join(" / ")
    }
}

// Two aliases can cache the same recording at different points in time.
// Only discard a live prefix or a byte-identical archive with the same name.
fn unique(list: Vec<Arc<Run>>) -> Vec<Arc<Run>> {
    let mut copies = BTreeMap::<_, Vec<_>>::new();
    for run in list {
        let name = run.id.rsplit('/').next().unwrap().to_owned();
        copies.entry((name, run.offset)).or_default().push(run);
    }
    let mut sessions = Vec::new();
    for mut group in copies.into_values() {
        if group.len() > 1 {
            group.sort_by_cached_key(|r| {
                let raw = r.file.extension().is_some_and(|s| s == "jsonl");
                let len = r.file.metadata().map_or(0, |m| m.len());
                let timed = timing::load_pauses(r).is_some_and(|pauses| !pauses.is_empty());
                // A stale live prefix can have its own valid (shorter) pause log.
                (
                    raw,
                    std::cmp::Reverse(if raw { len } else { 0 }),
                    !timed,
                    r.file.clone(),
                )
            });
        }
        let start = sessions.len();
        for run in group {
            if !sessions[start..]
                .iter()
                .any(|other: &Arc<Run>| archived_prefix(&run.file, &other.file).unwrap_or(false))
            {
                sessions.push(run);
            }
        }
    }
    sessions
}

fn adjacent(prev: &Run, next: &Run) -> bool {
    let last = prev.last();
    let first = &next.frames[0].party[0];
    let parent = text(first, "recording_parent");
    let name = text(last, "hero_name");
    prev.result == "Recorded"
        && prev.marks.last().is_some_and(|m| m.kind == Kind::Result)
        && prev
            .frames
            .iter()
            .chain(&next.frames)
            .all(|f| f.page.is_some() || (f.party.len() == 1 && !crate::coach::party(&f.party[0])))
        && !name.is_empty()
        && next
            .frames
            .iter()
            .find_map(|f| f.party.first()?.get("hero_name"))
            == last.get("hero_name")
        && (parent.is_empty() || continuity::id(&prev.file) == Some(parent))
        && text(first, "grant_history") == "resumed"
        && num(first, "resume_chapter") == num(first, "chapter")
        && matches!((num(last, "chapter"), num(first, "chapter")), (Some(a), Some(b)) if a < 3 && b == a + 1)
        && num(last, "level").is_some()
        && num(last, "level") == num(first, "resume_level")
}

// A recorder interruption is not a chapter resume: native cumulative state
// is already current. Require a verified seed, monotonic clocks, and identity.
fn restart_gap(prev: &Run, next: &Run) -> Option<(u64, u64)> {
    if prev.file == next.file
        || prev.offset > 1000
        || next.offset > 1000
        || prev.result != "Recorded"
        || prev.marks.iter().any(|m| m.kind == Kind::Result)
        || prev.last().contains_key("recording_save")
        || next
            .frames
            .first()?
            .party
            .first()?
            .contains_key("recording_fork")
    {
        return None;
    }
    let last = prev.last();
    let first = next
        .frames
        .iter()
        .filter_map(|f| f.party.first())
        .find(|row| row.contains_key("hero_name") && row.contains_key("play_ms"))?;
    if [last, first]
        .iter()
        .any(|r| text(r, "bridge_provider") != "native" || text(r, "game_build") != "verified")
    {
        return None;
    }
    let same = |key| last.get(key).is_some() && last.get(key) == first.get(key);
    if ![
        "hero_name",
        "hero_rank",
        "game_difficulty",
        "game_session_size",
    ]
    .into_iter()
    .all(same)
        || text(last, "hero_name").is_empty()
    {
        return None;
    }
    let stamp = |path: &Path| {
        chrono::NaiveDateTime::parse_from_str(
            continuity::id(path)?.strip_prefix("run-")?,
            "%Y%m%d-%H%M%S-%6f",
        )
        .ok()
    };
    let wall_delta = (stamp(&next.file)? - stamp(&prev.file)?).num_milliseconds();
    let wall_gap =
        wall_delta.checked_sub(i64::try_from(prev.wall_ms.saturating_add(prev.offset)).ok()?)?;
    if !(0..=300_000).contains(&wall_gap) {
        return None;
    }
    let old_identity = text(last, "journal_run_identity");
    let new_identity = text(first, "journal_run_identity");
    let identified = !old_identity.is_empty() && old_identity == new_identity;
    if !old_identity.is_empty() && !new_identity.is_empty() && !identified {
        return None;
    }
    let (a, b) = (num(last, "chapter")?, num(first, "chapter")?);
    let (x, y) = (num(last, "play_ms")?, num(first, "play_ms")?);
    let clock_gap = if a == b {
        if !same("random_seed") || num(last, "random_seed")? == 0 {
            return None;
        }
        y.checked_sub(x)?
    } else if identified && b == a + 1 && b <= 3 {
        y
    } else {
        return None;
    };
    if clock_gap > wall_gap as u64 + 3000 || num(first, "level")? < num(last, "level")? {
        return None;
    }
    if a == b
        && num(last, "xp")
            .zip(num(first, "xp"))
            .is_some_and(|(a, b)| b < a)
    {
        return None;
    }
    let size = num(last, "game_session_size")? as usize;
    if !(1..=4).contains(&size) {
        return None;
    }
    if size > 1 {
        let roster = |f: &Frame| -> Option<Vec<String>> {
            if f.party.len() != size {
                return None;
            }
            let mut names: Vec<_> = f
                .party
                .iter()
                .map(|r| text(r, "hero_name").to_owned())
                .collect();
            if names.iter().any(|n| n.is_empty()) {
                return None;
            }
            names.sort();
            Some(names)
        };
        let old = prev.frames.iter().rev().take(100).find_map(roster)?;
        let new = next.frames.iter().take(100).find_map(roster)?;
        if old != new {
            return None;
        }
    }
    // Legacy files lack the journal opening key; require independent state
    // anchors as well as a nonzero seed. Empty starting menus are ambiguous.
    if !identified
        && (text(last, "held_talents").is_empty()
            || !same("held_talents")
            || !same("talent_tiers")
            || ["max_hp", "hp", "shards", "damage", "rerolls", "revives"]
                .into_iter()
                .filter(|k| same(*k))
                .count()
                < 3)
    {
        return None;
    }
    Some((clock_gap, wall_gap as u64))
}
#[derive(Default)]
struct Boundary {
    saved: Vec<usize>,
    resumed: Vec<usize>,
}

pub fn group(list: Vec<Arc<Run>>) -> Vec<Arc<Run>> {
    // Remote cards are display-only and never influence chapter reconstruction.
    let (saves, recordings): (Vec<_>, Vec<_>) = list.into_iter().partition(|r| r.save.is_some());
    let local: Vec<_> = saves
        .iter()
        .filter(|s| !s.file.ends_with("catalog.bin"))
        .cloned()
        .collect();
    let mut runs = join(unique(recordings), &local, true);
    runs.extend(saves);
    runs.sort_by_key(|r| std::cmp::Reverse(r.when));
    runs
}

pub(super) fn join(
    sessions: Vec<Arc<Run>>,
    saves: &[Arc<Run>],
    across_devices: bool,
) -> Vec<Arc<Run>> {
    let mut boundaries = HashMap::<blake3::Hash, Boundary>::new();
    for (i, run) in sessions.iter().enumerate() {
        if continuity::id(&run.file).is_none() {
            continue;
        }
        let first = &run.frames[0].party[0];
        if !first.contains_key("recording_fork")
            && let Ok(hash) = blake3::Hash::from_hex(text(first, "recording_resume"))
        {
            boundaries.entry(hash).or_default().resumed.push(i);
        }
        if let Ok(hash) = blake3::Hash::from_hex(text(run.last(), "recording_save")) {
            boundaries.entry(hash).or_default().saved.push(i);
        }
    }
    let mut successors = vec![None; sessions.len()];
    let mut restart_links = vec![None; sessions.len()];
    let mut roots = vec![true; sessions.len()];
    for boundary in boundaries.values() {
        if let ([a], [b]) = (boundary.saved.as_slice(), boundary.resumed.as_slice())
            && (across_devices || sessions[*a].file.parent() == sessions[*b].file.parent())
            && adjacent(&sessions[*a], &sessions[*b])
        {
            successors[*a] = Some(*b);
            roots[*b] = false;
        }
    }

    // Before fingerprints, the recorder could still establish a same-device
    // parent. Apply the original evidence checks only to consecutive local files.
    let mut folders = BTreeMap::<_, Vec<usize>>::new();
    for (i, run) in sessions.iter().enumerate() {
        if continuity::id(&run.file).is_some() {
            folders.entry(run.file.parent()).or_default().push(i);
        }
    }
    for indices in folders.values_mut() {
        indices.sort_by_key(|&i| &sessions[i].id);
        for pair in indices.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            let (prev, next) = (&sessions[a], &sessions[b]);
            let opening = next
                .frames
                .iter()
                .filter_map(|f| f.party.first())
                .find(|r| r.contains_key("recording_parent") || r.contains_key("hero_name"));
            if successors[a].is_none()
                && roots[b]
                && let Some(gap) = restart_gap(prev, next)
            {
                successors[a] = Some(b);
                restart_links[a] = Some(gap);
                roots[b] = false;
                continue;
            }
            if successors[a].is_none()
                && roots[b]
                && let Some(row) = opening
                && !row.contains_key("recording_fork")
                && !prev.last().contains_key("recording_save")
                && adjacent(prev, next)
                && continuity::follows(continuity::id(&prev.file).unwrap(), prev.last(), row)
            {
                successors[a] = Some(b);
                roots[b] = false;
            }
        }
    }

    // Links either advance a verified chapter or continue an interrupted local recording.
    let mut runs = Vec::new();
    for (mut i, _) in roots.into_iter().enumerate().filter(|(_, root)| *root) {
        let mut run = sessions[i].clone();
        while let Some(next) = successors[i] {
            if let Some((clock, wall)) = restart_links[i] {
                Arc::make_mut(&mut run).append_interrupted(&sessions[next], clock, wall);
            } else {
                Arc::make_mut(&mut run).append(&sessions[next], saves);
            }
            i = next;
        }
        if run.parts.len() > 1 {
            Arc::make_mut(&mut run).compact();
        }
        runs.push(run);
    }
    runs.sort_by_key(|r| std::cmp::Reverse(r.when));
    runs
}

#[cfg(test)]
mod tests {
    use super::super::tests::segment;
    use super::*;
    use library::tests::Temp;
    use serde_json::json;
    use std::fs;

    fn write(root: &Path, chapter: u64, before: &str, after: &str, fork: bool) -> PathBuf {
        let dir = root.join("recordings");
        fs::create_dir_all(&dir).unwrap();
        let id = segment(&dir, chapter, Some(""), "");
        let file = dir.join(format!("{id}.jsonl"));
        let mut lines: Vec<Value> = fs::read_to_string(&file)
            .unwrap()
            .lines()
            .map(|s| serde_json::from_str(s).unwrap())
            .collect();
        let hash = |s: &str| json!(blake3::hash(s.as_bytes()).to_hex().as_str());
        if !before.is_empty() {
            lines[0]["snapshot"]["data"]["recording_resume"] = hash(before);
        }
        if fork {
            lines[0]["snapshot"]["data"]["recording_fork"] = true.into();
        }
        if !after.is_empty() {
            lines.last_mut().unwrap()["snapshot"]["data"]["recording_save"] = hash(after);
        }
        fs::write(
            &file,
            lines
                .iter()
                .map(Value::to_string)
                .collect::<Vec<_>>()
                .join("\n"),
        )
        .unwrap();
        file
    }

    fn interruption_file(
        root: &Path,
        name: &str,
        seed: u64,
        clock: u64,
        identity: Option<&str>,
        ally: &str,
        terminal: bool,
        chapter: u64,
    ) -> PathBuf {
        let dir = root.join("recordings");
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join(format!("run-{name}.jsonl"));
        let mut row = json!({"bridge_provider":"native","game_build":"verified","hero_name":"Beowulf","hero_rank":3,"chapter":chapter,"game_difficulty":0,"hero_count":2,"game_session_size":2,"combat_run":1,"party_rows":[{}, {"hero_name":ally,"slot":1}],"random_seed":seed,"play_ms":clock,"level":3,"xp":900,"held_talents":"Skill Controller Defense Dash","talent_tiers":"Skill Controller Defense Dash=1","max_hp":240,"hp":200,"shards":150,"damage":500,"rerolls":2,"revives":3,"recording_parent":""});
        if let Some(id) = identity {
            row["journal_run_identity"] = json!(id);
        }
        let event = |ms, row: &Value| {
            json!({"version":1,"elapsed_ms":ms,"snapshot":{"status":"fresh","data":row}})
                .to_string()
        };
        let mut lines = vec![event(4, &row)];
        row["play_ms"] = json!(clock + 1000);
        lines.push(event(1000, &row));
        if terminal {
            lines.push(event(1001, &json!({"buddy_status":"victory"})));
        }
        fs::write(&file, lines.join("\n") + "\n").unwrap();
        file
    }

    #[test]
    fn native_interrupted_duo_grouping_preserves_distinct_runs_and_original_files() {
        for (seed, clock, old_id, new_id, ally, ended, next_chapter, expected) in [
            (13, 2000, None, None, "Sun Wukong", false, 0, 1),
            (14, 2000, None, None, "Sun Wukong", false, 0, 2),
            (13, 0, None, None, "Sun Wukong", false, 0, 2),
            (13, 2000, None, None, "Merlin", false, 0, 2),
            (13, 2000, None, None, "Sun Wukong", true, 0, 2),
            (13, 2000, Some("a"), Some("b"), "Sun Wukong", false, 0, 2),
            (14, 0, Some("a"), Some("a"), "Sun Wukong", false, 1, 1),
            (14, 0, None, None, "Sun Wukong", false, 1, 2),
        ] {
            let tmp = Temp::new();
            let first = interruption_file(
                &tmp.0,
                "20270101-120000-000000",
                13,
                1000,
                old_id,
                "Sun Wukong",
                ended,
                0,
            );
            let second = interruption_file(
                &tmp.0,
                "20270101-120003-000000",
                seed,
                clock,
                new_id,
                ally,
                false,
                next_chapter,
            );
            let first_bytes = fs::read(&first).unwrap();
            let second_bytes = fs::read(&second).unwrap();
            let runs = Index::default().scan(&tmp.0).unwrap();
            assert_eq!(
                runs.len(),
                expected,
                "seed {seed}, clock {clock}, old {old_id:?}, new {new_id:?}, ally {ally}, terminal {ended}, chapter {next_chapter}"
            );
            if expected == 1 {
                assert_eq!(runs[0].parts.len(), 2);
                assert_eq!(runs[0].last()["damage"], 500);
                assert!(
                    runs[0]
                        .marks
                        .iter()
                        .any(|m| m.label == "Recording interrupted")
                );
            }
            assert_eq!(fs::read(first).unwrap(), first_bytes);
            assert_eq!(fs::read(second).unwrap(), second_bytes);
        }
    }

    #[test]
    #[ignore = "Optional read-only local recording smoke test"]
    fn actual_restart_recordings_group_together() {
        let Some(dir) = std::env::var_os("BUDDY_RESTART_TEST_RECORDINGS") else {
            return;
        };
        let tmp = Temp::new();
        let dest = tmp.recordings();
        fs::create_dir_all(&dest).unwrap();
        let mut paths: Vec<_> = fs::read_dir(dir)
            .unwrap()
            .filter_map(|entry| entry.ok())
            .map(|e| e.path())
            .filter(|p| continuity::id(p).is_some() && p.extension().is_some_and(|s| s == "jsonl"))
            .collect();
        paths.sort();
        assert!(paths.len() >= 3);
        for path in &paths {
            fs::copy(path, dest.join(path.file_name().unwrap())).unwrap();
        }
        let runs = Index::default().scan(&tmp.0).unwrap();
        assert!(
            runs.iter().any(|run| run.parts.len() >= 3),
            "parts: {:?}",
            runs.iter().map(|r| &r.parts).collect::<Vec<_>>()
        );
    }
    #[test]
    fn epilogue_completes_the_same_run_unless_restored() {
        for fork in [false, true] {
            let tmp = Temp::new();
            let local = tmp.0.join("library");
            write(&local, 0, "", "a", false);
            write(&local, 1, "a", "b", false);
            write(&local, 2, "b", "c", false);
            let last = write(&local, 3, "c", "", fork);
            let contents = fs::read_to_string(&last)
                .unwrap()
                .replace("\"ready\"", "\"victory\"");
            fs::write(last, contents).unwrap();
            for all in [false, true] {
                let runs = Index::new(all)
                    .scan(if all { &tmp.0 } else { &local })
                    .unwrap();
                assert_eq!(runs.len(), if fork { 2 } else { 1 });
                let win = runs.iter().find(|r| r.result == "Victory").unwrap();
                assert_eq!(win.parts.len(), if fork { 1 } else { 4 });
                assert_eq!(win.last()["chapter"], 3);
                assert_eq!(
                    win.marks.iter().filter(|m| m.kind == Kind::Result).count(),
                    1
                );
            }
        }
    }

    #[test]
    fn single_device_and_combined_views_agree_on_late_and_conflicting_links() {
        for (before, fork, parent, other_hero, expected) in [
            ("a", false, false, false, 1),
            ("a", false, true, false, 1),
            ("a", true, true, false, 2),
            ("b", false, true, false, 2),
            ("a", false, true, true, 2),
        ] {
            let tmp = Temp::new();
            let local = tmp.0.join("library");
            let first = write(&local, 0, "", "a", false);
            let second = write(&local, 1, before, "", fork);
            let mut data = fs::read_to_string(&second).unwrap();
            if parent {
                data = data.replace(
                    r#""recording_parent":"""#,
                    &format!(
                        r#""recording_parent":"{}""#,
                        continuity::id(&first).unwrap()
                    ),
                );
            }
            if other_hero {
                data = data.replace("Pied Piper", "Juliet");
            }
            fs::write(&second, data).unwrap();
            for all in [false, true] {
                assert_eq!(
                    Index::new(all)
                        .scan(if all { &tmp.0 } else { &local })
                        .unwrap()
                        .len(),
                    expected
                );
            }
        }
    }

    #[test]
    fn two_attempts_from_the_same_checkpoint_stay_separate_locally() {
        let tmp = Temp::new();
        write(&tmp.0, 0, "", "a", false);
        let second = write(&tmp.0, 1, "a", "", false);
        fs::copy(
            &second,
            second.with_file_name("run-20261217-130000-000000.jsonl"),
        )
        .unwrap();
        assert_eq!(Index::default().scan(&tmp.0).unwrap().len(), 3);
    }

    #[cfg(feature = "desktop")]
    #[test]
    fn peer_filter_runs_before_cross_device_stitching() {
        let tmp = Temp::new();
        let root = &tmp.0;
        let a = "a".repeat(64);
        let b = "b".repeat(64);
        write(&root.join("paired").join(&a), 0, "", "first", false);
        write(&root.join("paired").join(&b), 1, "first", "", false);
        let all = Index::new(true).scan(root).unwrap();
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].parts.len(), 2);
        for id in [a, b] {
            let source = crate::desktop::source::Source {
                root: root.clone(),
                local: false,
                all_devices: true,
                peer: Some(id.clone()),
            };
            let runs = Index::for_source(&source).scan(root).unwrap();
            assert_eq!(runs.len(), 1);
            assert_eq!(runs[0].parts.len(), 1);
            assert!(runs[0].id.starts_with(&format!("remote/{id}/")));
            assert!(!source.can_restore());
        }
    }

    #[test]
    fn cached_round_trip_backfills_a_missing_chapter_once() {
        let tmp = Temp::new();
        let root = &tmp.0;
        let host = root.join("devices/deck");
        let third = write(&root.join("library"), 2, "second", "", false);
        let first = write(&root.join("library"), 0, "", "first", false);
        let mut index = Index::new(true);
        assert_eq!(index.scan(root).unwrap().len(), 2);
        let second = write(&host, 1, "first", "second", false);
        let alias = root.join("devices/user@deck/recordings");
        fs::create_dir_all(&alias).unwrap();
        let data = fs::read(&second).unwrap();
        let path = alias.join(second.file_name().unwrap());
        fs::write(&path, &data[..data.len() - 3]).unwrap();
        fs::write(
            second.with_extension("jsonl.zst"),
            zstd::encode_all(data.as_slice(), 1).unwrap(),
        )
        .unwrap();

        assert_eq!(
            Index::default().scan(&root.join("library")).unwrap().len(),
            2
        );
        let runs = index.scan(root).unwrap();
        assert_eq!(runs.len(), 1);
        let run = &runs[0];
        assert_eq!(run.parts.len(), 3);
        assert_eq!(run.devices().split(" / ").count(), 3);
        let labels = BTreeMap::from([("deck".to_owned(), "Living room Deck".to_owned())]);
        let named = run.devices_named("My Windows", &labels);
        assert!(named.contains("My Windows"));
        assert!(named.contains("Living room Deck"));
        assert_eq!(run.parts.len(), 3);
        assert_eq!(run.file, first);
        assert_eq!(run.result, "Victory");
        assert_eq!(run.end(), 3005);
        assert_eq!(damage_before_resume(run.last())["attack"], 300.);
        assert_eq!(stacks(run.last())["Damage_Attack"], 3);
        assert!(Arc::ptr_eq(run, &index.scan(root).unwrap()[0]));
        assert!(third.is_file() && second.is_file() && path.is_file());
    }

    #[test]
    fn checkpoint_clocks_align_legacy_resumes_and_preserve_saved_chapters() {
        let tmp = Temp::new();
        let first = write(&tmp.0, 0, "", "a", false);
        let next = write(&tmp.0, 1, "a", "", false);
        let read = |file: &Path| load(file, SystemTime::now()).unwrap().remove(0);
        let first = read(&first);
        let mut next = read(&next);
        let mut save = (*next).clone();
        save.save = Some("checkpoint".into());
        let saved = &mut Arc::make_mut(&mut save.frames.last_mut().unwrap().party)[0];
        saved.insert("saved_damage".into(), json!({"attack":100}));
        saved.insert("checkpoint_play_ms".into(), json!(2500));
        let frame = &mut Arc::make_mut(&mut next).frames[1];
        Arc::make_mut(&mut frame.party)[0]
            .insert("checkpoint_damage".into(), json!({"attack":100}));
        let mut runs = group(vec![first, next, Arc::new(save)]);
        assert_eq!(runs.iter().filter(|r| r.save.is_some()).count(), 1);
        runs.retain(|r| r.save.is_none());
        assert_eq!(runs.len(), 1);
        assert!(runs[0].save.is_none());
        assert_eq!(runs[0].end(), 3501);
    }

    #[test]
    fn old_chapters_keep_local_links_only() {
        for explicit in [false, true] {
            let tmp = Temp::new();
            let root = &tmp.0;
            let pc = root.join("devices/pc/recordings");
            let deck = root.join("devices/deck/recordings");
            fs::create_dir_all(&pc).unwrap();
            fs::create_dir_all(&deck).unwrap();
            let a = segment(&pc, 0, explicit.then_some(""), "");
            let b = segment(&pc, 1, explicit.then_some(&a), "");
            segment(&deck, 2, explicit.then_some(&b), "victory");
            let runs = Index::new(true).scan(root).unwrap();
            assert_eq!(runs.len(), 2);
            assert!(
                runs.iter()
                    .any(|r| r.parts.len() == 2 && r.devices() == "pc")
            );
        }
    }

    #[test]
    fn a_late_pause_log_on_an_alias_updates_the_combined_clock() {
        let tmp = Temp::new();
        let body = [0, 90000]
            .map(|ms| {
                serde_json::json!({"version":1,"elapsed_ms":ms,
            "snapshot":{"status":"fresh","data":{"level":5,"recovered_event":"Chapter opened"}}})
                .to_string()
            })
            .join("\n");
        for device in ["a", "b"] {
            let folder = tmp.0.join(format!("devices/{device}/recordings"));
            fs::create_dir_all(&folder).unwrap();
            fs::write(folder.join("recovered-test.jsonl"), &body).unwrap();
        }
        let mut index = Index::new(true);
        assert_eq!(index.scan(&tmp.0).unwrap()[0].end(), 90000);
        let b = tmp
            .0
            .join("devices/b/recordings/recovered-test.pauses.json");
        fs::write(&b, r#"{"wall_ms":90000,"pauses":[[1000,61000]]}"#).unwrap();
        let runs = index.scan(&tmp.0).unwrap();
        assert_eq!(runs.len(), 1);
        assert_eq!(runs[0].end(), 30000);
        fs::write(&b, r#"{"wall_ms":123,"pauses":[[0,123]]}"#).unwrap();
        assert_eq!(index.scan(&tmp.0).unwrap()[0].end(), 90000);
        fs::write(&b, r#"{"wall_ms":90000,"pauses":[[1000,61000]]}"#).unwrap();
        let more = body.lines().last().unwrap().replace("90000", "95000");
        fs::write(
            tmp.0.join("devices/a/recordings/recovered-test.jsonl"),
            format!("{body}\n{more}"),
        )
        .unwrap();
        let runs = index.scan(&tmp.0).unwrap();
        assert_eq!(runs.len(), 1);
        assert_eq!(runs[0].end(), 95000);
    }

    #[test]
    fn alias_cache_falls_back_when_the_first_copy_disappears() {
        let tmp = Temp::new();
        let root = &tmp.0;
        let first = write(&root.join("library"), 0, "", "a", false);
        let second = write(&root.join("devices/pc"), 0, "", "a", false);
        let mut index = Index::new(true);
        assert_eq!(index.scan(root).unwrap()[0].file, first);
        assert_eq!(index.files.len(), 1);
        fs::remove_file(first).unwrap();
        assert_eq!(index.scan(root).unwrap()[0].file, second);
        assert_eq!(index.files.len(), 1);
    }

    #[test]
    fn restored_fork_is_independent_and_conflicting_links_stay_unjoined() {
        let tmp = Temp::new();
        let root = &tmp.0;
        let mut index = Index::new(true);
        write(&root.join("library"), 0, "", "a", false);
        write(&root.join("devices/deck"), 1, "a", "b", true);
        write(&root.join("devices/pc"), 2, "b", "", false);
        let runs = index.scan(root).unwrap();
        assert_eq!(runs.len(), 2);
        assert!(
            runs.iter()
                .any(|r| r.parts.len() == 2 && r.result == "Victory")
        );
        write(&root.join("devices/mirror"), 1, "a", "c", false);
        assert_eq!(index.scan(root).unwrap().len(), 2);
        write(&root.join("devices/other"), 1, "a", "d", false);
        let runs = index.scan(root).unwrap();
        assert_eq!(runs.len(), 4);
        assert_eq!(
            runs.iter()
                .map(|r| &r.id)
                .collect::<std::collections::HashSet<_>>()
                .len(),
            4
        );
    }

    #[test]
    fn duplicate_parents_and_non_adjacent_chapters_are_rejected() {
        let tmp = Temp::new();
        let root = &tmp.0;
        let mut index = Index::new(true);
        write(&root.join("library"), 0, "", "a", false);
        let file = write(&root.join("devices/other"), 2, "a", "", false);
        let before = file.metadata().unwrap();
        assert_eq!(index.scan(root).unwrap().len(), 2);
        write(&root.join("devices/other"), 2, "b", "", false);
        // Reproduce two writes in the same filesystem clock tick.
        fs::File::options()
            .write(true)
            .open(&file)
            .unwrap()
            .set_modified(before.modified().unwrap())
            .unwrap();
        assert_eq!(file.metadata().unwrap().len(), before.len());
        write(&root.join("devices/b"), 1, "a", "b", false);
        write(&root.join("devices/c"), 1, "a", "b", true);
        let runs = index.scan(root).unwrap();
        assert_eq!(runs.len(), 3);
        assert!(
            runs.iter()
                .any(|r| r.parts.len() == 1 && r.result == "Victory")
        );
    }
}
