//! The weight of a gun before the holder's own eyes. The hands carry the
//! gun, so it answers late to what the body does:
//!
//! - **Starting, stopping and changing direction.** The gun stays behind for
//!   a moment and swings back to its place.
//! - **Jumping and landing.** It sinks as the holder jumps, floats up a
//!   little while the holder falls, and drops as the holder lands, its
//!   muzzle dipping with it.
//! - **Strafing and turning.** It leans over toward the way the holder goes
//!   or turns.
//! - **Running.** It rocks from side to side with the steps, more in the
//!   carry of a run at ease.
//! - **Standing still.** It rises and falls with the holder's breath, which
//!   is quicker and deeper after a long run.
//!
//! This comes on top of the holds, the sway with the steps and the recoil
//! (`fp_hands::Carry`, `recoil`). All of it
//! fades out as the gun is raised to the eye, so the sights, the crosshair
//! and the shots hold still there. It is the view's alone. A shot leaves
//! where the view points, whatever the gun does.

use asset_ja::act::curve::Spring;
use bevy::math::Vec3;

use crate::fp_hands::smoothstep;

/// How far a sudden change of speed of one metre a second throws the gun
/// (metres): to the side, ahead, and up or down. A start to a full run to
/// the side throws it about 1.5 cm, and a jump sinks it about as far.
const THROWN: Vec3 = Vec3::new(0.0034, 0.0025, 0.0028);
/// How long the gun takes to swing back (seconds), and how much it swings
/// past its place (1 not at all, 0.5 about a sixth).
const BACK: (f32, f32) = (0.44, 0.58);
/// How far a push goes with that swing, as a share of how far it would go
/// with nothing to slow it (`BACK`).
const GOES: f32 = 0.508;
/// How much further a landing drops the gun than the change of speed alone
/// (metres for each metre a second of the fall).
const LANDS: f32 = 0.0036;
/// How far the gun may leave its place at most (metres).
const MOST_M: f32 = 0.055;
/// How far the muzzle dips for each metre that the gun drops (degrees).
const DIPS: f32 = 75.0;
/// How far the gun leans toward the way it goes at a full run to the side
/// (degrees), and for each degree a second of a turn, and at most.
const LEANS: (f32, f32, f32) = (2.6, 0.009, 4.0);
/// How long the lean takes to come and go (seconds).
const LEAN_S: f32 = 0.26;
/// How far the steps of a run rock the gun: its top from side to side, its
/// muzzle up and down, and its muzzle from side to side (degrees). The first
/// is with the gun ready, and the second in the carry of a run at ease.
const ROCKS: [[f32; 3]; 2] = [[1.5, 0.5, 0.7], [3.4, 1.1, 1.8]];
/// The breath of a rested holder: how long one takes (seconds), how far it
/// lifts the gun (metres), and how far it turns its muzzle up (degrees).
const BREATH: (f32, f32, f32) = (4.4, 0.0016, 0.16);
/// How long a run lasts until its runner is out of breath, and how long the
/// runner takes to recover (seconds).
const WINDED_S: (f32, f32) = (9.0, 7.0);

/// What the weight does to the gun now.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct Borne {
    /// Where it stands from its place (metres): ahead, right and down, as
    /// `fp_hands::GunPose` has them.
    pub by: [f32; 3],
    /// How far its muzzle turns up and to the left, and how far its top
    /// leans to the left (degrees).
    pub turn: [f32; 2],
    pub roll_deg: f32,
}

/// The weight of one body's guns from frame to frame.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Weight {
    ms: Option<f64>,
    /// How the body moved (metres a second, game space), whether it stood
    /// on the ground, and the way it looked (degrees), last frame.
    velocity: Vec3,
    grounded: bool,
    yaw: f32,
    /// Where the gun is from its place: right, ahead and up (metres).
    thrown: Spring<Vec3>,
    lean: Spring<f32>,
    breath: f32,
    winded: f32,
    still: Spring<f32>,
}

/// What the body does this frame.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Moves {
    /// How it moves (metres a second, game space).
    pub velocity: Vec3,
    pub grounded: bool,
    /// The way it looks (degrees, to the left above 0).
    pub yaw: f32,
}

impl Weight {
    /// Follows the body to `ms` (sim ms).
    pub(crate) fn step(&mut self, now: Moves, ms: f64) {
        let dt = self.ms.map_or(1.0, |was| (ms - was) / 1000.0) as f32;
        self.ms = Some(ms);
        if !(0.0..0.25).contains(&dt) {
            *self = Weight {
                ms: self.ms,
                velocity: now.velocity,
                grounded: now.grounded,
                yaw: now.yaw,
                breath: self.breath,
                still: Spring::new(1.0),
                ..Weight::default()
            };
            return;
        }
        if dt <= 1e-6 {
            return;
        }
        let (sin, cos) = now.yaw.to_radians().sin_cos();
        let seen = |v: Vec3| Vec3::new(v.x * sin - v.y * cos, v.x * cos + v.y * sin, v.z);
        // The body's change of speed throws the gun the other way.
        let pushes = 4.0 / BACK.0 / GOES;
        let change = seen(now.velocity - self.velocity).clamp_length_max(9.0);
        self.thrown.speed -= change * THROWN * pushes;
        if now.grounded && !self.grounded {
            // The floor stops a fall at once, and the arms give.
            let fell = (-self.velocity.z).clamp(0.0, 9.0);
            self.thrown.speed.z -= fell * LANDS * pushes;
        }
        self.thrown.swing(Vec3::ZERO, BACK, dt);
        self.thrown.at = self.thrown.at.clamp_length_max(MOST_M);
        let turned = (now.yaw - self.yaw + 180.0).rem_euclid(360.0) - 180.0;
        let aside = seen(now.velocity).x / crate::fp_hands::RUN_SPEED;
        let (goes, turns, most) = LEANS;
        // Its top goes toward the right on a strafe or a turn to the right.
        let lean = -(aside.clamp(-1.2, 1.2) * goes - turned / dt * turns).clamp(-most, most);
        self.lean.swing(lean, (LEAN_S, 0.8), dt);
        let speed = now.velocity.truncate().length();
        let runs = smoothstep(3.0, 5.0, speed);
        self.winded = if runs > 0.5 {
            (self.winded + dt / WINDED_S.0).min(1.0)
        } else {
            (self.winded - dt / WINDED_S.1).max(0.0)
        };
        self.breath = (self.breath + dt / BREATH.0 * (1.0 + 0.7 * self.winded)).rem_euclid(2.0);
        let still = 1.0 - smoothstep(0.1, 1.2, speed);
        self.still.follow(still, 0.5, dt);
        (self.velocity, self.grounded, self.yaw) = (now.velocity, now.grounded, now.yaw);
    }

    /// Its holder goes on in another cell of the world, whose places are turned by `yaw` (degrees
    /// to the left).
    pub fn turn(&mut self, yaw: f32) {
        self.velocity = bevy::math::Quat::from_rotation_z(yaw.to_radians()) * self.velocity;
        self.yaw += yaw;
    }

    /// What it does to a gun now. The gun is `ready` rather than at ease (0
    /// to 1), `run` of the way into its pose for a run, and `sighted` of the
    /// way up to the eye. `stride` is where the legs stand in their walk or
    /// run (radians, a whole turn for two steps).
    pub(crate) fn borne(&self, (ready, run, sighted): (f32, f32, f32), stride: f32) -> Borne {
        let free = (1.0 - sighted.clamp(0.0, 1.0)) * crate::fp_tune::get().sway;
        if free <= 1e-3 {
            return Borne::default();
        }
        let at = self.thrown.at;
        let (side, twice) = (stride.sin(), (2.0 * stride).cos());
        let rock = |k: usize| (ROCKS[1][k] + (ROCKS[0][k] - ROCKS[1][k]) * ready) * run;
        let (_, lifts, tips) = BREATH;
        let breath = (self.breath * std::f32::consts::TAU).sin();
        let slow = (self.breath * std::f32::consts::PI + 0.8).sin();
        let deep = self.still.at.clamp(0.0, 1.0) * (1.0 + 1.6 * self.winded);
        Borne {
            by: [
                at.y * free,
                (at.x + slow * lifts * 0.6 * deep) * free,
                -(at.z + breath * lifts * deep) * free,
            ],
            turn: [
                (at.z * DIPS + breath * tips * deep - twice * rock(1)) * free,
                -side * rock(2) * free,
            ],
            roll_deg: (self.lean.at + side * rock(0) + slow * 0.22 * deep) * free,
        }
    }
}

/// The checks of this module (`kjk sim probes --only "first person weight"`).
#[cfg(feature = "probes")]
pub fn probes() -> sim::probe::Checks {
    vec![
        ("a gun's weight answers to the body and settles", settles()),
        ("a gun at the eye holds still", still_at_sights()),
        ("a gun's weight does not hang on the frame rate", any_rate()),
    ]
}

#[cfg(feature = "probes")]
fn run(rate: f32, seconds: f32, says: impl Fn(f32) -> Moves) -> Vec<Weight> {
    let mut weight = Weight::default();
    (0..(rate * seconds) as usize)
        .map(|frame| {
            let t = frame as f32 / rate;
            weight.step(says(t), f64::from(t) * 1000.0);
            weight
        })
        .collect()
}

/// A body that stands for a second, runs to its right for a second, stops,
/// jumps, and lands.
#[cfg(feature = "probes")]
fn about(t: f32) -> Moves {
    let runs = smoothstep(1.0, 1.15, t) - smoothstep(2.0, 2.15, t);
    let flies = (3.0..3.55).contains(&t);
    Moves {
        velocity: Vec3::new(
            0.0,
            -5.4 * runs,
            if flies { 5.7 - 20.7 * (t - 3.0) } else { 0.0 },
        ),
        grounded: !flies,
        yaw: 0.0,
    }
}

#[cfg(feature = "probes")]
fn settles() -> Result<String, String> {
    let frames = run(60.0, 6.0, about);
    let at = |t: f32| frames[(t * 60.0) as usize].borne((1.0, 0.0, 0.0), 0.0);
    let most = |from: f32, to: f32, of: &dyn Fn(Borne) -> f32| {
        (0..((to - from) * 60.0) as usize)
            .map(|k| of(at(from + k as f32 / 60.0)))
            .fold(0.0_f32, |a, b| if b.abs() > a.abs() { b } else { a })
    };
    let starts = most(1.0, 1.6, &|b| b.by[1]);
    let stops = most(2.0, 2.6, &|b| b.by[1]);
    let lands = most(3.5, 4.0, &|b| b.by[2]);
    let after = most(5.0, 5.9, &|b| b.by[0].abs() + b.by[1].abs() + b.by[2].abs());
    let ok = (-0.035..-0.006).contains(&starts)
        && (0.006..0.035).contains(&stops)
        && (0.012..0.056).contains(&lands)
        && after < 0.006;
    sim::probe::check(
        ok,
        format!(
            "a start to the right leaves the gun {:.1} mm to the left, a stop throws it {:.1} mm \
             on, a landing drops it {:.1} mm, and at rest it strays {:.1} mm",
            -starts * 1000.0,
            stops * 1000.0,
            lands * 1000.0,
            after * 1000.0
        ),
    )
}

#[cfg(feature = "probes")]
fn still_at_sights() -> Result<String, String> {
    let moved = run(60.0, 6.0, about)
        .iter()
        .any(|weight| weight.borne((1.0, 1.0, 1.0), 1.0) != Borne::default());
    sim::probe::check(
        !moved,
        format!("the gun moved at the eye by its weight: {moved}"),
    )
}

#[cfg(feature = "probes")]
fn any_rate() -> Result<String, String> {
    let of = |rate: f32| {
        run(rate, 6.0, about)
            .iter()
            .map(|weight| weight.thrown.at.length())
            .fold(0.0_f32, f32::max)
    };
    let (slow, fast) = (of(45.0), of(240.0));
    sim::probe::check(
        (slow - fast).abs() < 0.012,
        format!("the most it strays: {slow:.4} m at 45 frames a second, {fast:.4} m at 240"),
    )
}
