use super::{
    review::{Index, Run},
    source::Source,
};
use crate::{Result, library::continuity, vault};
use std::{
    fs,
    path::{Path, PathBuf},
};

#[cfg(all(feature = "buddy-plugin-ui", not(target_arch = "wasm32")))]
mod remote;
#[cfg(all(feature = "buddy-plugin-ui", not(target_arch = "wasm32")))]
pub(crate) use remote::reply;

#[derive(Debug, PartialEq)]
pub(super) enum Owner<'a> {
    Local,
    #[cfg_attr(
        not(all(feature = "buddy-plugin-ui", not(target_arch = "wasm32"))),
        allow(dead_code)
    )]
    Paired(&'a str),
}

pub(super) fn owner<'a>(src: &Source, run: &'a Run) -> Option<Owner<'a>> {
    if run.parts.is_empty() || (run.save.is_none() && !run.archived) {
        return None;
    }
    if !src.all_devices {
        return (src.local && src.peer.is_none()).then_some(Owner::Local);
    }
    if src.peer.is_none()
        && run.file.starts_with(src.root.join("library"))
        && run
            .parts
            .iter()
            .all(|id| id.starts_with("recordings/") || id.starts_with("checkpoints/"))
    {
        return Some(Owner::Local);
    }
    #[cfg(all(feature = "buddy-plugin-ui", not(target_arch = "wasm32")))]
    {
        let (id, _) = run.id.strip_prefix("remote/")?.split_once('/')?;
        let prefix = format!("remote/{id}/recordings/");
        if id.len() == 64
            && id.bytes().all(|b| b.is_ascii_hexdigit())
            && src.peer.as_deref().is_none_or(|peer| peer == id)
            && run.file.parent()? == src.root.join("paired").join(id).join("recordings")
            && run.parts.iter().all(|part| part.starts_with(&prefix))
            && (run.save.is_none() || run.file.ends_with("catalog.bin"))
        {
            return Some(Owner::Paired(id));
        }
    }
    None
}

pub(super) fn entry(src: &Source, run: &Run, index: &mut Index) -> Result<()> {
    let owner = owner(src, run).ok_or("Select a finished run or backup on one device.")?;
    verify(&src.root, run, index)?;
    match owner {
        Owner::Local if src.all_devices => {
            // Recheck the owner's grouping without merged aliases or imported copies.
            let mut local = run.clone();
            for part in &mut local.parts {
                *part = part.rsplit('/').next().unwrap().to_owned();
            }
            let root = src.root.join("library");
            let mut index = Index::new(false);
            verify(&root, &local, &mut index)?;
            remove(&root, &local, &index)
        }
        Owner::Local => remove(&src.root, run, index),
        #[cfg(all(feature = "buddy-plugin-ui", not(target_arch = "wasm32")))]
        Owner::Paired(id) => remote::send(src, id, run, index),
        #[cfg(not(all(feature = "buddy-plugin-ui", not(target_arch = "wasm32"))))]
        Owner::Paired(_) => Err("Paired library unavailable.".into()),
    }
}

fn verify(root: &Path, run: &Run, index: &mut Index) -> Result<()> {
    let current = index.scan(root)?;
    let mut matching = current
        .iter()
        .filter(|r| r.parts.iter().any(|id| run.parts.contains(id)));
    let found = matching.next().ok_or("Entry no longer available.")?;
    if matching.next().is_some()
        || found.parts != run.parts
        || found.file != run.file
        || found.offset != run.offset
        || found.when != run.when
        || found.save != run.save
        || found.end() != run.end()
        || found.archived != run.archived
    {
        return Err("Recording changed or shared by multiple runs. Nothing deleted.".into());
    }
    Ok(())
}

fn remove(library: &Path, run: &Run, index: &Index) -> Result<()> {
    if library.is_symlink() {
        return Err("Linked library.".into());
    }
    if let Some(hash) = &run.save {
        let root = library.join("checkpoints");
        let dir = run.file.parent().ok_or("Missing checkpoint")?;
        if root.is_symlink()
            || dir.parent() != Some(root.as_path())
            || !vault::managed(dir)
            || blake3::hash(&fs::read(&run.file)?).to_hex().as_str() != hash
        {
            return Err("Backup changed. Nothing deleted.".into());
        }
        return vault::remove(dir);
    }
    unlink(library, archives(library, run, index)?)
}

fn archives(library: &Path, run: &Run, index: &Index) -> Result<Vec<PathBuf>> {
    let root = library.join("recordings");
    if !run.archived || root.is_symlink() || library.is_symlink() {
        return Err("Only finalized local recordings can be deleted.".into());
    }
    let mut files = Vec::new();
    for part in &run.parts {
        let id = part.rsplit('/').next().unwrap();
        let file = root.join(format!("{id}.jsonl.zst"));
        if file.parent() != Some(root.as_path())
            || continuity::id(&file) != Some(id)
            || !file.symlink_metadata()?.is_file()
            || !index.verified(&file)
            || root.join(format!("{id}.jsonl")).try_exists()?
            || files.contains(&file)
        {
            return Err("Recording unavailable or still being finalized.".into());
        }
        files.push(file);
    }
    Ok(files)
}

fn unlink(library: &Path, files: Vec<PathBuf>) -> Result<()> {
    // Move the entire group out of discovery before unlinking any chapter.
    let staging = library.join(format!(".deleting-{}", crate::library::stamp()));
    fs::create_dir(&staging)?;
    for (i, path) in files.iter().enumerate() {
        if let Err(e) = fs::rename(path, staging.join(path.file_name().unwrap())) {
            for old in &files[..i] {
                fs::rename(staging.join(old.file_name().unwrap()), old)?;
            }
            fs::remove_dir(&staging)?;
            return Err(e.into());
        }
    }
    for path in files {
        fs::remove_file(staging.join(path.file_name().unwrap()))?;
    }
    fs::remove_dir(staging)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{inventory::test_profile, library::tests::Temp};
    use serde_json::json;
    use std::fs;

    fn local(tmp: &Temp) -> Source {
        Source {
            root: tmp.0.clone(),
            local: true,
            all_devices: false,
            peer: None,
        }
    }

    #[test]
    fn only_a_verified_local_backup_can_be_deleted() {
        let tmp = Temp::new();
        let source = local(&tmp);
        let dir = tmp.0.join("checkpoints/save-test");
        fs::create_dir_all(&dir).unwrap();
        let bytes = test_profile();
        let meta = json!({"version":1,"profile":"Profile_1.ob","row":{},"hash":blake3::hash(&bytes).to_hex().as_str()});
        fs::write(dir.join("summary.json"), meta.to_string()).unwrap();
        for name in ["Profile_1.ob", "Profile_1_Temp.ob"] {
            fs::write(dir.join(name), &bytes).unwrap();
        }
        let mut index = Index::new(false);
        let r = index.scan(&tmp.0).unwrap().remove(0);
        let copy = Source {
            local: false,
            ..source.clone()
        };
        assert!(entry(&copy, &r, &mut index).is_err());
        let mut stale = (*r).clone();
        stale.save = Some("changed".into());
        assert!(entry(&source, &stale, &mut index).is_err());
        assert!(dir.is_dir());
        entry(&source, &r, &mut index).unwrap();
        assert!(!dir.exists());
    }
}
