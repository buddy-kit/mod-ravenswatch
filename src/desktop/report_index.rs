//! Shared headless archive validation and original review indexing.
use super::review::Index;
use crate::Result;
pub fn archive_name(name: &str) -> bool {
    name.strip_prefix("run-")
        .and_then(|s| s.strip_suffix(".jsonl.zst"))
        .is_some_and(|id| {
            id.len() == 22
                && id.bytes().enumerate().all(|(i, b)| {
                    if i == 8 || i == 15 {
                        b == b'-'
                    } else {
                        b.is_ascii_digit()
                    }
                })
        })
}

#[cfg(not(target_arch = "wasm32"))]
pub fn verify_archive(file: &mut std::fs::File) -> Result<()> {
    let mut decoder = zstd::Decoder::new(file)?;
    decoder.window_log_max(26)?;
    verify_rows(decoder).map(|_| ())
}

pub fn verify_archive_size(file: &mut std::fs::File) -> Result<u64> {
    let mut decoder = zstd::Decoder::new(file)?;
    decoder.window_log_max(26)?;
    verify_rows(decoder)
}

/// Validate an atomically synced, newline-terminated prefix of a live run.
pub fn verify_live(file: &mut std::fs::File) -> Result<()> {
    verify_rows(file).map(|_| ())
}

fn verify_rows(reader: impl std::io::Read) -> Result<u64> {
    use std::io::{BufRead, Read};
    let mut rows = std::io::BufReader::new(reader.take(256 << 20));
    let mut events = 0;
    let mut last = 0;
    let mut line = Vec::new();
    loop {
        line.clear();
        if rows.by_ref().take(2 << 20).read_until(b'\n', &mut line)? == 0 {
            break;
        }
        if !line.ends_with(b"\n") {
            return Err("Incomplete recording row".into());
        }
        last = crate::Event::parse(std::str::from_utf8(&line)?, last)?.elapsed_ms;
        events += 1;
    }
    if rows.get_ref().limit() == 0 || events == 0 {
        return Err("Invalid recording size".into());
    }
    Ok((256 << 20) - rows.get_ref().limit())
}

/// The server scans original verified archives with the same Index, calculations
/// and continuation matching as native history. Expand in-process pages only
/// for the portable payload; never serialize a local path.
#[cfg(not(target_arch = "wasm32"))]
pub fn index_report(
    root: &std::path::Path,
    recording_id: &str,
    offset_ms: u64,
) -> Result<serde_json::Value> {
    let mut index = Index::new(false);
    let runs = index.scan(root)?;
    if let Some(reason) = index.warning() {
        return Err(reason.into());
    }
    let run = runs
        .into_iter()
        .find(|r| r.id == recording_id && r.offset == offset_ms && r.save.is_none())
        .ok_or("Selected run not found in recording")?;
    run.portable()
}

/// Snapshot used by the private browser host. Only opaque keys leave the
/// server. The desktop index groups continuations and paired duplicates.
pub struct ArchiveIndex {
    index: Index,
    runs: std::collections::BTreeMap<String, std::sync::Arc<super::review::Run>>,
}

impl Default for ArchiveIndex {
    fn default() -> Self {
        Self {
            index: Index::new(true),
            runs: Default::default(),
        }
    }
}

impl ArchiveIndex {
    pub fn list(&mut self, root: &std::path::Path) -> Result<serde_json::Value> {
        let mut next = std::collections::BTreeMap::new();
        let mut rows = vec![];
        for r in self.index.scan(root)? {
            if !r.archived || r.save.is_some() || r.frames.is_empty() {
                continue;
            }
            let key = blake3::hash(&serde_json::to_vec(&(&r.id, r.offset, &r.parts, r.end()))?)
                .to_hex()
                .to_string();
            let mut row = (*r).clone();
            row.frames = vec![r.frames.last().unwrap().expanded().into_owned()];
            row.marks.clear();
            row.parts.clear();
            row.id = key.clone();
            rows.push(row);
            next.insert(key, r);
        }
        self.runs = next;
        Ok(serde_json::json!({"version":1,"runs":rows,"partial":self.index.warning().is_some()}))
    }

    pub fn review(&self, key: &str) -> Result<serde_json::Value> {
        let mut run = self.runs.get(key).ok_or("Unknown recording")?.portable()?;
        run["id"] = key.into();
        run["parts"] = serde_json::json!([]);
        Ok(serde_json::json!({"version":1,"run":run}))
    }
}

pub fn archive_artwork() -> std::collections::BTreeSet<String> {
    crate::paths::artwork::names()
}

pub fn valid_artwork(bytes: &[u8]) -> bool {
    crate::hud::icons::valid_texture(bytes)
}

#[test]
fn archive_list_opens_a_review_without_exposing_files() -> crate::Result<()> {
    use std::io::Write;
    let tmp = crate::library::tests::Temp::new();
    let folder = tmp.0.join("library/recordings");
    std::fs::create_dir_all(&folder)?;
    let mut body = Vec::new();
    let row = serde_json::json!({"hero_name":"Scarlet","chapter":0,"hp":70,"level":3});
    for (ms, data) in [
        (0, row.clone()),
        (1000, row),
        (2000, serde_json::json!({"buddy_status":"defeat"})),
    ] {
        writeln!(
            body,
            "{}",
            serde_json::json!({"version":1,"elapsed_ms":ms,"snapshot":{"status":"fresh","data":data}})
        )?;
    }
    let file = "run-20270101-130001-123456.jsonl.zst";
    std::fs::write(folder.join(file), zstd::encode_all(body.as_slice(), 1)?)?;
    let mut index = ArchiveIndex::default();
    let list = index.list(&tmp.0)?;
    assert!(!list.to_string().contains(file));
    let entry = &list["runs"][0];
    assert_eq!(entry["frames"].as_array().unwrap().len(), 1);
    assert!(entry["when"].as_str().unwrap().starts_with("2027-01-01T13:00:01.123456"));
    let review = index.review(entry["id"].as_str().unwrap())?;
    assert!(!review.to_string().contains(file));
    assert_eq!(review["run"]["when"], entry["when"]);
    assert!(review["run"]["frames"].as_array().unwrap().len() > 1);
    assert!(index.review("../").is_err());
    Ok(())
}
