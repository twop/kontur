pub mod canvas;
pub mod components;
pub mod copy_as_modal;
pub mod props;
pub mod save_modal;
pub mod select_diagram_file_modal;
pub mod status_bar;
pub mod style;
pub mod text_export;
pub mod theme_palette;

use std::path::Path;

use ratatui::crossterm::event::KeyCode;
use ratatui::{
    Frame,
    buffer::Buffer,
    layout::{Alignment, Constraint, Layout, Offset, Position, Rect, Size},
    style::{Color, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Cell, Clear, Paragraph, Row, Table, Widget},
};
use ratcn::{Theme, runtime::Ratcn};

use crate::actions::Action;
use style::UI;

use crate::path::{self, PathError};
use crate::screen_space::Screen;
use crate::state::{
    AppState, BlockMode, CornerStyle, Edge, EdgeId, EdgeMode, Mode, Node, NodeId, Side, TextAlignH,
    Viewport,
};
use crate::{
    geometry::{CanvasRect, SPoint, SRect},
    state::TextAlignV,
};
use smallvec::SmallVec;

// ── Shared helpers ────────────────────────────────────────────────────────────

/// An empty text field, for ratcn input bindings to read when the mode that
/// owns the real one has already ended (a retained dialog can be asked once
/// more between a mode change and the next frame).
pub(crate) fn empty_input() -> &'static ratcn::InputState {
    // `InputState` is not `Sync`, so one leaked instance per (UI) thread.
    thread_local! {
        static EMPTY: &'static ratcn::InputState = Box::leak(Box::default());
    }
    EMPTY.with(|empty| *empty)
}

/// The canvas: the theme's background and body text.
pub(crate) fn canvas_style(theme: &Theme) -> Style {
    Style::default().bg(theme.background).fg(theme.foreground)
}

/// A floating panel (hints, properties, debug): the theme's raised surface,
/// the same fill ratcn's dialogs use.
pub(crate) fn panel_style(theme: &Theme) -> Style {
    Style::default().bg(theme.surface).fg(theme.foreground)
}

// ── Shared layout helpers ─────────────────────────────────────────────────────

/// Shift `content_area` vertically according to `align_v` so that `line_count`
/// lines of text appear at the correct vertical position within the area.
///
/// The returned rect has its origin moved down by the appropriate offset and its
/// height shrunk by the same amount so that widgets rendered into it do not
/// overflow the original `content_area`.
fn v_aligned_content_area(content_area: Rect, line_count: u16, align_v: TextAlignV) -> Rect {
    let wiggle_room = content_area.height.saturating_sub(line_count);
    match align_v {
        TextAlignV::Top => content_area,

        TextAlignV::Center => content_area
            .offset(Offset::new(0, (wiggle_room / 2) as i32))
            .resize(Size::new(
                content_area.as_size().width,
                content_area
                    .as_size()
                    .height
                    .saturating_sub(wiggle_room / 2),
            )),

        TextAlignV::Bottom => content_area
            .offset(Offset::new(0, wiggle_room as i32))
            .resize(Size::new(
                content_area.as_size().width,
                content_area.as_size().height.saturating_sub(wiggle_room),
            )),
    }
}

// ── Node rendering ────────────────────────────────────────────────────────────

/// Where a node lands on screen: its viewport-clipped rect, and which of its
/// borders survive the clipping.
///
/// The canvas declares each node at `area` (its hit-test geometry) and paints
/// it from the same placement, so the two cannot disagree.
#[derive(Clone, Copy)]
pub(crate) struct NodePlacement {
    pub area: Rect,
    pub borders: Borders,
}

/// Project `node` through `vp` onto a canvas of `canvas_size` cells, or `None`
/// when no part of it is visible.
pub(crate) fn node_placement(
    node: &Node,
    vp: &Viewport,
    canvas_size: Size,
) -> Option<NodePlacement> {
    let frame_canvas_rect = CanvasRect::from_center(vp.animated_center(), canvas_size);
    let node_rect = node.rect;
    let clipped = node_rect.clip_by(frame_canvas_rect)?;

    if clipped.size.width == 0 || clipped.size.height == 0 {
        return None;
    }

    let mut borders = Borders::NONE;

    if node_rect.left() == clipped.left() {
        borders |= Borders::LEFT;
    }
    if node_rect.right() == clipped.right() {
        borders |= Borders::RIGHT;
    }
    if node_rect.top() == clipped.top() {
        borders |= Borders::TOP;
    }
    if node_rect.bottom() == clipped.bottom() {
        borders |= Borders::BOTTOM;
    }

    let area = Screen::to_ratatui_rect(Screen::rect(vp, clipped), frame_canvas_rect.size);
    Some(NodePlacement { area, borders })
}

/// Paint one node at its precomputed `placement`.
pub(crate) fn render_node(
    buf: &mut Buffer,
    theme: &Theme,
    node: &Node,
    placement: NodePlacement,
    mode: &Mode,
) {
    let NodePlacement { area, borders } = placement;

    let editing = if let Mode::SelectedBlock(id, BlockMode::Editing { textarea, .. }) = mode
        && *id == node.id
    {
        Some(textarea)
    } else {
        None
    };

    let is_selected = matches!(mode, Mode::SelectedBlock(id, _) if *id == node.id);
    let is_multi_selected = match mode {
        Mode::MultiSelected { ids } => ids.contains(&node.id),
        Mode::MultiSelecting { selected, .. } => selected.contains(&node.id),
        _ => false,
    };

    Clear.render(area, buf);

    // Normal (unselected) border type reflects the node's corner_style property.
    let normal_border_type = match node.props.corner_style {
        CornerStyle::Sharp => BorderType::Plain,
        CornerStyle::Rounded => BorderType::Rounded,
    };

    // While editing:       primary double border.
    // While selected:      primary border (single-select).
    // While multi-selected: primary border (consistent with single-select).
    // Normal:              plain/rounded border per corner_style, foreground.
    let selection = Style::default().fg(theme.primary);
    let block = if editing.is_some() {
        Block::default()
            .borders(borders)
            .border_type(BorderType::Double)
            .border_style(selection)
    } else if is_selected || is_multi_selected {
        Block::default()
            .borders(borders)
            .border_type(normal_border_type)
            .border_style(selection)
    } else {
        Block::default()
            .borders(borders)
            .border_type(normal_border_type)
    }
    .style(canvas_style(theme))
    .padding(node.padding.to_ratatui());

    let content_area = block.inner(area);
    block.render(area, buf);

    if content_area.width > 0 && content_area.height > 0 {
        if let Some(textarea) = editing {
            // Render the TextArea widget inline — it owns cursor rendering.
            let line_count = textarea.lines().len() as u16;
            let ta_area = v_aligned_content_area(content_area, line_count, node.props.text_align_v);
            // The +1 horizontal union is needed to accommodate the cursor
            // character at the right edge without clipping it.
            textarea.render(ta_area.union(ta_area.offset(Offset::new(1, 0))), buf);
        } else {
            use ratatui::text::Text;
            let text = Text::from_iter(node.lines.iter().map(|l| Line::from(l.as_str())));
            let text_align = match node.props.text_align_h {
                TextAlignH::Left => Alignment::Left,
                TextAlignH::Center => Alignment::Center,
                TextAlignH::Right => Alignment::Right,
            };
            let v_aligned_area = v_aligned_content_area(
                content_area,
                text.lines.len() as u16,
                node.props.text_align_v,
            );
            Paragraph::new(text)
                .alignment(text_align)
                .render(v_aligned_area, buf);
        }
    }
}

/// Paint every visible node onto a canvas covering `area`.
pub(crate) fn render_nodes(
    buf: &mut Buffer,
    area: Rect,
    theme: &Theme,
    nodes: &[Node],
    vp: &Viewport,
    mode: &Mode,
) {
    for node in nodes {
        if let Some(placement) = node_placement(node, vp, area.as_size()) {
            render_node(buf, theme, node, placement, mode);
        }
    }
}

// ── Connection rendering ──────────────────────────────────────────────────────

/// Draw all edges onto a canvas covering `area`.
///
/// The selected edge (if any is identified by `mode`) is rendered in yellow to
/// match the selection colour used for nodes.
pub(crate) fn render_connections(
    buf: &mut Buffer,
    area: Rect,
    theme: &Theme,
    nodes: &[Node],
    edges: &[Edge],
    vp: &Viewport,
    mode: &Mode,
) {
    use crate::path::PathSymbol;

    let selected_edge_id = if let Mode::SelectedEdge(id, _) = mode {
        Some(*id)
    } else {
        None
    };

    let frame_rect = SRect::from_center(vp.animated_center(), area.as_size());

    for edge in edges {
        let is_selected = selected_edge_id == Some(edge.id);

        match path::calculate_path(nodes, edge) {
            Ok((path_iter, _bounds)) => {
                for (pt, sym) in path_iter.take(100) {
                    if !frame_rect.contains(pt) {
                        continue;
                    }

                    let color = if is_selected {
                        // Selected edge: everything in primary (matches node
                        // selection colour).
                        theme.primary
                    } else {
                        // Normal edge: arrowheads primary, line segments foreground.
                        match sym {
                            PathSymbol::ArrowRight
                            | PathSymbol::ArrowLeft
                            | PathSymbol::ArrowDown
                            | PathSymbol::ArrowUp => theme.primary,
                            _ => theme.foreground,
                        }
                    };

                    let ratatui_pos =
                        Screen::to_ratatui_point(Screen::point(vp, pt), area.as_size());

                    if let Some(cell) = buf.cell_mut(ratatui_pos) {
                        cell.set_symbol(sym.to_symbol()).set_fg(color);
                    }
                }
            }
            // Missing nodes draw nothing; unimplemented routes are reported
            // by `route_errors`.
            Err(PathError::NodeNotFound) | Err(PathError::NotImplemented(_)) => {}
        }
    }
}

/// One error string per edge whose route is not implemented yet, for the
/// error bar.
pub(crate) fn route_errors(nodes: &[Node], edges: &[Edge]) -> Vec<String> {
    edges
        .iter()
        .filter_map(|edge| match path::calculate_path(nodes, edge) {
            Err(PathError::NotImplemented(details)) => Some(format!(
                "unimplemented route: {:?} → {:?}",
                details.from_side, details.to_side
            )),
            _ => None,
        })
        .collect()
}

fn get_connection_center(nodes: &[Node], edge: &Edge) -> Option<SPoint> {
    let (path, _) = path::calculate_path(nodes, edge).ok()?;
    let mut second_iter = path.clone();
    let count = path.count();
    let (mid_point, _) = second_iter.nth(count / 2)?;
    Some(mid_point)
}

// ── Error bar ─────────────────────────────────────────────────────────────────

/// Render routing errors as a single line at the very top of the frame.
///
/// Multiple errors are joined with `  |  `.  The bar is only drawn when there
/// is at least one error.
fn render_error_bar(buf: &mut Buffer, area: Rect, theme: &Theme, errors: &[String]) {
    if errors.is_empty() {
        return;
    }
    let bar = Rect::new(area.x, area.y, area.width, 1);
    let text = errors.join("  |  ");
    Paragraph::new(text.as_str())
        .style(Style::default().fg(theme.destructive))
        .render(bar, buf);
}

// ── Selection label overlay ───────────────────────────────────────────────────

/// Render a single jump label at the given screen position.
///
/// The matched prefix (already typed) is shown muted; the remaining suffix is
/// shown bold on the theme's accent.
fn render_jump_label(
    buf: &mut Buffer,
    area: Rect,
    theme: &Theme,
    label: &str,
    current: &str,
    pos: Position,
) {
    use ratatui::style::Modifier;
    let Position { x, y } = pos;
    if x >= area.width || y >= area.height {
        return;
    }

    let matched_len = current.len();
    let matched = &label[..matched_len];
    let rest = &label[matched_len..];

    let matched_style = Style::default().fg(theme.muted_foreground);
    let hint_style = Style::default()
        .fg(theme.primary_foreground)
        .bg(theme.accent)
        .add_modifier(Modifier::BOLD);

    let spans = vec![
        Span::styled(matched, matched_style),
        Span::styled(rest, hint_style),
    ];

    let label_w = label.chars().count() as u16;
    let available_w = area.width.saturating_sub(x);
    let render_w = label_w.min(available_w);
    if render_w == 0 {
        return;
    }

    Paragraph::new(Line::from(spans)).render(Rect::new(x, y, render_w, 1), buf);
}

fn render_selection_labels(
    buf: &mut Buffer,
    area: Rect,
    theme: &Theme,
    nodes: &[Node],
    edges: &[Edge],
    vp: &Viewport,
    node_labels: &[(NodeId, String)],
    edge_labels: &[(EdgeId, String)],
    current: &str,
) {
    let viewport_rect = CanvasRect::from_center(vp.animated_center(), area.as_size());
    // ── Node labels ───────────────────────────────────────────────────────────
    for (id, label) in node_labels {
        if !label.starts_with(current) {
            continue;
        }

        let node = match nodes.iter().find(|n| n.id == *id) {
            Some(n) if viewport_rect.contains(n.rect.center()) => n,
            _ => continue,
        };

        render_jump_label(
            buf,
            area,
            theme,
            label,
            current,
            Screen::to_ratatui_point(Screen::point(vp, node.rect.center()), viewport_rect.size),
        );
    }

    // ── Edge labels ───────────────────────────────────────────────────────────
    for (id, label) in edge_labels {
        if !label.starts_with(current) {
            continue;
        }

        let edge = match edges.iter().find(|e| e.id == *id) {
            Some(e) => e,
            None => continue,
        };

        let center = match get_connection_center(nodes, edge) {
            Some(center) if viewport_rect.contains(center) => center,
            _ => continue,
        };

        render_jump_label(
            buf,
            area,
            theme,
            label,
            current,
            Screen::to_ratatui_point(Screen::point(vp, center), viewport_rect.size),
        );
    }
}

// ── Connect-edge label overlay ────────────────────────────────────────────────

/// Render jump labels for all target nodes while in `BlockMode::ConnectingEdge`.
///
/// The source node (`source_id`) is skipped; all other visible nodes that still
/// match the typed `current` prefix are labelled using the shared
/// `render_jump_label` primitive.
fn render_connect_labels(
    buf: &mut Buffer,
    area: Rect,
    theme: &Theme,
    nodes: &[Node],
    vp: &Viewport,
    source_id: NodeId,
    node_labels: &[(NodeId, String)],
    current: &str,
) {
    let viewport_rect = CanvasRect::from_center(vp.animated_center(), area.as_size());

    for (id, label) in node_labels {
        if *id == source_id {
            continue;
        }
        if !label.starts_with(current) {
            continue;
        }

        let node = match nodes.iter().find(|n| n.id == *id) {
            Some(n) if viewport_rect.contains(n.rect.center()) => n,
            _ => continue,
        };

        render_jump_label(
            buf,
            area,
            theme,
            label,
            current,
            Screen::to_ratatui_point(Screen::point(vp, node.rect.center()), viewport_rect.size),
        );
    }
}

// ── Multi-select label overlay ────────────────────────────────────────────────

/// Render jump labels for the multi-select overlay (`Mode::MultiSelecting`).
///
/// All visible nodes receive a label.  Nodes already in `selected` are rendered
/// with a **green** background to signal that they are currently in the
/// selection set; all others use the standard **cyan** background.
fn render_multi_select_labels(
    buf: &mut Buffer,
    area: Rect,
    theme: &Theme,
    nodes: &[Node],
    vp: &Viewport,
    node_labels: &[(NodeId, String)],
    current: &str,
    selected: &SmallVec<[NodeId; 4]>,
) {
    use ratatui::style::Modifier;

    let viewport_rect = CanvasRect::from_center(vp.animated_center(), area.as_size());

    for (id, label) in node_labels {
        if !label.starts_with(current) {
            continue;
        }

        let node = match nodes.iter().find(|n| n.id == *id) {
            Some(n) if viewport_rect.contains(n.rect.center()) => n,
            _ => continue,
        };

        let pos =
            Screen::to_ratatui_point(Screen::point(vp, node.rect.center()), viewport_rect.size);

        let Position { x, y } = pos;
        if x >= area.width || y >= area.height {
            continue;
        }

        let matched_len = current.len();
        let matched = &label[..matched_len];
        let rest = &label[matched_len..];

        let matched_style = Style::default().fg(theme.muted_foreground);
        // Already-selected nodes: primary background; others: accent (as in
        // every other label overlay).
        let bg = if selected.contains(id) {
            theme.primary
        } else {
            theme.accent
        };
        let hint_style = Style::default()
            .fg(theme.primary_foreground)
            .bg(bg)
            .add_modifier(Modifier::BOLD);

        let label_w = label.chars().count() as u16;
        let available_w = area.width.saturating_sub(x);
        let render_w = label_w.min(available_w);
        if render_w == 0 {
            continue;
        }

        let spans = vec![
            Span::styled(matched, matched_style),
            Span::styled(rest, hint_style),
        ];
        Paragraph::new(Line::from(spans)).render(Rect::new(x, y, render_w, 1), buf);
    }
}

// ── Edge tweak label overlays ─────────────────────────────────────────────────

/// Render 's' / 'e' labels at the geometrically ordered connection points of
/// the selected edge while in `EdgeMode::TweakEndpoint`.
///
/// 's' is placed at the left-most (or top-most) connection point; 'e' at the
/// other.  Uses `path::edge_endpoints_ordered` for the ordering so update and
/// render agree on which endpoint is which.
fn render_tweak_endpoint_labels(
    buf: &mut Buffer,
    area: Rect,
    theme: &Theme,
    nodes: &[Node],
    edges: &[Edge],
    vp: &Viewport,
    edge_id: EdgeId,
) {
    let edge = match edges.iter().find(|e| e.id == edge_id) {
        Some(e) => e,
        None => return,
    };
    let ((left_node_id, left_side), (right_node_id, right_side)) =
        match crate::path::edge_endpoints_ordered(nodes, edge) {
            Some(pair) => pair,
            None => return,
        };

    let viewport_rect = CanvasRect::from_center(vp.animated_center(), area.as_size());

    let left_node = nodes.iter().find(|n| n.id == left_node_id);
    let right_node = nodes.iter().find(|n| n.id == right_node_id);

    if let Some(node) = left_node {
        let pt = crate::path::connection_point(node, left_side);
        if viewport_rect.contains(pt) {
            render_jump_label(
                buf,
                area,
                theme,
                "s",
                "",
                Screen::to_ratatui_point(Screen::point(vp, pt), viewport_rect.size),
            );
        }
    }
    if let Some(node) = right_node {
        let pt = crate::path::connection_point(node, right_side);
        if viewport_rect.contains(pt) {
            render_jump_label(
                buf,
                area,
                theme,
                "e",
                "",
                Screen::to_ratatui_point(Screen::point(vp, pt), viewport_rect.size),
            );
        }
    }
}

/// Render h/j/k/l labels at the four connection points of the node whose side
/// is being chosen, while in `EdgeMode::TweakSide`.
fn render_tweak_side_labels(
    buf: &mut Buffer,
    area: Rect,
    theme: &Theme,
    nodes: &[Node],
    vp: &Viewport,
    node_id: NodeId,
) {
    let node = match nodes.iter().find(|n| n.id == node_id) {
        Some(n) => n,
        None => return,
    };

    let viewport_rect = CanvasRect::from_center(vp.animated_center(), area.as_size());

    let side_labels: &[(&str, Side)] = &[
        ("h", Side::Left),
        ("j", Side::Bottom),
        ("k", Side::Top),
        ("l", Side::Right),
    ];

    for (label, side) in side_labels {
        let pt = crate::path::connection_point(node, *side);
        if viewport_rect.contains(pt) {
            render_jump_label(
                buf,
                area,
                theme,
                label,
                "",
                Screen::to_ratatui_point(Screen::point(vp, pt), viewport_rect.size),
            );
        }
    }
}

// ── Hints panel ───────────────────────────────────────────────────────────────

/// Format a `KeyCode` as a short human-readable string.
fn key_label(code: &KeyCode) -> String {
    match code {
        KeyCode::Char(' ') => "space".to_string(),
        KeyCode::Char(c) => c.to_string(),
        KeyCode::Enter => "enter".to_string(),
        KeyCode::Esc => "esc".to_string(),
        KeyCode::Backspace => "bksp".to_string(),
        KeyCode::Left => "←".to_string(),
        KeyCode::Right => "→".to_string(),
        KeyCode::Up => "↑".to_string(),
        KeyCode::Down => "↓".to_string(),
        KeyCode::Tab => "tab".to_string(),
        other => format!("{:?}", other),
    }
}

/// Format a full key binding (modifiers + key code) as a human-readable string.
///
/// The `ALT`/`META` modifier is rendered as the nerd-font option symbol `⌥`.
/// The `SHIFT` modifier is omitted when it is already implied by an uppercase
/// character key (e.g. `SHIFT+h` is shown as `H`).
fn binding_label(key: &crate::binding::KeyBinding) -> String {
    use ratatui::crossterm::event::KeyModifiers;

    let base = key_label(&key.key);

    // SHIFT implied by an uppercase char — don't repeat it.
    let show_shift = key.modifiers.contains(KeyModifiers::SHIFT)
        && !matches!(key.key, KeyCode::Char(c) if c.is_uppercase());

    let mut prefix = String::new();
    if key.modifiers.contains(KeyModifiers::ALT) {
        prefix.push_str("⌥+");
    }
    if key.modifiers.contains(KeyModifiers::CONTROL) {
        prefix.push_str("ctrl+");
    }
    if show_shift {
        prefix.push_str("shift+");
    }

    format!("{}{}", prefix, base)
}

/// Build `(key_string, description)` pairs for a set of bindings.
///
/// Each `Binding::Single` becomes one row with its key and description.
/// Each `Binding::Group` becomes one row with all member keys joined and the group name.
/// Each `Binding::Listen` becomes one row with `…` as the key and the description.
fn hint_table_data(bindings: &[crate::binding::Binding]) -> Vec<(String, String)> {
    bindings
        .iter()
        .map(|b| match b {
            crate::binding::Binding::Single(inst) => {
                let key = binding_label(&inst.key);
                let desc = inst.description.to_string();
                (key, desc)
            }
            crate::binding::Binding::Group {
                name,
                bindings: members,
            } => {
                let keys: String = members
                    .iter()
                    .map(|i| key_label(&i.key.key))
                    .collect::<Vec<_>>()
                    .join("");
                (keys, name.clone())
            }
            crate::binding::Binding::Listen(listener) => {
                let desc = listener.description.to_string();
                ("…".to_string(), desc)
            }
            crate::binding::Binding::Menu { key, name, .. } => {
                let k = binding_label(key);
                (k, format!("{} >", name))
            }
            crate::binding::Binding::Hint { keys, description } => {
                (keys.to_string(), description.to_string())
            }
        })
        .collect()
}

/// Render the hints panel anchored to the bottom-right corner, framed and
/// aligned using a `Table` widget.
///
/// `header` is displayed as the block title (e.g. the menu name or the current
/// mode name).
fn render_hints_panel(
    frame: &mut Frame,
    theme: &Theme,
    bindings: &[crate::binding::Binding],
    header: &str,
) {
    let data = hint_table_data(bindings);
    if data.is_empty() {
        return;
    }

    let key_style = Style::default().fg(theme.primary);
    let desc_style = Style::default().fg(theme.muted_foreground);

    // Compute column widths from actual content.
    let key_col_w = data
        .iter()
        .map(|(k, _)| k.chars().count())
        .max()
        .unwrap_or(1) as u16;
    let desc_col_w = data
        .iter()
        .map(|(_, d)| d.chars().count())
        .max()
        .unwrap_or(1) as u16;

    // Build table rows.
    let rows: Vec<Row> = data
        .into_iter()
        .map(|(key, desc)| {
            Row::new(vec![
                Cell::from(key).style(key_style),
                Cell::from(desc).style(desc_style),
            ])
        })
        .collect();

    let row_count = rows.len() as u16;

    let fa = frame.area();

    // panel_w = border(1) + key_col + gap(1) + desc_col + border(1)
    let panel_w = (1 + key_col_w + 1 + desc_col_w + 1).min(fa.width);
    // panel_h = border(1) + rows + border(1)
    let panel_h = (row_count + 2).min(fa.height);

    // Anchor: bottom-right.
    let x = fa.width.saturating_sub(panel_w);
    let y = fa.height.saturating_sub(panel_h);

    let area = Rect::new(x, y, panel_w, panel_h);

    let title = format!(" {} ", header);
    let block = Block::default()
        .title(title.as_str())
        .borders(Borders::ALL)
        .border_set(UI.border_set())
        .border_style(Style::default().fg(theme.border))
        // Unlike the other panels, the hints sit on the canvas itself.
        .style(canvas_style(theme));

    let table = Table::new(
        rows,
        [
            Constraint::Length(key_col_w),
            Constraint::Length(desc_col_w),
        ],
    )
    .block(block)
    .column_spacing(1);

    frame.render_widget(Clear, area);
    frame.render_widget(table, area);
}

// ── Generic debug panel ───────────────────────────────────────────────────────

/// Render a titled, bordered panel anchored to the **bottom-left** corner of the
/// frame.
///
/// `content` is a pre-built [`Paragraph`] (without a block attached).
/// `content_w` / `content_h` are the inner dimensions of the content — the
/// panel will add 2 cells on each axis for the border.
fn render_debug_panel(
    buf: &mut Buffer,
    fa: Rect,
    theme: &Theme,
    title: &str,
    content: Paragraph,
    content_w: u16,
    content_h: u16,
) {
    let panel_w = (content_w + 2).min(fa.width);
    let panel_h = (content_h + 2).min(fa.height);
    let x = 0;
    let y = fa.height.saturating_sub(panel_h);
    let area = Rect::new(x, y, panel_w, panel_h);

    let block = Block::default()
        .title(title)
        .borders(Borders::ALL)
        .border_set(UI.border_set())
        .border_style(Style::default().fg(theme.border))
        .style(panel_style(theme));

    Clear.render(area, buf);
    content.block(block).render(area, buf);
}

// ── Edge shape debug panel ────────────────────────────────────────────────────

/// When an edge is selected (`EdgeMode::Selected`), render a top-right debug
/// panel showing the [`ConnectorShape`] classification as a pretty-printed Rust
/// value (`{:#?}`).
pub(crate) fn render_edge_shape_panel(
    buf: &mut Buffer,
    area: Rect,
    theme: &Theme,
    nodes: &[Node],
    edges: &[Edge],
    mode: &Mode,
) {
    let Mode::SelectedEdge(edge_id, crate::state::EdgeMode::Selected) = mode else {
        return;
    };
    let Some(edge) = edges.iter().find(|e| e.id == *edge_id) else {
        return;
    };
    let Some((shape, ordered_endpoints)) = crate::path::classify_path(nodes, edge) else {
        return;
    };

    let (start, runs) = shape.clone().into_runs();
    let runs_lines: String = runs
        .iter()
        .map(|(dir, steps)| format!("  {:?}", (dir, steps)))
        .collect::<Vec<_>>()
        .join("\n");
    let text = format!(
        "{shape:#?}\n\nstart: {start:?}\nruns:\n{runs_lines}\nrelations:{:?}",
        ordered_endpoints.relation
    );
    let content_w = text.lines().map(|l| l.len()).max().unwrap_or(0) as u16;
    let content_h = text.lines().count() as u16;

    let para = Paragraph::new(text).style(Style::default().fg(theme.muted_foreground));
    render_debug_panel(buf, area, theme, " shape ", para, content_w, content_h);
}

// ── Key log bar ───────────────────────────────────────────────────────────────

#[allow(dead_code)]
fn render_key_log(frame: &mut Frame, key_log: &[String]) {
    let fa = frame.area();
    let area = Rect::new(0, fa.height.saturating_sub(1), fa.width, 1);
    let text = key_log.join("  ");
    frame.render_widget(
        Paragraph::new(text).style(Style::default().fg(Color::DarkGray)),
        area,
    );
}

// ── Canvas overlays ───────────────────────────────────────────────────────────

/// Paint everything the canvas shows above its nodes: the route error bar and
/// the label overlays of the label-driven modes.
pub(crate) fn render_canvas_overlays(
    buf: &mut Buffer,
    area: Rect,
    theme: &Theme,
    state: &AppState,
    errors: &[String],
) {
    let (nodes, edges, vp, mode) = (&state.nodes, &state.edges, &state.vp, &state.mode);

    render_error_bar(buf, area, theme, errors);
    if let Mode::Selecting {
        node_labels,
        edge_labels,
        current,
        ..
    } = mode
    {
        render_selection_labels(
            buf,
            area,
            theme,
            nodes,
            edges,
            vp,
            node_labels,
            edge_labels,
            current,
        );
    }
    if let Mode::SelectedBlock(
        source_id,
        BlockMode::ConnectingEdge {
            node_labels,
            current,
        },
    ) = mode
    {
        render_connect_labels(
            buf,
            area,
            theme,
            nodes,
            vp,
            *source_id,
            node_labels,
            current,
        );
    }
    if let Mode::MultiSelecting {
        node_labels,
        current,
        selected,
    } = mode
    {
        render_multi_select_labels(buf, area, theme, nodes, vp, node_labels, current, selected);
    }
    if let Mode::SelectedEdge(edge_id, EdgeMode::TweakEndpoint) = mode {
        render_tweak_endpoint_labels(buf, area, theme, nodes, edges, vp, *edge_id);
    }
    if let Mode::SelectedEdge(_, EdgeMode::TweakSide { node_id }) = mode {
        render_tweak_side_labels(buf, area, theme, nodes, vp, *node_id);
    }
}

// ── Top-level render ──────────────────────────────────────────────────────────

/// Draw one frame.
///
/// Everything that is (or will become) interactive is declared through
/// `ratcn`: the canvas with its node components, the side panels, and the
/// dialogs as modal layers.  The hints panel and status bar are painted onto
/// the frame afterwards so they stay above (and undimmed by) any modal.
pub fn render_app(
    frame: &mut Frame,
    ratcn: &mut Ratcn<AppState, Action>,
    state: &AppState,
    theme: &Theme,
    bindings: &[crate::binding::Binding],
    hints_header: &str,
    _key_log: &[String],
    is_dirty: bool,
    cwd: &Path,
) {
    let fa = frame.area();

    // Reserve 1 row at the bottom for the status bar.
    let [_canvas_area, status_area] =
        Layout::vertical([Constraint::Min(0), Constraint::Length(1)]).areas(fa);

    frame.render_widget(ratatui::widgets::Clear, fa);
    frame.buffer_mut().set_style(fa, canvas_style(theme));

    ratcn.render(frame, fa, state, theme, |ctx| {
        // The canvas projects onto the full frame, as the label/jump logic
        // in `update` expects.
        ctx.component("canvas", canvas::Whiteboard, fa);

        ctx.paint(move |ctx| {
            let (state, theme) = (ctx.state(), ctx.theme);
            ctx.with_buffer(fa, |area, buf| {
                render_edge_shape_panel(buf, area, theme, &state.nodes, &state.edges, &state.mode);
                if let Mode::SelectedBlock(_, BlockMode::PropEditing { panel })
                | Mode::SelectedEdge(_, EdgeMode::PropEditing { panel }) = &state.mode
                {
                    props::render_props_panel(buf, area, theme, panel);
                }
            });
        });

        match &ctx.state().mode {
            Mode::FileSelection(fs) => {
                ctx.modal(
                    "open",
                    select_diagram_file_modal::file_selection_palette(fs),
                    fa,
                );
            }
            Mode::SaveModal { .. } => {
                ctx.modal("save", save_modal::save_dialog(cwd), fa);
            }
            Mode::CopyAsModal { .. } => {
                ctx.modal("copy_as", copy_as_modal::copy_as_dialog(), fa);
            }
            Mode::ThemePicker { query, .. } => {
                ctx.modal(
                    "theme",
                    theme_palette::theme_palette(query.value(), state.theme),
                    fa,
                );
            }
            _ => {}
        }
    });

    render_hints_panel(frame, theme, bindings, hints_header);
    status_bar::render_status_bar(
        frame,
        status_area,
        theme,
        state.working_file.as_deref(),
        is_dirty,
    );
    // render_key_log(frame, _key_log);
}
