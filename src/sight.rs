//! How a view shows its model.

use std::ops::{Add, Mul, Neg, Sub};

use compost_ui::PxPosition;

/// A point of a model, or a way through it, in the model's own units.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vec3 {
    /// Along X.
    pub x: f64,
    /// Along Y.
    pub y: f64,
    /// Along Z.
    pub z: f64,
}

impl Vec3 {
    /// Nought.
    pub const ZERO: Self = Self::new(0.0, 0.0, 0.0);
    /// One along X.
    pub const X: Self = Self::new(1.0, 0.0, 0.0);
    /// One along Y.
    pub const Y: Self = Self::new(0.0, 1.0, 0.0);
    /// One along Z.
    pub const Z: Self = Self::new(0.0, 0.0, 1.0);
    /// The three axes.
    pub const XYZ: [Self; 3] = [Self::X, Self::Y, Self::Z];

    /// `x`, `y` and `z` along the axes.
    pub const fn new(x: f64, y: f64, z: f64) -> Self {
        Self { x, y, z }
    }

    /// How far `other` goes this way, times this one's length.
    pub fn dot(self, other: Self) -> f64 {
        self.x * other.x + self.y * other.y + self.z * other.z
    }

    /// Square to both.
    pub fn cross(self, other: Self) -> Self {
        Self::new(
            self.y * other.z - self.z * other.y,
            self.z * other.x - self.x * other.z,
            self.x * other.y - self.y * other.x,
        )
    }

    /// How long it is.
    pub fn length(self) -> f64 {
        self.dot(self).sqrt()
    }

    /// One long; nought stays nought.
    pub fn unit(self) -> Self {
        let length = self.length();
        if length == 0.0 {
            self
        } else {
            self * (1.0 / length)
        }
    }

    /// The axis it lies flattest across.
    pub(crate) fn least_axis(self) -> Self {
        let mut least = Self::X;
        for axis in Self::XYZ {
            if axis.dot(self).abs() < least.dot(self).abs() {
                least = axis;
            }
        }
        least
    }
}

impl Add for Vec3 {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        Self::new(self.x + other.x, self.y + other.y, self.z + other.z)
    }
}

impl Sub for Vec3 {
    type Output = Self;

    fn sub(self, other: Self) -> Self {
        Self::new(self.x - other.x, self.y - other.y, self.z - other.z)
    }
}

impl Mul<f64> for Vec3 {
    type Output = Self;

    fn mul(self, by: f64) -> Self {
        Self::new(self.x * by, self.y * by, self.z * by)
    }
}

impl Neg for Vec3 {
    type Output = Self;

    fn neg(self) -> Self {
        Self::new(-self.x, -self.y, -self.z)
    }
}

/// A line of sight: where it starts and which way it goes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ray {
    /// Where it starts.
    pub from: Vec3,
    /// Which way it goes.
    pub way: Vec3,
}

/// Which way a view is turned: the way it looks, what is right on the screen and what is up, square to each other.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Turn {
    /// The way it looks.
    pub facing: Vec3,
    /// What is right on the screen.
    pub right: Vec3,
    /// What is up on the screen.
    pub up: Vec3,
}

impl Turn {
    /// Looking `facing`, with `right` to the right on the screen: both one long, and square to each other.
    pub fn new(facing: Vec3, right: Vec3) -> Self {
        Self {
            facing,
            right,
            up: right.cross(facing),
        }
    }

    /// Looking `facing`, with Z of the model up on the screen; seen along Z, with Y up instead.
    pub fn looking(facing: Vec3) -> Self {
        Self::looking_up(facing, Vec3::Z, Vec3::Y)
    }

    /// Looking `facing`, with `up` of the model up on the screen; seen along `up`, with `ahead` up instead.
    pub fn looking_up(facing: Vec3, up: Vec3, ahead: Vec3) -> Self {
        let way = facing.unit();
        let along = way.cross(up);
        let right = if along.length() < 1e-6 {
            way.cross(ahead)
        } else {
            along
        };
        Self::new(way, right.unit())
    }

    /// The turn a `share` of the way to `other`, the short way round: what a view passes through as it turns there.
    pub fn towards(self, other: Self, share: f64) -> Self {
        let between =
            |one: [f64; 4], two: [f64; 4]| -> f64 { one.iter().zip(two).map(|(a, b)| a * b).sum() };
        let from = self.turning();
        let mut to = other.turning();
        if between(from, to) < 0.0 {
            to = to.map(|part| -part);
        }
        let apart = between(from, to).clamp(-1.0, 1.0).acos();
        // Too near to have a way round: straight across is the same.
        let (a, b) = if apart < 1e-6 {
            (1.0 - share, share)
        } else {
            (
                ((1.0 - share) * apart).sin() / apart.sin(),
                (share * apart).sin() / apart.sin(),
            )
        };
        Self::of(std::array::from_fn(|part| from[part] * a + to[part] * b))
    }

    /// As a quaternion, w first, of the rotation taking X, Y and Z to right, up and back.
    fn turning(self) -> [f64; 4] {
        let (r, u, b) = (self.right, self.up, -self.facing);
        let quarters = [
            1.0 + r.x + u.y + b.z,
            1.0 + r.x - u.y - b.z,
            1.0 - r.x + u.y - b.z,
            1.0 - r.x - u.y + b.z,
        ];
        let mut most = 0;
        for at in 1..4 {
            if quarters[at] > quarters[most] {
                most = at;
            }
        }
        let s = quarters[most].sqrt() * 2.0;
        match most {
            0 => [s / 4.0, (u.z - b.y) / s, (b.x - r.z) / s, (r.y - u.x) / s],
            1 => [(u.z - b.y) / s, s / 4.0, (u.x + r.y) / s, (b.x + r.z) / s],
            2 => [(b.x - r.z) / s, (u.x + r.y) / s, s / 4.0, (b.y + u.z) / s],
            _ => [(r.y - u.x) / s, (b.x + r.z) / s, (b.y + u.z) / s, s / 4.0],
        }
    }

    fn of(quaternion: [f64; 4]) -> Self {
        let size = quaternion
            .iter()
            .map(|part| part * part)
            .sum::<f64>()
            .sqrt();
        let [w, x, y, z] = quaternion.map(|part| part / size);
        let facing = -Vec3::new(
            2.0 * (x * z + w * y),
            2.0 * (y * z - w * x),
            1.0 - 2.0 * (x * x + y * y),
        );
        let right = Vec3::new(
            1.0 - 2.0 * (y * y + z * z),
            2.0 * (x * y + w * z),
            2.0 * (x * z - w * y),
        );
        Self::new(facing, right)
    }
}

/// How a view shows its model: a program's own camera, as the handles and the sizes drawn over the view ask of it.
pub trait Sight {
    /// Which way it is turned.
    fn turn(&self) -> Turn;

    /// Where `point` is on the view, in pixels; `None` behind the eye.
    fn at(&self, point: Vec3) -> Option<PxPosition>;

    /// What the view looks along at `pixel`.
    fn ray(&self, pixel: PxPosition) -> Ray;

    /// The way from `point` back to the eye.
    fn towards(&self, point: Vec3) -> Vec3 {
        match self.at(point) {
            Some(at) => -self.ray(at).way.unit(),
            None => -self.turn().facing,
        }
    }
}

/// A view without perspective.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ParallelSight {
    turn: Turn,
    centre: PxPosition,
    scale: f64,
    middle: Vec3,
}

impl ParallelSight {
    /// The model's nought at `centre` of the view, `scale` pixels to a unit.
    pub fn new(turn: Turn, centre: PxPosition, scale: f64) -> Self {
        Self {
            turn,
            centre,
            scale,
            middle: Vec3::ZERO,
        }
    }

    /// With `middle` of the model at the centre instead of its nought.
    pub fn middle(mut self, middle: Vec3) -> Self {
        self.middle = middle;
        self
    }
}

impl Sight for ParallelSight {
    fn turn(&self) -> Turn {
        self.turn
    }

    fn at(&self, point: Vec3) -> Option<PxPosition> {
        let from = point - self.middle;
        let (across, down) = (from.dot(self.turn.right), -from.dot(self.turn.up));
        Some(self.centre + PxPosition::from_f32_xy(across as f32, down as f32) * self.scale as f32)
    }

    fn ray(&self, pixel: PxPosition) -> Ray {
        let by = (pixel - self.centre) * (1.0 / self.scale as f32);
        Ray {
            from: self.middle + self.turn.right * f64::from(by.x) - self.turn.up * f64::from(by.y),
            way: self.turn.facing,
        }
    }
}

/// Where `ray` meets the plane through `on` square to `normal`; `None` where it runs along it.
pub(crate) fn meets(ray: Ray, on: Vec3, normal: Vec3) -> Option<Vec3> {
    let into = ray.way.dot(normal);
    (into.abs() >= 1e-6).then(|| ray.from + ray.way * ((on - ray.from).dot(normal) / into))
}

/// How far along `way`, one long, from `on` it is nearest to `ray`; `None` where the two run alike.
pub(crate) fn nearest(ray: Ray, on: Vec3, way: Vec3) -> Option<f64> {
    let sight = ray.way.unit();
    let alike = sight.dot(way);
    let apart = 1.0 - alike * alike;
    if apart < 1e-6 {
        return None;
    }
    let between = on - ray.from;
    Some((alike * sight.dot(between) - way.dot(between)) / apart)
}
