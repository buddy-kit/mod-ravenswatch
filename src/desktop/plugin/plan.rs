//! Only catalog entries from the selected hero leave the library.
use super::share::{preview_icon, selected_review};
use super::*;
use crate::desktop::review::{self, Run};
use crate::items;
use buddy_plugin_api::{
    build::{Build, FORMAT},
    share::{self, Cell, Draft},
};
use serde_json::json;
use std::io::Write;

fn plan(row: &crate::coach::Row) -> Result<(Build, Vec<Cell>)> {
    let hero = review::hero(row);
    if !crate::heroes::known(hero) {
        return Err("Unknown hero".into());
    }
    let catalog = crate::hud::icons::catalog();
    let mut talents = vec![];
    for (name, _) in review::talents(row) {
        if catalog.contains_key(&format!("{hero}/{name}")) && !talents.contains(&name) {
            talents.push(name);
        }
    }
    let mut objects = vec![];
    let mut names = vec![];
    for (id, count) in review::stacks(row) {
        if count > 0 && items::catalog_item(&id).is_some_and(|it| it.rarity != "Powerups") {
            names.push(items::name(&id).to_owned());
            objects.push(json!({"id":id,"count":count}));
        }
    }
    if talents.is_empty() && objects.is_empty() {
        return Err("No known talents or items in this run".into());
    }
    let mut cells = vec![];
    for (label, list) in [("Talent", &talents), ("Item", &names)] {
        for name in list.iter().take(2) {
            cells.push(Cell {
                label: label.into(),
                value: name.clone(),
                tooltip: format!("{label} · {name}"),
                icon_png: None,
            });
        }
    }
    if talents.len() > 1 && !objects.is_empty() {
        cells.swap(1, 2)
    }
    cells.truncate(2);
    let name = format!("{hero} · {}", cells[0].value);
    Ok((
        Build {
            format: "buddy.build".into(),
            version: 1,
            plugin: "ravenswatch".into(),
            build_version: 1,
            name,
            build: json!({"hero":hero,"talents":talents,"items":objects}),
        },
        cells,
    ))
}

pub(in crate::desktop) fn preview(row: &crate::coach::Row) -> Vec<String> {
    plan(row)
        .map(|(_, cells)| cells.into_iter().map(|c| c.value).collect())
        .unwrap_or_default()
}

pub(in crate::desktop) fn share_build(source: Source, run: Arc<Run>) -> Result<()> {
    let run = selected_review(source, run)?;
    let (plan, mut cells) = plan(run.last())?;
    if let Ok(paths) = crate::paths::current() {
        let mut icons = crate::hud::icons::Icons::combined(
            std::iter::empty::<std::path::PathBuf>(),
            &paths.artwork(),
        );
        for cell in &mut cells {
            cell.icon_png = preview_icon(&mut icons, review::hero(run.last()), &cell.value);
        }
    }
    let bytes = serde_json::to_vec_pretty(&plan)?;
    Build::parse(&bytes, "ravenswatch")?;
    let path = share::new_export("buddybuild")?;
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)?;
    let result = (|| -> Result<()> {
        file.write_all(&bytes)?;
        file.sync_all()?;
        drop(file);
        let stats = ["talents", "items"]
            .map(|k| {
                (
                    k.into(),
                    plan.build[k].as_array().unwrap().len().to_string(),
                )
            })
            .to_vec();
        share::offer(Draft {
            title: plan.name,
            stats,
            cells,
            series: vec![],
            accent: Some([247, 187, 97]),
            format: FORMAT.into(),
            path: path.clone(),
        })?;
        Ok(())
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(path);
    }
    result
}

#[test]
fn build_only_contains_known_goals() {
    let mut row = crate::coach::Row::new();
    row.insert("hero_name".into(), json!("Beowulf"));
    row.insert("device_id".into(), json!("private-device"));
    row.insert("item_stacks".into(), json!({"private-item":2}));
    assert!(plan(&row).is_err());
    let talent = crate::hud::icons::catalog()
        .keys()
        .find_map(|k| {
            k.strip_prefix("Beowulf/")
                .filter(|s| !s.starts_with('@'))
                .map(str::to_owned)
        })
        .unwrap();
    row.insert(
        "saved_talents".into(),
        json!([{"name":talent,"tier":1},{"name":"private-choice","tier":2}]),
    );
    let (b, cells) = plan(&row).unwrap();
    assert_eq!(cells.len(), 1);
    let text = serde_json::to_string(&b).unwrap();
    assert!(!text.contains("private"));
    assert_eq!(
        Build::parse(text.as_bytes(), "ravenswatch").unwrap().build["talents"][0],
        talent
    );
}
