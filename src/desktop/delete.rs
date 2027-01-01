use super::{
    review::{Index, Run},
    source::Source,
};
pub(super) fn entry(src: &Source, run: &Run, index: &mut Index) -> crate::Result<()> {
    use crate::{library::continuity, vault};
    use std::fs;
    if !src.local || src.all_devices || src.peer.is_some() {
        return Err("Delete on the original device.".into());
    }
    let current = index.scan(&src.root)?;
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
    {
        return Err("Recording changed or shared by multiple runs. Nothing deleted.".into());
    }
    if let Some(hash) = &run.save {
        let root = src.root.join("checkpoints");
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
    let root = src.root.join("recordings");
    if !found.archived || !run.archived || root.is_symlink() {
        return Err("Only finalized local recordings can be deleted.".into());
    }
    let mut files = Vec::new();
    for id in &run.parts {
        let file = root.join(format!("{id}.jsonl.zst"));
        if file.parent() != Some(root.as_path())
            || continuity::id(&file) != Some(id.as_str())
            || !file.symlink_metadata()?.is_file()
            || !index.verified(&file)
            || root.join(format!("{id}.jsonl")).try_exists()?
            || files.contains(&file)
        {
            return Err("Recording unavailable or still being finalized.".into());
        }
        files.push(file);
    }
    // Move the entire group out of discovery before unlinking any chapter.
    let staging = src
        .root
        .join(format!(".deleting-{}", crate::library::stamp()));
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
