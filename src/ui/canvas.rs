// ── Canvas components ─────────────────────────────────────────────────────────
//
// The whiteboard as ratcn components: one `Whiteboard` covering the canvas,
// with a `NodeView` child per visible node.  Neither is focusable, so keys
// fall through `Ratcn::handle_event` as `Ignored` and reach kontur's own
// mode bindings (see `main.rs`).
//
// Paint order follows declaration order: the whiteboard paints edges first
// (its own `paint` is queued before its children), the nodes paint over them,
// and the overlay closure queued after the nodes paints labels on top.
//
// Edges are painted, not declared: ratcn hit-tests rectangles, and a routed
// path is not one.  Pointer handling for edges belongs in
// `Whiteboard::handle_event`, testing the pointer against the path cells.

use ratcn::runtime::{ChildId, Component, DeclareCtx, PaintCtx};

use super::{
    NodePlacement, node_placement, render_canvas_overlays, render_connections, render_node,
};
use crate::actions::Action;
use crate::state::{AppState, NodeId};

/// The whole canvas: owns edge painting and the overlays above the nodes.
pub struct Whiteboard;

impl Component<AppState, Action> for Whiteboard {
    fn declare(&mut self, ctx: &mut DeclareCtx<'_, AppState, Action>) {
        let state = ctx.state();
        let area = ctx.area();

        for node in &state.nodes {
            if let Some(placement) = node_placement(node, &state.vp, area.as_size()) {
                ctx.component(
                    node_child_id(node.id),
                    NodeView {
                        id: node.id,
                        placement,
                    },
                    placement.area,
                );
            }
        }

        // Queued after the nodes, so it paints above them.
        let errors = super::route_errors(&state.nodes, &state.edges);
        ctx.paint(move |ctx| {
            let (state, theme) = (ctx.state(), ctx.theme);
            ctx.with_buffer(area, |area, buf| {
                render_canvas_overlays(buf, area, theme, state, &errors)
            });
        });
    }

    fn paint(&mut self, ctx: &mut PaintCtx<'_, AppState>) {
        let (state, theme) = (ctx.state(), ctx.theme);
        ctx.with_buffer(ctx.area(), |area, buf| {
            render_connections(
                buf,
                area,
                theme,
                &state.nodes,
                &state.edges,
                &state.vp,
                &state.mode,
            );
        });
    }
}

/// One node on the canvas.  Declared at its on-screen rect, so the runtime
/// already hit-tests and hovers it; give it a `handle_event` for mouse input.
struct NodeView {
    id: NodeId,
    placement: NodePlacement,
}

impl Component<AppState, Action> for NodeView {
    fn declare(&mut self, _ctx: &mut DeclareCtx<'_, AppState, Action>) {}

    fn paint(&mut self, ctx: &mut PaintCtx<'_, AppState>) {
        let state = ctx.state();
        let Some(node) = state.nodes.iter().find(|n| n.id == self.id) else {
            return;
        };
        let (placement, theme) = (self.placement, ctx.theme);
        ctx.with_buffer(placement.area, |_, buf| {
            render_node(buf, theme, node, placement, &state.mode)
        });
    }
}

/// Stable ratcn identity for a node, so focus, hover, and gestures follow the
/// node rather than its position in `AppState::nodes`.
fn node_child_id(id: NodeId) -> ChildId {
    ChildId::from(format!("node-{}", id.0))
}
