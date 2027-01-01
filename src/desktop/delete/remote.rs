//! A personal device may request deletion of one verified original. Never accept paths.
use super::*;
use crate::peers::{self, catalog};
use serde::{Deserialize, Serialize};
use std::time::Duration;

#[derive(Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
enum Selection {
    Backup {
        key: String,
        when: chrono::DateTime<chrono::Utc>,
    },
    Recording {
        first: String,
        digest: String,
    },
}

fn selection(library: &Path, run: &Run, index: &Index) -> Result<Selection> {
    if let Some(key) = &run.save {
        return Ok(Selection::Backup {
            key: if run.file.ends_with("catalog.bin") {
                key.clone()
            } else {
                catalog::key(&run.file).ok_or("Missing backup key")?
            },
            when: run.when.into(),
        });
    }
    let mut digest = blake3::Hasher::new();
    for file in archives(library, run, index)? {
        let mut hash = blake3::Hasher::new();
        std::io::copy(&mut fs::File::open(&file)?, &mut hash)?;
        digest.update(continuity::id(&file).ok_or("Invalid recording")?.as_bytes());
        digest.update(hash.finalize().as_bytes());
    }
    Ok(Selection::Recording {
        first: continuity::id(&run.file)
            .ok_or("Missing recording")?
            .to_owned(),
        digest: digest.finalize().to_hex().to_string(),
    })
}

fn apply(root: &Path, expected: Selection, allowed: impl Fn() -> bool) -> Result<()> {
    if root.is_symlink() {
        return Err("Linked library".into());
    }
    let mut index = Index::new(false);
    let run = match &expected {
        Selection::Backup { key, .. } => {
            // Resolve one catalog card without parsing the whole recording history.
            let file = crate::desktop::source::review_files(root, false)?
                .into_iter()
                .find(|path| {
                    path.extension().is_some_and(|ext| ext == "ob")
                        && catalog::key(path).as_ref() == Some(key)
                })
                .ok_or("Backup unavailable")?;
            crate::desktop::review::load(&file, file.metadata()?.modified()?)?
                .pop()
                .ok_or("Missing backup")?
        }
        Selection::Recording { first, .. } => {
            let run = index
                .scan(root)?
                .into_iter()
                .find(|r| r.archived && r.save.is_none() && r.id == *first)
                .ok_or("Recording unavailable")?;
            verify(root, &run, &mut index)?;
            run
        }
    };
    if selection(root, &run, &index)? != expected {
        return Err("Selection changed".into());
    }
    if !allowed() {
        return Err("Device removed".into());
    }
    remove(root, &run, &index)
}

pub(crate) fn reply(root: &Path, body: &[u8], allowed: impl Fn() -> bool) -> Vec<u8> {
    if !allowed() {
        return b"denied".to_vec();
    }
    if let Ok(expected) = serde_json::from_slice(body)
        && apply(root, expected, allowed).is_ok()
    {
        return b"deleted".to_vec();
    }
    b"conflict".to_vec()
}

pub(super) fn send(src: &Source, id: &str, run: &Run, index: &Index) -> Result<()> {
    if !peers::personal_editor(id) {
        return Err("Delete requires a trusted personal device.".into());
    }
    exchange(src, id, run, index, |body| {
        let peer = peers::replica()?;
        Ok(peers::runtime()?
            .block_on(async {
                tokio::time::timeout(
                    Duration::from_secs(11),
                    peers::host::request(&peer, id, body),
                )
                .await?
            })
            .map_err(|e| e.to_string())?)
    })
}

fn exchange(
    src: &Source,
    id: &str,
    run: &Run,
    index: &Index,
    request: impl FnOnce(&[u8]) -> Result<Vec<u8>>,
) -> Result<()> {
    let cache = src.root.join("paired").join(id);
    let expected = selection(&cache, run, index)?;
    let mut body = b"delete-v1:".to_vec();
    body.extend(serde_json::to_vec(&expected)?);
    let Ok(response) = request(&body) else {
        return Err(
            "Delete unconfirmed. Check connectivity and plugin versions on both devices.".into(),
        );
    };
    match response.as_slice() {
        b"deleted" => {
            // Save cards are refreshed by the owner's next catalog snapshot.
            if run.save.is_none() {
                clear_copy(&cache, run, index, &expected).map_err(
                    |_| "Deleted on original device. Viewer copy changed or unavailable.",
                )?;
            }
            Ok(())
        }
        b"denied" => Err("The original device denied Delete.".into()),
        _ => Err("Delete unconfirmed. Refresh and check the original device.".into()),
    }
}

fn clear_copy(cache: &Path, run: &Run, index: &Index, expected: &Selection) -> Result<()> {
    if cache.parent().is_none_or(Path::is_symlink) || selection(cache, run, index)? != *expected {
        return Err("Viewer copy changed".into());
    }
    unlink(cache, archives(cache, run, index)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{desktop::review::segment, inventory::test_profile, library::tests::Temp};

    fn viewer(tmp: &Temp) -> (Source, PathBuf) {
        let id = "a".repeat(64);
        let cache = tmp.0.join("paired").join(&id).join("recordings");
        fs::create_dir_all(&cache).unwrap();
        (
            Source {
                root: tmp.0.clone(),
                local: false,
                all_devices: true,
                peer: Some(id),
            },
            cache,
        )
    }

    #[test]
    fn only_a_matching_complete_recording_is_removed_after_confirmation() -> Result<()> {
        let original = Temp::new();
        let tmp = Temp::new();
        let (src, cache) = viewer(&tmp);
        let peer = src.peer.as_deref().unwrap();
        let dir = original.recordings();
        let first = segment(&dir, 0, Some(""), "");
        let second = segment(&dir, 1, Some(&first), "");
        for id in [&first, &second] {
            let raw = dir.join(format!("{id}.jsonl"));
            fs::write(
                raw.with_extension("jsonl.zst"),
                zstd::encode_all(fs::File::open(&raw)?, 1)?,
            )?;
            fs::remove_file(raw)?;
        }
        let copy = |id: &str| {
            let file = format!("{id}.jsonl.zst");
            fs::copy(dir.join(&file), cache.join(file))
        };
        let request = |body: &[u8]| {
            Ok(reply(
                &original.0,
                body.strip_prefix(b"delete-v1:").unwrap(),
                || true,
            ))
        };
        let mut index = Index::for_source(&src);
        copy(&first)?;
        let partial = index.scan(&tmp.0)?.remove(0);
        assert!(exchange(&src, peer, &partial, &index, request).is_err());
        copy(&second)?;
        let run = index.scan(&tmp.0)?.remove(0);
        assert_eq!(run.parts.len(), 2);
        assert_eq!(owner(&src, &run), Some(Owner::Paired(peer)));
        let mut all = src.clone();
        all.peer = None;
        assert_eq!(owner(&all, &run), Some(Owner::Paired(peer)));
        let mut mixed = (*run).clone();
        mixed.parts[1] = format!("recordings/{second}");
        assert_eq!(owner(&all, &mixed), None);
        assert!(exchange(&src, peer, &run, &index, |_| Err("offline".into())).is_err());
        let mut mismatch = selection(cache.parent().unwrap(), &run, &index)?;
        if let Selection::Recording { digest, .. } = &mut mismatch {
            digest.clear();
        }
        assert_eq!(
            reply(&original.0, &serde_json::to_vec(&mismatch)?, || true),
            b"conflict"
        );
        assert_eq!(fs::read_dir(&dir)?.count(), 2);
        assert_eq!(fs::read_dir(&cache)?.count(), 2);
        exchange(&src, peer, &run, &index, request)?;
        assert_eq!(fs::read_dir(&dir)?.count(), 0);
        assert!(index.scan(&tmp.0)?.is_empty());
        Ok(())
    }

    #[test]
    fn all_devices_local_delete_leaves_an_identical_paired_copy() -> Result<()> {
        let tmp = Temp::new();
        let (mut src, cache) = viewer(&tmp);
        src.peer = None;
        let dir = tmp.0.join("library/recordings");
        fs::create_dir_all(&dir)?;
        let first = segment(&dir, 0, Some(""), "");
        let raw = dir.join(format!("{first}.jsonl"));
        let file = raw.with_extension("jsonl.zst");
        fs::write(&file, zstd::encode_all(fs::File::open(&raw)?, 1)?)?;
        fs::remove_file(raw)?;
        let copy = cache.join(file.file_name().unwrap());
        fs::copy(&file, &copy)?;
        let mut index = Index::for_source(&src);
        let run = index.scan(&tmp.0)?.remove(0);
        assert_eq!(owner(&src, &run), Some(Owner::Local));
        entry(&src, &run, &mut index)?;
        assert!(!file.exists() && copy.is_file());
        Ok(())
    }

    #[test]
    fn catalog_backup_requires_current_trust_and_matching_revision() -> Result<()> {
        let original = Temp::new();
        let tmp = Temp::new();
        let (src, cache) = viewer(&tmp);
        let dir = original.0.join("checkpoints/save-test");
        fs::create_dir_all(&dir)?;
        let bytes = test_profile();
        let profile = dir.join("Profile_1.ob");
        let meta = serde_json::json!({"version":1,"profile":"Profile_1.ob","row":{},"hash":blake3::hash(&bytes).to_hex().as_str()});
        fs::write(dir.join("summary.json"), meta.to_string())?;
        fs::write(&profile, &bytes)?;
        fs::write(dir.join("Profile_1_Temp.ob"), &bytes)?;
        let key = catalog::key(&profile).unwrap();
        let when: chrono::DateTime<chrono::Utc> = profile.metadata()?.modified()?.into();
        let card = serde_json::json!({"key":key,"row":{},"when":when,"recovery":false});
        fs::write(
            cache.join("catalog.bin"),
            serde_json::json!({"name":"Console","saves":[card]}).to_string(),
        )?;
        let mut index = Index::for_source(&src);
        let run = index.scan(&tmp.0)?.remove(0);
        let id = src.peer.as_deref().unwrap();
        assert_eq!(owner(&src, &run), Some(Owner::Paired(id)));
        let body = serde_json::to_vec(&selection(&cache, &run, &index)?)?;
        assert_eq!(reply(&original.0, &body, || false), b"denied");
        let access = std::cell::Cell::new(true);
        assert_eq!(
            reply(&original.0, &body, || access.replace(false)),
            b"conflict"
        );
        let stale = Selection::Backup {
            key,
            when: when - chrono::Duration::seconds(1),
        };
        assert_eq!(
            reply(&original.0, &serde_json::to_vec(&stale)?, || true),
            b"conflict"
        );
        assert!(dir.is_dir());
        exchange(&src, id, &run, &index, |body| {
            Ok(reply(
                &original.0,
                body.strip_prefix(b"delete-v1:").unwrap(),
                || true,
            ))
        })?;
        assert!(!dir.exists());
        assert!(cache.join("catalog.bin").exists());
        Ok(())
    }
}
