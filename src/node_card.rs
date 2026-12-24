//! A box of a graph.

use std::rc::Rc;

use compost_components::canvas::{CanvasPaint, DrawScope};
use compost_ui::PxPosition;

use crate::{
    GraphNode, IconSize,
    colors::node_ground,
    floating_content,
    graph::{NODE_HEAD, NODE_ROW, NodeRow, PAD, density},
    icon_button,
    kit::*,
    theme::SEMI_BOLD,
};

fn dp(side: f32) -> Dp {
    Dp(f64::from(side))
}

/// How a socket is drawn while a wire is pulled: those that fit grow, the rest dim.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SocketState {
    Rest,
    Fits,
    Dim,
}

/// A node: its title on the ground of the work it does, a row for each socket and setting, and the sockets on its edge.
/// `wired` names what an input is driven by, none where nothing is, which then shows its own field. `far`, only its name
/// stays, in the same box, so that no wire moves.
#[compost]
pub(crate) fn node_card(
    node: Rc<GraphNode>,
    chosen: bool,
    wired: Vec<Option<String>>,
    on_unplug: CallbackWith<NodeRow>,
    state: CallbackWith<NodeRow, SocketState>,
    far: bool,
    modifier: Option<Modifier>,
) {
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
                let shown = state.call(row.clone());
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
                    plugged[index].is_some(),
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
                        return;
                    }
                    let (rows, wired) = (node.rows.clone(), wired.clone());
                    column()
                        .modifier(Modifier::new().padding_symmetric(Dp::ZERO, dp(PAD)))
                        .children(move || {
                            for (at, row) in rows.iter().enumerate() {
                                key(at, || {
                                    entry(row.clone(), on_unplug).by_optional(wired[at].clone());
                                });
                            }
                        });
                    if let Some(picture) = node.picture.clone() {
                        let stands = Modifier::new()
                            .fill_max_width()
                            .padding(Padding::new(Dp(8.0), Dp::ZERO, Dp(8.0), Dp(8.0)))
                            .clip_shape(rounded(Dp(8.0)))
                            .background(Ditto::colors().well);
                        boxed().modifier(stands).children(move || picture.call(()));
                    }
                    if !node.trouble.is_empty() {
                        let trouble = node.trouble.clone();
                        row()
                            .modifier(Modifier::new().padding(Padding::new(
                                Dp(12.0),
                                Dp::ZERO,
                                Dp(12.0),
                                Dp(8.0),
                            )))
                            .item_spacing(Dp(6.0))
                            .children(move || {
                                let error = Ditto::colors().error;
                                icon(DittoIcons::ERROR).size(Dp(16.0)).tint(error);
                                text(trouble.clone())
                                    .style(Ditto::types().small)
                                    .color(error)
                                    .lines(3);
                            });
                    }
                });
            });
    });
}

#[compost]
fn head(node: Rc<GraphNode>, far: bool) {
    let stands = Modifier::new()
        .fill_max_width()
        .height(dp(NODE_HEAD))
        .clip_shape(corners([12.0, 12.0, 0.0, 0.0].map(Dp)))
        .background(node_ground(node.work.color()))
        .padding_symmetric(Dp(12.0), Dp::ZERO);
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
        });
}

#[compost]
fn entry(what: NodeRow, on_unplug: CallbackWith<NodeRow>, by: Option<String>) {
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
                Modifier::new().width(Dp(72.0))
            } else {
                Modifier::new().weight(1.0)
            };
            text(name).modifier(room).style(small).color(ink);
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
                    on_unplug.call(what.clone());
                })
                .size(IconSize::Small);
            }
        });
}
