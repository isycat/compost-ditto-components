//! What a thing on a view is taken hold of by.

use std::f64::consts::PI;

use compost_components::canvas::{CanvasPaint, DrawScope};
use compost_ui::PxPosition;

use crate::{Key, Sight, Vec3, colors::handle_axes, kit::*, sight::meets};

/// What a thing on the view is taken hold of by, standing at a point of the model, the same size on the screen at any
/// zoom. Its key tells it from the view's others. Shown and dragged by [`handles`](crate::handles).
///
/// These are dittoCAD's handles, finished: every size here is its HandleView.kt's.
#[derive(Clone, PartialEq)]
pub enum Handle {
    /// Moves a thing.
    Move(MoveHandle),
    /// Turns a thing.
    Rotate(RotateRings),
    /// Scales a thing.
    Scale(ScaleHandle),
    /// Drags a size.
    Face(FaceArrow),
}

impl Handle {
    /// What tells it from the view's others.
    pub fn key(&self) -> &Key {
        match self {
            Self::Move(handle) => &handle.key,
            Self::Rotate(handle) => &handle.key,
            Self::Scale(handle) => &handle.key,
            Self::Face(handle) => &handle.key,
        }
    }

    /// The point of the model it stands at.
    pub fn at(&self) -> Vec3 {
        match self {
            Self::Move(handle) => handle.at,
            Self::Rotate(handle) => handle.at,
            Self::Scale(handle) => handle.at,
            Self::Face(handle) => handle.at,
        }
    }

    /// Its axes, each one long.
    pub(crate) fn axes(&self) -> Vec<Vec3> {
        let units = |axes: [Vec3; 3]| axes.map(Vec3::unit).to_vec();
        match self {
            Self::Move(handle) => units(handle.axes),
            Self::Rotate(handle) => match handle.about {
                Some(about) => vec![about.unit()],
                None => units(handle.axes),
            },
            Self::Scale(handle) => units(handle.axes),
            Self::Face(handle) => vec![handle.out.unit()],
        }
    }

    fn face(&self) -> bool {
        matches!(self, Self::Face(_))
    }
}

/// Moves a thing: an arrow along each of its own `axes`, a square between each two, and a cube where they meet.
#[derive(Clone, PartialEq)]
pub struct MoveHandle {
    /// What tells it from the view's others.
    pub key: Key,
    /// The point of the model it stands at.
    pub at: Vec3,
    /// The thing's own axes: the model's unless said otherwise.
    pub axes: [Vec3; 3],
    /// Which axes have an arrow, all unless said otherwise: a plane moves along its normal alone.
    pub shown: [bool; 3],
    /// Which can be held, those shown unless said otherwise: one that cannot is drawn all the same, as where a formula
    /// gives its place.
    pub drags: [bool; 3],
}

impl MoveHandle {
    /// All three axes of the model.
    pub fn new(key: impl Into<Key>, at: Vec3) -> Self {
        Self {
            key: key.into(),
            at,
            axes: Vec3::XYZ,
            shown: ALL,
            drags: ALL,
        }
    }

    /// Along axes of the thing's own.
    pub fn axes(mut self, axes: [Vec3; 3]) -> Self {
        self.axes = axes;
        self
    }

    /// Only these axes have an arrow, and are held.
    pub fn shown(mut self, shown: [bool; 3]) -> Self {
        self.shown = shown;
        self.drags = shown;
        self
    }

    /// Only these axes are held.
    pub fn drags(mut self, drags: [bool; 3]) -> Self {
        self.drags = drags;
        self
    }
}

/// Turns a thing about its own axes, or about one line that was picked.
#[derive(Clone, PartialEq)]
pub struct RotateRings {
    /// What tells it from the view's others.
    pub key: Key,
    /// The point of the model it stands at.
    pub at: Vec3,
    /// The thing's own axes: the model's unless said otherwise.
    pub axes: [Vec3; 3],
    /// The one line picked.
    pub about: Option<Vec3>,
    /// Whether a ball where they meet turns it as the view faces.
    pub centre: bool,
}

impl RotateRings {
    /// About the axes of the model.
    pub fn new(key: impl Into<Key>, at: Vec3) -> Self {
        Self {
            key: key.into(),
            at,
            axes: Vec3::XYZ,
            about: None,
            centre: false,
        }
    }

    /// About axes of the thing's own.
    pub fn axes(mut self, axes: [Vec3; 3]) -> Self {
        self.axes = axes;
        self
    }

    /// About this line alone.
    pub fn about(mut self, about: Vec3) -> Self {
        self.about = Some(about);
        self
    }

    /// With a ball where they meet, which turns it as the view faces.
    pub fn centre(mut self) -> Self {
        self.centre = true;
        self
    }
}

/// Scales a thing: a ball at the end of each of its own axes, and one where they meet for all three.
#[derive(Clone, PartialEq)]
pub struct ScaleHandle {
    /// What tells it from the view's others.
    pub key: Key,
    /// The point of the model it stands at.
    pub at: Vec3,
    /// The thing's own axes: the model's unless said otherwise.
    pub axes: [Vec3; 3],
}

impl ScaleHandle {
    /// Along the axes of the model.
    pub fn new(key: impl Into<Key>, at: Vec3) -> Self {
        Self {
            key: key.into(),
            at,
            axes: Vec3::XYZ,
        }
    }

    /// Along axes of the thing's own.
    pub fn axes(mut self, axes: [Vec3; 3]) -> Self {
        self.axes = axes;
        self
    }
}

/// The arrow a size is dragged by, standing on the face it moves and pointing out of it.
#[derive(Clone, PartialEq)]
pub struct FaceArrow {
    /// What tells it from the view's others.
    pub key: Key,
    /// The point of the model it stands at.
    pub at: Vec3,
    /// The way out of the face.
    pub out: Vec3,
    /// The face's longest straight edge, which the square at its foot lies along.
    pub lying: Option<Vec3>,
    /// It waits for a press on the model to reach to.
    pub waiting: bool,
    /// A locked parameter gives its size: a lock stands at its head.
    pub locked: bool,
    /// The icon of the constraint it keeps, at its head's other side.
    pub keeps: Option<Symbol>,
}

impl FaceArrow {
    /// Pointing `out` of a face.
    pub fn new(key: impl Into<Key>, at: Vec3, out: Vec3) -> Self {
        Self {
            key: key.into(),
            at,
            out,
            lying: None,
            waiting: false,
            locked: false,
            keeps: None,
        }
    }

    /// The face's longest straight edge.
    pub fn lying(mut self, lying: Vec3) -> Self {
        self.lying = Some(lying);
        self
    }

    /// Whether it waits for a press on the model.
    pub fn waiting(mut self, waiting: bool) -> Self {
        self.waiting = waiting;
        self
    }

    /// Whether a locked parameter gives its size.
    pub fn locked(mut self, locked: bool) -> Self {
        self.locked = locked;
        self
    }

    /// The icon of the constraint it keeps.
    pub fn keeps(mut self, keeps: Symbol) -> Self {
        self.keeps = Some(keeps);
        self
    }
}

macro_rules! handle_from {
    ($($kind:ident $handle:ty),*) => {$(
        impl From<$handle> for Handle {
            fn from(handle: $handle) -> Self {
                Self::$kind(handle)
            }
        }
    )*};
}

handle_from!(Move MoveHandle, Rotate RotateRings, Scale ScaleHandle, Face FaceArrow);

/// The part of a handle that is held or pointed at.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HandlePart {
    /// An arrow, or a scale handle's ball and shaft, by its axis. A [`FaceArrow`] is its own, 0.
    Arrow(usize),
    /// The square between the two axes other than this one.
    Square(usize),
    /// A ring, by its axis.
    Ring(usize),
    /// Where the arrows meet.
    Centre,
}

/// One part of a handle as the view shows it, in pixels.
#[derive(Clone)]
pub(crate) struct Drawn {
    pub handle: Handle,
    pub part: Option<HandlePart>,
    /// How far from the eye: the farthest is drawn first.
    pub depth: f64,
    pub color: Color,
    pub shaft: Option<(PxPosition, PxPosition)>,
    pub head: Option<[PxPosition; 3]>,
    /// Filled see-through: a square, a cube's faces, an arrow's foot.
    pub faces: Vec<Vec<PxPosition>>,
    pub ring: Vec<PxPosition>,
    pub ball: Option<(PxPosition, f32)>,
    pub alpha: f32,
    /// Where a face's own arrow points on the screen.
    pub way: PxPosition,
}

impl Drawn {
    fn new(handle: &Handle, part: Option<HandlePart>, depth: f64, color: Color) -> Self {
        Self {
            handle: handle.clone(),
            part,
            depth,
            color,
            shaft: None,
            head: None,
            faces: Vec::new(),
            ring: Vec::new(),
            ball: None,
            alpha: 1.0,
            way: PxPosition::ZERO,
        }
    }

    pub(crate) fn distance_to(&self, point: PxPosition) -> f32 {
        let shaft = (self.shaft).map_or(f32::MAX, |(from, to)| {
            to_segment(point, from, self.head.map_or(to, |head| head[0]))
        });
        let outlines = self.head.iter().map(<[_; 3]>::as_slice);
        let filled = outlines
            .chain(self.faces.iter().map(Vec::as_slice))
            .map(|outline| {
                if within(point, outline) {
                    0.0
                } else {
                    to_outline(point, outline)
                }
            })
            .fold(f32::MAX, f32::min);
        let ring = if self.ring.is_empty() {
            f32::MAX
        } else {
            to_outline(point, &self.ring)
        };
        let ball = (self.ball).map_or(f32::MAX, |(at, radius)| {
            (length(point - at) - radius).max(0.0)
        });
        shaft.min(filled).min(ring).min(ball)
    }
}

/// The inks a handle is drawn in.
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct HandleInks {
    pub axes: [Color; 3],
    pub centre: Color,
    pub face: Color,
    pub waiting: Color,
}

impl HandleInks {
    /// For finding a part, which is not drawn.
    pub(crate) const NONE: Self = Self {
        axes: [Color::TRANSPARENT; 3],
        centre: Color::TRANSPARENT,
        face: Color::TRANSPARENT,
        waiting: Color::TRANSPARENT,
    };

    pub(crate) fn current() -> Self {
        let colors = Ditto::colors();
        Self {
            axes: handle_axes(),
            centre: colors.on_surface,
            face: colors.primary,
            waiting: colors.tertiary,
        }
    }
}

/// `handle`'s parts as `sight` shows them.
pub(crate) fn drawn(handle: &Handle, sight: &dyn Sight, inks: HandleInks) -> Vec<Drawn> {
    let Some(foot) = sight.at(handle.at()) else {
        return Vec::new();
    };
    let Some(unit) = units_per_pixel(sight, handle.at()) else {
        return Vec::new();
    };
    let axes = handle.axes();
    let place = Placed {
        handle,
        axes: &axes,
        sight,
        foot,
        unit,
    };
    match handle {
        Handle::Move(held) => {
            let both = [0, 1, 2].map(|axis| held.shown[axis] && held.drags[axis]);
            let mut parts = arrows(&place, inks, held.shown, held.drags, false);
            parts.extend(squares(&place, inks, both));
            parts.extend(centre(&place, inks, held.shown == ALL && held.drags == ALL));
            parts
        }
        Handle::Scale(_) => {
            let mut parts = arrows(&place, inks, ALL, ALL, true);
            parts.push(ball(&place, inks));
            parts
        }
        Handle::Rotate(rings) => (axes.iter().enumerate())
            .filter_map(|(index, &axis)| {
                let color = if rings.about.is_none() {
                    inks.axes[index]
                } else {
                    inks.waiting
                };
                ring(&place, index, axis, color)
            })
            .chain(rings.centre.then(|| ball(&place, inks)))
            .collect(),
        Handle::Face(arrow) => {
            let color = if arrow.waiting {
                inks.waiting
            } else {
                inks.face
            };
            vec![face_arrow(&place, arrow, color)]
        }
    }
}

/// A `handle` where `sight` shows it: its `foot` on the screen, and how much of the model a pixel there is.
struct Placed<'a> {
    handle: &'a Handle,
    axes: &'a [Vec3],
    sight: &'a dyn Sight,
    foot: PxPosition,
    unit: f64,
}

impl Placed<'_> {
    /// How far behind the handle's own place the point `by` pixels from it is.
    fn depth(&self, by: Vec3) -> f64 {
        by.dot(self.sight.turn().facing)
    }

    /// Where the point `by` pixels from the handle, seen square on, is.
    fn at(&self, by: Vec3) -> Option<PxPosition> {
        self.sight.at(self.handle.at() + by * self.unit)
    }

    fn all(&self, points: impl IntoIterator<Item = Vec3>) -> Option<Vec<PxPosition>> {
        points.into_iter().map(|by| self.at(by)).collect()
    }
}

/// How much of the model one pixel across the view is at `point`.
pub(crate) fn units_per_pixel(sight: &dyn Sight, point: Vec3) -> Option<f64> {
    let at = sight.at(point)?;
    let aside = sight.at(point + sight.turn().right)?;
    let apart = length(aside - at);
    (apart > 0.0).then(|| 1.0 / f64::from(apart))
}

fn arrows(
    place: &Placed<'_>,
    inks: HandleInks,
    shown: [bool; 3],
    drags: [bool; 3],
    ball: bool,
) -> Vec<Drawn> {
    let arrow = |index: usize| {
        let long = LENGTH.to_pixels_f32();
        let axis = place.axes[index];
        let to = place.at(axis * f64::from(long))?;
        let seen = length(to - place.foot);
        // Seen too nearly end on to draw, or to hold.
        if seen < (long * SHORTEST).max(SHORTEST_PIXELS.to_pixels_f32()) {
            return None;
        }
        let way = (to - place.foot) * (1.0 / seen);
        let from = place.foot + (to - place.foot) * SHAFT_FROM;
        let half = HEAD_HALF_WIDTH.to_pixels_f32();
        let part = drags[index].then_some(HandlePart::Arrow(index));
        let depth = place.depth(axis * (f64::from(long) / 2.0));
        let alpha = if axis.dot(place.sight.turn().facing).abs() > END_ON_FACING {
            END_ON_ALPHA
        } else {
            1.0
        };
        let arrow = Drawn {
            alpha,
            ..Drawn::new(place.handle, part, depth, inks.axes[index])
        };
        Some(if ball {
            let end = to - way * half;
            Drawn {
                shaft: Some((from, end)),
                ball: Some((end, half)),
                ..arrow
            }
        } else {
            let head = seen * (1.0 - HEAD_FROM);
            Drawn {
                shaft: Some((from, to - way * head)),
                head: Some(head_at(to, way, head, half)),
                ..arrow
            }
        })
    };
    (0..3).filter(|&at| shown[at]).filter_map(arrow).collect()
}

fn squares(place: &Placed<'_>, inks: HandleInks, drags: [bool; 3]) -> Vec<Drawn> {
    let square = |normal: usize| {
        let (first, second) = match normal {
            0 => (1, 2),
            1 => (0, 2),
            _ => (0, 1),
        };
        if !drags[first] || !drags[second] {
            return None;
        }
        let long = f64::from(LENGTH.to_pixels_f32());
        let (u, v) = (place.axes[first] * long, place.axes[second] * long);
        // Put away seen edge on, and fading in as it turns to the eye.
        let facing = u.cross(v).unit().dot(place.sight.turn().facing).abs();
        let shown = ((facing - EDGE_ON) / (FADED_IN - EDGE_ON)).clamp(0.0, 1.0) as f32;
        if shown == 0.0 {
            return None;
        }
        let corners = place.all(
            [
                (SQUARE_FROM, SQUARE_FROM),
                (SQUARE_TO, SQUARE_FROM),
                (SQUARE_TO, SQUARE_TO),
                (SQUARE_FROM, SQUARE_TO),
            ]
            .map(|(a, b)| u * a + v * b),
        )?;
        let depth = place.depth((u + v) * 0.25);
        let part = Some(HandlePart::Square(normal));
        Some(Drawn {
            faces: vec![corners],
            alpha: shown,
            ..Drawn::new(place.handle, part, depth, inks.axes[normal])
        })
    };
    (0..3).filter_map(square).collect()
}

/// The cube the arrows meet in, its three faces to the eye; or a dot, where not all three drag.
fn centre(place: &Placed<'_>, inks: HandleInks, cube: bool) -> Option<Drawn> {
    if !cube {
        return Some(Drawn {
            ball: Some((place.foot, PIVOT.to_pixels_f32())),
            ..Drawn::new(place.handle, None, f64::NEG_INFINITY, inks.centre)
        });
    }
    let eye = place.sight.towards(place.handle.at());
    let half = f64::from(CENTRE.to_pixels_f32());
    let faces = (0..3).map(|index| {
        let axis = place.axes[index];
        let side = if axis.dot(eye) >= 0.0 { axis } else { -axis };
        let mut others = (0..3).filter(|&at| at != index).map(|at| place.axes[at]);
        let (u, v) = (others.next()?, others.next()?);
        place.all([u + v, u - v, -u - v, v - u].map(|by| (side + by) * half))
    });
    Some(Drawn {
        faces: faces.collect::<Option<_>>()?,
        ..Drawn::new(place.handle, Some(HandlePart::Centre), 0.0, inks.centre)
    })
}

fn ball<'a>(place: &Placed<'a>, inks: HandleInks) -> Drawn {
    Drawn {
        ball: Some((place.foot, CENTRE.to_pixels_f32())),
        ..Drawn::new(place.handle, Some(HandlePart::Centre), 0.0, inks.centre)
    }
}

/// A circle about `axis`, as the screen shows it. One the eye cannot see the whole of is not drawn.
fn ring(place: &Placed<'_>, index: usize, axis: Vec3, color: Color) -> Option<Drawn> {
    let radius = f64::from(LENGTH.to_pixels_f32()) * f64::from(RING_SHARE);
    let u = axis.cross(axis.least_axis()).unit() * radius;
    let v = axis.cross(u);
    let ring = place.all((0..RING_POINTS).map(|step| {
        let round = 2.0 * PI * f64::from(step) / f64::from(RING_POINTS);
        u * round.cos() + v * round.sin()
    }))?;
    Some(Drawn {
        ring,
        ..Drawn::new(place.handle, Some(HandlePart::Ring(index)), 0.0, color)
    })
}

fn face_arrow(place: &Placed<'_>, handle: &FaceArrow, color: Color) -> Drawn {
    let normal = place.axes[0];
    let long = f64::from(FACE_LENGTH.to_pixels_f32());
    let to = place.at(normal * long).unwrap_or(place.foot);
    let seen = length(to - place.foot);
    let way = if seen == 0.0 {
        PxPosition::from_f32_xy(0.0, -1.0)
    } else {
        (to - place.foot) * (1.0 / seen)
    };
    let head = FACE_HEAD.to_pixels_f32().min(seen * FACE_HEAD_SHARE);
    // On the face, never turned to the screen.
    let lying = handle.lying.map_or(normal.least_axis(), Vec3::unit);
    let along = (lying - normal * lying.dot(normal)).unit();
    let aside = normal.cross(along);
    let half = f64::from(FOOT_SQUARE.to_pixels_f32()) / 2.0;
    let foot = place
        .all([along + aside, along - aside, -along - aside, aside - along].map(|by| by * half));
    let ball = (foot.is_none()).then(|| (place.foot, FOOT_DOT.to_pixels_f32()));
    let depth = place.depth(normal * (long / 2.0));
    Drawn {
        shaft: Some((place.foot, to - way * head)),
        head: Some(head_at(to, way, head, head / 2.0)),
        faces: foot.into_iter().collect(),
        ball,
        way,
        ..Drawn::new(place.handle, Some(HandlePart::Arrow(0)), depth, color)
    }
}

/// Draws one part, white and stronger where it is `lit`, `shown` so much.
pub(crate) fn draw_part(scope: &DrawScope, part: &Drawn, lit: bool, shown: f32) {
    let alpha = part.alpha * shown;
    let color = if lit { Color::WHITE } else { part.color };
    let color = color.with_alpha(color.a * alpha);
    let wider = if lit { LIT_WIDER } else { 1.0 };
    let face = part.handle.face();
    if face {
        rim(scope, part, wider, Color::BLACK.with_alpha(alpha));
    }
    if let Some((from, to)) = part.shaft {
        let shaft = if face { FACE_SHAFT } else { SHAFT };
        let line = CanvasPaint::stroke(color, shaft.to_pixels_f32() * wider);
        scope.draw_line(point(from), point(to), line);
    }
    if let Some(head) = part.head {
        scope.draw_polygon(&head.map(point), color);
    }
    let fill = match (face, lit) {
        (true, true) => FOOT_LIT_FILL,
        (true, false) => FOOT_FILL,
        (false, true) => LIT_FILL,
        (false, false) => FILL,
    };
    let edge = if face {
        FACE_SHAFT.to_pixels_f32() / 2.0
    } else {
        EDGE.to_pixels_f32()
    };
    let edge = CanvasPaint::stroke(color, edge).rounded();
    for (index, corners) in part.faces.iter().enumerate() {
        // Each face of a cube a little stronger than the last, so that it reads as one.
        let filled = (fill * (1.0 + index as f32 * CUBE_SHADING)).min(1.0);
        let corners = points(corners);
        scope.draw_polygon(&corners, color.with_alpha(color.a * filled));
        scope.draw_polygon(&corners, edge);
    }
    if !part.ring.is_empty() {
        let line = CanvasPaint::stroke(color, SHAFT.to_pixels_f32() * wider);
        scope.draw_polygon(&points(&part.ring), line);
    }
    if let Some((at, radius)) = part.ball {
        if part.part == Some(HandlePart::Centre) {
            scope.draw_circle(point(at), radius, color.with_alpha(color.a * fill));
            scope.draw_circle(point(at), radius, edge);
        } else {
            scope.draw_circle(point(at), radius, color);
        }
    }
}

/// The black round a face's arrow, which has it read on any face.
fn rim(scope: &DrawScope, part: &Drawn, wider: f32, color: Color) {
    let grow = RIM.to_pixels_f32() * 2.0;
    if let Some((from, to)) = part.shaft {
        let line = CanvasPaint::stroke(color, FACE_SHAFT.to_pixels_f32() * wider + grow);
        scope.draw_line(point(from), point(to), line);
    }
    if let Some(head) = part.head {
        let head = head.map(point);
        scope.draw_polygon(&head, color);
        scope.draw_polygon(&head, CanvasPaint::stroke(color, grow).rounded());
    }
    for face in &part.faces {
        let line = CanvasPaint::stroke(color, FACE_SHAFT.to_pixels_f32() / 2.0 + grow);
        scope.draw_polygon(&points(face), line);
    }
    if let Some((at, radius)) = part.ball {
        scope.draw_circle(point(at), radius + grow / 2.0, color);
    }
}

/// Where the middle of an icon beside an arrow's head is, at its right or its left.
pub(crate) fn beside_head(part: &Drawn, left: bool) -> PxPosition {
    let side = MARK.to_pixels_f32();
    let mut across = PxPosition::from_f32_xy(-part.way.y, part.way.x);
    if (across.x < 0.0) != left {
        across = across * -1.0;
    }
    let tip = part.head.expect("an arrow has a head")[0];
    tip + across * (side * MARK_BESIDE) + part.way * (side / 2.0)
}

/// The part at `at`, of those that can be held.
pub(crate) fn part_at(parts: Vec<Drawn>, at: PxPosition, sight: &dyn Sight) -> Option<Drawn> {
    let reach = REACH.to_pixels_f32();
    let held = parts.into_iter().filter(|part| part.part.is_some());
    let near = held.filter_map(|part| {
        // An arrow goes before a square as near, a face's own before the move handle's, and the cube before all.
        let behind = match part.part {
            Some(HandlePart::Square(_)) => reach / 2.0,
            Some(HandlePart::Centre) => -TIE,
            Some(HandlePart::Arrow(_)) if !part.handle.face() => TIE,
            _ => 0.0,
        };
        let distance = part.distance_to(at);
        (distance <= reach).then(|| (distance + behind, away_at(&part, at, sight), part))
    });
    near.min_by(|one, other| (one.0.total_cmp(&other.0)).then_with(|| one.1.total_cmp(&other.1)))
        .map(|(_, _, part)| part)
}

/// How far off the eye meets a square at `at`: of two under the pointer the nearer is held, the one drawn over the
/// other.
fn away_at(part: &Drawn, at: PxPosition, sight: &dyn Sight) -> f64 {
    let Some(HandlePart::Square(normal)) = part.part else {
        return 0.0;
    };
    let ray = sight.ray(at);
    meets(ray, part.handle.at(), part.handle.axes()[normal])
        .map_or(f64::MAX, |met| (met - ray.from).dot(ray.way.unit()))
}

fn head_at(tip: PxPosition, way: PxPosition, length: f32, half: f32) -> [PxPosition; 3] {
    let base = tip - way * length;
    let aside = PxPosition::from_f32_xy(-way.y, way.x) * half;
    [tip, base + aside, base - aside]
}

/// A place of the view as a canvas takes it.
pub(crate) fn point(at: PxPosition) -> [f32; 2] {
    [at.x, at.y]
}

fn points(outline: &[PxPosition]) -> Vec<[f32; 2]> {
    outline.iter().copied().map(point).collect()
}

pub(crate) fn length(by: PxPosition) -> f32 {
    by.x.hypot(by.y)
}

fn to_outline(at: PxPosition, corners: &[PxPosition]) -> f32 {
    (0..corners.len())
        .map(|from| to_segment(at, corners[from], corners[(from + 1) % corners.len()]))
        .fold(f32::MAX, f32::min)
}

/// Whether `at` is within the convex outline `corners`.
fn within(at: PxPosition, corners: &[PxPosition]) -> bool {
    let sides = (0..corners.len()).map(|from| {
        let (a, b) = (corners[from], corners[(from + 1) % corners.len()]);
        (b.x - a.x) * (at.y - a.y) - (b.y - a.y) * (at.x - a.x)
    });
    sides.clone().all(|side| side >= 0.0) || sides.clone().all(|side| side <= 0.0)
}

fn to_segment(at: PxPosition, from: PxPosition, to: PxPosition) -> f32 {
    let along = to - from;
    let squared = along.x * along.x + along.y * along.y;
    let share = if squared == 0.0 {
        0.0
    } else {
        (((at - from).x * along.x + (at - from).y * along.y) / squared).clamp(0.0, 1.0)
    };
    length(at - from - along * share)
}

pub(crate) const ALL: [bool; 3] = [true; 3];
/// An arrow of the move handle, from where it stands, seen square on.
pub(crate) const LENGTH: Dp = Dp(85.0);
const SHAFT_FROM: f32 = 0.15;
const HEAD_FROM: f32 = 0.8;
const HEAD_HALF_WIDTH: Dp = Dp(6.0);
const SHAFT: Dp = Dp(3.0);
const SHORTEST: f32 = 0.3;
const SHORTEST_PIXELS: Dp = Dp(6.0);
const END_ON_FACING: f64 = 0.97;
const END_ON_ALPHA: f32 = 0.25;
const LIT_WIDER: f32 = 1.3;
const PIVOT: Dp = Dp(3.0);
const CENTRE: Dp = Dp(6.0);
const CUBE_SHADING: f32 = 0.5;
const SQUARE_FROM: f64 = 0.2;
const SQUARE_TO: f64 = 0.45;
const EDGE_ON: f64 = 0.17;
const FADED_IN: f64 = 0.3;
const FILL: f32 = 0.3;
const LIT_FILL: f32 = 0.55;
const EDGE: Dp = Dp(1.5);
pub(crate) const RING_SHARE: f32 = 0.6;
const RING_POINTS: i32 = 72;
const FACE_LENGTH: Dp = Dp(34.0);
const FACE_SHAFT: Dp = Dp(2.5);
const FACE_HEAD: Dp = Dp(11.0);
const FACE_HEAD_SHARE: f32 = 0.45;
const FOOT_DOT: Dp = Dp(4.0);
const FOOT_SQUARE: Dp = Dp(12.0);
const FOOT_FILL: f32 = 0.35;
const FOOT_LIT_FILL: f32 = 0.6;
const RIM: Dp = Dp(1.0);
pub(crate) const MARK: Dp = Dp(14.0);
const MARK_BESIDE: f32 = 0.9;
const REACH: Dp = Dp(9.0);
const TIE: f32 = 1.5;
