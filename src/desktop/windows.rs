//! Windows desktop and portable viewers can start the existing Bridge without
//! needing the Setup shortcut. The recorder outlives the viewer.
use super::*;
use crate::hud::windows::Output;
use std::{
    io::Read,
    os::windows::process::CommandExt,
    path::Path,
    process::{Command, Stdio},
};

struct Detected {
    game: PathBuf,
    executable: PathBuf,
    support: Option<crate::bridge::compatibility::Support>,
    summaries: Vec<String>,
}

fn recent(log: &str) -> Vec<String> {
    let mut runs = Vec::new();
    let mut start = None;
    for line in log.lines() {
        let Some((prefix, entry)) = line.split_once("[RavenswatchOverlay] [buddy] ") else {
            continue;
        };
        if entry.ends_with(" gameplay:ACTIVITY_START") {
            start = prefix
                .get(1..20)
                .and_then(|s| chrono::NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M:%S").ok());
        } else if let Some(summary) = entry.strip_prefix("session enemy damage ")
            && let Some(when) = start.take()
        {
            let damage: f64 = summary
                .split_whitespace()
                .filter_map(|s| s.split_once('=')?.1.parse::<f64>().ok())
                .filter(|n| n.is_finite() && *n >= 0.)
                .sum();
            let date = when.format("%Y-%m-%d  %H:%M");
            runs.push(if damage > 0. {
                format!("{date}   ·   {damage:.0} damage by source")
            } else {
                format!("{date}   ·   No damage breakdown")
            });
        }
    }
    runs
}

fn summaries(game: &Path) -> Vec<String> {
    let mut summaries = vec![];
    for file in ["_log.txt", "_log.prev.txt"] {
        let mut data = vec![];
        if let Ok(log) = std::fs::File::open(game.join("mods").join(file))
            && log.take(8 << 20).read_to_end(&mut data).is_ok()
        {
            summaries.extend(recent(&String::from_utf8_lossy(&data)).into_iter().rev());
        }
    }
    summaries
}

fn detect() -> Result<Detected> {
    let game = crate::steam::windows_game(None)?;
    use crate::bridge::compatibility::detect as support;
    Ok(Detected {
        support: support(&game.join("Ravenswatch.exe")).ok(),
        summaries: summaries(&game),
        executable: game.join("Ravenswatch.exe").canonicalize()?,
        game,
    })
}

// A viewer may outlive several game windows. Make at most one automatic
// attempt for each actual game window/process; manual retry remains available.
#[derive(Default)]
struct AutoAttach {
    attempted: Option<(usize, u32)>,
}

impl AutoAttach {
    fn ready(&mut self, game: Option<(usize, u32)>, idle: bool) -> bool {
        let Some(game) = game else {
            self.attempted = None;
            return false;
        };
        if !idle || self.attempted == Some(game) {
            return false;
        }
        self.attempted = Some(game);
        true
    }
}

fn window_identity(executable: &Path) -> Option<(usize, u32)> {
    let window = crate::hud::windows::find_game(executable)?;
    let mut pid = 0;
    unsafe {
        windows_sys::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId(window, &mut pid);
    }
    (pid != 0).then_some((window as usize, pid))
}

enum Update {
    Status(Output),
    Found(std::result::Result<Detected, String>),
    End(String),
}

pub(super) struct Integration {
    send: mpsc::Sender<Update>,
    receive: mpsc::Receiver<Update>,
    detected: Option<std::result::Result<Detected, String>>,
    busy: bool,
    output: Output,
    automatic: AutoAttach,
    auto_enabled: bool,
    status_seen: bool,
}

impl Integration {
    pub(super) fn idle() -> Self {
        let (send, receive) = mpsc::channel();
        Self {
            send,
            receive,
            detected: None,
            busy: false,
            output: Output::Idle,
            automatic: AutoAttach::default(),
            auto_enabled: false,
            status_seen: false,
        }
    }

    pub fn new() -> Self {
        let mut this = Self::idle();
        // Explicit imported/shared recording views and standalone viewers
        // retain their existing read-only/manual semantics.
        this.auto_enabled = std::env::args_os()
            .nth(1)
            .is_some_and(|arg| arg == "--buddy-plugin-ui")
            && std::env::args_os().nth(2).is_none();
        let poll = this.send.clone();
        std::thread::spawn(move || {
            while poll
                .send(Update::Status(crate::hud::windows::output()))
                .is_ok()
            {
                std::thread::sleep(Duration::from_millis(650));
            }
        });
        this.search();
        this
    }

    fn search(&mut self) {
        self.detected = None;
        let send = self.send.clone();
        std::thread::spawn(move || {
            let _ = send.send(Update::Found(detect().map_err(|e| e.to_string())));
        });
    }

    pub fn poll(&mut self) -> Option<String> {
        loop {
            match self.receive.try_recv().ok()? {
                Update::Status(output) => {
                    self.output = output;
                    self.status_seen = true;
                    self.auto_attach();
                    continue;
                }
                Update::Found(result) => {
                    self.detected = Some(result);
                    self.auto_attach();
                }
                Update::End(text) => {
                    self.busy = false;
                    self.search();
                    return Some(text);
                }
            }
        }
    }

    fn auto_attach(&mut self) {
        use crate::bridge::compatibility::Support;
        if !self.auto_enabled || !self.status_seen {
            return;
        }
        let Some(Ok(info)) = &self.detected else {
            return;
        };
        if !matches!(info.support, Some(Support::Full | Support::Limited(_))) {
            return;
        }
        let game = window_identity(&info.executable);
        // Never start or restart the actual game automatically. The native
        // recorder acquires its existing launch/capture/HUD leases itself.
        if self
            .automatic
            .ready(game, self.output == Output::Idle && !self.busy)
        {
            self.start("native", info.game.clone());
        }
    }

    fn start(&mut self, mode: &'static str, game: PathBuf) {
        self.busy = true;
        let send = self.send.clone();
        std::thread::spawn(move || {
            let message = match launch(mode, game) {
                Ok(()) => "HUD session closed".into(),
                Err(error) => error.to_string(),
            };
            let _ = send.send(Update::End(message));
        });
    }

    pub fn panel(&mut self, ui: &mut egui::Ui, compact: bool) {
        self.controls(ui, compact, false);
    }

    pub fn controls(&mut self, ui: &mut egui::Ui, compact: bool, ru: bool) {
        use egui::{Color32, Label, RichText};
        let tr = move |en, rus| if ru { rus } else { en };
        let Some(Ok(info)) = &self.detected else {
            if let Some(Err(error)) = &self.detected {
                ui.label(error);
                if ui.button("Scan Steam again").clicked() {
                    self.search();
                }
            } else {
                ui.spinner();
            }
            return;
        };
        let game = info.game.clone();
        let mut mode = None;
        let amber = Color32::from_rgb(240, 191, 107);
        let mint = Color32::from_rgb(108, 217, 180);
        let (color, state) = match self.output {
            Output::Idle if self.busy => (amber, tr("Waiting for game", "Ожидание игры")),
            Output::Idle => (Color32::GRAY, tr("Not running", "Не запущен")),
            Output::Legacy => (amber, tr("Earlier HUD active", "Старый HUD активен")),
            Output::Waiting => (amber, tr("Waiting for data", "Ожидание данных")),
            Output::Hidden => (Color32::GRAY, tr("Hidden", "Скрыт")),
            Output::Window => (mint, tr("Win32 window", "Окно Win32")),
            Output::Mouse => (mint, tr("Win32 · drag enabled", "Win32 · перемещение")),
            Output::Vulkan => (mint, "Vulkan"),
            Output::Fallback => (
                amber,
                tr("Win32 · waiting for Vulkan", "Win32 · ожидание Vulkan"),
            ),
        };
        ui.horizontal(|ui| {
            ui.strong("HUD");
            ui.add(Label::new(RichText::new(format!("●  {state}")).color(color)).truncate())
                .on_hover_text(game.display().to_string());
        });
        ui.allocate_ui(egui::vec2(ui.available_width(), 52.), |ui| {
            if self.output == Output::Idle {
                use crate::bridge::compatibility::Support;
                if info.support.is_none() {
                    ui.colored_label(
                        amber,
                        tr(
                            "Cannot read Ravenswatch.exe. Check the game folder.",
                            "Не удалось прочитать Ravenswatch.exe. Проверь папку игры.",
                        ),
                    );
                } else if info.support == Some(Support::Unknown) {
                    ui.colored_label(
                        amber,
                        tr(
                            "Unsupported Ravenswatch build. Update Buddy to record.",
                            "Неподдерживаемая версия Ravenswatch. Обнови Buddy для записи.",
                        ),
                    );
                } else {
                    if matches!(info.support, Some(Support::Limited(_))) {
                        ui.colored_label(
                            amber,
                            tr(
                                "Recording and stats only. Advice and automatic backups paused.",
                                "Только запись и статистика. Подсказки и автокопии отключены.",
                            ),
                        );
                    }
                    ui.horizontal_wrapped(|ui| {
                        if ui
                            .add_enabled(
                                !self.busy,
                                egui::Button::new(tr(
                                    "Launch Ravenswatch",
                                    "Запустить Ravenswatch",
                                )),
                            )
                            .on_hover_text(tr(
                                "Open Ravenswatch through Steam with Buddy Bridge",
                                "Открыть Ravenswatch через Steam вместе с Buddy Bridge",
                            ))
                            .clicked()
                        {
                            mode = Some("launch");
                        }
                        if ui
                            .add_enabled(
                                !self.busy,
                                egui::Button::new(tr("Start Bridge", "Запустить Bridge")),
                            )
                            .on_hover_text(tr(
                                "Attach Buddy Bridge to an open or upcoming game",
                                "Подключить Buddy Bridge к запущенной или запускаемой игре",
                            ))
                            .clicked()
                        {
                            mode = Some("native");
                        }
                    });
                    ui.small(tr(
                        "Waits up to 2 min for the game window.",
                        "Ждёт окно игры до 2 мин.",
                    ));
                }
            } else if self.output == Output::Fallback {
                ui.small(tr(
                    "Vulkan requires a Vulkan game session.",
                    "Для Vulkan нужен запуск игры в этом режиме.",
                ));
            }
        });
        if !info.summaries.is_empty() && !compact {
            ui.collapsing(tr("Recent logs", "Последние логи"), |ui| {
                for line in info.summaries.iter().take(6) {
                    ui.small(line);
                }
            });
        }
        if let Some(mode) = mode {
            self.start(mode, game);
        }
    }
}

fn launch(mode: &str, game: PathBuf) -> Result<()> {
    let paths = crate::paths::current()?;
    std::fs::create_dir_all(&paths.logs)?;
    let path = paths.logs.join("desktop-bridge.log");
    let log = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)?;
    let status = Command::new(std::env::current_exe()?)
        .args(["--rw-record", mode])
        .arg(game)
        .creation_flags(0x08000000) // CREATE_NO_WINDOW
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(log)
        .status()?;
    if !status.success() {
        return Err(format!("Bridge stopped. See {}", path.display()).into());
    }
    Ok(())
}

#[test]
fn log_summaries_only_pair_observed_boundaries() {
    let log = "[2026-12-23 01:09:12.398 3df7 9984] [RavenswatchOverlay] [buddy] 24 gameplay:ACTIVITY_START\n\
               [2026-12-23 01:21:31.833 3df7 9984] [RavenswatchOverlay] [buddy] session enemy damage attack=4938.54 other=227.89 power=1424.76 special=841.58 scenery 0 unknown 0";
    assert_eq!(
        recent(log),
        ["2026-12-23  01:09   ·   7433 damage by source"]
    );
    assert!(recent(log.lines().next().unwrap()).is_empty());
}

#[test]
fn automatic_attach_waits_for_a_game_and_does_not_duplicate_a_recorder() {
    let mut automatic = AutoAttach::default();
    assert!(!automatic.ready(None, true));
    assert!(!automatic.ready(Some((42, 100)), false));
    assert!(automatic.ready(Some((42, 100)), true));
    assert!(!automatic.ready(Some((42, 100)), true));
    // A failed attempt can still be retried manually. A new process/window
    // must not inherit the previous automatic attempt.
    assert!(automatic.ready(Some((42, 200)), true));
    assert!(!automatic.ready(Some((42, 200)), true));
    assert!(!automatic.ready(None, true));
    assert!(automatic.ready(Some((42, 200)), true));
}
