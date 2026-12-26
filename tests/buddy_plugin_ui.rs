#![cfg(all(feature = "buddy-plugin-ui", not(target_arch = "wasm32")))]

use buddy_plugin_api::{self as api, Request};
use eframe::egui;
use std::{
    io::Write,
    process::{Command, Stdio},
    thread,
    time::Duration,
};

#[test]
fn original_view_emits_frames_for_an_imported_recording() -> Result<(), Box<dyn std::error::Error>>
{
    let library = tempfile::tempdir()?;
    let recordings = library.path().join("recordings");
    std::fs::create_dir(&recordings)?;
    let mut body = Vec::new();
    for (ms, row) in [
        (
            0,
            serde_json::json!({"hero_name":"Scarlet","hp":100,"max_hp":100,"chapter":0,"level":1}),
        ),
        (
            1000,
            serde_json::json!({"hero_name":"Scarlet","hp":80,"max_hp":100,"chapter":0,"level":2}),
        ),
        (1500, serde_json::json!({"buddy_status":"defeat"})),
    ] {
        serde_json::to_writer(
            &mut body,
            &serde_json::json!({"version":1,"elapsed_ms":ms,"snapshot":{"status":"fresh","data":row}}),
        )?;
        body.write_all(b"\n")?;
    }
    std::fs::write(
        recordings.join("run-20261224-184808-905610.jsonl.zst"),
        zstd::encode_all(body.as_slice(), 1)?,
    )?;
    let mut child = Command::new(env!("CARGO_BIN_EXE_ravenswatch-buddy"))
        .arg("--buddy-plugin-ui")
        .arg("--library")
        .arg(library.path())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()?;
    let result = (|| -> Result<(), Box<dyn std::error::Error>> {
        let mut send = child.stdin.take().ok_or("Missing plugin input")?;
        let mut recv = child.stdout.take().ok_or("Missing plugin output")?;
        let mut saw_texture = false;
        let mut max_vertices = 0;
        for index in 0..12 {
            api::request(
                &mut send,
                &Request::Render {
                    protocol: api::PROTOCOL,
                    input: egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(1100., 760.),
                        )),
                        time: Some(index as f64 * 0.1),
                        ..Default::default()
                    },
                },
            )?;
            let frame = api::receive(&mut recv)?;
            saw_texture |= !frame.textures.set.is_empty();
            max_vertices = max_vertices.max(
                frame
                    .meshes
                    .iter()
                    .map(|(_, m)| m.vertices.len())
                    .sum::<usize>(),
            );
            if index > 2 && max_vertices > 1200 {
                break;
            }
            thread::sleep(Duration::from_millis(50));
        }
        api::request(&mut send, &Request::Exit)?;
        if !child.wait()?.success() {
            return Err("Embedded viewer did not exit cleanly".into());
        }
        assert!(saw_texture, "Original font atlas was not transmitted");
        assert!(
            max_vertices > 500,
            "Original UI did not render enough geometry: {max_vertices}"
        );
        eprintln!(
            "Ravenswatch original view rendered {max_vertices} vertices from imported recording"
        );
        Ok(())
    })();
    if result.is_err() {
        let _ = child.kill();
        let _ = child.wait();
    }
    result
}
