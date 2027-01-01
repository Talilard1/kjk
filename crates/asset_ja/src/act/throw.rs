//! A grenade thrown with the whole body. The left hand works its switch
//! before the chest. Then the hand goes back past the ear, the chest turned
//! away and the weight on the back leg, while the left arm points where it
//! will go. The hips turn first, the arm comes over the shoulder after
//! them, and it swings on down across the body as the back foot follows.
//!
//! The sim says when a grenade is primed, how hard it will be thrown and
//! when it leaves the hand. The body is drawn as it goes.

use glam::{Quat, Vec3};

use super::curve::{curve, turn};
use super::feet::Sole;
use super::skel::{End, Held, LEFT, Puppet, RIGHT, Skel, short, smooth};

/// What a hand does with a grenade at a moment.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Throwing {
    /// A grenade is in the hand, ready to be thrown.
    pub readied: bool,
    /// How long it has been charged (seconds), and how hard it would go now
    /// (0 to 1).
    pub charge: Option<(f32, f32)>,
    /// How long ago one left the hand (seconds).
    pub thrown: Option<f32>,
}

impl Throwing {
    /// Whether the hand has something to do with a grenade now.
    pub fn busy(&self) -> bool {
        self.readied || self.charge.is_some() || self.thrown.is_some_and(|since| since < DONE_S)
    }
}

/// How long the switch takes (seconds), as the sim primes a grenade.
const PRIME_S: f32 = 0.5;
/// How long the arm takes back past the ear, the grenade primed.
const DRAW_S: f32 = 0.24;
/// When the arm is over the shoulder as the grenade is seen to leave it,
/// when it has swung down, and when the throw is over (seconds after the
/// sim let the grenade go).
const OVER_S: f32 = 0.085;
const DOWN_S: f32 = 0.27;
const DONE_S: f32 = 0.85;

/// The values of a pose.
///
/// - The hips: their turn to the left (degrees), how far they go to the
///   right, ahead and down (metres).
/// - The chest: its turn, its lean ahead and its tip to the right (degrees).
/// - Each hand from its own shoulder, in the chest's space: out from the
///   body, ahead and up (metres), and how far the wrist bends toward the
///   palm (degrees). The right one first.
/// - The way each elbow points, in the same space.
/// - The feet: how far the front (left) one stands ahead and the back one
///   behind (metres), and how far the back heel is lifted (degrees).
const VALUES: usize = 24;
type Pose = [f32; VALUES];

/// In the hand, held before the chest.
const READY: Pose = [
    -14.0, 0.0, 0.0, 0.05, //
    -20.0, 5.0, 0.0, //
    -0.06, 0.29, -0.24, 8.0, //
    0.05, 0.16, -0.40, 6.0, //
    0.62, -0.30, -0.72, //
    0.62, -0.42, -0.66, //
    0.16, 0.16, 0.0,
];
/// The left hand on its switch.
const SWITCH: Pose = [
    -10.0, 0.0, 0.01, 0.06, //
    -8.0, 10.0, 0.0, //
    -0.13, 0.31, -0.15, 10.0, //
    -0.15, 0.31, -0.13, 14.0, //
    0.80, -0.10, -0.60, //
    0.80, -0.10, -0.60, //
    0.18, 0.18, 0.0,
];
/// Wound up as far as it goes.
const WOUND: Pose = [
    -46.0, 0.03, -0.13, 0.12, //
    -82.0, -8.0, 14.0, //
    0.24, -0.14, 0.20, -38.0, //
    0.16, 0.42, 0.10, -6.0, //
    0.90, -0.30, -0.10, //
    0.30, -0.10, -0.90, //
    0.34, 0.30, 0.0,
];
/// The arm over the shoulder, the grenade away.
const OVER: Pose = [
    16.0, -0.02, 0.10, 0.10, //
    8.0, 14.0, -14.0, //
    0.08, 0.34, 0.34, -8.0, //
    0.14, 0.06, -0.26, 10.0, //
    0.86, 0.40, 0.10, //
    0.70, -0.60, -0.40, //
    0.36, 0.30, 26.0,
];
/// Swung down across the body.
const DOWN: Pose = [
    30.0, -0.04, 0.17, 0.16, //
    52.0, 32.0, -12.0, //
    -0.34, 0.26, -0.33, 30.0, //
    0.18, -0.14, -0.36, 6.0, //
    0.60, 0.30, -0.45, //
    0.70, -0.60, -0.40, //
    0.38, 0.26, 44.0,
];

mod at {
    pub const HIPS: usize = 0;
    pub const RIGHT: usize = 1;
    pub const AHEAD: usize = 2;
    pub const DOWN: usize = 3;
    pub const CHEST: usize = 4;
    pub const LEAN: usize = 5;
    pub const TIP: usize = 6;
    pub const HANDS: [usize; 2] = [7, 11];
    pub const ELBOWS: [usize; 2] = [15, 18];
    pub const FRONT: usize = 21;
    pub const BACK: usize = 22;
    pub const HEEL: usize = 23;
}

fn between(a: &Pose, b: &Pose, t: f32) -> Pose {
    std::array::from_fn(|k| a[k] + (b[k] - a[k]) * t)
}

/// One body's throw from frame to frame.
#[derive(Debug, Clone, Copy)]
pub struct Throw {
    /// How much of it shows (0 to 1).
    pub share: f32,
    pose: Pose,
    /// The pose the last throw began from.
    from: Pose,
    was_thrown: bool,
}

impl Default for Throw {
    fn default() -> Throw {
        Throw {
            share: 0.0,
            pose: READY,
            from: WOUND,
            was_thrown: false,
        }
    }
}

impl Throw {
    pub fn step(&mut self, now: &Throwing, dt: f32) {
        let thrown = now.thrown.filter(|since| (0.0..DONE_S).contains(since));
        if thrown.is_some() && !self.was_thrown {
            // One thrown with no wind-up comes from most of one.
            self.from = if self.share > 0.3 {
                self.pose
            } else {
                between(&READY, &WOUND, 0.7)
            };
        }
        self.was_thrown = thrown.is_some();
        let (goal, share, time) = if let Some(since) = thrown {
            // Through the keys: from where it was, over, down, and back.
            let goal = std::array::from_fn(|k| {
                let end = if now.readied {
                    READY[k]
                } else {
                    DOWN[k] * 0.3 + READY[k] * 0.7
                };
                // The hips lead the chest, and the chest leads the arm.
                let early = match k {
                    at::HIPS..=at::DOWN => 0.030,
                    at::CHEST..=at::TIP => 0.012,
                    _ => 0.0,
                };
                curve(
                    &[
                        (0.0, self.from[k]),
                        (OVER_S - early, OVER[k]),
                        (DOWN_S - early, DOWN[k]),
                        (0.42, DOWN[k] + (end - DOWN[k]) * 0.20),
                        (DONE_S, end),
                    ],
                    since,
                )
            });
            let share = if now.readied {
                1.0
            } else {
                1.0 - smooth(0.40, DONE_S, since)
            };
            (goal, share, 0.0)
        } else if let Some((charged, strength)) = now.charge {
            let switch = curve(
                &[
                    (0.0, 0.0),
                    (0.20, 1.0),
                    (PRIME_S - 0.08, 1.0),
                    (PRIME_S + DRAW_S * 0.6, 0.0),
                ],
                charged,
            );
            // Even a short toss is wound up more than half way.
            let far = 0.66 + 0.34 * strength.clamp(0.0, 1.0);
            let back = smooth(PRIME_S - 0.04, PRIME_S + DRAW_S, charged) * far;
            let held = between(&READY, &WOUND, back);
            (between(&held, &SWITCH, switch), 1.0, 0.045)
        } else if now.readied {
            (READY, 1.0, 0.09)
        } else {
            (self.pose, 0.0, 0.0)
        };
        let ease = |time: f32| {
            if time <= 0.0 {
                1.0
            } else {
                1.0 - (-dt / time).exp()
            }
        };
        self.pose = between(&self.pose, &goal, ease(time));
        self.share += (share - self.share) * ease(if share > self.share { 0.05 } else { 0.07 });
        if self.share < 1e-3 {
            self.share = 0.0;
        }
    }

    /// Whether it changes the body now.
    pub fn acts(&self) -> bool {
        self.share > 0.0
    }

    /// Where the feet stand for it, in the space of the way the body looks,
    /// and how far each heel is lifted (degrees).
    pub fn feet(&self) -> ([Sole; 2], [f32; 2]) {
        let p = &self.pose;
        let right = Sole {
            at: Vec3::new(0.13, -p[at::BACK], 0.0),
            toes: -48.0 + 40.0 * smooth(0.0, 40.0, p[at::HEEL]),
        };
        let left = Sole {
            at: Vec3::new(-0.11, p[at::FRONT], 0.0),
            toes: 8.0,
        };
        ([right, left], [p[at::HEEL], 0.0])
    }

    /// The body `was` with the throw in it. `still` is how far it stands
    /// (1) rather than walks, runs, crouches or flies (0). Its feet stay
    /// where they are in `was`, and the hips and the legs of a body that
    /// moves stay as they are there.
    pub fn apply(&self, skel: &Skel, was: &Puppet, still: f32) -> Puppet {
        let share = self.share.clamp(0.0, 1.0);
        let p = &self.pose;
        let yaw = |angle: f32| Quat::from_rotation_z(angle.to_radians());
        let [_, _, high] = skel.spine;
        // Standing, the hips go with the throw. Moving, they stay with the
        // legs, and the chest does all of the turning.
        let moved = Vec3::new(p[at::RIGHT], p[at::AHEAD], -p[at::DOWN]) * (still * share);
        let pelvis = short(
            was.q[skel.pelvis],
            turn(p[at::LEAN] * 0.35, p[at::TIP] * 0.3, 0.0) * yaw(p[at::HIPS]),
            share * still,
        );
        let chest = turn(p[at::LEAN], p[at::TIP], 0.0) * yaw(p[at::CHEST] * (0.80 + 0.20 * still));
        let chest = short(was.q[high], chest, share);
        let head = was.q[skel.head];
        let held = Held {
            hips: skel.middle(was) + moved,
            pelvis,
            spine: [
                short(pelvis, chest, 0.34),
                short(pelvis, chest, 0.70),
                chest,
            ],
            neck: short(chest, head, 0.55),
            head,
        };
        let mut out = skel.held(was, &held);
        for side in [RIGHT, LEFT] {
            let limb = &skel.arms[side];
            let x = if side == RIGHT { 1.0 } else { -1.0 };
            let hand = at::HANDS[side];
            let elbow = at::ELBOWS[side];
            let place = chest * Vec3::new(p[hand] * x, p[hand + 1], p[hand + 2]);
            // The shoulder goes with a hand held high or far.
            skel.shrug(&mut out, side, place * (0.12 * share));
            let to = was.p[limb.end].lerp(out.p[limb.upper] + place, share);
            let pole = chest * Vec3::new(p[elbow] * x, p[elbow + 1], p[elbow + 2]);
            let pole = skel.pole(was, limb).lerp(pole.normalize_or_zero(), share);
            // The hand goes on from the forearm, bent toward the palm.
            let bend = Quat::from_rotation_y((p[hand + 3] * x).to_radians());
            let base = out.clone();
            skel.reach_toward(was, &mut out, limb, (to, End::Rides(bend)), pole);
            if share < 1.0 {
                let turn = short(base.q[limb.end], out.q[limb.end], share);
                skel.reach_toward(was, &mut out, limb, (to, End::Turned(turn)), pole);
            }
        }
        for limb in skel.legs.iter().filter(|_| still > 1e-3) {
            let pole = skel.pole(was, limb);
            let foot = End::Turned(was.q[limb.end]);
            skel.reach_toward(was, &mut out, limb, (was.p[limb.end], foot), pole);
        }
        out
    }
}
