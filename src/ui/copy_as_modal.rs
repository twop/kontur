// ── "Copy as" dialog ──────────────────────────────────────────────────────────
//
// Format picker for `Mode::CopyAsModal`: a ratcn `Dialog` holding a `List` of
// formats.  j/k (or arrows) move the highlight, Enter or a click copies the
// whole scene in that format, Esc closes.

use ratatui::text::Line;
use ratcn::{List, ListItem};

use super::components::Dialog;
use super::style::UI;
use crate::actions::{Action, CopyFormat};
use crate::export_import_content::SupportedEmbeddingType;
use crate::prop_panel::{ICON_MARKDOWN, ICON_PLAIN, ICON_PYTHON, ICON_RUST};
use crate::state::{AppState, Mode};

/// The formats offered, in display order: `(icon, label, format)`.
const FORMATS: [(&str, &str, CopyFormat); 4] = [
    (ICON_PLAIN, "plain", CopyFormat::Plain),
    (
        ICON_MARKDOWN,
        "markdown",
        CopyFormat::Embedded(SupportedEmbeddingType::Markdown),
    ),
    (
        ICON_PYTHON,
        "python",
        CopyFormat::Embedded(SupportedEmbeddingType::Python),
    ),
    (
        ICON_RUST,
        "rust",
        CopyFormat::Embedded(SupportedEmbeddingType::Rust),
    ),
];

pub(crate) fn copy_as_dialog() -> Dialog<AppState, Action> {
    Dialog::new()
        .style(|theme| UI.dialog(theme))
        .title(" copy as ")
        .outer_width(28)
        .on_dismiss(|| Action::Cancel)
        .content(FORMATS.len() as u16, |ctx| {
            let formats = List::new(
                FORMATS
                    .iter()
                    .map(|(icon, label, fmt)| ListItem::new(*fmt, format!("{icon} {label}"))),
            )
            .item_focus(
                |state: &AppState| match &state.mode {
                    Mode::CopyAsModal { cursor, .. } => Some(*cursor),
                    _ => None,
                },
                |fmt, _offset| Action::CopyAsCursor(fmt),
            )
            // Nothing is "selected": choosing a format is the copy itself.
            .selection(|_: &AppState| None, Action::CopyAs)
            .paint_item(|_, row| Line::from(format!(" {}", row.label)));

            let area = ctx.area();
            ctx.component("formats", formats, area);
        })
}
