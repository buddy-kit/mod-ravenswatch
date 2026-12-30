//! Only catalog entries from the selected hero leave the library.
use super::share::{selected_review, sized_icon};
use super::*;
use crate::desktop::review::{self, Run};
use crate::items;
use buddy_plugin_api::{
    build::{Build, FORMAT},
    share::{self, Cell, Draft},
};
use serde_json::json;
use std::io::Write;

pub(in crate::desktop) fn plan(row: &crate::coach::Row) -> Result<(Build, Vec<Cell>)> {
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
        for name in list.iter().take(7) {
            cells.push(Cell {
                label: label.into(),
                value: name.clone(),
                tooltip: format!("{label} · {name}"),
                icon_png: None,
            });
        }
    }
    // Keep room for both kinds of goal without changing the saved order.
    let items = cells.split_off(talents.len().min(7));
    cells.truncate(7 - items.len().min(3));
    cells.extend(items.into_iter().take(7 - cells.len()));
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
        .map(|(_, cells)| cells.into_iter().take(2).map(|c| c.value).collect())
        .unwrap_or_default()
}

pub(super) fn view(source_blake3: Option<String>) -> share::CardView<'static> {
    share::CardView {
        groups: &[("talents", "Talents"), ("items", "Magical objects")],
        scope: Some("hero"),
        source_blake3,
        ..Default::default()
    }
}

pub(in crate::desktop) fn share_build(source: Source, run: Arc<Run>) -> Result<()> {
    let run = selected_review(source, run)?;
    let (plan, cells) = plan(run.last())?;
    offer(plan, cells, super::share::review_digest(run).ok())
}

pub(in crate::desktop) fn share_saved(p: &crate::plans::Plan) -> Result<()> {
    let g = &p.goals;
    let mut cells = Vec::new();
    for (label, values) in [
        ("Talent", g.talents.clone()),
        (
            "Item",
            g.items
                .iter()
                .map(|o| items::name(&o.id).to_string())
                .collect(),
        ),
    ] {
        let limit = if label == "Talent" {
            7 - g.items.len().min(3)
        } else {
            7 - cells.len()
        };
        for value in values.into_iter().take(limit) {
            cells.push(Cell {
                label: label.into(),
                tooltip: format!("{label} · {value}"),
                value,
                icon_png: None,
            });
        }
    }
    offer(p.export()?, cells, None)
}

fn offer(plan: Build, mut cells: Vec<Cell>, source_blake3: Option<String>) -> Result<()> {
    let mut icons = super::share::share_icons();
    for cell in &mut cells {
        cell.icon_png = sized_icon(
            &mut icons,
            plan.build["hero"].as_str().unwrap_or_default(),
            &cell.value,
            5120 / 7,
        );
    }
    for (cell, item) in cells
        .iter_mut()
        .filter(|c| c.label == "Item")
        .zip(plan.build["items"].as_array().unwrap())
    {
        if let Some(count) = item["count"].as_u64().filter(|&n| n > 1) {
            cell.value.push_str(&format!(" ×{count}"));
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
        view(source_blake3).offer(Draft {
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

// Local lookup for the complete plan, including goals outside the seven chat slots.
pub(in crate::desktop) fn cache_art(root: &std::path::Path) -> Result<()> {
    let dir = root.join("build-art");
    let path = dir.join("ravenswatch.json");
    let mut icons = super::share::share_icons();
    let local = dir.join("ravenswatch");
    std::fs::create_dir_all(&local)?;
    let mut art = std::collections::BTreeMap::new();
    let mut add = |id: String, hero: &str, name: &str| {
        use sha2::{Digest, Sha256};
        let path = local.join(format!("{:x}.png", Sha256::digest(id.as_bytes())));
        if !path.is_file()
            && let Some((source, _)) = icons.get(hero, name)
        {
            let mut bytes = std::io::Cursor::new(Vec::new());
            let image = image::DynamicImage::ImageRgba8(source.clone()).thumbnail(96, 96);
            if image.write_to(&mut bytes, image::ImageFormat::Png).is_ok()
                && let Err(e) = crate::library::atomic(&path, bytes.get_ref())
            {
                eprintln!("Could not cache local build icon: {e}");
            }
        }
        let png = sized_icon(&mut icons, hero, name, 1024)
            .map(|bytes| bytes.iter().map(|b| format!("{b:02x}")).collect::<String>())
            .unwrap_or_default();
        art.insert(id, (name.to_owned(), png));
    };
    for key in crate::hud::icons::catalog().keys() {
        if let Some((hero, name)) = key.split_once('/')
            && crate::heroes::known(hero)
            && !name.starts_with('@')
        {
            add(key.clone(), hero, name);
        }
    }
    for item in crate::inventory::CATALOG
        .values()
        .filter(|v| v.rarity != "Powerups")
    {
        add(item.id.clone(), "", items::name(&item.id));
    }
    let bytes = serde_json::to_vec(&art)?;
    if std::fs::read(&path).ok().as_ref() != Some(&bytes) {
        std::fs::create_dir_all(dir)?;
        crate::library::atomic(&path, &bytes)?;
    }
    Ok(())
}

#[test]
fn preview_fills_seven_slots_and_keeps_both_groups() {
    let mut row = crate::coach::Row::new();
    row.insert("hero_name".into(), json!("Beowulf"));
    let goals: Vec<_> = crate::hud::icons::catalog()
        .keys()
        .filter_map(|s| s.strip_prefix("Beowulf/"))
        .filter(|s| !s.starts_with('@'))
        .take(8)
        .map(|s| json!({"name":s,"tier":1}))
        .collect();
    row.insert("saved_talents".into(), json!(goals));
    row.insert(
        "item_stacks".into(),
        json!({"Copy_Card":2,"Damage_Per_Vitality":1,"Reduce_Dash_CD":1}),
    );
    let (b, cells) = plan(&row).unwrap();
    assert_eq!(cells.len(), 7);
    assert_eq!(cells.iter().filter(|c| c.label == "Item").count(), 3);
    assert_eq!(b.build["talents"].as_array().unwrap().len(), 8);
    assert_eq!(preview(&row).len(), 2);
}
