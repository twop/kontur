// ── Themes ────────────────────────────────────────────────────────────────────
//
// The themes kontur can paint with, and which one is showing right now.  Every
// color kontur draws — the canvas as well as the ratcn components — comes from
// the active `ratcn::Theme`.

use fuzzy_matcher::{FuzzyMatcher, skim::SkimMatcherV2};
use ratatui::style::Color;
use ratcn::{Theme, color::dim};

use crate::state::{AppState, Mode};

/// Helix's `nord-night`: Nord with a darker background and a dimmer body text
/// (`nord0 = #252933`, `nord4 = #C0C5CF`), leaning on the Aurora colors.
///
/// `Theme` is `#[non_exhaustive]`, so a custom theme starts from a preset and
/// overrides fields rather than using a struct literal.
const fn nord_night() -> Theme {
    let background = Color::Rgb(0x25, 0x29, 0x33); // nord0 (night)
    let field = Color::Rgb(0x2e, 0x34, 0x40); // stock nord0 becomes the well
    let foreground = Color::Rgb(0xc0, 0xc5, 0xcf); // nord4 (night)
    let primary = Color::Rgb(0x88, 0xc0, 0xd0); // nord8
    let mut theme = Theme::nord();
    theme.name = "Nord Night";
    theme.background = background;
    theme.field = field;
    theme.surface = dim(background, field, 50);
    theme.foreground = foreground;
    theme.muted_foreground = dim(foreground, background, 30);
    theme.primary = primary;
    theme.primary_foreground = background;
    theme.accent = Color::Rgb(0xb4, 0x8e, 0xad); // nord15
    theme.warning = Color::Rgb(0xeb, 0xcb, 0x8b); // nord13
    theme.destructive = Color::Rgb(0xbf, 0x61, 0x6a); // nord11
    theme.ring = dim(primary, background, 10);
    theme.cursor = primary;
    theme
}

/// Every selectable theme, in picker order.  The first is the default:
/// `Theme::terminal()`, which paints with the terminal's own colors.
pub const THEMES: [Theme; 8] = [
    Theme::terminal(),
    nord_night(),
    Theme::default_dark(),
    Theme::catppuccin(),
    Theme::gruvbox(),
    Theme::nord(),
    Theme::tokyo_night(),
    Theme::solarized(),
];

/// A theme in [`THEMES`].
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ThemeId(usize);

/// The theme a session starts with.
pub const DEFAULT_THEME: ThemeId = ThemeId(0);

impl ThemeId {
    pub fn theme(self) -> &'static Theme {
        &THEMES[self.0]
    }
}

/// The themes whose name matches `query`, best match first; every theme, in
/// picker order, for an empty query.
///
/// This is the theme picker's whole result list, so the picker and `update`
/// (which keeps the highlighted theme on the first match) always agree.
pub fn matching_themes(query: &str) -> Vec<ThemeId> {
    if query.is_empty() {
        return (0..THEMES.len()).map(ThemeId).collect();
    }

    let matcher = SkimMatcherV2::default();
    let mut scored: Vec<(ThemeId, i64)> = THEMES
        .iter()
        .enumerate()
        .filter_map(|(idx, theme)| {
            matcher
                .fuzzy_match(theme.name, query)
                .map(|score| (ThemeId(idx), score))
        })
        .collect();
    // Highest score first; ties keep picker order (the sort is stable).
    scored.sort_by(|(_, a), (_, b)| b.cmp(a));
    scored.into_iter().map(|(id, _)| id).collect()
}

/// The theme to paint this frame with: the theme highlighted in the picker
/// while it is open (a live preview, never stored), else the session's theme.
pub fn view_theme(state: &AppState) -> &'static Theme {
    match state.mode {
        Mode::ThemePicker {
            cursor: Some(id), ..
        } => id.theme(),
        _ => state.theme.theme(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(ids: &[ThemeId]) -> Vec<&'static str> {
        ids.iter().map(|id| id.theme().name).collect()
    }

    // The picker lists every theme until the user types, starting with the
    // default.
    #[test]
    fn empty_query_lists_every_theme_in_picker_order() {
        let all = matching_themes("");
        assert_eq!(all.len(), THEMES.len());
        assert_eq!(all[0], DEFAULT_THEME);
        assert_eq!(names(&all)[1], "Nord Night");
    }

    // Typing part of a name narrows the list to the themes it names.
    #[test]
    fn query_matches_theme_names() {
        let nord = names(&matching_themes("nord"));
        assert_eq!(nord.len(), 2);
        assert!(nord.contains(&"Nord Night") && nord.contains(&"Nord"));
        assert!(matching_themes("zzz").is_empty());
    }
}
