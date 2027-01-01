//! Windows' native HUD is a consumer, never the global hotkey owner.
//! Buddy gives each hosted plugin session a fresh, short-lived action mailbox.
use crate::hud::control::Control;
use serde::Deserialize;
use std::{
    collections::BTreeMap,
    io::Read,
    path::{Path, PathBuf},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

const MAX_FRAME: u64 = 4096;

fn default_enabled() -> bool {
    true
}

#[derive(Deserialize)]
struct Frame {
    version: u8,
    session: String,
    seq: u64,
    expires_unix_ms: u64,
    overlay_toggles: u64,
    mouse_toggles: u64,
    #[serde(default = "default_enabled")]
    enabled: bool,
    #[serde(default)]
    visible: Option<bool>,
    #[serde(default)]
    interactive: Option<bool>,
    #[serde(default)]
    foreground: Option<bool>,
}

#[derive(Deserialize)]
struct Settings {
    version: u8,
    #[serde(default = "default_enabled")]
    enabled: bool,
    #[serde(default)]
    appearance: BTreeMap<String, Appearance>,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(default)]
pub(super) struct Appearance {
    pub opacity: f32,
    pub scale_percent: u16,
    pub position: Option<[f32; 2]>,
}
impl Default for Appearance {
    fn default() -> Self {
        Self {
            opacity: 1.,
            scale_percent: 100,
            position: None,
        }
    }
}
impl Appearance {
    fn validated(mut self) -> Self {
        self.opacity = if self.opacity.is_finite() {
            self.opacity.clamp(0.35, 1.)
        } else {
            1.
        };
        self.scale_percent = self.scale_percent.clamp(60, 250);
        self.position = self.position.filter(|v| v.iter().all(|n| n.is_finite()));
        self
    }
}

fn read_json<T: serde::de::DeserializeOwned>(path: &Path) -> Option<T> {
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .ok()?
        .take(MAX_FRAME + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() as u64 > MAX_FRAME {
        return None;
    }
    serde_json::from_slice(&bytes).ok()
}

#[derive(Default)]
struct Cursor {
    last: Option<(u64, u64, u64)>,
    visible: Option<bool>,
    mouse: Option<bool>,
    enabled: Option<bool>,
}

impl Cursor {
    fn consume(
        &mut self,
        frame: &Frame,
        session: &str,
        now: u64,
        active: bool,
        base: Control,
    ) -> bool {
        if frame.version != 1
            || frame.session != session
            || frame.expires_unix_ms <= now
            || frame.expires_unix_ms.saturating_sub(now) > 10_000
            || (frame.seq == 0 && (frame.overlay_toggles != 0 || frame.mouse_toggles != 0))
        {
            return false;
        }
        let next = (frame.seq, frame.overlay_toggles, frame.mouse_toggles);
        let (seq, overlay, mouse) = self.last.unwrap_or((0, 0, 0));
        if next.0 < seq || next.1 < overlay || next.2 < mouse {
            return false;
        }
        // A heartbeat may refresh the expiry without incrementing its counters.
        if self.last.is_some() && next.0 == seq && (next.1 != overlay || next.2 != mouse) {
            return false;
        }
        self.last = Some(next);
        self.enabled = Some(frame.enabled);
        // Never replay an action while another desktop window is focused.
        // Consume its counters so returning to the game cannot replay it.
        if let (Some(visible), Some(interactive)) = (frame.visible, frame.interactive) {
            self.visible = Some(visible);
            self.mouse =
                Some(interactive && frame.foreground.unwrap_or(true) && active && frame.enabled);
        } else if active && frame.enabled {
            if (next.1 - overlay) % 2 == 1 {
                self.visible = Some(!self.visible.unwrap_or(base.visible));
            }
            if (next.2 - mouse) % 2 == 1 {
                let interactive = !self.mouse.unwrap_or(base.mouse);
                self.mouse = Some(interactive);
                if interactive {
                    self.visible = Some(true);
                }
            }
        }
        true
    }

    fn resolve(
        &self,
        mut base: Control,
        settings: Option<bool>,
        active: bool,
        fresh: bool,
    ) -> Control {
        let enabled = settings.unwrap_or(true) && self.enabled.unwrap_or(true);
        base.visible = enabled && self.visible.unwrap_or(base.visible);
        // Release input immediately when focus or the host's lease is lost.
        base.mouse = enabled && base.visible && active && fresh && self.mouse.unwrap_or(base.mouse);
        base
    }
}

pub(super) struct Client {
    actions: PathBuf,
    settings: Option<PathBuf>,
    session: String,
    cursor: Cursor,
    status: Option<PathBuf>,
    reported: Option<(Instant, &'static str)>,
    pub(super) appearance: Appearance,
}

impl Client {
    pub(super) fn from_env() -> Option<Self> {
        let actions = PathBuf::from(std::env::var_os("BUDDY_OVERLAY_ACTIONS_V1")?);
        let session = std::env::var("BUDDY_OVERLAY_SESSION_V1").ok()?;
        if !actions.is_absolute() || session.is_empty() || session.len() > 256 {
            return None;
        }
        let settings = std::env::var_os("BUDDY_OVERLAY_SETTINGS_V1")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute());
        Some(Self {
            actions: actions.clone(),
            settings,
            session,
            cursor: Cursor::default(),
            status: std::env::var_os("BUDDY_OVERLAY_STATUS_V1")
                .map(PathBuf::from)
                .filter(|p| {
                    p.is_absolute()
                        && p.parent() == actions.parent()
                        && p.file_name().is_some_and(|n| n == "status.json")
                }),
            reported: None,
            appearance: Appearance::default(),
        })
    }

    pub(super) fn report(&mut self, state: &'static str, detail: &'static str) {
        let Some(path) = self.status.as_ref() else {
            return;
        };
        let tick = Instant::now();
        if self.reported.is_some_and(|(at, previous)| {
            previous == state && tick.duration_since(at) < Duration::from_secs(1)
        }) {
            return;
        }
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64;
        let data = serde_json::json!({"version":1,"session":self.session,"seq":self.cursor.last.map_or(0, |v| v.0),"updated_unix_ms":now,"state":state,"renderer":"native","detail":detail});
        if let Ok(bytes) = serde_json::to_vec(&data) {
            if crate::library::atomic(path, &bytes).is_ok() {
                self.reported = Some((tick, state));
            }
        }
    }

    pub(super) fn apply(&mut self, base: Control, active: bool) -> Control {
        let mut base = base;
        // A hosted Windows session negotiates only the native renderer.
        base.vulkan = false;
        base.gamescope = Some(false);
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64;
        let settings = self
            .settings
            .as_deref()
            .and_then(read_json::<Settings>)
            .filter(|s| s.version == 1);
        self.appearance = settings
            .as_ref()
            .and_then(|s| s.appearance.get("ravenswatch"))
            .copied()
            .unwrap_or_default()
            .validated();
        base.opacity = (self.appearance.opacity * 100.).round() as u8;
        let settings = settings.map(|s| s.enabled);
        let fresh = read_json::<Frame>(&self.actions).is_some_and(|frame| {
            // Disabled global settings cannot be overridden by an in-flight action.
            self.cursor.consume(
                &frame,
                &self.session,
                now,
                active && settings != Some(false),
                base,
            )
        });
        self.cursor.resolve(base, settings, active, fresh)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(seq: u64, overlay: u64, mouse: u64) -> Frame {
        Frame {
            version: 1,
            session: "native-window".into(),
            seq,
            expires_unix_ms: 1000,
            overlay_toggles: overlay,
            mouse_toggles: mouse,
            enabled: true,
            visible: None,
            interactive: None,
            foreground: None,
        }
    }

    #[test]
    fn applies_counter_deltas_once_and_preserves_base_rendering() {
        let mut c = Cursor::default();
        let base = Control {
            opacity: 73,
            ..Default::default()
        };
        let use_frame = |c: &mut Cursor, frame: Frame| {
            assert!(c.consume(&frame, "native-window", 100, true, base));
            c.resolve(base, None, true, true)
        };
        assert_eq!(use_frame(&mut c, frame(0, 0, 0)), base);
        assert!(!use_frame(&mut c, frame(1, 1, 0)).visible);
        assert!(!use_frame(&mut c, frame(1, 1, 0)).visible);
        assert!(!use_frame(&mut c, frame(3, 3, 0)).visible); // two more: unchanged
        let interactive = use_frame(&mut c, frame(4, 3, 1));
        assert!(interactive.visible && interactive.mouse);
        assert_eq!(interactive.opacity, 73);
        assert!(!c.resolve(base, None, false, true).mouse);
        assert!(!c.resolve(base, None, true, false).mouse);
        let off = c.resolve(base, Some(false), true, true);
        assert!(!off.visible && !off.mouse);
        assert!(c.resolve(base, Some(true), true, true).visible);
        assert!(!use_frame(&mut c, frame(5, 3, 2)).mouse);
    }

    #[test]
    fn ignores_old_expired_wrong_session_and_background_actions() {
        let mut c = Cursor::default();
        let base = Control::default();
        assert!(c.consume(&frame(0, 0, 0), "native-window", 100, true, base));
        assert!(!c.consume(&frame(1, 1, 0), "other", 100, true, base));
        assert!(!c.consume(&frame(1, 1, 0), "native-window", 1000, true, base));
        assert!(c.consume(&frame(1, 1, 0), "native-window", 100, false, base));
        assert!(c.consume(&frame(1, 1, 0), "native-window", 100, true, base));
        assert!(c.resolve(base, None, true, true).visible); // no delayed replay
        assert!(!c.consume(&frame(1, 2, 0), "native-window", 100, true, base));
        assert!(!c.consume(&frame(0, 0, 0), "native-window", 100, true, base));
        assert!(!c.consume(&frame(2, 0, 0), "native-window", 100, true, base));
        let mut disabled = frame(2, 1, 0);
        disabled.enabled = false;
        assert!(c.consume(&disabled, "native-window", 100, true, base));
        assert!(!c.resolve(base, None, true, true).visible);
    }

    #[test]
    fn real_mailbox_updates_native_controls_and_rejects_stale_frames() {
        let dir = crate::library::tests::Temp::new();
        let actions = dir.0.join("actions.json");
        let settings = dir.0.join("settings.json");
        let mut client = Client {
            actions: actions.clone(),
            settings: Some(settings.clone()),
            session: "native-window".into(),
            cursor: Cursor::default(),
            status: Some(dir.0.join("status.json")),
            reported: None,
            appearance: Appearance::default(),
        };
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_millis() as u64;
        let frame = |seq: u64, overlay: u64, mouse: u64, expires: u64| {
            std::fs::write(
                &actions,
                serde_json::to_vec(&serde_json::json!({
                    "version":1, "session":"native-window", "seq":seq,
                    "expires_unix_ms":expires, "overlay_toggles":overlay, "mouse_toggles":mouse,
                    "enabled":true
                }))
                .unwrap(),
            )
            .unwrap();
        };
        let base = Control {
            opacity: 61,
            vulkan: true,
            ..Default::default()
        };
        frame(0, 0, 0, now + 5000);
        client.report("waiting", "Waiting for game data");
        let status: serde_json::Value = read_json(client.status.as_ref().unwrap()).unwrap();
        assert_eq!(status["session"], "native-window");
        assert_eq!(status["state"], "waiting");
        assert_eq!(status["renderer"], "native");
        assert!(client.apply(base, true).visible);
        frame(1, 1, 0, now + 5000);
        assert!(!client.apply(base, true).visible);
        frame(2, 1, 1, now + 5000);
        let control = client.apply(base, true);
        assert!(control.visible && control.mouse && !control.vulkan);
        assert_eq!(control.opacity, 100);
        std::fs::write(&settings, br#"{"version":1,"appearance":{"ravenswatch":{"opacity":0.55,"scale_percent":180,"position":[80,90]}}}"#).unwrap();
        assert_eq!(client.apply(base, true).opacity, 55);
        assert_eq!(client.appearance.scale_percent, 180);
        assert_eq!(client.appearance.position, Some([80., 90.]));
        std::fs::write(&settings, b"{\"version\":1,\"enabled\":false}").unwrap();
        assert!(!client.apply(base, true).visible);
        std::fs::write(&settings, b"{\"version\":1,\"enabled\":true}").unwrap();
        frame(3, 1, 1, now - 1);
        assert!(!client.apply(base, true).mouse);
        frame(3, 2, 1, now + 60_000); // not a short-lived host lease
        assert!(client.apply(base, true).visible);
        frame(3, 2, 1, now + 5000);
        assert!(!client.apply(base, true).visible);
    }

    #[test]
    fn absolute_actions_recover_from_renderer_restart_without_replay() {
        let mut c = Cursor::default();
        let mut f = frame(3, 2, 1);
        f.visible = Some(false);
        f.interactive = Some(false);
        f.foreground = Some(true);
        let base = Control::default();
        assert!(c.consume(&f, "native-window", 100, true, base));
        assert!(!c.resolve(base, None, true, true).visible);
        f.seq = 4;
        f.visible = Some(true);
        f.interactive = Some(true);
        assert!(c.consume(&f, "native-window", 100, true, base));
        assert!(c.resolve(base, None, true, true).mouse);
        f.seq = 5;
        f.foreground = Some(false);
        assert!(c.consume(&f, "native-window", 100, false, base));
        assert!(!c.resolve(base, None, true, true).mouse);
        assert!(c.resolve(base, None, true, true).visible);
    }

    #[test]
    fn bounded_json_reads_ignore_partial_and_oversized_files() {
        let dir = crate::library::tests::Temp::new();
        let path = dir.0.join("actions.json");
        std::fs::write(&path, b"{").unwrap();
        assert!(read_json::<Frame>(&path).is_none());
        std::fs::write(&path, vec![b' '; (MAX_FRAME + 1) as usize]).unwrap();
        assert!(read_json::<Frame>(&path).is_none());
    }
}
