//! How the trunk of a body with a gun leans over its legs: into its run, and
//! into a start, a stop and a turn. The hips and the legs under it are JA's
//! own as it walks and runs.

use glam::Vec2;

use super::Manner;
use super::curve::{Spring, curve};

/// By speed (metres a second): how far it leans into its run (degrees).
const RUNS: &[(f32, f32)] = &[
    (0.0, 0.0),
    (1.5, 2.0),
    (3.0, 7.0),
    (5.4, 13.0),
    (8.0, 18.0),
    (11.0, 22.0),
];
/// The share of that for a run to a side and for one backward. Going
/// backward the trunk stays a little ahead of the feet, as a fighter's does.
const ASIDE: f32 = 0.75;
const BACK: f32 = 0.45;
/// How far it leans for each metre a second squared that its speed changes
/// by, and at most (degrees).
const PUSHED: f32 = 0.85;
const PUSHED_MOST: f32 = 13.0;
/// The most a change of speed counts for (metres a second squared).
const PUSH_MOST: f32 = 45.0;
/// How long the lean takes to follow the way it goes, and a change of speed
/// (seconds).
const GOES_S: f32 = 0.10;
const PUSH_S: f32 = 0.20;
/// How far a woman leans, as a share of a man's lean.
const WOMAN: f32 = 0.88;

/// One body's lean from frame to frame, to its right and ahead of the way it
/// looks.
#[derive(Debug, Clone, Copy, Default)]
pub struct Lean {
    /// How it goes (metres a second) and how that changes (metres a second
    /// squared).
    goes: Spring<Vec2>,
    push: Spring<Vec2>,
    was: Option<Vec2>,
}

impl Lean {
    /// One frame of `dt` seconds. The body goes at `velocity` (metres a
    /// second), and it has `turned` that far to the left since the last frame
    /// (degrees).
    pub fn step(&mut self, velocity: Vec2, turned: f32, dt: f32) {
        // What it was doing, seen from the way it looks now.
        let back = Vec2::from_angle(-turned.to_radians());
        let was = self.was.map_or(velocity, |was| back.rotate(was));
        self.was = Some(velocity);
        if dt <= 1e-5 {
            self.goes = Spring::new(velocity);
            return;
        }
        let push = ((velocity - was) / dt).clamp_length_max(PUSH_MOST);
        self.push.at = back.rotate(self.push.at);
        self.push.follow(push, PUSH_S, dt);
        self.goes.at = back.rotate(self.goes.at);
        self.goes.follow(velocity, GOES_S, dt);
    }

    /// How far it leans now, to the right and ahead (degrees).
    pub fn at(&self, manner: Manner) -> Vec2 {
        let speed = self.goes.at.length();
        let way = self.goes.at.normalize_or_zero();
        let runs = curve(RUNS, speed);
        let ahead = if way.y >= 0.0 { 1.0 } else { -BACK };
        let runs = Vec2::new(way.x * ASIDE, way.y * ahead) * runs;
        let pushed = (self.push.at * PUSHED).clamp_length_max(PUSHED_MOST);
        let share = match manner {
            Manner::Man => 1.0,
            Manner::Woman => WOMAN,
        };
        (runs + pushed) * share
    }
}
