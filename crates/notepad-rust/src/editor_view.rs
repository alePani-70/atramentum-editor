//! Editor view implementation - the main text editing area with syntax highlighting
//!
//! This is the core editing surface where text is displayed and edited.
//! It includes the gutter (line numbers), the text area with syntax coloring,
//! and handles keyboard input for text editing.

use super::syntax_highlighter::SyntaxHighlighter;
use crate::app::NotepadRustApp;
use eframe::egui;

/// Width of the gutter area for line numbers
const GUTTER_WIDTH: f32 = 50.0;

impl NotepadRustApp {
    /// Render the tab bar below the toolbar
    pub fn tab_bar_content(&mut self, ui: &mut egui::Ui) {
        let tab_height = 30.0;
        // Extract the colors we need instead of cloning the whole Theme per frame.
        let (accent, sep, tab_active_bg, tab_inactive_bg, tab_active_fg, tab_inactive_fg) = {
            let theme = self.theme_manager.active_theme();
            (
                theme.accent_color(),
                theme.separator_color(),
                hex_to_color32(&theme.ui_colors.tab_active_bg)
                    .unwrap_or(theme.editor_bg_color()),
                hex_to_color32(&theme.ui_colors.tab_inactive_bg)
                    .unwrap_or(theme.ui_bg_color()),
                hex_to_color32(&theme.ui_colors.tab_active_fg)
                    .unwrap_or(theme.editor_fg_color()),
                hex_to_color32(&theme.ui_colors.tab_inactive_fg)
                    .unwrap_or(theme.editor_fg_color()),
            )
        };

        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(0.0, 0.0);

            // Render tabs
            let active_id = self.active_doc;
            let tab_order = self.tab_order.clone();

            for id in &tab_order {
                if let Some(doc) = self.documents.get(id) {
                    let is_active = active_id == Some(*id);
                    let title = doc.display_title();
                    let is_modified = doc.is_modified();

                    // Tab styling with clear visual separation
                    let bg = if is_active { tab_active_bg } else { tab_inactive_bg };
                    let fg = if is_active { tab_active_fg } else { tab_inactive_fg };

                    // Build tab label with modification indicator
                    let label_text = if is_modified {
                        format!("{} ●", title)
                    } else {
                        title.clone()
                    };

                    let tab_text = if is_active {
                        egui::RichText::new(&label_text)
                            .color(fg)
                            .size(12.0)
                            .strong()
                    } else {
                        egui::RichText::new(&label_text).color(fg).size(12.0)
                    };

                    let show_close = self.config.settings.ui.tab_close_buttons;
                    let title_min_width = if show_close { 100.0 } else { 120.0 };

                    let title_response = ui.add(
                        egui::Button::new(tab_text)
                            .fill(bg)
                            .stroke(egui::Stroke::new(1.0, sep))
                            .min_size(egui::vec2(title_min_width, tab_height - 2.0))
                            .rounding(egui::Rounding {
                                nw: 4.0,
                                ne: if show_close { 0.0 } else { 4.0 },
                                sw: 0.0,
                                se: 0.0,
                            }),
                    );

                    let mut tab_right = title_response.rect.right();

                    if show_close {
                        let close_text = if is_active {
                            egui::RichText::new("×").color(fg).size(14.0).strong()
                        } else {
                            egui::RichText::new("×").color(fg).size(14.0)
                        };
                        let close_rect = egui::Rect::from_min_size(
                            ui.cursor().min,
                            egui::vec2(20.0, tab_height - 2.0),
                        );
                        let close_hovered = ui.rect_contains_pointer(close_rect);
                        let close_bg = if close_hovered {
                            let [r, g, b, a] = bg.to_array();
                            egui::Color32::from_rgba_unmultiplied(
                                ((r as u16 * 13) / 10).min(255) as u8,
                                ((g as u16 * 13) / 10).min(255) as u8,
                                ((b as u16 * 13) / 10).min(255) as u8,
                                a,
                            )
                        } else {
                            bg
                        };
                        let close_response = ui.add(
                            egui::Button::new(close_text)
                                .fill(close_bg)
                                .stroke(egui::Stroke::new(1.0, sep))
                                .min_size(egui::vec2(20.0, tab_height - 2.0))
                                .rounding(egui::Rounding {
                                    nw: 0.0,
                                    ne: 4.0,
                                    sw: 0.0,
                                    se: 0.0,
                                }),
                        );
                        if close_response.clicked() {
                            self.close_tab(*id);
                        }
                        tab_right = close_response.rect.right();
                        let _ = close_response.on_hover_text("Close");
                    }

                    // Active tab accent underline
                    if is_active {
                        let rect = title_response.rect;
                        let underline_width = tab_right - rect.left();
                        ui.painter().rect_filled(
                            egui::Rect::from_min_size(
                                rect.left_bottom() - egui::vec2(0.0, 2.0),
                                egui::vec2(underline_width, 2.0),
                            ),
                            0.0,
                            accent,
                        );
                    }

                    let tab_rect = egui::Rect::from_min_max(
                        title_response.rect.min,
                        egui::pos2(tab_right, title_response.rect.max.y),
                    );

                    if title_response.clicked() {
                        self.set_active_document(*id);
                    }

                    // Middle click to close
                    if title_response.middle_clicked() {
                        self.close_tab(*id);
                    }

                    // Context menu
                    let _ = title_response.context_menu(|ui| {
                        if ui.button("Close").clicked() {
                            self.close_tab(*id);
                            ui.close_menu();
                        }
                        if ui.button("Close Others").clicked() {
                            let to_close: Vec<_> = self
                                .tab_order
                                .iter()
                                .filter(|&&tid| tid != *id)
                                .copied()
                                .collect();
                            for close_id in to_close {
                                self.force_close_tab(close_id);
                            }
                            ui.close_menu();
                        }
                        if ui.button("Close All").clicked() {
                            self.documents.clear();
                            self.tab_order.clear();
                            self.new_document();
                            ui.close_menu();
                        }
                        ui.separator();
                        if let Some(doc) = self.documents.get(id) {
                            if let Some(ref path) = doc.path {
                                if ui.button("Copy Full Path").clicked() {
                                    self.internal_clipboard = path.to_string_lossy().to_string();
                                    ui.close_menu();
                                }
                            }
                        }
                    });

                    // Vertical separator between tabs
                    ui.painter().line_segment(
                        [tab_rect.right_top(), tab_rect.right_bottom()],
                        egui::Stroke::new(1.0, sep),
                    );
                }
            }

            // New tab button
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add(egui::Button::new(egui::RichText::new("+").size(16.0)).frame(false))
                    .clicked()
                {
                    self.new_document();
                }
            });
        });
    }

    /// Render the main editor area (gutter + text)
    pub fn editor_area(&mut self, ui: &mut egui::Ui) {
        if let Some(doc_id) = self.active_doc {
            // Extract the colors we need instead of cloning the whole Theme per frame.
            let (gutter_fg, current_line_bg, selection_bg, cursor_color) = {
                let theme = self.theme_manager.active_theme();
                (
                    hex_to_color32(&theme.editor_colors.gutter_fg)
                        .unwrap_or(egui::Color32::from_gray(100)),
                    hex_to_color32(&theme.editor_colors.current_line_bg)
                        .unwrap_or(egui::Color32::from_gray(40)),
                    hex_to_color32(&theme.editor_colors.selection_bg)
                        .unwrap_or(egui::Color32::from_rgb(38, 79, 120)),
                    hex_to_color32(&theme.editor_colors.foreground)
                        .unwrap_or(egui::Color32::from_gray(220)),
                )
            };

            // Rebuild the cached highlighter when the theme changes.
            let theme_name = self.theme_manager.active_theme().name.clone();
            if self.highlighter_theme != theme_name || self.highlighter.is_none() {
                self.highlighter = Some(SyntaxHighlighter::from_theme(
                    self.theme_manager.active_theme(),
                ));
                self.highlighter_theme = theme_name;
            }
            // Take the highlighter out so the scroll closure can borrow self.
            let highlighter = self.highlighter.take().expect("highlighter just built");

            // Get available space
            let available = ui.available_size();

            // Get document info needed for rendering
            let total_lines = self.documents[&doc_id].line_count().max(1);
            let line_height = self.font_size * 1.4;
            let language_id = self.documents[&doc_id].language_id.clone();

            // Create a scrollable area for the editor.
            egui::ScrollArea::both()
                .auto_shrink([false; 2])
                .show(ui, |ui| {
                    // Use inner viewport width so content size matches the scroll area
                    let inner_width = ui.available_width();

                    // Computed early so the cursor-draw pass below (which runs
                    // before the `ui.interact()` call that normally produces
                    // this same id/response) can check real focus state too.
                    // See the caret-visibility comment further down for why
                    // this must track *actual* egui focus and not just
                    // `self.find_visible` — a find/replace field, goto-line
                    // box, etc. can hold focus while the bar itself stays open
                    // or after the user clicks back into the document.
                    let editor_id = ui.id().with("editor_area");
                    let editor_has_input_focus = {
                        let current_focus = ui.ctx().memory(|m| m.focus());
                        current_focus == Some(editor_id) || current_focus.is_none()
                    };

                    // Get cursor position for rendering
                    let (cursor_line, cursor_col) = self.documents[&doc_id].cursor_line_col();

                    // Get selection info for rendering
                    let (sel_start, sel_end) = self.documents[&doc_id].primary_selection().range();
                    let has_selection = sel_start != sel_end;

                    // Text area horizontal offset
                    let text_x = if self.show_line_numbers {
                        GUTTER_WIDTH + 8.0
                    } else {
                        8.0
                    };

                    // Monospace character width — needed for click-to-column and content width.
                    let char_width = {
                        let fid = egui::FontId::monospace(self.font_size);
                        ui.painter()
                            .layout("M".to_string(), fid, egui::Color32::WHITE, f32::INFINITY)
                            .rect
                            .width()
                            .max(1.0)
                    };

                    // Content width based on the longest line so horizontal scrolling
                    // works. max_line_chars() scans the whole document, so cache it
                    // keyed by (document, revision) instead of recomputing per frame.
                    let content_width = {
                        let doc = &self.documents[&doc_id];
                        let rev = doc.revision();
                        let max_chars = match self.max_line_cache {
                            Some((id, cached_rev, value)) if id == doc_id && cached_rev == rev => {
                                value
                            }
                            _ => {
                                let value = doc.max_line_chars();
                                self.max_line_cache = Some((doc_id, rev, value));
                                value
                            }
                        };
                        (text_x + max_chars as f32 * char_width + 20.0).max(inner_width)
                    };

                    let content_top = ui.cursor().min.y;
                    let clip = ui.clip_rect();

                    // Viewport culling: compute visible line range
                    let first_line =
                        ((clip.min.y - content_top) / line_height).floor().max(0.0) as usize;
                    let last_line = ((clip.max.y - content_top) / line_height).ceil() as usize;
                    let first_line = first_line.saturating_sub(1);
                    let last_line = (last_line + 1).min(total_lines);

                    // Gutter / editor separator line (draw once, not per-line)
                    if self.show_line_numbers {
                        let sep_x = text_x - 4.0;
                        let sep_color = gutter_fg.gamma_multiply(0.3);
                        ui.painter().line_segment(
                            [
                                ui.cursor().min + egui::vec2(sep_x, 0.0),
                                ui.cursor().min
                                    + egui::vec2(sep_x, total_lines as f32 * line_height),
                            ],
                            egui::Stroke::new(1.0, sep_color),
                        );
                    }

                    let small_font = egui::FontId::monospace(self.font_size * 0.85);

                    // Render each visible line
                    for line_idx in first_line..last_line {
                        let doc = &self.documents[&doc_id];
                        let line_text = doc.line(line_idx);
                        // Remove trailing newline for display
                        let display_text = line_text.trim_end_matches('\n').trim_end_matches('\r');

                        let line_y = line_idx as f32 * line_height;
                        let is_current_line = line_idx == cursor_line;

                        // Gutter (line number)
                        if self.show_line_numbers {
                            let gutter_rect = egui::Rect::from_min_size(
                                ui.cursor().min + egui::vec2(0.0, line_y),
                                egui::vec2(GUTTER_WIDTH, line_height),
                            );

                            // Current line highlight in gutter
                            if is_current_line && self.highlight_current_line {
                                ui.painter().rect_filled(gutter_rect, 0.0, current_line_bg);
                            }

                            let line_num_str = format!("{}", line_idx + 1);
                            ui.painter().text(
                                gutter_rect.right_top() - egui::vec2(8.0, -4.0),
                                egui::Align2::RIGHT_TOP,
                                &line_num_str,
                                small_font.clone(),
                                gutter_fg,
                            );
                        }

                        // Current line highlight
                        if is_current_line && self.highlight_current_line {
                            let highlight_rect = egui::Rect::from_min_size(
                                ui.cursor().min + egui::vec2(text_x - 4.0, line_y),
                                egui::vec2(available.x - text_x, line_height),
                            );
                            ui.painter()
                                .rect_filled(highlight_rect, 0.0, current_line_bg);
                        }

                        // Render text selection highlight
                        if has_selection {
                            let line_start = doc.line_start_byte(line_idx);
                            let line_end = line_start + display_text.len();
                            let highlight_start = sel_start.max(line_start);
                            let highlight_end = sel_end.min(line_end);

                            if highlight_start < highlight_end {
                                // Snap offsets to char boundaries to avoid panics on
                                // multibyte characters (e.g. non-ASCII text).
                                let sel_start_in_line = floor_char_boundary(
                                    display_text,
                                    highlight_start - line_start,
                                );
                                let sel_end_in_line = ceil_char_boundary(
                                    display_text,
                                    highlight_end - line_start,
                                );

                                let text_before_sel = &display_text[..sel_start_in_line];
                                let selected_text =
                                    &display_text[sel_start_in_line..sel_end_in_line];

                                let sel_prefix_width = prefix_width(ui, text_before_sel, self.font_size);
                                let sel_width = prefix_width(ui, selected_text, self.font_size);

                                let highlight_rect = egui::Rect::from_min_size(
                                    ui.cursor().min + egui::vec2(text_x + sel_prefix_width, line_y),
                                    egui::vec2(sel_width, line_height),
                                );
                                ui.painter().rect_filled(highlight_rect, 0.0, selection_bg);
                            }
                        }

                        // Render syntax highlighted text
                        let text_pos = ui.cursor().min + egui::vec2(text_x, line_y + 2.0);

                        if !display_text.is_empty() {
                            highlighter.render_line(
                                ui,
                                text_pos,
                                display_text,
                                language_id.as_deref(),
                                self.font_size,
                            );
                        }

                        // Draw cursor on current line.
                        //
                        // Gated on `editor_has_input_focus` (computed above from real
                        // egui focus, not `self.find_visible`): this custom caret used
                        // to be painted unconditionally based only on the document
                        // cursor position, with no check on whether the editor
                        // actually held keyboard focus. That made it look like the
                        // document still had focus (blinking caret in the text) even
                        // while the user was typing into the find field. A first fix
                        // gated this on `!self.find_visible` instead, but that was
                        // wrong too: clicking back into the document while the find
                        // bar was still open (or open-but-just-closed) correctly gave
                        // the editor real focus back, yet the caret stayed hidden
                        // because the bar's `find_visible` flag hadn't changed. Keep
                        // this tied to actual focus, not to whether the find bar
                        // happens to be visible.
                        if is_current_line && editor_has_input_focus {
                            // Snap to a char boundary before slicing — cursor_col is a byte
                            // offset and may land inside a multibyte character.
                            let safe_col = floor_char_boundary(
                                display_text,
                                cursor_col.min(display_text.len()),
                            );
                            let text_before_cursor = &display_text[..safe_col];
                            let cursor_x = text_x + prefix_width(ui, text_before_cursor, self.font_size);
                            let cursor_y = line_y + 2.0;
                            let cursor_height = self.font_size * 1.2;

                            let time = ui.ctx().input(|i| i.time);
                            let time_since_active = time - self.cursor_last_active;
                            // Keep cursor solid for 600 ms after typing / moving; blink otherwise
                            let blink_on = if time_since_active < 0.6 {
                                true
                            } else {
                                (time % 1.0) < 0.5
                            };
                            if blink_on {
                                ui.painter().rect_filled(
                                    egui::Rect::from_min_size(
                                        ui.cursor().min + egui::vec2(cursor_x, cursor_y),
                                        egui::vec2(2.0, cursor_height),
                                    ),
                                    0.0,
                                    cursor_color,
                                );
                            }
                            ui.ctx()
                                .request_repaint_after(std::time::Duration::from_millis(500));
                        }
                    }

                    // Set content size for scrolling and handle mouse/keyboard input.
                    // Use the exact document height so the view cannot scroll past the text.
                    // Keep the interaction rect at least as tall as the viewport so clicks
                    // in the blank area below short files still focus the editor.
                    let content_height = total_lines as f32 * line_height;
                    let viewport_height = ui.available_height();
                    let editor_height = content_height.max(viewport_height);
                    let editor_rect = egui::Rect::from_min_size(
                        ui.cursor().min,
                        egui::vec2(content_width, editor_height),
                    );
                    // `editor_id` computed earlier (before the cursor-draw pass above).
                    let response =
                        ui.interact(editor_rect, editor_id, egui::Sense::click_and_drag());

                    // Request focus on click
                    if response.clicked() || response.drag_started() {
                        ui.memory_mut(|mem| mem.request_focus(editor_id));
                    }

                    // If editor had focus last frame but lost it, and user didn't click elsewhere, reclaim it.
                    // Don't reclaim focus while the find/replace bar is visible so the user can type in it.
                    //
                    // Both `!self.find_visible` guards below (here and at the
                    // default-focus check) are load-bearing: this editor area
                    // is a custom-drawn widget that aggressively re-claims
                    // egui keyboard focus whenever nothing else holds it, and
                    // egui's `Context::wants_keyboard_input()` can't tell that
                    // apart from a real `TextEdit` wanting to type. A past bug
                    // (see the Ctrl+F/F3 handler in app.rs) gated the find
                    // shortcut on `wants_keyboard_input()`, which was true
                    // whenever the editor held focus — i.e. almost always —
                    // so Ctrl+F silently did nothing while editing. If these
                    // `find_visible` guards are ever removed or weakened, the
                    // editor will steal focus back from the find/replace
                    // fields while the user is typing a search.
                    if self.editor_had_focus && !self.find_visible {
                        let current_focus = ui.ctx().memory(|m| m.focus());
                        if current_focus != Some(editor_id) {
                            let clicked_elsewhere = ui.ctx().input(|i| {
                                i.pointer.any_click()
                                    && i.pointer
                                        .interact_pos()
                                        .map_or(false, |pos| !response.rect.contains(pos))
                            });
                            if !clicked_elsewhere {
                                ui.memory_mut(|mem| mem.request_focus(editor_id));
                            }
                        }
                    }

                    // Default focus: if no widget has focus, give it to the editor
                    // so typing works immediately without requiring a manual click first.
                    // Skip this while the find bar is open so it can retain focus.
                    let has_any_focus = ui.ctx().memory(|m| m.focus()).is_some();
                    if !has_any_focus && !self.find_visible {
                        ui.memory_mut(|mem| mem.request_focus(editor_id));
                    }

                    // Only process keyboard input when editor is focused
                    if response.has_focus() || !has_any_focus {
                        self.handle_editor_input(ui, doc_id);

                        // Re-assert focus after navigation keys to prevent egui from stealing it
                        if response.has_focus() {
                            let nav_key_pressed = ui.ctx().input(|i| {
                                i.key_pressed(egui::Key::ArrowLeft)
                                    || i.key_pressed(egui::Key::ArrowRight)
                                    || i.key_pressed(egui::Key::ArrowUp)
                                    || i.key_pressed(egui::Key::ArrowDown)
                                    || i.key_pressed(egui::Key::Backspace)
                                    || i.key_pressed(egui::Key::Delete)
                                    || i.key_pressed(egui::Key::Home)
                                    || i.key_pressed(egui::Key::End)
                                    || i.key_pressed(egui::Key::PageUp)
                                    || i.key_pressed(egui::Key::PageDown)
                            });
                            if nav_key_pressed {
                                ui.memory_mut(|mem| mem.request_focus(editor_id));
                            }
                        }
                    }

                    // Handle double click (select word under cursor)
                    if response.double_clicked() {
                        self.cursor_last_active = ui.ctx().input(|i| i.time);
                        if let Some(pointer_pos) = response.interact_pointer_pos() {
                            let local_pos = pointer_pos - response.rect.min;
                            let clicked_line = (local_pos.y / line_height) as usize;
                            let clicked_line = clicked_line.min(total_lines.saturating_sub(1));
                            let click_x_in_text = local_pos.x - text_x;

                            if let Some(doc) = self.documents.get_mut(&doc_id) {
                                let line_start = doc.line_start_byte(clicked_line);
                                let line_text = doc.line(clicked_line);
                                let display_text = line_text
                                    .trim_end_matches('\n')
                                    .trim_end_matches('\r');
                                let col = pixel_to_byte_col(display_text, click_x_in_text, char_width);
                                let pos = line_start + col;
                                let (word_start, word_end) = doc.word_range_at(pos);
                                doc.set_selections(vec![nr_core::Selection::new(
                                    word_start, word_end,
                                )]);
                            }
                        }
                    }

                    // Handle single click (position cursor, clear selection)
                    if response.clicked() && !response.double_clicked() {
                        self.cursor_last_active = ui.ctx().input(|i| i.time);
                        if let Some(pointer_pos) = response.interact_pointer_pos() {
                            let local_pos = pointer_pos - response.rect.min;
                            let clicked_line = (local_pos.y / line_height) as usize;
                            let clicked_line = clicked_line.min(total_lines.saturating_sub(1));
                            let click_x_in_text = local_pos.x - text_x;

                            if let Some(doc) = self.documents.get_mut(&doc_id) {
                                let line_text = doc.line(clicked_line);
                                let display_text = line_text
                                    .trim_end_matches('\n')
                                    .trim_end_matches('\r');
                                let byte_col = pixel_to_byte_col(
                                    display_text,
                                    click_x_in_text,
                                    char_width,
                                );
                                doc.set_cursor_line_col(clicked_line, byte_col);
                            }
                        }
                    }

                    // Handle drag selection
                    if response.drag_started() {
                        self.cursor_last_active = ui.ctx().input(|i| i.time);
                        if let Some(pointer_pos) = response.interact_pointer_pos() {
                            let local_pos = pointer_pos - response.rect.min;
                            let line = (local_pos.y / line_height) as usize;
                            let line = line.min(total_lines.saturating_sub(1));
                            let click_x_in_text = local_pos.x - text_x;

                            if let Some(doc) = self.documents.get_mut(&doc_id) {
                                let line_start = doc.line_start_byte(line);
                                let line_text = doc.line(line);
                                let display_text = line_text
                                    .trim_end_matches('\n')
                                    .trim_end_matches('\r');
                                let col = pixel_to_byte_col(display_text, click_x_in_text, char_width);
                                let pos = line_start + col;
                                doc.set_selections(vec![nr_core::Selection::new(pos, pos)]);
                            }
                        }
                    }

                    if response.dragged() {
                        self.cursor_last_active = ui.ctx().input(|i| i.time);
                        let pointer_pos = ui.ctx().input(|i| i.pointer.latest_pos());
                        if let Some(pointer_pos) = pointer_pos {
                            let local_pos = pointer_pos - response.rect.min;
                            let line = (local_pos.y / line_height) as usize;
                            let line = line.min(total_lines.saturating_sub(1));
                            let click_x_in_text = local_pos.x - text_x;

                            if let Some(doc) = self.documents.get_mut(&doc_id) {
                                let line_start = doc.line_start_byte(line);
                                let line_text = doc.line(line);
                                let display_text = line_text
                                    .trim_end_matches('\n')
                                    .trim_end_matches('\r');
                                let col = pixel_to_byte_col(display_text, click_x_in_text, char_width);
                                let pos = line_start + col;
                                doc.set_primary_head(pos);
                            }
                        }
                    }

                    // Right-click context menu with cut / copy / paste
                    response.context_menu(|ui| {
                        let has_sel = self
                            .documents
                            .get(&doc_id)
                            .map(|doc| {
                                let (s, e) = doc.primary_selection().range();
                                s != e
                            })
                            .unwrap_or(false);

                        if ui
                            .add_enabled(has_sel, egui::Button::new("Cut"))
                            .clicked()
                        {
                            self.cut();
                            ui.close_menu();
                        }
                        if ui
                            .add_enabled(has_sel, egui::Button::new("Copy"))
                            .clicked()
                        {
                            self.copy();
                            ui.close_menu();
                        }
                        if ui.button("Paste").clicked() {
                            self.paste();
                            ui.close_menu();
                        }
                        ui.separator();
                        if ui.button("Select All").clicked() {
                            if let Some(doc) = self.documents.get_mut(&doc_id) {
                                let len = doc.len();
                                doc.set_selections(vec![nr_core::Selection::new(0, len)]);
                            }
                            ui.close_menu();
                        }
                    });

                    // Auto-scroll to keep cursor visible after keyboard navigation or find.
                    // scroll_to_cursor is set by find_next/find_previous which run inside
                    // the find bar panel — before editor_area — so the cursor position
                    // appears unchanged here even though the cursor moved.
                    let (new_cursor_line, new_cursor_col) =
                        self.documents[&doc_id].cursor_line_col();
                    if new_cursor_line != cursor_line
                        || new_cursor_col != cursor_col
                        || self.scroll_to_cursor
                    {
                        self.scroll_to_cursor = false;
                        let cursor_line_text = self.documents[&doc_id].line(new_cursor_line);
                        let display_text = cursor_line_text
                            .trim_end_matches('\n')
                            .trim_end_matches('\r');
                        let safe_col = floor_char_boundary(
                            display_text,
                            new_cursor_col.min(display_text.len()),
                        );
                        let text_before_cursor = &display_text[..safe_col];
                        let cursor_x = text_x + prefix_width(ui, text_before_cursor, self.font_size);
                        let cursor_y = new_cursor_line as f32 * line_height + 2.0;
                        let cursor_height = self.font_size * 1.2;

                        let cursor_rect = egui::Rect::from_min_size(
                            ui.cursor().min + egui::vec2(cursor_x, cursor_y),
                            egui::vec2(2.0, cursor_height),
                        );

                        // Add a small margin so the cursor isn't flush against the viewport edge.
                        ui.scroll_to_rect(cursor_rect.expand(4.0), None);
                    }

                    // Ensure the scroll area knows the true content bounds so scrolling
                    // is constrained to the actual document size (both axes).
                    ui.allocate_space(egui::vec2(content_width, content_height));

                    // Track focus state for next frame
                    self.editor_had_focus = ui.ctx().memory(|m| m.focus()) == Some(editor_id);
                });

            // Put the highlighter back for the next frame.
            self.highlighter = Some(highlighter);
        } else {
            // No document open
            ui.centered_and_justified(|ui| {
                ui.label("No document open");
            });
        }
    }

    /// Handle keyboard input for text editing
    fn handle_editor_input(&mut self, ui: &mut egui::Ui, doc_id: nr_core::DocumentId) {
        let ctx = ui.ctx();

        // Reset blink timer when there is keyboard activity
        let had_keyboard_activity = ctx.input(|i| {
            i.events.iter().any(|e| {
                matches!(
                    e,
                    egui::Event::Text(_) | egui::Event::Key { pressed: true, .. }
                )
            })
        });
        if had_keyboard_activity {
            self.cursor_last_active = ctx.input(|i| i.time);
        }

        ctx.input(|i| {
            for event in &i.events {
                match event {
                    // Character input
                    egui::Event::Text(text) => {
                        // Only insert if not a shortcut
                        if !i.modifiers.ctrl && !i.modifiers.command && !i.modifiers.alt {
                            if let Some(doc) = self.documents.get_mut(&doc_id) {
                                doc.insert(text);
                            }
                        }
                    }

                    // Key presses
                    egui::Event::Key {
                        key,
                        pressed: true,
                        modifiers,
                        ..
                    } => {
                        if modifiers.ctrl || modifiers.command {
                            match key {
                                egui::Key::Z => {
                                    if modifiers.shift {
                                        if let Some(doc) = self.documents.get_mut(&doc_id) {
                                            doc.redo();
                                        }
                                    } else {
                                        if let Some(doc) = self.documents.get_mut(&doc_id) {
                                            doc.undo();
                                        }
                                    }
                                }
                                egui::Key::Y => {
                                    if let Some(doc) = self.documents.get_mut(&doc_id) {
                                        doc.redo();
                                    }
                                }
                                egui::Key::A => {
                                    if let Some(doc) = self.documents.get_mut(&doc_id) {
                                        let len = doc.len();
                                        doc.set_selections(vec![nr_core::Selection::new(0, len)]);
                                    }
                                }
                                egui::Key::X => {
                                    self.cut();
                                }
                                egui::Key::C => {
                                    self.copy();
                                }
                                egui::Key::V => {
                                    self.paste();
                                }
                                egui::Key::D => {
                                    if let Some(doc) = self.documents.get_mut(&doc_id) {
                                        doc.duplicate_line();
                                    }
                                }
                                egui::Key::K => {
                                    if modifiers.shift {
                                        if let Some(doc) = self.documents.get_mut(&doc_id) {
                                            doc.delete_line();
                                        }
                                    }
                                }
                                egui::Key::ArrowLeft => {
                                    if let Some(doc) = self.documents.get_mut(&doc_id) {
                                        doc.move_cursor(
                                            nr_core::Movement::WordLeft,
                                            modifiers.shift,
                                        );
                                    }
                                }
                                egui::Key::ArrowRight => {
                                    if let Some(doc) = self.documents.get_mut(&doc_id) {
                                        doc.move_cursor(
                                            nr_core::Movement::WordRight,
                                            modifiers.shift,
                                        );
                                    }
                                }
                                egui::Key::Home => {
                                    if let Some(doc) = self.documents.get_mut(&doc_id) {
                                        doc.move_cursor(
                                            nr_core::Movement::DocumentStart,
                                            modifiers.shift,
                                        );
                                    }
                                }
                                egui::Key::End => {
                                    if let Some(doc) = self.documents.get_mut(&doc_id) {
                                        doc.move_cursor(
                                            nr_core::Movement::DocumentEnd,
                                            modifiers.shift,
                                        );
                                    }
                                }
                                egui::Key::Backspace => {
                                    if let Some(doc) = self.documents.get_mut(&doc_id) {
                                        if modifiers.shift {
                                            doc.delete_to_line_start();
                                        } else {
                                            doc.delete_word_left();
                                        }
                                    }
                                }
                                egui::Key::Delete => {
                                    if let Some(doc) = self.documents.get_mut(&doc_id) {
                                        if modifiers.shift {
                                            doc.delete_to_line_end();
                                        } else {
                                            doc.delete_word_right();
                                        }
                                    }
                                }
                                _ => {}
                            }
                        } else if modifiers.alt {
                            match key {
                                egui::Key::ArrowUp => {
                                    if let Some(doc) = self.documents.get_mut(&doc_id) {
                                        doc.move_line_up();
                                    }
                                }
                                egui::Key::ArrowDown => {
                                    if let Some(doc) = self.documents.get_mut(&doc_id) {
                                        doc.move_line_down();
                                    }
                                }
                                // Alt+Shift+F — Format Document
                                egui::Key::F if modifiers.shift => {
                                    self.format_document();
                                }
                                _ => {}
                            }
                        } else {
                            match key {
                                egui::Key::Enter => {
                                    // This handler only runs when the editor itself has
                                    // focus, so the newline always belongs to the editor
                                    // (the find bar handles its own Enter).
                                    if let Some(doc) = self.documents.get_mut(&doc_id) {
                                        doc.insert_newline();
                                    }
                                }
                                egui::Key::Backspace => {
                                    if let Some(doc) = self.documents.get_mut(&doc_id) {
                                        doc.backspace();
                                    }
                                }
                                egui::Key::Delete => {
                                    if let Some(doc) = self.documents.get_mut(&doc_id) {
                                        doc.delete_forward();
                                    }
                                }
                                egui::Key::Tab => {
                                    if let Some(doc) = self.documents.get_mut(&doc_id) {
                                        if doc.settings.use_spaces {
                                            let spaces = " ".repeat(doc.settings.tab_size);
                                            doc.insert(&spaces);
                                        } else {
                                            doc.insert("\t");
                                        }
                                    }
                                }
                                egui::Key::ArrowLeft => {
                                    if let Some(doc) = self.documents.get_mut(&doc_id) {
                                        doc.move_cursor(nr_core::Movement::Left, modifiers.shift);
                                    }
                                }
                                egui::Key::ArrowRight => {
                                    if let Some(doc) = self.documents.get_mut(&doc_id) {
                                        doc.move_cursor(nr_core::Movement::Right, modifiers.shift);
                                    }
                                }
                                egui::Key::ArrowUp => {
                                    if let Some(doc) = self.documents.get_mut(&doc_id) {
                                        doc.move_cursor(nr_core::Movement::Up, modifiers.shift);
                                    }
                                }
                                egui::Key::ArrowDown => {
                                    if let Some(doc) = self.documents.get_mut(&doc_id) {
                                        doc.move_cursor(nr_core::Movement::Down, modifiers.shift);
                                    }
                                }
                                egui::Key::Home => {
                                    if let Some(doc) = self.documents.get_mut(&doc_id) {
                                        doc.move_cursor(nr_core::Movement::Home, modifiers.shift);
                                    }
                                }
                                egui::Key::End => {
                                    if let Some(doc) = self.documents.get_mut(&doc_id) {
                                        doc.move_cursor(nr_core::Movement::End, modifiers.shift);
                                    }
                                }
                                egui::Key::PageUp => {
                                    if let Some(doc) = self.documents.get_mut(&doc_id) {
                                        doc.move_cursor(nr_core::Movement::PageUp, modifiers.shift);
                                    }
                                }
                                egui::Key::PageDown => {
                                    if let Some(doc) = self.documents.get_mut(&doc_id) {
                                        doc.move_cursor(
                                            nr_core::Movement::PageDown,
                                            modifiers.shift,
                                        );
                                    }
                                }
                                _ => {}
                            }
                        }
                    }
                    _ => {}
                }
            }
        });
    }
}

/// Convert hex color string to egui Color32
fn hex_to_color32(hex: &str) -> Option<egui::Color32> {
    let hex = hex.trim_start_matches('#');

    if hex.len() == 6 {
        let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
        let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
        let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
        Some(egui::Color32::from_rgb(r, g, b))
    } else if hex.len() == 8 {
        let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
        let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
        let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
        let a = u8::from_str_radix(&hex[6..8], 16).ok()?;
        // unmultiplied: theme files store straight alpha, not premultiplied
        Some(egui::Color32::from_rgba_unmultiplied(r, g, b, a))
    } else {
        None
    }
}

/// Measure the pixel width of a text prefix using a monospace font.
/// Centralises the layout() call used for both cursor drawing and auto-scroll.
fn prefix_width(ui: &egui::Ui, text: &str, font_size: f32) -> f32 {
    if text.is_empty() {
        return 0.0;
    }
    let font_id = egui::FontId::monospace(font_size);
    ui.painter()
        .layout(
            text.to_string(),
            font_id,
            egui::Color32::WHITE,
            f32::INFINITY,
        )
        .rect
        .width()
}

/// Convert a pixel x-offset within a line to a BYTE column, rounding to the
/// nearest character. Correct for multibyte UTF-8 lines (char count != byte
/// offset) — the caller gets a valid char boundary by construction.
fn pixel_to_byte_col(display_text: &str, x_in_text: f32, char_width: f32) -> usize {
    let char_col = ((x_in_text / char_width) + 0.5).max(0.0) as usize;
    display_text
        .char_indices()
        .nth(char_col)
        .map(|(i, _)| i)
        .unwrap_or(display_text.len())
}

/// Return the largest byte index ≤ `byte` that falls on a UTF-8 char boundary in `s`.
fn floor_char_boundary(s: &str, byte: usize) -> usize {
    let byte = byte.min(s.len());
    let mut b = byte;
    while b > 0 && !s.is_char_boundary(b) {
        b -= 1;
    }
    b
}

/// Return the smallest byte index ≥ `byte` that falls on a UTF-8 char boundary in `s`.
fn ceil_char_boundary(s: &str, byte: usize) -> usize {
    let mut b = byte.min(s.len());
    while b < s.len() && !s.is_char_boundary(b) {
        b += 1;
    }
    b
}
