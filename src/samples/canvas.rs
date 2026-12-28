//! What lies on a view of the document.

use std::{
    collections::{HashMap, HashSet},
    rc::Rc,
};

use compost_components::canvas::{CanvasPaint, DrawScope};
use compost_ui::{FloatRect, PxPosition};

use super::{Sample, heard, line, nothing};
use crate::{
    FaceArrow, GraphActions, GraphLook, GraphNode, Guide, Handle, HandleActions, HandleDrag,
    HandlePart, IconSize, Key, Measure, Moment, MoveHandle, NodeRow, NodeWork, ParallelSight,
    RotateRings, ScaleHandle, Sight, Socket, SocketKind, SocketShape, TimelineActions, Track, Turn,
    Vec3, ViewLabelKind, Wire, dimension_text,
    graph::{graph_ground, node_box, socket_key},
    handles::{HandleInks, draw_part, drawn, point},
    icon_button,
    kit::*,
    node_card, node_graph, number_field, on_model_field, rulers, timeline, view_cube, view_label,
};

struct Still;

impl HandleActions for Still {
    fn on_drag(&self, _: &HandleDrag) {}
    fn on_drop(&self, _: &HandleDrag) {}
    fn on_back(&self, _: &Handle) {}
}

impl GraphActions for Still {
    fn on_choose(&self, _: HashSet<Key>) {}
    fn on_move(&self, _: HashSet<Key>, _: PxPosition) {}
    fn on_wire(&self, _: Wire, _: Option<Wire>) {}
    fn on_cut(&self, _: Vec<Wire>) {}
}

impl TimelineActions for Still {
    fn on_scrub(&self, _: f64) {}
    fn on_play(&self) {}
    fn on_start(&self) {}
    fn on_choose(&self, _: HashSet<Key>) {}
    fn on_move(&self, _: HashSet<Key>, _: f64) {}
    fn on_stretch(&self, _: HashSet<Key>, _: f64, _: f64) {}
}

/// Turned `yaw` about what is up, and looking down by `pitch`.
pub(crate) fn turned(yaw: f64, pitch: f64) -> Turn {
    let (y, p) = (yaw.to_radians(), pitch.to_radians());
    Turn::looking(Vec3::new(-p.cos() * y.sin(), -p.cos() * y.cos(), -p.sin()))
}

/// A handle on a view of its own.
#[derive(Clone, PartialEq)]
struct Shown {
    handle: Handle,
    at: PxPosition,
    turn: Turn,
    lit: Option<HandlePart>,
    /// A box of this size under it.
    block: Option<Vec3>,
}

fn shown(handle: impl Into<Handle>, at: [f32; 2]) -> Shown {
    Shown {
        handle: handle.into(),
        at: PxPosition::from_f32_xy(at[0], at[1]),
        turn: turned(145.0, 28.0),
        lit: None,
        block: None,
    }
}

impl Shown {
    fn turn(self, yaw: f64, pitch: f64) -> Self {
        Self {
            turn: turned(yaw, pitch),
            ..self
        }
    }

    fn lit(self, part: HandlePart) -> Self {
        Self {
            lit: Some(part),
            ..self
        }
    }

    fn block(self, x: f64, y: f64, z: f64) -> Self {
        Self {
            block: Some(Vec3::new(x, y, z)),
            ..self
        }
    }
}

#[compost]
fn stand(what: Shown) {
    let sight = ParallelSight::new(what.turn, what.at, 1.0);
    let colors = Ditto::colors();
    let inks = HandleInks::current();
    let mut stands = Modifier::new()
        .size(Dp(200.0), Dp(170.0))
        .clip_shape(rounded(Dp(8.0)))
        .background(colors.surface_low);
    if let Some(size) = what.block {
        stands = stands.draw_behind(move |scope: DrawScope| {
            draw_block(&scope, sight, size, colors.surface_high, colors.outline);
        });
    }
    let (handle, lit) = (what.handle, what.lit);
    let stands = if lit.is_none() {
        let sight = move || Some(Rc::new(sight) as Rc<dyn Sight>);
        crate::handles(stands, vec![handle], sight, Rc::new(Still), false)
    } else {
        stands.draw_behind(move |scope: DrawScope| {
            let mut parts = drawn(&handle, &sight, inks);
            parts.sort_by(|one, other| other.depth.total_cmp(&one.depth));
            for part in &parts {
                draw_part(&scope, part, part.part == lit, 1.0);
            }
        })
    };
    boxed().modifier(stands);
}

fn draw_block(scope: &DrawScope, sight: ParallelSight, size: Vec3, ground: Color, edge: Color) {
    let (w, d, h) = (size.x / 2.0, size.y / 2.0, size.z);
    let v = Vec3::new;
    let sides = [
        (
            Vec3::Z,
            [v(-w, -d, h), v(w, -d, h), v(w, d, h), v(-w, d, h)],
        ),
        (
            Vec3::X,
            [v(w, -d, 0.0), v(w, d, 0.0), v(w, d, h), v(w, -d, h)],
        ),
        (
            -Vec3::X,
            [v(-w, -d, 0.0), v(-w, d, 0.0), v(-w, d, h), v(-w, -d, h)],
        ),
        (
            Vec3::Y,
            [v(-w, d, 0.0), v(w, d, 0.0), v(w, d, h), v(-w, d, h)],
        ),
        (
            -Vec3::Y,
            [v(-w, -d, 0.0), v(w, -d, 0.0), v(w, -d, h), v(-w, -d, h)],
        ),
    ];
    for (out, corners) in sides {
        if out.dot(sight.turn().facing) < 0.0 {
            let corners = corners.map(|corner| point(sight.at(corner).expect("a place")));
            scope.draw_polygon(&corners, ground);
            scope.draw_polygon(&corners, CanvasPaint::stroke(edge, 1.0));
        }
    }
}

#[compost]
fn stands(shown: Vec<Vec<Shown>>) {
    column().item_spacing(Dp(8.0)).children(move || {
        for (at, line) in shown.iter().enumerate() {
            let line = line.clone();
            key(at, || {
                row().item_spacing(Dp(8.0)).children(move || {
                    for (at, one) in line.iter().enumerate() {
                        key(at, || {
                            stand(one.clone());
                        });
                    }
                });
            });
        }
    });
}

pub(super) fn samples() -> Vec<Sample> {
    vec![
        Sample::new("MoveHandle", 570, || {
            let at = [75.0, 120.0];
            let whole = || shown(MoveHandle::new(0, Vec3::ZERO), at);
            let only = |axes| shown(MoveHandle::new(0, Vec3::ZERO).shown(axes), at);
            stands(vec![
                vec![
                    whole(),
                    whole().lit(HandlePart::Arrow(2)),
                    whole().lit(HandlePart::Square(2)),
                ],
                vec![
                    whole().lit(HandlePart::Centre),
                    whole().turn(92.0, 3.0),
                    only([false, false, true]),
                ],
                vec![only([true, false, true])],
            ]);
        }),
        Sample::new("FaceArrow", 390, || {
            let arrow = || FaceArrow::new(0, Vec3::new(0.0, 0.0, 44.0), Vec3::Z);
            let on = |arrow: FaceArrow| shown(arrow, [100.0, 125.0]).block(110.0, 80.0, 44.0);
            stands(vec![
                vec![
                    on(arrow()),
                    on(arrow()).lit(HandlePart::Arrow(0)),
                    on(arrow().waiting(true)),
                ],
                vec![
                    on(arrow().locked(true)),
                    on(arrow().keeps(DittoIcons::JOIN_INNER)),
                ],
            ]);
        }),
        Sample::new("RotateRings", 390, || {
            let rings = || RotateRings::new(0, Vec3::ZERO);
            let at = [100.0, 85.0];
            stands(vec![
                vec![
                    shown(rings(), at),
                    shown(rings(), at).lit(HandlePart::Ring(0)),
                    shown(rings().about(Vec3::new(0.5, 0.3, 0.8)), at),
                ],
                vec![shown(rings().centre(), at)],
            ]);
        }),
        Sample::new("ScaleHandle", 390, || {
            let scale = || shown(ScaleHandle::new(0, Vec3::ZERO), [75.0, 120.0]);
            stands(vec![
                vec![
                    scale(),
                    scale().lit(HandlePart::Arrow(2)),
                    scale().lit(HandlePart::Centre),
                ],
                vec![scale().block(110.0, 90.0, 50.0)],
            ]);
        }),
        Sample::new("ViewCube", 130, || {
            row().item_spacing(Dp(20.0)).children(|| {
                let turns = [(135.0, 35.26), (160.0, 20.0), (-30.0, -30.0), (180.0, 0.0)];
                for (at, (yaw, pitch)) in turns.into_iter().enumerate() {
                    key(at, || {
                        view_cube(move || turned(yaw, pitch), heard, heard);
                    });
                }
            });
        }),
        Sample::new("NodeCard", 420, || {
            let [sound, value] = kinds();
            let noise = vec![
                NodeRow::output("sound", "Sound", &sound),
                NodeRow::output("loud", "Loudness", &value),
            ];
            let noise = GraphNode::new("noise", "Noise", [0.0, 0.0], NodeWork::Makes, noise)
                .icon(DittoIcons::NOTIFICATIONS)
                .width(Dp(160.0));
            let filter = vec![
                NodeRow::input("in", "In", &sound),
                NodeRow::input_with("cutoff", "Cutoff", &value, || {
                    number_field(800.0, heard, "Cutoff").unit(Measure::HERTZ);
                }),
                NodeRow::output("out", "Sound", &sound),
            ];
            let filter =
                GraphNode::new("filter", "Filter", [290.0, 0.0], NodeWork::Changes, filter)
                    .icon(DittoIcons::TUNE)
                    .trouble("Nothing reads this sound");
            let nodes = vec![noise, filter];
            let wire = |from: &str, to: &str| {
                Wire::new(Socket::new("noise", from), Socket::new("filter", to))
            };
            let one = vec![wire("sound", "in")];
            let two = vec![wire("sound", "in"), wire("loud", "cutoff")];
            let actions: Rc<dyn GraphActions> = Rc::new(Still);
            let at = PxPosition::from_f32_xy(20.0, 20.0);
            column().item_spacing(Dp(8.0)).children(move || {
                let (above, wires, still) = (nodes.clone(), one.clone(), actions.clone());
                boxed()
                    .modifier(Modifier::new().size(Dp(680.0), Dp(200.0)))
                    .children(move || {
                        let chosen = HashSet::from([Key::from("filter")]);
                        node_graph(above.clone(), wires.clone(), chosen, still.clone())
                            .look(GraphLook::remember_at(at, 1.0));
                    });
                let (below, wires, still) = (nodes.clone(), two.clone(), actions.clone());
                boxed()
                    .modifier(Modifier::new().size(Dp(680.0), Dp(160.0)))
                    .children(move || {
                        node_graph(below.clone(), wires.clone(), HashSet::new(), still.clone())
                            .look(GraphLook::remember_at(at, 0.55));
                    });
            });
        }),
        Sample::new("NodeParts", 260, node_parts),
        Sample::new("Rulers", 340, || {
            boxed()
                .modifier(Modifier::new().size(Dp(680.0), Dp(300.0)))
                .children(|| {
                    let origin = PxPosition::from_f32_xy(120.0, 60.0);
                    let chosen = FloatRect {
                        x: 20.0,
                        y: 5.0,
                        width: 40.0,
                        height: 25.0,
                    };
                    rulers(origin, 5.2, Measure::MILLIMETRES)
                        .chosen(chosen)
                        .pointer(|| Some(PxPosition::from_f32_xy(480.0, 250.0)))
                        .guides(vec![Guide::new(0, true, 75.0), Guide::new(1, false, 40.0)]);
                });
        }),
        Sample::new("Timeline", 280, || {
            let keys = |track: &str, at: &[i32]| -> Vec<Moment> {
                (at.iter())
                    .map(|at| Moment::new(format!("{track}{at}"), f64::from(*at)))
                    .collect()
            };
            let ear = Track::new(0, "Ear, left", keys("e", &[0, 8, 16]));
            let head = Track::new(1, "Head", keys("h", &[0, 20]));
            let sound = vec![
                Moment::new("s", 4.0).until(14.0).named("Footsteps"),
                Moment::new("t", 18.0).until(27.0).named("Wind"),
            ];
            let sound = Track::new(2, "Sound", sound);
            column()
                .modifier(Modifier::new().width(Dp(560.0)))
                .item_spacing(Dp(20.0))
                .children(move || {
                    let still: Rc<dyn TimelineActions> = remember(|| Rc::new(Still)).get();
                    let chosen = |keys: &[&str]| keys.iter().map(|key| Key::from(*key)).collect();
                    let two = vec![ear.clone(), head.clone()];
                    timeline(two, || 8.0, 32.0, chosen(&["e8"]), still.clone());
                    let three = vec![ear.clone(), head.clone(), sound.clone()];
                    timeline(three, || 11.0, 32.0, chosen(&["e8", "h20", "s"]), still);
                });
        }),
        Sample::new("ViewLabel", 60, || {
            line(|| {
                view_label("R36");
                view_label("U7, pin 7").kind(ViewLabelKind::Target);
                view_label("0.12 mm, needs 0.2").kind(ViewLabelKind::Fault);
            });
        }),
        Sample::new("DimensionText", 110, || {
            row()
                .modifier(
                    Modifier::new()
                        .fill_max_width()
                        .clip_shape(rounded(Dp(8.0)))
                        .background(Color::from_srgba8(0x3A, 0x39, 0x46, 0xFF))
                        .padding_all(Dp(16.0)),
                )
                .item_spacing(Dp(28.0))
                .cross_axis_alignment(CrossAxisAlignment::Center)
                .children(|| {
                    let unit = Measure::MILLIMETRES;
                    dimension_text(260.0).unit(unit.clone()).on_open(nothing);
                    dimension_text(100.0).unit(unit.clone()).before("Ø");
                    on_model_field(50.0, heard, "Height")
                        .unit(unit)
                        .focused(true);
                });
        }),
    ]
}

/// What the sockets of the nodes carry.
fn kinds() -> [SocketKind; 2] {
    [
        SocketKind::new("Sound", Color::from_srgba8(0x6F, 0xCF, 0x97, 0xFF)),
        SocketKind::new("Value", Color::from_srgba8(0xF2, 0xC1, 0x4E, 0xFF))
            .shaped(SocketShape::Diamond),
    ]
}

fn node_parts() {
    let look = GraphLook::remember_at(PxPosition::ZERO, 1.0);
    let ground = Modifier::new()
        .size(Dp(680.0), Dp(220.0))
        .background(Ditto::colors().surface);
    let at = |left: f64, top: f64| {
        Modifier::new().padding(Padding::new(Dp(left), Dp(top), Dp::ZERO, Dp::ZERO))
    };
    boxed()
        .modifier(graph_ground(ground, look))
        .children(move || {
            let [sound, value] = kinds();
            node_box("Example box", Color::from_srgba8(0x5F, 0xD3, 0x9A, 0xFF)).modifier(
                Modifier::new()
                    .padding_all(Dp(16.0))
                    .size(Dp(300.0), Dp(150.0)),
            );
            let rows = vec![
                NodeRow::input("in", "Example", &sound),
                NodeRow::output("out", "Example", &value),
            ];
            let node = GraphNode::new("a", "Example", [0.0; 2], NodeWork::Shapes, rows)
                .icon(DittoIcons::TUNE)
                .actions(|| {
                    icon_button(DittoIcons::VISIBILITY_OFF, "Bypass", nothing)
                        .size(IconSize::Small);
                    icon_button(DittoIcons::MORE_VERT, "More", nothing).size(IconSize::Small);
                });
            node_card(Rc::new(node))
                .modifier(at(40.0, 54.0))
                .chosen(true)
                .wired(HashMap::from([(Key::from("in"), "Example".to_owned())]));
            let names = ["Example of a depth (cm)", "Example of quite another length"];
            let rows = names.map(|name| {
                NodeRow::input_with(name, name, &value, move || {
                    number_field(0.5, heard, name);
                })
            });
            let node = GraphNode::new("b", "Long names", [0.0; 2], NodeWork::Makes, rows.to_vec())
                .icon(DittoIcons::TUNE)
                .width(Dp(240.0))
                .names(Dp(140.0));
            node_card(Rc::new(node)).modifier(at(360.0, 54.0));
            socket_key(vec![sound, value]).modifier(
                Modifier::new()
                    .align(Alignment::BottomStart)
                    .padding_all(Dp(12.0)),
            );
        });
}
