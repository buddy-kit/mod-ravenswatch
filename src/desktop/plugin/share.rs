//! Share exactly one selected, verified recording as the existing portable
//! Ravenswatch review. A source archive can contain other logical runs, so
//! never send the raw archive container. The host owns recipient selection.
use super::*;
use super::report::{ReportRequest, ReportViewer};
use crate::desktop::review::{self, Kind, Run};
use buddy_plugin_api::share::{self, Cell, Draft, Series};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    path::Path,
};

const FORMAT: &str = "ravenswatch-run-v1";
const MAX_COMPRESSED: u64 = 128 << 20;
const MAX_REVIEW: usize = 256 << 20;
const MAX_SAMPLES: usize = 100_000;
const MAX_TIME: u64 = 7 * 24 * 60 * 60 * 1000;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Envelope {
    version: u32,
    format: String,
    run: Run,
}

fn valid_text(s: &str, max: usize) -> bool {
    s.len() <= max
        && !s.chars().any(char::is_control)
        && !s.contains(['\\', '/', '@'])
        && !s.split(|c: char| !c.is_ascii_alphanumeric()).any(|word| word.len() > 64)
}

fn private_key(s: &str) -> bool {
    let k = s.to_ascii_lowercase();
    ["path", "password", "secret", "credential", "account", "steam_id", "device_id", "email", "user_id"]
        .iter().any(|part| k.contains(part))
}

fn clean_tree(v: &mut Value, depth: usize) -> bool {
    if depth > 5 { return false; }
    match v {
        Value::String(s) => valid_text(s, 8192),
        Value::Array(a) if a.len() <= 256 => {
            a.retain_mut(|v| clean_tree(v, depth + 1));
            true
        }
        Value::Object(m) if m.len() <= 256 => {
            m.retain(|k, v| valid_text(k, 128) && !private_key(k) && clean_tree(v, depth + 1));
            true
        }
        Value::Array(_) | Value::Object(_) => false,
        _ => true,
    }
}

fn hero_name(s: &str) -> String {
    if crate::heroes::known(s) || matches!(s, "Ally 1" | "Ally 2" | "Ally 3") {
        s.to_owned()
    } else {
        "Unknown hero".into()
    }
}

// Raw rows, imported peers and draft paths may differ between game versions.
// Only review fields used by the existing renderer leave the local machine;
// no account/player labels, source IDs, locations or user-authored bookmarks.
fn row_field(k: &str, v: &Value) -> bool {
    match k {
        "coverage" => return v == "layout_only",
        "modifier_coverage" => return matches!(v.as_str(), Some("complete" | "partial")),
        _ => {}
    }
    matches!(k,
        "chapter" | "selection_serial" | "shop_revision" | "review_transaction" |
        "review_upgrade" | "game_session_size" | "reported_players" | "local_confirmed" |
        "is_session_host" | "is_connected_to_session" | "roster_status" |
        "lobby_self" | "lobby_allies" | "game_difficulty" | "run_modifiers" |
        "level" | "hero_rank" | "hp" | "max_hp" | "armor" | "attack_power" |
        "crit_chance" | "crit_damage" | "shards" | "rerolls" | "revives" |
        "hero_deaths" | "hero_revives" | "token_revives" | "altar_revives" |
        "hero_count" | "deathdoor_hero_count" | "recovered_event" | "recovered_kind" |
        "hero_name" | "transformed_hero" | "hero_unresolved" | "hero_binding_lost" |
        "bridge_provider" | "combat_run" | "resume_level" | "resume_chapter" |
        "resume_shards" | "chapter_boss" | "saved_talents" | "talent_tiers" |
        "held_talents" | "item_stacks" | "review_stacks" | "review_reload" |
        "review_trades" | "review_includes_save" | "game_build" | "inventory_status" |
        "active_items" | "grant_totals" | "grant_history" | "saved_damage" |
        "checkpoint_play_ms" | "completed_melodies" | "checkpoint_items" |
        "checkpoint_damage" | "damage" | "unknown_target_damage" | "scenery_damage" |
        "peer_partial" | "slot" | "epoch" | "observed_health" | "enemy_hits" |
        "enemy_kills")
        || (v.is_number() && ["dealt_", "enemy_damage_"]
            .iter().any(|prefix| k.starts_with(prefix)))
}

// Only forward known game IDs. A future modifier must not turn into a
// confirmed unmodified run on a viewer with an older catalog.
fn clean_modifiers(row: &mut crate::coach::Row) {
    let Some(value) = row.get("run_modifiers") else {
        if row.get("modifier_coverage").is_some_and(|v| v == "complete") {
            row.insert("modifier_coverage".into(), "partial".into());
        }
        return;
    };
    let known = |id: &str| crate::desktop::challenges::MODIFIERS.iter().any(|m| m.id == id);
    if value.as_str().is_some_and(|s| s.is_empty() || s.split('|').all(known)) {
        return;
    }
    let ids = crate::modifiers::ids(row).filter(|id| known(id)).collect::<Vec<_>>().join("|");
    row.insert("run_modifiers".into(), ids.into());
    row.insert("modifier_coverage".into(), "partial".into());
}

fn clean_review(mut run: Run) -> Result<Run> {
    if !run.archived || run.save.is_some() || run.frames.is_empty()
        || run.frames.len() > MAX_SAMPLES || run.marks.len() > MAX_SAMPLES
        || run.frames.iter().any(|f| f.party.is_empty() || f.party.len() > 4)
        || run.frames.windows(2).any(|p| p[0].ms > p[1].ms)
        || run.end() > MAX_TIME || run.wall_ms > MAX_TIME
    {
        return Err("Invalid shared Ravenswatch recording".into());
    }
    run.id = "shared-run".into();
    run.parts.clear();
    run.file.clear();
    run.offset = 0;
    if !matches!(run.result.as_str(), "Recorded" | "Finished" | "Victory" | "Defeat" | "Recovered") {
        run.result = "Recorded".into();
    }
    for frame in &mut run.frames {
        for row in Arc::make_mut(&mut frame.party) {
            let unknown = review::inventory_unknown(row);
            row.retain(|k, v| row_field(k, v) && clean_tree(v, 0));
            if unknown {
                // Older viewers reconstruct stacks from cumulative grants.
                for field in ["review_stacks", "item_stacks", "active_items", "grant_totals"] {
                    row.remove(field);
                }
                row.insert("review_inventory_unknown".into(), true.into());
            }
            clean_modifiers(row);
            let name = hero_name(review::hero(row));
            row.insert("hero_name".into(), name.into());
            // Older lobby strings could contain an account label, rather than
            // a known hero selection. Ignore them unless every name is known.
            for key in ["lobby_self", "lobby_allies", "transformed_hero"] {
                if row.get(key).is_some_and(|v| {
                    !v.as_str().is_some_and(|s| s.split('|').all(|n| crate::heroes::known(n.trim())))
                }) { row.remove(key); }
            }
        }
        if !valid_text(&frame.offers, 8192) { frame.offers.clear(); }
        if !valid_text(&frame.advice, 8192) { frame.advice.clear(); }
    }
    let end = run.end();
    let count = run.frames.len();
    run.marks.retain(|m| {
        m.kind != Kind::Bookmark && m.note.is_none() && m.ms <= end
            && m.sample.is_none_or(|s| s < count)
    });
    for mark in &mut run.marks {
        if !valid_text(&mark.label, 256) { mark.label = "Recorded event".into(); }
    }
    run.marks.sort_by_key(|m| (m.ms, m.sample));
    Ok(run)
}

pub(super) fn selected_review(source: Source, run: Arc<Run>) -> Result<Run> {
    // Existing archive verification resolves only the selected run's parts.
    // Drop the archive bytes before building the portable review. Sending those
    // bytes could reveal other runs from a single finalized recording.
    drop(ReportRequest::new(source, run.clone()).prepare()?);
    clean_review(serde_json::from_value(run.portable()?)?)
}

fn encode_review<W: Write>(file: W, run: Run) -> Result<W> {
    let bytes = serde_json::to_vec(&Envelope {
        version: 1, format: FORMAT.into(), run,
    })?;
    if bytes.len() > MAX_REVIEW { return Err("Selected review is too large to share".into()); }
    let mut encoder = zstd::Encoder::new(file, 3)?;
    encoder.write_all(&bytes)?;
    Ok(encoder.finish()?)
}

// Use the same sanitized bytes as Share replay. No second file is staged.
pub(super) fn review_digest(run: Run) -> Result<String> {
    let digest = encode_review(blake3::Hasher::new(), run)?;
    Ok(digest.finalize().to_hex().to_string())
}

fn write_review(file: File, run: Run) -> Result<()> {
    let file = encode_review(file, run)?;
    file.sync_all()?;
    if file.metadata()?.len() > MAX_COMPRESSED {
        return Err("Selected review is too large to share".into());
    }
    Ok(())
}

pub(in crate::desktop) fn read_review(path: &Path) -> Result<Run> {
    let meta = path.symlink_metadata()?;
    if !meta.is_file() || meta.len() == 0 || meta.len() > MAX_COMPRESSED {
        return Err("Invalid shared recording size or file type".into());
    }
    let mut decoder = zstd::Decoder::new(File::open(path)?)?;
    decoder.window_log_max(26)?;
    let mut bytes = Vec::new();
    decoder.take(MAX_REVIEW as u64 + 1).read_to_end(&mut bytes)?;
    if bytes.len() > MAX_REVIEW { return Err("Shared recording exceeds review limit".into()); }
    let env: Envelope = serde_json::from_slice(&bytes)?;
    if env.version != 1 || env.format != FORMAT {
        return Err("Unsupported Ravenswatch shared recording format".into());
    }
    clean_review(env.run)
}

fn inbox_path(path: &Path, inbox: &Path) -> Result<PathBuf> {
    if !path.is_absolute() || !inbox.is_absolute() || inbox.is_symlink() || !path.symlink_metadata()?.is_file() {
        return Err("Shared recording requires a regular local Buddy cache file".into());
    }
    let root = inbox.canonicalize()?;
    let local = path.canonicalize()?;
    if local.parent() != Some(root.as_path()) {
        return Err("Shared recording must be inside the Buddy download cache".into());
    }
    Ok(local)
}

pub fn open_shared(path: &Path) -> Result<ReportViewer> {
    let inbox = std::env::var_os("BUDDY_SHARE_INBOX")
        .ok_or("Shared recording must be opened by Buddy")?;
    let path = inbox_path(path, Path::new(&inbox))?;
    let run = read_review(&path)?;
    if let Ok((plan, _)) = super::plan::plan(run.last()) {
        // A missing plan channel must never prevent viewing the recording.
        if let Err(e) = share::replay_plan(&plan) {
            eprintln!("Could not preview replay build: {e}");
        }
    }
    ReportViewer::from_index(serde_json::to_value(run)?)
}

fn measured_series(run: &Run, label: &str, unit: &str, value: impl Fn(&crate::coach::Row) -> Option<f64>) -> Option<Series> {
    let mut points: Vec<(u32, i32)> = Vec::new();
    for frame in &run.frames {
        if frame.gap { continue; }
        let Some(row) = frame.row(0) else { continue; };
        let Some(n) = value(row).filter(|n| n.is_finite() && *n >= 0. && *n <= i32::MAX as f64) else { continue; };
        let Some(t) = u32::try_from(frame.ms).ok() else { continue; };
        let point = (t, n.round() as i32);
        if points.last().is_some_and(|p| p.0 == t) { *points.last_mut().unwrap() = point; }
        else { points.push(point); }
    }
    if points.len() < 2 { return None; }
    // Use only actual measured points, including both endpoints. Missing
    // samples are not zero-filled or synthesized.
    if points.len() > 64 {
        let last = points.len()-1;
        points = (0..64).map(|i| points[i*last/63]).collect();
    }
    Some(Series { label:label.into(), unit:unit.into(), points })
}

fn preview_series(run: &Run) -> Vec<Series> {
    [
        measured_series(run, "Health", "HP", |r| r.get("hp")?.as_f64()),
        measured_series(run, "Damage", "dmg", |r| {
            let totals = crate::combat::damage_totals(r);
            totals.verified.or_else(|| (totals.combined > 0.).then_some(totals.combined))
                .or_else(|| r.get("damage")?.as_f64())
        }),
    ].into_iter().flatten().collect()
}

// Small authentic pixels from the locally installed game only. No remote
// artwork lookup or path enters the preview. Fit the host's bounded PNG budget.
pub(super) fn preview_icon(icons: &mut crate::hud::icons::Icons, hero: &str, name: &str) -> Option<Vec<u8>> {
    sized_icon(icons, hero, name, 1024)
}

pub(super) fn sized_icon(icons: &mut crate::hud::icons::Icons, hero: &str, name: &str, max: usize) -> Option<Vec<u8>> {
    let (art, _) = icons.get(hero, name)?;
    for size in [32, 24, 20, 16, 12, 10] {
        let thumbnail = image::imageops::resize(art, size, size, image::imageops::FilterType::Triangle);
        let mut bytes = std::io::Cursor::new(Vec::new());
        image::DynamicImage::ImageRgba8(thumbnail).write_to(&mut bytes, image::ImageFormat::Png).ok()?;
        let bytes = bytes.into_inner();
        if bytes.len() <= max { return Some(bytes); }
    }
    None
}

pub(super) fn share_icons() -> crate::hud::icons::Icons {
    let game = std::env::var_os("RW_BUDDY_GAME_DIR").map(PathBuf::from)
        .or_else(|| crate::steam::game_anchor().ok()?.ancestors().nth(3).map(PathBuf::from));
    let cache = crate::paths::current().ok().map(|p| p.artwork());
    if let Some(cache) = cache {
        crate::hud::icons::Icons::combined(game.into_iter(), &cache)
    } else {
        game.as_deref().and_then(|g| crate::hud::icons::Icons::load(g).ok()).unwrap_or_default()
    }
}

fn compact_preview(run: &Run) -> (Vec<(String, String)>, Vec<Cell>) {
    let hero = hero_name(review::hero(run.last()));
    let mut stats = vec![("Duration".into(), review::clock(run.end()))];
    for (key, label) in [("chapter", "Chapter"), ("level", "Level")] {
        if let Some(n) = review::num(run.last(), key) {
            let value = if key == "chapter" && n == 3 { "Epilogue".into() }
                else if key == "chapter" { n.saturating_add(1).to_string() } else { n.to_string() };
            stats.push((label.into(), value));
        }
    }
    let totals = crate::combat::damage_totals(run.last());
    if let Some(damage) = totals.verified.or_else(|| (totals.combined > 0.).then_some(totals.combined))
        .or_else(|| run.last().get("damage")?.as_f64())
        .filter(|n| n.is_finite() && *n >= 0.)
    {
        stats.push(("Damage".into(), (damage as u64).to_string()));
    }

    let mut icons = share_icons();
    let mut cells = Vec::new();
    if let Some(icon_png) = preview_icon(&mut icons, &hero, "@Portrait") {
        let rank = review::num(run.last(), "hero_rank").map(|rank| format!(" • Rank {rank}")).unwrap_or_default();
        cells.push(Cell { label:"Hero".into(), value:hero.clone(), tooltip:format!("{hero}{rank}"), icon_png:Some(icon_png) });
    }
    let catalog = crate::hud::icons::catalog();
    for (name, tier) in review::talents(run.last()) {
        if cells.len() >= 4 { break; }
        // Only known game catalog talent labels, never arbitrary recording strings.
        if !catalog.contains_key(&format!("{hero}/{name}")) || !valid_text(&name, 48) || !valid_text(&tier, 24) {
            continue;
        }
        if let Some(icon_png) = preview_icon(&mut icons, &hero, &name) {
            let tooltip = if tier.is_empty() { name.clone() } else { format!("{name} • {tier}") };
            cells.push(Cell { label:"Talent".into(), value:name, tooltip, icon_png:Some(icon_png) });
        }
    }
    (stats, cells)
}

pub(in crate::desktop) fn share_selected(source: Source, run: Arc<Run>) -> Result<()> {
    let run = selected_review(source, run)?;
    let hero = hero_name(review::hero(run.last()));
    let result = run.result.clone();
    let (stats, cells) = compact_preview(&run);
    let series = preview_series(&run);
    let path = share::new_export("rwrun")?;
    let file = OpenOptions::new().write(true).create_new(true).open(&path)?;
    let result = write_review(file, run).and_then(|()| {
        super::plan::view(None).offer(Draft {
            title: format!("{hero} · {result}"),
            stats, cells, series, accent:Some([247,187,97]), format:FORMAT.into(), path:path.clone(),
        })?;
        Ok(())
    });
    if result.is_err() {
        // Only remove the freshly created export we own.
        let _ = fs::remove_file(&path);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shared_removals_never_turn_cumulative_grants_into_build_goals() -> Result<()> {
        use serde_json::json;
        let mut row = json!({"hero_name":"Pied Piper","saved_talents":[{"name":"Sniper","tier":1}],
            "active_items":"Damage_Attack","grant_totals":"Damage_Attack=3",
            "item_stacks":{"Damage_Attack":3},"inventory_status":"partial",
            "review_inventory_unknown":true});
        let mut legacy = row.clone();
        legacy.as_object_mut().unwrap().remove("review_inventory_unknown");
        legacy["grant_history"] = json!("removal");
        row["review_stacks"] = json!({"Damage_Attack":3});
        let mut restored = legacy.clone();
        restored["inventory_status"] = json!("saved");
        restored["item_stacks"] = json!({"Damage_Attack":2});
        let run = clean_review(serde_json::from_value(json!({
            "id":"run","parts":[],"archived":true,"when":"2026-12-29T12:00:00+00:00","result":"Recorded",
            "frames":[{"ms":1000,"gap":false,"offers":"","advice":"","party":[row,legacy,restored]}],
            "marks":[],"save":null,"offset":0,"timing":"Recorded","wall_ms":1000
        }))?)?;
        let tmp = tempfile::tempdir()?;
        let path = tmp.path().join("selected.rwrun");
        write_review(File::create(&path)?, run)?;
        let decoded = read_review(&path)?;
        let party = &decoded.frames[0].party;
        for player in &party[..2] {
            assert_eq!(player["review_inventory_unknown"], true);
            assert!(!player.contains_key("grant_totals") && !player.contains_key("active_items"));
            assert!(super::super::plan::extract(player)?.goals.items.is_empty());
        }
        assert_eq!(super::super::plan::extract(&party[2])?.goals.items[0].count, 2);
        Ok(())
    }

    #[test]
    fn shared_review_keeps_selected_stats_but_no_private_names_or_paths() -> Result<()> {
        let value = serde_json::json!({
            "id":"remote/private-device/recordings/run-one","parts":["remote/private-device/recordings/run-one"],
            "archived":true,"when":"2026-12-29T12:00:00+00:00","result":"Victory",
            "frames":[{"ms":1000,"gap":false,"offers":"","advice":"","party":[{
                "hero_name":"Scarlet","level":3,"hp":99,"account":"private-player","recording_parent":"C:\\private\\file",
                "party_1_label":"Private buddy","enemy_damage_attack":30,
                "coverage":"layout_only","game_difficulty":2,
                "modifier_coverage":"complete","run_modifiers":"MoreStartingHp"
            }]}],
            "marks":[{"ms":1000,"kind":"Bookmark","label":"My private note"}],
            "save":null,"offset":0,"timing":"Recorded","wall_ms":1000
        });
        let run = clean_review(serde_json::from_value(value)?)?;
        let tmp = tempfile::tempdir()?;
        let path = tmp.path().join("selected.rwrun");
        let digest = review_digest(run.clone())?;
        write_review(File::create(&path)?, run)?;
        assert_eq!(digest, blake3::hash(&fs::read(&path)?).to_hex().to_string());
        let decoded = read_review(&path)?;
        assert_eq!(decoded.result, "Victory");
        assert!(crate::coach::limited(decoded.last()));
        assert_eq!(decoded.last()["modifier_coverage"], "complete");
        assert_eq!(decoded.last()["level"], 3);
        assert_eq!(review::hero(decoded.last()), "Scarlet");
        assert!(decoded.marks.is_empty() && decoded.parts.is_empty());
        let text = serde_json::to_string(&decoded)?;
        for private in ["private-player","private-device","recording_parent","Private buddy","My private note"] {
            assert!(!text.contains(private), "private value leaked: {private}");
        }
        assert!(inbox_path(&path, tmp.path()).is_ok());
        let unrelated = tempfile::tempdir()?;
        assert!(inbox_path(&path, unrelated.path()).is_err());
        let mut viewer = ReportViewer::from_index(serde_json::to_value(decoded)?)?;
        assert_eq!(viewer.clock(), 1.);
        viewer.seek(200);
        assert_eq!(viewer.clock(), 0.2);
        viewer.seek(u64::MAX);
        assert_eq!(viewer.clock(), 1.);
        Ok(())
    }

    #[test]
    fn future_modifiers_keep_known_effects_without_claiming_complete_coverage() {
        for (ids, expected, coverage) in [
            ("", "", "complete"),
            ("FutureModifier", "", "partial"),
            ("MoreStartingHp|FutureModifier", "MoreStartingHp", "partial"),
        ] {
            let mut row = serde_json::json!({"run_modifiers":ids,"modifier_coverage":"complete"});
            for _ in 0..2 {
                clean_modifiers(row.as_object_mut().unwrap());
                assert_eq!(row["run_modifiers"], expected);
                assert_eq!(row["modifier_coverage"], coverage);
            }
        }
    }

    #[test]
    fn coverage_fields_only_carry_recognized_states() {
        assert!(row_field("modifier_coverage", &"partial".into()));
        for key in ["coverage", "modifier_coverage"] {
            assert!(!row_field(key, &"private-player".into()));
            assert!(!row_field(key, &serde_json::json!({"state":"complete"})));
        }
    }

    #[test]
    fn verifies_real_selected_archive_and_keeps_only_its_review_and_measured_series() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let dir = tmp.path().join("recordings");
        fs::create_dir_all(&dir)?;
        for (index, hero) in [(1,"Scarlet"),(2,"Aladdin")] {
            let mut body = Vec::new();
            for (ms, row) in [
                (0, serde_json::json!({"hero_name":hero,"hp":100,"max_hp":100,"chapter":0,"level":1,"damage":5})),
                (1000, serde_json::json!({"hero_name":hero,"hp":80,"max_hp":100,"chapter":0,"level":2,"damage":30})),
                (1500, serde_json::json!({"buddy_status":"defeat"})),
            ] {
                serde_json::to_writer(&mut body, &serde_json::json!({"version":1,"elapsed_ms":ms,"snapshot":{"status":"fresh","data":row}}))?;
                body.push(b'\n');
            }
            fs::write(dir.join(format!("run-20261229-12000{index}-000001.jsonl.zst")), zstd::encode_all(body.as_slice(), 1)?)?;
        }
        let mut index = review::Index::new(false);
        let runs = index.scan(tmp.path())?;
        assert_eq!(runs.len(), 2);
        let run = runs.iter().find(|r| review::hero(r.last()) == "Scarlet").unwrap().clone();
        let source = Source { root:tmp.path().to_owned(), local:false, all_devices:false, peer:None };
        let review = selected_review(source, run)?;
        assert_eq!(review::hero(review.last()), "Scarlet");
        let json = serde_json::to_string(&review)?;
        assert!(!json.contains("Aladdin"));
        let series = preview_series(&review);
        assert!(series.iter().any(|s| s.label == "Health" && s.points.first().unwrap().1 == 100 && s.points.last().unwrap().1 == 80));
        assert!(series.iter().all(|s| s.points.len() <= 64 && s.points.windows(2).all(|w| w[0].0 < w[1].0)));
        Ok(())
    }
}
