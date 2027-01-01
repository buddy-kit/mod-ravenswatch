//! Portable hosted run review. The only native adapter is archive discovery;
//! rendering is the existing desktop detail view, not a second implementation.
use super::*;
use crate::desktop::review::{self, Run};

#[cfg(not(target_arch = "wasm32"))]
pub struct ReportRequest {
    source: Source,
    run: Arc<Run>,
}

#[cfg(not(target_arch = "wasm32"))]
pub struct ReportArchive {
    pub name: String,
    pub modified_ms: i64,
    pub bytes: Vec<u8>,
}

#[cfg(not(target_arch = "wasm32"))]
pub struct PreparedReport {
    pub recording_id: String,
    pub offset_ms: u64,
    pub hero: String,
    pub result: String,
    pub start_ms: i64,
    pub end_ms: i64,
    pub duration_ms: u64,
    pub archives: Vec<ReportArchive>,
}

#[cfg(not(target_arch = "wasm32"))]
impl ReportRequest {
    pub(super) fn new(source: Source, run: Arc<Run>) -> Self {
        Self { source, run }
    }
    /// Resolve only the selected run's finished recording parts. Never send live
    /// streams, unrelated library records, local paths or saved profiles.
    pub fn prepare(self) -> Result<PreparedReport> {
        use std::{
            collections::HashSet,
            io::{Read, Seek},
        };
        let run = self.run;
        if !run.archived || run.save.is_some() {
            return Err("Select a finished recording".into());
        }
        let paths = match &self.source.peer {
            Some(id) => source::peer_files(&self.source.root, id)?,
            None => source::review_files(&self.source.root, self.source.all_devices)?,
        };
        let mut archives = Vec::new();
        let mut names = HashSet::new();
        let mut bytes_total = 0usize;
        for id in &run.parts {
            let name = format!(
                "{}.jsonl.zst",
                id.rsplit('/')
                    .next()
                    .ok_or("Missing recording identifier")?
            );
            if !archive_name(&name) || !names.insert(name.clone()) {
                return Err("Unsupported or ambiguous recording part".into());
            }
            let mut candidates = paths.iter().filter(|path| {
                if path.file_name().and_then(|n| n.to_str()) != Some(name.as_str()) {
                    return false;
                }
                if !self.source.all_devices {
                    return true;
                }
                let Ok(rel) = path.strip_prefix(&self.source.root) else {
                    return false;
                };
                let folder = rel.parent().unwrap_or_else(|| std::path::Path::new(""));
                let logical = if let Ok(local) = folder.strip_prefix("library") {
                    local.to_owned()
                } else if let Ok(remote) = folder
                    .strip_prefix("devices")
                    .or_else(|_| folder.strip_prefix("paired"))
                {
                    PathBuf::from("remote").join(remote)
                } else {
                    return false;
                };
                format!(
                    "{}/{}",
                    logical.to_string_lossy().replace('\\', "/"),
                    name.trim_end_matches(".jsonl.zst")
                ) == *id
            });
            let path = candidates
                .next()
                .ok_or("A recording part is still live or missing")?;
            if candidates.next().is_some() {
                return Err("Ambiguous recording part".into());
            }
            let meta = path.symlink_metadata()?;
            if !meta.is_file() || meta.len() == 0 || meta.len() > (80 << 20) {
                return Err("Invalid recording size".into());
            }
            let mut file = std::fs::File::open(path)?;
            verify_archive(&mut file)?;
            file.rewind()?;
            let mut bytes = Vec::new();
            file.take((80 << 20) + 1).read_to_end(&mut bytes)?;
            bytes_total = bytes_total
                .checked_add(bytes.len())
                .ok_or("Recording too large")?;
            if bytes.len() as u64 != meta.len() || bytes_total > 80 << 20 {
                return Err("Recording too large or changed during upload".into());
            }
            let modified_ms = i64::try_from(
                meta.modified()?
                    .duration_since(std::time::UNIX_EPOCH)?
                    .as_millis(),
            )?;
            archives.push(ReportArchive {
                name,
                modified_ms,
                bytes,
            });
        }
        if archives.is_empty() || archives.len() > 64 {
            return Err("Invalid recording part count".into());
        }
        let start_ms = run.when.timestamp_millis();
        Ok(PreparedReport {
            recording_id: run.id.rsplit('/').next().unwrap_or_default().into(),
            offset_ms: run.offset,
            hero: review::hero(run.last()).into(),
            result: run.result.clone(),
            start_ms,
            end_ms: start_ms.saturating_add(i64::try_from(run.wall_ms)?),
            duration_ms: run.end(),
            archives,
        })
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl Desktop {
    pub fn report_enabled(&mut self, enabled: bool) {
        self.report_enabled = enabled;
    }
    pub fn take_report_request(&mut self) -> Option<ReportRequest> {
        Some(ReportRequest {
            source: self.src.clone(),
            run: self.report_request.take()?,
        })
    }
}

/// UI state is deliberately read-only: no OS library worker, controller,
/// restore, favorite mutation, recorder or platform navigation in web reports.
pub struct ReportViewer {
    app: Desktop,
    run: Arc<Run>,
}
impl ReportViewer {
    pub fn from_index(value: serde_json::Value) -> Result<Self> {
        let mut run: Run = serde_json::from_value(value)?;
        if run.frames.is_empty()
            || run
                .frames
                .iter()
                .any(|f| f.party.is_empty() || f.party.len() > 4)
            || run.frames.windows(2).any(|p| p[0].ms > p[1].ms)
            || run.save.is_some()
        {
            return Err("Invalid portable Ravenswatch review".into());
        }
        // The portable format skips the derived Run History badges.
        for frame in &run.frames {
            if !frame.gap {
                run.challenges.observe(&frame.party[0]);
            }
        }
        let (send, _) = mpsc::channel();
        let (_, receive) = mpsc::channel();
        let mut app = Desktop::with_channels_mode(
            false,
            Source {
                root: PathBuf::new(),
                local: false,
                all_devices: false,
                peer: None,
            },
            None,
            input::Controls::default(),
            Arc::new(AtomicBool::new(false)),
            send,
            receive,
            true,
        );
        app.pending = 0;
        let run = Arc::new(run);
        app.select(&run);
        Ok(Self { app, run })
    }
    pub fn draw(&mut self, ui: &mut egui::Ui) {
        self.app.report_detail(ui, &self.run);
    }
    /// Deep link to a recorded time without carrying external navigation state.
    pub fn seek(&mut self, milliseconds: u64) {
        self.app.cursor = milliseconds.min(self.run.end());
        self.app.cursor_event = None;
        self.app.follow = false;
    }
    pub fn clock(&self) -> f64 {
        self.app.cursor as f64 / 1000.
    }
}

#[cfg(all(feature = "buddy-plugin-ui", not(target_arch = "wasm32")))]
pub fn raven_report(recording: PreparedReport) -> anyhow::Result<dk2b_report_types::Report> {
    use base64::{Engine as _, engine::general_purpose::STANDARD};
    use dk2b_report_types::{Cursor, Packet, Report, Summary, VERSION};
    let clock = recording.duration_ms as f64 / 1000.;
    let count = recording.archives.len() as i64;
    let mut packets = Vec::new();
    for (i, archive) in recording.archives.into_iter().enumerate() {
        let id = (i + 1) as i64;
        let raw = serde_json::value::RawValue::from_string(serde_json::to_string(
            &serde_json::json!({"name": archive.name, "modified_ms": archive.modified_ms, "archive_b64": STANDARD.encode(archive.bytes)}),
        )?)?;
        packets.push(Packet {
            id,
            session_id: 1,
            received_ms: archive.modified_ms,
            clock: (id == count).then_some(clock),
            raw,
        });
    }
    let created_ms = i64::try_from(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)?
            .as_millis(),
    )?;
    Ok(Report {
        reference: None,
        game_id: "ravenswatch".into(),
        version: VERSION,
        id: uuid::Uuid::new_v4().to_string(),
        agent_version: env!("CARGO_PKG_VERSION").into(),
        nickname: String::new(),
        comment: String::new(),
        created_ms,
        summary: Summary {
            dota_match_id: recording.recording_id.clone(),
            hero: recording.hero,
            mode: "Run".into(),
            result: recording.result,
            first_seen: recording.start_ms,
            last_seen: recording.end_ms,
        },
        cursor: Cursor {
            packet_id: count,
            requested_clock: Some(clock),
        },
        packets,
        plans: vec![],
        teammates: vec![],
        chat: None,
        timeline: serde_json::json!({"recording_id": recording.recording_id, "offset_ms": recording.offset_ms}),
    })
}

/// Upload worker is kept in the game subprocess; host's shared configuration and
/// signed profile proof remain platform-owned. Captured target is immutable per job.
#[cfg(all(feature = "buddy-plugin-ui", not(target_arch = "wasm32")))]
pub struct HostedReports {
    target: Option<dk2b_report_wire::ReportTarget>,
    next: std::time::Instant,
    worker: Option<std::thread::JoinHandle<std::result::Result<(), String>>>,
}
#[cfg(all(feature = "buddy-plugin-ui", not(target_arch = "wasm32")))]
impl Default for HostedReports {
    fn default() -> Self {
        Self {
            target: None,
            next: std::time::Instant::now(),
            worker: None,
        }
    }
}
#[cfg(all(feature = "buddy-plugin-ui", not(target_arch = "wasm32")))]
impl HostedReports {
    pub fn before_draw(&mut self, app: &mut Desktop) {
        if std::time::Instant::now() >= self.next {
            self.next = std::time::Instant::now() + Duration::from_secs(2);
            self.target = dk2b_report_wire::configured_target().ok().flatten();
        }
        if self.worker.as_ref().is_some_and(|w| w.is_finished()) {
            match self.worker.take().unwrap().join() {
                Ok(Ok(())) => app.alert("Ravenswatch report uploaded"),
                Ok(Err(e)) => app.alert(&format!("Report failed: {e}")),
                Err(_) => app.alert("Report worker interrupted"),
            }
        }
        app.report_enabled(self.target.is_some() && self.worker.is_none());
    }
    pub fn after_draw(&mut self, app: &mut Desktop) {
        let Some(request) = app.take_report_request() else {
            return;
        };
        let Some(target) = self.target.clone() else {
            app.alert("Configure a report server in Buddy");
            return;
        };
        if self.worker.is_some() {
            return;
        }
        app.alert("Preparing Ravenswatch report");
        self.worker = Some(std::thread::spawn(move || {
            let result = (|| -> anyhow::Result<()> {
                let prepared = request
                    .prepare()
                    .map_err(|e| anyhow::anyhow!(e.to_string()))?;
                let report = raven_report(prepared)?;
                let bytes = dk2b_report_wire::encode(&report)?;
                let dir = super::data_root()
                    .map_err(|e| anyhow::anyhow!(e.to_string()))?
                    .join("report-client-v2");
                let runtime = tokio::runtime::Builder::new_multi_thread()
                    .enable_all()
                    .build()?;
                runtime.block_on(async {
                    let endpoint = buddy_net::report_endpoint(&dir).await?;
                    let result = target
                        .upload_profile_with_progress(&endpoint, &bytes, &report.id, |_| {})
                        .await;
                    endpoint.close().await;
                    result
                })
            })();
            result.map_err(|e| e.to_string())
        }));
    }
}

#[test]
fn portable_review_recovers_local_settings_across_gaps() -> Result<()> {
    let viewer = ReportViewer::from_index(serde_json::json!({
        "id":"shared-run","parts":[],"when":"2026-12-29T12:00:00+00:00","result":"Victory",
        "frames":[
            {"ms":0,"gap":true,"offers":"","advice":"","party":[{"game_difficulty":0}]},
            {"ms":100,"gap":false,"offers":"","advice":"","party":[
                {"game_difficulty":2,"run_modifiers":"MoreStartingHp","modifier_coverage":"partial"},
                {"run_modifiers":"NoFeathers","modifier_coverage":"complete"}
            ]},
            {"ms":200,"gap":false,"offers":"","advice":"","party":[{}]}
        ],
        "marks":[],"save":null,"offset":0,"timing":"Recorded","wall_ms":200
    }))?;
    let settings = &viewer.run.challenges;
    assert_eq!(settings.difficulty, Some("Darkness"));
    assert!(!settings.complete);
    assert_eq!(settings.modifiers.len(), 1);
    assert_eq!(settings.modifiers[0].id, "MoreStartingHp");
    Ok(())
}

/// The browser uses desktop Run History with a small index and one open replay.
pub struct ArchiveViewer {
    app: Desktop,
    loaded: Option<Arc<Run>>,
}

impl ArchiveViewer {
    pub fn new(ctx: &egui::Context) -> Self {
        view::style(ctx);
        let mut app = Desktop::with_channels_mode(
            false,
            Source {
                root: PathBuf::new(),
                local: false,
                all_devices: false,
                peer: None,
            },
            None,
            input::Controls::default(),
            Arc::new(AtomicBool::new(false)),
            mpsc::channel().0,
            mpsc::channel().1,
            true,
        );
        app.pending = 0;
        app.icons = crate::hud::icons::Icons::browser();
        Self { app, loaded: None }
    }

    pub fn missing_artwork(&self) -> impl Iterator<Item = String> + '_ {
        self.app.icons.missing()
    }
    pub fn artwork(&mut self, hash: &str, bytes: &[u8]) {
        self.app.icons.supply(hash, bytes);
    }

    pub fn update_list(&mut self, mut value: serde_json::Value) -> Result<()> {
        if value["version"] != 1 {
            return Err("Unsupported archive version".into());
        }
        let mut rows: Vec<Run> = serde_json::from_value(value["runs"].take())?;
        for r in &mut rows {
            if r.frames.len() != 1
                || r.frames[0].party.is_empty()
                || r.id.len() != 64
                || !r.id.bytes().all(|b| b.is_ascii_hexdigit())
                || r.save.is_some()
            {
                return Err("Invalid archive entry".into());
            }
            r.challenges.observe(&r.frames[0].party[0]);
        }
        self.app.records = rows.into_iter().map(Arc::new).collect();
        Ok(())
    }

    pub fn open(&mut self, mut value: serde_json::Value) -> Result<()> {
        if value["version"] != 1 {
            return Err("Unsupported recording version".into());
        }
        let r = ReportViewer::from_index(value["run"].take())?.run;
        if self.app.matches(&r) {
            self.app.select(&r);
            self.loaded = Some(r);
        }
        Ok(())
    }

    pub fn draw(&mut self, ctx: &egui::Context, status: &str) -> Option<String> {
        ctx.set_theme(egui::ThemePreference::Dark);
        view::theme(ctx);
        let input = self.app.controls.read(ctx, false);
        let selected = self.app.list(ctx, &input);
        let mut request = None;
        egui::CentralPanel::default().show(ctx, |ui| {
            if !status.is_empty() {
                ui.label(status);
            }
            if let Some(row) = selected {
                if let Some(run) = &self.loaded
                    && self.app.matches(run)
                {
                    self.app.detail(ui, run, &input);
                } else {
                    request = Some(row.id.clone());
                    ui.spinner();
                }
            } else if status.is_empty() {
                ui.label(if self.app.records.is_empty() {
                    "No finished runs yet. Pair a device or import a recording."
                } else {
                    "No matching runs."
                });
            }
        });
        request
    }
}
