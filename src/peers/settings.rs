use super::*;
use crate::bridge::preferences::Preferences;
use buddy_widgets::connections::Device;
use serde::{Deserialize, Serialize};

pub(super) static SERVICE: buddy_net::replica::PeerService =
    buddy_net::replica::PeerService::new(reply);

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
enum Request {
    Read,
    Apply {
        expected: Preferences,
        value: Preferences,
    },
}

#[derive(Serialize, Deserialize)]
pub(crate) enum Response {
    Current {
        #[serde(default)]
        device: Device,
        settings: Preferences,
        writable: bool,
        screenshots: bool,
        #[serde(default)]
        overlay_controls: bool,
        #[serde(default)]
        alerts: bool,
        #[serde(default)]
        vulkan: bool,
        #[serde(default)]
        running: bool,
        #[serde(default, skip_serializing_if="Option::is_none")]
        compatibility: Option<String>,
    },
    Conflict,
    Denied,
    Viewer,
}

fn handle(dir: &Path, request: Request, writable: bool, screenshots: bool) -> Result<Response> {
    let read = || Preferences::read(dir).map_err(|e| anyhow!("{e}"));
    let mut settings = read()?;
    if let Request::Apply { expected, value } = request {
        if !writable
            || (settings.overlay.output != value.overlay.output
                && value.overlay.output == crate::bridge::preferences::Output::Vulkan
                && !crate::bridge::preferences::has_vulkan())
            || (!screenshots
                && (settings.screenshots != value.screenshots
                    || settings.overlay.output != value.overlay.output))
        {
            return Ok(Response::Denied);
        }
        if settings != expected {
            return Ok(Response::Conflict);
        }
        Preferences::decode(&serde_json::to_vec(&value)?).map_err(|e| anyhow!("{e}"))?;
        value.write(dir).map_err(|e| anyhow!("{e}"))?;
        settings = read()?;
        ensure!(settings == value, "Settings changed");
    }
    Ok(Response::Current {
        device: Device::local(),
        settings,
        writable,
        screenshots,
        overlay_controls: true,
        alerts: true,
        compatibility: compatibility(dir),
        running: crate::paths::current()
            .ok()
            .and_then(|p| p.library().join(".bridge-status").metadata().ok())
            .and_then(|m| m.modified().ok()?.elapsed().ok())
            .is_some_and(|age| age < std::time::Duration::from_secs(10)),
        vulkan: crate::bridge::preferences::has_vulkan(),
    })
}

fn reply(peer: &str, data: &[u8]) -> Result<Vec<u8>> {
    if data == b"viewer-device-v1" && cfg!(target_os = "macos") {
        ensure!(
            replica()?.confirmed_pairs().contains(peer),
            "Pairing required"
        );
        return Ok(serde_json::to_vec(&Device::local())?);
    }
    if let Some(body) = data.strip_prefix(b"delete-v1:") {
        let root = crate::library::root().map_err(|e| anyhow!("{e}"))?;
        return Ok(crate::desktop::delete::reply(&root, body, || personal_editor(peer)));
    }
    if let Some(body) = data.strip_prefix(b"target-v1:") {
        let allowed = !cfg!(target_os = "macos") && replica()?.settings_editors().contains(peer);
        let path = crate::paths::current().map_err(|e| anyhow!("{e}"))?.config.join("builds-v1.json");
        return targets::reply(&path, body, allowed);
    }
    if data.starts_with(b"marks-v1:") {
        ensure!(
            replica()?.confirmed_pairs().contains(peer),
            "Pairing required"
        );
        let root = crate::library::root().map_err(|e| anyhow!("{e}"))?;
        return super::notes::reply(&root, data).ok_or_else(|| anyhow!("Invalid bookmark request"));
    }
    let response = if cfg!(target_os = "macos") {
        Response::Viewer
    } else {
        let dir = &crate::paths::current().map_err(|e| anyhow!("{e}"))?.config;
        handle(
            dir,
            serde_json::from_slice(data)?,
            replica()?.settings_editors().contains(peer),
            cfg!(target_os = "linux"),
        )?
    };
    Ok(serde_json::to_vec(&response)?)
}

pub(crate) fn fetch(id: &str, change: Option<(Preferences, Preferences)>) -> Result<Response> {
    let request = change.map_or(Request::Read, |(expected, value)| Request::Apply {
        expected,
        value,
    });
    let body = serde_json::to_vec(&request)?;
    let replica = replica()?;
    let bytes = runtime()?.block_on(async {
        tokio::time::timeout(
            std::time::Duration::from_secs(8),
            host::request(&replica, id, &body),
        )
        .await?
    })?;
    Ok(serde_json::from_slice(&bytes)?)
}

#[test]
fn edits_require_permission_and_current_values() -> Result<()> {
    let tmp = crate::library::tests::Temp::new();
    let dir = &tmp.0;
    let update = |limit| Request::Apply {
        expected: Preferences::default(),
        value: Preferences {
            keep_runs: limit,
            ..Default::default()
        },
    };
    assert!(matches!(
        handle(dir, update(5), false, true)?,
        Response::Denied
    ));
    assert!(handle(dir, update(7), true, true).is_err());
    assert!(!dir.join("bridge.json").exists());
    handle(dir, update(20), true, true)?;
    assert!(matches!(
        handle(dir, update(5), true, true)?,
        Response::Conflict
    ));
    assert!(matches!(
        handle(dir, Request::Read, false, true)?,
        Response::Current {
            settings: Preferences { keep_runs: 20, .. },
            writable: false,
            ..
        }
    ));
    let expected = Preferences {
        keep_runs: 20,
        ..Default::default()
    };
    let value = Preferences {
        backup_saves: !expected.backup_saves,
        ..expected
    };
    let toggle = || Request::Apply { expected, value };
    assert!(matches!(
        handle(dir, toggle(), false, false)?,
        Response::Denied
    ));
    assert!(
        matches!(handle(dir, toggle(), true, false)?, Response::Current { settings, .. } if settings == value)
    );
    assert!(matches!(
        handle(dir, toggle(), true, false)?,
        Response::Conflict
    ));
    Ok(())
}

#[derive(Clone, Copy, Default)]
pub(crate) struct Profile {
    pub device: Device,
    pub writable: Option<bool>,
    pub backup: Option<bool>,
}

pub(crate) async fn profile(id: &str) -> Option<Profile> {
    let peer = replica().ok()?;
    let bytes = host::request(&peer, id, br#""Read""#).await.ok()?;
    let profile = match serde_json::from_slice(&bytes) {
        Ok(Response::Current {
            device,
            writable,
            settings,
            ..
        }) => Some(Profile {
            device,
            writable: Some(writable),
            backup: Some(settings.backup_saves),
        }),
        Ok(Response::Viewer) => {
            let device = host::request(&peer, id, b"viewer-device-v1")
                .await
                .ok()
                .and_then(|b| serde_json::from_slice(&b).ok())
                .unwrap_or_default();
            Some(Profile {
                device,
                writable: None,
                backup: None,
            })
        }
        _ => return None,
    }?;
    // Reuse the private status check. No second request or settings in the host.
    if host::managed()
        && let Ok(root) = plugin::data_root()
        && let Ok(store) = devices(&root)
        && let Ok(serde_json::Value::String(kind)) = serde_json::to_value(profile.device)
    {
        let _ = store.observe_device(id, &kind);
    }
    Some(profile)
}

fn compatibility(dir: &Path) -> Option<String> {
    let path = dir.join("bridge-compatibility");
    if path.metadata().ok()?.len() > 16 { return None; }
    let marker = std::fs::read_to_string(path).ok()?;
    matches!(marker.as_str(), "unreadable" | "unsupported" | "layout_only").then_some(marker)
}

#[test]
fn paired_status_only_forwards_recognized_states() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let path = temp.path().join("bridge-compatibility");
    assert_eq!(compatibility(temp.path()), None);
    for marker in ["unreadable", "unsupported", "layout_only", "private"] {
        std::fs::write(&path, marker)?;
        let state = compatibility(temp.path());
        assert_eq!(state.as_deref(), (marker != "private").then_some(marker));
        assert!(serde_json::to_vec(&handle(temp.path(), Request::Read, true, true)?)?.len() <= 1024);
    }
    Ok(())
}
