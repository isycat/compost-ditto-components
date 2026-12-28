//! What a graph is made of.

use std::{cell::RefCell, collections::HashMap, rc::Rc};

use compost_components::canvas::{CanvasPaint, CanvasPath, DrawScope};
use compost_ui::{FloatRect, PxPosition};

use crate::{
    Key, colors::node_grounds, floating_content, handles::length, kit::*, theme::SEMI_BOLD,
};

/// The shape of a socket.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SocketShape {
    /// Round.
    #[default]
    Disc,
    /// A square on its corner.
    Diamond,
    /// A square.
    Square,
}

/// How the sockets of a [`SocketKind`] and the ends of its wires are drawn, for a program with ones of its own, as the
/// sound editor's jacks.
pub trait SocketLook {
    /// How far out of its socket a wire starts, where a plug stands in it.
    fn plug_length(&self) -> Dp {
        Dp::ZERO
    }

    /// The socket at `at`, `radius` big: full with a wire in it, an outline on `ground` without.
    #[allow(clippy::too_many_arguments)]
    fn socket(
        &self,
        kind: &SocketKind,
        scope: &DrawScope,
        at: PxPosition,
        radius: f32,
        wired: bool,
        ground: Color,
        color: Color,
    ) {
        kind.shape.draw(scope, at, radius, wired, ground, color);
    }

    /// The end of a wire in the socket at `at`; it leaves to the right of an `output`, to the left of an input.
    fn plug(&self, _scope: &DrawScope, _at: PxPosition, _output: bool, _scale: f32) {}
}

struct Plain;

impl SocketLook for Plain {}

impl SocketShape {
    fn draw(
        self,
        scope: &DrawScope,
        at: PxPosition,
        radius: f32,
        wired: bool,
        ground: Color,
        color: Color,
    ) {
        let width = Dp(1.6).to_pixels_f32();
        let inner = radius - width / 2.0;
        let mut path = CanvasPath::new();
        match self {
            Self::Disc => {
                path.add_circle([at.x, at.y], inner);
            }
            Self::Square => {
                let half = inner * 0.9;
                path.add_rect([at.x - half, at.y - half], [half * 2.0; 2]);
            }
            Self::Diamond => {
                let r = radius * 1.04;
                path.move_to([at.x, at.y - r])
                    .line_to([at.x + r, at.y])
                    .line_to([at.x, at.y + r])
                    .line_to([at.x - r, at.y])
                    .close();
            }
        }
        scope.draw_path(&path, if wired { color } else { ground });
        scope.draw_path(&path, CanvasPaint::stroke(color, width).rounded());
    }
}

/// What flows along a wire: its colour says the kind, its shape the family. Each graph keeps the kinds its program has.
#[derive(Clone)]
pub struct SocketKind {
    /// What it is called.
    pub name: String,
    /// The colour of its sockets and wires.
    pub color: Color,
    /// The shape of its sockets.
    pub shape: SocketShape,
    look: Rc<dyn SocketLook>,
}

impl SocketKind {
    /// A kind with round sockets.
    pub fn new(name: impl Into<String>, color: Color) -> Self {
        Self {
            name: name.into(),
            color,
            shape: SocketShape::Disc,
            look: Rc::new(Plain),
        }
    }

    /// Gives its sockets another shape.
    pub fn shaped(self, shape: SocketShape) -> Self {
        Self { shape, ..self }
    }

    /// Draws its sockets and plugs as `look` does.
    pub fn drawn(self, look: impl SocketLook + 'static) -> Self {
        Self {
            look: Rc::new(look),
            ..self
        }
    }

    pub(crate) fn plug_length(&self) -> Dp {
        self.look.plug_length()
    }

    pub(crate) fn socket(
        &self,
        scope: &DrawScope,
        at: PxPosition,
        radius: f32,
        wired: bool,
        ground: Color,
        color: Color,
    ) {
        (self.look).socket(self, scope, at, radius, wired, ground, color);
    }

    pub(crate) fn plug(&self, scope: &DrawScope, at: PxPosition, output: bool, scale: f32) {
        self.look.plug(scope, at, output, scale);
    }
}

impl PartialEq for SocketKind {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name && self.color == other.color && self.shape == other.shape
    }
}

/// What a node does, said by the ground of its title.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NodeWork {
    /// Makes something new.
    Makes,
    /// Reads what is there.
    Reads,
    /// Reckons.
    Maths,
    /// Shapes what it is given.
    Shapes,
    /// Changes what it is given.
    Changes,
    /// Joins several into one.
    Joins,
    /// What comes of it all.
    Result,
}

impl NodeWork {
    pub(crate) fn color(self) -> Color {
        node_grounds()[self as usize]
    }
}

/// A row of a node.
#[derive(Clone, PartialEq)]
pub enum NodeRow {
    /// Something let in.
    Input {
        /// What tells it from the others.
        key: Key,
        /// What it is called.
        name: String,
        /// What flows into it.
        kind: SocketKind,
        /// Shows its value while nothing is wired to it.
        field: Option<Handler>,
    },
    /// Something given out.
    Output {
        /// What tells it from the others.
        key: Key,
        /// What it is called.
        name: String,
        /// What flows out of it.
        kind: SocketKind,
    },
    /// Something set on the node that no wire can give.
    Setting {
        /// What tells it from the others.
        key: Key,
        /// What it is called.
        name: String,
        /// Sets it.
        field: Handler,
    },
}

impl NodeRow {
    /// Something let in.
    pub fn input(key: impl Into<Key>, name: impl Into<String>, kind: &SocketKind) -> Self {
        Self::Input {
            key: key.into(),
            name: name.into(),
            kind: kind.clone(),
            field: None,
        }
    }

    /// Something let in that shows its value in `field` while nothing is wired to it.
    pub fn input_with(
        key: impl Into<Key>,
        name: impl Into<String>,
        kind: &SocketKind,
        field: impl Fn() + 'static,
    ) -> Self {
        Self::Input {
            key: key.into(),
            name: name.into(),
            kind: kind.clone(),
            field: Some(Handler::new(move |()| field())),
        }
    }

    /// Something given out.
    pub fn output(key: impl Into<Key>, name: impl Into<String>, kind: &SocketKind) -> Self {
        Self::Output {
            key: key.into(),
            name: name.into(),
            kind: kind.clone(),
        }
    }

    /// Something set on the node that no wire can give.
    pub fn setting(
        key: impl Into<Key>,
        name: impl Into<String>,
        field: impl Fn() + 'static,
    ) -> Self {
        Self::Setting {
            key: key.into(),
            name: name.into(),
            field: Handler::new(move |()| field()),
        }
    }

    /// What tells it from the node's others.
    pub fn key(&self) -> &Key {
        match self {
            Self::Input { key, .. } | Self::Output { key, .. } | Self::Setting { key, .. } => key,
        }
    }

    /// What it is called.
    pub fn name(&self) -> &str {
        match self {
            Self::Input { name, .. } | Self::Output { name, .. } | Self::Setting { name, .. } => {
                name
            }
        }
    }

    pub(crate) fn socket_kind(&self) -> Option<&SocketKind> {
        match self {
            Self::Input { kind, .. } | Self::Output { kind, .. } => Some(kind),
            Self::Setting { .. } => None,
        }
    }

    pub(crate) fn is_output(&self) -> bool {
        matches!(self, Self::Output { .. })
    }
}

/// A box of a graph.
#[derive(Clone, PartialEq)]
pub struct GraphNode {
    /// What tells it from the others.
    pub key: Key,
    /// What it is called.
    pub name: String,
    /// Where its corner is on the canvas, in dp at 100%.
    pub at: PxPosition,
    /// What it does.
    pub work: NodeWork,
    /// Its rows.
    pub rows: Vec<NodeRow>,
    /// Stands before its name.
    pub icon: Option<Symbol>,
    /// What it is, where its name is one it was given.
    pub kind: String,
    /// 160 to 240.
    pub width: Dp,
    /// What is wrong with it, shown on it.
    pub trouble: String,
    /// Passed over: it is there, and does nothing.
    pub off: bool,
    /// Buttons at the end of its title, small ones: one that passes it over, one that opens its menu.
    pub actions: Option<Handler>,
    /// The room of its rows' names beside a field, for one whose names are long. What is cut is in a tooltip whole.
    pub names: Dp,
    /// What it makes, under its rows.
    pub picture: Option<Handler>,
}

impl GraphNode {
    /// A box 208 wide.
    pub fn new(
        key: impl Into<Key>,
        name: impl Into<String>,
        at: [f32; 2],
        work: NodeWork,
        rows: Vec<NodeRow>,
    ) -> Self {
        Self {
            key: key.into(),
            name: name.into(),
            at: PxPosition::from_f32_xy(at[0], at[1]),
            work,
            rows,
            icon: None,
            kind: String::new(),
            width: Dp(208.0),
            trouble: String::new(),
            off: false,
            actions: None,
            names: Dp(72.0),
            picture: None,
        }
    }

    /// Puts an icon before its name.
    pub fn icon(self, icon: Symbol) -> Self {
        Self {
            icon: Some(icon),
            ..self
        }
    }

    /// Says what it is, where its name is one it was given.
    pub fn kind(self, kind: impl Into<String>) -> Self {
        Self {
            kind: kind.into(),
            ..self
        }
    }

    /// Makes it 160 to 240 wide.
    pub fn width(self, width: Dp) -> Self {
        Self { width, ..self }
    }

    /// Says what is wrong with it.
    pub fn trouble(self, trouble: impl Into<String>) -> Self {
        Self {
            trouble: trouble.into(),
            ..self
        }
    }

    /// Passes it over.
    pub fn off(self, off: bool) -> Self {
        Self { off, ..self }
    }

    /// Puts small buttons at the end of its title.
    pub fn actions(self, actions: impl Fn() + 'static) -> Self {
        Self {
            actions: Some(Handler::new(move |()| actions())),
            ..self
        }
    }

    /// Gives its rows' names this much room beside a field.
    pub fn names(self, names: Dp) -> Self {
        Self { names, ..self }
    }

    /// Shows what it makes under its rows.
    pub fn picture(self, picture: impl Fn() + 'static) -> Self {
        Self {
            picture: Some(Handler::new(move |()| picture())),
            ..self
        }
    }

    /// Where the socket of the row `row` is on the canvas, for a program that draws the wires itself; none where it has
    /// none.
    pub fn socket_of(&self, row: &Key) -> Option<PxPosition> {
        let stands = |one: &NodeRow| one.key() == row && one.socket_kind().is_some();
        let index = self.rows.iter().position(stands)?;
        Some(self.socket_at(index, self.at))
    }

    /// Where the socket of the row `index` is on its edge, its corner being `at`.
    pub(crate) fn socket_at(&self, index: usize, at: PxPosition) -> PxPosition {
        let across = if self.rows[index].is_output() {
            self.width.0 as f32
        } else {
            0.0
        };
        let down = NODE_HEAD + PAD + NODE_ROW * (index as f32 + 0.5);
        at + PxPosition::from_f32_xy(across, down)
    }
}

/// A row of a node: where a wire ends.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Socket {
    /// The node.
    pub node: Key,
    /// Its row.
    pub row: Key,
}

impl Socket {
    /// This row of this node.
    pub fn new(node: impl Into<Key>, row: impl Into<Key>) -> Self {
        Self {
            node: node.into(),
            row: row.into(),
        }
    }
}

/// From an output to an input.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Wire {
    /// The output.
    pub from: Socket,
    /// The input.
    pub to: Socket,
}

impl Wire {
    /// From this output to this input.
    pub fn new(from: Socket, to: Socket) -> Self {
        Self { from, to }
    }
}

/// How the view of a graph last was, which nothing is drawn again for.
#[derive(Default)]
struct Seen {
    sizes: HashMap<Key, [f32; 2]>,
    view: [f32; 2],
}

/// Where a graph's canvas is looked at.
#[derive(Clone, Copy, PartialEq)]
pub struct GraphLook {
    pan: State<PxPosition>,
    zoom: State<f32>,
    seen: State<Rc<RefCell<Seen>>>,
}

impl GraphLook {
    /// Keeps a look for as long as what calls this stands, at first at 100% with the canvas's 0,0 at 40,40.
    pub fn remember() -> Self {
        Self::remember_at(PxPosition::from_f32_xy(40.0, 40.0), 1.0)
    }

    /// Keeps one whose canvas has its own 0,0 at `pan` pixels of the view at first, and is as near as `zoom`, which is
    /// 1 at 100%.
    pub fn remember_at(pan: PxPosition, zoom: f32) -> Self {
        Self {
            pan: remember(|| pan),
            zoom: remember(|| zoom),
            seen: remember(Rc::default),
        }
    }

    /// Where the canvas's own 0,0 is, in pixels of the view.
    pub fn pan(self) -> PxPosition {
        self.pan.get()
    }

    /// Puts the canvas's own 0,0 elsewhere.
    pub fn set_pan(self, pan: PxPosition) {
        self.pan.set_if_changed(pan);
    }

    /// How near the canvas is, 1 at 100%.
    pub fn zoom(self) -> f32 {
        self.zoom.get()
    }

    /// Brings the canvas as near as this.
    pub fn set_zoom(self, zoom: f32) {
        self.zoom.set_if_changed(zoom);
    }

    pub(crate) fn scale(self) -> f32 {
        self.zoom() * density()
    }

    /// The place of the canvas under a place of the view.
    pub fn on_canvas(self, screen: PxPosition) -> PxPosition {
        (screen - self.pan()) * (1.0 / self.scale())
    }

    /// The place of the view a place of the canvas is at.
    pub fn on_screen(self, canvas: PxPosition) -> PxPosition {
        canvas * self.scale() + self.pan()
    }

    /// Nearer or farther by `factor`, what is under `screen` staying there.
    pub fn zoom_at(self, screen: PxPosition, factor: f32) {
        let under = self.on_canvas(screen);
        self.set_zoom((self.zoom() * factor).clamp(LEAST, MOST));
        self.set_pan(screen - under * self.scale());
    }

    /// Shows the whole of `nodes`, no nearer than 100%.
    pub fn fit(self, nodes: &[GraphNode]) {
        let [wide, tall] = self.seen.get().borrow().view;
        let boxes = nodes.iter().map(|node| self.box_of(node));
        let Some(around) = boxes.reduce(|one, other| {
            let (x, y) = (one.x.min(other.x), one.y.min(other.y));
            FloatRect {
                x,
                y,
                width: (one.x + one.width).max(other.x + other.width) - x,
                height: (one.y + one.height).max(other.y + other.height) - y,
            }
        }) else {
            return;
        };
        if wide <= 0.0 {
            return;
        }
        let across = (wide / density() - 96.0) / around.width;
        let down = (tall / density() - 96.0) / around.height;
        self.set_zoom(1.0_f32.min(across).min(down).clamp(LEAST, MOST));
        let center = [
            around.x + around.width / 2.0,
            around.y + around.height / 2.0,
        ];
        let center = PxPosition::from_f32_xy(center[0], center[1]) * self.scale();
        self.set_pan(PxPosition::from_f32_xy(wide / 2.0, tall / 2.0) - center);
    }

    pub(crate) fn box_of(self, node: &GraphNode) -> FloatRect {
        let known = self.seen.get().borrow().sizes.get(&node.key).copied();
        let tall = NODE_HEAD + 2.0 * PAD + NODE_ROW * node.rows.len() as f32;
        let [width, height] = known.unwrap_or([node.width.0 as f32, tall]);
        FloatRect {
            x: node.at.x,
            y: node.at.y,
            width,
            height,
        }
    }

    pub(crate) fn sized(self, node: &Key, size: PxSize) {
        let size = [size.width, size.height].map(|side| side.to_f32() / density());
        let seen = self.seen.get();
        seen.borrow_mut().sizes.insert(node.clone(), size);
    }

    pub(crate) fn viewed(self, size: PxSize) {
        self.seen.get().borrow_mut().view = [size.width.to_f32(), size.height.to_f32()];
    }
}

/// How many pixels a dp is.
pub(crate) fn density() -> f32 {
    Dp(1.0).to_pixels_f32()
}

const LEAST: f32 = 0.15;
const MOST: f32 = 2.5;

pub(crate) const NODE_HEAD: f32 = 32.0;
pub(crate) const NODE_ROW: f32 = 28.0;
pub(crate) const PAD: f32 = 4.0;

/// The curve of a wire on the view, level as it leaves and as it arrives.
pub struct WireCurve {
    from: PxPosition,
    to: PxPosition,
    bend: f32,
    points: Vec<PxPosition>,
}

impl WireCurve {
    /// From one place of the view to another, `scale` pixels to a dp.
    pub fn new(from: PxPosition, to: PxPosition, scale: f32) -> Self {
        let bend = (40.0 * scale).max((to.x - from.x).abs() / 2.0);
        let out = PxPosition::from_f32_xy(bend, 0.0);
        let at = |t: f32| {
            let u = 1.0 - t;
            from * (u * u * u)
                + (from + out) * (3.0 * u * u * t)
                + (to - out) * (3.0 * u * t * t)
                + to * (t * t * t)
        };
        Self {
            from,
            to,
            bend,
            points: (0..25).map(|step| at(step as f32 / 24.0)).collect(),
        }
    }

    fn path(&self) -> CanvasPath {
        let (from, to) = (self.from, self.to);
        let mut path = CanvasPath::new();
        path.move_to([from.x, from.y]).cubic_to(
            [from.x + self.bend, from.y],
            [to.x - self.bend, to.y],
            [to.x, to.y],
        );
        path
    }

    /// Whether a cut from `a` to `b` goes through it.
    pub fn crosses(&self, a: PxPosition, b: PxPosition) -> bool {
        self.steps()
            .any(|(c, d)| side(a, b, c) != side(a, b, d) && side(c, d, a) != side(c, d, b))
    }

    /// Whether some of it is in `over`.
    pub fn touches(&self, over: FloatRect) -> bool {
        self.points.iter().any(|at| over.contains(*at))
    }

    /// Whether `point` is within `reach` of it.
    pub fn near(&self, point: PxPosition, reach: f32) -> bool {
        self.steps().any(|(a, b)| {
            let (along, to) = (b - a, point - a);
            let squared = (along.x * along.x + along.y * along.y).max(1e-6);
            let share = ((to.x * along.x + to.y * along.y) / squared).clamp(0.0, 1.0);
            length(to - along * share) <= reach
        })
    }

    fn steps(&self) -> impl Iterator<Item = (PxPosition, PxPosition)> + '_ {
        self.points.windows(2).map(|two| (two[0], two[1]))
    }
}

fn side(a: PxPosition, b: PxPosition, p: PxPosition) -> bool {
    (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x) > 0.0
}

/// Draws a wire, `scale` pixels to a dp: thinner and paler where it is not `lit`, and dashed where it is `refused`, as it
/// may not go there.
pub fn draw_wire(
    scope: &DrawScope,
    curve: &WireCurve,
    color: Color,
    scale: f32,
    lit: bool,
    refused: bool,
) {
    let color = if lit { color } else { color.with_alpha(0.5) };
    let width = (if lit { 2.5 } else { 2.0 } * scale).max(1.5);
    let line = CanvasPaint::stroke(color, width).rounded();
    let line = if refused {
        line.dashed(6.0 * scale, 5.0 * scale)
    } else {
        line
    };
    scope.draw_path(&curve.path(), line);
}

/// The dotted ground of a graph behind `under`, going with its `look`.
pub fn graph_ground(under: Modifier, look: GraphLook) -> Modifier {
    let color = Ditto::colors().outline_variant;
    under.draw_behind(move |scope: DrawScope| dots(&scope, look, color))
}

fn dots(scope: &DrawScope, look: GraphLook, color: Color) {
    let mut step = DOTS * look.scale();
    while step < Dp(12.0).to_pixels_f32() {
        step *= 2.0;
    }
    let (pan, radius) = (look.pan(), Dp(1.0).to_pixels_f32());
    let (left, top) = (pan.x.rem_euclid(step), pan.y.rem_euclid(step));
    for x in -1..=(scope.width / step) as i32 + 1 {
        for y in -1..=(scope.height / step) as i32 + 1 {
            let at = [left + x as f32 * step, top + y as f32 * step];
            scope.draw_circle(at, radius, color);
        }
    }
}

/// Between the dots of the ground, in dp of the canvas.
pub(crate) const DOTS: f32 = 20.0;

/// # socket_key
///
/// What each colour and shape of a graph means: at the canvas's foot, at the left.
///
/// ## Parameters
///
/// - `kinds` — what flows in it.
/// - `modifier` — layout around it.
#[compost]
pub fn socket_key(kinds: Vec<SocketKind>, modifier: Option<Modifier>) {
    let ground = Ditto::colors().surface;
    row()
        .modifier(
            modifier
                .unwrap_or_default()
                .floating_in(Floating::Bar, rounded(Dp(10.0)))
                .height(Dp(28.0))
                .padding_symmetric(Dp(12.0), Dp::ZERO),
        )
        .item_spacing(Dp(14.0))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            let kinds = kinds.clone();
            floating_content(move || {
                for kind in &kinds {
                    let kind = kind.clone();
                    row()
                        .item_spacing(Dp(6.0))
                        .cross_axis_alignment(CrossAxisAlignment::Center)
                        .children(move || {
                            let plugged = kind.plug_length() > Dp::ZERO;
                            let sized = if plugged {
                                Modifier::new().size(Dp(38.0), Dp(14.0))
                            } else {
                                Modifier::new().size(Dp(12.0), Dp(12.0))
                            };
                            let drawn = kind.clone();
                            spacer().modifier(sized.draw_behind(move |scope: DrawScope| {
                                let middle = [scope.width / 2.0, scope.height / 2.0];
                                let [mut x, y] = middle;
                                if plugged {
                                    x = scope.width - Dp(7.0).to_pixels_f32();
                                }
                                let at = PxPosition::from_f32_xy(x, y);
                                let radius = Dp(if plugged { 5.5 } else { 5.0 }).to_pixels_f32();
                                drawn.socket(&scope, at, radius, true, ground, drawn.color);
                                if plugged {
                                    drawn.plug(&scope, at, false, 1.1 * density());
                                }
                            }));
                            text(kind.name.clone()).style(Ditto::types().small);
                        });
                }
            });
        });
}

/// # node_box
///
/// A titled box round nodes that belong together, under them. The program gives it its place and size.
///
/// ## Parameters
///
/// - `name` — its title.
/// - `color` — its colour.
/// - `modifier` — its place and size.
#[compost]
pub fn node_box(#[prop(into)] name: String, color: Color, modifier: Option<Modifier>) {
    let shape = rounded(Dp(12.0));
    boxed()
        .modifier(
            modifier
                .unwrap_or_default()
                .clip_shape(shape)
                .background(color.with_alpha(0.08))
                .inside_line(Dp(1.0), color.with_alpha(0.33), shape),
        )
        .children(move || {
            let name = name.clone();
            boxed()
                .modifier(
                    Modifier::new()
                        .fill_max_width()
                        .height(Dp(32.0))
                        .background(color.with_alpha(0.2))
                        .padding_symmetric(Dp(12.0), Dp::ZERO),
                )
                .alignment(Alignment::CenterStart)
                .children(move || {
                    text(name.clone())
                        .style(TextStyle {
                            font_weight: SEMI_BOLD,
                            ..Ditto::types().small
                        })
                        .color(Ditto::colors().on_surface);
                });
        });
}
