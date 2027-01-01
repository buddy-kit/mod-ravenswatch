use super::*;

#[derive(Default)]
pub(in crate::desktop) struct Report {
    description: String,
    pub(super) facts: String,
    preview: Option<String>,
}

fn advice(text: Option<&str>) -> &'static str {
    match text.map(|s| s.split('·').next().unwrap_or("").trim()) {
        None => "Unavailable",
        Some("") => "No recommendation",
        Some("Suggested") => "Suggested",
        Some("Take") => "Take",
        Some("Skip") => "Skip",
        Some("Check reroll cost") => "Check reroll cost",
        Some("Reroll if free") => "Reroll if free",
        Some("Reroll") => "Reroll",
        Some("Pick 1") => "Pick 1",
        Some("Pick 2") => "Pick 2",
        Some("Pick 3") => "Pick 3",
        Some("Pick 4") => "Pick 4",
        Some("Pick 5") => "Pick 5",
        Some("Pick 6") => "Pick 6",
        _ => "Other recommendation",
    }
}

// Only closed vocabulary and bounded numeric observations leave the replay.
fn facts(ms: u64, row: &Row, current: &str) -> String {
    let mut fields = vec![
        format!("Moment  {} ({ms} ms)", clock(ms)),
        format!("Viewer  {}", env!("CARGO_PKG_VERSION")),
    ];
    if let Some(v) = row
        .get("recording_version")
        .and_then(|v| v.as_str())
        .filter(|s| {
            let numeric = |v: &str| v.parse::<u16>().is_ok_and(|n| n.to_string() == v);
            let (base, rc) = s
                .split_once("-rc")
                .map_or((*s, None), |(v, n)| (v, Some(n)));
            base.split('.').count() == 3 && base.split('.').all(numeric) && rc.is_none_or(numeric)
        })
    {
        fields.push(format!("Recorder  {v}"));
    }
    if let Some(v) = row
        .get("game_build_sha256")
        .and_then(|v| v.as_str())
        .filter(|s| s.len() == 64 && s.bytes().all(|c| c.is_ascii_hexdigit()))
    {
        fields.push(format!("Game fingerprint  {}", &v[..12]));
    }
    if crate::heroes::known(hero(row)) {
        fields.push(format!("Hero  {}", hero(row)));
    }
    for (key, label) in [
        ("level", "Level"),
        ("hp", "HP"),
        ("max_hp", "Max HP"),
        ("rerolls", "Stars"),
        ("hero_count", "Party size"),
    ] {
        if let Some(n) = num(row, key).filter(|n| *n <= 100_000) {
            fields.push(format!("{label}  {n}"));
        }
    }
    if let Some(n) = num(row, "chapter").filter(|n| *n < 10) {
        fields.push(format!("Chapter  {}", n + 1));
    }
    fields.push(format!(
        "Recorded advice  {}",
        advice(row.get("recording_advice").and_then(|v| v.as_str()))
    ));
    fields.push(format!("Current advice  {}", advice(Some(current))));
    fields.join("\n")
}

impl Report {
    pub(super) fn at(frame: &review::Frame) -> Option<Self> {
        let frame = frame.expanded();
        Some(Self {
            facts: facts(frame.ms, frame.party.first()?, &frame.advice),
            ..Default::default()
        })
    }
    fn save(text: &str) -> crate::Result<String> {
        use std::{fs, io::Write};
        #[cfg(all(feature = "buddy-plugin-ui", not(target_arch = "wasm32")))]
        let dir = directories::UserDirs::new()
            .and_then(|d| d.download_dir().map(|p| p.to_owned()))
            .ok_or("Downloads folder unavailable")?;
        #[cfg(not(all(feature = "buddy-plugin-ui", not(target_arch = "wasm32"))))]
        let dir = crate::paths::current()?.data.join("reports");
        fs::create_dir_all(&dir)?;
        let path = dir.join(format!(
            "Ravenswatch-report-{}.txt",
            chrono::Utc::now().timestamp_micros()
        ));
        let mut file = fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&path)?;
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
        Ok(format!("Saved {}", path.display()))
    }
}

impl App {
    pub(super) fn report_dialog(&mut self, ctx: &Context, input: &Input, mut report: Report) {
        let mut dismiss = false;
        Modal::new(Id::new("local diagnostic")).frame(paper(ctx)).show(ctx,|ui|{
            ui.set_width((ctx.content_rect().width()-60.).min(510.));
            ui.label(title("Local bug report",22.).color(GOLD));
            ui.label(small("No upload or recording attachment. Leave private details out of your description."));
            let [ok,back,edit,..]=self.controls.device.labels();
            if let Some(body)=&report.preview{
                ScrollArea::vertical().max_height((ctx.content_rect().height()-240.).max(90.)).show(ui,|ui|{
                    ui.scroll_with_delta(vec2(0.,input.scroll-35.*input.row as f32));
                    ui.label(body);
                });
                let mut revise=false;
                ui.horizontal(|ui|{
                    if ui.button(format!("{ok}  Save locally")).clicked()||input.accept{
                        match Report::save(body){
                            Ok(msg)=>{self.tell(msg);dismiss=true;}
                            Err(e)=>self.tell(e.to_string()),
                        }
                    }
                    revise=ui.button(format!("{back}  Review")).clicked()||input.back;
                });
                if revise{report.preview=None;}
            }else{
                let field=ui.add(TextEdit::multiline(&mut report.description).desired_rows(3).char_limit(360).desired_width(f32::INFINITY).hint_text("What happened?"));
                if input.action{field.request_focus();}
                ui.label(small(format!("{edit}  Edit description")));
                ui.horizontal(|ui|{
                    if ui.button(format!("{ok}  Preview")).clicked()||input.accept {
                        report.preview=Some(format!("Ravenswatch Buddy\n{}\n\n{}",report.facts,report.description.trim()));
                    }
                    dismiss=ui.button(format!("{back}  Cancel")).clicked()||input.back;
                });
            }
        });
        if dismiss {
            self.note = None;
        } else {
            self.diagnostic = Some(report);
        }
    }
}

#[test]
fn paired_and_legacy_reports_only_include_known_fields() {
    let row = serde_json::json!({"hero_name":"Beowulf","hp":72,"hero_count":2,"recording_advice":"Pick 2 · private",
        "account":"private","path":"/private","token":"private","recording_version":"0.8.0-rc4","peer":"private"});
    let body = facts(1100, row.as_object().unwrap(), "Skip · private");
    assert!(
        body.contains("Pick 2")
            && body.contains("Skip")
            && body.contains("72")
            && body.contains("rc4")
    );
    assert!(!body.contains("private"));
    let old = facts(0, &Row::new(), "");
    assert!(old.contains("Unavailable") && !old.contains("Hero  ") && !old.contains("HP  "));
}
