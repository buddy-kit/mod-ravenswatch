use super::*;
use crate::{bookmarks::Note, library};

pub(in crate::desktop) fn attach(runs: &mut [Arc<Run>], notes: &[Note]) {
    for r in runs.iter_mut().filter(|r| r.save.is_none()) {
        let mut added = Vec::new();
        for n in notes.iter().filter(|n| {
            !n.deleted
                && r.parts
                    .iter()
                    .any(|id| id.rsplit('/').next() == Some(&n.part))
        }) {
            let frames = r.frames.iter().enumerate().filter_map(|(i, f)| {
                let (part, elapsed) = f.anchor.as_ref()?;
                (part.as_ref() == n.part).then_some((*elapsed, f.ms, i))
            });
            let Some((start, _, _)) = frames.clone().next() else {
                continue;
            };
            let Some((end, _, _)) = frames.clone().next_back() else {
                continue;
            };
            if n.elapsed < start || n.elapsed > end.saturating_add(1000) {
                continue;
            }
            if let Some((_, ms, sample)) = frames.min_by_key(|(elapsed, _, _)| elapsed.abs_diff(n.elapsed)) {
                added.push(review::Mark {
                    ms,
                    sample: Some(sample),
                    kind: Kind::Bookmark,
                    label: if n.text.is_empty() {
                        "Bookmark".into()
                    } else {
                        format!("Bookmark · {}", n.text)
                    },
                    theft: None,
                    note: Some(n.clone()),
                });
            }
        }
        if !added.is_empty() {
            let run = Arc::make_mut(r);
            run.marks.extend(added);
            run.marks.sort_by_key(|m| (m.ms, m.sample));
        }
    }
}

impl App {
    pub(super) fn mark(&mut self, r: &Run) {
        let sample = r.sample_at(self.cursor, self.cursor_event);
        if let Some(n) = r
            .marks
            .iter()
            .find(|m| m.sample == Some(sample) && m.note.is_some())
        {
            self.note = n.note.clone();
            return;
        }
        let f = r.frames[sample].expanded();
        if let Some((part, elapsed)) = &f.anchor {
            self.save_note(Note::new(part.to_string(), *elapsed, ""));
        } else {
            self.tell("Select a recorded moment.")
        }
    }
    fn save_note(&mut self, mut n: Note) {
        n.revision = chrono::Utc::now().timestamp_micros();
        match library::root().and_then(|root| n.write(&root)) {
            Ok(()) => {
                self.request(Request::Scan);
                self.tell(if n.deleted {
                    "Bookmark removed"
                } else {
                    "Bookmark saved"
                });
            }
            Err(e) => self.tell(e.to_string()),
        }
    }
    pub(super) fn note_editor(&mut self, ctx: &Context, input: &Input) {
        if let Some(report) = self.diagnostic.take() {
            self.report_dialog(ctx, input, report);
            return;
        }
        let Some(mut n) = self.note.take() else {
            return;
        };
        let mut save = false;
        let mut cancel = false;
        Modal::new(Id::new("bookmark"))
            .frame(paper(ctx))
            .show(ctx, |ui| {
                ui.set_width((ctx.content_rect().width() - 60.).min(380.));
                ui.label(title("Bookmark", 22.).color(GOLD));
                let field = ui.add(
                    TextEdit::singleline(&mut n.text)
                        .hint_text("Optional note")
                        .char_limit(120)
                        .desired_width(f32::INFINITY),
                );
                save = field.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                cancel = input.back || ui.input(|i| i.key_pressed(Key::Escape));
                if self.controls.device.pad() {
                    let [a, b, x, ..] = self.controls.device.labels();
                    ui.label(small(format!("{a} Save   {b} Cancel   {x} Edit")));
                    if input.action {
                        field.request_focus();
                    }
                    save |= input.accept;
                }
                ui.horizontal(|ui| {
                    save |= ui.button("Save").clicked();
                    cancel |= ui.button("Cancel").clicked();
                    let button = format!("{}  Report", self.controls.device.labels()[3]);
                    if ui.button(button).clicked() || input.star {
                        self.diagnostic = self.records.iter().find(|r| self.matches(r))
                            .and_then(|r| {
                                let mark = r.marks.iter().find(|m| m.note.as_ref().is_some_and(|note|
                                    note.part == n.part && note.elapsed == n.elapsed))?;
                                diagnostic::Report::at(r.frames.get(mark.sample?)?)
                            });
                        if self.diagnostic.is_none() { self.tell("Bookmark sample unavailable"); }
                    }
                    if ui.button("Delete").clicked() {
                        n.deleted = true;
                        n.text.clear();
                        save = true;
                    }
                });
            });
        if save {
            self.save_note(n)
        } else if !cancel {
            self.note = Some(n)
        }
    }
}

#[test]
fn marks_follow_samples_without_becoming_telemetry() {
    let dir = crate::library::tests::Temp::new();
    let part = "run-20261227-031929-803475";
    let path = dir.recordings().join(format!("{part}.jsonl"));
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let lines=(0..4).map(|i|serde_json::json!({"version":1,"elapsed_ms":500+i*1000,"snapshot":{"status":"fresh","data":{"hero_name":"Beowulf","level":i+1,"chapter":0}}}).to_string()).collect::<Vec<_>>().join("\n");
    std::fs::write(&path, &lines).unwrap();
    let mut runs = review::Index::new(false).scan(&dir.0).unwrap();
    let expected = runs[0].frames[1].ms;
    attach(&mut runs, &[Note::new(part.into(), 1490, "Private note")]);
    let mark = runs[0].marks.iter().find(|m| m.note.is_some()).unwrap();
    assert_eq!(mark.ms, expected);
    let report = diagnostic::Report::at(&runs[0].frames[mark.sample.unwrap()]).unwrap();
    assert!(report.facts.contains(&format!("({expected} ms)")));
    assert!(!report.facts.contains("Private note"));
    assert!(
        !runs[0]
            .portable()
            .unwrap()
            .to_string()
            .contains("Private note")
    );
    assert_eq!(std::fs::read_to_string(path).unwrap(), lines);
}
