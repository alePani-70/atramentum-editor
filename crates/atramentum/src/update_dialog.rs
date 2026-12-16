//! UI for in-app updates: scheduling checks, the "Software Update" dialog,
//! the "Restart to update" button and the restart. Logic lives in `updater.rs`.
//!
//! Updates found by the automatic check are downloaded and installed quietly
//! (unless `auto_install` is off); the only thing shown is the button in the
//! menu bar once a restart is all that's left to do.

use crate::app::{AtramentumApp, ToastKind};
use crate::updater::{self, Event, Release, Staged};
use eframe::egui;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Delay before the automatic startup check, so it never competes with
/// session restore.
const STARTUP_DELAY: Duration = Duration::from_secs(5);
/// How often a long-running editor looks whether the daily check is due.
const RECHECK_INTERVAL: Duration = Duration::from_secs(60 * 60);

pub enum Phase {
    Idle,
    Checking,
    Available(Release),
    Downloading {
        release: Release,
        done: u64,
        total: u64,
    },
    /// Downloaded, but replacing the exe needs administrator rights, so wait
    /// for the user to ask for it.
    Ready(Staged),
    Installing(semver::Version),
    /// The exe on disk is the new version; only a restart is missing.
    Installed(semver::Version),
    Failed {
        release: Release,
        error: String,
    },
}

pub struct UpdateState {
    pub phase: Phase,
    pub dialog_open: bool,
    /// Set when restarting into the new version: `on_exit` relaunches.
    pub restart: bool,
    /// The current download wasn't started by the user: don't open dialogs.
    quiet: bool,
    /// Close and relaunch as soon as the install finishes.
    restart_when_installed: bool,
    tx: Sender<Event>,
    rx: Receiver<Event>,
    cancel: Arc<AtomicBool>,
    next_auto_check: Instant,
    can_install: Option<bool>,
    notes_cache: egui_commonmark::CommonMarkCache,
}

impl Default for UpdateState {
    fn default() -> Self {
        let (tx, rx) = mpsc::channel();
        Self {
            phase: Phase::Idle,
            dialog_open: false,
            restart: false,
            quiet: false,
            restart_when_installed: false,
            tx,
            rx,
            cancel: Arc::new(AtomicBool::new(false)),
            next_auto_check: Instant::now() + STARTUP_DELAY,
            can_install: None,
            notes_cache: Default::default(),
        }
    }
}

impl AtramentumApp {
    /// Help → Check for Updates…
    pub fn check_for_updates_manual(&mut self, ctx: &egui::Context) {
        match self.update.phase {
            Phase::Idle | Phase::Failed { .. } => self.start_update_check(ctx, true),
            Phase::Checking => {}
            // Something is already on offer or in progress: just show it.
            _ => self.update.dialog_open = true,
        }
    }

    fn start_update_check(&mut self, ctx: &egui::Context, manual: bool) {
        self.update.phase = Phase::Checking;
        // A manual check deliberately ignores the skipped version.
        let skipped = if manual {
            None
        } else {
            self.config.settings.update.skipped_version.clone()
        };
        if manual {
            self.set_status("Checking for updates...");
        }
        updater::spawn_check(manual, skipped, self.update.tx.clone(), ctx.clone());
    }

    fn start_update_download(&mut self, ctx: &egui::Context, release: Release, quiet: bool) {
        self.update.quiet = quiet;
        self.update.cancel = Arc::new(AtomicBool::new(false));
        let total = release.zip.as_ref().map_or(0, |z| z.size);
        updater::spawn_download(
            release.clone(),
            Arc::clone(&self.update.cancel),
            self.update.tx.clone(),
            ctx.clone(),
        );
        self.update.phase = Phase::Downloading {
            release,
            done: 0,
            total,
        };
    }

    fn start_update_install(&mut self, ctx: &egui::Context, staged: Staged, restart: bool) {
        self.update.restart_when_installed = restart;
        self.update.phase = Phase::Installing(staged.release.version.clone());
        updater::spawn_install(staged, self.update.tx.clone(), ctx.clone());
    }

    /// Restart into the new version, installing it first if that still needs
    /// the user's permission.
    fn restart_to_update(&mut self, ctx: &egui::Context) {
        match &self.update.phase {
            Phase::Ready(staged) => {
                let staged = staged.clone();
                self.start_update_install(ctx, staged, true);
            }
            Phase::Installed(_) => {
                self.update.restart = true;
                self.update.dialog_open = false;
                // Goes through the normal close flow (save prompts, session
                // save); on_exit relaunches.
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            _ => {}
        }
    }

    fn can_install_updates_directly(&mut self) -> bool {
        *self
            .update
            .can_install
            .get_or_insert_with(updater::can_write_install_dir)
    }

    /// "Restart to update" at the right end of the menu bar, shown while an
    /// update is waiting for a restart.
    pub fn update_button(&mut self, ui: &mut egui::Ui) {
        let (version, hint) = match &self.update.phase {
            Phase::Ready(staged) => (
                &staged.release.version,
                if cfg!(target_os = "macos") {
                    "macOS will ask for permission to update the app folder."
                } else {
                    "Windows will ask for permission to update the program folder."
                },
            ),
            Phase::Installed(version) => (
                version,
                "Your files will be reopened. Or just keep working: the new \
                 version is used the next time you start Atramentum.",
            ),
            _ => return,
        };
        let hint = format!("Atramentum {version} is ready. {hint}");
        let accent = self.theme_manager.active_theme().accent_color();
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let text = egui::RichText::new("Restart to update")
                .color(accent)
                .strong();
            if ui.button(text).on_hover_text(hint).clicked() {
                let ctx = ui.ctx().clone();
                self.restart_to_update(&ctx);
            }
        });
    }

    /// Per-frame: schedule the automatic check and drain worker events.
    pub fn poll_updates(&mut self, ctx: &egui::Context) {
        if self.config.settings.update.auto_check {
            let now = Instant::now();
            if now >= self.update.next_auto_check {
                self.update.next_auto_check = now + RECHECK_INTERVAL;
                let settings = &self.config.settings.update;
                let due = updater::auto_check_due(settings.last_check_unix, updater::now_unix())
                    || updater::is_pending(
                        settings.pending_version.as_deref(),
                        &updater::current_version(),
                    );
                if due && matches!(self.update.phase, Phase::Idle) {
                    self.start_update_check(ctx, false);
                }
            }
            ctx.request_repaint_after(self.update.next_auto_check - now);
        }

        while let Ok(event) = self.update.rx.try_recv() {
            self.handle_update_event(ctx, event);
        }
    }

    fn handle_update_event(&mut self, ctx: &egui::Context, event: Event) {
        match event {
            Event::Checked { manual, result } => {
                if result.is_ok() {
                    self.config.settings.update.last_check_unix = updater::now_unix();
                    self.config.save();
                }
                match result {
                    Ok(Some(release))
                        if !manual
                            && self.config.settings.update.auto_install
                            && release.installable() =>
                    {
                        self.start_update_download(ctx, release, true);
                    }
                    Ok(Some(release)) => {
                        self.update.phase = Phase::Available(release);
                        self.update.dialog_open = true;
                    }
                    Ok(None) => {
                        self.update.phase = Phase::Idle;
                        if manual {
                            self.show_toast(
                                format!(
                                    "You're on the latest version ({})",
                                    updater::current_version()
                                ),
                                ToastKind::Success,
                            );
                            self.set_status("No updates available");
                        }
                    }
                    Err(e) => {
                        self.update.phase = Phase::Idle;
                        if manual {
                            self.show_toast("Update check failed", ToastKind::Error);
                            self.set_status(&format!("Update check failed: {e}"));
                        }
                    }
                }
            }
            Event::Progress { done: d, total: t } => {
                if let Phase::Downloading { done, total, .. } = &mut self.update.phase {
                    *done = d;
                    if t > 0 {
                        *total = t;
                    }
                }
            }
            Event::Downloaded(result) => {
                let Phase::Downloading { release, .. } =
                    std::mem::replace(&mut self.update.phase, Phase::Idle)
                else {
                    return;
                };
                match result {
                    Ok(staged) if self.can_install_updates_directly() => {
                        self.start_update_install(ctx, staged, false);
                    }
                    Ok(staged) => {
                        let version = staged.release.version.to_string();
                        self.update.phase = Phase::Ready(staged);
                        if self.config.settings.update.pending_version.as_ref() != Some(&version) {
                            self.config.settings.update.pending_version = Some(version);
                            self.config.save();
                        }
                        self.announce_update_ready();
                    }
                    Err(e) if e == updater::CANCELLED => {
                        self.update.phase = Phase::Available(release);
                        self.set_status("Update download cancelled");
                    }
                    Err(error) => self.update_failed(release, error),
                }
            }
            Event::Installed { staged, result } => {
                let restart = std::mem::take(&mut self.update.restart_when_installed);
                match result {
                    Ok(()) => {
                        self.update.phase = Phase::Installed(staged.release.version);
                        if restart {
                            self.restart_to_update(ctx);
                        } else {
                            self.announce_update_ready();
                        }
                    }
                    Err(e) if e == updater::CANCELLED => {
                        self.update.phase = Phase::Ready(staged);
                        self.update.dialog_open = false;
                        self.show_toast(
                            "Update not installed: permission was declined",
                            ToastKind::Warning,
                        );
                    }
                    Err(error) => {
                        // The user is waiting if they asked for the restart.
                        self.update.quiet &= !restart;
                        self.update_failed(staged.release, error);
                    }
                }
            }
        }
    }

    fn announce_update_ready(&mut self) {
        if self.update.quiet {
            // The button in the menu bar is enough.
            self.set_status("Update ready: restart Atramentum to use it");
        } else {
            self.update.dialog_open = true;
        }
    }

    fn update_failed(&mut self, release: Release, error: String) {
        if self.update.quiet && !self.update.dialog_open {
            // Already logged. Back to idle, so a later automatic or manual
            // check tries again.
            self.update.phase = Phase::Idle;
        } else {
            self.update.phase = Phase::Failed { release, error };
            self.update.dialog_open = true;
        }
    }

    /// Render the update dialog, if open.
    pub fn update_dialog(&mut self, ctx: &egui::Context) {
        if !self.update.dialog_open {
            return;
        }
        let can_write = self.can_install_updates_directly();
        let current = updater::current_version();

        enum Action {
            None,
            Close,
            Download(Release),
            Skip(String),
            Cancel,
            Restart,
            OpenPage(String),
        }
        let mut action = Action::None;
        let mut open = true;

        egui::Window::new("Software Update")
            .collapsible(false)
            .resizable(false)
            .default_width(460.0)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .open(&mut open)
            .show(ctx, |ui| match &self.update.phase {
                Phase::Available(release) => {
                    ui.label(
                        egui::RichText::new(format!(
                            "Atramentum {} is available - you have {}.",
                            release.version, current
                        ))
                        .strong(),
                    );
                    if !release.notes.trim().is_empty() {
                        ui.add_space(8.0);
                        egui::ScrollArea::vertical()
                            .max_height(300.0)
                            .auto_shrink([false, true])
                            .show(ui, |ui| {
                                egui_commonmark::CommonMarkViewer::new("update_release_notes")
                                    .show(ui, &mut self.update.notes_cache, &release.notes);
                            });
                    }
                    let installable = release.installable();
                    if !installable {
                        ui.add_space(8.0);
                        ui.label(
                            "This release can't be installed automatically. \
                             Download it from GitHub.",
                        );
                    } else if !can_write {
                        ui.add_space(8.0);
                        ui.label(
                            "Windows will ask for permission before the program \
                             folder is updated.",
                        );
                    }
                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        if installable {
                            if ui.button("Update now").clicked() {
                                action = Action::Download(release.clone());
                            }
                        } else if ui.button("Open download page").clicked() {
                            action = Action::OpenPage(release.html_url.clone());
                        }
                        if ui.button("Later").clicked() {
                            action = Action::Close;
                        }
                        if ui.button("Skip this version").clicked() {
                            action = Action::Skip(release.version.to_string());
                        }
                        ui.hyperlink_to("View on GitHub", &release.html_url);
                    });
                }
                Phase::Downloading {
                    release,
                    done,
                    total,
                } => {
                    ui.label(format!("Downloading Atramentum {}...", release.version));
                    ui.add_space(8.0);
                    let frac = if *total > 0 {
                        (*done as f32 / *total as f32).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    ui.add(egui::ProgressBar::new(frac).text(format!(
                        "{:.1} / {:.1} MB",
                        mb(*done),
                        mb(*total)
                    )));
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.button("Cancel").clicked() {
                            action = Action::Cancel;
                        }
                        if ui.button("Hide").clicked() {
                            action = Action::Close;
                        }
                    });
                }
                Phase::Installing(version) => {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(format!("Installing Atramentum {version}..."));
                    });
                    if !can_write {
                        ui.label("Answer the Windows permission prompt to continue.");
                    }
                }
                Phase::Ready(Staged {
                    release: Release { version, .. },
                    ..
                })
                | Phase::Installed(version) => {
                    ui.label(
                        egui::RichText::new(format!("Atramentum {version} is ready.")).strong(),
                    );
                    ui.label(
                        "Restart the editor to use it. Your files will be reopened, \
                         and you'll be asked to save any unsaved changes first.",
                    );
                    if matches!(self.update.phase, Phase::Ready(_)) {
                        ui.label("Windows will ask for permission to update the program folder.");
                    }
                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        if ui.button("Restart now").clicked() {
                            action = Action::Restart;
                        }
                        if ui.button("Later").clicked() {
                            action = Action::Close;
                        }
                    });
                }
                Phase::Failed { release, error } => {
                    ui.label(egui::RichText::new("The update failed.").strong());
                    ui.label(error);
                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        if ui.button("Retry").clicked() {
                            action = Action::Download(release.clone());
                        }
                        if ui.button("Open download page").clicked() {
                            action = Action::OpenPage(release.html_url.clone());
                        }
                        if ui.button("Close").clicked() {
                            action = Action::Close;
                        }
                    });
                }
                Phase::Idle | Phase::Checking => action = Action::Close,
            });

        if !open {
            action = Action::Close;
        }
        match action {
            Action::None => {}
            Action::Close => {
                self.update.dialog_open = false;
                if let Phase::Failed { release, .. } = &self.update.phase {
                    self.update.phase = Phase::Available(release.clone());
                }
            }
            Action::Download(release) => self.start_update_download(ctx, release, false),
            Action::Skip(version) => {
                self.config.settings.update.skipped_version = Some(version);
                self.config.save();
                self.update.phase = Phase::Idle;
                self.update.dialog_open = false;
            }
            Action::Cancel => self.update.cancel.store(true, Ordering::Relaxed),
            Action::Restart => self.restart_to_update(ctx),
            Action::OpenPage(url) => {
                ctx.open_url(egui::OpenUrl::new_tab(url));
                self.update.dialog_open = false;
            }
        }
    }

    /// Called from `on_exit` after the session is saved: start the new version
    /// if the user asked for a restart.
    pub fn restart_after_update(&mut self) {
        if !self.update.restart {
            return;
        }
        // Release the single-instance lock *before* starting the new process,
        // or it would forward itself to this exiting instance.
        self.release_instance_server();
        let result = std::env::current_exe()
            .and_then(|exe| updater::relaunch(&exe, &updater::current_version()));
        if let Err(e) = result {
            tracing::error!("Update installed but relaunch failed: {e}");
        }
    }
}

fn mb(bytes: u64) -> f64 {
    bytes as f64 / (1024.0 * 1024.0)
}
