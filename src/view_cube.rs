//! Which way a view looks.

use std::{f32::consts::PI, rc::Rc};

use compost_components::{
    animation::Animatable,
    canvas::{CanvasPaint, DrawScope, MeasuredText, TextMeasurer, canvas},
};
use compost_ui::{
    MOUSE_POINTER_ID, PointerEventPass, PressKeyEventType, PxPosition, Task,
    pointer_input::PointerInputScope, spawn_local,
};

use crate::{
    MenuEntry, Turn, Vec3, context_menu,
    handles::{length, point},
    kit::*,
};

/// Which way is up in a program's models, and which way their front looks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Upright {
    /// The way up.
    pub up: Vec3,
    /// The way their front looks.
    pub front: Vec3,
}

impl Upright {
    /// Z up, and the front looking along -Y.
    pub const Z_UP: Self = Self {
        up: Vec3::Z,
        front: Vec3::new(0.0, -1.0, 0.0),
    };
    /// Y up, and the front looking along Z.
    pub const Y_UP: Self = Self {
        up: Vec3::Y,
        front: Vec3::Z,
    };

    fn right(self) -> Vec3 {
        self.up.cross(self.front)
    }
}

/// # view_cube
///
/// Which way a view looks, as a cube turned with the model, and the way to turn it.
///
/// Pressing a face, an edge or a corner looks from there, and once more from behind. It stands at the view's bottom
/// right, over the eye that opens the view menu.
///
/// ## Parameters
///
/// - `turn` — how the view is turned, read as it is drawn, so that turning the view builds nothing.
/// - `on_turn` — gets each turn on the way to what was pressed, the short way round over 320 ms.
/// - `on_drag` — gets how far the cube was dragged, in pixels.
/// - `modifier` — layout around it.
/// - `menu` — what a right press opens: Home, Set as home, Orthographic, Look at the chosen face.
/// - `upright` — which way is up in the model, Z unless said otherwise.
/// - `spins` — two arrows at its top right, while the pointer is over it, turn the view a quarter about what is up: one
///   way or the other.
#[compost]
pub fn view_cube(
    turn: CallbackWith<(), Turn>,
    on_turn: CallbackWith<Turn>,
    on_drag: CallbackWith<PxPosition>,
    modifier: Option<Modifier>,
    menu: Option<CallbackWith<(), Vec<MenuEntry>>>,
    upright: Option<Upright>,
    spins: Option<bool>,
) {
    let upright = upright.unwrap_or(Upright::Z_UP);
    let spins = spins.unwrap_or(false);
    let colors = Ditto::colors();
    let words = Ditto::words();
    let measurer = remember(TextMeasurer::default);
    let style = Ditto::types().caption;
    let faces = faces_of(upright, words.cube_faces());
    let names: Vec<Rc<MeasuredText>> = measurer.with(|measurer| {
        (faces.iter())
            .map(|face| measurer.measure_style(&face.name, style))
            .collect()
    });
    let held = Held {
        turn,
        on_turn,
        on_drag,
        upright,
        spins,
        slow: Ditto::motion().slow(),
        turned: remember_animatable(0.0),
        lit: remember(|| None),
        spin: remember(|| None),
        over: remember(|| false),
        turning: remember(|| None),
    };
    let faces = Rc::new(faces);
    let own = faces.clone();
    let input = Modifier::new()
        .size(Dp(84.0), Dp(84.0))
        .semantics(SemanticsArgs {
            label: Some(words.view_cube()),
            ..SemanticsArgs::default()
        })
        .pointer_input((upright, spins), move |mut scope| {
            let faces = own.clone();
            async move {
                scope
                    .await_each_gesture(|scope| held.follow(scope, faces.clone()))
                    .await;
            }
        });
    let entries = move || menu.map_or_else(Vec::new, |menu| menu.call(()));
    context_menu(entries, move || {
        let (faces, names) = (faces.clone(), names.clone());
        canvas(move |scope: DrawScope| {
            let cube = Cube::new(turn.call(()), [scope.width, scope.height]);
            let look = FaceLook {
                lit: held.lit.get(),
                ground: colors.surface_highest,
                top: colors.surface_bright,
                edge: colors.outline,
                light: colors.primary,
                ink: colors.on_surface_variant,
                upright,
            };
            for (face, name) in faces.iter().zip(&names) {
                cube.draw(&scope, face, name, look);
            }
            // Over the cube, fainter where the cube is in front, so that every axis shows from any side.
            for (axis, color) in Vec3::XYZ.into_iter().zip(crate::colors::handle_axes()) {
                for step in 0..AXIS_STEPS {
                    let on = |step: i32| {
                        CORNER + axis * (AXIS * f64::from(step) / f64::from(AXIS_STEPS))
                    };
                    let (from, to) = (on(step), on(step + 1));
                    let alpha = if cube.hides((from + to) * 0.5) {
                        BEHIND
                    } else {
                        1.0
                    };
                    let line =
                        CanvasPaint::stroke(color.with_alpha(alpha), Dp(2.0).to_pixels_f32());
                    scope.draw_line(point(cube.at(from)), point(cube.at(to)), line);
                }
            }
            if spins && held.over.get() {
                for spin in Spin::BOTH {
                    let color = if Some(spin) == held.spin.get() {
                        colors.primary
                    } else {
                        colors.on_surface_variant.with_alpha(SPIN_REST)
                    };
                    spin.draw(&scope, color);
                }
            }
        })
        .modifier(input.clone());
    })
    .modifier(modifier.unwrap_or_default());
}

/// What pressing and dragging the cube reads and tells.
#[derive(Clone, Copy)]
struct Held {
    turn: CallbackWith<(), Turn>,
    on_turn: CallbackWith<Turn>,
    on_drag: CallbackWith<PxPosition>,
    upright: Upright,
    spins: bool,
    slow: u64,
    turned: Animatable<f32>,
    lit: State<Option<Vec3>>,
    spin: State<Option<Spin>>,
    over: State<bool>,
    turning: State<Option<Task>>,
}

impl Held {
    fn go(self, to: Turn) {
        self.turning.set(None);
        self.turned.snap_to(0.0);
        let from = self.turn.call(());
        let turning = spawn_local(async move {
            let step = |share: f32| self.on_turn.call(from.towards(to, f64::from(share)));
            (self.turned)
                .animate_to_with(1.0, AnimationSpec::tween(self.slow), step)
                .await;
        });
        self.turning.set(Some(turning));
    }

    fn point(self, faces: &[Face], size: [f32; 2], at: Option<PxPosition>) {
        let spin = at.filter(|_| self.spins).and_then(|at| spin_at(at, size));
        self.spin.set_if_changed(spin);
        let on = at.filter(|_| spin.is_none());
        let lit = on.and_then(|at| Cube::new(self.turn.call(()), size).view_at(faces, at));
        self.lit.set_if_changed(lit);
    }

    async fn follow(self, mut scope: PointerInputScope, faces: Rc<Vec<Face>>) {
        let mut event = scope.await_pointer_event(PointerEventPass::Main).await;
        if event.is_cancelled() {
            return;
        }
        let size = [event.size.width.to_f32(), event.size.height.to_f32()];
        let over = event.is_pointer_inside() && !event.is_exit();
        self.over.set_if_changed(over);
        let place = event.cursor_position.filter(|_| over);
        if !event.is_press() {
            self.point(&faces, size, place);
            return;
        }
        let Some(press) = place.filter(|_| event.is_pressed(PressKeyEventType::Left)) else {
            return;
        };
        let pointer = event.changes[0].pointer_id;
        event.consume();
        self.point(&faces, size, Some(press));
        self.turning.set(None);
        let mut carried = false;
        let mut last = press;
        loop {
            let mut moved = scope.await_pointer_event(PointerEventPass::Main).await;
            if moved.is_cancelled() {
                return;
            }
            if moved.changes.iter().all(|one| one.pointer_id != pointer) {
                continue;
            }
            moved.consume();
            let Some(at) = moved.cursor_position else {
                return;
            };
            if !carried && length(at - press) > DEAD_ZONE.to_pixels_f32() {
                carried = true;
                self.lit.set(None);
                self.spin.set(None);
            }
            if carried && at != last {
                self.on_drag.call(at - last);
            }
            if carried {
                last = at;
            }
            if moved.is_pressed(PressKeyEventType::Left) {
                continue;
            }
            let now = self.turn.call(());
            if let Some(quarter) = self.spin.get() {
                self.go(quarter.from(now, self.upright.up));
            } else if let Some(view) = self.lit.get() {
                self.go(looking_from(now, view, self.upright));
            }
            if pointer != MOUSE_POINTER_ID {
                self.over.set(false);
                self.point(&faces, size, None);
            }
            return;
        }
    }
}

/// The turn that looks from `view`, a way out from the cube's middle; or from behind, where `now` looks from there
/// already.
pub(crate) fn looking_from(now: Turn, view: Vec3, upright: Upright) -> Turn {
    let from = if (-now.facing).dot(view.unit()) >= 1.0 - 1e-6 {
        -view
    } else {
        view
    };
    let ahead = if from.dot(upright.up) > 0.0 {
        -upright.front
    } else {
        upright.front
    };
    Turn::looking_up(-from, upright.up, ahead)
}

/// A face of the cube: which way it looks `out`, and which ways its name reads.
struct Face {
    name: String,
    out: Vec3,
    right: Vec3,
    up: Vec3,
}

fn faces_of(upright: Upright, names: Vec<String>) -> Vec<Face> {
    let (up, front, right) = (upright.up, upright.front, upright.right());
    let ways = [
        (front, right, up),
        (-front, -right, up),
        (right, -front, up),
        (-right, front, up),
        (up, right, -front),
        (-up, right, front),
    ];
    (names.into_iter().zip(ways))
        .map(|(name, (out, right, up))| Face {
            name,
            out,
            right,
            up,
        })
        .collect()
}

/// The inks of a face, and what of it is lit.
#[derive(Clone, Copy)]
struct FaceLook {
    lit: Option<Vec3>,
    ground: Color,
    top: Color,
    edge: Color,
    light: Color,
    ink: Color,
    upright: Upright,
}

/// The cube, from -1 to 1 each way, as `turn` shows it.
struct Cube {
    turn: Turn,
    middle: PxPosition,
    scale: f32,
    eye: Vec3,
}

impl Cube {
    fn new(turn: Turn, size: [f32; 2]) -> Self {
        Self {
            turn,
            middle: PxPosition::from_f32_xy(size[0] / 2.0, size[1] / 2.0),
            scale: size[0].min(size[1]) / 2.0 / 3_f32.sqrt() * FILL,
            eye: -turn.facing,
        }
    }

    fn at(&self, place: Vec3) -> PxPosition {
        PxPosition::from_f32_xy(
            self.middle.x + place.dot(self.turn.right) as f32 * self.scale,
            self.middle.y - place.dot(self.turn.up) as f32 * self.scale,
        )
    }

    /// Where a face's own `u` across and `v` down, each from nought to one, is.
    fn on(&self, face: &Face, u: f32, v: f32) -> PxPosition {
        self.at(face.out
            + face.right * (2.0 * f64::from(u) - 1.0)
            + face.up * (1.0 - 2.0 * f64::from(v)))
    }

    fn quad(&self, face: &Face, across: [f32; 2], down: [f32; 2]) -> [[f32; 2]; 4] {
        [
            self.on(face, across[0], down[0]),
            self.on(face, across[1], down[0]),
            self.on(face, across[1], down[1]),
            self.on(face, across[0], down[1]),
        ]
        .map(point)
    }

    /// The way out that the cell in a face's `column` and `row` stands for: a face, an edge or a corner.
    fn view_of(face: &Face, column: usize, row: usize) -> Vec3 {
        face.out + face.right * (column as f64 - 1.0) + face.up * (1.0 - row as f64)
    }

    fn view_at(&self, faces: &[Face], at: PxPosition) -> Option<Vec3> {
        let seen = faces.iter().filter(|face| face.out.dot(self.eye) > FLAT);
        seen.into_iter().find_map(|face| {
            let origin = self.on(face, 0.0, 0.0);
            let across = self.on(face, 1.0, 0.0) - origin;
            let down = self.on(face, 0.0, 1.0) - origin;
            let from = at - origin;
            let area = across.x * down.y - across.y * down.x;
            if f64::from(area.abs()) < FLAT {
                return None;
            }
            let u = (from.x * down.y - from.y * down.x) / area;
            let v = (across.x * from.y - across.y * from.x) / area;
            let band = |at: f32| {
                BANDS
                    .iter()
                    .position(|band| (band[0]..=band[1]).contains(&at))
            };
            Some(Self::view_of(face, band(u)?, band(v)?))
        })
    }

    fn draw(&self, scope: &DrawScope, face: &Face, name: &MeasuredText, look: FaceLook) {
        let towards = face.out.dot(self.eye);
        if towards <= FLAT {
            return;
        }
        let outline = self.quad(face, [0.0, 1.0], [0.0, 1.0]);
        let ground = if face.out == look.upright.up {
            look.top
        } else {
            look.ground
        };
        scope.draw_polygon(&outline, ground);
        if let Some(lit) = look.lit {
            for column in 0..3 {
                for row in 0..3 {
                    if (Self::view_of(face, column, row) - lit).length() < 1e-6 {
                        let cell = self.quad(face, BANDS[column], BANDS[row]);
                        scope.draw_polygon(&cell, look.light.with_alpha(LIGHT));
                    }
                }
            }
        }
        let edge = CanvasPaint::stroke(look.edge, Dp(1.0).to_pixels_f32());
        scope.draw_polygon(&outline, edge);
        // Printed on the face: turned and squeezed as it is, and fading as it turns away.
        let origin = self.on(face, 0.0, 0.0);
        let across = self.on(face, 1.0, 0.0) - origin;
        let down = self.on(face, 0.0, 1.0) - origin;
        let [width, height] = name.metrics().size.map(|side| side as f32);
        let per = (width / NAME_WIDTH).max(height / NAME_HEIGHT);
        let corner = self.on(face, 0.5 - width / per / 2.0, 0.5 - height / per / 2.0);
        let alpha = (towards * LEGIBLE).clamp(0.0, 1.0) as f32;
        scope
            .mapped(
                point(across * (1.0 / per)),
                point(down * (1.0 / per)),
                point(corner),
            )
            .draw_text(name, [0.0, 0.0], look.ink.with_alpha(alpha));
    }

    /// Whether the cube is between `place` and the eye.
    fn hides(&self, place: Vec3) -> bool {
        let (mut near, mut far) = (0_f64, f64::INFINITY);
        for axis in Vec3::XYZ {
            let (at, way) = (place.dot(axis), self.eye.dot(axis));
            if way.abs() < 1e-9 {
                if at.abs() >= INSIDE {
                    return false;
                }
            } else {
                let (a, b) = ((-INSIDE - at) / way, (INSIDE - at) / way);
                near = near.max(a.min(b));
                far = far.min(a.max(b));
            }
        }
        near < far
    }
}

/// An arrow round the cube.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Spin {
    Anticlockwise,
    Clockwise,
}

impl Spin {
    const BOTH: [Self; 2] = [Self::Anticlockwise, Self::Clockwise];

    /// Between which two angles it stands, in degrees anticlockwise from the right, its head at the second.
    const fn angles(self) -> [f32; 2] {
        match self {
            Self::Anticlockwise => [52.0, 80.0],
            Self::Clockwise => [38.0, 10.0],
        }
    }

    /// `now` a quarter further round `up`, the way the arrow points: the model goes the other way on the screen.
    pub(crate) fn from(self, now: Turn, up: Vec3) -> Turn {
        let way = if self == Self::Anticlockwise {
            1.0
        } else {
            -1.0
        };
        let way = if now.facing.dot(up) > 0.0 { -way } else { way };
        let quarter = |it: Vec3| up * up.dot(it) + up.cross(it) * way;
        Turn::new(quarter(now.facing), quarter(now.right))
    }

    fn draw(self, scope: &DrawScope, color: Color) {
        let [start, to] = self.angles();
        let centre = PxPosition::from_f32_xy(scope.width / 2.0, scope.height / 2.0);
        let radius = scope.width.min(scope.height) / 2.0 * SPIN_RADIUS;
        let on = |share: f32| {
            let angle = (start + (to - start) * share) * PI / 180.0;
            centre + PxPosition::from_f32_xy(angle.cos(), -angle.sin()) * radius
        };
        let line = CanvasPaint::stroke(color, Dp(2.0).to_pixels_f32()).rounded();
        for step in 0..SPIN_STEPS {
            let share = |step: i32| step as f32 / SPIN_STEPS as f32;
            scope.draw_line(point(on(share(step))), point(on(share(step + 1))), line);
        }
        let way = on(1.0) - on(0.95);
        let way = way * (1.0 / length(way));
        let head = Dp(7.0).to_pixels_f32();
        let base = on(1.0) - way * (head / 2.0);
        let aside = PxPosition::from_f32_xy(-way.y, way.x) * (head * 0.6);
        let tip = on(1.0) + way * (head / 2.0);
        scope.draw_polygon(&[tip, base + aside, base - aside].map(point), color);
    }
}

fn spin_at(at: PxPosition, size: [f32; 2]) -> Option<Spin> {
    let from = at - PxPosition::from_f32_xy(size[0] / 2.0, size[1] / 2.0);
    let out = length(from) / (size[0].min(size[1]) / 2.0);
    if (out - SPIN_RADIUS).abs() > SPIN_REACH {
        return None;
    }
    let angle = (-from.y).atan2(from.x) * 180.0 / PI;
    Spin::BOTH.into_iter().find(|spin| {
        let [start, to] = spin.angles();
        (start.min(to) - SPIN_SLACK..=start.max(to) + SPIN_SLACK).contains(&angle)
    })
}

const BANDS: [[f32; 2]; 3] = [[0.0, 0.22], [0.22, 0.78], [0.78, 1.0]];
/// How much of its square the cube takes, turned as it may be.
const FILL: f32 = 0.7;
const FLAT: f64 = 1e-6;
const INSIDE: f64 = 1.0 - 1e-6;
const LIGHT: f32 = 0.55;
const NAME_WIDTH: f32 = 0.62;
const NAME_HEIGHT: f32 = 0.3;
const LEGIBLE: f64 = 1.6;
/// The axes run along the cube's own edges, from the corner nearest nought.
const CORNER: Vec3 = Vec3::new(-1.0, -1.0, -1.0);
const AXIS: f64 = 2.0;
const AXIS_STEPS: i32 = 20;
const BEHIND: f32 = 0.3;
const SPIN_RADIUS: f32 = 0.78;
const SPIN_REACH: f32 = 0.1;
const SPIN_SLACK: f32 = 4.0;
const SPIN_STEPS: i32 = 12;
const SPIN_REST: f32 = 0.55;
const DEAD_ZONE: Dp = Dp(4.0);
