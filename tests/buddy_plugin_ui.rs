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
fn open_view_refreshes_portrait_and_analysis_when_shared_cache_arrives() -> Result<(), Box<dyn std::error::Error>>
{
    let home = tempfile::tempdir()?;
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
            serde_json::json!({"hero_name":"Scarlet","hp":80,"max_hp":100,"chapter":0,"level":2,
                "marker_hero_xyz":[0,1,2],"marker_generation":1,"combat_run":1,
                "marker_probe":{"id":1,"change":"display_on","sample":{"asset":"Rare_Chest",
                    "display":true,"small":true,"big":true,"xyz":[100,0,20]}}}),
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
        .env("RW_BUDDY_HOME", home.path())
        .env("RW_BUDDY_GAME_DIR", home.path().join("no-install"))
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
        let mut portrait = false;
        let mut open_analysis = false;
        let mut analysis = false;
        let mut chest = false;
        for index in 0..160 {
            if index == 6 {
                // A synthetic cooked texture, no asset_map.json or game on this device.
                let folder = home.path().join("cache/artwork/DarkTalesResources/_Cooking/Jd");
                std::fs::create_dir_all(&folder)?;
                for (name, side) in [
                    ("Ui/Heroes/Red/Portrait_RED_01.png.Texture.dxt", 40u32),
                    ("Ui/MiniMap/Icons/High/Minimap_IconHigh_Chest.png.Texture.dxt", 128),
                ] {
                    let size = side * side;
                    let mut data = vec![0; size as usize + 200];
                    data[20..29].copy_from_slice(b"oCTexture");
                    for (offset, value) in [
                        (137, side), (141, side), (149, 5),
                        (153, size), (157, size), (size as usize + 196, 0xaabb2222),
                    ] {
                        data[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
                    }
                    std::fs::write(folder.join(buddy_net::assets::Assets::cache_name(name)), data)?;
                }
                let mut bg = b"RW-MAP-1".to_vec();
                bg.resize(8 + 352 * 352 * 4, 255);
                let name = "Ui/MiniMap/Dark_Hills_Mini_Map.png.Texture.dxt";
                std::fs::write(folder.join(buddy_net::assets::Assets::cache_name(name)), bg)?;
            }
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
                        events: if std::mem::take(&mut open_analysis) {
                            vec![egui::Event::Key {
                                key: egui::Key::I, physical_key: None, pressed: true,
                                repeat: false, modifiers: Default::default(),
                            }]
                        } else { vec![] },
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
            if frame.textures.set.iter().any(|(_, delta)| delta.image.size() == [40, 40]) {
                assert!(index >= 6);
                open_analysis = !portrait;
                portrait = true;
            }
            let received = |size| frame.textures.set.iter().any(|(_, d)| d.image.size() == [size, size]);
            analysis |= received(352);
            chest |= received(128);
            if analysis && chest {
                break;
            }
            thread::sleep(Duration::from_millis(50));
        }
        api::request(&mut send, &Request::Exit)?;
        if !child.wait()?.success() {
            return Err("Embedded viewer did not exit cleanly".into());
        }
        assert!(portrait, "New portrait never reached the open viewer");
        assert!(chest, "Analysis did not pick up the cached chest pin");
        assert!(analysis, "Analysis did not pick up the cached chapter map");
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

#[test]
fn window_settings_do_not_copy_ids_on_navigation() -> Result<(), Box<dyn std::error::Error>> {
    let home = tempfile::tempdir()?;
    let exe = env!("CARGO_BIN_EXE_ravenswatch-buddy");
    let mut child = Command::new(exe)
        .env("RW_BUDDY_HOME", home.path())
        .arg("--buddy-plugin-ui")
        .arg("--library")
        .arg(home.path())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let mut send = child.stdin.take().unwrap();
    let mut recv = child.stdout.take().unwrap();
    let mut copied = None;
    let mut closed = false;
    for n in 0..15 {
        let mut input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1260., 864.),
            )),
            time: Some(n as f64 / 30.),
            ..Default::default()
        };
        let key = match n {
            2 | 3 => Some(egui::Key::Comma),
            4..=11 => Some(egui::Key::ArrowDown),
            _ => None,
        };
        if let Some(key) = key {
            let mut modifiers = input.modifiers;
            modifiers.command = key == egui::Key::Comma;
            input.events.push(egui::Event::Key {
                key,
                physical_key: Some(key),
                pressed: n % 2 == 0,
                repeat: false,
                modifiers,
            });
        }
        api::request(
            &mut send,
            &Request::Window {
                protocol: api::PROTOCOL,
                input,
                closing: n == 14,
                multiple: false,
            },
        )?;
        let reply = api::receive_window(&mut recv)?;
        if reply.clipboard.is_some() {
            copied = reply.clipboard
        }
        closed = reply.close_allowed;
    }
    api::request(&mut send, &Request::Exit)?;
    assert!(child.wait()?.success());
    assert!(closed);
    assert!(copied.is_none());
    Ok(())
}

#[test]
fn offline_saved_chapters_preserve_peer_and_never_appear_as_local_profiles()
-> Result<(), Box<dyn std::error::Error>> {
    let home = tempfile::tempdir()?;
    let exe = env!("CARGO_BIN_EXE_ravenswatch-buddy");
    let card = serde_json::json!({"name":"Deck","saves":[{"key":"c".repeat(64),"when":"2026-12-24T11:10:14Z","recovery":false,"row":{"hero_name":"Pied Piper","chapter":2,"level":9}}]});
    for id in ["a".repeat(64), "b".repeat(64)] {
        let dir = home.path().join("paired").join(id).join("recordings");
        std::fs::create_dir_all(&dir)?;
        std::fs::write(dir.join("catalog.bin"), serde_json::to_vec(&card)?)?;
    }
    let single = format!("peer://{}", "a".repeat(64));
    for (source, count) in [("all://", 2), ("", 0), (single.as_str(), 1)] {
        let output = Command::new(exe)
            .env("RW_BUDDY_HOME", home.path())
            .args(["desktop", "--source", source, "--check"])
            .output()?;
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let text = String::from_utf8(output.stdout)?;
        assert_eq!(text.matches(" Saved Pied Piper ").count(), count);
        if count == 1 {
            assert!(text.contains(&format!("remote/{}/", "a".repeat(64))));
        }
    }
    Ok(())
}

#[test]
fn keyboard_picker_remembers_offline_peer_by_id() -> Result<(), Box<dyn std::error::Error>> {
    let home = tempfile::tempdir()?;
    let id = "a".repeat(64);
    let grants = home.path().join("recording-peers/follow");
    std::fs::create_dir_all(&grants)?;
    std::fs::write(grants.join(&id), [])?;
    let cache = home.path().join("paired").join(&id).join("recordings");
    std::fs::create_dir_all(&cache)?;
    std::fs::write(cache.join("run-20261224-131602-000000.jsonl"), b"")?;
    // Explicit import keeps the synthetic device off the network.
    let mut child = Command::new(env!("CARGO_BIN_EXE_ravenswatch-buddy"))
        .env("BUDDY_PERSONAL_GROUP","1")
        .env("RW_BUDDY_HOME", home.path())
        .args(["--buddy-plugin-ui", "--library"])
        .arg(home.path())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let mut send = child.stdin.take().unwrap();
    let mut recv = child.stdout.take().unwrap();
    let settings = home.path().join("config/settings.json");
    for n in 0..70 {
        let mut input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1280., 800.),
            )),
            time: Some(n as f64 / 30.),
            ..Default::default()
        };
        // With management in Buddy, one step up from All Devices reaches the last peer.
        if let Some(key) = match n {
            12 | 13 => Some(egui::Key::PageDown),
            14 | 15 => Some(egui::Key::ArrowUp),
            18 | 19 => Some(egui::Key::Enter),
            _ => None,
        } {
            input.events.push(egui::Event::Key {
                key,
                physical_key: Some(key),
                pressed: n % 2 == 0,
                repeat: false,
                modifiers: Default::default(),
            });
        }
        api::request(
            &mut send,
            &Request::Window {
                protocol: api::PROTOCOL,
                input,
                closing: false,
                multiple: false,
            },
        )?;
        api::receive_window(&mut recv)?;
        if n > 19 && settings.exists() {
            break;
        }
        thread::sleep(Duration::from_millis(25));
    }
    api::request(&mut send, &Request::Exit)?;
    assert!(child.wait()?.success());
    let saved: serde_json::Value = serde_json::from_slice(&std::fs::read(settings)?)?;
    assert_eq!(saved["desktop"]["source"], format!("peer://{id}"));
    Ok(())
}

#[test]
fn upgrade_preserves_pairing_without_restoring_forgotten_devices() -> anyhow::Result<()> {
    use buddy_net::{
        recordings::Library,
        replica::{Access, DeviceStore, Replica},
    };
    let home = tempfile::tempdir()?;
    let root = home.path();
    let legacy = root.join("recording-peers");
    let replica = |path| {
        Replica::new(
            path,
            Library {
                protocol: b"buddy/ravenswatch/recordings/1",
                originals: root.join("library/recordings"),
                cache: root.join("paired"),
                accept: |_| false,
                validate: |_| Ok(()),
                live: None,
            },
        )
    };
    let old = replica(legacy.clone());
    let id = old.id()?;
    let other = replica(root.join("other")).id()?;
    old.set(&other, Access::Pair)?;
    std::fs::write(legacy.join("pair").join(&other), b"W")?;
    let run = |args: &[&str]| -> anyhow::Result<String> {
        let out = Command::new(env!("CARGO_BIN_EXE_ravenswatch-buddy"))
            .env("RW_BUDDY_HOME", root)
            .arg("peers")
            .args(args)
            .output()?;
        anyhow::ensure!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        Ok(String::from_utf8(out.stdout)?.trim().to_owned())
    };
    assert_eq!(run(&["id"])?, id);
    let store = DeviceStore::at(root.join("buddy-devices"));
    assert!(store.trusted_devices()?.contains(&other));
    let upgraded = old.with_devices(store.clone())?;
    assert!(upgraded.settings_editors().contains(&other));
    run(&["forget", &other])?;
    assert_eq!(run(&["id"])?, id);
    assert!(store.trusted_devices()?.is_empty());
    assert!(!upgraded.settings_editors().contains(&other));
    Ok(())
}

#[test]
fn game_settings_leave_scale_and_previews_to_the_host() -> anyhow::Result<()> {
    settings_roundtrip(false)
}

#[test]
fn managed_settings_leave_game_and_network_menus_to_the_host() -> anyhow::Result<()> {
    settings_roundtrip(true)
}

fn settings_roundtrip(managed: bool) -> anyhow::Result<()> {
    use egui::Key;
    let home = tempfile::tempdir()?;
    let mut child = Command::new(env!("CARGO_BIN_EXE_ravenswatch-buddy"))
        .env("BUDDY_PERSONAL_GROUP","1")
        .env("RW_BUDDY_HOME", home.path())
        .args(["--buddy-plugin-ui", "--library"])
        .arg(home.path())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let mut send = child.stdin.take().unwrap();
    let mut recv = child.stdout.take().unwrap();
    let general = api::General {
        scale_step: 4,
        prerelease: false,
    };
    // Former settings tab shortcuts must never change host preferences.
    let keys = [
        Key::Comma,
        Key::PageUp,
        Key::ArrowRight,
        Key::ArrowLeft,
        Key::PageDown,
        Key::ArrowDown,
        Key::ArrowRight,
        Key::ArrowDown,
        Key::Enter,
    ];
    for (n, key) in keys.into_iter().enumerate() {
        for pressed in [true, false] {
            let mut input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1280., 800.),
                )),
                time: Some((2 * n + usize::from(!pressed)) as f64 / 30.),
                ..Default::default()
            };
            input.modifiers.command = key == Key::Comma;
            input.events.push(egui::Event::Key {
                key,
                physical_key: Some(key),
                pressed,
                repeat: false,
                modifiers: input.modifiers,
            });
            let (reply, change, network) = if managed {
                api::request(
                    &mut send,
                    &Request::NetworkWindow {
                        protocol: api::PROTOCOL,
                        input,
                        closing: false,
                        multiple: true,
                        general,
                        mode: api::NetworkMode::Disabled,
                    },
                )?;
                api::receive_network(&mut recv)?
            } else {
                api::request(
                    &mut send,
                    &Request::SettingsWindow {
                        protocol: api::PROTOCOL,
                        input,
                        closing: false,
                        multiple: true,
                        general,
                    },
                )?;
                let (reply, change) = api::receive_settings(&mut recv)?;
                (reply, change, false)
            };
            assert!(!network, "Networking chooser belongs to the Buddy footer");
            assert!(change.is_none(), "Settings changed host preferences on {key:?}");
            assert!(!reply.open_games, "Plugin Manager belongs to the footer");
        }
    }
    api::request(&mut send, &Request::Exit)?;
    assert!(child.wait()?.success());
    Ok(())
}

#[test]
fn packaged_contract_matches_the_running_plugin() -> anyhow::Result<()> {
    let metadata: serde_json::Value = serde_json::from_str(include_str!("../plugin.json"))?;
    let window: serde_json::Value = serde_json::from_str(include_str!("../buddy-window.json"))?;
    let output = Command::new(env!("CARGO_BIN_EXE_ravenswatch-buddy"))
        .arg("--buddy-plugin-info")
        .output()?;
    assert!(output.status.success());
    let info: serde_json::Value = serde_json::from_slice(&output.stdout)?;
    for key in ["id", "version", "api"] {
        assert_eq!(info[key], metadata[key], "{key}");
    }
    assert_eq!(metadata["protocol"], api::PROTOCOL);
    assert_eq!(window["shared_settings"], true);
    assert_eq!(window["chat_replay_v1"], true);
    assert_eq!(window["network_host_v1"], true);
    assert_eq!(window["bridge_v1"], true);
    for axis in 0..2 {
        let dimension = |key: &str| window[key][axis].as_f64().unwrap();
        assert!(dimension("minimum") <= dimension("fit"));
        assert!(dimension("fit") <= dimension("size"));
    }
    Ok(())
}

#[test]
fn open_shared_review_from_verified_cache_without_game_or_library_actions()
    -> Result<(), Box<dyn std::error::Error>>
{
    let home = tempfile::tempdir()?;
    let inbox = tempfile::tempdir()?;
    let path = inbox.path().join("selected.rwrun");
    let envelope = serde_json::json!({
        "version":1,"format":"ravenswatch-run-v1","run":{
            "id":"shared-run","parts":[],"archived":true,
            "when":"2026-12-29T12:00:00+00:00","result":"Victory",
            "frames":[{"ms":0,"gap":false,"offers":"","advice":"","party":[{"hero_name":"Scarlet","level":1,"hp":100}]},
                      {"ms":1000,"gap":false,"offers":"","advice":"","party":[{"hero_name":"Scarlet","level":2,"hp":80,"saved_talents":[{"name":"Cleave","tier":1}]}]}],
            "marks":[],"save":null,"offset":0,"timing":"Recorded","wall_ms":1000
        }
    });
    std::fs::write(&path, zstd::encode_all(serde_json::to_vec(&envelope)?.as_slice(), 1)?)?;
    let binary = env!("CARGO_BIN_EXE_ravenswatch-buddy");
    // Direct/native invocation rejects non-cache paths before opening a window.
    let denied = Command::new(binary).env("RW_BUDDY_HOME", home.path())
        .env("BUDDY_SHARE_INBOX", home.path())
        .arg("--buddy-open-share").arg(&path).output()?;
    assert!(!denied.status.success());
    let mut child = Command::new(binary).env("RW_BUDDY_HOME", home.path())
        .env("BUDDY_SHARE_INBOX", inbox.path())
        .env("BUDDY_REPLAY_PLAN", home.path().join("plan"))
        .args(["--buddy-plugin-ui","--buddy-open-share"]).arg(&path)
        .args(["--buddy-share-at","500"])
        .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::inherit()).spawn()?;
    let mut send = child.stdin.take().unwrap();
    let mut recv = child.stdout.take().unwrap();
    for n in 0..4 {
        api::request(&mut send, &Request::NetworkWindow {
            protocol:api::PROTOCOL,
            input:egui::RawInput{screen_rect:Some(egui::Rect::from_min_size(egui::Pos2::ZERO,egui::vec2(1100.,760.))),time:Some(n as f64/30.),..Default::default()},
            closing:false,multiple:true,general:Default::default(),mode:api::NetworkMode::Disabled,
        })?;
        let (reply, change, network) = api::receive_network(&mut recv)?;
        assert!(!reply.open_games && !network && change.is_none() && reply.clipboard.is_none());
        assert!(!reply.frame.meshes.is_empty());
    }
    api::request(&mut send,&Request::Exit)?;
    assert!(child.wait()?.success());
    let plan = api::build::Build::read(&home.path().join("plan"), "ravenswatch")?;
    assert_eq!(plan.build["talents"], serde_json::json!(["Cleave"]));
    // The recipient did not create favorites, restore, or import to their library.
    assert!(!home.path().join("library").exists());
    Ok(())
}

#[cfg(target_os = "macos")]
#[test]
#[ignore = "requires a connected macOS extended gamepad"]
fn hosted_gamepad_polling_follows_window_focus() -> anyhow::Result<()> {
    let home = tempfile::tempdir()?;
    let mut child = Command::new(env!("CARGO_BIN_EXE_ravenswatch-buddy"))
        .env("RW_BUDDY_HOME", home.path())
        .args(["--buddy-plugin-ui", "--library"])
        .arg(home.path())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let mut send = child.stdin.take().unwrap();
    let mut recv = child.stdout.take().unwrap();
    let mut delays = Vec::new();
    for focused in [true, false, true] {
        let mut frames = Vec::new();
        for n in 0..30 {
            api::request(
                &mut send,
                &Request::Window {
                    protocol: api::PROTOCOL,
                    input: egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(1280., 800.),
                        )),
                        focused,
                        ..Default::default()
                    },
                    closing: false,
                    multiple: false,
                },
            )?;
            let frame = api::receive_window(&mut recv)?;
            if n >= 20 {
                frames.push(frame.next_ms);
            }
            thread::sleep(Duration::from_millis(32));
        }
        frames.sort_unstable();
        delays.push(frames[5]);
    }
    api::request(&mut send, &Request::Exit)?;
    assert!(child.wait()?.success());
    // Once idle, only a connected pad requests the fast 33 ms cadence.
    assert!(
        delays[0] <= 33 && delays[1] > 33 && delays[2] <= 33,
        "Expected controller polling to pause and resume, got {delays:?} ms"
    );
    Ok(())
}

#[test]
fn finished_run_keyboard_stages_only_the_chosen_attachment() -> anyhow::Result<()> {
    use egui::Key;
    let library = tempfile::tempdir()?;
    let staging = tempfile::tempdir()?;
    let recordings = library.path().join("recordings");
    std::fs::create_dir(&recordings)?;
    let row = serde_json::json!({"hero_name":"Scarlet","chapter":0,"hp":50,"level":2,
        "saved_talents":[{"name":"Adrenaline","tier":1}]});
    let mut body = Vec::new();
    for (ms, data) in [(0, row.clone()), (1000, row), (2000, serde_json::json!({"buddy_status":"defeat"}))] {
        serde_json::to_writer(&mut body, &serde_json::json!({
            "version":1,"elapsed_ms":ms,"snapshot":{"status":"fresh","data":data}
        }))?;
        body.push(b'\n');
    }
    std::fs::write(recordings.join("run-20261224-184808-905610.jsonl.zst"), zstd::encode_all(body.as_slice(), 1)?)?;
    let mut child = Command::new(env!("CARGO_BIN_EXE_ravenswatch-buddy"))
        .env("RW_BUDDY_HOME", library.path())
        .env("BUDDY_SHARE_DIR", staging.path())
        .args(["--buddy-plugin-ui", "--library"]).arg(library.path())
        .stdin(Stdio::piped()).stdout(Stdio::piped()).spawn()?;
    let mut send = child.stdin.take().unwrap();
    let mut recv = child.stdout.take().unwrap();
    let result = (|| -> anyhow::Result<()> {
        for i in 0..110 {
            let key = match i {
                30 | 40 | 70 => Some(Key::Y),
                32 | 42 | 46 | 72 => Some(Key::ArrowDown),
                34 | 44 | 48 | 74 | 76 => Some(Key::Enter),
                36 | 38 => Some(Key::Escape),
                _ => None,
            };
            let mut input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.,760.))),
                focused:true,time:Some(i as f64/30.),..Default::default()
            };
            if let Some(key) = key {
                for pressed in [true,false] {
                    input.events.push(egui::Event::Key{key,physical_key:None,pressed,repeat:false,modifiers:Default::default()});
                }
            }
            api::request(&mut send,&Request::Render{protocol:api::PROTOCOL,input})?;
            api::receive(&mut recv)?;
            thread::sleep(Duration::from_millis(12));
            if [39,69,109].contains(&i) {
                let mut formats = vec![];
                let mut source = None;
                let mut replay = None;
                for f in staging.path().read_dir()? {
                    let p=f?.path();
                    if p.to_string_lossy().ends_with(".offer.json") {
                        let bytes = std::fs::read(p)?;
                        let draft:api::share::Draft=serde_json::from_slice(&bytes)?;
                        if draft.format == api::build::FORMAT {
                            let offer: serde_json::Value = serde_json::from_slice(&bytes)?;
                            source = offer["source_blake3"].as_str().map(str::to_owned);
                            assert!(draft.stats.iter().any(|(k,_)| k=="@group:items"));
                        } else {
                            replay = Some(blake3::hash(&std::fs::read(&draft.path)?).to_hex().to_string());
                        }
                        formats.push(draft.format);
                    }
                }
                if i == 109 {
                    assert!(source.is_some());
                    assert_eq!(source, replay);
                }
                formats.sort();
                let expected: &[&str] = match i {
                    39 => &[],
                    69 => &["buddybuild-v1"],
                    _ => &["buddybuild-v1","ravenswatch-run-v1"],
                };
                anyhow::ensure!(formats==expected,"Frame {i}: {formats:?}");
            }
        }
        Ok(())
    })();
    api::request(&mut send,&Request::Exit)?;
    child.wait()?;
    result
}

#[test]
fn build_editor_saves_targets_only_a_gaming_device_and_cancels_delete_on_handheld() -> anyhow::Result<()> {
    use egui::Key::*;
    let home = tempfile::tempdir()?;
    let mut child = Command::new(env!("CARGO_BIN_EXE_ravenswatch-buddy"))
        .env("RW_BUDDY_HOME", home.path())
        .env("BUDDY_DATA_DIR", home.path())
        .env("RW_BUDDY_GAME_DIR", home.path().join("no-install"))
        .arg("--buddy-plugin-ui")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let mut send = child.stdin.take().unwrap();
    let mut recv = child.stdout.take().unwrap();
    let mut frame = 0;
    for key in [
        Tab, Enter, Enter,
        // Append to the generated name. Cancel a second rename without losing the first.
        ArrowRight, Enter, Space, I, I, Enter, Enter, I, Escape, ArrowLeft,
        ArrowDown, Enter, Enter, F,
        ArrowDown, Enter, Enter, Enter, R, Escape,
        ArrowUp, ArrowUp, Enter,
        Y, ArrowDown, Enter, Enter,
    ].into_iter().chain(cfg!(target_os = "macos").then_some(Escape))
        .chain([Y, ArrowUp, Enter, Enter, Escape])
    {
        for pressed in [true, false] {
            let mut input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1280., 800.),
                )),
                time: Some(frame as f64 / 30.),
                ..Default::default()
            };
            frame += 1;
            input.events.push(egui::Event::Key {
                key,
                physical_key: Some(key),
                pressed,
                repeat: false,
                modifiers: Default::default(),
            });
            if pressed && matches!(key, Space | I) {
                let suffix = if key == Space { " " } else { "i" };
                input.events.push(egui::Event::Text(suffix.into()));
            }
            api::request(
                &mut send,
                &Request::Window {
                    protocol: api::PROTOCOL,
                    input,
                    closing: false,
                    multiple: false,
                },
            )?;
            api::receive_window(&mut recv)?;
        }
    }
    api::request(&mut send, &Request::Exit)?;
    assert!(child.wait()?.success());
    let saved: serde_json::Value =
        serde_json::from_slice(&std::fs::read(home.path().join("config/builds-v1.json"))?)?;
    let hero = saved[0]["goals"]["hero"].as_str().unwrap();
    assert_eq!(saved[0]["name"], format!("{hero} 1 ii"));
    // The Mac opens All Devices. It must never silently set a local target.
    assert_eq!(saved[0]["active"], !cfg!(target_os = "macos"));
    assert_eq!(saved[0]["goals"]["items"][0]["count"], 1);
    let starter = saved[0]["goals"]["talents"][0].as_str().unwrap();
    assert_eq!(saved[0]["slots"][starter], 1);
    assert_eq!(saved[0]["tiers"][starter], "Rare");
    assert_eq!(saved[0]["goals"]["talents"].as_array().unwrap().len(), 1);
    Ok(())
}
