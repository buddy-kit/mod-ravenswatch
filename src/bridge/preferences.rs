//! Per-device settings. Capture one policy at game launch so cleanup cannot
//! change underneath a running session.
use crate::{Result, library::Archive};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Output {
    #[default]
    Automatic,
    Transparent,
    Gamescope,
    Vulkan,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Overlay {
    pub output: Output,
    pub opacity: u8,
    pub scale: u8,
    pub position_revision: u32,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub milestones: bool,
}

impl Default for Overlay {
    fn default() -> Self {
        Self {
            output: Output::Automatic,
            opacity: 100,
            scale: 100,
            position_revision: 0,
            milestones: false,
        }
    }
}

#[cfg(all(feature = "buddy-plugin-ui", target_os = "linux"))]
pub(crate) fn layer_dir() -> Option<std::path::PathBuf> {
    let dir = std::env::current_exe().ok()?.parent()?.join("vulkan");
    buddy_vulkan_bridge::available(&dir).then_some(dir)
}

pub(crate) fn has_vulkan() -> bool {
    #[cfg(all(feature = "buddy-plugin-ui", target_os = "linux"))]
    {
        layer_dir().is_some()
    }
    #[cfg(not(all(feature = "buddy-plugin-ui", target_os = "linux")))]
    {
        false
    }
}

impl Overlay {
    fn is_default(&self) -> bool {
        *self == Self::default()
    }

    #[cfg(any(windows, target_os = "linux"))]
    pub(crate) fn active() -> Self {
        ACTIVE.get().copied().unwrap_or_default()
    }
}

// Bridge has one game launch per process. Keep display and recording policy in sync.
#[cfg(any(windows, target_os = "linux"))]
static ACTIVE: std::sync::OnceLock<Overlay> = std::sync::OnceLock::new();

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Preferences {
    pub backup_saves: bool,
    pub keep_runs: u8,
    pub keep_saves: u8,
    #[serde(default)]
    pub hide_overlay: bool,
    #[serde(default)]
    pub screenshots: Option<bool>,
    #[serde(default, skip_serializing_if = "Overlay::is_default")]
    pub overlay: Overlay,
}

impl Default for Preferences {
    fn default() -> Self {
        Self::for_install(has_vulkan())
    }
}

impl Preferences {
    // Older files and peer messages omit the overlay for Automatic.
    // Only a new profile should depend on this machine's installed layer.
    fn for_install(vulkan: bool) -> Self {
        Self {
            backup_saves: true,
            keep_runs: 0,
            keep_saves: 0,
            hide_overlay: false,
            screenshots: None,
            overlay: Overlay {
                output: if vulkan {
                    Output::Vulkan
                } else {
                    Output::Automatic
                },
                ..Overlay::default()
            },
        }
    }

    #[cfg(any(windows, target_os = "linux"))]
    pub fn launch() -> Self {
        let prefs = crate::paths::current()
            .and_then(|p| Self::read(&p.config))
            .unwrap_or_else(|e| {
                eprintln!(
                    "Bridge settings unavailable, keeping all recordings and disabling backups. {e}"
                );
                Self {
                    backup_saves: false,
                    ..Self::default()
                }
            });
        let _ = ACTIVE.set(prefs.overlay);
        prefs
    }
    pub fn decode(bytes: &[u8]) -> Result<Self> {
        let value: Self = serde_json::from_slice(bytes)?;
        if !Archive::Runs.accepts(value.keep_runs) || !Archive::Saves.accepts(value.keep_saves) {
            return Err("Invalid Bridge retention limit".into());
        }
        if !(20..=100).contains(&value.overlay.opacity)
            || !(70..=150).contains(&value.overlay.scale)
        {
            return Err("Invalid overlay dimensions or opacity".into());
        }
        Ok(value)
    }

    pub fn read(dir: &Path) -> Result<Self> {
        match std::fs::read(dir.join("bridge.json")) {
            Ok(bytes) => Self::decode(&bytes),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e.into()),
        }
    }

    #[cfg(feature = "desktop")]
    pub fn write(self, dir: &Path) -> Result<()> {
        std::fs::create_dir_all(dir)?;
        #[cfg(all(feature = "buddy-plugin-ui", not(target_arch = "wasm32")))]
        let changed = Self::read(dir)?.keep_runs != self.keep_runs;
        crate::library::atomic(&dir.join("bridge.json"), &serde_json::to_vec(&self)?)?;
        #[cfg(all(feature = "buddy-plugin-ui", not(target_arch = "wasm32")))]
        if changed && dir == crate::paths::current()?.config {
            crate::peers::replica()?.request_cleanup()?;
        }
        Ok(())
    }

    #[cfg(any(windows, target_os = "linux", test))]
    pub fn attach(self, row: &mut crate::coach::Row) {
        let solo = ["hero_count", "game_session_size"]
            .iter()
            .all(|key| row.get(*key).and_then(|v| v.as_u64()) == Some(1));
        row.insert(
            "backup_enabled".into(),
            (self.backup_saves && (solo || row.contains_key("buddy_status"))).into(),
        );
        row.insert("keep_runs".into(), self.keep_runs.into());
        row.insert("keep_saves".into(), self.keep_saves.into());
    }
}

#[cfg(test)]
#[test]
fn limits_and_backup_require_valid_policy_and_solo() {
    let mut row = crate::coach::Row::new();
    let settings = Preferences {
        backup_saves: true,
        keep_runs: 20,
        keep_saves: 5,
        hide_overlay: false,
        screenshots: None,
        overlay: Overlay::default(),
    };
    settings.attach(&mut row);
    assert_eq!(row["backup_enabled"], false);
    row.insert("hero_count".into(), 1.into());
    row.insert("game_session_size".into(), 1.into());
    settings.attach(&mut row);
    assert_eq!(row["backup_enabled"], true);
    assert_eq!(row["keep_runs"], 20);
    assert_eq!(row["keep_saves"], 5);
    row.insert("game_session_size".into(), 2.into());
    settings.attach(&mut row);
    assert_eq!(row["backup_enabled"], false);
    assert!(Preferences::decode(br#"{"backup_saves":true,"keep_runs":1,"keep_saves":5}"#).is_err());
}

#[test]
fn fresh_profiles_back_up_solo_saves_and_respect_opt_out() {
    let tmp = crate::library::tests::Temp::new();
    let mut prefs = Preferences::read(&tmp.0).unwrap();
    assert!(prefs.backup_saves);
    prefs.backup_saves = false;
    std::fs::write(
        tmp.0.join("bridge.json"),
        serde_json::to_vec(&prefs).unwrap(),
    )
    .unwrap();
    assert!(!Preferences::read(&tmp.0).unwrap().backup_saves);
}

#[test]
fn fresh_renderer_depends_on_installed_layer_and_saved_choices_travel_unchanged() {
    assert_eq!(
        Preferences::for_install(true).overlay.output,
        Output::Vulkan
    );
    assert_eq!(
        Preferences::for_install(false).overlay.output,
        Output::Automatic
    );
    let mut prefs = Preferences::for_install(true);
    for output in [
        Output::Vulkan,
        Output::Gamescope,
        Output::Transparent,
        Output::Automatic,
    ] {
        prefs.overlay.output = output;
        let bytes = serde_json::to_vec(&prefs).unwrap();
        assert_eq!(Preferences::decode(&bytes).unwrap(), prefs);
    }
    let old = br#"{"backup_saves":true,"keep_runs":0,"keep_saves":0}"#;
    assert_eq!(
        Preferences::decode(old).unwrap().overlay.output,
        Output::Automatic
    );
}
