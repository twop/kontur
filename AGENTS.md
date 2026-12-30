# kontur — Agent Index

Keep this file in sync with the codebase. When a file is added, renamed, or deleted under `src/`, update the tree and the file index below accordingly. Descriptions are two sentences max; list key identifiers but do not expand on them.

---

## Project

A terminal whiteboard/diagram editor written in Rust. Renders using `ratatui` (+ its re-exported `crossterm`) through the `ratcn` component runtime, keyboard-driven (Vim-style), and follows the **ELM (Model-View-Update)** architecture.

**ELM layer map:**
- Model → `src/state.rs`
- Messages → `src/actions.rs`
- Update → `src/update.rs`
- View → `src/ui/mod.rs`
- Runtime → `ratcn::runtime::Ratcn<AppState, Action>`: retains each frame's declared components and routes events to them; their messages are `Action`s applied by `update`. Keys no component handles fall through to the mode bindings in `src/binding.rs`.

---

## File Tree

```
kontur/
├── Cargo.toml
├── Cargo.lock
└── src/
    ├── main.rs
    ├── actions.rs
    ├── binding.rs
    ├── export_import_content.rs
    ├── geometry.rs
    ├── labels.rs
    ├── path.rs
    ├── scene_save.rs
    ├── screen_space.rs
    ├── state.rs
    ├── theme.rs
    ├── update.rs
    ├── viewport.rs
    ├── prop_panel.rs
    ├── startup_selection/
    │   ├── mod.rs
    │   ├── io_scan_diagram_files.rs
    │   └── select_diagram_file.rs
    └── ui/
        ├── mod.rs
        ├── canvas.rs
        ├── components/
        │   ├── mod.rs
        │   ├── command_palette.rs
        │   └── dialog.rs
        ├── copy_as_modal.rs
        ├── props.rs
        ├── save_modal.rs
        ├── select_diagram_file_modal.rs
        ├── status_bar.rs
        ├── style.rs
        ├── text_export.rs
        └── theme_palette.rs
```

---

## File Index

- **Cargo.toml** — Package manifest, edition, and all dependencies (`ratatui`, `ratcn`, `serde`, `damped-springs`, `tween`, etc.).

- **src/main.rs** — Entry point: terminal setup/teardown, the ratcn host loop (events go to `Ratcn::handle_event` first, unhandled keys to the mode bindings), and side-effect dispatch (scene save/load, host-file backlink resync). Key functions: `bootstrap_small_demo_graph`, `load_scene_file`, `resolve_key`, `resolve_menu`.

- **src/state.rs** — Central data model; the ELM Model. Key types: `AppState` (incl. `working_backlink`, `theme`), `Node`, `NodeProperties`, `Edge`, `Mode` (incl. `CopyAsModal`, `ThemePicker`, `FileSelection`), `BlockMode`, `EdgeMode`, `NodeId`, `EdgeId`, `GraphId`, `CornerStyle`, `TextAlignH`, `TextAlignV`, `NodePropChange`, `PropPanelCoord`.

- **src/actions.rs** — All user action variants; the ELM Message type. Key types: `Action` (incl. `FileSelectionInput`/`FileSelectionConfirm` etc.), `CopyFormat`.

- **src/update.rs** — Pure state-transition function; the ELM Update. Key functions/types: `update`, `UpdateResult`, `Effect` (incl. `LoadSceneFrom`), `wrap_for_format`.

- **src/theme.rs** — The selectable `ratcn::Theme`s (Terminal default, Nord Night, ratcn presets) and the one painted this frame (the picker's live preview, else the session theme). Key items: `THEMES`, `ThemeId`, `DEFAULT_THEME`, `matching_themes`, `view_theme`.

- **src/prop_panel.rs** — Data model and builders for the node/edge properties panel; also hosts the shared embedding-format icon constants (`ICON_MARKDOWN`/`ICON_PYTHON`/`ICON_RUST`/`ICON_PLAIN`). Key types/functions: `PropPanel`, `PropSection`, `PropItem`, `node_prop_panel`, `edge_prop_panel`.

- **src/export_import_content.rs** — Detects/formats diagram embeddings inside host files (Markdown/Python/Rust) and resolves save paths. Key types/functions: `SupportedEmbeddingType`, `DiagramEmbedding`, `scan_for_embeddings`, `format_embedded_diagram`, `resync_backlink_host_file`, `resolve_save_path`.

- **src/startup_selection/mod.rs** — Module declarations for startup file-selection.

- **src/startup_selection/io_scan_diagram_files.rs** — Scans a directory for native `.ktr` files and embedded backlinks. Key types/functions: `DiagramScanItem`, `Backlink`, `io_scan_path_for_kontur_files`.

- **src/startup_selection/select_diagram_file.rs** — Fuzzy-matching state and ranking for the startup file picker. Key types/functions: `FuzzyMatchingFiles`, `FileSelectionState`, `fuzzy_match_files`.

- **src/ui/mod.rs** — The ELM View: declares each frame through ratcn (canvas, side panels, dialogs as modal layers), then paints the hints panel and status bar above it; also the buffer-based canvas painters. Key functions: `render_app`, `node_placement`, `render_node`, `render_connections`, `render_canvas_overlays`, `render_hints_panel`.

- **src/ui/canvas.rs** — The canvas as ratcn components: a `Whiteboard` that paints edges and label overlays, with a non-focusable `NodeView` per visible node (hit-test geometry for future mouse input). Key types: `Whiteboard`, `NodeView`.

- **src/ui/components/** — Vendored copies of ratcn 0.2.1's `Dialog` and `CommandPalette` (made like `cargo ratcn add`), whose styles gain a `border_style`; `mod.rs` lists the edits to re-apply on a ratcn upgrade. Key types: `Dialog`, `DialogStyle`, `CommandPalette`, `CommandPaletteItem`, `CommandPaletteStyle`.

- **src/ui/style.rs** — kontur's own UI look beside the color theme (border shape for every panel and dialog). Key items: `UiStyle`, `UI`.

- **src/ui/copy_as_modal.rs** — The "copy as" format picker: a ratcn `Dialog` holding a `List` of formats. Key function: `copy_as_dialog`.

- **src/ui/props.rs** — Renders a `PropPanel` as a top-right overlay. Key function: `render_props_panel`.

- **src/ui/save_modal.rs** — The save-file ratcn `Dialog`: a filename `Input` plus a resolved-path preview. Key function: `save_dialog`.

- **src/ui/select_diagram_file_modal.rs** — The startup fuzzy finder (`Mode::FileSelection`) as a ratcn `CommandPalette` showing kontur's own ranking (`.filter(false)`), with icons distinguishing native `.ktr` files from embedded backlinks. Key function: `file_selection_palette`.

- **src/ui/theme_palette.rs** — The theme picker (`Mode::ThemePicker`): a ratcn `CommandPalette` over `matching_themes`, opened from the space menu. Key function: `theme_palette`.

- **src/ui/status_bar.rs** — Renders the bottom status bar (dirty indicator + working file name). Key function: `render_status_bar`.

- **src/ui/text_export.rs** — Renders a node/edge selection to a plain unicode string via an in-memory `TestBackend`. Key types/functions: `ExportOptions`, `render_selection_to_string`.

- **src/binding.rs** — Declarative key→action binding system; also drives the hints panel display (`Binding::Hint` entries describe keys a ratcn component handles). Key types/functions: `Binding`, `BindingInstance`, `KeyListen`, `bindings_for_mode`.

- **src/geometry.rs** — Phantom-typed 2D geometry primitives for canvas coordinate space. Key types: `SPoint`, `SRect`, `Dir`, `Padding`, `CanvasPoint`, `CanvasRect`.

- **src/viewport.rs** — Animated camera supporting spring physics and ExpoOut tween strategies. Key types: `Viewport`, `AnimationConfig`.

- **src/path.rs** — Orthogonal edge routing: shape classification, path iteration, and symbol rendering. Key types/functions: `PathIter`, `ConnectorShape`, `PathSymbol`, `calculate_path`, `classify_shape_ordered`.

- **src/screen_space.rs** — Type-safe canvas→screen coordinate projection via a private marker type. Key types: `Screen`, `SPoint<Screen>`.

- **src/labels.rs** — Vimium-style jump label iterator with prefix-safe 1- and 2-char sequences. Key type: `LabelIter`.

- **src/scene_save.rs** — JSON serialization/deserialization of scenes; all serde annotations are isolated here. Key types/functions: `SceneSave`, `NodeSave`, `EdgeSave`, `to_scene_save`, `from_scene_save`.
