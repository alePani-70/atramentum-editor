//! Sidebar implementation - Explorer, Search, and Outline panels

use crate::app::{AtramentumApp, SidebarPanel};
use eframe::egui;

impl AtramentumApp {
    /// Render the sidebar content based on the active panel
    pub fn sidebar_content(&mut self, ui: &mut egui::Ui) {
        let (accent, sep, fg) = {
            let theme = self.theme_manager.active_theme();
            (
                theme.accent_color(),
                theme.separator_color(),
                theme.editor_fg_color(),
            )
        };

        let mut close_sidebar = false;

        // Panel selector icons at the top with modern styling
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(2.0, 0.0);
            let button_size = egui::vec2(32.0, 28.0);

            let panel_button =
                |ui: &mut egui::Ui, label: &str, is_active: bool| -> egui::Response {
                    let bg = if is_active {
                        accent.gamma_multiply(0.25)
                    } else {
                        egui::Color32::TRANSPARENT
                    };
                    let text = if is_active {
                        egui::RichText::new(label).size(11.0).color(accent).strong()
                    } else {
                        egui::RichText::new(label)
                            .size(11.0)
                            .color(fg.gamma_multiply(0.7))
                    };
                    ui.add_sized(
                        button_size,
                        egui::Button::new(text)
                            .fill(bg)
                            .stroke(egui::Stroke::new(
                                1.0_f32,
                                if is_active {
                                    accent
                                } else {
                                    egui::Color32::TRANSPARENT
                                },
                            ))
                            .rounding(egui::Rounding::same(4.0)),
                    )
                };

            if panel_button(ui, "Files", self.sidebar_panel == SidebarPanel::Explorer).clicked() {
                self.sidebar_panel = SidebarPanel::Explorer;
            }
            if panel_button(ui, "Search", self.sidebar_panel == SidebarPanel::Search).clicked() {
                self.sidebar_panel = SidebarPanel::Search;
            }
            if panel_button(ui, "Outline", self.sidebar_panel == SidebarPanel::Outline).clicked() {
                self.sidebar_panel = SidebarPanel::Outline;
            }

            // Close (X) button pinned to the far right of the tab row
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add(
                        egui::Button::new(
                            egui::RichText::new("X")
                                .size(12.0)
                                .color(fg.gamma_multiply(0.7)),
                        )
                        .frame(false),
                    )
                    .clicked()
                {
                    close_sidebar = true;
                }
            });
        });

        if close_sidebar {
            self.sidebar_visible = false;
            self.config.session.sidebar_visible = self.sidebar_visible;
            self.config.save();
        }

        // Horizontal separator with accent
        ui.add_space(4.0);
        let sep_rect = ui.available_rect_before_wrap();
        ui.painter().line_segment(
            [sep_rect.left_top(), sep_rect.right_top()],
            egui::Stroke::new(1.0_f32, sep),
        );
        ui.add_space(4.0);

        // Render the active panel
        match self.sidebar_panel {
            SidebarPanel::Explorer => self.explorer_panel(ui),
            SidebarPanel::Search => self.search_panel(ui),
            SidebarPanel::Outline => self.outline_panel(ui),
            SidebarPanel::SearchResults => self.search_results_panel(ui),
        }
    }

    /// File Explorer panel
    fn explorer_panel(&mut self, ui: &mut egui::Ui) {
        let (accent, sep, fg) = {
            let theme = self.theme_manager.active_theme();
            (
                theme.accent_color(),
                theme.separator_color(),
                theme.editor_fg_color(),
            )
        };

        // --- Fixed header (not inside scroll) ---
        if self.opened_folder.is_some() {
            ui.horizontal(|ui| {
                ui.add_space(4.0);
                ui.label(egui::RichText::new("FOLDER").strong().small().color(accent));
            });
            ui.add_space(4.0);

            // Type-to-filter input (VS Code style)
            let old_query = self.folder_filter_query.clone();
            ui.horizontal(|ui| {
                ui.add_space(4.0);
                ui.add(
                    egui::TextEdit::singleline(&mut self.folder_filter_query)
                        .hint_text("Filter files (e.g. main.rs)")
                        .desired_width(f32::INFINITY)
                        .font(egui::FontId::proportional(11.0)),
                );
            });
            ui.add_space(4.0);

            if self.folder_filter_query != old_query {
                // Debounce the (synchronous) tree walk: mark dirty and rebuild
                // only after the query has been idle for 200 ms.
                self.folder_filter_dirty = Some(std::time::Instant::now());
            }
            if let Some(since) = self.folder_filter_dirty {
                if since.elapsed() >= std::time::Duration::from_millis(200) {
                    self.rebuild_folder_filter_cache();
                    self.folder_filter_dirty = None;
                } else {
                    // Ensure a frame runs when the debounce window expires.
                    ui.ctx()
                        .request_repaint_after(std::time::Duration::from_millis(200));
                }
            }
        }

        // --- Scrollable content (tree + open docs) ---
        // Reserve space at the bottom for the Open Folder button
        let button_reserved = 42.0;
        let scroll_height = (ui.available_height() - button_reserved).max(80.0);

        let mut toggle_folder: Option<std::path::PathBuf> = None;
        let mut open_file: Option<std::path::PathBuf> = None;
        let mut clicked_doc: Option<nr_core::DocumentId> = None;
        let mut close_doc: Option<nr_core::DocumentId> = None;
        let mut copy_path: Option<String> = None;

        egui::ScrollArea::vertical()
            .max_height(scroll_height)
            .auto_shrink([false; 2])
            .id_source("explorer_scroll")
            .show(ui, |ui| {
                // Folder tree or filtered list
                if let Some(ref root) = self.opened_folder {
                    if self.folder_filter_query.is_empty() {
                        // Normal tree view
                        let root_name = root
                            .file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or("Folder")
                            .to_string();
                        let root_entry = crate::app::TreeEntry {
                            path: root.clone(),
                            name: root_name,
                            is_dir: true,
                        };
                        Self::render_tree_node(
                            ui,
                            &root_entry,
                            0,
                            &self.expanded_folders,
                            &self.folder_entries,
                            &mut toggle_folder,
                            &mut open_file,
                        );
                    } else {
                        // Flat filtered list
                        if self.folder_filter_cache.is_empty() {
                            ui.add_space(4.0);
                            ui.horizontal(|ui| {
                                ui.add_space(8.0);
                                ui.label(
                                    egui::RichText::new("No files match")
                                        .size(11.0)
                                        .color(fg.gamma_multiply(0.5)),
                                );
                            });
                        } else {
                            for path in &self.folder_filter_cache {
                                let name = path
                                    .file_name()
                                    .and_then(|n| n.to_str())
                                    .unwrap_or("")
                                    .to_string();
                                let dir_label = path
                                    .parent()
                                    .and_then(|p| p.strip_prefix(root).ok())
                                    .map(|p| p.to_string_lossy().to_string())
                                    .filter(|s| !s.is_empty())
                                    .map(|s| format!("  ({})", s))
                                    .unwrap_or_default();

                                let row_height = 22.0;
                                let row_rect = ui.available_rect_before_wrap();
                                let row_rect = egui::Rect::from_min_size(
                                    row_rect.min,
                                    egui::vec2(row_rect.width(), row_height),
                                );

                                let response = ui.put(
                                    row_rect.shrink2(egui::vec2(4.0, 0.0)),
                                    egui::Label::new(
                                        egui::RichText::new(format!("{}{}", name, dir_label))
                                            .size(12.0)
                                            .color(fg),
                                    )
                                    .sense(egui::Sense::click()),
                                );
                                if response.clicked() {
                                    open_file = Some(path.clone());
                                }

                                ui.painter().line_segment(
                                    [
                                        row_rect.left_bottom() - egui::vec2(0.0, 1.0),
                                        row_rect.right_bottom() - egui::vec2(0.0, 1.0),
                                    ],
                                    egui::Stroke::new(1.0_f32, sep.gamma_multiply(0.3)),
                                );
                            }
                        }
                    }

                    ui.add_space(8.0);
                    ui.painter().line_segment(
                        [
                            ui.available_rect_before_wrap().left_top(),
                            ui.available_rect_before_wrap().right_top(),
                        ],
                        egui::Stroke::new(1.0_f32, sep),
                    );
                    ui.add_space(8.0);
                }

                // OPEN DOCUMENTS section
                ui.horizontal(|ui| {
                    ui.add_space(4.0);
                    ui.label(
                        egui::RichText::new("OPEN DOCUMENTS")
                            .strong()
                            .small()
                            .color(accent),
                    );
                });
                ui.add_space(4.0);

                let tab_order = self.tab_order.clone();
                for id in &tab_order {
                    let (is_active, title, is_modified, path_opt) =
                        if let Some(doc) = self.documents.get(id) {
                            (
                                self.active_doc == Some(*id),
                                doc.display_title(),
                                doc.is_modified(),
                                doc.path.clone(),
                            )
                        } else {
                            continue;
                        };

                    let row_height = 22.0;
                    let row_rect = ui.available_rect_before_wrap();
                    let row_rect = egui::Rect::from_min_size(
                        row_rect.min,
                        egui::vec2(row_rect.width(), row_height),
                    );

                    if is_active {
                        ui.painter().rect_filled(
                            row_rect.shrink(2.0),
                            4.0,
                            accent.gamma_multiply(0.15),
                        );
                        ui.painter().rect_filled(
                            egui::Rect::from_min_size(
                                row_rect.left_top() + egui::vec2(0.0, 4.0),
                                egui::vec2(3.0, row_height - 8.0),
                            ),
                            2.0,
                            accent,
                        );
                    }

                    let label_text = if is_modified {
                        format!("{} ●", title)
                    } else {
                        title.clone()
                    };

                    let text_color = if is_active {
                        fg
                    } else {
                        fg.gamma_multiply(0.75)
                    };

                    let label_text_obj = if is_active {
                        egui::RichText::new(&label_text)
                            .size(12.0)
                            .color(text_color)
                            .strong()
                    } else {
                        egui::RichText::new(&label_text)
                            .size(12.0)
                            .color(text_color)
                    };

                    let response = ui.put(
                        row_rect.shrink2(egui::vec2(8.0, 2.0)),
                        egui::Label::new(label_text_obj).sense(egui::Sense::click()),
                    );

                    if response.clicked() {
                        clicked_doc = Some(*id);
                    }

                    let id_copy = *id;
                    response.context_menu(|ui| {
                        if ui.button("Close").clicked() {
                            close_doc = Some(id_copy);
                            ui.close_menu();
                        }
                        if ui.button("Copy Path").clicked() {
                            if let Some(ref path) = path_opt {
                                copy_path = Some(path.to_string_lossy().to_string());
                            }
                            ui.close_menu();
                        }
                    });

                    if !is_active {
                        ui.painter().line_segment(
                            [
                                row_rect.left_bottom() - egui::vec2(0.0, 1.0),
                                row_rect.right_bottom() - egui::vec2(0.0, 1.0),
                            ],
                            egui::Stroke::new(1.0_f32, sep.gamma_multiply(0.5)),
                        );
                    }
                }
            });

        // Apply deferred actions
        if let Some(path) = toggle_folder {
            if self.expanded_folders.contains(&path) {
                self.expanded_folders.remove(&path);
            } else {
                self.expanded_folders.insert(path.clone());
                if !self.folder_entries.contains_key(&path) {
                    self.load_folder_entries(&path);
                }
            }
        }
        if let Some(path) = open_file {
            self.open_file_path(path);
        }
        if let Some(id) = clicked_doc {
            self.set_active_document(id);
        }
        if let Some(id) = close_doc {
            self.close_tab(id);
        }
        if let Some(path_str) = copy_path {
            self.copy_to_clipboard(&path_str);
        }

        // --- Fixed bottom area ---
        ui.add_space(8.0);
        ui.painter().line_segment(
            [
                ui.available_rect_before_wrap().left_top(),
                ui.available_rect_before_wrap().right_top(),
            ],
            egui::Stroke::new(1.0_f32, sep),
        );
        ui.add_space(8.0);

        if ui
            .button(egui::RichText::new("Open Folder...").size(12.0))
            .clicked()
        {
            self.open_folder_dialog();
        }
    }

    fn render_tree_node(
        ui: &mut egui::Ui,
        entry: &crate::app::TreeEntry,
        depth: usize,
        expanded: &std::collections::HashSet<std::path::PathBuf>,
        folder_entries: &std::collections::HashMap<std::path::PathBuf, Vec<crate::app::TreeEntry>>,
        toggle: &mut Option<std::path::PathBuf>,
        open: &mut Option<std::path::PathBuf>,
    ) {
        ui.horizontal(|ui| {
            ui.add_space(depth as f32 * 14.0);
            if entry.is_dir {
                let is_expanded = expanded.contains(&entry.path);
                if ui.button(if is_expanded { "▼" } else { "▶" }).clicked() {
                    *toggle = Some(entry.path.clone());
                }
                let label = ui
                    .selectable_label(false, egui::RichText::new(&entry.name).strong().size(12.0));
                if label.clicked() {
                    *toggle = Some(entry.path.clone());
                }
            } else {
                ui.add_space(28.0);
                if ui
                    .selectable_label(false, egui::RichText::new(&entry.name).size(12.0))
                    .clicked()
                {
                    *open = Some(entry.path.clone());
                }
            }
        });

        if entry.is_dir && expanded.contains(&entry.path) {
            if let Some(children) = folder_entries.get(&entry.path) {
                for child in children {
                    Self::render_tree_node(
                        ui,
                        child,
                        depth + 1,
                        expanded,
                        folder_entries,
                        toggle,
                        open,
                    );
                }
            }
        }
    }

    /// Search panel for find-in-files — shows only results
    fn search_panel(&mut self, ui: &mut egui::Ui) {
        self.render_search_results(ui);
    }

    /// Find-in-files results tab
    fn search_results_panel(&mut self, ui: &mut egui::Ui) {
        self.render_search_results(ui);
    }

    /// Render the find-in-files result list (shared by the Search and Results tabs)
    fn render_search_results(&mut self, ui: &mut egui::Ui) {
        let (accent, fg) = {
            let theme = self.theme_manager.active_theme();
            (theme.accent_color(), theme.editor_fg_color())
        };
        let font_size = self.font_size;

        // Results area
        let running = self.is_search_running();
        if running {
            ui.label(
                egui::RichText::new(format!(
                    "Searching... {} matches so far",
                    self.search_results.len()
                ))
                .size(font_size)
                .color(accent),
            );
            ui.add_space(4.0);
        }
        if self.search_results.is_empty() {
            if !running {
                ui.label(
                    egui::RichText::new("No results — press Ctrl+Shift+F to search in files")
                        .size(font_size)
                        .color(fg.gamma_multiply(0.5)),
                );
            }
        } else {
            if !running {
                ui.label(
                    egui::RichText::new(format!("{} matches", self.search_results.len()))
                        .size(font_size)
                        .color(fg.gamma_multiply(0.7)),
                );
                ui.add_space(4.0);
            }

            let mut clicked_idx = None;
            egui::ScrollArea::vertical()
                .auto_shrink([false; 2])
                .show(ui, |ui| {
                    for (idx, result) in self.search_results.iter().enumerate() {
                        // Truncate by CHARS, not bytes — byte-slicing a
                        // multibyte UTF-8 line would panic.
                        let preview = if result.line_content.chars().count() > 35 {
                            let mut p: String = result.line_content.chars().take(35).collect();
                            p.push_str("...");
                            p
                        } else {
                            result.line_content.clone()
                        };
                        let row = ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new(format!(
                                    "{}:{}",
                                    result.file_name, result.line
                                ))
                                .size(font_size)
                                .color(accent)
                                .font(egui::FontId::monospace(font_size)),
                            );
                            ui.label(
                                egui::RichText::new(preview)
                                    .size(font_size)
                                    .color(fg.gamma_multiply(0.8))
                                    .font(egui::FontId::monospace(font_size)),
                            );
                        });
                        let response = ui.interact(
                            row.response.rect,
                            ui.id().with(("search_row", idx)),
                            egui::Sense::click(),
                        );
                        if response.clicked() {
                            clicked_idx = Some(idx);
                        }
                    }
                });

            if let Some(idx) = clicked_idx {
                self.jump_to_search_result(idx);
            }
        }
    }

    /// Symbol Outline panel
    fn outline_panel(&mut self, ui: &mut egui::Ui) {
        let (accent, sep, fg) = {
            let theme = self.theme_manager.active_theme();
            (
                theme.accent_color(),
                theme.separator_color(),
                theme.editor_fg_color(),
            )
        };

        ui.horizontal(|ui| {
            ui.add_space(4.0);
            ui.label(
                egui::RichText::new("OUTLINE")
                    .strong()
                    .small()
                    .color(accent),
            );
        });
        ui.add_space(6.0);

        if let Some(doc) = self.active_document() {
            // Info cards with clear separation
            let info_items = [
                ("File", doc.title.clone()),
                (
                    "Language",
                    doc.language_id
                        .as_deref()
                        .unwrap_or("Plain Text")
                        .to_string(),
                ),
                ("Lines", doc.line_count().to_string()),
                ("Size", format!("{} bytes", doc.len())),
            ];

            for (label, value) in &info_items {
                ui.horizontal(|ui| {
                    ui.add_space(4.0);
                    ui.label(
                        egui::RichText::new(format!("{}: ", label))
                            .size(11.0)
                            .color(fg.gamma_multiply(0.6)),
                    );
                    ui.label(egui::RichText::new(value).size(11.0).color(fg));
                });
            }

            ui.add_space(8.0);
            ui.painter().line_segment(
                [
                    ui.available_rect_before_wrap().left_top(),
                    ui.available_rect_before_wrap().right_top(),
                ],
                egui::Stroke::new(1.0_f32, sep),
            );
            ui.add_space(8.0);

            ui.label(
                egui::RichText::new("Symbols will appear here when Tree-sitter is integrated.")
                    .size(11.0)
                    .color(fg.gamma_multiply(0.5)),
            );
        } else {
            ui.label(
                egui::RichText::new("No document open")
                    .size(11.0)
                    .color(fg.gamma_multiply(0.5)),
            );
        }
    }
}
