use ratatui::{
    buffer::Buffer,
    layout::Rect,
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Clear, Padding, Paragraph, Widget},
};

use ratcn::{Theme, color::dim};

use crate::{
    prop_panel::{PropItem, PropPanel, PropSection},
    state::PropPanelCoord,
};

// ── Style helpers ─────────────────────────────────────────────────────────────

/// The four visual tiers for a property item (icon + label pair).
#[derive(Clone, Copy)]
enum ItemTier {
    /// Keyboard cursor is here AND this is the active value.
    FocusedSelected,
    /// Keyboard cursor is here, but this is not the active value.
    Focused,
    /// This item is the current value, but not focused.
    Selected,
    /// Neither.
    Inactive,
}

fn item_tier(
    section_idx: usize,
    item_idx: usize,
    focused: PropPanelCoord,
    item_selected: bool,
) -> ItemTier {
    if section_idx == focused.section && item_idx == focused.item {
        if item_selected {
            ItemTier::FocusedSelected
        } else {
            ItemTier::Focused
        }
    } else if item_selected {
        ItemTier::Selected
    } else {
        ItemTier::Inactive
    }
}

struct PropStyle {
    fg: Color,
    bold: bool,
    italic: bool,
}

impl PropStyle {
    fn into_style(self) -> Style {
        let mut modifiers = Modifier::empty();
        if self.bold {
            modifiers |= Modifier::BOLD;
        }
        if self.italic {
            modifiers |= Modifier::ITALIC;
        }
        Style::default().fg(self.fg).add_modifier(modifiers)
    }
}

fn prop_style_icon(theme: &Theme, tier: ItemTier) -> PropStyle {
    match tier {
        ItemTier::FocusedSelected | ItemTier::Selected => PropStyle {
            fg: theme.primary,
            bold: false,
            italic: false,
        },
        ItemTier::Focused | ItemTier::Inactive => PropStyle {
            fg: theme.muted_foreground,
            bold: false,
            italic: false,
        },
    }
}

fn prop_style_text(theme: &Theme, tier: ItemTier) -> PropStyle {
    match tier {
        ItemTier::FocusedSelected => PropStyle {
            fg: theme.primary,
            bold: true,
            italic: false,
        },
        ItemTier::Focused => PropStyle {
            fg: theme.foreground,
            bold: false,
            italic: false,
        },
        ItemTier::Selected => PropStyle {
            fg: theme.primary,
            bold: true,
            italic: false,
        },
        ItemTier::Inactive => PropStyle {
            fg: dim(theme.muted_foreground, theme.surface, 40),
            bold: false,
            italic: false,
        },
    }
}

fn section_name_style(theme: &Theme, focused: bool) -> Style {
    if focused {
        Style::default().fg(theme.muted_foreground).bold()
    } else {
        Style::default().fg(theme.muted_foreground)
    }
}

// ── Geometry helpers ──────────────────────────────────────────────────────────

/// Visible char width of a single item's text: `icon + " " + label`.
fn item_text_width(item: &PropItem) -> usize {
    item.icon.chars().count() + 1 + item.label.chars().count()
}

// ── Line builders ─────────────────────────────────────────────────────────────

fn section_header_line(theme: &Theme, section: &'static str, focused: bool) -> Line<'static> {
    Line::from(vec![Span::styled(
        section,
        section_name_style(theme, focused),
    )])
}

/// Returns `[border_top, content, border_bottom]` lines for a section's items row.
///
/// The focused item gets an underline in the theme's focus ring colour.
/// All other items are laid out inline with `   ` (3-space) separators.
fn section_item_lines(
    theme: &Theme,
    section: &PropSection,
    section_idx: usize,
    focused: PropPanelCoord,
) -> [Line<'static>; 2] {
    let ring = Style::default().fg(theme.ring);

    let mut items: Vec<Span<'static>> = vec![];
    let mut selection_spans: Vec<Span<'static>> = vec![];

    for (item_idx, item) in section.items.iter().enumerate() {
        let tier = item_tier(section_idx, item_idx, focused, item.selected);
        let icon_style = prop_style_icon(theme, tier).into_style();
        let text_style = prop_style_text(theme, tier).into_style();
        let is_focused = section_idx == focused.section && item_idx == focused.item;

        items.push(Span::styled(item.icon.to_owned(), icon_style));
        items.push(Span::styled(" ", text_style));
        items.push(Span::styled(item.label.to_owned(), text_style));

        if is_focused {
            let dashes: String = "─".repeat(item_text_width(item));
            selection_spans.push(Span::styled(format!("{}", dashes), ring));
        } else {
            selection_spans.push(Span::raw(" ".repeat(item_text_width(item))));
        }

        // Separator between items
        if item_idx + 1 < section.items.len() {
            let sep = "   ";
            items.push(Span::raw(sep));
            selection_spans.push(Span::raw(sep));
        }
    }

    [Line::from(items), Line::from(selection_spans)]
}

// ── Panel entry point ─────────────────────────────────────────────────────────

/// Build the ratatui `Line` list for a panel.
fn build_panel_lines(theme: &Theme, panel: &PropPanel) -> Vec<Line<'static>> {
    let mut lines: Vec<Line> = Vec::with_capacity(panel.sections.len() * 3);
    for (sec_idx, section) in panel.sections.iter().enumerate() {
        let is_focused_section = sec_idx == panel.focused.section;
        if let Some(section_name) = section.name {
            lines.push(section_header_line(theme, section_name, is_focused_section));
        }

        let [items_line, selection_underline_line] =
            section_item_lines(theme, section, sec_idx, panel.focused);

        lines.push(items_line);
        lines.push(selection_underline_line);
    }
    lines
}

/// Compute the visual width (in terminal columns) of the widest rendered line.
fn panel_content_width(lines: &[Line<'_>]) -> u16 {
    lines
        .iter()
        .map(|l| {
            l.spans
                .iter()
                .map(|s| s.content.chars().count())
                .sum::<usize>()
        })
        .max()
        .unwrap_or(10) as u16
}

/// Render the property panel anchored to the **top-right** corner of `fa`.
pub fn render_props_panel(buf: &mut Buffer, fa: Rect, theme: &Theme, panel: &PropPanel) {
    if panel.sections.is_empty() {
        return;
    }

    let lines = build_panel_lines(theme, panel);
    let content_width = panel_content_width(&lines);
    let content_h = lines.len() as u16;

    // +4 on each axis for the rounded border and padding
    let panel_w = (content_width + 4).min(fa.width);
    let panel_h = (content_h + 3).min(fa.height); // on the bottom there is already an empty line

    let x = fa.width.saturating_sub(panel_w);
    let y = 0;
    let area = Rect::new(x, y, panel_w, panel_h);

    let block = Block::default()
        .title(" properties ")
        .padding(Padding {
            left: 1,
            right: 1,
            top: 1,
            bottom: 0, // on the bottom we already have a new line for reserved for selection
        })
        .borders(Borders::ALL)
        .border_set(super::style::UI.border_set())
        .border_style(Style::default().fg(theme.border))
        .style(super::panel_style(theme));

    Clear.render(area, buf);
    Paragraph::new(lines).block(block).render(area, buf);
}
