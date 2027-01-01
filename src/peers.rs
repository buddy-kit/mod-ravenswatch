//! Game-specific recording, catalog and settings adapters.
mod artwork;
pub(crate) mod retention;
pub(crate) mod host;
pub use host::run as network_worker;
pub(crate) mod catalog;
pub(crate) mod notes;
pub(crate) mod settings;
pub(crate) mod targets;
use crate::plugin;
use anyhow::{Result, anyhow, bail, ensure};
use buddy_net::{
    recordings::{Library, Live},
    replica::{Access, DeviceStore, Replica},
};
use std::path::Path;
fn devices(root: &Path) -> Result<DeviceStore> {
    // Portable host profiles use the same Buddy-owned registry. Standalone
    // and tests retain their own explicit profile directories.
    if host::managed() && let Some(dir) = std::env::var_os("BUDDY_DATA_DIR") {
        return Ok(DeviceStore::at(std::path::PathBuf::from(dir).join("devices")));
    }
    let isolated = std::env::var_os("RW_BUDDY_HOME").is_some();
    #[cfg(windows)]
    let isolated = isolated
        || std::env::current_exe()?
            .parent()
            .is_some_and(|p| p.join("Buddy.portable.txt").is_file());
    #[cfg(test)]
    if !isolated && plugin::data_root().is_ok_and(|dir| dir == root) {
        bail!("Tests require an isolated device store");
    }
    if isolated || cfg!(test) {
        return Ok(DeviceStore::at(root.join("buddy-devices")));
    }
    DeviceStore::current()
}

pub(crate) fn personal_editor(peer: &str) -> bool {
    host::managed() && std::env::var_os("BUDDY_PERSONAL_GROUP").is_some()
        && replica().is_ok_and(|r| r.settings_editors().contains(peer))
}

pub(crate) fn replica() -> Result<Replica> {
    let root = plugin::data_root().map_err(|e| anyhow!("{e}"))?;
    let store = devices(&root)?;
    let replica = Replica::new(root.join("recording-peers"), library(&root)).with_devices(store)?;
    let replica = if host::managed() && std::env::var_os("BUDDY_PERSONAL_GROUP").is_some() {
        let builds = crate::paths::current().map_err(|e| anyhow!("{e}"))?.config.join("builds-v1.json");
        replica.with_personal_devices().with_objects(buddy_net::replica::Objects::new(
            "ravenswatch", "builds", 1, move |remote| crate::plans::sync::update(&builds, remote),
        )?)
    } else {
        replica
    };
    Ok(replica
        .with_retention(retention::POLICY)
        .with_device_name(local_name)
        .with_assets(artwork::discover)
        .with_service(&settings::SERVICE)
        .with_catalog(buddy_net::replica::Catalog {
            export: catalog::export,
            validate: catalog::validate,
        }))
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

pub(crate) fn runtime() -> Result<tokio::runtime::Runtime> {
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
        [op, id] if op == "pair" => peer.set(id, Access::Pair)?,
        [op, id] if op == "share" => peer.set(id, Access::Share)?,
        [op, id] if op == "follow" => peer.set(id, Access::Follow)?,
        [op, id] if op == "forget" => peer.forget_device(id)?,
        _ => bail!("peers id | pair ID | share ID | follow ID | forget ID | serve | sync"),
    }
    Ok(())
}
pub fn background() {
    if host::managed(){return;}
    let Ok(peer) = replica() else { return };
    if !peer.configured() && !peer.pairing_active() {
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
            if let Err(e) = runtime().and_then(|rt| {rt.spawn(notes::poll());rt.block_on(peer.serve())}) {
                eprintln!("Buddy sync: {e}");
            }
        })
        .ok();
}

pub(crate) fn labels() -> std::collections::BTreeMap<String, String> {
    plugin::data_root()
        .ok()
        .and_then(|r| std::fs::read(r.join("peer-labels.json")).ok())
        .and_then(|data| serde_json::from_slice(&data).ok())
        .unwrap_or_default()
}

pub(crate) fn invite() -> Result<buddy_net::invites::Published> {
    if host::managed(){return runtime()?.block_on(host::client()?.invite());}
    let invite = runtime()?.block_on(replica()?.open_pairing())?;
    background();
    Ok(invite)
}

pub(crate) fn request_pair(id: &str, code: &str) -> Result<bool> {
    if host::managed(){return runtime()?.block_on(host::client()?.pair(id,code,&local_name()));}
    let peer = replica()?;
    peer.prepare_pair_request()?;
    background();
    runtime()?.block_on(peer.request_pair(id, code, &local_name()))
}

pub(crate) fn resolve_device(code: &str) -> Result<String> {
    use buddy_net::invites::{Scope, normalize, resolve};
    let code = normalize(code)?;
    let id = runtime()?.block_on(resolve(Scope::Device, &code))?;
    ensure!(
        id != replica()?.id()?,
        "Cannot pair this device with itself"
    );
    Ok(id)
}

pub(crate) fn local_name() -> String {
    plugin::data_root()
        .map(|root| catalog::local(&root))
        .unwrap_or_else(|_| buddy_net::device_identity::default_name())
}

pub(crate) fn names() -> std::collections::BTreeMap<String, String> {
    let mut names = labels();
    if let Ok(root) = plugin::data_root()
        && let Ok(peer) = replica()
    {
        let readers = peer.readers();
        let followed = peer.followed();
        let mut visible = peer.trusted_devices().unwrap_or_default();
        visible.extend(readers);
        visible.extend(followed);
        names.retain(|id, _| visible.contains(id));
        let shared = host::managed().then(|| devices(&root).ok()).flatten();
        for id in visible {
            if let Some(alias) = shared.as_ref().and_then(|store| store.alias(&id)) {
                names.insert(id, alias);
                continue;
            }
            if names.contains_key(&id) {
                continue;
            }
            if let Some(name) = peer.device_name(&id) {
                names.insert(id, name);
                continue;
            }
            let file = root.join("paired").join(&id).join("recordings/catalog.bin");
            if let Ok(c) = catalog::read(&file) {
                names.insert(id, c.name);
            } else {
                names.insert(id, "New device".into());
            }
        }
    }
    names
}

pub(crate) fn rename(id: Option<&str>, name: &str) -> Result<()> {
    let root = plugin::data_root().map_err(|e| anyhow!("{e}"))?;
    std::fs::create_dir_all(&root)?;
    if let Some(id) = id {
        let id = buddy_net::canonical_id(id)?;
        let mut aliases = labels();
        if name.trim().is_empty() {
            aliases.remove(&id);
        } else {
            aliases.insert(id, buddy_net::device_identity::normalize(name)?);
        }
        crate::library::atomic(
            &root.join("peer-labels.json"),
            &serde_json::to_vec(&aliases)?,
        )
        .map_err(|e| anyhow!("{e}"))
    } else {
        devices(&root)?.rename(name)
    }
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
