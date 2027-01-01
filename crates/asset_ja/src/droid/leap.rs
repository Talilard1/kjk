//! How a droid built like a man jumps, falls and lands.
//!
//! KOTOR has no clip of a jump. JA's hop draws both knees up to the chest,
//! which suits a small light body. This droid is 1.95 metres tall, stands on
//! long thin legs and is all metal, so it jumps as a machine does:
//!
//! - **Take-off.** The sim throws a body up at once. The feet stay where they
//!   stand for the first moment, the hips sink, and then both legs push the
//!   body up until they are straight and the toes leave the floor last.
//! - **Flight.** The legs hang long under it. From a stand the knees bend by 30° to
//!   40°, one leg ahead of the other. From a run it takes one long stride
//!   through the air, off the leg that stood and onto the other one.
//! - **Coming down.** The legs reach for the floor, to the very places where
//!   its stance or its next step has them.
//! - **Landing.** The hips go on down as fast as it fell, the knees take that
//!   up, and it comes up again slowly. The trunk bows with it and the arms dip.
//!   On the run the legs take up less, and the run goes on.
//! - **Arms.** With a gun in its hands the arms stay as its stance has them. With
//!   empty hands it bends the elbows and holds the hands low before it, away from the
//!   body (`Build::brace`), because arms that only hang down look lifeless in the air.
//!
//! The sim's own height and way are not changed by any of this.

use glam::{Quat, Vec3};

use super::build::{Build, LEFT, Local, RIGHT, World, parted, short};
use crate::act::curve::{Spring, curve};

/// How fast it goes up (metres a second) if it left the floor by a jump.
const JUMPS: f32 = 2.0;
/// How much faster the sim lets a body fall with each second (metres a second).
const FALLS: f32 = 20.32;
/// Where the end of the toes is from the ankle, ahead of it and up (metres).
const TOES: (f32, f32) = (0.27, -0.09);
/// How long its feet hold on to the floor as it jumps (seconds), from when on
/// they let go until they have.
const HOLDS_ON: (f32, f32) = (0.055, 0.125);
/// How much of the height that the sim gives it the hips do not have yet, and
/// how far they sink besides (metres), by the time since it jumped (seconds).
const STAYS: &[(f32, f32)] = &[(0.0, 1.0), (0.055, 0.96), (0.21, 0.0)];
const DIPS: &[(f32, f32)] = &[(0.0, 0.0), (0.045, 0.085), (0.12, 0.0)];
/// How far the heels come up as the feet let go (degrees).
const HEEL: f32 = 46.0;
/// From when to when the legs leave the floor's hold for their way through the
/// air as it only falls (seconds).
const LETS_GO: (f32, f32) = (0.05, 0.22);
/// How long the legs take to come back to the stance or the run once it stands
/// (seconds).
const BACK_S: f32 = 0.10;
/// How long the knees take to give and to come up again (seconds), and how much
/// of its fall they take up as it stands and as it runs on.
const GIVES_S: f32 = 0.47;
const GIVES: (f32, f32) = (0.92, 0.42);
/// The fastest fall that counts (metres a second).
const FALLS_MOST: f32 = 7.5;
/// How far the trunk bows for each metre that the hips are down, and how long it
/// follows (degrees, seconds).
const BOWS: f32 = 62.0;
const BOWS_S: (f32, f32) = (0.24, 0.72);
/// How long the arms take to come up as it leaves the floor with empty hands, and to go
/// down again once it stands (seconds).
const BRACES_S: (f32, f32) = (0.18, 0.50);
/// How far the arms dip and rise (metres) with it, and how they swing back.
const DIPS_ARMS: f32 = 0.30;
const ARMS_S: (f32, f32) = (0.30, 0.55);

/// Where a foot is under its hip as it goes through the air: ahead of it, down
/// from it (shares of how long the leg is), and how far its toes point down
/// (degrees).
type Way = [f32; 3];
/// The ways of the leg that is ahead and of the other one: pushing off, in the
/// middle of the flight, and just before they reach for the floor.
struct Ways {
    ahead: [Way; 3],
    behind: [Way; 3],
}

/// From a stand.
const STANDS: Ways = Ways {
    ahead: [[-0.02, 0.985, 48.0], [0.17, 0.92, 24.0], [0.24, 0.90, 4.0]],
    behind: [
        [-0.20, 0.965, 54.0],
        [-0.17, 0.95, 40.0],
        [-0.20, 0.92, 16.0],
    ],
};
/// From a run.
const STRIDES: Ways = Ways {
    ahead: [[0.30, 0.66, 14.0], [0.52, 0.74, 2.0], [0.46, 0.83, -10.0]],
    behind: [
        [-0.50, 0.85, 62.0],
        [-0.56, 0.72, 58.0],
        [-0.42, 0.74, 44.0],
    ],
};
/// Where in the run the right and the left foot come down on the floor, as shares of the
/// cycle from the right foot furthest ahead. Both feet are off the floor for two thirds
/// of it, and a foot is furthest ahead well before it is down. Going back the cycle runs
/// the other way round.
const DOWN: [f32; 2] = [0.158, 0.662];
const DOWN_BACK: [f32; 2] = [0.325, 0.825];
/// From when to when in it the left leg leads into a leap, and going back the right one.
const LEADS: (f32, f32) = (0.10, 0.60);
const LEADS_BACK: (f32, f32) = (0.39, 0.89);
/// How far through its flight it is at each of these: how fast it still goes up, as a share
/// of how fast it goes at the floor that it left (`Leap::way`).
const PUSHED: f32 = 0.42;
const MIDDLE: f32 = -0.12;
const REACHES: f32 = -0.62;
const REACHED: f32 = -0.97;

/// The leg with the hips over it as it jumps.
#[derive(Debug, Clone, Default)]
pub(super) struct Leap {
    /// How long it has been off the floor (seconds), and none while it stands.
    aloft: Option<f32>,
    /// How fast it left the floor upward (metres a second), and whether that was a
    /// jump.
    from: f32,
    jumps: bool,
    /// How much of a run it left the floor with (0 to 1), and which leg goes ahead.
    runs: f32,
    ahead: usize,
    /// Whether it goes back, its legs turned round.
    back: bool,
    /// How fast it goes up now (metres a second), where in the game it stood last, how
    /// high it is over that place and how far it has gone from there (metres, in its own
    /// space).
    rises: f32,
    left: Vec3,
    high: f32,
    gone: Vec3,
    /// Where its feet stood last, from the model's middle.
    stood: [Option<World>; 2],
    /// How far its legs are the leap's (0 to 1).
    share: f32,
    /// How far its hips are down (metres) as it lands, how far its trunk bows
    /// (degrees) and how far its arms dip (metres).
    gives: Spring<f32>,
    bows: Spring<f32>,
    arms: Spring<f32>,
    /// How far empty hands are up (0 to 1).
    braces: Spring<f32>,
}

/// What the leap goes by in a frame.
#[derive(Debug, Clone, Copy)]
pub(super) struct Air {
    pub grounded: bool,
    /// Its own moves show: it does not roll, kick or lie on the floor.
    pub free: bool,
    /// Where it is in the game (metres), and the turn from the game's space to its own.
    pub place: Vec3,
    pub to_own: Quat,
    /// How it moves in its own space (metres a second).
    pub velocity: Vec3,
    /// How much of a run it has (0 to 1), whether it goes back, and how far through
    /// its stride it is.
    pub runs: f32,
    pub back: bool,
    pub phase: f32,
}

fn smooth(from: f32, to: f32, at: f32) -> f32 {
    let t = ((at - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl Leap {
    /// Goes on by `dt` seconds. Gives back whether it landed in this frame.
    pub fn step(&mut self, air: Air, dt: f32) -> bool {
        let mut lands = false;
        if air.grounded || !air.free {
            let aloft = self.aloft.take().unwrap_or(0.0);
            if aloft > LETS_GO.0 && air.free {
                lands = true;
                let fell = (-self.rises).clamp(0.0, FALLS_MOST);
                let gives = GIVES.0 + (GIVES.1 - GIVES.0) * self.runs;
                self.gives.speed += fell * gives;
            }
            self.share = (self.share - dt / BACK_S).max(0.0);
            self.left = air.place;
            (self.high, self.gone) = (0.0, Vec3::ZERO);
        } else {
            let first = self.aloft.is_none();
            if first {
                self.from = air.velocity.z.max(0.0);
                self.jumps = air.velocity.z > JUMPS;
                self.runs = air.runs.clamp(0.0, 1.0);
                self.back = air.back;
                // It pushes off with the leg that stands, and the other one goes
                // ahead. The one that is ahead already stays there.
                let leads = |from: f32, to: f32| (from..to).contains(&air.phase);
                let right = if air.back {
                    leads(LEADS_BACK.0, LEADS_BACK.1)
                } else {
                    !leads(LEADS.0, LEADS.1)
                };
                self.ahead = if self.runs < 0.3 || !right {
                    LEFT
                } else {
                    RIGHT
                };
            }
            let aloft = self.aloft.unwrap_or(0.0) + dt;
            self.aloft = Some(aloft);
            self.rises = air.velocity.z;
            // The sim says how high it is. Added up from its speed in each picture that
            // was up to 19 cm off, and the feet stood in the floor as it took off.
            let from = air.to_own * (air.place - self.left);
            (self.high, self.gone) = (from.z, from.with_z(0.0));
            self.share = if self.jumps {
                1.0
            } else {
                smooth(LETS_GO.0, LETS_GO.1, aloft)
            };
        }
        self.gives.follow(0.0, GIVES_S, dt);
        let aloft = self
            .aloft
            .is_some_and(|aloft| self.jumps || aloft > LETS_GO.0);
        let time = if aloft { BRACES_S.0 } else { BRACES_S.1 };
        self.braces.follow(f32::from(aloft), time, dt);
        let down = self.gives.at.max(0.0) + self.dips();
        self.bows.swing(down * BOWS, BOWS_S, dt);
        // The arms are slower than the trunk that they hang on.
        let pulled = if self.aloft.is_some() && self.jumps {
            smooth(0.05, 0.16, self.aloft.unwrap_or(0.0))
                * (self.rises / self.from.max(1.0)).max(0.0)
        } else {
            0.0
        };
        self.arms.swing(
            self.gives.at.max(0.0) * DIPS_ARMS + pulled * 0.05,
            ARMS_S,
            dt,
        );
        lands
    }

    /// The feet as the pose without the leap has them while it stands on the floor.
    pub fn stands(&mut self, build: &Build, pose: &[Local]) {
        if self.aloft.is_none() {
            let worlds = build.worlds(pose);
            self.stood = [RIGHT, LEFT].map(|side| Some(worlds[build.legs[side].foot]));
        }
    }

    /// Whether it is in the air, or its legs still come back from there.
    pub fn leaps(&self) -> bool {
        self.aloft.is_some() || self.share > 1e-3
    }

    /// Whether anything of it shows.
    pub fn shows(&self) -> bool {
        self.aloft.is_some() || self.share > 1e-3 || self.gives.at.abs() > 1e-3
    }

    /// How far through its stride it comes down on the leg that is ahead, while it
    /// is in the air from a run.
    pub fn comes_down_at(&self) -> Option<f32> {
        self.aloft.filter(|_| self.runs > 0.3)?;
        let comes = if self.back { DOWN_BACK } else { DOWN };
        let after = if self.back { -0.01 } else { 0.01 };
        Some(comes[self.ahead] + after)
    }

    /// How far through its flight it is: 1 as it leaves the floor, 0 at the top, and -1 as it
    /// comes back to the height of that floor. A Force jump comes down faster than it went up,
    /// so its speed alone does not tell that. The feet stood ready 1.1 m over the floor.
    fn way(&self) -> f32 {
        let at_floor = self.rises.powi(2) + 2.0 * FALLS * self.high;
        self.rises / at_floor.max(9.0).sqrt()
    }

    /// How far the hips dip as it takes off (metres).
    fn dips(&self) -> f32 {
        let aloft = self.aloft.filter(|_| self.jumps);
        aloft.map_or(0.0, |aloft| curve(DIPS, aloft))
    }

    /// How far empty hands are up as it is in the air (0 to 1).
    pub fn braces(&self) -> f32 {
        self.braces.at.clamp(0.0, 1.0)
    }

    /// How far the trunk bows (degrees), and how far the arms dip (metres).
    pub fn upper(&self) -> (f32, f32) {
        (self.bows.at, self.arms.at)
    }

    /// Lays the leap over the hips and the legs of `pose`.
    pub fn lay(&self, build: &Build, pose: &mut [Local]) {
        if !self.shows() {
            return;
        }
        let under = build.worlds(pose);
        let feet = [RIGHT, LEFT].map(|side| under[build.legs[side].foot]);
        // The hips stay behind the sim's height as it takes off, and sink as it
        // lands.
        let late = self.aloft.filter(|_| self.jumps);
        let late = late.map_or(0.0, |aloft| curve(STAYS, aloft) * self.high.max(0.0));
        let down = late + self.dips() + self.gives.at.max(0.0);
        // The hips go back over the feet as the knees bend.
        let to = Vec3::new(0.0, -0.18 * (self.gives.at.max(0.0) + self.dips()), -down);
        let above = build.above(&under, build.root);
        pose[build.root].0 += above.inverse() * to;
        let worlds = build.worlds(pose);
        let up = self.way();
        for side in [RIGHT, LEFT] {
            let leg = build.legs[side];
            let hip = worlds[leg.thigh].0;
            let mut goal = feet[side];
            if self.share > 1e-3 {
                let mix = |ways: &Ways| {
                    let ways = if side == self.ahead {
                        &ways.ahead
                    } else {
                        &ways.behind
                    };
                    let [pushed, middle, reaches] = ways;
                    let first = smooth(PUSHED, MIDDLE, up);
                    let then = smooth(MIDDLE, REACHES, up);
                    let of = |k: usize| {
                        let on = pushed[k] + (middle[k] - pushed[k]) * first;
                        on + (reaches[k] - on) * then
                    };
                    [of(0), of(1), of(2)]
                };
                let (stands, strides) = (mix(&STANDS), mix(&STRIDES));
                let runs = smooth(0.0, 1.0, self.runs);
                let [ahead, below, toes] =
                    std::array::from_fn(|k| stands[k] + (strides[k] - stands[k]) * runs);
                let long = leg.long;
                let ahead = if self.back { -ahead } else { ahead };
                // The feet keep some of the width that they stand with.
                let wide = (feet[side].0.x - hip.x) * 0.55;
                let place = hip + Vec3::new(wide, ahead * long, -below * long);
                let points = parted(feet[side].1).1 * Quat::from_rotation_x(-toes.to_radians());
                let mut air = (place, points);
                // It reaches for the places where the pose under it stands. Below the
                // floor that it left, nothing says where the next one is.
                let below = smooth(0.15, 0.60, -self.high);
                let reach = smooth(REACHES, REACHED, up) * (1.0 - 0.6 * below);
                air = between(air, feet[side], reach);
                // The feet hold on to the floor at first, and the heels rise.
                if let (Some(aloft), true, Some(stood)) = (self.aloft, self.jumps, self.stood[side])
                {
                    let holds = 1.0 - smooth(HOLDS_ON.0, HOLDS_ON.1, aloft);
                    let heel = smooth(0.02, HOLDS_ON.1, aloft);
                    let place = stood.0 - self.gone - Vec3::Z * self.high;
                    // The heel comes up round the ball of the foot.
                    let flat = parted(stood.1).1;
                    let raised = flat * Quat::from_rotation_x((-HEEL * heel).to_radians());
                    let held = (place + flat * leg.ball - raised * leg.ball, raised);
                    air = between(air, held, holds);
                }
                goal = between(goal, air, self.share);
                // The toes stay over the floor that it leaves. The hips are still low as the
                // heels come up, and the toes went up to 16 cm into the floor.
                if self.aloft.is_some() && self.high > 0.0 {
                    let toes = goal.0 + goal.1 * Vec3::new(0.0, TOES.0, TOES.1);
                    goal.0.z += (-self.high - toes.z).max(0.0);
                }
            }
            build.step_to(pose, side, goal);
        }
    }
}

fn between(a: World, b: World, share: f32) -> World {
    (a.0.lerp(b.0, share), short(a.1, b.1, share))
}
