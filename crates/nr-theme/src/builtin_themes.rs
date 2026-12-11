//! Built-in theme definitions for Atramentum
//!
//! Nineteen designed themes covering dark and light variants.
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
        builtin_theme!("../assets/themes/midnight_oil.toml"),
        builtin_theme!("../assets/themes/clotted_cream.toml"),
        builtin_theme!("../assets/themes/bubblegum_breeze.toml"),
        builtin_theme!("../assets/themes/unicorn_nap.toml"),
        builtin_theme!("../assets/themes/moonlit_lagoon.toml"),
        builtin_theme!("../assets/themes/sandcastle_siesta.toml"),
        builtin_theme!("../assets/themes/grandpas_spreadsheet.toml"),
        builtin_theme!("../assets/themes/fireside_slippers.toml"),
        builtin_theme!("../assets/themes/octopus_ink.toml"),
        builtin_theme!("../assets/themes/shrinking_violet.toml"),
        builtin_theme!("../assets/themes/krakens_nap.toml"),
        builtin_theme!("../assets/themes/ember_latte.toml"),
        builtin_theme!("../assets/themes/dragons_breath.toml"),
        builtin_theme!("../assets/themes/moss_and_mischief.toml"),
        builtin_theme!("../assets/themes/parrot_party.toml"),
        builtin_theme!("../assets/themes/burnt_toast.toml"),
        builtin_theme!("../assets/themes/grandmas_kitchen.toml"),
        builtin_theme!("../assets/themes/orange_panic.toml"),
        builtin_theme!("../assets/themes/firefly_dusk.toml"),
    ]
}

#[cfg(test)]
mod tests {
    #[test]
    fn all_builtin_themes_load_with_unique_names() {
        let themes = super::all_builtin_themes();
        assert_eq!(themes.len(), 19);
        let mut names: Vec<_> = themes.iter().map(|t| t.name.as_str()).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), 19, "theme names must be unique");
    }
}
