//! UI for in-app updates: scheduling checks, the "Update available" dialog,
//! download progress and the restart hand-off. Logic lives in `updater.rs`.

use crate::app::{NotepadRustApp, ToastKind};
use crate::updater::{self, Event, Release, Staged};
use eframe::egui;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Delay before the automatic startup check, so it never competes with
/// session restore.
const STARTUP_DELAY: Duration = Duration::from_secs(5);

pub enum Phase {
    Idle,
    Checking,
    Available(Release),
    Downloading {
        release: Release,
        done: u64,
        total: u64,
    },
    Ready(Staged),
    Failed {
        release: Release,
        error: String,
    },
}

pub struct UpdateState {
    pub phase: Phase,
    pub dialog_open: bool,
    /// Set by "Restart now": `on_exit` installs this and relaunches.
    pub restart_with: Option<Staged>,
    tx: Sender<Event>,
    rx: Receiver<Event>,
    cancel: Arc<AtomicBool>,
    started_at: Instant,
    auto_check_done: bool,
    can_install: Option<bool>,
    notes_cache: egui_commonmark::CommonMarkCache,
}

impl Default for UpdateState {
    fn default() -> Self {
        let (tx, rx) = mpsc::channel();
        Self {
            phase: Phase::Idle,
            dialog_open: false,
            restart_with: None,
            tx,
            rx,
            cancel: Arc::new(AtomicBool::new(false)),
            started_at: Instant::now(),
            auto_check_done: false,
            can_install: None,
            notes_cache: Default::default(),
        }
    }
}

impl NotepadRustApp {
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

    fn start_update_download(&mut self, ctx: &egui::Context, release: Release) {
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

    /// Per-frame: schedule the automatic check and drain worker events.
    pub fn poll_updates(&mut self, ctx: &egui::Context) {
        if !self.update.auto_check_done {
            let settings = &self.config.settings.update;
            if !settings.auto_check
                || !updater::auto_check_due(settings.last_check_unix, updater::now_unix())
            {
                self.update.auto_check_done = true;
            } else if let Some(wait) = STARTUP_DELAY.checked_sub(self.update.started_at.elapsed()) {
                ctx.request_repaint_after(wait);
            } else {
                self.update.auto_check_done = true;
                if matches!(self.update.phase, Phase::Idle) {
                    self.start_update_check(ctx, false);
                }
            }
        }

        while let Ok(event) = self.update.rx.try_recv() {
            self.handle_update_event(event);
        }
    }

    fn handle_update_event(&mut self, event: Event) {
        match event {
            Event::Checked { manual, result } => {
                if result.is_ok() {
                    self.config.settings.update.last_check_unix = updater::now_unix();
                    self.config.save();
                }
                match result {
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
                    Ok(staged) => {
                        self.update.phase = Phase::Ready(staged);
                        self.update.dialog_open = true;
                    }
                    Err(e) if e == updater::CANCELLED => {
                        self.update.phase = Phase::Available(release);
                        self.set_status("Update download cancelled");
                    }
                    Err(error) => {
                        self.update.phase = Phase::Failed { release, error };
                        self.update.dialog_open = true;
                    }
                }
            }
        }
    }

    /// Render the update dialog, if open.
    pub fn update_dialog(&mut self, ctx: &egui::Context) {
        if !self.update.dialog_open {
            return;
        }
        if self.update.can_install.is_none() {
            self.update.can_install = Some(updater::can_write_install_dir());
        }
        let can_write = self.update.can_install.unwrap_or(false);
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
                            "NotepadRust {} is available - you have {}.",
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
                    let installable = release.installable() && can_write;
                    if !installable {
                        ui.add_space(8.0);
                        ui.label(if can_write {
                            "This release can't be installed automatically. Download it from GitHub."
                        } else {
                            "NotepadRust can't write to its own folder (e.g. Program Files). \
                             Download the update from GitHub instead."
                        });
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
                    ui.label(format!("Downloading NotepadRust {}...", release.version));
                    ui.add_space(8.0);
                    let frac = if *total > 0 {
                        (*done as f32 / *total as f32).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    ui.add(
                        egui::ProgressBar::new(frac)
                            .text(format!("{:.1} / {:.1} MB", mb(*done), mb(*total))),
                    );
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
                Phase::Ready(staged) => {
                    ui.label(
                        egui::RichText::new(format!(
                            "NotepadRust {} is ready to install.",
                            staged.version
                        ))
                        .strong(),
                    );
                    ui.label(
                        "The editor will restart and reopen your files. \
                         You'll be asked to save any unsaved changes first.",
                    );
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
            Action::Download(release) => self.start_update_download(ctx, release),
            Action::Skip(version) => {
                self.config.settings.update.skipped_version = Some(version);
                self.config.save();
                self.update.phase = Phase::Idle;
                self.update.dialog_open = false;
            }
            Action::Cancel => self.update.cancel.store(true, Ordering::Relaxed),
            Action::Restart => {
                if let Phase::Ready(staged) = &self.update.phase {
                    self.update.restart_with = Some(staged.clone());
                    self.update.dialog_open = false;
                    // Goes through the normal close flow (save prompts, session
                    // save); on_exit performs the install and relaunch.
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
            Action::OpenPage(url) => {
                ctx.open_url(egui::OpenUrl::new_tab(url));
                self.update.dialog_open = false;
            }
        }
    }

    /// Called from `on_exit` after the session is saved: install a pending
    /// update and start the new version.
    pub fn install_pending_update(&mut self) {
        let Some(staged) = self.update.restart_with.take() else {
            return;
        };
        // Release the single-instance lock *before* starting the new process,
        // or it would forward itself to this exiting instance.
        self.release_instance_server();
        match updater::install(&staged) {
            Ok(exe) => {
                if let Err(e) = updater::relaunch(&exe, &updater::current_version()) {
                    tracing::error!("Update installed but relaunch failed: {e}");
                }
            }
            Err(e) => {
                tracing::error!("Installing update failed: {e}");
                // Restart the current version so the user isn't left with
                // nothing; the update can be retried from the Help menu.
                if let Ok(exe) = std::env::current_exe() {
                    let _ = std::process::Command::new(exe).spawn();
                }
            }
        }
    }
}

fn mb(bytes: u64) -> f64 {
    bytes as f64 / (1024.0 * 1024.0)
}
