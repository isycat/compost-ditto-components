//! The canvas every graph is drawn and wired on.

use std::{
    cell::Cell,
    collections::{HashMap, HashSet},
    rc::Rc,
    time::Instant,
};

use compost_components::canvas::{CanvasPaint, DrawScope};
use compost_foundation::{modifier::GraphicsLayer, pointer_gestures::Touches};
use compost_ui::{
    ComputedData, Constraint, CursorEventContent, FloatRect, LayoutPolicy, LayoutResult,
    MOUSE_POINTER_ID, MeasurementError, PointerEvent, PointerEventPass, PointerId,
    PointerInputScope, PressKeyEventType, Px, PxPosition,
    layout::{MeasureScope, PlacementResult, PlacementScope, layout},
};

use crate::{
    DittoColors, Escapes, GraphLook, GraphNode, Key, MenuEntry, Socket, SocketKind, Wire,
    carry::TOUCH_SLOP,
    floating_content,
    graph::{DOTS, NodeRow, WireCurve, density, draw_wire, graph_ground},
    handle_drag::holds,
    handles::length,
    kit::*,
    menu::{AtPoint, LONG_PRESS, menu_popup},
    node_card::{SocketState, node_card},
    press::DOUBLE_TAP,
    timeline::{draw_box, overlap, rect_of, with},
};

/// What a graph does as its canvas is used. Each is one undo step.
pub trait GraphActions {
    /// These are chosen now.
    fn on_choose(&self, nodes: HashSet<Key>);

    /// `nodes` go `by` so far, in dp of the canvas.
    fn on_move(&self, nodes: HashSet<Key>, by: PxPosition);

    /// A wire was let go on a socket, `instead` of the one it was before if it was pulled off another input.
    fn on_wire(&self, wire: Wire, instead: Option<Wire>);

    /// Cut with Shift, or pulled off and let go on empty ground.
    fn on_cut(&self, wires: Vec<Wire>);

    /// `node` was dropped on `wire`, having gone `by` so far: it goes in between.
    fn on_insert(&self, _node: Key, _wire: Wire, _by: PxPosition) {}

    /// `node` was dragged out with Alt: what it was wired between closes behind it.
    fn on_take_out(&self, _node: Key, _by: PxPosition) {}

    /// A wire `from` a socket was let go on empty ground, at a place of the canvas: a small search of the nodes that
    /// fit.
    fn on_search(&self, _at: PxPosition, _from: Socket) {}

    /// `node` was pressed twice: to name it, or to go into it.
    fn on_open(&self, _node: Key) {}

    /// The ground was pressed twice at a place of the canvas, or a wire, which the new node then goes `on`; with Shift it is
    /// only to be a `bend` of it.
    fn on_add(&self, _at: PxPosition, _on: Option<Wire>, _bend: bool) {}

    /// Why nothing may flow `from` this output `to` that input; none where it may. Asked of every socket as a wire is
    /// pulled.
    fn refuses(&self, _from: &Socket, _to: &Socket) -> Option<String> {
        None
    }

    /// Whether `node` can stand in the middle of `wire`.
    fn fits(&self, _node: &Key, _wire: &Wire) -> bool {
        false
    }
}

impl PartialEq for dyn GraphActions {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::addr_eq(self, other)
    }
}

/// What the pointer has hold of on a canvas.
#[derive(Clone, PartialEq)]
enum Held {
    /// A wire's loose end: its other end is in `fixed`, which is an `output` or an input.
    Pulled {
        fixed: Socket,
        output: bool,
        off: Option<Wire>,
        /// A place of the view.
        at: PxPosition,
        over: Option<Socket>,
        why: Option<String>,
    },
    Moved {
        nodes: HashSet<Key>,
        by: PxPosition,
        out: bool,
        into: Option<Wire>,
    },
    Boxed(PxPosition, PxPosition),
    Cutting(PxPosition, PxPosition),
}

impl Held {
    fn off(&self) -> Option<&Wire> {
        match self {
            Self::Pulled { off, .. } => off.as_ref(),
            _ => None,
        }
    }

    fn into(&self) -> Option<&Wire> {
        match self {
            Self::Moved { into, .. } => into.as_ref(),
            _ => None,
        }
    }
}

/// The nodes in the order they lie, and where each is among them.
#[derive(PartialEq)]
struct Laid {
    all: Vec<Rc<GraphNode>>,
    by_key: HashMap<Key, usize>,
}

impl Laid {
    fn new(nodes: Vec<GraphNode>) -> Self {
        let by_key = (nodes.iter().enumerate())
            .map(|(at, node)| (node.key.clone(), at))
            .collect();
        Self {
            all: nodes.into_iter().map(Rc::new).collect(),
            by_key,
        }
    }

    fn get(&self, key: &Key) -> Option<&Rc<GraphNode>> {
        Some(&self.all[*self.by_key.get(key)?])
    }

    fn iter(&self) -> std::slice::Iter<'_, Rc<GraphNode>> {
        self.all.iter()
    }
}

type Nodes = Rc<Laid>;
type Wires = Rc<Vec<Wire>>;

/// What the gestures and drawings of a graph read and tell.
#[derive(Clone, Copy)]
struct Board {
    look: GraphLook,
    nodes: Latest<Nodes>,
    wires: Latest<Wires>,
    chosen: Latest<HashSet<Key>>,
    actions: Latest<Rc<dyn GraphActions>>,
    held: State<Option<Held>>,
}

impl PartialEq for Board {
    fn eq(&self, other: &Self) -> bool {
        self.held == other.held && self.look == other.look
    }
}

impl Board {
    /// Where `node` is now, on the canvas, with what it is dragged by.
    fn at(self, node: &GraphNode) -> PxPosition {
        self.held.with(|held| match held {
            Some(Held::Moved { nodes, by, .. }) if nodes.contains(&node.key) => node.at + *by,
            _ => node.at,
        })
    }

    /// Where the wires of `socket` end on the view; none where its row is gone.
    fn place_of(self, socket: &Socket, nodes: &Nodes) -> Option<(PxPosition, SocketKind)> {
        let node = nodes.get(&socket.node)?;
        let (index, kind) = (node.rows.iter().enumerate())
            .filter(|(_, row)| *row.key() == socket.row)
            .find_map(|(index, row)| Some((index, row.socket_kind()?)))?;
        let at = self.look.on_screen(node.socket_at(index, self.at(node)));
        Some((at, kind.clone()))
    }

    fn curve_of(self, wire: &Wire, nodes: &Nodes) -> Option<(WireCurve, SocketKind)> {
        let (from, kind) = self.place_of(&wire.from, nodes)?;
        let (to, _) = self.place_of(&wire.to, nodes)?;
        let scale = self.look.scale();
        let plug = PxPosition::from_f32_xy(kind.plug_length().0 as f32 * scale, 0.0);
        Some((WireCurve::new(from + plug, to - plug, scale), kind))
    }

    fn curve(self, wire: &Wire) -> Option<WireCurve> {
        Some(self.curve_of(wire, &self.nodes.get())?.0)
    }

    fn node_at(self, point: PxPosition) -> Option<Rc<GraphNode>> {
        let on = self.look.on_canvas(point);
        let (nodes, chosen) = (self.nodes.get(), self.chosen.get());
        let under = || (nodes.iter()).filter(|node| self.look.box_of(node).contains(on));
        (under().rfind(|node| chosen.contains(&node.key)))
            .or_else(|| under().next_back())
            .cloned()
    }

    fn socket_at(self, point: PxPosition) -> Option<(Socket, NodeRow)> {
        let reach = 12.0 * density() * self.look.zoom().max(FAR);
        let nodes = self.nodes.get();
        (nodes.iter())
            .flat_map(|node| node.rows.iter().enumerate().map(move |row| (node, row)))
            .filter(|(_, (_, row))| row.socket_kind().is_some())
            .map(|(node, (index, row))| {
                let at = self.look.on_screen(node.socket_at(index, node.at));
                (node, row, length(at - point))
            })
            .filter(|(_, _, far)| *far <= reach)
            .min_by(|one, other| one.2.total_cmp(&other.2))
            .map(|(node, row, _)| {
                let socket = Socket::new(node.key.clone(), row.key().clone());
                (socket, row.clone())
            })
    }

    fn refusal(self, fixed: &Socket, output: bool, other: &Socket) -> Option<String> {
        let actions = self.actions.get();
        if output {
            actions.refuses(fixed, other)
        } else {
            actions.refuses(other, fixed)
        }
    }

    fn wire_at(self, point: PxPosition) -> Option<Wire> {
        let near = |wire: &&Wire| {
            (self.curve(wire)).is_some_and(|curve| curve.near(point, 6.0 * density()))
        };
        self.wires.get().iter().rfind(near).cloned()
    }
}

/// # node_graph
///
/// The canvas every graph is drawn and wired on: its nodes and the wires between them, over a dotted ground.
///
/// Pulling from a socket makes a wire; pulling a wired input takes its wire off. Dragging a node moves all that are
/// chosen; dropped on a wire it goes in between; with Alt it is taken out. Dragging the ground chooses what is in the
/// box, and with Shift cuts the wires it crosses. The wheel zooms at the pointer; the middle or right button pans; a
/// right press alone, or a finger that rests, opens the menu. Ctrl holds a dragged node to the dots.
///
/// ## Parameters
///
/// - `nodes` — its boxes.
/// - `wires` — what lies between them.
/// - `chosen` — the nodes that are chosen.
/// - `actions` — what becomes of them.
/// - `modifier` — layout around it.
/// - `look` — where the canvas is looked at, its own unless given one.
/// - `menu` — what a right press offers, given where it was on the canvas and the node or wire there.
/// - `socket_menu` — what one on a socket offers.
#[compost]
pub fn node_graph(
    nodes: Vec<GraphNode>,
    wires: Vec<Wire>,
    chosen: HashSet<Key>,
    actions: Rc<dyn GraphActions>,
    modifier: Option<Modifier>,
    look: Option<GraphLook>,
    menu: Option<CallbackWith<(PxPosition, Option<Key>, Option<Wire>), Vec<MenuEntry>>>,
    socket_menu: Option<CallbackWith<Socket, Vec<MenuEntry>>>,
) {
    let own = GraphLook::remember();
    let look = look.unwrap_or(own);
    let nodes: Nodes = Rc::new(Laid::new(nodes));
    let wires: Wires = Rc::new(wires);
    let board = Board {
        look,
        nodes: latest(nodes.clone()),
        wires: latest(wires.clone()),
        chosen: latest(chosen.clone()),
        actions: latest(actions),
        held: remember(|| None),
    };
    let colors = Ditto::colors();
    let escapes = Escapes::current();
    let asked = remember(|| None::<(PxPosition, Vec<MenuEntry>)>);
    let paper = Paper {
        board,
        nodes: nodes.clone(),
        wires: wires.clone(),
        chosen: chosen.clone(),
        colors,
    };
    let over = paper.clone();
    let stands = modifier
        .unwrap_or_default()
        .fill_max_size()
        .clip_to_bounds()
        .on_layout_size_changed(move |size: PxSize| look.viewed(size))
        .pointer_input(look, move |mut scope| {
            let escapes = escapes.clone();
            async move {
                let last = Cell::new(None);
                scope
                    .await_each_gesture(|scope| {
                        let ask = move |at: PxPosition| {
                            let socket = board.socket_at(at).map(|(socket, _)| socket);
                            let mut entries = (socket.zip(socket_menu))
                                .map_or_else(Vec::new, |(socket, menu)| menu.call(socket));
                            if entries.is_empty() {
                                let node = board.node_at(at).map(|node| node.key.clone());
                                let wire = board.wire_at(at).filter(|_| node.is_none());
                                let on = (look.on_canvas(at), node, wire);
                                entries = menu.map_or_else(Vec::new, |menu| menu.call(on));
                            }
                            if !entries.is_empty() {
                                asked.set(Some((at.round(), entries)));
                            }
                        };
                        board.hear(scope, escapes.clone(), &last, ask)
                    })
                    .await;
            }
        });
    let stands = graph_ground(stands, look)
        .draw_behind(move |scope: DrawScope| paper.behind(&scope))
        .draw_over(move |scope: DrawScope| over.over(&scope));
    boxed().modifier(stands).children(move || {
        cards(board, nodes.clone(), wires.clone(), chosen.clone());
        refused_wire(board);
        if let Some((point, entries)) = asked.get() {
            menu_popup(
                AtPoint(point),
                move || asked.set(None),
                move || entries.clone(),
                move || asked.set(None),
            )
            .least(Dp(200.0))
            .most(usize::MAX);
        }
    });
}

/// Why the wire being pulled may not go where it is, beside the pointer.
#[compost]
fn refused_wire(board: Board) {
    let Some(Held::Pulled {
        at, why: Some(why), ..
    }) = board.held.get()
    else {
        return;
    };
    let beside = |at: f32| Dp::from_pixels_f32(at.round() + Dp(16.0).to_pixels_f32().round());
    boxed()
        .modifier(Modifier::new().offset(beside(at.x), beside(at.y)))
        .children(move || {
            let why = why.clone();
            let stands = Modifier::new()
                .floating(Floating::Tooltip)
                .outside_line(rounded(Dp(8.0)), Dp(1.0), Ditto::colors().error)
                .padding_symmetric(Dp(8.0), Dp(4.0));
            boxed().modifier(stands).children(move || {
                let why = why.clone();
                floating_content(move || {
                    text(why.clone()).style(Ditto::types().small);
                });
            });
        });
}

/// The nodes, laid out at 100% and moved and scaled as one as they are drawn, so that looking about lays out nothing.
#[compost]
fn cards(board: Board, nodes: Nodes, wires: Wires, chosen: HashSet<Key>) {
    let look = board.look;
    let far = look.zoom() < FAR;
    let off = (board.held).with(|held| held.as_ref().and_then(Held::off).cloned());
    let stands = Modifier::new()
        .fill_max_size()
        .graphics_layer(move || GraphicsLayer {
            scale: look.zoom(),
            translation: look.pan(),
            origin: [0.0, 0.0],
        });
    let places = Places {
        board,
        nodes: nodes.clone(),
    };
    layout(places).modifier(stands).child(move || {
        let given: HashSet<&Socket> = wires.iter().map(|wire| &wire.from).collect();
        let mut taken: HashMap<&Socket, Vec<&Wire>> = HashMap::new();
        for wire in wires.iter() {
            taken.entry(&wire.to).or_default().push(wire);
        }
        for node in nodes.iter() {
            let socket = |row: &NodeRow| Socket::new(node.key.clone(), row.key().clone());
            let wired: HashMap<Key, String> = (node.rows.iter())
                .filter_map(|row| {
                    let socket = socket(row);
                    if row.is_output() {
                        return (given.contains(&socket)).then(|| (socket.row, String::new()));
                    }
                    let mut into = taken.get(&socket)?.iter();
                    let wire = into.find(|wire| Some(**wire) != off.as_ref())?;
                    let from = nodes.get(&wire.from.node);
                    let from = from.map_or_else(String::new, |from| from.name.clone());
                    Some((socket.row, from))
                })
                .collect();
            let (own, wires) = (node.key.clone(), wires.clone());
            let on_unplug = move |row: NodeRow| {
                let socket = Socket::new(own.clone(), row.key().clone());
                let cut = wires.iter().filter(|wire| wire.to == socket);
                board.actions.get().on_cut(cut.cloned().collect());
            };
            let own = node.key.clone();
            let state = move |row: NodeRow| {
                let Some(Held::Pulled { fixed, output, .. }) = board.held.get() else {
                    return SocketState::Rest;
                };
                let socket = Socket::new(own.clone(), row.key().clone());
                if socket == fixed {
                    SocketState::Rest
                } else if row.is_output() != output
                    && board.refusal(&fixed, output, &socket).is_none()
                {
                    SocketState::Fits
                } else {
                    SocketState::Dim
                }
            };
            let (own, lit) = (node.key.clone(), chosen.contains(&node.key));
            let sized = Modifier::new()
                .z_index(if lit { 1.0 } else { 0.0 })
                .on_layout_size_changed(move |size: PxSize| look.sized(&own, size));
            key(node.key.clone(), || {
                node_card(node.clone())
                    .modifier(sized)
                    .chosen(lit)
                    .wired(wired)
                    .on_unplug(on_unplug)
                    .state(state)
                    .far(far);
            });
        }
    });
}

/// Puts each node where it is on the canvas.
#[derive(Clone, PartialEq)]
struct Places {
    board: Board,
    nodes: Nodes,
}

impl Places {
    fn at(&self, index: usize) -> PxPosition {
        (self.board.at(&self.nodes.all[index]) * density()).round()
    }
}

impl LayoutPolicy for Places {
    fn measure(&self, scope: &mut MeasureScope<'_>) -> Result<LayoutResult, MeasurementError> {
        let room = scope.parent_constraint();
        let most = |most: Option<Px>, least| most.unwrap_or(least);
        let mut result = LayoutResult::new(ComputedData {
            width: most(room.width().max, room.width().min),
            height: most(room.height().max, room.height().min),
        });
        let children = scope.children();
        for child in &children {
            child.measure(scope, &Constraint::NONE)?;
        }
        scope.placement(|| {
            for (index, child) in children.iter().enumerate() {
                result.place_child(*child, self.at(index));
            }
        });
        Ok(result)
    }

    fn place(&self, scope: &PlacementScope<'_>, _: &PlacementResult) -> Option<PlacementResult> {
        let mut result = LayoutResult::new(scope.size());
        for (index, child) in scope.children().into_iter().enumerate() {
            result.place_child(child, self.at(index));
        }
        Some(result.into_placement_result())
    }
}

/// What a graph's wires are drawn with.
#[derive(Clone)]
struct Paper {
    board: Board,
    nodes: Nodes,
    wires: Wires,
    chosen: HashSet<Key>,
    colors: DittoColors,
}

impl Paper {
    fn behind(&self, scope: &DrawScope) {
        let (held, colors) = (self.board.held.get(), &self.colors);
        let off = held.as_ref().and_then(Held::off);
        let into = held.as_ref().and_then(Held::into);
        for wire in self.wires.iter().filter(|wire| Some(*wire) != off) {
            let Some((curve, kind)) = self.board.curve_of(wire, &self.nodes) else {
                continue;
            };
            let doomed =
                matches!(&held, Some(Held::Cutting(from, to)) if curve.crosses(*from, *to));
            let lands = into == Some(wire);
            let lit = self.chosen.is_empty()
                || self.chosen.contains(&wire.from.node)
                || self.chosen.contains(&wire.to.node)
                || lands;
            let color = if doomed {
                colors.error
            } else if lands {
                colors.primary
            } else {
                kind.color
            };
            let scale = self.board.look.scale();
            draw_wire(scope, &curve, color, scale, lit || doomed, false);
        }
    }

    fn over(&self, scope: &DrawScope) {
        self.plugs(scope);
        let colors = &self.colors;
        match self.board.held.get() {
            Some(Held::Pulled {
                fixed,
                output,
                at,
                over,
                why,
                ..
            }) => {
                let end = over.filter(|_| why.is_none());
                let end = end.and_then(|over| self.board.place_of(&over, &self.nodes));
                let end = end.map_or(at, |(at, _)| at);
                self.loose(scope, &fixed, output, end, why.is_some());
            }
            Some(Held::Boxed(from, to)) => {
                let over = rect_of(from, to);
                let (at, size) = ([over.x, over.y], [over.width, over.height]);
                draw_box(scope, at, size, colors.primary);
            }
            Some(Held::Cutting(from, to)) => {
                let px = |dp: f64| Dp(dp).to_pixels_f32();
                let line = CanvasPaint::stroke(colors.error, px(2.0)).rounded();
                let line = line.dashed(px(6.0), px(5.0));
                scope.draw_line([from.x, from.y], [to.x, to.y], line);
            }
            _ => {}
        }
    }

    fn plugs(&self, scope: &DrawScope) {
        let held = self.board.held.get();
        let off = held.as_ref().and_then(Held::off);
        for wire in self.wires.iter().filter(|wire| Some(*wire) != off) {
            for end in [&wire.from, &wire.to] {
                if let Some((at, kind)) = self.board.place_of(end, &self.nodes)
                    && kind.plug_length() > Dp::ZERO
                {
                    kind.plug(scope, at, *end == wire.from, self.board.look.scale());
                }
            }
        }
    }

    /// The wire being pulled: dashed and red over a socket it may not go in.
    fn loose(&self, scope: &DrawScope, fixed: &Socket, output: bool, end: PxPosition, no: bool) {
        let scale = self.board.look.scale();
        let Some((fixed, kind)) = self.board.place_of(fixed, &self.nodes) else {
            return;
        };
        let curve = if output {
            WireCurve::new(fixed, end, scale)
        } else {
            WireCurve::new(end, fixed, scale)
        };
        let color = if no { self.colors.error } else { kind.color };
        draw_wire(scope, &curve, color, scale, true, no);
        if kind.plug_length() > Dp::ZERO {
            kind.plug(scope, fixed, output, scale);
        }
    }
}

/// A press that is followed.
struct Down {
    scope: PointerInputScope,
    id: PointerId,
    at: PxPosition,
}

impl Down {
    /// The next event of its pointer. None once it is taken away.
    async fn next(&mut self) -> Option<PointerEvent> {
        loop {
            let event = (self.scope)
                .await_pointer_event(PointerEventPass::Initial)
                .await;
            if event.is_cancelled() {
                return None;
            }
            if event.changes.iter().any(|one| one.pointer_id == self.id) {
                return Some(event);
            }
        }
    }
}

/// A press that another may follow.
#[derive(Clone, Copy)]
struct Press {
    since: Instant,
    at: PxPosition,
}

impl Press {
    /// Whether it is the second of two, where the `first` was.
    fn follows(&self, first: &Self, mouse: bool) -> bool {
        let reach = if mouse { Dp(4.0) } else { TOUCH_SLOP * 2.0 };
        self.since - first.since < DOUBLE_TAP && length(self.at - first.at) < reach.to_pixels_f32()
    }
}

/// What a finger does where it came down.
enum Finger {
    Rested,
    Left,
    /// It goes elsewhere, or is joined by another.
    Stirred,
}

impl Down {
    /// What the finger does, told to `touches`. One that rests is followed until it leaves. None once it is taken away.
    async fn rests(&mut self, touches: &mut Touches) -> Option<Finger> {
        let ends = Instant::now() + LONG_PRESS;
        while let Some(mut event) = (self
            .scope
            .await_pointer_event_until(PointerEventPass::Main, ends))
        .await
        {
            if event.is_cancelled() {
                return None;
            }
            let ours = event.changes.iter().any(|one| one.pointer_id == self.id);
            let consumed = event.is_consumed();
            touches.follow(&event);
            let slop = TOUCH_SLOP.to_pixels_f32();
            let far = touches.positions().any(|at| length(at - self.at) > slop);
            if !ours || consumed || far {
                return Some(Finger::Stirred);
            }
            event.consume();
            if touches.is_empty() {
                return Some(Finger::Left);
            }
        }
        while !touches.is_empty() {
            let mut event = (self.scope)
                .await_pointer_event(PointerEventPass::Initial)
                .await;
            if event.is_cancelled() {
                break;
            }
            touches.follow(&event);
            event.consume();
        }
        Some(Finger::Rested)
    }
}

/// Lets go of what is held, however it ends.
struct Letting {
    board: Board,
    escapes: Escapes,
    back: Handler,
}

impl Drop for Letting {
    fn drop(&mut self) {
        self.escapes.remove(&self.back);
        if self.board.held.is_alive() {
            self.board.held.set_if_changed(None);
        }
    }
}

impl Board {
    async fn hear(
        self,
        mut scope: PointerInputScope,
        escapes: Escapes,
        last: &Cell<Option<Press>>,
        ask: impl Fn(PxPosition),
    ) {
        // A socket goes before what lies on the node, and everything on the node before the canvas.
        let mut early = scope.await_pointer_event(PointerEventPass::Initial).await;
        if early.is_cancelled() {
            return;
        }
        let at = early.cursor_position.unwrap_or(PxPosition::ZERO);
        let presses = |event: &PointerEvent| event.is_press() && event.is_pointer_inside();
        if presses(&early)
            && early.is_pressed(PressKeyEventType::Left)
            && let Some((socket, row)) = self.socket_at(at)
        {
            early.consume();
            let id = early.changes[0].pointer_id;
            return self
                .pull(Down { scope, id, at }, escapes, socket, &row)
                .await;
        }
        let mut event = scope.await_pointer_event(PointerEventPass::Main).await;
        if event.is_cancelled() || event.is_consumed() || !event.is_pointer_inside() {
            return;
        }
        let turned = event.changes.iter().find_map(|one| match &one.content {
            CursorEventContent::Scroll(scroll) => Some(scroll.steps().1),
            _ => None,
        });
        if let Some(up) = turned {
            self.look.zoom_at(at, 1.1_f32.powf(up));
            event.consume();
        }
        if !presses(&event) {
            return;
        }
        event.consume();
        let id = event.changes[0].pointer_id;
        let (keys, mouse) = (event.key_modifiers, id == MOUSE_POINTER_ID);
        let more = keys.control_key() || keys.super_key();
        let node = self.node_at(at);
        let right = event.is_pressed(PressKeyEventType::Right);
        let press = Press {
            since: event.changes[0].timestamp,
            at,
        };
        let mut down = Down { scope, id, at };
        if mouse && (right || event.is_pressed(PressKeyEventType::Middle)) {
            if !self.look.pan_with(&mut down).await && right {
                ask(at);
            }
        } else if !mouse {
            let before = last.take().filter(|last| press.follows(last, false));
            let mut touches = Touches::default();
            touches.follow(&event);
            match down.rests(&mut touches).await {
                Some(Finger::Rested) => ask(at),
                Some(Finger::Left) if before.is_some() => self.twice(at, false),
                Some(Finger::Left) => {
                    last.set(Some(press));
                    let node = node.map(|node| node.key.clone());
                    self.actions.get().on_choose(node.into_iter().collect());
                }
                Some(Finger::Stirred) => {
                    if let Some(node) = node {
                        self.carry(down, escapes, &node, false, false).await;
                    } else {
                        self.look.pinch(down, touches).await;
                    }
                }
                None => {}
            }
        } else if last.get().is_some_and(|last| press.follows(&last, true)) {
            // The second press of two, where the first was: neither moves nor chooses.
            last.set(None);
            if !self.follow(down, escapes, |_, _| {}, || {}).await {
                self.twice(at, keys.shift_key());
            }
        } else if let Some(node) = node {
            let more = more || keys.shift_key();
            let went = self.carry(down, escapes, &node, more, keys.alt_key()).await;
            last.set((!went).then_some(press));
        } else {
            let went = self.sweep(down, escapes, keys.shift_key(), more).await;
            last.set((!went).then_some(press));
        }
    }

    fn twice(self, at: PxPosition, bend: bool) {
        let actions = self.actions.get();
        match self.node_at(at) {
            Some(node) => actions.on_open(node.key.clone()),
            None => actions.on_add(self.look.on_canvas(at), self.wire_at(at), bend),
        }
    }

    /// Follows `down` until it is let go, once it has gone 4: `each` hears where it is. `end` hears that it was let go
    /// rather than taken back by Escape. What comes back is whether it was more than a press: it went somewhere, or what
    /// is around took it.
    async fn follow(
        self,
        mut down: Down,
        escapes: Escapes,
        each: impl Fn(PxPosition, &PointerEvent),
        end: impl Fn(),
    ) -> bool {
        let mut far = false;
        let over = Rc::new(Cell::new(false));
        let back = Handler::new({
            let over = over.clone();
            move |()| {
                over.set(true);
                self.held.set(None);
            }
        });
        let _letting = Letting {
            board: self,
            escapes: escapes.clone(),
            back: back.clone(),
        };
        while let Some(mut event) = down.next().await {
            if event.is_consumed() {
                return true;
            }
            event.consume();
            let at = event.cursor_position.unwrap_or(down.at);
            if !far && length(at - down.at) > Dp(4.0).to_pixels_f32() {
                far = true;
                escapes.add(back.clone());
            }
            if far && !over.get() {
                each(at, &event);
            }
            if !holds(&event) {
                if far && !over.get() {
                    end();
                }
                break;
            }
        }
        far
    }

    async fn pull(self, down: Down, escapes: Escapes, socket: Socket, row: &NodeRow) {
        let off = if row.is_output() {
            None
        } else {
            let wires = self.wires.get();
            wires.iter().find(|wire| wire.to == socket).cloned()
        };
        let fixed = off.as_ref().map_or(socket, |off| off.from.clone());
        let output = off.is_some() || row.is_output();
        let each = |at: PxPosition, _: &PointerEvent| {
            let over = (self.socket_at(at))
                .filter(|(under, other)| *under != fixed && other.is_output() != output)
                .map(|(under, _)| under);
            let why = (over.as_ref()).and_then(|over| self.refusal(&fixed, output, over));
            self.held.set_if_changed(Some(Held::Pulled {
                fixed: fixed.clone(),
                output,
                off: off.clone(),
                at,
                over,
                why,
            }));
        };
        let end = || {
            let Some(Held::Pulled { at, over, why, .. }) = self.held.get() else {
                return;
            };
            let actions = self.actions.get();
            match over {
                Some(over) if why.is_none() => {
                    let wire = if output {
                        Wire::new(fixed.clone(), over)
                    } else {
                        Wire::new(over, fixed.clone())
                    };
                    if Some(&wire) != off.as_ref() {
                        actions.on_wire(wire, off.clone());
                    }
                }
                Some(_) => {}
                None if self.node_at(at).is_some() => {}
                None => match &off {
                    Some(off) => actions.on_cut(vec![off.clone()]),
                    None => actions.on_search(self.look.on_canvas(at), fixed.clone()),
                },
            }
        };
        self.follow(down, escapes, each, end).await;
    }

    async fn carry(
        self,
        down: Down,
        escapes: Escapes,
        node: &GraphNode,
        more: bool,
        out: bool,
    ) -> bool {
        let before = self.chosen.get();
        let took = !before.contains(&node.key);
        let alone = HashSet::from([node.key.clone()]);
        let nodes = if out || took && !more {
            alone.clone()
        } else {
            with(&before, &node.key)
        };
        if took {
            self.actions.get().on_choose(nodes.clone());
        }
        let wired = |wire: &Wire| wire.from.node == node.key || wire.to.node == node.key;
        let goes_in = nodes.len() == 1 && !out && !self.wires.get().iter().any(wired);
        let press = down.at;
        let each = |at: PxPosition, event: &PointerEvent| {
            let look = self.look;
            let free = (at - press) * (1.0 / look.scale());
            // Held to the dots, by the corner of the node the pointer has.
            let by = if event.key_modifiers.control_key() {
                let to = node.at + free;
                let dot = |at: f32| (at / DOTS + 0.5).floor() * DOTS;
                PxPosition::from_f32_xy(dot(to.x), dot(to.y)) - node.at
            } else {
                free
            };
            let own = look.box_of(node);
            let at = PxPosition::from_f32_xy(own.x, own.y) + by;
            let (corner, scale) = (look.on_screen(at), look.scale());
            let over = FloatRect {
                x: corner.x,
                y: corner.y,
                width: own.width * scale,
                height: own.height * scale,
            };
            let lands = |wire: &&Wire| {
                (self.curve(wire)).is_some_and(|curve| curve.touches(over))
                    && self.actions.get().fits(&node.key, wire)
            };
            let wires = self.wires.get();
            self.held.set_if_changed(Some(Held::Moved {
                nodes: nodes.clone(),
                by,
                out,
                into: goes_in
                    .then(|| wires.iter().rfind(lands).cloned())
                    .flatten(),
            }));
        };
        let end = || {
            let Some(Held::Moved {
                nodes,
                by,
                out,
                into,
            }) = self.held.get()
            else {
                return;
            };
            let actions = self.actions.get();
            if out {
                actions.on_take_out(node.key.clone(), by);
            } else if let Some(into) = into {
                actions.on_insert(node.key.clone(), into, by);
            } else if by != PxPosition::ZERO {
                actions.on_move(nodes, by);
            }
        };
        let went = self.follow(down, escapes, each, end).await;
        // Pressed and let go: with a key it joins or leaves what is chosen, without one it alone is.
        if !went && !took {
            self.actions.get().on_choose(if more {
                (before.iter())
                    .filter(|key| **key != node.key)
                    .cloned()
                    .collect()
            } else {
                alone
            });
        }
        went
    }

    /// Over the ground: a box that chooses, or a line that `cuts`.
    async fn sweep(self, down: Down, escapes: Escapes, cuts: bool, more: bool) -> bool {
        let from = down.at;
        let each = |at: PxPosition, _: &PointerEvent| {
            self.held.set_if_changed(Some(if cuts {
                Held::Cutting(from, at)
            } else {
                Held::Boxed(from, at)
            }));
        };
        let end = || match self.held.get() {
            Some(Held::Cutting(from, to)) => {
                let crossed = |wire: &&Wire| {
                    self.curve(wire)
                        .is_some_and(|curve| curve.crosses(from, to))
                };
                let cut: Vec<Wire> = self.wires.get().iter().filter(crossed).cloned().collect();
                if !cut.is_empty() {
                    self.actions.get().on_cut(cut);
                }
            }
            Some(Held::Boxed(from, to)) => {
                let over = rect_of(self.look.on_canvas(from), self.look.on_canvas(to));
                let nodes = self.nodes.get();
                let within = (nodes.iter())
                    .filter(|node| overlap(self.look.box_of(node), over))
                    .map(|node| node.key.clone());
                let mut now = if more {
                    self.chosen.get()
                } else {
                    HashSet::new()
                };
                now.extend(within);
                self.actions.get().on_choose(now);
            }
            _ => {}
        };
        let went = self.follow(down, escapes, each, end).await;
        if !went && !cuts && !more && !self.chosen.get().is_empty() {
            self.actions.get().on_choose(HashSet::new());
        }
        went
    }
}

impl GraphLook {
    async fn pan_with(self, down: &mut Down) -> bool {
        let mut far = false;
        let mut last = down.at;
        while let Some(mut event) = down.next().await {
            event.consume();
            let at = event.cursor_position.unwrap_or(last);
            if length(at - down.at) > Dp(3.0).to_pixels_f32() {
                far = true;
            }
            if far {
                self.set_pan(self.pan() + at - last);
                last = at;
            }
            if !holds(&event) {
                break;
            }
        }
        far
    }

    /// One finger pans, two also zoom.
    async fn pinch(self, mut down: Down, mut touches: Touches) {
        let mut far = false;
        loop {
            let mut event = (down.scope)
                .await_pointer_event(PointerEventPass::Initial)
                .await;
            if event.is_cancelled() {
                return;
            }
            let moved = touches.follow(&event);
            let slop = TOUCH_SLOP.to_pixels_f32();
            far |= touches.positions().any(|at| length(at - down.at) > slop);
            if far {
                self.set_pan(self.pan() + moved.pan);
                if moved.zoom != 1.0 {
                    self.zoom_at(moved.centroid, moved.zoom);
                }
            }
            event.consume();
            if touches.is_empty() {
                return;
            }
        }
    }
}

/// Under this nearness a node shows only its name.
const FAR: f32 = 0.6;
