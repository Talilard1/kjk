//! Feet that stay where they stand. A foot leaves the floor only to take a
//! step: when the place it should stand in has moved away from under it,
//! one foot at a time.

use glam::{Quat, Vec3};

use super::skel::smooth;

/// How far ahead of its ankle a foot's ball is, and how far behind it the
/// heel (metres).
pub const BALL_M: f32 = 0.13;
const HEEL_M: f32 = 0.05;
/// How high an ankle stands over the sole in JA's skeleton (metres).
const ANKLE_M: f32 = 0.111;

/// Where a body stands in the world: its place (metres) and the way it
/// looks (degrees, to the left above 0).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Stood {
    pub at: Vec3,
    pub yaw: f32,
}

impl Stood {
    fn out(&self, p: Vec3) -> Vec3 {
        self.at + Quat::from_rotation_z(self.yaw.to_radians()) * p
    }
    fn into(&self, p: Vec3) -> Vec3 {
        Quat::from_rotation_z(-self.yaw.to_radians()) * (p - self.at)
    }
}

/// A foot on or over the floor, in the body's space.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Sole {
    /// The ankle's place over the floor. Its height is how far the foot is
    /// lifted.
    pub at: Vec3,
    /// Which way the toes point, to the left of ahead (degrees).
    pub toes: f32,
}

/// The foot whose ankle is at `place` and which is turned by `turn`: where its
/// sole is, and how far its heel is lifted (degrees). `ankle` the other way
/// round, for a foot that does not tip to a side.
pub fn sole((place, turn): (Vec3, Quat)) -> (Sole, f32) {
    // The heel of a leg that trails in a run goes up past the toes, so the
    // foot's side tells which way it points.
    let side = turn * Vec3::X;
    let toes = side.y.atan2(side.x);
    let ahead = Quat::from_rotation_z(-toes) * (turn * Vec3::Y);
    let heel = (-ahead.z).atan2(ahead.y).to_degrees();
    let at = |at: Vec3| Sole {
        at,
        toes: toes.to_degrees(),
    };
    let (from, _) = ankle(&at(Vec3::ZERO), heel);
    let from = place - from;
    (at(from.with_z(from.z.max(0.0))), heel)
}

/// Where the ankle is and how the foot is turned, for a foot at `sole` with
/// its heel lifted by `heel` degrees: it turns over its ball, or over its
/// heel with the toes up.
pub fn ankle(sole: &Sole, heel: f32) -> (Vec3, Quat) {
    let toes = Quat::from_rotation_z(sole.toes.to_radians());
    let pitch = Quat::from_rotation_x(-heel.to_radians());
    let pivot = if heel >= 0.0 {
        Vec3::new(0.0, BALL_M, 0.0)
    } else {
        Vec3::new(0.0, -HEEL_M, 0.0)
    };
    let from = Vec3::new(0.0, 0.0, ANKLE_M) - pivot;
    let at = sole.at + toes * (pivot + pitch * from);
    (at, (toes * pitch).normalize())
}

/// How the feet go to where they should stand.
#[derive(Debug, Clone, Copy)]
pub struct Pace {
    /// How much quicker the steps are (0 to 1).
    pub haste: f32,
    /// How fast the body moves over the floor meanwhile (metres a second, in
    /// the world). Its feet land as far ahead of where they should stand as
    /// they are behind it when they lift again.
    pub goes: Vec3,
}

impl Pace {
    /// How far a foot stands ahead of its place, as it lands, for a body that
    /// moves.
    fn leads(&self) -> Vec3 {
        let speed = self.goes.length();
        // The faster it goes, the longer both feet are off the floor.
        let stands = 0.5 - 0.27 * smooth(3.0, 6.0, speed);
        self.goes * step_s(speed * STRIDE_S, self.haste) * stands
    }
}

#[derive(Debug, Clone, Copy)]
struct Step {
    from: Sole,
    /// Where it is going.
    to: Sole,
    /// How far through the step it is (0 to 1), and how long it takes
    /// (seconds).
    through: f32,
    time: f32,
    lift: f32,
    /// How far the foot turns on the way in all (degrees). It keeps to the
    /// side it set off to, though a body that spins asks for more than half
    /// a turn by now.
    turns: f32,
    /// How long the foot has been in the air (seconds).
    aloft: f32,
    /// It lands where it was going, though it is asked elsewhere by now.
    late: bool,
}

/// One foot, kept in the world's space.
#[derive(Debug, Clone, Copy, Default)]
struct Foot {
    sole: Sole,
    step: Option<Step>,
    /// How fast it turns on its ball now (degrees a second).
    pivots: f32,
}

/// Both feet, the right one first.
#[derive(Debug, Clone, Copy, Default)]
pub struct Feet {
    feet: [Foot; 2],
    set: bool,
    /// How far the step went that landed in this frame (metres).
    landed: f32,
}

/// How far a foot may be turned from where it should before it steps
/// (degrees), and how far it may stand from there (metres).
const SLACK_DEG: f32 = 16.0;
const SLACK_M: f32 = 0.055;
/// How fast a foot that stands turns on its ball at most (degrees a second).
const PIVOTS: f32 = 260.0;
/// How far from where a step is going the foot is asked to stand before the
/// step turns off there (metres).
const OTHER_M: f32 = 0.10;
/// How fast the end of a step moves with a smaller change (metres a second).
const DRIFTS_M_S: f32 = 1.2;
/// How far through its step a foot must be for the other one to lift, and up
/// to where it still turns off to another place. Later it lands first.
const LIFTS_AT: f32 = 0.72;
const TURNS_OFF: f32 = 0.45;
/// For how long after it has left the floor it still turns off (seconds).
const TURNS_OFF_S: f32 = 0.13;
/// How far a foot is left behind before it lifts whatever the other one does
/// (metres).
const TRAILS_M: f32 = 0.62;
/// How much quicker a foot lands that is asked elsewhere too late.
const LANDS_BY: f32 = 1.7;
/// How far a foot has to go to be one that passes the other (metres).
const PASSES_M: f32 = 0.30;
/// How much of a step goes on at its speed until the foot is down.
const LANDS_HARD: f32 = 0.6;
/// About how long a foot stands between two steps of a body that moves
/// (seconds).
const STRIDE_S: f32 = 0.2;
/// How long a step takes: a short one, and more for each metre (seconds).
const STEP_S: (f32, f32) = (0.15, 0.16);
/// How high a step lifts the foot: a short one, and more for each metre.
const LIFT_M: (f32, f32) = (0.022, 0.045);

/// How long a step of `far` metres takes (seconds).
fn step_s(far: f32, haste: f32) -> f32 {
    (STEP_S.0 + STEP_S.1 * far.min(1.0)) * (1.0 - 0.35 * haste)
}

fn round(angle: f32) -> f32 {
    (angle + 180.0).rem_euclid(360.0) - 180.0
}

impl Feet {
    /// Takes the feet as they are drawn by something else (a run, a roll),
    /// so the next step starts from there.
    pub fn take(&mut self, soles: [Sole; 2], stood: &Stood) {
        for (foot, sole) in self.feet.iter_mut().zip(soles) {
            *foot = Foot {
                sole: Sole {
                    at: stood.out(sole.at),
                    toes: sole.toes + stood.yaw,
                },
                step: None,
                pivots: 0.0,
            };
        }
        self.set = true;
    }

    /// One frame: where each foot is while they should stand at `want`.
    pub fn stand(&mut self, want: [Sole; 2], stood: &Stood, pace: &Pace, dt: f32) -> [Sole; 2] {
        if !self.set {
            self.take(want, stood);
        }
        self.landed = 0.0;
        let goals = want.map(|sole| Sole {
            at: stood.out(sole.at * Vec3::new(1.0, 1.0, 0.0)),
            toes: sole.toes + stood.yaw,
        });
        // How badly each foot stands (1 and above is time to step), and how
        // far ahead it has to go.
        let feet = self.feet;
        let leads = pace.leads();
        let worse = [0, 1].map(|side: usize| {
            let (foot, goal) = (&feet[side].sole, &goals[side]);
            // Under a body that moves, a foot goes back from as far ahead to
            // as far behind before it steps.
            let mut away = (goal.at - foot.at) * Vec3::new(1.0, 1.0, 0.0);
            if let Some(way) = leads.try_normalize() {
                let along = away.dot(way);
                away -= way * along.clamp(-leads.length(), leads.length());
            }
            let away = away.length() / SLACK_M;
            away.max(round(goal.toes - foot.toes).abs() / SLACK_DEG)
        });
        // Where a step that takes `seconds` more has to land.
        let lands = |side: usize, seconds: f32| Sole {
            at: goals[side].at + pace.goes * seconds + leads,
            ..goals[side]
        };
        let ahead = [0, 1]
            .map(|side: usize| stood.into(goals[side].at).y - stood.into(feet[side].sole.at).y);
        // A foot left in the air has to come down.
        let hangs = [0, 1].map(|side: usize| {
            feet[side].step.is_none() && feet[side].sole.at.z - goals[side].at.z > 0.02
        });
        // Where the two change places, one is the first to go.
        let both = worse[0] >= 1.0 && worse[1] >= 1.0;
        let far = ahead[0].abs().min(ahead[1].abs()) > PASSES_M && ahead[0] * ahead[1] < 0.0;
        let first = if both && far {
            usize::from(ahead[1] > ahead[0])
        } else {
            usize::from(worse[1] > worse[0])
        };
        for side in [first, 1 - first] {
            let other = self.feet[1 - side].step.map_or(1.0, |step| step.through);
            let waits = both && far && side != first && self.feet[first].step.is_none();
            let foot = &mut self.feet[side];
            foot.pivots = 0.0;
            // The other foot must be well on its way down before this one
            // lifts.
            // One that is left far behind cannot wait.
            let trails = (goals[side].at - foot.sole.at).truncate().length() > TRAILS_M;
            let may = other >= LIFTS_AT && !waits || trails && pace.goes.length() > 1.0;
            if foot.step.is_none() && (worse[side] >= 1.0 && may || hangs[side]) {
                let far = (goals[side].at - foot.sole.at).truncate().length();
                let far = far + leads.length() * 3.0;
                let time = step_s(far, pace.haste);
                foot.step = Some(Step {
                    from: foot.sole,
                    to: lands(side, time),
                    through: 0.0,
                    time,
                    lift: LIFT_M.0 + LIFT_M.1 * far.min(0.7),
                    turns: round(goals[side].toes - foot.sole.toes),
                    aloft: 0.0,
                    late: false,
                });
            }
            // A foot that is asked elsewhere on its way there turns off from
            // where it is. If it is almost there, or the other one has to go
            // first, it lands where it was going.
            if let Some(step) = &mut foot.step {
                let goal = lands(side, (1.0 - step.through) * step.time);
                let left = (goal.at - foot.sole.at).truncate().length();
                if (goal.at - step.to.at).truncate().length() > OTHER_M {
                    let early = step.through < TURNS_OFF && step.aloft < TURNS_OFF_S;
                    if early && !waits && !step.late {
                        *step = Step {
                            from: foot.sole,
                            to: goal,
                            through: 0.0,
                            time: step_s(left, pace.haste),
                            lift: (LIFT_M.0 + LIFT_M.1 * left.min(0.7) - foot.sole.at.z).max(0.0),
                            turns: round(goal.toes - foot.sole.toes),
                            aloft: step.aloft,
                            late: false,
                        };
                    } else if !step.late {
                        step.late = true;
                        step.time /= LANDS_BY;
                    }
                }
            }
            // One that stands turns on its ball after the body.
            if foot.step.is_none() {
                let off = round(goals[side].toes - foot.sole.toes);
                let by = off.clamp(-PIVOTS * dt, PIVOTS * dt);
                if by.abs() > 1e-3 {
                    let ball = |toes: f32| {
                        Quat::from_rotation_z(toes.to_radians()) * Vec3::new(0.0, BALL_M, 0.0)
                    };
                    let toes = foot.sole.toes + by;
                    foot.sole.at += ball(foot.sole.toes) - ball(toes);
                    foot.sole.toes = toes;
                    foot.pivots = by.abs() / dt.max(1e-4);
                }
            }
            if let Some(step) = &mut foot.step {
                step.aloft += dt;
                step.through += dt / step.time.max(1e-3);
                let through = step.through.min(1.0);
                // It sets off softly and lands while it still goes, so that
                // the floor stops it.
                let moved = smooth(0.0, 1.0, through) * (1.0 - LANDS_HARD)
                    + through.powf(1.35) * LANDS_HARD;
                if !step.late {
                    let goal = lands(side, (1.0 - through) * step.time);
                    let drift = (goal.at - step.to.at).clamp_length_max(DRIFTS_M_S * dt);
                    step.to = Sole {
                        at: step.to.at + drift,
                        toes: goals[side].toes,
                    };
                }
                let goal = step.to;
                step.turns += round(goal.toes - step.from.toes - step.turns);
                let mut at = step.from.at.lerp(goal.at, moved);
                // Up quickly, down softly.
                let arc = (std::f32::consts::PI * through.powf(0.8)).sin().max(0.0);
                let from = (step.from.at.z - goal.at.z).max(0.0) * (1.0 - moved);
                at.z = goal.at.z + from + step.lift * arc;
                foot.sole = Sole {
                    at,
                    toes: step.from.toes + step.turns * moved,
                };
                if through >= 1.0 {
                    let far = (goal.at - step.from.at).truncate().length();
                    foot.sole.at.z = goal.at.z;
                    foot.step = None;
                    self.landed = self.landed.max(far);
                }
            }
        }
        self.feet.map(|foot| Sole {
            at: stood.into(foot.sole.at),
            toes: foot.sole.toes - stood.yaw,
        })
    }

    /// How fast each foot that stands turns on its ball now (degrees a
    /// second).
    pub fn pivots(&self) -> [f32; 2] {
        self.feet.map(|foot| foot.pivots)
    }

    /// How far the step went that landed in the last frame (metres), 0 with
    /// none.
    pub fn landed(&self) -> f32 {
        self.landed
    }
}
