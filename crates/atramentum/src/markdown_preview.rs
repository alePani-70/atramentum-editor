//! Read-only Markdown preview ("read mode") for `.md` documents.
//!
//! This module is entirely additive: it is only ever reached through the
//! single early-return guard at the top of `editor_view.rs::editor_area`,
//! and nothing here mutates the document or touches the normal editing
//! path (`handle_editor_input` and friends are never called while the
//! preview is showing).

use crate::app::AtramentumApp;
use eframe::egui;

impl AtramentumApp {
    /// Render the read-only Markdown preview for `doc_id`. Not editable;
    /// scrollable via mouse wheel/scrollbar and PageUp/PageDown.
    pub fn render_markdown_preview(&mut self, ui: &mut egui::Ui, doc_id: nr_core::DocumentId) {
        // Show the *configured* chord, not a hardcoded one — the user may
        // have rebound TogglePreview in keybindings.toml.
        let toggle_hint = self
            .config
            .keybindings
            .chord_for_action(nr_config::Action::TogglePreview)
            .map(|chord| format!("read-only — {chord} to return to editing"))
            .unwrap_or_else(|| "read-only — use the View menu to return to editing".to_string());
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Markdown Preview").strong());
            ui.weak(toggle_hint);
        });
        ui.separator();

        // Normalize only when the document changed since the last frame,
        // keyed by revision (same pattern as `search_text`): the per-line
        // fence scan + allocation runs on actual edits, not every frame.
        // Only ever touches this throwaway rendering copy — never the real
        // document. See `normalize_fence_languages` for why it exists.
        let Some(doc_rev) = self.documents.get(&doc_id).map(|d| d.revision()) else {
            self.markdown_norm_cache = None;
            return;
        };
        let stale = match &self.markdown_norm_cache {
            Some((cid, crev, _)) => *cid != doc_id || *crev != doc_rev,
            None => true,
        };
        if stale {
            let normalized = normalize_fence_languages(&self.documents[&doc_id].text());
            self.markdown_norm_cache = Some((doc_id, doc_rev, normalized));
        }
        let Some((_, _, text)) = &self.markdown_norm_cache else {
            return;
        };

        // PageUp/PageDown are read once per frame here; the normal editor's
        // own PageUp/PageDown handling (editor_view.rs::handle_editor_input)
        // never runs while the preview is showing, so there is no double
        // handling of these keys.
        let page_direction = ui.ctx().input(|i| {
            if i.key_pressed(egui::Key::PageDown) {
                Some(1.0_f32)
            } else if i.key_pressed(egui::Key::PageUp) {
                Some(-1.0_f32)
            } else {
                None
            }
        });
        let zoom = self.font_size;
        let fg_color = self.theme_manager.active_theme().editor_fg_color();

        // Take the viewer cache out for the duration of the scope below:
        // `text` holds a borrow of `self.markdown_norm_cache`, so the scope
        // closure can't also borrow `self` mutably. Restored right after.
        let mut markdown_cache = std::mem::take(&mut self.markdown_cache);

        ui.scope(|ui| {
            // Scoped style override: only affects this closure's child Ui
            // (egui_commonmark reads element sizes/colors from `ui.style()`),
            // never leaks back to the editor or any other panel. Reuses the
            // same `font_size` the editor's own Zoom In/Out/Reset already
            // control, so the preview is resizable without any new zoom UI.
            // `style_mut()` clone-on-writes the Arc<Style>, scoped to this
            // child Ui, so this can't affect any other panel's style.
            let style = ui.style_mut();

            // Headings/inline-bold use RichText::strong(), and blockquotes
            // use RichText::weak(); both resolve their color from
            // `Visuals::strong_text_color()`/`weak_text_color()`, which read
            // `visuals.widgets.active.fg_stroke` / `.noninteractive.fg_stroke`
            // — NOT `override_text_color` (the app-wide theme color, set in
            // app.rs::apply_theme_style, that everything else in this app
            // relies on). Left at egui's stock default, `.strong()` text can
            // end up low-contrast against a custom theme's background,
            // which is the opposite of what a "read mode" needs. Set it
            // explicitly here, scoped to just this preview, without
            // touching apply_theme_style (which every other panel uses).
            style.visuals.widgets.active.fg_stroke = egui::Stroke::new(1.0_f32, fg_color);
            style.visuals.widgets.noninteractive.fg_stroke = egui::Stroke::new(1.0_f32, fg_color);

            let text_styles = &mut style.text_styles;
            text_styles.insert(
                egui::TextStyle::Heading,
                egui::FontId::proportional(zoom * 1.6),
            );
            text_styles.insert(egui::TextStyle::Body, egui::FontId::proportional(zoom));
            text_styles.insert(egui::TextStyle::Monospace, egui::FontId::monospace(zoom));
            text_styles.insert(egui::TextStyle::Button, egui::FontId::proportional(zoom));
            text_styles.insert(
                egui::TextStyle::Small,
                egui::FontId::proportional((zoom * 0.85).max(6.0)),
            );

            let id_source = ("markdown_preview_scroll", doc_id.0);

            // PageUp/PageDown: adjust the ScrollArea's persisted offset
            // directly. `ui.scroll_with_delta` was considered and rejected —
            // egui only applies it while the mouse is hovering the scroll
            // area, which keyboard-driven paging can't rely on.
            // `make_persistent_id` is called on this same (scoped) `ui` so
            // the Id matches exactly what `ScrollArea::id_source(...)`
            // resolves to below (both are `ui.id().with(id_source)`).
            if let Some(direction) = page_direction {
                let scroll_id = ui.make_persistent_id(id_source);
                let viewport_h = ui.available_height();
                let mut state = egui::containers::scroll_area::State::load(ui.ctx(), scroll_id)
                    .unwrap_or_default();
                state.offset.y = (state.offset.y + direction * viewport_h * 0.9).max(0.0);
                state.store(ui.ctx(), scroll_id);
            }

            egui::ScrollArea::vertical()
                .id_source(id_source)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    egui_commonmark::CommonMarkViewer::new(("markdown_preview_content", doc_id.0))
                        .show(ui, &mut markdown_cache, text);
                });
        });

        self.markdown_cache = markdown_cache;
    }
}

/// Rewrite fenced-code-block language tags from common names ("rust",
/// "python") to the file extension syntect indexes them by ("rs", "py").
///
/// egui_commonmark 0.10.2 looks up a fence's syntax via
/// `SyntaxSet::find_syntax_by_extension`, which only matches
/// `file_extensions` (e.g. "rs") — not language names. Syntect actually
/// ships `find_syntax_by_token`, whose own doc comment calls out this exact
/// case ("useful for ... Github-flavoured-markdown code block highlighting
/// where all you have to go on is a short token given by the user"), but
/// egui_commonmark doesn't use it. For any language it fails to resolve,
/// it silently falls back to a renderer that hardcodes a 10-12px font
/// regardless of the preview's zoom — so a plain ```rust block would never
/// respond to Zoom In/Out. Rewriting the common names fixes both the
/// zoom-invariant sizing and gets real syntax coloring for them.
///
/// Deliberately conservative: only rewrites a line that's outside any
/// current fence and looks like a CommonMark opening fence (3+ backticks or
/// tildes, indented under 4 spaces); anything inside a fence — including a
/// line that merely *looks* like a fence — is left untouched. An
/// unrecognized language is left as-is and just keeps today's behavior.
fn normalize_fence_languages(text: &str) -> String {
    fn mapped_lang(lang: &str) -> Option<&'static str> {
        Some(match lang.to_ascii_lowercase().as_str() {
            "rust" => "rs",
            "python" | "py3" => "py",
            "javascript" => "js",
            "typescript" => "ts",
            "csharp" | "c#" => "cs",
            "c++" | "cplusplus" => "cpp",
            "ruby" => "rb",
            "golang" => "go",
            "bash" | "shell" => "sh",
            "kotlin" => "kt",
            _ => return None,
        })
    }

    let mut out = String::with_capacity(text.len());
    let mut in_fence = false;
    let mut fence_char = '`';
    // CommonMark: the closing fence must be at least as long as the
    // opening one. Without tracking the opening length, a ``` line
    // *inside* a ````rust block (content per CommonMark, not a closer)
    // would end the fence early and could get a fence-looking content
    // line rewritten.
    let mut fence_len = 0_usize;

    for (i, line) in text.lines().enumerate() {
        if i > 0 {
            out.push('\n');
        }

        let indent = line.len() - line.trim_start().len();
        let content = &line[indent..];
        let first = content.chars().next();

        if !in_fence && indent < 4 && matches!(first, Some('`') | Some('~')) {
            let c = first.unwrap();
            let run = content.chars().take_while(|&ch| ch == c).count();
            if run >= 3 {
                in_fence = true;
                fence_char = c;
                fence_len = run;
                let info = content[run..].trim();
                // Split on whitespace OR comma so Rust doc-test-style tags
                // like "rust,ignore" still resolve "rust" as the language.
                let lang_end = info
                    .find(|ch: char| ch.is_whitespace() || ch == ',')
                    .unwrap_or(info.len());
                let lang = &info[..lang_end];
                if let Some(replacement) = mapped_lang(lang) {
                    out.push_str(&line[..indent]);
                    out.extend(std::iter::repeat(c).take(run));
                    out.push_str(replacement);
                    out.push_str(&info[lang.len()..]);
                    continue;
                }
            }
        } else if in_fence && indent < 4 && first == Some(fence_char) {
            let run = content.chars().take_while(|&ch| ch == fence_char).count();
            if run >= fence_len && content[run..].trim().is_empty() {
                in_fence = false;
            }
        }

        out.push_str(line);
    }

    out
}

#[cfg(test)]
mod tests {
    use super::normalize_fence_languages;

    #[test]
    fn rewrites_known_language_names_to_extensions() {
        let input = "text\n```rust\nfn main() {}\n```\nmore";
        let expected = "text\n```rs\nfn main() {}\n```\nmore";
        assert_eq!(normalize_fence_languages(input), expected);
    }

    #[test]
    fn leaves_unknown_languages_untouched() {
        let input = "```zig\nconst x = 1;\n```";
        assert_eq!(normalize_fence_languages(input), input);
    }

    #[test]
    fn leaves_fence_less_text_untouched() {
        let input = "# Title\n\nNo code here, just **bold** text.";
        assert_eq!(normalize_fence_languages(input), input);
    }

    #[test]
    fn does_not_rewrite_content_that_looks_like_a_fence_inside_a_block() {
        // A code block whose content happens to contain a line that looks
        // like an opening fence must not be treated as one.
        let input = "```text\nHere is how you fence rust: ```rust\n```";
        assert_eq!(normalize_fence_languages(input), input);
    }

    #[test]
    fn handles_multiple_fences_and_tilde_fences() {
        let input = "```python\nprint(1)\n```\n\n~~~typescript\nlet x = 1;\n~~~";
        let expected = "```py\nprint(1)\n```\n\n~~~ts\nlet x = 1;\n~~~";
        assert_eq!(normalize_fence_languages(input), expected);
    }

    #[test]
    fn preserves_trailing_content_after_language_token() {
        // e.g. rust doc-test annotations like ```rust,ignore
        let input = "```rust,ignore\nfn f() {}\n```";
        let expected = "```rs,ignore\nfn f() {}\n```";
        assert_eq!(normalize_fence_languages(input), expected);
    }

    #[test]
    fn short_fence_line_does_not_close_a_longer_fence() {
        // CommonMark: a closing fence must be at least as long as the
        // opening one. A ``` line inside a ````rust block is content,
        // not a closer — the fence (and its no-rewrite protection) must
        // continue until the real ```` closer.
        let input = "````rust\nfoo\n```\n```python\nx\n````";
        let expected = "````rs\nfoo\n```\n```python\nx\n````";
        assert_eq!(normalize_fence_languages(input), expected);
    }

    #[test]
    fn closing_fence_may_be_longer_than_opening() {
        let input = "```rust\nx\n````\nafter";
        let expected = "```rs\nx\n````\nafter";
        assert_eq!(normalize_fence_languages(input), expected);
    }

    #[test]
    fn four_space_indent_is_not_a_fence() {
        // CommonMark: 4+ spaces of indentation makes this an indented code
        // block, not a fence — must be left alone.
        let input = "    ```rust\n    fn f() {}\n    ```";
        assert_eq!(normalize_fence_languages(input), input);
    }
}
