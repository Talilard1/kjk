//! How the trunk of a body out of a fight leans as it goes. KOTOR's own walk
//! and run play as they are, a man's or a woman's (`gait`), and this comes on
//! top of them. The legs stay exactly as those have them.
//!
//! - **Starting and stopping.** The trunk leans the way the body starts to
//!   go, and back as it stops.
//! - **Turning.** It leans into a turn, the more the faster the body runs and
//!   turns.
//!
//! With a gun in hand `asset_ja::act` does the like (`act::lean`). The Classic
//! mode keeps KOTOR's motion alone. It is the view's alone and moves no
//! hitbox.

use asset_ja::act::curve::Spring;
use bevy::math::{Quat, Vec2, Vec3};

/// How long a change of speed takes to show (seconds).
const TELLS_S: f32 = 0.30;
/// How far the trunk leans for each metre a second squared that the body's
/// speed changes by (degrees), along its way and across it.
const LEANS: [f32; 2] = [0.30, 0.26];
/// How far it leans at most (degrees): the way it goes, back, and to a side.
const MOST: [f32; 3] = [8.5, 5.5, 4.5];
/// Below this speed (metres a second) the body has no way of its own yet, and
/// it leans the way it starts to go.
const STARTS: f32 = 0.35;
/// How long the lean takes to come in over the gait and to leave it
/// (seconds).
const SHARE_S: f32 = 0.35;

/// One trunk's lean from frame to frame.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct GaitLean {
    ms: Option<f64>,
    /// How it moves (metres a second), a little late, and how that changes.
    going: Spring<Vec2>,
    share: Spring<f32>,
}

impl GaitLean {
    /// Follows a body that moves at `velocity` (metres a second, game space,
    /// level with the floor) to `ms` (sim ms). It leans while `on`. Gives back
    /// how its trunk is turned then, in game space.
    pub(crate) fn step(&mut self, velocity: Vec2, on: bool, ms: f64) -> Quat {
        let dt = self.ms.map_or(1.0, |was| (ms - was) / 1000.0) as f32;
        self.ms = Some(ms);
        if !(0.0..0.25).contains(&dt) {
            self.going = Spring::new(velocity);
            self.share = Spring::new(0.0);
            return Quat::IDENTITY;
        }
        if dt > 1e-6 {
            self.going.follow(velocity, TELLS_S, dt);
            self.share.follow(f32::from(on), SHARE_S, dt);
        }
        self.leant()
    }

    fn leant(&self) -> Quat {
        let share = self.share.at.clamp(0.0, 1.0);
        let (at, change) = (self.going.at, self.going.speed);
        if share <= 1e-3 || change.length_squared() < 1e-4 {
            return Quat::IDENTITY;
        }
        let way = if at.length() > STARTS {
            at.normalize()
        } else {
            change.normalize()
        };
        let [on, back, side] = MOST;
        let along = (change.dot(way) * LEANS[0]).clamp(-back, on) * share;
        let left = Vec2::new(-way.y, way.x);
        let across = (change.dot(left) * LEANS[1]).clamp(-side, side) * share;
        // The turn that takes the top of the trunk toward there (degrees).
        let to = way * along + left * across;
        let axis = Vec3::Z.cross(to.extend(0.0));
        axis.try_normalize().map_or(Quat::IDENTITY, |axis| {
            Quat::from_axis_angle(axis, to.length().to_radians())
        })
    }
}

/// The checks of this module (`kjk sim probes --only "gait lean"`).
#[cfg(feature = "probes")]
pub fn probes() -> sim::probe::Checks {
    vec![
        ("a body leans as it starts, turns and stops", leans()),
        ("a body that keeps its way stands upright", upright()),
    ]
}

/// How far the top of a trunk goes toward `to` with a lean (degrees).
#[cfg(feature = "probes")]
fn tops(leant: Quat, to: Vec2) -> f32 {
    let top = leant * Vec3::Z;
    top.truncate().dot(to).clamp(-1.0, 1.0).asin().to_degrees()
}

#[cfg(feature = "probes")]
fn walked(says: impl Fn(f32) -> Vec2, seconds: f32) -> Vec<Quat> {
    let mut lean = GaitLean::default();
    (0..(seconds * 60.0) as usize)
        .map(|frame| {
            let t = frame as f32 / 60.0;
            lean.step(says(t), true, f64::from(t) * 1000.0)
        })
        .collect()
}

#[cfg(feature = "probes")]
fn leans() -> Result<String, String> {
    // It stands, runs ahead (+y), turns to its left at 150 degrees a second
    // for 0.6 seconds, and stops.
    let speed = |t: f32| {
        5.4 * (crate::fp_hands::smoothstep(1.0, 1.2, t) - crate::fp_hands::smoothstep(3.0, 3.2, t))
    };
    let turned = |t: f32| 90.0 * ((t - 2.0) / 0.6).clamp(0.0, 1.0);
    let way = |t: f32| Vec2::from_angle((90.0 + turned(t)).to_radians());
    let frames = walked(|t| way(t) * speed(t), 4.0);
    let most = |from: f32, to: f32, toward: Vec2| {
        (frames[(from * 60.0) as usize..(to * 60.0) as usize].iter())
            .map(|leant| tops(*leant, toward))
            .fold(f32::MIN, f32::max)
    };
    let starts = most(1.0, 1.6, Vec2::Y);
    let turns = most(2.1, 2.7, Vec2::from_angle(225.0_f32.to_radians()));
    let stops = most(3.0, 3.6, -way(3.0));
    sim::probe::check(
        (3.0..9.0).contains(&starts) && (2.0..5.0).contains(&turns) && (2.0..6.5).contains(&stops),
        format!(
            "ahead {starts:.1} degrees as it starts, {turns:.1} into the turn, {stops:.1} back as \
             it stops"
        ),
    )
}

#[cfg(feature = "probes")]
fn upright() -> Result<String, String> {
    let frames = walked(|_| Vec2::new(3.0, 4.0), 3.0);
    let last = frames.last().copied().unwrap_or(Quat::IDENTITY);
    let off = (last * Vec3::Z).truncate().length();
    sim::probe::check(
        off < 2e-3,
        format!("its top is {off:.4} off at a steady run"),
    )
}
