//! SDK-owned synchronization. No game, display or overlay is initialized here.
use super::*;
use buddy_net::local::Client;

pub(crate) fn managed() -> bool {
    std::env::var_os("BUDDY_NETWORK_HOST").is_some()
}
fn directory() -> Result<std::path::PathBuf> {
    if let Some(dir) = std::env::var_os("BUDDY_NETWORK_CONTROL_DIR") {
        return Ok(std::path::PathBuf::from(dir));
    }
    if managed() {
        if let Some(dir) = std::env::var_os("BUDDY_DATA_DIR") {
            return Ok(std::path::PathBuf::from(dir).join("network-control/ravenswatch"));
        }
        let project = directories::ProjectDirs::from("io", "Buddy", "Buddy")
            .ok_or_else(|| anyhow!("No Buddy data directory"))?;
        return Ok(project.data_local_dir().join("platform-v1/network-control/ravenswatch"));
    }
    Ok(plugin::data_root()
        .map_err(|e| anyhow!("{e}"))?
        .join("recording-peers"))
}
pub(crate) fn client() -> Result<Client> {
    Ok(Client::new(&directory()?))
}

pub fn run() -> Result<()> {
    let dir = directory()?;
    let peer = replica()?;
    runtime()?.block_on(async {
        tokio::spawn(notes::poll());
        buddy_net::local::adapter(peer, &dir).await
    })
}

pub(crate) async fn request(peer: &Replica, id: &str, body: &[u8]) -> Result<Vec<u8>> {
    if managed() {
        client()?.settings(id, body).await
    } else {
        settings::SERVICE.request(peer, id, body).await
    }
}
pub(crate) fn pending() -> Option<buddy_net::replica::PairRequest> {
    if managed() {
        runtime().ok()?.block_on(client().ok()?.pending()).ok()?
    } else {
        replica().ok()?.incoming_pair()
    }
}
pub(crate) fn answer(req: &buddy_net::replica::PairRequest, accept: bool) -> Result<()> {
    if managed() {
        runtime()?.block_on(client()?.answer(req, accept))
    } else {
        replica()?.answer_pair(req, accept)
    }
}
