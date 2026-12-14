//! Status bar implementation - shows cursor position, encoding, language, theme, etc.

use crate::app::AtramentumApp;
use eframe::egui;

impl AtramentumApp {
    /// Render the status bar at the bottom of the window
    pub fn status_bar_content(&mut self, ui: &mut egui::Ui) {
        let (accent, fg) = {
            let theme = self.theme_manager.active_theme();
            (theme.accent_color(), theme.status_bar_fg_color())
        };
        let sep = fg;

        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(0.0, 0.0);

            if let Some(doc) = self.active_document() {
                // Get cursor position (0-based line/byte-col -> 1-based display)
                let (line, col) = doc.cursor_line_col();
                let sel = doc.primary_selection();
                let sel_chars = if sel.has_selection() {
                    let (start, end) = sel.range();
                    doc.slice_char_count(start, end)
                } else {
                    0
                };

                // Helper to draw vertical separator
                let draw_sep = |ui: &mut egui::Ui| {
                    ui.add_space(8.0);
                    let y_top = ui.cursor().left_top().y + 2.0;
                    let y_bot = ui.cursor().left_bottom().y - 2.0;
                    let x = ui.cursor().left_top().x;
                    ui.painter().line_segment(
                        [egui::pos2(x, y_top), egui::pos2(x, y_bot)],
                        egui::Stroke::new(1.0_f32, sep.gamma_multiply(0.6)),
                    );
                    ui.add_space(8.0);
                };

                let dim = |ui: &mut egui::Ui, text: String| {
                    ui.label(
                        egui::RichText::new(text)
                            .size(11.0)
                            .color(fg.gamma_multiply(0.8)),
                    );
                };

                // Position: Ln X, Col Y
                dim(ui, format!("Ln {}, Col {}", line + 1, col + 1));

                // Selection info (character count)
                if sel.has_selection() {
                    draw_sep(ui);
                    ui.label(
                        egui::RichText::new(format!("Sel {}", sel_chars))
                            .size(11.0)
                            .color(fg.gamma_multiply(0.8))
                            .strong(),
                    );
                }

                // Encoding
                draw_sep(ui);
                dim(ui, doc.encoding.name().to_string());

                // Language
                draw_sep(ui);
                dim(
                    ui,
                    doc.language_id
                        .as_deref()
                        .unwrap_or("Plain Text")
                        .to_string(),
                );

                // Line ending
                draw_sep(ui);
                dim(ui, doc.line_ending.name().to_string());

                // Indent style
                draw_sep(ui);
                let indent = if doc.settings.use_spaces {
                    format!("Spaces: {}", doc.settings.tab_size)
                } else {
                    "Tab".to_string()
                };
                dim(ui, indent);

                // File size
                draw_sep(ui);
                let size = doc.len();
                let size_str = if size < 1024 {
                    format!("{} B", size)
                } else if size < 1024 * 1024 {
                    format!("{:.1} KB", size as f64 / 1024.0)
                } else {
                    format!("{:.1} MB", size as f64 / (1024.0 * 1024.0))
                };
                dim(ui, size_str);

                // Theme (click to cycle)
                draw_sep(ui);
                let theme_name = self.theme_manager.active_theme().name.clone();
                if ui
                    .selectable_label(false, egui::RichText::new(&theme_name).color(accent))
                    .clicked()
                {
                    self.next_theme();
                }
            }

            // Status message (right-aligned)
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    egui::RichText::new(&self.status_message)
                        .size(11.0)
                        .color(fg.gamma_multiply(0.7)),
                );
            });
        });
    }
}
