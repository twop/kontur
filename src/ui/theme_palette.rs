// ── Theme picker ──────────────────────────────────────────────────────────────
//
// `Mode::ThemePicker`: a ratcn `CommandPalette` over every theme.  Typing
// narrows the list, the highlighted theme is previewed live (see
// `theme::view_theme`), Enter applies it and Esc puts the old one back.
//
// The results come from `theme::matching_themes`, with the palette's own
// filtering off, so `update` can keep the highlight on the best match.  A
// global command palette can list the same results as its theme page.

use super::components::{CommandPalette, CommandPaletteItem};
use super::style::UI;
use crate::actions::Action;
use crate::state::{AppState, Mode};
use crate::theme::{ThemeId, matching_themes};

/// The theme picker for search text `query`, marking the session's `current`
/// theme; declared as a modal layer.
pub fn theme_palette(query: &str, current: ThemeId) -> CommandPalette<ThemeId, AppState, Action> {
    let items = matching_themes(query).into_iter().map(|id| {
        let item = CommandPaletteItem::new(id, id.theme().name);
        if id == current {
            item.hint("current")
        } else {
            item
        }
    });

    CommandPalette::new(items)
        .style(|theme| UI.palette(theme))
        .filter(false)
        .query(
            |s: &AppState| match &s.mode {
                Mode::ThemePicker { query, .. } => query,
                _ => super::empty_input(),
            },
            Action::ThemePickerQuery,
        )
        .item_focus(
            |s: &AppState| match s.mode {
                Mode::ThemePicker { cursor, .. } => cursor,
                _ => None,
            },
            Action::ThemePickerCursor,
        )
        .on_select(Action::SetTheme)
        .on_dismiss(|| Action::Cancel)
        .placeholder("select theme")
        .empty_message("no matching theme")
        .outer_width(40)
        .outer_height(12)
}
