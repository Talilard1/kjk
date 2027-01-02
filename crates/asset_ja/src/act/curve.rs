//! How a value moves over time: curves through keys, and springs that
//! follow a goal.

use glam::{Quat, Vec2, Vec3};

/// The value at `t` of the curve through `keys` (time, value; in order).
/// It passes through each key, turns round only at a key, and has no jolt.
/// Before the first key and after the last it holds still.
pub fn curve(keys: &[(f32, f32)], t: f32) -> f32 {
    let Some(&(first, start)) = keys.first() else {
        return 0.0;
    };
    let &(last, end) = keys.last().unwrap_or(&(first, start));
    if t <= first {
        return start;
    }
    if t >= last {
        return end;
    }
    let at = keys.partition_point(|key| key.0 <= t).max(1) - 1;
    let (a, b) = (keys[at], keys[at + 1]);
    let span = (b.0 - a.0).max(1e-6);
    let slope = |i: usize| (keys[i + 1].1 - keys[i].1) / (keys[i + 1].0 - keys[i].0).max(1e-6);
    // The slope at a key: level where the curve turns round there and at its
    // two ends, else between its two sides' slopes, the shorter side
    // counting for more.
    let tangent = |i: usize| {
        if i == 0 || i + 1 == keys.len() {
            return 0.0;
        }
        let (l, r) = (slope(i - 1), slope(i));
        if l * r <= 0.0 {
            return 0.0;
        }
        let (hl, hr) = (keys[i].0 - keys[i - 1].0, keys[i + 1].0 - keys[i].0);
        let (wl, wr) = (2.0 * hr + hl, hr + 2.0 * hl);
        (wl + wr) / (wl / l + wr / r)
    };
    let (m0, m1) = (tangent(at) * span, tangent(at + 1) * span);
    let u = (t - a.0) / span;
    let (u2, u3) = (u * u, u * u * u);
    a.1 * (2.0 * u3 - 3.0 * u2 + 1.0)
        + m0 * (u3 - 2.0 * u2 + u)
        + b.1 * (3.0 * u2 - 2.0 * u3)
        + m1 * (u3 - u2)
}

/// A value that follows a goal as a spring with no swing does: it starts
/// and stops without a jolt, whatever the frame rate.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Spring<T> {
    pub at: T,
    pub speed: T,
}

/// What a `Spring` can move.
pub trait Sprung:
    Copy
    + std::ops::Add<Output = Self>
    + std::ops::Sub<Output = Self>
    + std::ops::Mul<f32, Output = Self>
{
}
impl Sprung for f32 {}
impl Sprung for Vec2 {}
impl Sprung for Vec3 {}

impl<T: Sprung> Spring<T> {
    pub fn new(at: T) -> Spring<T> {
        Spring {
            at,
            speed: at * 0.0,
        }
    }

    /// One frame of `dt` seconds toward `goal`, most of the way there in
    /// `time` seconds.
    pub fn follow(&mut self, goal: T, time: f32, dt: f32) -> T {
        if time <= 1e-4 {
            self.speed = goal * 0.0;
            self.at = goal;
            return self.at;
        }
        let w = 4.0 / time;
        let gap = self.at - goal;
        let run = self.speed + gap * w;
        let fade = (-w * dt).exp();
        self.at = goal + (gap + run * dt) * fade;
        self.speed = (self.speed - run * (w * dt)) * fade;
        self.at
    }

    /// `follow` for a spring that swings past its goal and back: `damp` 1
    /// swings none, 0.5 about a sixth past.
    pub fn swing(&mut self, goal: T, (time, damp): (f32, f32), dt: f32) -> T {
        let damp = damp.clamp(0.05, 0.999);
        let w = 4.0 / time.max(1e-3);
        let (decay, turn) = (w * damp, w * (1.0 - damp * damp).sqrt());
        let gap = self.at - goal;
        let (sin, cos) = (turn * dt).sin_cos();
        let fade = (-decay * dt).exp();
        let push = (self.speed + gap * decay) * (1.0 / turn);
        let at = gap * cos + push * sin;
        let slope = push * (turn * cos) - gap * (turn * sin);
        self.at = goal + at * fade;
        self.speed = (slope - at * decay) * fade;
        self.at
    }
}

/// A turn that follows another as `Spring` follows a value.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Turner {
    pub at: Quat,
    /// Radians a second, about its axis.
    pub speed: Vec3,
}

impl Default for Turner {
    fn default() -> Turner {
        Turner::new(Quat::IDENTITY)
    }
}

impl Turner {
    pub fn new(at: Quat) -> Turner {
        Turner {
            at,
            speed: Vec3::ZERO,
        }
    }

    /// One frame of `dt` seconds toward `goal`, most of the way there in
    /// `time` seconds.
    pub fn follow(&mut self, goal: Quat, time: f32, dt: f32) -> Quat {
        let w = 4.0 / time.max(1e-3);
        let gap = short_way(self.at * goal.inverse());
        let run = self.speed + gap * w;
        let fade = (-w * dt).exp();
        self.at = (Quat::from_scaled_axis((gap + run * dt) * fade) * goal).normalize();
        self.speed = (self.speed - run * (w * dt)) * fade;
        self.at
    }
}

impl Turner {
    /// `follow` for a turn that swings past its goal and back, as
    /// `Spring::swing` does.
    pub fn swing(&mut self, goal: Quat, (time, damp): (f32, f32), dt: f32) -> Quat {
        let damp = damp.clamp(0.05, 0.999);
        let w = 4.0 / time.max(1e-3);
        let (decay, turn) = (w * damp, w * (1.0 - damp * damp).sqrt());
        let gap = short_way(self.at * goal.inverse());
        let (sin, cos) = (turn * dt).sin_cos();
        let fade = (-decay * dt).exp();
        let push = (self.speed + gap * decay) / turn;
        let at = gap * cos + push * sin;
        let slope = push * (turn * cos) - gap * (turn * sin);
        self.at = (Quat::from_scaled_axis(at * fade) * goal).normalize();
        self.speed = (slope - at * decay) * fade;
        self.at
    }
}

/// A way that something points, which follows another one round as `Turner`
/// follows a turn.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Pointer {
    pub at: Vec3,
    /// Radians a second, about its axis.
    pub speed: Vec3,
}

impl Pointer {
    pub fn new(at: Vec3) -> Pointer {
        Pointer {
            at,
            speed: Vec3::ZERO,
        }
    }

    /// One frame of `dt` seconds toward `goal`, most of the way there in
    /// `time` seconds. Both are unit ways.
    pub fn follow(&mut self, goal: Vec3, time: f32, dt: f32) -> Vec3 {
        let w = 4.0 / time.max(1e-3);
        let gap = short_way(Quat::from_rotation_arc(goal, self.at));
        let run = self.speed + gap * w;
        let fade = (-w * dt).exp();
        self.at = (Quat::from_scaled_axis((gap + run * dt) * fade) * goal).normalize_or(goal);
        self.speed = (self.speed - run * (w * dt)) * fade;
        self.at
    }
}

/// A turn as its axis times its angle, the short way round.
fn short_way(q: Quat) -> Vec3 {
    let q = if q.w < 0.0 { -q } else { q };
    q.normalize().to_scaled_axis()
}

/// A turn by its three angles (degrees) about the body's own axes: `lean`
/// ahead (a bow), `tip` to the right (a cartwheel), `twist` to the left
/// (as seen from above). The twist is made first, then the tip, then the
/// lean.
pub fn turn(lean: f32, tip: f32, twist: f32) -> Quat {
    Quat::from_rotation_x(-lean.to_radians())
        * Quat::from_rotation_y(tip.to_radians())
        * Quat::from_rotation_z(twist.to_radians())
}
