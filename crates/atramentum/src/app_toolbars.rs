//! Toolbar, find/replace bar, go-to-line dialog, and about dialog implementations

use crate::app::AtramentumApp;
use eframe::egui;

impl AtramentumApp {
    /// Render the toolbar content (panel frame is handled in app.rs)
    pub fn toolbar_content(&mut self, ui: &mut egui::Ui) {
        let button_size = egui::vec2(28.0, 24.0);
        let icon_size = egui::vec2(20.0, 20.0);

        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(2.0, 0.0);

            // Helper to build a toolbar button (icon if available, else text)
            let toolbar_button = |ui: &mut egui::Ui,
                                  icon: Option<&egui::TextureHandle>,
                                  text: &str,
                                  shortcut: &str|
             -> egui::Response {
                let shortcut = crate::platform::shortcut_label(shortcut);
                if let Some(tex) = icon {
                    let img = egui::Image::new((tex.id(), icon_size)).fit_to_exact_size(icon_size);
                    ui.add_sized(button_size, egui::ImageButton::new(img))
                } else {
                    ui.add_sized(
                        button_size,
                        egui::Button::new(text).shortcut_text(&shortcut),
                    )
                }
            };

            // New button
            if toolbar_button(ui, self.icons.as_ref().map(|i| &i.new), "+", "Ctrl+N")
                .on_hover_text("New Document")
                .clicked()
            {
                self.new_document();
            }

            // Open button
            if toolbar_button(ui, self.icons.as_ref().map(|i| &i.open), "O", "Ctrl+O")
                .on_hover_text("Open File")
                .clicked()
            {
                self.open_file();
            }

            // Save button
            if toolbar_button(ui, self.icons.as_ref().map(|i| &i.save), "S", "Ctrl+S")
                .on_hover_text("Save")
                .clicked()
            {
                self.save_file();
            }

            ui.separator();

            // Cut button
            if toolbar_button(ui, self.icons.as_ref().map(|i| &i.cut), "X", "Ctrl+X")
                .on_hover_text("Cut")
                .clicked()
            {
                self.cut();
            }

            // Copy button
            if toolbar_button(ui, self.icons.as_ref().map(|i| &i.copy), "C", "Ctrl+C")
                .on_hover_text("Copy")
                .clicked()
            {
                self.copy();
            }

            // Paste button
            if toolbar_button(ui, self.icons.as_ref().map(|i| &i.paste), "V", "Ctrl+V")
                .on_hover_text("Paste")
                .clicked()
            {
                self.paste();
            }

            ui.separator();

            // Undo button
            let can_undo = self.active_document().map_or(false, |d| d.can_undo());
            let undo_response = if let Some(tex) = self.icons.as_ref().map(|i| &i.undo) {
                let img = egui::Image::new((tex.id(), icon_size)).fit_to_exact_size(icon_size);
                ui.add_enabled(can_undo, egui::ImageButton::new(img))
            } else {
                ui.add_enabled(
                    can_undo,
                    egui::Button::new("<-")
                        .shortcut_text(crate::platform::shortcut_label("Ctrl+Z")),
                )
            };
            if undo_response.on_hover_text("Undo").clicked() {
                if let Some(id) = self.active_doc {
                    if let Some(doc) = self.documents.get_mut(&id) {
                        doc.undo();
                    }
                }
            }

            // Redo button
            let can_redo = self.active_document().map_or(false, |d| d.can_redo());
            let redo_response = if let Some(tex) = self.icons.as_ref().map(|i| &i.redo) {
                let img = egui::Image::new((tex.id(), icon_size)).fit_to_exact_size(icon_size);
                ui.add_enabled(can_redo, egui::ImageButton::new(img))
            } else {
                ui.add_enabled(
                    can_redo,
                    egui::Button::new("->")
                        .shortcut_text(crate::platform::shortcut_label("Ctrl+Y")),
                )
            };
            if redo_response.on_hover_text("Redo").clicked() {
                if let Some(id) = self.active_doc {
                    if let Some(doc) = self.documents.get_mut(&id) {
                        doc.redo();
                    }
                }
            }

            ui.separator();

            // Find button
            if toolbar_button(ui, self.icons.as_ref().map(|i| &i.find), "Q", "Ctrl+F")
                .on_hover_text("Find")
                .clicked()
            {
                self.show_find_bar();
            }

            // Zoom controls
            ui.separator();
            if toolbar_button(ui, self.icons.as_ref().map(|i| &i.zoom_in), "+", "")
                .on_hover_text("Zoom In")
                .clicked()
            {
                self.font_size = (self.font_size + 1.0).min(72.0);
            }
            if toolbar_button(ui, self.icons.as_ref().map(|i| &i.zoom_out), "-", "")
                .on_hover_text("Zoom Out")
                .clicked()
            {
                self.font_size = (self.font_size - 1.0).max(6.0);
            }

            // Markdown preview toggle (only enabled for .md documents) —
            // same compact icon-button shape as Undo/Redo above, including
            // their enabled/disabled pattern.
            ui.separator();
            let is_markdown = self
                .active_document()
                .and_then(|d| d.language_id.as_deref())
                == Some("markdown");
            let preview_response = if let Some(tex) = self.icons.as_ref().map(|i| &i.preview) {
                let img = egui::Image::new((tex.id(), icon_size)).fit_to_exact_size(icon_size);
                ui.add_enabled(is_markdown, egui::ImageButton::new(img))
            } else {
                ui.add_enabled(
                    is_markdown,
                    egui::Button::new("MD")
                        .shortcut_text(crate::platform::shortcut_label("Ctrl+Shift+V")),
                )
            };
            if preview_response
                .on_hover_text("Toggle Markdown Preview (Ctrl+Shift+V)")
                .clicked()
            {
                self.toggle_markdown_preview();
            }
        });
    }

    /// Render find/replace bar
    pub fn find_replace_bar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("find_bar")
            .exact_height(36.0)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    // egui 0.24's TextEdit caret is solid (no built-in blink) and
                    // uses `visuals.text_cursor`, which we set to the theme accent
                    // color for the whole app. Override it locally, scoped to just
                    // this bar's widgets, to a blinking white caret so it reads
                    // clearly as "you can type here" against the find/replace
                    // fields' dark input background.
                    let blink_on = (ui.input(|i| i.time) % 1.0) < 0.5;
                    ui.style_mut().visuals.text_cursor = egui::Stroke::new(
                        2.5_f32,
                        if blink_on {
                            egui::Color32::WHITE
                        } else {
                            egui::Color32::TRANSPARENT
                        },
                    );
                    ui.ctx()
                        .request_repaint_after(std::time::Duration::from_millis(500));

                    ui.label("Find:");
                    let find_edit = egui::TextEdit::singleline(&mut self.find_query)
                        .desired_width(200.0)
                        .hint_text("Search...");
                    let find_response = ui.add(find_edit);
                    // Focus the find field when the bar is first shown.
                    if self.find_bar_just_shown {
                        find_response.request_focus();
                        self.find_bar_just_shown = false;
                    }

                    // Search as the user types, always from the origin position so
                    // extending the query doesn't drift the match forward.
                    if find_response.changed() {
                        // If the user edits a recalled history entry, stop navigating history.
                        if let Some(idx) = self.find_history_index {
                            if self
                                .find_history
                                .get(idx)
                                .map_or(true, |q| q != &self.find_query)
                            {
                                self.find_history_index = None;
                            }
                        }
                        self.find_next_from_origin();
                    }

                    // Enter in the find field triggers the next search; Ctrl+Enter
                    // is reserved for Replace All (handled below) so it must not
                    // also fire a plain find here.
                    // Check both has_focus() and lost_focus(): egui's singleline TextEdit
                    // releases focus when Enter is pressed, so by this point has_focus()
                    // may already be false even though the user pressed Enter in this field.
                    let (enter_pressed, enter_ctrl_held) = ui.input(|i| {
                        (
                            i.key_pressed(egui::Key::Enter),
                            crate::platform::is_primary(i.modifiers.ctrl, i.modifiers.command),
                        )
                    });
                    let plain_enter_pressed = enter_pressed && !enter_ctrl_held;
                    let replace_all_shortcut_pressed = enter_pressed && enter_ctrl_held;
                    if (find_response.has_focus() || find_response.lost_focus())
                        && plain_enter_pressed
                    {
                        self.commit_find_query();
                        self.find_next();
                        find_response.request_focus();
                    }

                    // Arrow keys in the find field recall previous find queries.
                    let up_pressed = ui.input(|i| i.key_pressed(egui::Key::ArrowUp));
                    let down_pressed = ui.input(|i| i.key_pressed(egui::Key::ArrowDown));
                    if find_response.has_focus() {
                        if up_pressed && !self.find_history.is_empty() {
                            let idx = match self.find_history_index {
                                Some(i) => (i + 1).min(self.find_history.len() - 1),
                                None => 0,
                            };
                            self.find_history_index = Some(idx);
                            self.find_query = self.find_history[idx].clone();
                            self.find_next_from_origin();
                            find_response.request_focus();
                        } else if down_pressed {
                            match self.find_history_index {
                                Some(0) | None => {
                                    self.find_history_index = None;
                                    self.find_query.clear();
                                }
                                Some(i) => {
                                    let idx = i - 1;
                                    self.find_history_index = Some(idx);
                                    self.find_query = self.find_history[idx].clone();
                                }
                            }
                            self.find_next_from_origin();
                            find_response.request_focus();
                        }
                    }

                    // Case-sensitive toggle ("Aa" = match case, greyed when off)
                    let case_label = if self.find_case_sensitive {
                        egui::RichText::new("Aa").strong()
                    } else {
                        egui::RichText::new("Aa").weak()
                    };
                    if ui
                        .add(egui::Button::new(case_label).min_size(egui::vec2(28.0, 0.0)))
                        .on_hover_text(if self.find_case_sensitive {
                            "Case sensitive (click to disable)"
                        } else {
                            "Case insensitive (click to enable)"
                        })
                        .clicked()
                    {
                        self.find_case_sensitive = !self.find_case_sensitive;
                        self.find_next();
                    }

                    if ui.button("Find Next").clicked() {
                        self.commit_find_query();
                        self.find_next();
                    }
                    if ui.button("Find Prev").clicked() {
                        self.commit_find_query();
                        self.find_previous();
                    }

                    ui.separator();
                    ui.label("Replace:");
                    let replace_response = ui.add(
                        egui::TextEdit::singleline(&mut self.replace_query)
                            .desired_width(200.0)
                            .hint_text("Replace with..."),
                    );

                    // Tab out of the find field jumps straight to the replace field,
                    // skipping the Aa/Find Next/Find Prev buttons that sit between
                    // them in tab order (egui's default Tab-cycling would otherwise
                    // land on "Aa" first, since it's focusable too).
                    //
                    // Must check `lost_focus()`, not `has_focus()`: egui resolves its
                    // own default Tab-focus-cycling synchronously inside the find
                    // field's own `ui.add(find_edit)` call above (moving focus to the
                    // next focusable widget immediately, not deferred), so by the time
                    // we get here `find_response.has_focus()` is already false even
                    // though *this* field is what Tab was pressed in. `lost_focus()`
                    // compares against focus at the *start* of the frame, so it still
                    // correctly reports "yes, the find field just lost focus this
                    // frame" regardless of which widget's own Tab-handling ran first.
                    let tab_pressed =
                        ui.input(|i| i.key_pressed(egui::Key::Tab) && !i.modifiers.shift);
                    if tab_pressed && find_response.lost_focus() {
                        replace_response.request_focus();
                    }

                    // Enter in the replace field does a single replace; same
                    // has_focus()-vs-lost_focus() nuance as the find field above
                    // (Enter causes egui to release focus internally already).
                    if ui.button("Replace").clicked()
                        || ((replace_response.has_focus() || replace_response.lost_focus())
                            && plain_enter_pressed)
                    {
                        self.commit_find_query();
                        self.replace_current();
                        self.find_next();
                        replace_response.request_focus();
                    }
                    if ui.button("Replace All").clicked() {
                        self.commit_find_query();
                        self.replace_all();
                    }

                    // Ctrl+Enter from either field runs Replace All, and restores
                    // focus to whichever field the user was actually in (Enter always
                    // releases TextEdit focus internally, ctrl held or not).
                    if replace_all_shortcut_pressed
                        && (find_response.has_focus()
                            || find_response.lost_focus()
                            || replace_response.has_focus()
                            || replace_response.lost_focus())
                    {
                        self.commit_find_query();
                        self.replace_all();
                        if find_response.lost_focus() {
                            find_response.request_focus();
                        } else {
                            replace_response.request_focus();
                        }
                    }

                    // Close on Escape key, but only when the find/replace fields have
                    // focus — otherwise Escape would close the bar while typing in the editor.
                    if ui.input(|i| i.key_pressed(egui::Key::Escape))
                        && (find_response.has_focus() || replace_response.has_focus())
                    {
                        self.find_visible = false;
                        // Signal the editor focus-reclaim logic to kick in next frame.
                        self.editor_had_focus = true;
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("X").clicked() {
                            self.find_visible = false;
                            self.editor_had_focus = true;
                        }
                    });
                });
            });
    }

    /// Render find-in-files dialog (popup for query / folder / extensions)
    pub fn find_in_files_dialog(&mut self, ctx: &egui::Context) {
        let (accent, fg, sep) = {
            let t = self.theme_manager.active_theme();
            (t.accent_color(), t.editor_fg_color(), t.separator_color())
        };
        let font_size = self.font_size;

        let mut should_close = false;
        let mut should_search = false;

        egui::Window::new("Find in Files")
            .collapsible(false)
            .resizable(false)
            .fixed_size([460.0, 370.0])
            .show(ctx, |ui| {
                ui.vertical(|ui| {
                    ui.add_space(8.0);

                    ui.label(
                        egui::RichText::new("Query")
                            .size(font_size)
                            .color(fg.gamma_multiply(0.7)),
                    );
                    let query_edit = egui::TextEdit::singleline(&mut self.find_query)
                        .desired_width(412.0)
                        .hint_text("Search text...");
                    let query_response = egui::Frame::none()
                        .stroke(egui::Stroke::new(1.0_f32, sep))
                        .inner_margin(egui::Margin::same(2.0))
                        .show(ui, |ui| ui.add(query_edit))
                        .inner;
                    if std::mem::take(&mut self.find_in_files_focus_query) {
                        query_response.request_focus();
                    }

                    ui.add_space(8.0);

                    ui.label(
                        egui::RichText::new("Folder")
                            .size(font_size)
                            .color(fg.gamma_multiply(0.7)),
                    );
                    ui.horizontal(|ui| {
                        let dir_edit = egui::TextEdit::singleline(&mut self.search_dir)
                            .desired_width(360.0)
                            .hint_text("Directory to search...");
                        egui::Frame::none()
                            .stroke(egui::Stroke::new(1.0_f32, sep))
                            .inner_margin(egui::Margin::same(2.0))
                            .show(ui, |ui| ui.add(dir_edit));
                        if ui
                            .add_sized(
                                [44.0, 24.0],
                                egui::Button::new(egui::RichText::new("...").size(font_size)),
                            )
                            .clicked()
                        {
                            let dir = std::path::PathBuf::from(&self.search_dir);
                            let mut dialog = rfd::FileDialog::new();
                            if dir.is_dir() {
                                dialog = dialog.set_directory(&dir);
                            }
                            if let Some(folder) = dialog.pick_folder() {
                                self.search_dir = folder.to_string_lossy().to_string();
                            }
                        }
                    });

                    ui.add_space(4.0);

                    ui.horizontal(|ui| {
                        ui.checkbox(&mut self.find_case_sensitive, "Match case");
                        ui.checkbox(&mut self.search_whole_word, "Whole word")
                            .on_hover_text(
                                "Only matches not preceded or followed by a letter, \
                                 digit or underscore.",
                            );
                        ui.checkbox(&mut self.search_use_regex, "Regular expression")
                            .on_hover_text(
                                "Rust regex syntax. ^ and $ match at the start and end \
                                 of each line.",
                            );
                    });
                    ui.checkbox(&mut self.search_recursive, "Search subfolders");
                    ui.checkbox(
                        &mut self.search_skip_ignored,
                        "Skip hidden files and files excluded by .gitignore",
                    );

                    ui.add_space(4.0);

                    ui.label(
                        egui::RichText::new("File types")
                            .size(font_size)
                            .color(fg.gamma_multiply(0.7)),
                    );
                    let ext_edit = egui::TextEdit::singleline(&mut self.search_extensions)
                        .desired_width(412.0)
                        .hint_text(
                            "Default: source & text files. Add more: ini,gxp,... or * for all",
                        );
                    let _ext_response = egui::Frame::none()
                        .stroke(egui::Stroke::new(1.0_f32, sep))
                        .inner_margin(egui::Margin::same(2.0))
                        .show(ui, |ui| ui.add(ext_edit))
                        .inner;

                    if let Some(err) = &self.find_in_files_error {
                        ui.add_space(6.0);
                        ui.label(
                            egui::RichText::new(err)
                                .size(font_size)
                                .color(egui::Color32::from_rgb(0xE0, 0x50, 0x50)),
                        );
                    }

                    ui.add_space(12.0);

                    // Trigger search on Enter in the query field. egui's
                    // singleline TextEdit gives up focus when Enter is
                    // pressed, so has_focus() is already false in that
                    // frame: lost_focus() is what catches it (same as the
                    // Find bar).
                    let enter_pressed = ui.input(|i| i.key_pressed(egui::Key::Enter));
                    if (query_response.has_focus() || query_response.lost_focus()) && enter_pressed
                    {
                        should_search = true;
                    }

                    ui.horizontal(|ui| {
                        if ui
                            .add_sized(
                                [80.0, 28.0],
                                egui::Button::new(
                                    egui::RichText::new("Search").size(font_size).color(accent),
                                )
                                .stroke(egui::Stroke::new(1.0_f32, accent)),
                            )
                            .clicked()
                        {
                            should_search = true;
                        }

                        if ui
                            .add_sized(
                                [80.0, 28.0],
                                egui::Button::new(egui::RichText::new("Close").size(font_size)),
                            )
                            .clicked()
                        {
                            should_close = true;
                        }
                    });
                });
            });

        if should_search {
            match self.search_in_folder() {
                Ok(()) => {
                    self.find_in_files_error = None;
                    self.sidebar_panel = crate::app::SidebarPanel::SearchResults;
                    self.sidebar_visible = true;
                    should_close = true;
                }
                // Keep the dialog open so the query can be corrected.
                Err(e) => {
                    self.set_status(&e);
                    self.find_in_files_error = Some(e);
                    self.find_in_files_focus_query = true;
                }
            }
        }

        if should_close {
            self.find_in_files_visible = false;
        }
    }

    /// Render go to line dialog
    pub fn goto_line_dialog(&mut self, ctx: &egui::Context) {
        let mut goto = false;
        let mut close = false;
        egui::Window::new("Go To Line")
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label("Line number:");
                    let response = ui.text_edit_singleline(&mut self.goto_line_input);
                    // Auto-focus the input when the dialog opens (i.e. while
                    // no other widget holds focus).
                    if ui.ctx().memory(|m| m.focus().is_none()) {
                        response.request_focus();
                    }
                    // Enter confirms the dialog.
                    if response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        goto = true;
                    }
                });
                ui.horizontal(|ui| {
                    if ui.button("Go").clicked() {
                        goto = true;
                    }
                    if ui.button("Cancel").clicked() {
                        close = true;
                    }
                });
            });

        if goto {
            if let Ok(line_num) = self.goto_line_input.parse::<usize>() {
                if let Some(id) = self.active_doc {
                    if let Some(doc) = self.documents.get_mut(&id) {
                        let line_idx = line_num.saturating_sub(1);
                        if line_idx < doc.line_count() {
                            doc.set_cursor_line_col(line_idx, 0);
                            self.set_status(&format!("Go to line {}", line_num));
                        }
                    }
                }
            }
            close = true;
        }
        if close {
            self.goto_line_visible = false;
            self.goto_line_input.clear();
        }
    }

    /// Render about dialog
    pub fn about_dialog(&mut self, ctx: &egui::Context) {
        egui::Window::new("About Atramentum")
            .collapsible(false)
            .resizable(false)
            .fixed_size([400.0, 250.0])
            .show(ctx, |ui| {
                ui.vertical_centered(|ui| {
                    ui.heading("Atramentum");
                    ui.label("A fast, native text editor with syntax highlighting");
                    ui.label("");
                    ui.label(format!("Version: {}", env!("CARGO_PKG_VERSION")));
                    ui.label("Built with Rust + egui");
                    ui.label("");
                    ui.label("Atramentum Team");
                    ui.label("License: MIT");
                    ui.label("");
                    if ui.button("OK").clicked() {
                        self.about_visible = false;
                    }
                });
            });
    }

    /// Render preferences dialog
    pub fn preferences_dialog(&mut self, ctx: &egui::Context) {
        let mut should_commit = false;
        let mut should_close = false;
        // Edit a persistent copy: changes are only committed on OK, so Cancel
        // leaves the live settings untouched, and edits survive across frames.
        let mut settings = self
            .prefs_settings_edit
            .take()
            .unwrap_or_else(|| self.config.settings.clone());
        let sep = self.theme_manager.active_theme().separator_color();

        egui::Window::new("Preferences")
            .collapsible(false)
            .resizable(false)
            .fixed_size([450.0, 450.0])
            .show(ctx, |ui| {
                ui.heading("Editor Settings");
                ui.separator();
                ui.add_space(8.0);

                // Indentation section
                egui::Frame::group(ui.style())
                    .stroke(egui::Stroke::new(1.0_f32, sep))
                    .show(ui, |ui| {
                        ui.label(egui::RichText::new("Indentation").strong().size(14.0));
                        ui.separator();

                        ui.horizontal(|ui| {
                            ui.label("Tab inserts spaces:");
                            ui.checkbox(&mut settings.editor.use_spaces, "");
                        });

                        ui.horizontal(|ui| {
                            ui.label("Tab size:");
                            ui.add(egui::Slider::new(&mut settings.editor.tab_size, 1..=8));
                        });
                    });

                ui.add_space(12.0);

                // Font section
                egui::Frame::group(ui.style())
                    .stroke(egui::Stroke::new(1.0_f32, sep))
                    .show(ui, |ui| {
                        ui.label(egui::RichText::new("Font").strong().size(14.0));
                        ui.separator();

                        ui.horizontal(|ui| {
                            ui.label("Font size:");
                            ui.add(egui::Slider::new(
                                &mut settings.editor.font_size,
                                8.0..=72.0,
                            ));
                        });
                    });

                ui.add_space(12.0);

                // Theme section
                egui::Frame::group(ui.style())
                    .stroke(egui::Stroke::new(1.0_f32, sep))
                    .show(ui, |ui| {
                        ui.label(egui::RichText::new("Theme").strong().size(14.0));
                        ui.separator();

                        let themes: Vec<String> = self
                            .theme_manager
                            .list_themes()
                            .iter()
                            .map(|&t| t.to_string())
                            .collect();
                        let active = self.theme_manager.active_theme().name.clone();

                        egui::ComboBox::from_label("")
                            .selected_text(&active)
                            .show_ui(ui, |ui| {
                                for theme_name in themes {
                                    let is_active = theme_name == active;
                                    if ui.selectable_label(is_active, &theme_name).clicked() {
                                        if theme_name != active {
                                            // Remember the original theme so Cancel can
                                            // revert the live preview.
                                            if self.prefs_theme_backup.is_none() {
                                                self.prefs_theme_backup = Some(active.clone());
                                            }
                                            let _ = self.theme_manager.set_active(&theme_name);
                                        }
                                    }
                                }
                            });
                    });

                ui.add_space(12.0);

                // Window section
                egui::Frame::group(ui.style())
                    .stroke(egui::Stroke::new(1.0_f32, sep))
                    .show(ui, |ui| {
                        ui.label(egui::RichText::new("Window").strong().size(14.0));
                        ui.separator();
                        ui.checkbox(
                            &mut settings.ui.single_instance,
                            "Open files in the existing window",
                        )
                        .on_hover_text(
                            "When a file is opened from Explorer or the command line \
                             while Atramentum is running, add it as a tab there \
                             instead of starting a new window.",
                        );
                    });

                ui.add_space(12.0);

                // Updates section
                egui::Frame::group(ui.style())
                    .stroke(egui::Stroke::new(1.0_f32, sep))
                    .show(ui, |ui| {
                        ui.label(egui::RichText::new("Updates").strong().size(14.0));
                        ui.separator();
                        ui.checkbox(
                            &mut settings.update.auto_check,
                            "Check for updates automatically",
                        );
                        ui.add_enabled(
                            settings.update.auto_check,
                            egui::Checkbox::new(
                                &mut settings.update.auto_install,
                                "Download and install updates in the background",
                            ),
                        )
                        .on_hover_text(
                            "New versions take effect the next time Atramentum \
                             starts. Turn this off to be asked first.",
                        );
                    });

                ui.add_space(16.0);

                ui.horizontal(|ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("  OK  ").clicked() {
                            should_commit = true;
                            should_close = true;
                        }
                        if ui.button("Cancel").clicked() {
                            should_close = true;
                        }
                    });
                });
            });

        if should_commit {
            // An update check may have run while the dialog was open.
            let update = nr_config::UpdateSettings {
                auto_check: settings.update.auto_check,
                auto_install: settings.update.auto_install,
                ..self.config.settings.update.clone()
            };
            self.config.settings = settings;
            self.config.settings.update = update;
            // Persist the theme that was live-previewed.
            self.config.settings.theme.name = self.theme_manager.active_theme().name.clone();
            // Apply editor settings to active document
            if let Some(id) = self.active_doc {
                if let Some(doc) = self.documents.get_mut(&id) {
                    doc.settings.use_spaces = self.config.settings.editor.use_spaces;
                    doc.settings.tab_size = self.config.settings.editor.tab_size;
                }
            }
            // Apply font size and editor view toggles.
            self.font_size = self.config.settings.editor.font_size;
            self.word_wrap = self.config.settings.editor.word_wrap != "off";
            self.show_line_numbers = self.config.settings.editor.line_numbers;
            self.highlight_current_line = self.config.settings.editor.highlight_current_line;
            self.toolbar_visible = self.config.settings.ui.show_toolbar;
            self.show_status_bar = self.config.settings.ui.show_status_bar;
            // Theme change (if any) is confirmed now.
            self.prefs_theme_backup = None;
            self.prefs_settings_edit = None;
            self.config.save();
            self.set_status("Preferences saved");
        } else if should_close {
            // Cancelled: revert any theme preview and discard settings edits.
            if let Some(name) = self.prefs_theme_backup.take() {
                let _ = self.theme_manager.set_active(&name);
            }
            self.prefs_settings_edit = None;
        } else {
            // Dialog stays open: keep the editing copy for the next frame.
            self.prefs_settings_edit = Some(settings);
        }

        if should_close {
            self.preferences_visible = false;
        }
    }
}
