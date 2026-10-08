//! Built-in theme definitions for NotepadRust
//!
//! Fourteen professionally designed themes covering dark and light variants.
//! Each theme is stored as a TOML asset under `assets/themes/` and embedded
//! at compile time with `include_str!`.

use crate::theme::Theme;

macro_rules! builtin_theme {
    ($file:literal) => {
        toml::from_str::<Theme>(include_str!($file)).expect(concat!(
            "built-in theme asset ",
            $file,
            " must parse"
        ))
    };
}

/// Returns all built-in themes
pub fn all_builtin_themes() -> Vec<Theme> {
    vec![
        builtin_theme!("../assets/themes/dark_plus.toml"),
        builtin_theme!("../assets/themes/light_plus.toml"),
        builtin_theme!("../assets/themes/pastel.toml"),
        builtin_theme!("../assets/themes/pastel_dreams.toml"),
        builtin_theme!("../assets/themes/solarized_dark.toml"),
        builtin_theme!("../assets/themes/solarized_light.toml"),
        builtin_theme!("../assets/themes/light_classic.toml"),
        builtin_theme!("../assets/themes/warm_modern.toml"),
        builtin_theme!("../assets/themes/github_dark.toml"),
        builtin_theme!("../assets/themes/catppuccin_mocha.toml"),
        builtin_theme!("../assets/themes/deep_sea.toml"),
        builtin_theme!("../assets/themes/inferno.toml"),
        builtin_theme!("../assets/themes/forest.toml"),
        builtin_theme!("../assets/themes/colorful.toml"),
    ]
}

#[cfg(test)]
mod tests {
    #[test]
    fn all_builtin_themes_load_with_unique_names() {
        let themes = super::all_builtin_themes();
        assert_eq!(themes.len(), 14);
        let mut names: Vec<_> = themes.iter().map(|t| t.name.as_str()).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), 14, "theme names must be unique");
    }
}
