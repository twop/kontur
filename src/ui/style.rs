// ── UI style ──────────────────────────────────────────────────────────────────
//
// kontur's own look for UI chrome (panels, dialogs, palettes), beside the
// color theme: `ratcn::Theme` holds colors only, so the shape of things lives
// here.

use ratatui::symbols::border;
use ratcn::{BorderStyle, Theme};

use super::components::{CommandPaletteStyle, DialogStyle};

pub struct UiStyle {
    /// The line-drawing characters of every panel and dialog border.
    pub border: BorderStyle,
}

/// The look every kontur panel and dialog draws with.  Change it here to
/// restyle all of them.
pub const UI: UiStyle = UiStyle {
    border: BorderStyle::Rounded,
};

impl UiStyle {
    /// The border characters, for kontur's own `Block`s.
    pub const fn border_set(&self) -> border::Set<'static> {
        self.border.to_border_set()
    }

    /// The theme's dialog colors, with this border.
    pub const fn dialog(&self, theme: &Theme) -> DialogStyle {
        let mut style = DialogStyle::from_theme(theme);
        style.border_style = self.border;
        style
    }

    /// The theme's command palette colors, with this border.
    pub fn palette(&self, theme: &Theme) -> CommandPaletteStyle {
        let mut style = CommandPaletteStyle::from_theme(theme);
        style.border_style = self.border;
        style
    }
}
