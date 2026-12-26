//! Temporary native adapter until the Buddy host exposes recording RPC.
use crate::plugin;
use anyhow::{Result, anyhow, bail, ensure};
use buddy_net::{
    recordings::{Library, Live},
    replica::{Access, Replica},
};
use std::path::Path;
pub(crate) fn replica() -> Result<Replica> {
    let root = plugin::data_root().map_err(|e| anyhow!("{e}"))?;
    Ok(Replica::new(root.join("recording-peers"), library(&root)))
}
fn library(root: &Path) -> Library {
    Library {
        protocol: b"buddy/ravenswatch/recordings/1",
        originals: root.join("library/recordings"),
        cache: root.join("paired"),
        accept: plugin::archive_name,
        validate: |file| plugin::verify_archive(file).map_err(|e| anyhow!("{e}")),
        live: Some(Live {
            accept: |s| s.ends_with(".jsonl") && plugin::archive_name(&format!("{s}.zst")),
            completed_name: |s| s.ends_with(".jsonl").then(|| format!("{s}.zst")),
            validate: |file| plugin::verify_live(file).map_err(|e| anyhow!("{e}")),
        }),
    }
}

fn runtime() -> Result<tokio::runtime::Runtime> {
    Ok(tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()?)
}

pub fn command(args: &[String]) -> Result<()> {
    let peer = replica()?;
    match args {
        [op] if op == "id" => println!("{}", peer.id()?),
        [op] if op == "serve" => {
            ensure!(peer.configured(), "Configure a device first");
            runtime()?.block_on(peer.serve())?
        }
        [op] if op == "sync" => {
            let (live, history) = runtime()?.block_on(peer.sync())?;
            println!("{live} live updates, {history} archives")
        }
        [op, id] if op == "share" => peer.set(id, Access::Share)?,
        [op, id] if op == "follow" => peer.set(id, Access::Follow)?,
        [op, id] if op == "forget" => peer.set(id, Access::Forget)?,
        _ => bail!("peers id | share ID | follow ID | forget ID | serve | sync"),
    }
    Ok(())
}
pub fn background() {
    let Ok(peer) = replica() else { return };
    if !peer.configured() {
        return;
    }
    static WORKER: std::sync::Mutex<Option<std::thread::JoinHandle<()>>> =
        std::sync::Mutex::new(None);
    let Ok(mut worker) = WORKER.lock() else {
        return;
    };
    if worker.as_ref().is_some_and(|job| !job.is_finished()) {
        return;
    }
    *worker = std::thread::Builder::new()
        .name("buddy-sync".into())
        .spawn(move || {
            if let Err(e) = runtime().and_then(|rt| rt.block_on(peer.serve())) {
                eprintln!("Buddy sync: {e}");
            }
        })
        .ok();
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_original_run_files_are_shared() {
        let lib = library(Path::new("root"));
        assert!((lib.accept)("run-20261224-211301-868800.jsonl.zst"));
        assert!(!(lib.accept)("settings.json"));
        assert!(!(lib.accept)("../run-20261224-211301-868800.jsonl.zst"));
        assert!((lib.live.unwrap().accept)(
            "run-20261224-211301-868800.jsonl"
        ));
        assert_eq!(lib.originals, Path::new("root/library/recordings"));
    }
}

pub(crate) fn labels() -> std::collections::BTreeMap<String, String> {
    plugin::data_root()
        .ok()
        .and_then(|r| std::fs::read(r.join("peer-labels.json")).ok())
        .and_then(|data| serde_json::from_slice(&data).ok())
        .unwrap_or_default()
}

pub(crate) fn invite() -> Result<buddy_net::invites::Published> {
    runtime()?.block_on(replica()?.publish_invite())
}

pub(crate) fn resolve_device(code: &str) -> Result<String> {
    use buddy_net::invites::{Scope, normalize, resolve};
    let code = normalize(code)?;
    let id = runtime()?.block_on(resolve(Scope::Device, &code))?;
    ensure!(id != replica()?.id()?, "Cannot pair this device with itself");
    Ok(id)
}
