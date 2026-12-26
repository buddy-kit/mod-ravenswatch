//! Read-only chapter cards. Profile bytes, paths and credentials stay local.
use crate::{coach::Row, vault};
use anyhow::{Result, ensure};
use buddy_net::device_identity::{default_name, normalize};
use serde::{Deserialize, Serialize};
use std::{fs, path::Path};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Catalog {
    pub name: String,
    pub saves: Vec<Card>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Card {
    pub key: String,
    pub when: chrono::DateTime<chrono::Utc>,
    pub recovery: bool,
    pub row: Row,
}

const FIELDS: &[&str] = &[
    "hero_name",
    "chapter",
    "level",
    "shards",
    "checkpoint_play_ms",
    "item_stacks",
    "inventory_status",
    "saved_damage",
    "saved_talents",
    "held_talents",
    "talent_tiers",
    "rank",
    "difficulty",
    "modifiers",
    "feathers",
    "stars",
    "armor",
    "health",
    "max_health",
    "damage",
    "crit_chance",
    "crit_damage",
];

pub(crate) fn local(root: &Path) -> String {
    if let Ok(store) = super::devices(root) {
        if let Ok(old) = fs::read_to_string(root.join("device-name.txt"))
            && let Ok(name) = normalize(&old)
        {
            let _ = store.adopt_name(&name);
        }
        return store.name();
    }
    fs::read_to_string(root.join("device-name.txt"))
        .ok()
        .and_then(|v| normalize(&v).ok())
        .unwrap_or_else(default_name)
}

pub(super) fn export(originals: &Path) -> Result<Vec<u8>> {
    let library = originals
        .parent()
        .ok_or_else(|| anyhow::anyhow!("No library"))?;
    let root = library
        .parent()
        .ok_or_else(|| anyhow::anyhow!("No data folder"))?;
    let mut catalog = Catalog {
        name: local(root),
        saves: vec![],
    };
    let folder = library.join("checkpoints");
    ensure!(
        !library.is_symlink() && !folder.is_symlink(),
        "Linked library"
    );
    if folder.is_dir() {
        for d in fs::read_dir(folder)? {
            let d = d?;
            if !d.file_type()?.is_dir()
                || d.file_name().to_string_lossy().starts_with(['.', '-'])
                || d.path().join("summary.json").is_symlink()
            {
                continue;
            }
            for p in fs::read_dir(d.path())? {
                let p = p?;
                if !p.file_type()?.is_file()
                    || !vault::profile_filename(&p.file_name().to_string_lossy())
                {
                    continue;
                }
                let Ok(Some(mut row)) = vault::describe(&p.path()) else {
                    continue;
                };
                row.retain(|k, _| FIELDS.contains(&k.as_str()));
                let id = d.file_name();
                let key = blake3::hash(
                    format!(
                        "{}/{}",
                        id.to_string_lossy(),
                        p.file_name().to_string_lossy()
                    )
                    .as_bytes(),
                )
                .to_hex()
                .to_string();
                catalog.saves.push(Card {
                    key,
                    when: p.metadata()?.modified()?.into(),
                    recovery: id.to_string_lossy().starts_with("undo-"),
                    row,
                });
            }
        }
    }
    catalog.saves.sort_by(|a, b| a.key.cmp(&b.key));
    Ok(serde_json::to_vec(&catalog)?)
}
pub(super) fn validate(data: &[u8]) -> Result<()> {
    ensure!(data.len() <= 2 << 20, "Oversized catalog");
    let catalog: Catalog = serde_json::from_slice(data)?;
    normalize(&catalog.name)?;
    for item in catalog.saves {
        ensure!(
            item.key.len() == 64
                && item.key.bytes().all(|c| c.is_ascii_hexdigit())
                && item.row.keys().all(|k| FIELDS.contains(&k.as_str())),
            "Invalid save summary"
        );
    }
    Ok(())
}

pub(crate) fn read(file: &Path) -> Result<Catalog> {
    let meta = file.symlink_metadata()?;
    ensure!(
        meta.is_file() && meta.len() <= 2 << 20,
        "Invalid catalog file"
    );
    let bytes = fs::read(file)?;
    validate(&bytes)?;
    Ok(serde_json::from_slice(&bytes)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_valid_chapter_cards_are_accepted() {
        let mut data = serde_json::json!({"name":"Deck","saves":[{"key":"d".repeat(64),"when":"2026-12-20T11:00:00Z","recovery":false,"row":{"hero_name":"Scarlet","chapter":1}}]});
        let valid = |data: &serde_json::Value| validate(&serde_json::to_vec(data).unwrap()).is_ok();
        assert!(valid(&data));
        data["saves"][0]["row"]["profile"] = true.into();
        assert!(!valid(&data));
        data["saves"][0]["row"] = serde_json::json!({});
        data["name"] = "Bad\nname".into();
        assert!(!valid(&data));
    }
    #[test]
    fn use_short_hostnames_unless_the_owner_set_a_name() {
        let dir = crate::library::tests::Temp::new();
        assert!(!local(&dir.0).contains('.'));
        fs::write(dir.0.join("device-name.txt"), "Living Room.2").unwrap();
        let data = export(&dir.0.join("library/recordings")).unwrap();
        assert_eq!(serde_json::from_slice::<Catalog>(&data).unwrap().name, "Living Room.2");
    }

    #[test]
    fn share_only_local_checkpoints_and_keep_peer_names_out_of_profiles() {
        let dir = crate::library::tests::Temp::new();
        let root = &dir.0;
        fs::create_dir_all(root.join("paired/another/checkpoints")).unwrap();
        fs::write(root.join("device-name.txt"), "Gaming room").unwrap();
        let bytes = export(&root.join("library/recordings")).unwrap();
        let parsed: Catalog = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(parsed.name, "Gaming room");
        assert!(parsed.saves.is_empty());
    }
}
