use super::*;
use std::sync::mpsc;

#[test]
fn menu_preserves_playhead_and_confirms_only_the_clicked_record() {
    let tmp = crate::library::tests::Temp::new();
    let dir = tmp.recordings();
    let rows = [0, 1000, 2000]
        .map(|ms| {
            serde_json::json!({
                "version":1,"elapsed_ms":ms,
                "snapshot":{"status":"fresh","data":{"hero_name":"Beowulf","level":2,"chapter":0,
                    "play_ms":ms,"held_talents":"Furnace","talent_tiers":"Furnace=1"}}
            })
            .to_string()
        })
        .join("\n");
    for id in ["120000", "130000"] {
        std::fs::write(
            dir.join(format!("run-20260101-{id}-000000.jsonl.zst")),
            zstd::encode_all(rows.as_bytes(), 1).unwrap(),
        )
        .unwrap();
    }
    let source = Source {
        root: tmp.0.clone(),
        local: true,
        all_devices: false,
        peer: None,
    };
    let (tx, rx) = mpsc::channel();
    let mut app = App::with_channels(
        false,
        source,
        None,
        Default::default(),
        Default::default(),
        tx,
        mpsc::channel().1,
    );
    app.records = review::Index::new(false).scan(&tmp.0).unwrap();
    assert_eq!(app.records.len(), 2);
    let ctx = Context::default();
    let mut fonts = FontDefinitions::default();
    add_fonts(&mut fonts);
    ctx.set_fonts(fonts);
    let frame = |app: &mut App, events: Vec<Event>, input: Input| {
        let _ = ctx.run(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280., 800.))),
                events,
                ..Default::default()
            },
            |ctx| {
                let open = app.actions.is_some();
                let idle = Input::default();
                app.list(ctx, if open { &idle } else { &input });
                if app.actions.is_some() {
                    app.action_menu(ctx, &input, open);
                }
            },
        );
    };
    let pad = |app: &mut App, input: Input| frame(app, vec![], input);
    let accept = || Input {
        accept: true,
        ..Default::default()
    };
    pad(&mut app, Input::default());
    app.follow = false;
    app.cursor = 0;
    app.challenge_focus = Some(Instant::now() + std::time::Duration::from_secs(2));
    pad(
        &mut app,
        Input {
            menu: true,
            ..Default::default()
        },
    );
    let menu = app.actions.as_ref().unwrap();
    assert!(menu.rows.iter().any(|(c, _)| *c == Extract(0, false)));
    let pos = menu.anchor.center() + vec2(0., 80.);
    pad(
        &mut app,
        Input {
            back: true,
            ..Default::default()
        },
    );
    assert_eq!(app.cursor, 0);
    assert!(app.challenge_focus.is_some());
    assert!(app.actions.is_none());
    pad(&mut app, Input::default());
    for pressed in [true, false] {
        frame(
            &mut app,
            vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    button: PointerButton::Secondary,
                    pressed,
                    modifiers: Default::default(),
                },
            ],
            Input::default(),
        );
    }
    assert!(app.matches(&app.records[1]));
    pad(
        &mut app,
        Input {
            row: -1,
            ..Default::default()
        },
    );
    pad(&mut app, accept());
    assert_eq!(app.actions.as_ref().unwrap().sub, Some(Delete));
    pad(&mut app, accept());
    assert!(rx.try_recv().is_err());
    pad(&mut app, accept());
    pad(
        &mut app,
        Input {
            row: 1,
            ..Default::default()
        },
    );
    pad(&mut app, accept());
    assert!(matches!(rx.try_recv(),Ok(Request::Delete(run)) if run.id==app.records[1].id));
    let mut save = (*app.records[0]).clone();
    save.save = Some("summary".into());
    app.src.local = false;
    app.open_record_menu(&Arc::new(save), Rect::ZERO);
    let rows = &app.actions.as_ref().unwrap().rows;
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].0, Favorite);

    let peer = "a".repeat(64);
    app.src.all_devices = true;
    app.src.peer = Some(peer.clone());
    for backup in [false, true] {
        let mut row = (*app.records[0]).clone();
        let file = if backup {
            row.save = Some("summary".into());
            row.archived = false;
            "catalog.bin"
        } else {
            "run-20260101-120000-000000.jsonl.zst"
        };
        row.file = tmp
            .0
            .join("paired")
            .join(&peer)
            .join("recordings")
            .join(file);
        row.id = format!("remote/{peer}/recordings/{}", row.id);
        row.parts = vec![row.id.clone()];
        app.open_record_menu(&Arc::new(row), Rect::ZERO);
        let rows = &app.actions.as_ref().unwrap().rows;
        assert_eq!(rows.last().unwrap().0, Delete);
        assert!(rows.iter().all(|(c, _)| *c != Restore));
    }
}
