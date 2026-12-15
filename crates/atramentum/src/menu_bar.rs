//! Menu bar implementation - traditional File/Edit/Search/View/Encoding/Language/Settings/Help menus
//!
//! Follows the conventional menu layout established by Notepad++ and similar editors.

use crate::app::AtramentumApp;
use eframe::egui;

impl AtramentumApp {
    /// Render the top menu bar
    pub fn menu_bar(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        egui::TopBottomPanel::top("menu_bar")
            .exact_height(24.0)
            .show(ctx, |ui| {
                egui::menu::bar(ui, |ui| {
                    ui.style_mut().override_text_style = Some(egui::TextStyle::Button);

                    // File Menu
                    ui.menu_button("File", |ui| {
                        ui.set_min_width(240.0);
                        if ui
                            .add(
                                egui::Button::new("New")
                                    .shortcut_text(crate::platform::shortcut_label("Ctrl+N")),
                            )
                            .clicked()
                        {
                            self.new_document();
                            ui.close_menu();
                        }
                        if ui
                            .add(
                                egui::Button::new("Open...")
                                    .shortcut_text(crate::platform::shortcut_label("Ctrl+O")),
                            )
                            .clicked()
                        {
                            self.open_file();
                            ui.close_menu();
                        }
                        if ui
                            .add(
                                egui::Button::new("Open Folder...")
                                    .shortcut_text(crate::platform::shortcut_label("Ctrl+Shift+O")),
                            )
                            .clicked()
                        {
                            self.open_folder_dialog();
                            ui.close_menu();
                        }
                        ui.separator();
                        if ui
                            .add_enabled(
                                self.active_doc.is_some(),
                                egui::Button::new("Save")
                                    .shortcut_text(crate::platform::shortcut_label("Ctrl+S")),
                            )
                            .clicked()
                        {
                            self.save_file();
                            ui.close_menu();
                        }
                        if ui
                            .add_enabled(
                                self.active_doc.is_some(),
                                egui::Button::new("Save As...")
                                    .shortcut_text(crate::platform::shortcut_label("Ctrl+Shift+S")),
                            )
                            .clicked()
                        {
                            self.save_as_file();
                            ui.close_menu();
                        }
                        if ui
                            .add_enabled(!self.documents.is_empty(), egui::Button::new("Save All"))
                            .clicked()
                        {
                            self.save_all_files();
                            ui.close_menu();
                        }
                        ui.separator();
                        if ui
                            .add_enabled(
                                self.active_doc.is_some(),
                                egui::Button::new("Close")
                                    .shortcut_text(crate::platform::shortcut_label("Ctrl+W")),
                            )
                            .clicked()
                        {
                            self.close_active_tab();
                            ui.close_menu();
                        }
                        if ui
                            .add_enabled(!self.documents.is_empty(), egui::Button::new("Close All"))
                            .clicked()
                        {
                            self.close_all_tabs();
                            ui.close_menu();
                        }
                        if ui
                            .add_enabled(
                                self.opened_folder.is_some(),
                                egui::Button::new("Close Folder"),
                            )
                            .clicked()
                        {
                            self.close_folder();
                            ui.close_menu();
                        }

                        // Recent files
                        if !self.config.session.recent_files.is_empty() {
                            ui.separator();
                            ui.menu_button("Open Recent", |ui| {
                                let recent = self.config.session.recent_files.clone();
                                for path_str in &recent {
                                    let label = std::path::Path::new(path_str)
                                        .file_name()
                                        .and_then(|n| n.to_str())
                                        .unwrap_or(path_str);
                                    if ui.button(label).clicked() {
                                        let path = std::path::PathBuf::from(path_str);
                                        if path.exists() {
                                            self.open_file_path(path);
                                        } else {
                                            self.set_status(&format!(
                                                "File not found: {}",
                                                path_str
                                            ));
                                        }
                                        ui.close_menu();
                                    }
                                }
                                ui.separator();
                                if ui.button("Clear Recent").clicked() {
                                    self.config.session.recent_files.clear();
                                    ui.close_menu();
                                }
                            });
                        }

                        ui.separator();
                        if ui
                            .add(egui::Button::new("Exit").shortcut_text("Alt+F4"))
                            .clicked()
                        {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                            ui.close_menu();
                        }
                    });

                    // Edit Menu
                    ui.menu_button("Edit", |ui| {
                        ui.set_min_width(280.0);
                        let has_doc = self.active_doc.is_some();
                        let can_undo = self.active_document().map_or(false, |d| d.can_undo());
                        let can_redo = self.active_document().map_or(false, |d| d.can_redo());
                        let has_selection = self
                            .active_document()
                            .map_or(false, |d| d.primary_selection().has_selection());
                        let has_clipboard = !self.internal_clipboard.is_empty()
                            || arboard::Clipboard::new()
                                .ok()
                                .and_then(|mut c| c.get_text().ok())
                                .map_or(false, |t| !t.is_empty());

                        if ui
                            .add_enabled(
                                can_undo,
                                egui::Button::new("Undo")
                                    .shortcut_text(crate::platform::shortcut_label("Ctrl+Z")),
                            )
                            .clicked()
                        {
                            if let Some(id) = self.active_doc {
                                if let Some(doc) = self.documents.get_mut(&id) {
                                    doc.undo();
                                }
                            }
                            ui.close_menu();
                        }
                        if ui
                            .add_enabled(
                                can_redo,
                                egui::Button::new("Redo")
                                    .shortcut_text(crate::platform::shortcut_label("Ctrl+Y")),
                            )
                            .clicked()
                        {
                            if let Some(id) = self.active_doc {
                                if let Some(doc) = self.documents.get_mut(&id) {
                                    doc.redo();
                                }
                            }
                            ui.close_menu();
                        }
                        ui.separator();
                        if ui
                            .add_enabled(
                                has_selection,
                                egui::Button::new("Cut")
                                    .shortcut_text(crate::platform::shortcut_label("Ctrl+X")),
                            )
                            .clicked()
                        {
                            self.cut();
                            ui.close_menu();
                        }
                        if ui
                            .add_enabled(
                                has_selection,
                                egui::Button::new("Copy")
                                    .shortcut_text(crate::platform::shortcut_label("Ctrl+C")),
                            )
                            .clicked()
                        {
                            self.copy();
                            ui.close_menu();
                        }
                        if ui
                            .add_enabled(
                                has_clipboard,
                                egui::Button::new("Paste")
                                    .shortcut_text(crate::platform::shortcut_label("Ctrl+V")),
                            )
                            .clicked()
                        {
                            self.paste();
                            ui.close_menu();
                        }
                        if ui
                            .add_enabled(has_selection, egui::Button::new("Delete"))
                            .clicked()
                        {
                            if let Some(id) = self.active_doc {
                                if let Some(doc) = self.documents.get_mut(&id) {
                                    doc.delete_forward();
                                }
                            }
                            ui.close_menu();
                        }
                        ui.separator();
                        if ui
                            .add_enabled(
                                has_doc,
                                egui::Button::new("Format Document").shortcut_text("Alt+Shift+F"),
                            )
                            .clicked()
                        {
                            self.format_document();
                            ui.close_menu();
                        }
                        ui.separator();
                        if ui
                            .add_enabled(
                                has_doc,
                                egui::Button::new("Select All")
                                    .shortcut_text(crate::platform::shortcut_label("Ctrl+A")),
                            )
                            .clicked()
                        {
                            self.select_all();
                            ui.close_menu();
                        }
                    });

                    // Search Menu
                    ui.menu_button("Search", |ui| {
                        if ui
                            .add(
                                egui::Button::new("Find...")
                                    .shortcut_text(crate::platform::shortcut_label("Ctrl+F")),
                            )
                            .clicked()
                        {
                            self.show_find_bar();
                            ui.close_menu();
                        }
                        if ui
                            .add(egui::Button::new("Find Next").shortcut_text("F3"))
                            .clicked()
                        {
                            self.find_next();
                            ui.close_menu();
                        }
                        if ui
                            .add(egui::Button::new("Find Previous").shortcut_text("Shift+F3"))
                            .clicked()
                        {
                            self.find_previous();
                            ui.close_menu();
                        }
                        if ui
                            .add(
                                egui::Button::new("Replace...")
                                    .shortcut_text(crate::platform::shortcut_label("Ctrl+H")),
                            )
                            .clicked()
                        {
                            self.show_find_bar();
                            ui.close_menu();
                        }
                        if ui
                            .add(
                                egui::Button::new("Go To...")
                                    .shortcut_text(crate::platform::shortcut_label("Ctrl+G")),
                            )
                            .clicked()
                        {
                            self.goto_line_visible = true;
                            ui.close_menu();
                        }
                    });

                    // View Menu
                    ui.menu_button("View", |ui| {
                        ui.set_min_width(220.0);
                        let toggle = |ui: &mut egui::Ui,
                                      label: &str,
                                      shortcut: Option<&str>,
                                      checked: &mut bool|
                         -> bool {
                            let shortcut = shortcut.map(crate::platform::shortcut_label);
                            let response = ui
                                .horizontal(|ui| {
                                    ui.add_space(4.0);
                                    let clicked = ui.checkbox(checked, label).clicked();
                                    if let Some(shortcut) = shortcut.as_deref() {
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                ui.add_space(8.0);
                                                ui.label(egui::RichText::new(shortcut).weak());
                                            },
                                        );
                                    }
                                    clicked
                                })
                                .inner;
                            if response {
                                ui.close_menu();
                            }
                            response
                        };

                        toggle(
                            ui,
                            "Sidebar",
                            Some("Ctrl+Shift+L"),
                            &mut self.sidebar_visible,
                        );
                        toggle(ui, "Toolbar", None, &mut self.toolbar_visible);
                        toggle(ui, "Status Bar", None, &mut self.show_status_bar);
                        if toggle(ui, "Word Wrap", None, &mut self.word_wrap) {
                            self.config.settings.editor.word_wrap = if self.word_wrap {
                                "word".to_string()
                            } else {
                                "off".to_string()
                            };
                            self.config.save();
                        }
                        toggle(ui, "Line Numbers", None, &mut self.show_line_numbers);

                        ui.separator();
                        let is_markdown = self
                            .active_document()
                            .and_then(|d| d.language_id.as_deref())
                            == Some("markdown");
                        // Show the *configured* chord rather than a hardcoded
                        // one — the user may have rebound TogglePreview.
                        let preview_shortcut = self
                            .config
                            .keybindings
                            .chord_for_action(nr_config::Action::TogglePreview)
                            .map(|chord| chord.to_string());
                        ui.add_enabled_ui(is_markdown, |ui| {
                            toggle(
                                ui,
                                "Markdown Preview",
                                preview_shortcut.as_deref(),
                                &mut self.markdown_preview_visible,
                            );
                        });

                        ui.separator();
                        if ui
                            .add(
                                egui::Button::new("Zoom In")
                                    .shortcut_text(crate::platform::shortcut_label("Ctrl++")),
                            )
                            .clicked()
                        {
                            self.font_size = (self.font_size + 1.0).min(72.0);
                            ui.close_menu();
                        }
                        if ui
                            .add(
                                egui::Button::new("Zoom Out")
                                    .shortcut_text(crate::platform::shortcut_label("Ctrl+-")),
                            )
                            .clicked()
                        {
                            self.font_size = (self.font_size - 1.0).max(6.0);
                            ui.close_menu();
                        }
                        if ui
                            .add(
                                egui::Button::new("Reset Zoom")
                                    .shortcut_text(crate::platform::shortcut_label("Ctrl+0")),
                            )
                            .clicked()
                        {
                            self.font_size = self.config.settings.editor.font_size;
                            ui.close_menu();
                        }
                        ui.separator();
                        // Theme submenu
                        ui.menu_button("Theme", |ui| {
                            let themes: Vec<String> = self
                                .theme_manager
                                .list_themes()
                                .iter()
                                .map(|&t| t.to_string())
                                .collect();
                            let active = self.theme_manager.active_theme().name.clone();
                            for theme_name in themes {
                                let is_active = theme_name == active;
                                if ui.selectable_label(is_active, &theme_name).clicked() {
                                    self.set_theme(&theme_name);
                                    ui.close_menu();
                                }
                            }
                        });
                    });

                    // Encoding Menu
                    ui.menu_button("Encoding", |ui| {
                        let encodings: [(&str, nr_core::Encoding); 5] = [
                            ("UTF-8", nr_core::Encoding::Utf8),
                            ("UTF-8 BOM", nr_core::Encoding::Utf8Bom),
                            ("UTF-16 LE", nr_core::Encoding::Utf16Le),
                            ("UTF-16 BE", nr_core::Encoding::Utf16Be),
                            ("Latin-1", nr_core::Encoding::Latin1),
                        ];
                        let current = self.active_document().map(|d| d.encoding.name());
                        for (label, enc) in encodings {
                            let is_current = current == Some(enc.name());
                            if ui.selectable_label(is_current, label).clicked() {
                                if let Some(id) = self.active_doc {
                                    if let Some(doc) = self.documents.get_mut(&id) {
                                        if !is_current {
                                            doc.encoding = enc;
                                            // Re-encoding changes the bytes on
                                            // disk, so the document is dirty.
                                            doc.mark_modified();
                                        }
                                    }
                                }
                                self.set_status(&format!("Encoding set to: {}", label));
                                ui.close_menu();
                            }
                        }
                    });

                    // Language Menu
                    ui.menu_button("Language", |ui| {
                        ui.menu_button("Programming", |ui| {
                            let langs = [
                                "Rust",
                                "Java",
                                "C#",
                                "C++",
                                "C",
                                "Python",
                                "JavaScript",
                                "TypeScript",
                                "Go",
                                "PHP",
                                "Prolog",
                                "StringTemplate",
                                "GeneXus",
                            ];
                            for lang in &langs {
                                if ui.button(*lang).clicked() {
                                    if let Some(id) = self.active_doc {
                                        if let Some(doc) = self.documents.get_mut(&id) {
                                            doc.language_id = Some(lang.to_lowercase());
                                        }
                                    }
                                    self.set_status(&format!("Language: {}", lang));
                                    ui.close_menu();
                                }
                            }
                        });
                        ui.menu_button("Data", |ui| {
                            let langs = ["JSON", "YAML", "XML", "TOML", "SQL"];
                            for lang in &langs {
                                if ui.button(*lang).clicked() {
                                    if let Some(id) = self.active_doc {
                                        if let Some(doc) = self.documents.get_mut(&id) {
                                            doc.language_id = Some(lang.to_lowercase());
                                        }
                                    }
                                    self.set_status(&format!("Language: {}", lang));
                                    ui.close_menu();
                                }
                            }
                        });
                        ui.menu_button("Markup", |ui| {
                            let langs = ["HTML", "CSS", "Markdown"];
                            for lang in &langs {
                                if ui.button(*lang).clicked() {
                                    if let Some(id) = self.active_doc {
                                        if let Some(doc) = self.documents.get_mut(&id) {
                                            doc.language_id = Some(lang.to_lowercase());
                                        }
                                    }
                                    self.set_status(&format!("Language: {}", lang));
                                    ui.close_menu();
                                }
                            }
                        });
                    });

                    // Settings Menu
                    ui.menu_button("Settings", |ui| {
                        if ui.button("Preferences...").clicked() {
                            self.preferences_visible = true;
                            ui.close_menu();
                        }
                        ui.separator();
                        if ui.button("Open Settings Folder").clicked() {
                            let path = self.config.config_dir().to_path_buf();
                            crate::editor_view::open_in_explorer(&path);
                            ui.close_menu();
                        }
                    });

                    // Help Menu
                    ui.menu_button("Help", |ui| {
                        if ui.button("Check for Updates...").clicked() {
                            self.check_for_updates_manual(ctx);
                            ui.close_menu();
                        }
                        ui.separator();
                        if ui.button("About Atramentum").clicked() {
                            self.about_visible = true;
                            ui.close_menu();
                        }
                    });

                    self.update_button(ui);
                });
            });
    }

    // --- Helper methods (pub so app_toolbars can access them) ---

    pub fn cut(&mut self) {
        self.copy();
        if let Some(id) = self.active_doc {
            if let Some(doc) = self.documents.get_mut(&id) {
                doc.delete_forward();
            }
        }
    }

    pub fn copy(&mut self) {
        if let Some(doc) = self.active_document() {
            // Collect selected text from all selections
            let mut texts = Vec::new();
            for sel in doc.selections() {
                if sel.has_selection() {
                    let (start, end) = sel.range();
                    texts.push(doc.slice(start, end));
                }
            }
            if !texts.is_empty() {
                self.copy_to_clipboard(&texts.join("\n"));
                self.set_status("Copied to clipboard");
            }
        }
    }

    /// Write text to the system clipboard (via arboard) and the internal fallback.
    pub(crate) fn copy_to_clipboard(&mut self, text: &str) {
        self.internal_clipboard = text.to_string();
        if let Ok(mut clipboard) = arboard::Clipboard::new() {
            let _ = clipboard.set_text(self.internal_clipboard.clone());
        }
    }

    pub fn paste(&mut self) {
        // Try system clipboard first
        let text = if let Ok(mut clipboard) = arboard::Clipboard::new() {
            clipboard
                .get_text()
                .unwrap_or_else(|_| self.internal_clipboard.clone())
        } else {
            self.internal_clipboard.clone()
        };

        if !text.is_empty() {
            if let Some(id) = self.active_doc {
                if let Some(doc) = self.documents.get_mut(&id) {
                    doc.insert(&text);
                }
                self.set_status("Pasted");
            }
        }
    }

    fn select_all(&mut self) {
        if let Some(id) = self.active_doc {
            if let Some(doc) = self.documents.get_mut(&id) {
                let len = doc.len();
                doc.set_selections(vec![nr_core::Selection::new(0, len)]);
            }
        }
    }

    // find_next and find_previous are implemented in app.rs
}
