use std::path::Path;

use ratatui::{
    layout::{Constraint, Layout},
    style::{Color, Style},
    text::{Line, Span},
    widgets::Paragraph,
};
use ratcn::{Dialog, Input};

use crate::actions::Action;
use crate::export_import_content::resolve_save_path;
use crate::state::{AppState, Mode};

/// The save-file dialog shown in `Mode::SaveModal`, declared as a modal layer.
///
/// Sketch:
/// ```text
/// ┌─  save ──────────────────────────────────────────┐
/// │  [filename input                          ] .ktr  │
/// │  path: /resolved/full/path/filename.ktr           │
/// └───────────────────────────────────────────────────┘
/// ```
///
/// Enter (the input's submit) saves, Esc (the dialog's dismiss) cancels.
/// `cwd` is displayed on the second row when the input is empty (instead of a
/// resolved-path preview).  It must be supplied by the caller so this function
/// performs no I/O.
pub(crate) fn save_dialog(cwd: &Path) -> Dialog<AppState, Action> {
    let cwd = cwd.to_string_lossy().into_owned();

    Dialog::new()
        .title(" \u{f0c7} save ")
        .outer_width(60)
        .on_dismiss(|| Action::SaveModalCancel)
        .content(2, move |ctx| {
            let [input_row, path_row] =
                Layout::vertical([Constraint::Length(1), Constraint::Length(1)]).areas(ctx.area());

            ctx.component(
                "filename",
                Input::new()
                    .value(save_input, Action::SaveModalInput)
                    .placeholder("filename")
                    .suffix(".ktr")
                    .on_submit(|| Action::SaveModalConfirm),
                input_row,
            );

            // ── Row 2: resolved path preview ──────────────────────────────────
            let input_text = save_input(ctx.state()).value();
            let path_line = if !input_text.is_empty() {
                let resolved = resolve_save_path(input_text);
                Line::from(vec![
                    Span::styled("   → ", Style::default().fg(Color::DarkGray)),
                    Span::styled(
                        resolved.to_string_lossy().into_owned(),
                        Style::default().fg(Color::DarkGray),
                    ),
                ])
            } else {
                Line::from(vec![
                    Span::styled("cwd: ", Style::default().fg(Color::DarkGray)),
                    Span::styled(cwd, Style::default().fg(Color::DarkGray)),
                ])
            };
            ctx.paint_widget(Paragraph::new(path_line), path_row);
        })
}

/// The filename being typed; empty outside `Mode::SaveModal` (the retained
/// dialog can still be asked between a mode change and the next frame).
fn save_input(state: &AppState) -> &ratcn::InputState {
    match &state.mode {
        Mode::SaveModal { input, .. } => input,
        _ => super::empty_input(),
    }
}
