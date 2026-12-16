//! Editor view implementation - the main text editing area with syntax highlighting
//!
//! This is the core editing surface where text is displayed and edited.
//! It includes the gutter (line numbers), the text area with syntax coloring,
//! and handles keyboard input for text editing.

use super::syntax_highlighter::SyntaxHighlighter;
use crate::app::AtramentumApp;
use eframe::egui;

/// Width of the gutter area for line numbers
const GUTTER_WIDTH: f32 = 50.0;
/// A single visible row when word wrap splits a document line.
struct Row {
    line: usize,
    start_byte: usize,
    end_byte: usize,
}

impl Row {
    fn text<'a>(&self, full_display: &'a str) -> &'a str {
        &full_display[self.start_byte..self.end_byte]
    }
}

/// Render a path for display/clipboard, stripping the Windows
/// extended-length prefix (`\\?\`) that `std::fs::canonicalize` returns.
/// Only stripped for ordinary drive paths (`\\?\C:\...` -> `C:\...`);
/// `\\?\UNC\server\share` becomes `\\server\share`. Anything else is left
/// untouched.
fn display_path(path: &std::path::Path) -> String {
    let s = path.to_string_lossy();
    if let Some(rest) = s.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{}", rest)
    } else if let Some(rest) = s.strip_prefix(r"\\?\") {
        let is_drive_path = rest.len() >= 2
            && rest.as_bytes()[0].is_ascii_alphabetic()
            && rest.as_bytes()[1] == b':';
        if is_drive_path {
            rest.to_string()
        } else {
            s.into_owned()
        }
    } else {
        s.into_owned()
    }
}

/// Open the system file explorer at the folder containing `path`.
fn open_in_explorer(path: &std::path::Path) {
    let Some(folder) = path.parent() else { return };
    #[cfg(windows)]
    {
        let _ = std::process::Command::new("explorer").arg(folder).spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open").arg(folder).spawn();
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let _ = std::process::Command::new("xdg-open").arg(folder).spawn();
    }
}

/// Working directory a terminal should open in for `path`: the containing
/// folder with the canonicalize `\\?\` verbatim prefix stripped. Passing a
/// verbatim path to PowerShell makes it set its location to a
/// provider-qualified path, so the prompt becomes
/// `PS Microsoft.PowerShell.Core\FileSystem::\\?\C:\...>` instead of
/// the plain `PS C:\...>`.
fn terminal_cwd(path: &std::path::Path) -> Option<std::path::PathBuf> {
    // `Path::parent` of a bare file name is `Some("")`, not `None` — an
    // empty folder is useless for a shell, so treat it as absent.
    let folder = path.parent()?;
    if folder.as_os_str().is_empty() {
        return None;
    }
    Some(std::path::PathBuf::from(display_path(folder)))
}

/// Open a terminal window at the folder containing `path`.
fn open_in_terminal(path: &std::path::Path) {
    let Some(folder) = terminal_cwd(path) else {
        return;
    };
    // The GUI binary has no console of its own, so spawning a console
    // process gives it a fresh window. `-NoExit` keeps PowerShell open
    // after the Set-Location completes.
    #[cfg(windows)]
    {
        let _ = std::process::Command::new("powershell")
            .args(["-NoExit", "-Command", "Set-Location", "-LiteralPath"])
            .arg(&folder)
            .spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open")
            .args(["-a", "Terminal"])
            .arg(folder)
            .spawn();
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let _ = std::process::Command::new("x-terminal-emulator")
            .arg("-e")
            .arg(format!("cd {} && exec $SHELL", folder.to_string_lossy()))
            .spawn();
    }
}

impl AtramentumApp {
    /// Render the tab bar below the toolbar
    pub fn tab_bar_content(&mut self, ui: &mut egui::Ui) {
        let tab_height = 30.0;
        // Extract the colors we need instead of cloning the whole Theme per frame.
        let (accent, sep, tab_active_bg, tab_inactive_bg, tab_active_fg, tab_inactive_fg) = {
            let theme = self.theme_manager.active_theme();
            (
                theme.accent_color(),
                theme.separator_color(),
                hex_to_color32(&theme.ui_colors.tab_active_bg).unwrap_or(theme.editor_bg_color()),
                hex_to_color32(&theme.ui_colors.tab_inactive_bg).unwrap_or(theme.ui_bg_color()),
                hex_to_color32(&theme.ui_colors.tab_active_fg).unwrap_or(theme.editor_fg_color()),
                hex_to_color32(&theme.ui_colors.tab_inactive_fg).unwrap_or(theme.editor_fg_color()),
            )
        };

        // Same hover tint the tabs' close button uses: 30% brighter fill.
        let hover_tint = |c: egui::Color32| {
            let [r, g, b, a] = c.to_array();
            egui::Color32::from_rgba_unmultiplied(
                ((r as u16 * 13) / 10).min(255) as u8,
                ((g as u16 * 13) / 10).min(255) as u8,
                ((b as u16 * 13) / 10).min(255) as u8,
                a,
            )
        };

        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(0.0, 0.0);
            // Top of the tab row, so the new-tab button lines up with the tabs
            // however many of them there are.
            let row_top = ui.cursor().top();

            // Render tabs
            let active_id = self.active_doc;
            let tab_order = self.tab_order.clone();

            for id in &tab_order {
                if let Some(doc) = self.documents.get(id) {
                    let is_active = active_id == Some(*id);
                    let title = doc.display_title();
                    let is_modified = doc.is_modified();

                    // Tab styling with clear visual separation
                    let bg = if is_active {
                        tab_active_bg
                    } else {
                        tab_inactive_bg
                    };
                    let fg = if is_active {
                        tab_active_fg
                    } else {
                        tab_inactive_fg
                    };

                    // Build tab label with modification indicator
                    let label_text = if is_modified {
                        format!("{} ●", title)
                    } else {
                        title.clone()
                    };

                    let tab_text = if is_active {
                        egui::RichText::new(&label_text)
                            .color(fg)
                            .size(13.0)
                            .strong()
                    } else {
                        egui::RichText::new(&label_text).color(fg).size(13.0)
                    };

                    let show_close = self.config.settings.ui.tab_close_buttons;
                    let title_min_width = if show_close { 100.0 } else { 120.0 };

                    let title_response = ui.add(
                        egui::Button::new(tab_text)
                            .fill(bg)
                            .stroke(egui::Stroke::new(1.0_f32, sep))
                            .min_size(egui::vec2(title_min_width, tab_height - 2.0))
                            .rounding(egui::Rounding {
                                nw: 4.0,
                                ne: if show_close { 0.0 } else { 4.0 },
                                sw: 0.0,
                                se: 0.0,
                            }),
                    );

                    let mut tab_hovered = title_response.hovered();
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
                        let close_bg = if close_hovered { hover_tint(bg) } else { bg };
                        let close_response = ui.add(
                            egui::Button::new(close_text)
                                .fill(close_bg)
                                .stroke(egui::Stroke::new(1.0_f32, sep))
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
                        tab_hovered |= close_hovered;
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

                    // Hover tooltip: full path of the file ("Unsaved
                    // document" when there is no path on disk yet).
                    let full_path = self.documents.get(id).and_then(|doc| doc.path.clone());
                    let hover_text = match &full_path {
                        Some(path) => display_path(path),
                        None => "Unsaved document".to_string(),
                    };

                    // Right-click opens the tab menu from the raw press
                    // event, not from egui 0.24's `Response::context_menu`
                    // (which needs the button still down next frame) nor from
                    // `secondary_clicked()` (which depends on egui's click
                    // bookkeeping). This works for quick, long or coalesced
                    // presses alike.
                    let secondary_press = if tab_hovered
                        && !self.tab_context_menu.as_ref().map_or(false, |m| {
                            m.rect.contains(
                                ui.input(|i| i.pointer.interact_pos().unwrap_or(egui::Pos2::ZERO)),
                            )
                        }) {
                        ui.input(|i| {
                            i.events.iter().rev().find_map(|event| match event {
                                egui::Event::PointerButton {
                                    pos,
                                    button: egui::PointerButton::Secondary,
                                    pressed: true,
                                    ..
                                } if tab_rect.contains(*pos) => Some(*pos),
                                _ => None,
                            })
                        })
                    } else {
                        None
                    };
                    if let Some(pos) = secondary_press {
                        self.tab_context_menu = Some(crate::app::TabContextMenu {
                            doc_id: *id,
                            pos,
                            rect: egui::Rect::NOTHING,
                            just_opened: true,
                        });
                        ui.ctx().request_repaint();
                    }

                    // Keep the full-path tooltip off while the menu is open:
                    // it is rendered above menus and would cover the items.
                    if self.tab_context_menu.is_none() {
                        let _ = title_response.on_hover_text(hover_text);
                    }

                    // Vertical separator between tabs
                    ui.painter().line_segment(
                        [tab_rect.right_top(), tab_rect.right_bottom()],
                        egui::Stroke::new(1.0_f32, sep),
                    );
                }
            }

            // New tab button: same footprint, border, background and hover
            // tint as the tabs' close button (it used to be a bare 16 px "+"
            // with no frame, too small to hit and easy to miss), pinned to
            // the right edge of the bar.
            let new_size = egui::vec2(20.0, tab_height - 2.0);
            let new_rect = egui::Rect::from_min_size(
                egui::pos2(ui.max_rect().right() - new_size.x, row_top),
                new_size,
            );
            let new_hovered = ui.rect_contains_pointer(new_rect);
            let new_bg = if new_hovered {
                hover_tint(tab_inactive_bg)
            } else {
                tab_inactive_bg
            };
            let new_response = ui.put(
                new_rect,
                egui::Button::new(egui::RichText::new("+").color(tab_inactive_fg).size(14.0))
                    .fill(new_bg)
                    .stroke(egui::Stroke::new(1.0_f32, sep))
                    .rounding(egui::Rounding {
                        nw: 0.0,
                        ne: 4.0,
                        sw: 0.0,
                        se: 0.0,
                    }),
            );
            if new_response.clicked() {
                self.new_document();
            }
            let _ = new_response.on_hover_text("New tab (Ctrl+N)");
        });

        self.show_tab_context_menu(ui);
    }

    /// Draw the open tab right-click menu (see `TabContextMenu`).
    fn show_tab_context_menu(&mut self, ui: &mut egui::Ui) {
        let Some(mut menu) = self.tab_context_menu.clone() else {
            return;
        };
        let ctx = ui.ctx().clone();
        if !self.documents.contains_key(&menu.doc_id) {
            self.tab_context_menu = None;
            return;
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.tab_context_menu = None;
            return;
        }
        if !menu.just_opened
            && ctx.input(|i| i.pointer.any_pressed())
            && !ctx.input(|i| {
                i.pointer
                    .interact_pos()
                    .map_or(false, |p| menu.rect.contains(p))
            })
        {
            self.tab_context_menu = None;
            return;
        }
        menu.just_opened = false;

        let full_path = self
            .documents
            .get(&menu.doc_id)
            .and_then(|doc| doc.path.clone());
        let has_path = full_path.is_some();
        let doc_id = menu.doc_id;
        let mut close_menu = false;

        let area = egui::Area::new(egui::Id::new("atramentum_tab_context_menu"))
            .order(egui::Order::Foreground)
            .fixed_pos(menu.pos)
            .constrain_to(ctx.screen_rect())
            .interactable(true)
            .show(&ctx, |ui| {
                // Match egui's own menu-bar popups: flat items that only get
                // a background while hovered, not every row looking selected.
                ui.style_mut().spacing.button_padding = egui::vec2(2.0, 0.0);
                ui.style_mut().visuals.widgets.active.bg_stroke = egui::Stroke::NONE;
                ui.style_mut().visuals.widgets.hovered.bg_stroke = egui::Stroke::NONE;
                ui.style_mut().visuals.widgets.inactive.weak_bg_fill = egui::Color32::TRANSPARENT;
                ui.style_mut().visuals.widgets.inactive.bg_stroke = egui::Stroke::NONE;
                egui::Frame::menu(ui.style()).show(ui, |ui| {
                    ui.set_min_width(200.0);
                    ui.set_max_width(240.0);
                    ui.with_layout(egui::Layout::top_down_justified(egui::Align::LEFT), |ui| {
                        if ui.button("Close").clicked() {
                            self.close_tab(doc_id);
                            close_menu = true;
                        }
                        if ui.button("Close Others").clicked() {
                            let to_close: Vec<_> = self
                                .tab_order
                                .iter()
                                .filter(|&&tid| tid != doc_id)
                                .copied()
                                .collect();
                            for close_id in to_close {
                                self.force_close_tab(close_id);
                            }
                            close_menu = true;
                        }
                        if ui.button("Close All").clicked() {
                            self.close_all_tabs();
                            close_menu = true;
                        }
                        ui.separator();
                        if ui
                            .add_enabled(has_path, egui::Button::new("Copy Path"))
                            .clicked()
                        {
                            if let Some(ref path) = full_path {
                                let shown = display_path(path);
                                self.copy_to_clipboard(&shown);
                                self.set_status(&format!("Copied: {}", shown));
                            }
                            close_menu = true;
                        }
                        if ui
                            .add_enabled(has_path, egui::Button::new("Explore Folder"))
                            .clicked()
                        {
                            if let Some(ref path) = full_path {
                                open_in_explorer(path);
                            }
                            close_menu = true;
                        }
                        if ui
                            .add_enabled(has_path, egui::Button::new("Open Terminal Here"))
                            .clicked()
                        {
                            if let Some(ref path) = full_path {
                                open_in_terminal(path);
                            }
                            close_menu = true;
                        }
                        if ui
                            .add_enabled(has_path, egui::Button::new("Open from Directory"))
                            .clicked()
                        {
                            if let Some(ref path) = full_path {
                                if let Some(dir) = path.parent() {
                                    if let Some(picked) =
                                        rfd::FileDialog::new().set_directory(dir).pick_file()
                                    {
                                        self.open_file_path(picked);
                                    }
                                }
                            }
                            close_menu = true;
                        }
                        if ui
                            .add_enabled(has_path, egui::Button::new("Set as Working Folder"))
                            .clicked()
                        {
                            if let Some(ref path) = full_path {
                                if let Some(dir) = path.parent().map(|p| p.to_path_buf()) {
                                    self.open_folder(dir);
                                }
                            }
                            close_menu = true;
                        }
                    });
                });
            });

        menu.rect = area.response.rect;
        if close_menu {
            self.tab_context_menu = None;
        } else {
            self.tab_context_menu = Some(menu);
        }
    }

    /// Render the main editor area (gutter + text)
    pub fn editor_area(&mut self, ui: &mut egui::Ui) {
        // Markdown read-only preview: swaps in a completely separate,
        // self-contained render path (see markdown_preview.rs) and returns
        // before any of the normal editing/rendering code below runs.
        if self.should_show_markdown_preview() {
            if let Some(doc_id) = self.active_doc {
                self.render_markdown_preview(ui, doc_id);
                return;
            }
        }
        if let Some(doc_id) = self.active_doc {
            // Extract the colors we need instead of cloning the whole Theme per frame.
            let (gutter_fg, current_line_bg, selection_bg, selection_fg, cursor_color) = {
                let theme = self.theme_manager.active_theme();
                (
                    hex_to_color32(&theme.editor_colors.gutter_fg)
                        .unwrap_or(egui::Color32::from_gray(100)),
                    hex_to_color32(&theme.editor_colors.current_line_bg)
                        .unwrap_or(egui::Color32::from_gray(40)),
                    hex_to_color32(&theme.editor_colors.selection_bg)
                        .unwrap_or(egui::Color32::from_rgb(38, 79, 120)),
                    theme.selection_fg_color(),
                    theme.cursor_color(),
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
            let font_size = self.font_size;
            let language_id = self.documents[&doc_id].language_id.clone();

            // Create a scrollable area for the editor.
            // Drag-to-scroll is disabled so mouse drags can be used for text
            // selection instead of scrolling the viewport.
            egui::ScrollArea::both()
                .drag_to_scroll(false)
                .auto_shrink([false; 2])
                .show(ui, |ui| {
                    // Use inner viewport width so content size matches the scroll area
                    let inner_width = ui.available_width();

                    // Computed before the `ui.interact()` call below so both the
                    // interaction and the cursor-draw pass can check real focus
                    // state. This must track *actual* egui focus and not just
                    // `self.find_visible` — a find/replace field, goto-line
                    // box, etc. can hold focus while the bar itself stays open
                    // or after the user clicks back into the document.
                    let editor_id = ui.id().with("editor_area");
                    let editor_has_input_focus = {
                        let current_focus = ui.ctx().memory(|m| m.focus());
                        current_focus == Some(editor_id) || current_focus.is_none()
                    };

                    // Cursor position *before* this frame's input is processed.
                    // Rendering below uses the post-input position (captured after
                    // `handle_editor_input` runs); these pre-input values are kept
                    // only so the auto-scroll check at the end of the frame can
                    // detect whether the cursor moved. Byte-based column: the row
                    // geometry (`Row::start_byte`/`end_byte`) is in UTF-8 bytes.
                    let (pre_input_cursor_line, pre_input_cursor_col) =
                        self.documents[&doc_id].cursor_line_byte_col();

                    // Text area horizontal offset
                    let text_x = if self.show_line_numbers {
                        GUTTER_WIDTH + 8.0
                    } else {
                        8.0
                    };

                    // Monospace character pitch — used for word-wrap columns and the
                    // content width. egui rounds the pen advance to whole physical
                    // pixels but a galley's width ends at the last glyph's *unrounded*
                    // advance, so a single-glyph galley is slightly wider than the
                    // real pitch. Take the difference of two measurements to get the
                    // true per-character advance.
                    let char_width = {
                        let fid = egui::FontId::monospace(font_size);
                        let measure = |s: &str| {
                            ui.painter()
                                .layout(
                                    s.to_string(),
                                    fid.clone(),
                                    egui::Color32::WHITE,
                                    f32::INFINITY,
                                )
                                .rect
                                .width()
                        };
                        (measure("MM") - measure("M")).max(1.0)
                    };

                    // Wrap width in characters (monospace approximation).
                    let wrap_cols = if self.word_wrap {
                        ((inner_width - text_x) / char_width).max(1.0) as usize
                    } else {
                        usize::MAX
                    };

                    // Build display rows. When wrapping is off each document line is
                    // exactly one row; when on, long lines are split.
                    // NOTE: this pre-input build only feeds viewport culling and the
                    // interaction rect; the rows are rebuilt after input handling
                    // below and that post-input build is what gets rendered.
                    let (rows, _line_first_row) = {
                        let doc = &self.documents[&doc_id];
                        build_rows(doc, total_lines, self.word_wrap, wrap_cols)
                    };
                    let total_rows = rows.len().max(1);

                    // Content width based on the longest line so horizontal scrolling
                    // works, or the viewport width when wrapping. max_line_chars()
                    // scans the whole document, so cache it keyed by (document, revision).
                    let content_width = if self.word_wrap {
                        inner_width
                    } else {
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

                    // Viewport culling: compute visible row range
                    let first_row =
                        ((clip.min.y - content_top) / line_height).floor().max(0.0) as usize;
                    let last_row = ((clip.max.y - content_top) / line_height).ceil() as usize;
                    let first_row = first_row.saturating_sub(1);
                    let last_row = (last_row + 1).min(total_rows);

                    // Interaction, focus handling and keyboard input all run BEFORE
                    // the render pass below so freshly typed/deleted text and the
                    // caret are painted in the same frame the input is processed.
                    // (Painting first and applying input afterwards would leave both
                    // the text and the caret one keystroke behind until the next
                    // repaint.)
                    //
                    // Use the exact document height so the view cannot scroll past the
                    // text. Keep the interaction rect at least as tall as the viewport
                    // so clicks in the blank area below short files still focus the
                    // editor.
                    let content_height = total_rows as f32 * line_height;
                    let viewport_height = ui.available_height();
                    let editor_height = content_height.max(viewport_height);
                    let editor_rect = egui::Rect::from_min_size(
                        ui.cursor().min,
                        egui::vec2(content_width, editor_height),
                    );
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

                    // Keep PageUp/PageDown in sync with the real viewport height.
                    let visible_rows =
                        (response.rect.height() / line_height).floor().max(1.0) as usize;
                    if let Some(doc) = self.documents.get_mut(&doc_id) {
                        doc.set_page_lines(visible_rows);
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

                    // Rebuild display rows after editing so the render pass below and
                    // the scroll/cursor math use the current document geometry (e.g.,
                    // after inserting a newline).
                    let (rows, line_first_row) = {
                        let doc = &self.documents[&doc_id];
                        build_rows(doc, doc.line_count().max(1), self.word_wrap, wrap_cols)
                    };
                    let total_rows = rows.len().max(1);
                    let content_height = total_rows as f32 * line_height;
                    // Re-clamp the culling range (computed from pre-input geometry
                    // above) in case the edit removed rows.
                    let last_row = last_row.min(total_rows);

                    // Post-input cursor/selection state for rendering. Byte-based
                    // column to match the row byte geometry.
                    let (cursor_line, cursor_col) = self.documents[&doc_id].cursor_line_byte_col();
                    let (sel_start, sel_end) = self.documents[&doc_id].primary_selection().range();
                    let has_selection = sel_start != sel_end;

                    // Gutter / editor separator line (draw once, not per-row)
                    if self.show_line_numbers {
                        let sep_x = text_x - 4.0;
                        let sep_color = gutter_fg.gamma_multiply(0.3);
                        ui.painter().line_segment(
                            [
                                ui.cursor().min + egui::vec2(sep_x, 0.0),
                                ui.cursor().min
                                    + egui::vec2(sep_x, total_rows as f32 * line_height),
                            ],
                            egui::Stroke::new(1.0_f32, sep_color),
                        );
                    }

                    let small_font = egui::FontId::monospace(self.font_size * 0.85);

                    // Render each visible row
                    for row_idx in first_row..last_row {
                        let row = &rows[row_idx];
                        let doc = &self.documents[&doc_id];
                        let line_text = doc.line(row.line);
                        let display_text = line_text.trim_end_matches('\n').trim_end_matches('\r');
                        let row_text = row.text(display_text);

                        let line_y = row_idx as f32 * line_height;
                        let is_current_line = row.line == cursor_line;
                        let is_first_row_of_line = row_idx == line_first_row[row.line];

                        // Gutter (line number) - only on the first row of a wrapped line
                        if self.show_line_numbers && is_first_row_of_line {
                            let gutter_rect = egui::Rect::from_min_size(
                                ui.cursor().min + egui::vec2(0.0, line_y),
                                egui::vec2(GUTTER_WIDTH, line_height),
                            );

                            if is_current_line && self.highlight_current_line {
                                ui.painter().rect_filled(gutter_rect, 0.0, current_line_bg);
                            }

                            let line_num_str = format!("{}", row.line + 1);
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

                        // Lay out the whole row as one galley. The selection
                        // highlight, the painted text and the caret below all read
                        // glyph positions from this same galley, so they cannot
                        // disagree with each other (see SyntaxHighlighter::layout_line).
                        let galley = highlighter.layout_line(
                            ui,
                            row_text,
                            language_id.as_deref(),
                            font_size,
                        );

                        // Render text selection highlight. Remember its x span
                        // so the text inside can be repainted in `selection_fg`.
                        let mut selected_span: Option<(f32, f32)> = None;
                        if has_selection {
                            let line_start = doc.line_start_byte(row.line);
                            let row_start_abs = line_start + row.start_byte;
                            let row_end_abs = line_start + row.end_byte;
                            let highlight_start = sel_start.max(row_start_abs);
                            let highlight_end = sel_end.min(row_end_abs);

                            if highlight_start < highlight_end {
                                let sel_start_in_row = floor_char_boundary(
                                    row_text,
                                    highlight_start.saturating_sub(row_start_abs),
                                );
                                let sel_end_in_row = ceil_char_boundary(
                                    row_text,
                                    highlight_end.saturating_sub(row_start_abs),
                                );

                                let sel_x0 = galley_x_at_byte(&galley, sel_start_in_row);
                                let sel_x1 = galley_x_at_byte(&galley, sel_end_in_row);

                                let highlight_rect = egui::Rect::from_min_size(
                                    ui.cursor().min + egui::vec2(text_x + sel_x0, line_y),
                                    egui::vec2(sel_x1 - sel_x0, line_height),
                                );
                                ui.painter().rect_filled(highlight_rect, 0.0, selection_bg);
                                selected_span = Some((sel_x0, sel_x1));
                            }
                        }

                        // Render syntax highlighted text
                        let text_pos = ui.cursor().min + egui::vec2(text_x, line_y + 2.0);

                        if !row_text.is_empty() {
                            match (selected_span, selection_fg) {
                                (Some((x0, x1)), Some(sel_fg)) => {
                                    // Paint the row in three clipped strips: syntax
                                    // colors left and right of the selection, the
                                    // theme's selected-text color inside it.
                                    let top = ui.cursor().min.y + line_y;
                                    let left = ui.cursor().min.x + text_x;
                                    let strip = |a: f32, b: f32| {
                                        egui::Rect::from_min_max(
                                            egui::pos2(a, top),
                                            egui::pos2(b, top + line_height),
                                        )
                                    };
                                    let far = left + galley.size().x + 1.0;
                                    let painter = ui.painter();
                                    painter
                                        .with_clip_rect(strip(left - 4.0, left + x0))
                                        .galley(text_pos, galley.clone());
                                    painter
                                        .with_clip_rect(strip(left + x1, far))
                                        .galley(text_pos, galley.clone());
                                    painter
                                        .with_clip_rect(strip(left + x0, left + x1))
                                        .galley_with_color(text_pos, galley.clone(), sel_fg);
                                }
                                _ => ui.painter().galley(text_pos, galley.clone()),
                            }
                        }

                        // Draw cursor on the row that contains it.
                        if is_current_line
                            && editor_has_input_focus
                            && cursor_col >= row.start_byte
                            && cursor_col <= row.end_byte
                        {
                            let col_in_row = cursor_col.saturating_sub(row.start_byte);
                            let cursor_x = text_x + galley_x_at_byte(&galley, col_in_row);
                            let cursor_y = line_y + 2.0;
                            let cursor_height = self.font_size * 1.2;

                            let time = ui.ctx().input(|i| i.time);
                            let time_since_active = time - self.cursor_last_active;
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

                    // Handle double click (select word under cursor)
                    if response.double_clicked() {
                        self.cursor_last_active = ui.ctx().input(|i| i.time);
                        if let Some(pointer_pos) = response.interact_pointer_pos() {
                            let local_pos = pointer_pos - response.rect.min;
                            let clicked_row = (local_pos.y / line_height) as usize;
                            let clicked_row = clicked_row.min(total_rows.saturating_sub(1));
                            let click_x_in_text = local_pos.x - text_x;

                            if let Some(doc) = self.documents.get_mut(&doc_id) {
                                let row = &rows[clicked_row];
                                let line_start = doc.line_start_byte(row.line);
                                let line_text = doc.line(row.line);
                                let display_text =
                                    line_text.trim_end_matches('\n').trim_end_matches('\r');
                                let row_text = &display_text[row.start_byte..row.end_byte];
                                let galley = highlighter.layout_line(
                                    ui,
                                    row_text,
                                    language_id.as_deref(),
                                    font_size,
                                );
                                let col_in_row = galley_byte_col_at_x(&galley, click_x_in_text);
                                let byte_col = row.start_byte + col_in_row;
                                let pos = line_start + byte_col;
                                let (word_start, word_end) = doc.word_range_at(pos);
                                doc.set_selections(vec![nr_core::Selection::new(
                                    word_start, word_end,
                                )]);
                            }
                        }
                    }

                    // Handle single click (position cursor, clear selection).
                    // Right-clicks must NOT clear an existing selection, otherwise the
                    // context menu would show Cut/Copy disabled.
                    if response.clicked()
                        && !response.double_clicked()
                        && !response.secondary_clicked()
                    {
                        self.cursor_last_active = ui.ctx().input(|i| i.time);
                        if let Some(pointer_pos) = response.interact_pointer_pos() {
                            let local_pos = pointer_pos - response.rect.min;
                            let clicked_row = (local_pos.y / line_height) as usize;
                            let clicked_row = clicked_row.min(total_rows.saturating_sub(1));
                            let click_x_in_text = local_pos.x - text_x;

                            if let Some(doc) = self.documents.get_mut(&doc_id) {
                                let row = &rows[clicked_row];
                                let line_text = doc.line(row.line);
                                let display_text =
                                    line_text.trim_end_matches('\n').trim_end_matches('\r');
                                let row_text = &display_text[row.start_byte..row.end_byte];
                                let galley = highlighter.layout_line(
                                    ui,
                                    row_text,
                                    language_id.as_deref(),
                                    font_size,
                                );
                                let col_in_row = galley_byte_col_at_x(&galley, click_x_in_text);
                                let byte_col = row.start_byte + col_in_row;
                                doc.set_cursor_line_col(row.line, byte_col);
                            }
                        }
                    }

                    // Handle drag selection. IMPORTANT: restrict to the primary
                    // button — egui's `drag_started()`/`dragged()` fire for ANY
                    // button, so a right-click would otherwise reset the selection
                    // to an empty range right before the context menu opens.
                    if response.drag_started_by(egui::PointerButton::Primary) {
                        self.cursor_last_active = ui.ctx().input(|i| i.time);
                        if let Some(pointer_pos) = response.interact_pointer_pos() {
                            let local_pos = pointer_pos - response.rect.min;
                            let row_idx = (local_pos.y / line_height) as usize;
                            let row_idx = row_idx.min(total_rows.saturating_sub(1));
                            let click_x_in_text = local_pos.x - text_x;

                            if let Some(doc) = self.documents.get_mut(&doc_id) {
                                let row = &rows[row_idx];
                                let line_start = doc.line_start_byte(row.line);
                                let line_text = doc.line(row.line);
                                let display_text =
                                    line_text.trim_end_matches('\n').trim_end_matches('\r');
                                let row_text = &display_text[row.start_byte..row.end_byte];
                                let galley = highlighter.layout_line(
                                    ui,
                                    row_text,
                                    language_id.as_deref(),
                                    font_size,
                                );
                                let col_in_row = galley_byte_col_at_x(&galley, click_x_in_text);
                                let byte_col = row.start_byte + col_in_row;
                                let pos = line_start + byte_col;
                                doc.set_selections(vec![nr_core::Selection::new(pos, pos)]);
                            }
                        }
                    }

                    if response.dragged_by(egui::PointerButton::Primary) {
                        self.cursor_last_active = ui.ctx().input(|i| i.time);
                        let pointer_pos = ui.ctx().input(|i| i.pointer.latest_pos());
                        if let Some(pointer_pos) = pointer_pos {
                            let local_pos = pointer_pos - response.rect.min;
                            let row_idx = (local_pos.y / line_height) as usize;
                            let row_idx = row_idx.min(total_rows.saturating_sub(1));
                            let click_x_in_text = local_pos.x - text_x;

                            if let Some(doc) = self.documents.get_mut(&doc_id) {
                                let row = &rows[row_idx];
                                let line_start = doc.line_start_byte(row.line);
                                let line_text = doc.line(row.line);
                                let display_text =
                                    line_text.trim_end_matches('\n').trim_end_matches('\r');
                                let row_text = &display_text[row.start_byte..row.end_byte];
                                let galley = highlighter.layout_line(
                                    ui,
                                    row_text,
                                    language_id.as_deref(),
                                    font_size,
                                );
                                let col_in_row = galley_byte_col_at_x(&galley, click_x_in_text);
                                let byte_col = row.start_byte + col_in_row;
                                let pos = line_start + byte_col;
                                doc.set_primary_head(pos);
                            }
                        }
                    }

                    // Right-click context menu with cut / copy / paste
                    response.context_menu(|ui| {
                        let has_selection = self
                            .documents
                            .get(&doc_id)
                            .map_or(false, |d| d.primary_selection().has_selection());
                        let has_clipboard = !self.internal_clipboard.is_empty()
                            || arboard::Clipboard::new()
                                .ok()
                                .and_then(|mut c| c.get_text().ok())
                                .map_or(false, |t| !t.is_empty());

                        if ui
                            .add_enabled(has_selection, egui::Button::new("Cut"))
                            .clicked()
                        {
                            self.cut();
                            ui.close_menu();
                        }
                        if ui
                            .add_enabled(has_selection, egui::Button::new("Copy"))
                            .clicked()
                        {
                            self.copy();
                            ui.close_menu();
                        }
                        if ui
                            .add_enabled(has_clipboard, egui::Button::new("Paste"))
                            .clicked()
                        {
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
                    if cursor_line != pre_input_cursor_line
                        || cursor_col != pre_input_cursor_col
                        || self.scroll_to_cursor
                    {
                        self.scroll_to_cursor = false;
                        let cursor_row =
                            row_index_for_col(&rows, &line_first_row, cursor_line, cursor_col);
                        let cursor_line_text = self.documents[&doc_id].line(cursor_line);
                        let display_text = cursor_line_text
                            .trim_end_matches('\n')
                            .trim_end_matches('\r');
                        let row = &rows[cursor_row];
                        let row_text = &display_text[row.start_byte..row.end_byte];
                        let col_in_row = cursor_col.saturating_sub(row.start_byte);
                        let galley = highlighter.layout_line(
                            ui,
                            row_text,
                            language_id.as_deref(),
                            font_size,
                        );
                        let cursor_x = text_x + galley_x_at_byte(&galley, col_in_row);
                        let cursor_y = cursor_row as f32 * line_height + 2.0;
                        let cursor_height = self.font_size * 1.2;

                        let cursor_rect = egui::Rect::from_min_size(
                            ui.cursor().min + egui::vec2(cursor_x, cursor_y),
                            egui::vec2(2.0, cursor_height),
                        );

                        // Pad the target with a few lines of vertical context (and some
                        // horizontal room) before asking egui to scroll it into view.
                        // `scroll_to_rect` only scrolls the minimum needed to bring the
                        // WHOLE given rect on-screen and is a no-op if it's already
                        // visible, so padding this way means: leave the view alone when
                        // the cursor/match is already visible, and when it isn't, land it
                        // a few lines from the edge it scrolled in from instead of flush
                        // against the viewport boundary (a bare 4px margin could leave it
                        // right on the edge — technically "in view" but easy to miss, or
                        // clipped by the viewport-culling rounding in this same function).
                        const SCROLL_MARGIN_LINES: f32 = 3.0;
                        const SCROLL_MARGIN_X: f32 = 40.0;
                        let padded_rect = cursor_rect.expand2(egui::vec2(
                            SCROLL_MARGIN_X,
                            SCROLL_MARGIN_LINES * line_height,
                        ));
                        ui.scroll_to_rect(padded_rect, None);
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
                        // egui-winit only emits Text events for printable
                        // characters; plain Ctrl/Cmd combos never produce
                        // them, but AltGr (Ctrl+Alt on Windows) DOES produce
                        // the composed character. Guard only against
                        // Ctrl/Cmd-without-Alt so AltGr input (@, €, [] {} on
                        // many layouts) is not dropped (review item #55).
                        let ctrl_or_cmd_without_alt =
                            (i.modifiers.ctrl || i.modifiers.command) && !i.modifiers.alt;
                        if !ctrl_or_cmd_without_alt {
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

/// Split a display line into row byte ranges for the given wrap width in chars.
fn wrap_line_rows(display_text: &str, wrap_cols: usize) -> Vec<(usize, usize)> {
    if display_text.is_empty() || wrap_cols == 0 {
        return vec![(0, display_text.len())];
    }
    let boundaries: Vec<usize> = display_text
        .char_indices()
        .map(|(i, _)| i)
        .chain(std::iter::once(display_text.len()))
        .collect();
    let char_count = boundaries.len().saturating_sub(1);
    if char_count <= wrap_cols {
        return vec![(0, display_text.len())];
    }
    let mut rows = Vec::new();
    let mut start_char = 0;
    while start_char < char_count {
        let end_char = (start_char + wrap_cols).min(char_count);
        rows.push((boundaries[start_char], boundaries[end_char]));
        start_char = end_char;
    }
    rows
}

/// Build the list of display rows for the whole document.
fn build_rows(
    doc: &nr_core::Document,
    total_lines: usize,
    word_wrap: bool,
    wrap_cols: usize,
) -> (Vec<Row>, Vec<usize>) {
    let mut rows = Vec::new();
    let mut line_first_row = vec![0; total_lines];
    for line in 0..total_lines {
        line_first_row[line] = rows.len();
        let line_text = doc.line(line);
        let display_text = line_text.trim_end_matches('\n').trim_end_matches('\r');
        let row_ranges = if word_wrap {
            wrap_line_rows(display_text, wrap_cols)
        } else {
            vec![(0, display_text.len())]
        };
        for (start_byte, end_byte) in row_ranges {
            rows.push(Row {
                line,
                start_byte,
                end_byte,
            });
        }
    }
    (rows, line_first_row)
}

/// Find the row index that contains the given byte column within a line.
fn row_index_for_col(rows: &[Row], line_first_row: &[usize], line: usize, col: usize) -> usize {
    let first = line_first_row[line];
    let mut idx = 0;
    while first + idx + 1 < rows.len()
        && rows[first + idx + 1].line == line
        && col >= rows[first + idx + 1].start_byte
    {
        idx += 1;
    }
    first + idx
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

/// X offset (in points, relative to the galley origin) of the caret placed
/// before the glyph that starts at UTF-8 byte `byte` of the laid-out row.
///
/// Reads the actual glyph positions egui computed, so the result matches the
/// painted text exactly (including egui's per-glyph pixel rounding and any
/// fallback-font glyphs with a non-monospace advance). A `byte` at or past
/// the end of the row yields the position after the last glyph.
fn galley_x_at_byte(galley: &egui::Galley, byte: usize) -> f32 {
    let Some(row) = galley.rows.first() else {
        return 0.0;
    };
    let mut b = 0;
    for glyph in &row.glyphs {
        if b >= byte {
            return glyph.pos.x;
        }
        b += glyph.chr.len_utf8();
    }
    row.rect.max.x
}

/// Convert an x offset (in points, relative to the galley origin) to the
/// UTF-8 byte column of the nearest caret position in the laid-out row.
/// The inverse of [`galley_x_at_byte`]; always returns a char boundary.
fn galley_byte_col_at_x(galley: &egui::Galley, x: f32) -> usize {
    let Some(row) = galley.rows.first() else {
        return 0;
    };
    let mut b = 0;
    for (i, glyph) in row.glyphs.iter().enumerate() {
        let start = glyph.pos.x;
        let end = row
            .glyphs
            .get(i + 1)
            .map_or(row.rect.max.x, |next| next.pos.x);
        if x < (start + end) * 0.5 {
            return b;
        }
        b += glyph.chr.len_utf8();
    }
    b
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terminal_cwd_strips_verbatim_prefix() {
        // Document paths come from canonicalize (verbatim form); the shell
        // must receive the plain form or its prompt shows the
        // provider-qualified `FileSystem::\\?\...` location.
        assert_eq!(
            terminal_cwd(std::path::Path::new(r"\\?\C:\dev\file.txt")),
            Some(std::path::PathBuf::from(r"C:\dev"))
        );
        assert_eq!(
            terminal_cwd(std::path::Path::new(r"C:\dev\file.txt")),
            Some(std::path::PathBuf::from(r"C:\dev"))
        );
        // A bare file name has no usable parent folder (Path::parent
        // yields the empty path, which must not be passed to the shell).
        assert_eq!(terminal_cwd(std::path::Path::new("file.txt")), None);
    }

    #[test]
    fn display_path_strips_verbatim_prefix() {
        // std::fs::canonicalize on Windows returns \\?\-prefixed paths; the
        // tooltip/clipboard should show the plain form.
        assert_eq!(
            display_path(std::path::Path::new(r"\\?\C:\dev\file.txt")),
            r"C:\dev\file.txt"
        );
        assert_eq!(
            display_path(std::path::Path::new(r"\\?\UNC\server\share\f.txt")),
            r"\\server\share\f.txt"
        );
        // Ordinary paths pass through unchanged.
        assert_eq!(
            display_path(std::path::Path::new(r"C:\dev\file.txt")),
            r"C:\dev\file.txt"
        );
        // Non-drive verbatim paths keep their prefix.
        assert_eq!(
            display_path(std::path::Path::new(r"\\?\Volume{guid}\f")),
            r"\\?\Volume{guid}\f"
        );
    }

    #[test]
    fn tab_context_menu_opens_on_right_click() {
        let ctx = egui::Context::default();
        let mut app = crate::app::AtramentumApp::new_with_ctx(&ctx, vec![], None);
        app.new_document();
        let doc_id = app.active_doc.expect("new document must be active");
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 600.0));
        let title = app.documents.get(&doc_id).unwrap().display_title();
        let find_title_pos = |out: &egui::FullOutput| -> Option<egui::Pos2> {
            for cs in &out.shapes {
                if let egui::epaint::Shape::Text(ts) = &cs.shape {
                    if ts.galley.text().contains(&title) {
                        return Some(ts.pos);
                    }
                }
            }
            None
        };
        let run = |app: &mut crate::app::AtramentumApp,
                   ctx: &egui::Context,
                   events: Vec<egui::Event>,
                   time: f64|
         -> egui::FullOutput {
            let frame = app.tab_bar_frame();
            ctx.run(
                egui::RawInput {
                    screen_rect: Some(screen),
                    time: Some(time),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    app.menu_bar(ctx);
                    egui::TopBottomPanel::top("tab_bar")
                        .exact_height(30.0)
                        .frame(frame)
                        .show(ctx, |ui| app.tab_bar_content(ui));
                    egui::CentralPanel::default().show(ctx, |ui| {
                        let r = ui.allocate_rect(ui.max_rect(), egui::Sense::click_and_drag());
                        r.context_menu(|ui| {
                            ui.label("EDITOR MENU");
                        });
                    });
                },
            )
        };
        let out = run(&mut app, &ctx, vec![], 0.0);
        let title_pos = find_title_pos(&out).expect("tab title text must be painted");
        let pos = title_pos + egui::vec2(8.0, 8.0);
        let _ = run(&mut app, &ctx, vec![egui::Event::PointerMoved(pos)], 0.1);
        let _ = run(&mut app, &ctx, vec![], 0.6);
        // A quick right-click: press and release arrive in the same frame,
        // as they often do on Windows when the app is idle. The menu must
        // still open (egui 0.24's Response::context_menu ignored these).
        let _ = run(
            &mut app,
            &ctx,
            vec![
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Secondary,
                    pressed: true,
                    modifiers: Default::default(),
                },
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Secondary,
                    pressed: false,
                    modifiers: Default::default(),
                },
            ],
            0.7,
        );
        let out = run(&mut app, &ctx, vec![], 0.8);
        fn collect_text(shape: &egui::epaint::Shape, out: &mut Vec<String>) {
            match shape {
                egui::epaint::Shape::Text(ts) => out.push(ts.galley.text().to_owned()),
                egui::epaint::Shape::Vec(v) => {
                    for s in v {
                        collect_text(s, out);
                    }
                }
                _ => {}
            }
        }
        let mut texts = Vec::new();
        for cs in &out.shapes {
            collect_text(&cs.shape, &mut texts);
        }
        assert!(
            texts.iter().any(|t| t.contains("Copy Path"))
                && texts.iter().any(|t| t.contains("Open Terminal Here")),
            "tab context menu did not open; painted text: {texts:?}"
        );
    }

    #[test]
    fn new_tab_button_is_tab_sized_hoverable_and_clickable() {
        let ctx = egui::Context::default();
        let mut app = crate::app::AtramentumApp::new_with_ctx(&ctx, vec![], None);
        app.new_document();
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 600.0));
        let run = |app: &mut crate::app::AtramentumApp,
                   ctx: &egui::Context,
                   events: Vec<egui::Event>,
                   time: f64|
         -> egui::FullOutput {
            let frame = app.tab_bar_frame();
            ctx.run(
                egui::RawInput {
                    screen_rect: Some(screen),
                    time: Some(time),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    app.menu_bar(ctx);
                    egui::TopBottomPanel::top("tab_bar")
                        .exact_height(30.0)
                        .frame(frame)
                        .show(ctx, |ui| app.tab_bar_content(ui));
                },
            )
        };
        // The new-tab button must be the same 20x28 framed button as the tab
        // close button, pinned to the right edge.
        // egui grows a button by a pixel per side while hovered, so accept
        // 20x28 idle and 22x30 hovered; both hug the right edge.
        let find_plus = |out: &egui::FullOutput| -> Option<(egui::Rect, egui::Color32)> {
            for cs in &out.shapes {
                if let egui::epaint::Shape::Rect(r) = &cs.shape {
                    let w = r.rect.width();
                    let h = r.rect.height();
                    if (19.5..=22.5).contains(&w)
                        && (27.5..=30.5).contains(&h)
                        && r.rect.right() > screen.right() - 6.0
                    {
                        return Some((r.rect, r.fill));
                    }
                }
            }
            None
        };
        let out = run(&mut app, &ctx, vec![], 0.0);
        let (plus_rect, idle_fill) =
            find_plus(&out).expect("new-tab button must be a 20x28 framed button on the right");
        let center = plus_rect.center();

        let out = run(&mut app, &ctx, vec![egui::Event::PointerMoved(center)], 0.1);
        let (_, hover_fill) = find_plus(&out).expect("button still painted while hovered");
        let lum = |c: egui::Color32| c.r() as u32 + c.g() as u32 + c.b() as u32;
        assert!(
            lum(hover_fill) > lum(idle_fill),
            "hover should tint the button like the close button: {idle_fill:?} -> {hover_fill:?}"
        );

        let before = app.documents.len();
        let _ = run(
            &mut app,
            &ctx,
            vec![
                egui::Event::PointerButton {
                    pos: center,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: Default::default(),
                },
                egui::Event::PointerButton {
                    pos: center,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: Default::default(),
                },
            ],
            0.2,
        );
        let _ = run(&mut app, &ctx, vec![], 0.3);
        assert_eq!(
            app.documents.len(),
            before + 1,
            "clicking + should open a new tab"
        );
    }

    #[test]
    fn wrap_line_rows_no_wrap_for_short_line() {
        assert_eq!(wrap_line_rows("hello", 10), vec![(0, 5)]);
    }

    #[test]
    fn wrap_line_rows_splits_at_char_boundary() {
        // "héllo" has char indices: h(0), é(1), l(3), l(4), o(5)
        let rows = wrap_line_rows("héllo", 2);
        assert_eq!(rows, vec![(0, 3), (3, 5), (5, 6)]);
    }

    #[test]
    fn wrap_line_rows_empty() {
        assert_eq!(wrap_line_rows("", 5), vec![(0, 0)]);
    }

    #[test]
    fn build_rows_without_wrap_one_row_per_line() {
        let doc = nr_core::Document::from_text("hello\nworld", None);
        let (rows, line_first_row) = build_rows(&doc, doc.line_count(), false, usize::MAX);
        assert_eq!(rows.len(), 2);
        assert_eq!(line_first_row, vec![0, 1]);
        assert_eq!(rows[0].line, 0);
        assert_eq!(rows[1].line, 1);
    }

    #[test]
    fn row_index_for_col_finds_wrapped_row() {
        let rows = vec![
            Row {
                line: 0,
                start_byte: 0,
                end_byte: 4,
            },
            Row {
                line: 0,
                start_byte: 4,
                end_byte: 8,
            },
            Row {
                line: 1,
                start_byte: 0,
                end_byte: 4,
            },
        ];
        let line_first_row = vec![0, 2];
        assert_eq!(row_index_for_col(&rows, &line_first_row, 0, 1), 0);
        assert_eq!(row_index_for_col(&rows, &line_first_row, 0, 5), 1);
        assert_eq!(row_index_for_col(&rows, &line_first_row, 0, 8), 1);
        assert_eq!(row_index_for_col(&rows, &line_first_row, 1, 2), 2);
    }

    fn test_fonts() -> egui::text::Fonts {
        egui::text::Fonts::new(1.0, 2048, egui::FontDefinitions::default())
    }

    /// A long, heavily tokenized HTML-ish line with multibyte glyphs, like the
    /// minified markup that exposed the caret drift.
    fn long_html_line() -> String {
        r#"<div class="css-g5y9jx" style="width:38px;height:24px">&bull;••••</div>"#.repeat(60)
    }

    #[test]
    fn galley_caret_and_click_round_trip_on_long_tokenized_line() {
        let line = long_html_line();
        let manager = nr_theme::ThemeManager::new();
        let h = SyntaxHighlighter::from_theme(manager.active_theme());
        let galley = test_fonts().layout_job(h.layout_job(&line, Some("html"), 14.0));

        // Single row, one glyph per char: the helpers rely on both.
        assert_eq!(galley.rows.len(), 1);
        assert_eq!(galley.rows[0].glyphs.len(), line.chars().count());

        let mut last_x = -1.0f32;
        for (i, (byte, _)) in line
            .char_indices()
            .chain(std::iter::once((line.len(), '\0')))
            .enumerate()
        {
            let x = galley_x_at_byte(&galley, byte);
            assert!(x > last_x, "caret x must advance at char {i}");
            last_x = x;
            if let Some(glyph) = galley.rows[0].glyphs.get(i) {
                assert_eq!(
                    x, glyph.pos.x,
                    "caret must sit on the painted glyph at char {i}"
                );
            }
            // Clicking exactly where the caret is drawn, or slightly to either
            // side of it, must map back to the same byte column.
            assert_eq!(
                galley_byte_col_at_x(&galley, x),
                byte,
                "round trip at char {i}"
            );
            assert_eq!(galley_byte_col_at_x(&galley, x + 1.0), byte);
            assert_eq!(galley_byte_col_at_x(&galley, x - 1.0), byte);
        }
    }

    #[test]
    fn galley_click_clamps_to_row_ends() {
        let manager = nr_theme::ThemeManager::new();
        let h = SyntaxHighlighter::from_theme(manager.active_theme());
        let galley = test_fonts().layout_job(h.layout_job("héllo wörld", None, 14.0));
        assert_eq!(galley_byte_col_at_x(&galley, -50.0), 0);
        assert_eq!(galley_byte_col_at_x(&galley, 10_000.0), "héllo wörld".len());

        let empty = test_fonts().layout_job(h.layout_job("", None, 14.0));
        assert_eq!(galley_byte_col_at_x(&empty, 5.0), 0);
        assert_eq!(galley_x_at_byte(&empty, 0), 0.0);
    }

    #[test]
    fn single_galley_matches_whole_string_layout() {
        // The colored, per-token job must place glyphs exactly where a plain
        // single-string layout of the same text would — no seams between tokens.
        let line = long_html_line();
        let manager = nr_theme::ThemeManager::new();
        let h = SyntaxHighlighter::from_theme(manager.active_theme());
        let fonts = test_fonts();
        let colored = fonts.layout_job(h.layout_job(&line, Some("html"), 14.0));
        let plain = fonts.layout_no_wrap(
            line.clone(),
            egui::FontId::monospace(14.0),
            egui::Color32::WHITE,
        );
        for (a, b) in colored.rows[0].glyphs.iter().zip(&plain.rows[0].glyphs) {
            assert_eq!(a.pos.x, b.pos.x);
        }
    }
}
