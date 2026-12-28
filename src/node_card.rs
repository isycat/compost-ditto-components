//! A box of a graph.

use std::{collections::HashMap, rc::Rc};

use compost_components::canvas::{CanvasPaint, DrawScope};
use compost_components::md3::text::TextLayoutResult;
use compost_ui::{
    ComputedData, LayoutPolicy, LayoutResult, MeasurementError, Px, PxPosition,
    layout::{MeasureScope, layout},
};

use crate::{
    GraphNode, IconSize, Key,
    colors::node_ground,
    floating_content,
    graph::{NODE_HEAD, NODE_ROW, NodeRow, PAD, density},
    icon_button,
    kit::*,
    theme::SEMI_BOLD,
    tooltip, with_ink,
};

fn dp(side: f32) -> Dp {
    Dp(f64::from(side))
}

/// How a socket is drawn while a wire is pulled: those that fit grow, the rest dim.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SocketState {
    /// As it is while none is.
    #[default]
    Rest,
    /// Grown, as the wire may go in.
    Fits,
    /// Paler, as it may not.
    Dim,
}

/// # node_card
///
/// A node: its title on the ground of the work it does, a row for each socket and setting, and the sockets on its edge.
///
/// A [`node_graph`](crate::node_graph()) shows its own; alone it is for a program whose graph has gestures of its own, with
/// [`graph_ground`](crate::graph_ground()) and [`draw_wire`](crate::draw_wire()).
///
/// ## Parameters
///
/// - `node` — the node.
/// - `modifier` — layout around it.
/// - `chosen` — whether it is among those chosen.
/// - `wired` — names what the rows with a wire are driven by, by their keys: an input that is not among them shows its own
///   field. An output has an empty name.
/// - `on_unplug` — takes the wire off an input.
/// - `state` — how a row's socket is drawn while a wire is pulled.
/// - `far` — only its name stays, in the same box, so that no wire moves.
#[compost]
pub fn node_card(
    #[prop(into)] node: Rc<GraphNode>,
    modifier: Option<Modifier>,
    chosen: Option<bool>,
    wired: Option<HashMap<Key, String>>,
    on_unplug: Option<CallbackWith<NodeRow>>,
    state: Option<CallbackWith<NodeRow, SocketState>>,
    far: Option<bool>,
) {
    let (chosen, far) = (chosen.unwrap_or(false), far.unwrap_or(false));
    let wired = Rc::new(wired.unwrap_or_default());
    let colors = Ditto::colors();
    let shape = rounded(Dp(12.0));
    let ring = if chosen {
        Some(colors.primary)
    } else {
        (!node.trouble.is_empty()).then_some(colors.error)
    };
    let (ground, drawn, plugged) = (colors.surface, node.clone(), wired.clone());
    let stands = modifier
        .unwrap_or_default()
        .width(node.width)
        .alpha(if node.off { 0.5 } else { 1.0 })
        .draw_over(move |scope: DrawScope| {
            let edge = Dp(2.0).to_pixels_f32();
            if let Some(ring) = ring {
                scope.draw_round_rect(
                    [edge / 2.0; 2],
                    [scope.width - edge, scope.height - edge],
                    Dp(11.0).to_pixels_f32(),
                    CanvasPaint::stroke(ring, edge),
                );
            }
            for (index, row) in drawn.rows.iter().enumerate() {
                let Some(kind) = row.socket_kind() else {
                    continue;
                };
                let shown = state.map_or(SocketState::Rest, |state| state.call(row.clone()));
                let color = if shown == SocketState::Dim {
                    kind.color.with_alpha(0.35)
                } else {
                    kind.color
                };
                let big = shown == SocketState::Fits;
                kind.socket(
                    &scope,
                    drawn.socket_at(index, PxPosition::ZERO) * density(),
                    Dp(if big { 7.0 } else { 5.0 }).to_pixels_f32(),
                    plugged.contains_key(row.key()),
                    ground,
                    color,
                );
            }
        });
    boxed().modifier(stands).children(move || {
        let (node, wired) = (node.clone(), wired.clone());
        column()
            .modifier(
                Modifier::new()
                    .fill_max_width()
                    .floating_in(Floating::Panel, shape),
            )
            .children(move || {
                let (node, wired) = (node.clone(), wired.clone());
                floating_content(move || {
                    head(node.clone(), far);
                    if far {
                        let rows = NODE_ROW * node.rows.len() as f32;
                        spacer().modifier(Modifier::new().height(dp(2.0 * PAD + rows)));
                    } else {
                        let (node, wired) = (node.clone(), wired.clone());
                        column()
                            .modifier(Modifier::new().padding_symmetric(Dp::ZERO, dp(PAD)))
                            .children(move || {
                                for (at, row) in node.rows.iter().enumerate() {
                                    let by = wired.get(row.key()).cloned();
                                    key(at, || {
                                        entry(row.clone(), node.names)
                                            .on_unplug_optional(on_unplug)
                                            .by_optional(by);
                                    });
                                }
                            });
                    }
                    // Seen from afar it takes the same room, and is not there to see or press.
                    let node = node.clone();
                    let foot = move || foot(node.clone());
                    if far {
                        layout(Unseen).child(foot);
                    } else {
                        foot();
                    }
                });
            });
    });
}

/// Takes the room of what it holds, which is not there.
#[derive(Clone, PartialEq)]
struct Unseen;

impl LayoutPolicy for Unseen {
    fn measure(&self, scope: &mut MeasureScope<'_>) -> Result<LayoutResult, MeasurementError> {
        let given = *scope.parent_constraint().as_ref();
        let mut size = ComputedData {
            width: Px::ZERO,
            height: Px::ZERO,
        };
        for child in scope.children() {
            let child = child.measure(scope, &given)?.size();
            size.width = size.width.max(child.width);
            size.height = size.height.max(child.height);
        }
        Ok(LayoutResult::new(size))
    }
}

/// What it makes, and what is wrong with it.
#[compost]
fn foot(node: Rc<GraphNode>) {
    column().children(move || {
        if let Some(picture) = node.picture.clone() {
            let stands = Modifier::new()
                .fill_max_width()
                .padding(Padding::new(Dp(8.0), Dp::ZERO, Dp(8.0), Dp(8.0)))
                .clip_shape(rounded(Dp(8.0)))
                .background(Ditto::colors().well);
            boxed().modifier(stands).children(move || picture.call(()));
        }
        if node.trouble.is_empty() {
            return;
        }
        let trouble = node.trouble.clone();
        row()
            .modifier(Modifier::new().padding(Padding::new(Dp(12.0), Dp::ZERO, Dp(12.0), Dp(8.0))))
            .item_spacing(Dp(6.0))
            .children(move || {
                let error = Ditto::colors().error;
                icon(DittoIcons::ERROR).size(Dp(16.0)).tint(error);
                text(trouble.clone())
                    .style(Ditto::types().small)
                    .color(error)
                    .lines(3);
            });
    });
}

#[compost]
fn head(node: Rc<GraphNode>, far: bool) {
    let end = Dp(if node.actions.is_none() { 12.0 } else { 4.0 });
    let stands = Modifier::new()
        .fill_max_width()
        .height(dp(NODE_HEAD))
        .clip_shape(corners([12.0, 12.0, 0.0, 0.0].map(Dp)))
        .background(node_ground(node.work.color()))
        .padding(Padding::new(Dp(12.0), Dp::ZERO, end, Dp::ZERO));
    row()
        .modifier(stands)
        .item_spacing(Dp(8.0))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            if let Some(symbol) = node.icon {
                icon(symbol).size(Dp(16.0)).tint(Color::WHITE);
            }
            let small = Ditto::types().small;
            text(node.name.clone())
                .modifier(Modifier::new().weight(1.0))
                .style(TextStyle {
                    font_weight: SEMI_BOLD,
                    ..small
                })
                .color(Color::WHITE);
            let named = node.kind.to_lowercase() == node.name.to_lowercase();
            if !far && !node.kind.is_empty() && !named {
                text(node.kind.clone())
                    .style(small)
                    .color(Color::WHITE.with_alpha(0.75));
            }
            if let Some(actions) = node.actions.as_ref().filter(|_| !far) {
                with_ink(Some(Color::WHITE), || actions.call(()));
            }
        });
}

#[compost]
fn entry(what: NodeRow, names: Dp, on_unplug: Option<CallbackWith<NodeRow>>, by: Option<String>) {
    let ink = Ditto::colors().on_surface_variant;
    let field = match &what {
        NodeRow::Input { field, .. } if by.is_none() => field.clone(),
        NodeRow::Setting { field, .. } if by.is_none() => Some(field.clone()),
        _ => None,
    };
    let by = by.filter(|by| matches!(what, NodeRow::Input { .. }) && !by.is_empty());
    let end = Dp(if by.is_some() { 6.0 } else { 12.0 });
    let stands = Modifier::new()
        .fill_max_width()
        .height(dp(NODE_ROW))
        .padding(Padding::new(Dp(12.0), Dp::ZERO, end, Dp::ZERO));
    row()
        .modifier(stands)
        .item_spacing(Dp(4.0))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            let (small, name) = (Ditto::types().small, what.name().to_owned());
            if what.is_output() {
                row()
                    .modifier(Modifier::new().weight(1.0))
                    .main_axis_alignment(MainAxisAlignment::End)
                    .children(move || {
                        text(name.clone()).style(small).color(ink);
                    });
                return;
            }
            let room = if field.is_some() || by.is_some() {
                Modifier::new().width(names)
            } else {
                Modifier::new().weight(1.0)
            };
            let cut = remember(|| false);
            let whole = if cut.get() {
                name.clone()
            } else {
                String::new()
            };
            tooltip(whole, move || {
                text(name.clone()).style(small).color(ink).on_layout(
                    move |laid: TextLayoutResult| {
                        cut.set_if_changed(laid.has_visual_overflow);
                    },
                );
            })
            .modifier(room);
            if let Some(field) = field.clone() {
                boxed()
                    .modifier(Modifier::new().weight(1.0))
                    .children(move || field.call(()));
            }
            if let Some(by) = by.clone() {
                text(by.clone())
                    .modifier(Modifier::new().weight(1.0))
                    .style(small);
                let what = what.clone();
                icon_button(DittoIcons::CLOSE, Ditto::words().unlink(&by), move || {
                    if let Some(on_unplug) = on_unplug {
                        on_unplug.call(what.clone());
                    }
                })
                .size(IconSize::Small);
            }
        });
}
