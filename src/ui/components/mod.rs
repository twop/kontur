// ── Vendored ratcn components ─────────────────────────────────────────────────
//
// Copies of ratcn 0.2.1's `Dialog` and `CommandPalette`, made the way
// `cargo ratcn add` makes them (tests dropped, `crate::` → `ratcn::`), so kontur
// can choose their border.  The only edits, per copy: the style gains a
// `border_style: BorderStyle` field (marked `// kontur:`), set to
// `BorderStyle::Single` wherever the style is built, and the border's
// `Block::bordered()` paint applies it with `.border_set(...)`.  Re-copy,
// re-apply those edits and run rustfmt on the copies when upgrading ratcn.

pub mod command_palette;
pub mod dialog;

pub use command_palette::{CommandPalette, CommandPaletteItem, CommandPaletteStyle};
pub use dialog::{Dialog, DialogStyle};
