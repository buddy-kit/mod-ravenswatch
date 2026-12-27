//! One locally authored change per RPC. Received notes never fan out.
use super::*;
use crate::{
    bookmarks::{self, Note},
    library,
};
use std::collections::BTreeMap;

const PREFIX: &[u8] = b"marks-v1:";
pub(super) fn reply(root: &Path, request: &[u8]) -> Option<Vec<u8>> {
    let after = serde_json::from_slice::<i64>(request.strip_prefix(PREFIX)?).ok()?;
    let item = bookmarks::read(root)
        .into_iter()
        .filter(|n| n.revision > after)
        .min();
    serde_json::to_vec(&item).ok()
}

fn merge(notes: Vec<Note>) -> Vec<Note> {
    let mut latest = BTreeMap::new();
    for note in notes {
        let key = (note.part.clone(), note.elapsed);
        if latest.get(&key).is_none_or(|old| &note > old) {
            latest.insert(key, note);
        }
    }
    latest.into_values().filter(|n| !n.deleted).collect()
}
pub(crate) fn read(root: &Path) -> Vec<Note> {
    let mut notes = bookmarks::read(root);
    if let Ok(replica) = replica() {
        for id in replica.confirmed_pairs() {
            notes.extend(bookmarks::read(&root.join("paired-notes").join(id)));
        }
    }
    merge(notes)
}
pub(super) async fn poll() {
    let Ok(root) = library::root() else { return };
    let Ok(peer) = replica() else { return };
    let mut cursors = BTreeMap::new();
    loop {
        tokio::time::sleep(std::time::Duration::from_secs(8)).await;
        let paired = peer.confirmed_pairs();
        cursors.retain(|id, _| paired.contains(id));
        let mut jobs = tokio::task::JoinSet::new();
        for id in paired {
            let since = *cursors.get(&id).unwrap_or(&0);
            let dir = root.join("paired-notes").join(&id);
            jobs.spawn(async move {
                let mut after = since;
                if let Ok(replica) = replica() {
                    for _ in 0..8 {
                        let query = format!("marks-v1:{after}");
                        let Ok(Ok(bytes)) = tokio::time::timeout(
                            std::time::Duration::from_secs(4),
                            settings::SERVICE.request(&replica, &id, query.as_bytes()),
                        )
                        .await
                        else {
                            break;
                        };
                        let Ok(note) = serde_json::from_slice::<Note>(&bytes) else {
                            break;
                        };
                        if note.revision <= after || note.write(&dir).is_err() {
                            break;
                        }
                        after = note.revision;
                    }
                }
                (id, after)
            });
        }
        while let Some(done) = jobs.join_next().await {
            if let Ok((id, after)) = done {
                cursors.insert(id, after);
            }
        }
    }
}

#[test]
fn sync_excludes_received_notes_and_respects_deletions() {
    let tmp = library::tests::Temp::new();
    let n = Note::new("run-20261227-031929-803475".into(), 90, "Check this");
    n.write(&tmp.0.join("paired-notes/a")).unwrap();
    assert_eq!(reply(&tmp.0, b"marks-v1:0").unwrap(), b"null");
    n.write(&tmp.0).unwrap();
    let bytes = reply(&tmp.0, b"marks-v1:0").unwrap();
    assert_eq!(serde_json::from_slice::<Note>(&bytes).unwrap(), n);
    let mut deleted = n.clone();
    deleted.deleted = true;
    deleted.revision += 1;
    assert!(merge(vec![deleted, n]).is_empty());
}
