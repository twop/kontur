// ── Startup file-selection modal ──────────────────────────────────────────────
//
// `Mode::FileSelection`: a centred fuzzy finder shown when the application
// starts up pointed at a directory.  The user types to narrow the candidate
// list, navigates with Up/Down, and confirms with Enter to load the selected
// `.ktr` file — either a native source file or an embedded diagram discovered
// inside a host file (Markdown / Python / Rust).
//
// Built on ratcn's `CommandPalette` with its own filtering turned off: ranking
// stays in `select_diagram_file::fuzzy_match_files`, and the palette shows the
// ranked candidates as given.

use super::components::{CommandPalette, CommandPaletteItem};
use super::style::UI;
use crate::actions::Action;
use crate::export_import_content::SupportedEmbeddingType;
use crate::prop_panel::{ICON_MARKDOWN, ICON_PYTHON, ICON_RUST};
use crate::startup_selection::io_scan_diagram_files::DiagramScanItem;
use crate::startup_selection::select_diagram_file::{FileSelectionState, FuzzyMatchingFiles};
use crate::state::{AppState, Mode};

// ── Nerd Font icon constants ──────────────────────────────────────────────────

/// Native `.ktr` source file — a plain file glyph.
const ICON_NATIVE_FILE: &str = ""; // nf-fa-file_text_o
/// Embedded diagram (backlink) — a chain/link glyph.
const ICON_BACKLINK: &str = ""; // nf-fa-link

/// Small badge icon for the embedding type a backlink was found in.
fn embedding_icon(t: SupportedEmbeddingType) -> &'static str {
    match t {
        SupportedEmbeddingType::Markdown => ICON_MARKDOWN,
        SupportedEmbeddingType::Python => ICON_PYTHON,
        SupportedEmbeddingType::Rust => ICON_RUST,
    }
}

/// One palette row per candidate: the host path as the label, and for a
/// backlink the embedded diagram path as the right-aligned hint.
fn candidate_item(idx: usize, item: &DiagramScanItem) -> CommandPaletteItem<usize> {
    match item {
        DiagramScanItem::NativeSource(path) => CommandPaletteItem::new(
            idx,
            format!("{ICON_NATIVE_FILE} {}", path.to_string_lossy()),
        ),
        DiagramScanItem::Backlink(bl) => CommandPaletteItem::new(
            idx,
            format!("{ICON_BACKLINK} {}", bl.file_path.to_string_lossy()),
        )
        .hint(format!(
            "{} {}",
            embedding_icon(bl.embedding_type),
            bl.source_path.to_string_lossy()
        )),
    }
}

/// The matcher state, while the scan has finished.
fn fuzzy(state: &AppState) -> Option<&FuzzyMatchingFiles> {
    match &state.mode {
        Mode::FileSelection(FileSelectionState::FuzzyMatching(fm)) => Some(fm),
        _ => None,
    }
}

// ── Entry point ────────────────────────────────────────────────────────────────

/// The startup file picker for the given state, declared as a modal layer.
pub fn file_selection_palette(
    state: &FileSelectionState,
) -> CommandPalette<usize, AppState, Action> {
    let (items, empty_message): (Vec<_>, _) = match state {
        // The scan is currently synchronous so this state is only transiently
        // reachable, but it is handled for future async scanning.
        FileSelectionState::ScanningFiles => (Vec::new(), "scanning…"),
        FileSelectionState::FuzzyMatching(fm) => (
            fm.candidates()
                .map(|(idx, item)| candidate_item(idx, item))
                .collect(),
            "no matches",
        ),
    };

    CommandPalette::new(items)
        .style(|theme| UI.palette(theme))
        .filter(false)
        .query(
            |s: &AppState| fuzzy(s).map_or(super::empty_input(), FuzzyMatchingFiles::query),
            Action::FileSelectionQuery,
        )
        .item_focus(
            |s: &AppState| fuzzy(s).and_then(FuzzyMatchingFiles::cursor),
            Action::FileSelectionCursor,
        )
        .on_select(Action::FileSelectionConfirm)
        .on_dismiss(|| Action::Quit)
        .placeholder("open diagram")
        .empty_message(empty_message)
        .outer_width(90)
        .outer_height(14)
}
