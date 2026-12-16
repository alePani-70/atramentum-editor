//! Icons module - embeds toolbar icons directly into the binary
//!
//! All icons are baked into the executable at compile time via `include_bytes!`,
//! so the editor is fully self-contained and does not need an external `icons/`
//! folder at runtime.

use eframe::egui::{self, TextureHandle};

/// Holds loaded toolbar icon textures
pub struct Icons {
    pub new: TextureHandle,
    pub open: TextureHandle,
    pub save: TextureHandle,
    pub cut: TextureHandle,
    pub copy: TextureHandle,
    pub paste: TextureHandle,
    pub undo: TextureHandle,
    pub redo: TextureHandle,
    pub find: TextureHandle,
    pub zoom_in: TextureHandle,
    pub zoom_out: TextureHandle,
    pub preview: TextureHandle,
}

impl Icons {
    /// Load all toolbar icons from bytes embedded at compile time.
    /// This never fails at runtime because the assets are baked into the binary.
    pub fn load_embedded(ctx: &egui::Context) -> Self {
        Self {
            new: load_icon(
                ctx,
                "icon_new",
                include_bytes!("../../../icons/icon_new.png"),
            ),
            open: load_icon(
                ctx,
                "icon_open",
                include_bytes!("../../../icons/icon_open.png"),
            ),
            save: load_icon(
                ctx,
                "icon_save",
                include_bytes!("../../../icons/icon_save.png"),
            ),
            cut: load_icon(
                ctx,
                "icon_cut",
                include_bytes!("../../../icons/icon_cut.png"),
            ),
            copy: load_icon(
                ctx,
                "icon_copy",
                include_bytes!("../../../icons/icon_copy.png"),
            ),
            paste: load_icon(
                ctx,
                "icon_paste",
                include_bytes!("../../../icons/icon_paste.png"),
            ),
            undo: load_icon(
                ctx,
                "icon_undo",
                include_bytes!("../../../icons/icon_undo.png"),
            ),
            redo: load_icon(
                ctx,
                "icon_redo",
                include_bytes!("../../../icons/icon_redo.png"),
            ),
            find: load_icon(
                ctx,
                "icon_find",
                include_bytes!("../../../icons/icon_find.png"),
            ),
            zoom_in: load_icon(
                ctx,
                "icon_zoom_in",
                include_bytes!("../../../icons/icon_zoom_in.png"),
            ),
            zoom_out: load_icon(
                ctx,
                "icon_zoom_out",
                include_bytes!("../../../icons/icon_zoom_out.png"),
            ),
            preview: load_icon(
                ctx,
                "icon_preview",
                include_bytes!("../../../icons/icon_preview.png"),
            ),
        }
    }
}

fn load_icon(ctx: &egui::Context, name: &str, bytes: &[u8]) -> TextureHandle {
    let image = image::load_from_memory(bytes).expect("Embedded icon should be valid PNG");
    let size = [image.width() as usize, image.height() as usize];
    let image_buffer = image.to_rgba8();
    let pixels = image_buffer.as_flat_samples();
    let color_image = egui::ColorImage::from_rgba_unmultiplied(size, pixels.as_slice());
    ctx.load_texture(name, color_image, Default::default())
}

#[cfg(test)]
mod glyph_tests {
    use eframe::egui::{FontFamily, FontId};

    /// Glyphs the UI paints as icons. The default font stack (Ubuntu-Light +
    /// NotoEmoji + emoji-icon-font) has NO `▼` (U+25BC), `●` (U+25CF) and
    /// friends: egui then draws nothing at all, so an icon "sometimes doesn't
    /// show". Test the real coverage before trusting a character.
    #[test]
    fn ui_icon_glyphs_exist_in_the_default_fonts() {
        let ctx = eframe::egui::Context::default();
        let _ = ctx.run(Default::default(), |_| {});
        let id = FontId::new(13.0, FontFamily::Proportional);
        for ch in ['▶', '⏷', '•', '×'] {
            assert!(
                ctx.fonts(|f| f.has_glyph(&id, ch)),
                "U+{:04X} {ch:?} is not in the default proportional fonts;                  pick another glyph or draw the shape",
                ch as u32
            );
        }
    }
}
