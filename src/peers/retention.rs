//! Map desktop IDs to the owner's immutable archive names.
use super::*;
use crate::{
    bridge::preferences::Preferences,
    library::{Favorites, continuity},
};
use buddy_net::replica::Retention;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs, io,
};

pub(super) const POLICY: Retention = Retention {
    legacy_stars: legacy,
    groups,
    limit: || {
        let config = &crate::paths::current().map_err(|e| anyhow!("{e}"))?.config;
        Ok(Preferences::read(config)
            .map_err(|e| anyhow!("{e}"))?
            .keep_runs as usize)
    },
};

fn groups(lib: &Library) -> Result<Vec<Vec<String>>> {
    let mut files = vec![];
    if !lib.originals.try_exists()? {
        return Ok(vec![]);
    }
    for entry in fs::read_dir(&lib.originals)? {
        let entry = entry?;
        if entry.file_type()?.is_file()
            && entry.file_name().to_str().is_some_and(plugin::archive_name)
            && continuity::id(&entry.path()).is_some()
        {
            files.push(entry.path());
        }
    }
    files.sort();
    Ok(continuity::groups(files)
        .map_err(|e| anyhow!("{e}"))?
        .into_iter()
        .map(|group| {
            group
                .into_iter()
                .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
                .collect()
        })
        .collect())
}

fn key(id: &str, all: bool) -> Option<(Option<&str>, String)> {
    let (owner, id) = if !all {
        (None, id)
    } else if let Some(id) = id.strip_prefix("recordings/") {
        (None, id)
    } else {
        let (owner, rest) = id.strip_prefix("remote/")?.split_once('/')?;
        if buddy_net::canonical_id(owner).ok()? != owner {
            return None;
        }
        (Some(owner), rest.strip_prefix("recordings/")?)
    };
    let file = format!("{id}.jsonl.zst");
    plugin::archive_name(&file).then_some((owner, file))
}

fn legacy(lib: &Library, owner: Option<&str>) -> Result<BTreeSet<String>> {
    let library = lib
        .originals
        .parent()
        .ok_or_else(|| anyhow!("Missing library"))?;
    let data = library
        .parent()
        .ok_or_else(|| anyhow!("Missing data root"))?;
    let mut stars = BTreeSet::new();
    for (dir, all) in [
        (library.to_path_buf(), false),
        (data.join("all-devices"), true),
    ] {
        if owner.is_some() && !all {
            continue;
        }
        for id in Favorites::read(&dir).map_err(|e| anyhow!("{e}"))?.favorites {
            if let Some((source, file)) = key(&id, all)
                && source == owner
            {
                stars.insert(file);
            }
        }
    }
    Ok(stars)
}

pub(crate) fn read(data: &Path, all: bool, favorites: &mut Favorites) -> Result<()> {
    let lib = library(data);
    let mut owners = BTreeSet::from([None]);
    if all && !lib.cache.is_symlink() {
        match fs::read_dir(&lib.cache) {
            Ok(entries) => {
                for entry in entries {
                    let entry = entry?;
                    if entry.file_type()?.is_dir()
                        && let Some(id) = entry.file_name().to_str()
                        && buddy_net::canonical_id(id).is_ok_and(|s| s == id)
                    {
                        owners.insert(Some(id.to_owned()));
                    }
                }
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => return Err(e.into()),
        }
    }
    // Preserve local save, import and old SSH favorites.
    favorites.favorites.retain(|id| key(id, all).is_none());
    for owner in owners {
        let prefix = match &owner {
            Some(id) => format!("remote/{id}/recordings/"),
            None if all => "recordings/".into(),
            None => String::new(),
        };
        for file in POLICY.stars(&lib, owner.as_deref())? {
            favorites
                .favorites
                .insert(format!("{prefix}{}", file.trim_end_matches(".jsonl.zst")));
        }
    }
    Ok(())
}

pub(crate) fn edit(data: &Path, all: bool, parts: &[String], star: bool) -> Result<bool> {
    let mut by_owner = BTreeMap::<_, Vec<String>>::new();
    for part in parts {
        if let Some((owner, name)) = key(part, all) {
            by_owner.entry(owner).or_default().push(name);
        }
    }
    for (owner, names) in &by_owner {
        POLICY.set_star(&library(data), *owner, names, star)?;
    }
    Ok(!by_owner.is_empty())
}

#[test]
fn legacy_stars_merge_once_and_remain_scoped_by_owner() -> Result<()> {
    let dir = crate::library::tests::Temp::new();
    let data = &dir.0;
    let id = "run-20261217-120000-000000";
    let next = "run-20261217-120001-000001";
    let owner = buddy_net::replica::DeviceStore::at(data.join("owner")).id()?;
    fs::create_dir_all(data.join("paired").join(&owner))?;
    let remote = format!("remote/{owner}/recordings/{id}");
    let local = format!("recordings/{id}");
    let all = data.join("all-devices");
    let save = "checkpoints/save-1/save-1";
    let persist = |dir: &Path, ids: &[&str]| -> Result<()> {
        Favorites {
            favorites: ids.iter().map(|s| s.to_string()).collect(),
        }
        .write(dir)
        .map_err(|e| anyhow!("{e}"))
    };
    persist(&data.join("library"), &[id])?;
    persist(&all, &[&remote, &format!("recordings/{next}"), save])?;
    let mut stars = Favorites::read(&all).unwrap();
    read(data, true, &mut stars)?;
    assert_eq!(stars.favorites.len(), 4);
    assert!(edit(data, true, &[remote.clone()], false)?);
    let mut stars = Favorites::read(&all).unwrap();
    read(data, true, &mut stars)?;
    assert!(!stars.favorites.contains(&remote));
    assert!(stars.favorites.contains(&local) && stars.favorites.contains(save));
    assert!(edit(
        data,
        true,
        &[local, format!("recordings/{next}")],
        false
    )?);
    let mut stars = Favorites::read(&data.join("library")).unwrap();
    read(data, false, &mut stars)?;
    assert!(stars.favorites.is_empty());
    assert!(!edit(data, true, &[save.into()], true)?);
    Ok(())
}

#[test]
fn paired_cleanup_respects_resumed_chapters_and_excludes_live_files() -> Result<()> {
    let dir = crate::library::tests::Temp::new();
    let lib = library(&dir.0);
    fs::create_dir_all(&lib.originals)?;
    let id = |i| format!("run-20261217-1200{i:02}-000000");
    let file = |i| format!("{}.jsonl.zst", id(i));
    for i in 0..13 {
        let parent = if i == 1 { id(0) } else { String::new() };
        let row = serde_json::json!({"version":1,"elapsed_ms":0,"snapshot":{"status":"fresh","data":{
            "level":1,"recording_parent":parent,"grant_history":"resumed"}}});
        fs::write(
            lib.originals.join(file(i)),
            zstd::encode_all(row.to_string().as_bytes(), 1)?,
        )?;
    }
    fs::write(lib.originals.join("manual.jsonl.zst"), b"manual")?;
    fs::write(lib.originals.join(format!("{}.jsonl", id(14))), b"live")?;
    let mut policy = POLICY;
    policy.limit = || Ok(10);
    policy.set_star(&lib, None, &[file(1)], true)?;
    let replica = Replica::new(dir.0.join("registry"), lib.clone()).with_retention(policy);
    replica.request_cleanup()?;
    assert!(lib.originals.join(file(0)).exists() && lib.originals.join(file(1)).exists());
    assert!(!lib.originals.join(file(2)).exists());
    assert_eq!(fs::read_dir(lib.originals)?.count(), 14);
    Ok(())
}
