//! What kjk adds to KOTOR 2's two animations of Force Crush, the caster's and the
//! victim's.
//!
//! Both animations last two seconds. Their joints are turned further on top of them. A player's
//! cast lasts 0.65 seconds longer (`Moment`). Both animations go slower for that while the
//! victim rises and resists. The fist, the slam and all that follows are as fast as before.
//!
//! - **The caster** winds up, thrusts the hand out and overshoots a little. It then lifts
//!   the victim and squeezes. The arm and the trunk tremble more and more, the fingers bend
//!   like claws, the shoulder comes up and the knees give. It looks at its victim all the
//!   time. Then the hand snaps to a fist and the arm is pulled down with the weight of the
//!   whole trunk. The body settles after that. Its feet stay on the floor.
//! - **The victim** is caught, and its arms and legs are pulled apart as it is lifted. Then
//!   the Force wrings it backwards, with both legs bent to one side. It resists, so that takes
//!   five squeezes. Each of them pulls it further up, and after each of them it pushes back a
//!   little and shakes. When the fist closes its body snaps forward and twists, and the same
//!   movement slams it down onto its feet. It stops dead there, and the stop breaks its legs.
//!   Then it is a ragdoll.
//!
//! Nothing here comes from the files of either game.

use glam::{Quat, Vec3};

/// The joints that are turned. `usize` is 0 for the left one and 1 for the right one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Joint {
    /// The whole body, about the hips.
    Hips,
    Waist,
    Chest,
    Head,
    Collar(usize),
    Shoulder(usize),
    /// The lower half of the upper arm, which KOTOR turns about the arm's own line.
    UpperArm(usize),
    Elbow(usize),
    Wrist(usize),
    /// Where a weapon hangs in the hand. An animation turns it in the hand too.
    Weapon(usize),
    Thigh(usize),
    Knee(usize),
    Ankle(usize),
    /// A finger's lower and upper joint, from the first finger (0) to the little one (3).
    Finger(usize, usize),
    FingerTip(usize, usize),
}

impl Joint {
    /// The nodes of KOTOR's bodies that are this joint, the first one that a body has.
    pub fn names(self) -> [&'static str; 2] {
        let sided = |side: usize, names: [&'static str; 2]| [names[side.min(1)]; 2];
        match self {
            Joint::Hips => ["rootdummy"; 2],
            Joint::Waist => ["torso_g"; 2],
            Joint::Chest => ["torsoupr_g"; 2],
            Joint::Head => ["neck_g", "headhook"],
            Joint::Collar(side) => sided(side, ["lcollar_g", "rcollar_g"]),
            Joint::Shoulder(side) => sided(side, ["lbicep_g", "rbicep_g"]),
            Joint::UpperArm(side) => sided(side, ["lbicepl_g", "rbicepl_g"]),
            Joint::Elbow(side) => sided(side, ["lforearm_g", "rforearm_g"]),
            Joint::Wrist(side) => sided(side, ["lhand_g", "rhand_g"]),
            Joint::Weapon(side) => sided(side, ["lhand", "rhand"]),
            Joint::Thigh(side) => sided(side, ["lthigh_g", "rthigh_g"]),
            Joint::Knee(side) => sided(side, ["lshin_g", "rshin_g"]),
            Joint::Ankle(side) => sided(side, ["lfoot_g", "rfoot_g"]),
            Joint::Finger(side, finger) => {
                let left = ["lafngrb_g", "lbfngrb_g", "lcfngrb_g", "ldfngrb_g"];
                let right = ["rafngrb_g", "rbfngrb_g", "rcfngrb_g", "rdfngrb_g"];
                sided(side, [left[finger.min(3)], right[finger.min(3)]])
            }
            Joint::FingerTip(side, finger) => {
                let left = ["lafngrt_g", "lbfngrt_g", "lcfngrt_g", "ldfngrt_g"];
                let right = ["rafngrt_g", "rbfngrt_g", "rcfngrt_g", "rdfngrt_g"];
                sided(side, [left[finger.min(3)], right[finger.min(3)]])
            }
        }
    }
}

/// A body of KOTOR's, in the space of its model: +X to its right, +Y ahead of it and +Z up
/// (metres).
pub trait Body {
    /// Where a joint is. None for a body without it.
    fn at(&self, joint: Joint) -> Option<Vec3>;
    /// How a joint is turned from how it is at rest, where the body stands upright and looks
    /// ahead.
    fn turned(&self, joint: Joint) -> Option<Quat>;
    /// Turns a joint, and all that hangs on it, about where it is.
    fn turn(&mut self, joint: Joint, turn: Quat);
    /// Moves the whole body.
    fn shift(&mut self, by: Vec3);
}

/// How long either animation is (seconds).
pub const LASTS_S: f32 = 2.0;
/// When the caster's fist closes and its arm goes down, which is when the victim is crushed.
/// The script of the power does its damage 1.64 s after the cast.
pub const FIST_S: f32 = 1.57;
/// How much longer the victim of a player rises and resists than in KOTOR 2's animations
/// (seconds). The rules cast for as much longer (`force.crush.longer_ms`). In KOTOR 2
/// the victim rises too shortly for all that it goes through here.
pub const LONGER_S: f32 = 0.65;
/// The part of the animations that goes slower for that (seconds of the animation).
const SLOWER_S: [f32; 2] = [0.66, 1.46];
/// When the victim is squeezed before the fist closes (seconds since the cast), how much further
/// each squeeze wrings it, and how much of that it wins back (shares). The first ones are those
/// of a cast that is as long as KOTOR 2's animations.
const SQUEEZES: [&[(f32, f32, f32)]; 2] = [
    &[(0.94, 0.34, 0.08), (1.16, 0.30, 0.08), (1.38, 0.30, 0.06)],
    &[
        (1.17, 0.22, 0.08),
        (1.40, 0.22, 0.08),
        (1.62, 0.22, 0.08),
        (1.83, 0.20, 0.06),
        (2.03, 0.20, 0.04),
    ],
];
/// From when to when the fingers of KOTOR 2's animation close (seconds). They are spread as
/// the hand reaches out, bend like claws as the palm turns to the caster, and make a fist
/// before the victim breaks.
const CLOSES_S: [f32; 2] = [1.22, 1.50];
/// From when to when they snap shut here (seconds, `fingers_at`), and how much of their way they
/// come before that (a share).
const SNAPS_SHUT_S: [f32; 2] = [FIST_S - 0.015, FIST_S + 0.045];
const GIVES: f32 = 0.3;
/// How long the caster's left hand is as the animation has it (seconds). After that the
/// animation opens the hand and lets go of the pose, which is not over yet.
pub const HOLDS_S: f32 = 1.92;
/// How much more the fingers are bent like claws before they close, and how much more or less
/// each one, from the first finger to the little one (degrees at each joint). The middle finger
/// of the animation closes later than the ones beside it and would stand up alone.
const CLAW: f32 = 10.0;
const CLAWS: [f32; 4] = [2.0, 14.0, 2.0, -4.0];
/// How far each finger trembles at most (degrees at each joint).
const FINGERS_TREMBLE: f32 = 6.5;
/// How much tighter the fist is as the arm goes down (degrees at each joint).
const TIGHTER: f32 = 6.0;
/// When the victim is thrown down (seconds): its body snaps and flies to the ground in one
/// movement, as the caster's arm goes down.
const SLAMS_S: f32 = FIST_S - 0.01;
/// How fast its speed grows then (m/s²), and how fast it falls at most (m/s).
const SLAMS_M_S2: f32 = 600.0;
const FALLS_M_S: f32 = 30.0;
/// When its feet hit the ground, still doubled over and twisted. It stops dead there. The stop
/// breaks both legs until `BREAKS_S`, and the hips drop by `BREAKS_M` for that (metres).
pub const LANDS_S: f32 = 1.655;
const BREAKS_S: f32 = LANDS_S + 0.04;
const BREAKS_M: f32 = 0.30;
/// From when on it is a ragdoll with broken legs (`ragdoll::World::drop_broken`). It stays on its
/// feet for a tenth of a second before that, so that the stop can be seen.
pub const LIMP_S: f32 = 1.80;

/// A moment of a cast.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Moment {
    /// How long ago the cast began (seconds).
    pub since: f32,
    /// How much longer the cast is than KOTOR 2's animations (seconds). That is `LONGER_S` for a
    /// player's cast, and nothing where the game's own rules cast.
    pub longer: f32,
    /// How much of its extra height the victim has room for (0 to 1).
    pub room: f32,
}

impl Moment {
    /// The moment of KOTOR 2's animations that both bodies show then (seconds). Every time in
    /// this file is one of them, except where it says so.
    ///
    /// The animations slow down over the first fifth of the time between the two of `SLOWER_S`
    /// and get faster again over the last one.
    pub fn clip(self) -> f32 {
        let [from, to] = SLOWER_S;
        let share = ((self.since - from) / (to - from + self.longer)).clamp(0.0, 1.0);
        let slows = |share: f32| {
            let into = (share / 0.2).min(1.0);
            0.2 * into.powi(3) * (1.0 - into / 2.0) + (share - 0.2).max(0.0)
        };
        let slowed = if share < 0.5 {
            slows(share)
        } else {
            0.8 - slows(1.0 - share)
        };
        self.since - self.longer * slowed / 0.8
    }

    /// The same cast at the moment `clip` of the animations, which is one after the fist closes.
    /// The two are only a time apart then.
    pub fn since_of(self, clip: f32) -> f32 {
        clip + self.longer
    }

    /// The squeezes of this cast (`SQUEEZES`).
    fn squeezes(self) -> &'static [(f32, f32, f32)] {
        SQUEEZES[usize::from(self.longer > 0.0)]
    }
}

/// How much of its animation a victim shows `at` seconds into it (0 to 1). It stands as it did
/// until the caster's hand reaches out for it. KOTOR 2's victim begins to go down at once,
/// 0.4 seconds before the hand is there.
pub fn catches(at: f32) -> f32 {
    rises(at, 0.14, 0.42)
}

/// Where the hand takes a weapon that hangs at the right hip, from the joint of the thigh as
/// the hips are turned (metres): out to the right, ahead and up.
const AT_THE_HIP: Vec3 = Vec3::new(0.12, 0.03, 0.02);
/// The way that the blade of a lightsaber runs out of the right hand of a body at rest.
const BLADE_RUNS: Vec3 = Vec3::new(0.309, 0.919, 0.246);
/// Where that blade is while the left hand does the work. The wrist bends until the blade
/// points this far off the way of the forearm (degrees), and it bends by the second number at
/// most. The blade then goes on where the arm ends, back and away from the caster. Held up, it
/// covered the caster's own head and hand and the victim for the player's camera, which looks
/// from behind.
const BLADE_OFF: [f32; 2] = [8.0, 50.0];
/// How far the forearm rolls for that (degrees), so that the blade is on its outer side and
/// not over it, and from when to when.
const BLADE_ROLLS: f32 = -58.0;
const BLADE_ROLLS_S: [f32; 4] = [0.36, 0.72, 1.08, 1.38];
/// How far to the left of its victim the caster's face points (degrees). It is a little to
/// the right, where its chest is turned to, so that the neck is not turned as far.
const LOOKS_ASIDE: f32 = -5.0;

/// From 0 at `from` to 1 at `to`, without a jerk at either end.
fn rises(at: f32, from: f32, to: f32) -> f32 {
    let share = ((at - from) / (to - from)).clamp(0.0, 1.0);
    share * share * (3.0 - 2.0 * share)
}

/// A blow at `from` that a body rings on after: 1 shortly after it, then back and forth,
/// `hertz` times a second, and gone after about three times `fades` seconds.
fn rings(at: f32, from: f32, hertz: f32, fades: f32) -> f32 {
    let since = at - from;
    if since <= 0.0 {
        return 0.0;
    }
    let starts = (since / 0.045).min(1.0);
    let turns = std::f32::consts::TAU * hertz * (since - 0.045).max(0.0);
    starts * (-(since - 0.045).max(0.0) / fades).exp() * turns.cos()
}

/// A tremble of about one either way, uneven, for the limb `limb`.
fn trembles(at: f32, limb: f32) -> f32 {
    let wave = |hertz: f32, late: f32| (std::f32::consts::TAU * hertz * at + late * limb).sin();
    0.55 * wave(9.3, 1.7) + 0.3 * wave(13.1, 4.1) + 0.15 * wave(17.9, 2.3)
}

fn turn(axis: Vec3, degrees: f32) -> Quat {
    Quat::from_axis_angle(axis, degrees.to_radians())
}

/// Turns about the body's own axes: `bows` leans it forward, `tilts` to its right, `twists`
/// turns it to its left (degrees).
fn lean(bows: f32, tilts: f32, twists: f32) -> Quat {
    turn(Vec3::Z, twists) * turn(Vec3::Y, tilts) * turn(Vec3::X, -bows)
}

/// Bends the joint `middle` of a limb from `top` to `end` by `degrees` more, in the plane
/// that the limb is bent in already. A straight limb bends toward `toward`.
fn bends(body: &mut impl Body, [top, middle, end]: [Joint; 3], degrees: f32, toward: Vec3) {
    let (Some(a), Some(b), Some(c)) = (body.at(top), body.at(middle), body.at(end)) else {
        return;
    };
    let (upper, lower) = ((b - a).normalize_or_zero(), (c - b).normalize_or_zero());
    let bent = upper.cross(lower) + upper.cross(toward.normalize_or_zero()) * 0.12;
    if let Some(axis) = bent.try_normalize() {
        body.turn(middle, turn(axis, degrees));
    }
}

/// Swings the limb that begins at `top` toward `way` by `degrees`.
fn swings(body: &mut impl Body, [top, next]: [Joint; 2], way: Vec3, degrees: f32) {
    let (Some(a), Some(b)) = (body.at(top), body.at(next)) else {
        return;
    };
    if let Some(axis) = (b - a).cross(way).try_normalize() {
        body.turn(top, turn(axis, degrees));
    }
}

/// Turns the limb that begins at `top` toward pointing `way`, `share` (0 to 1) of the way.
fn points(body: &mut impl Body, [top, next]: [Joint; 2], way: Vec3, share: f32) {
    let (Some(a), Some(b)) = (body.at(top), body.at(next)) else {
        return;
    };
    let (now, way) = ((b - a).normalize_or_zero(), way.normalize_or_zero());
    if share > 0.0 && now != Vec3::ZERO && way != Vec3::ZERO {
        let whole = Quat::from_rotation_arc(now, way);
        body.turn(top, Quat::IDENTITY.slerp(whole, share.min(1.0)));
    }
}

/// Turns `joint` toward being turned as `wanted` from how it is at rest, `share` (0 to 1) of
/// the way.
fn faces(body: &mut impl Body, joint: Joint, wanted: Quat, share: f32) {
    if let Some(now) = body.turned(joint).filter(|_| share > 0.0) {
        let whole = (wanted * now.inverse()).normalize();
        let whole = if whole.w < 0.0 { -whole } else { whole };
        body.turn(joint, Quat::IDENTITY.slerp(whole, share.min(1.0)));
    }
}

/// Turns a limb so that its middle joint bends as an elbow or a knee does: about one axis
/// only, toward `toward` where the body stands at rest, and by `most` degrees at most. The
/// upper part points where it did and turns about itself for that, `share` (0 to 1) of the
/// way. The lower part points where it did, or as near to it as it can.
///
/// The elbows and knees of a ragdoll bend only so. A limb that was bent another way was thrown
/// open in the first moment of its fall.
fn hinged(
    body: &mut impl Body,
    [top, middle, end]: [Joint; 3],
    (toward, most): (Vec3, f32),
    share: f32,
) {
    let (Some(a), Some(b), Some(c)) = (body.at(top), body.at(middle), body.at(end)) else {
        return;
    };
    let (Some(upper), Some(lower)) = (body.turned(top), body.turned(middle)) else {
        return;
    };
    let (along, beyond) = ((b - a).normalize_or_zero(), (c - b).normalize_or_zero());
    let Some(bent) = along.cross(beyond).try_normalize().filter(|_| share > 0.0) else {
        return;
    };
    let rest = lower.inverse() * beyond;
    let axis = rest.cross(toward).normalize_or_zero();
    let has = (upper * axis).reject_from(along);
    let about = has.cross(bent).dot(along).atan2(has.dot(bent));
    let upper = Quat::from_axis_angle(along, about) * upper;
    let axis = (upper * axis).normalize_or(bent);
    let from = (upper * rest).reject_from(axis);
    let to = beyond.reject_from(axis);
    let bends = from.cross(to).dot(axis).atan2(from.dot(to));
    let bends = bends.clamp(0.0, most.to_radians());
    let lower = Quat::from_axis_angle(axis, bends) * upper;
    faces(body, top, upper, share);
    faces(body, middle, lower, share);
    points(body, [middle, end], lower * rest, 1.0);
}

/// Bends a limb so that its end is at `place`, in the plane that it is bent in already. A
/// straight one bends the way a knee does. False for a limb that a body does not have.
fn reaches(body: &mut impl Body, [top, middle, end]: [Joint; 3], place: Vec3) -> bool {
    let (Some(a), Some(b), Some(c)) = (body.at(top), body.at(middle), body.at(end)) else {
        return false;
    };
    let (upper, lower) = (a.distance(b), b.distance(c));
    if upper < 1e-3 || lower < 1e-3 {
        return false;
    }
    let far = (a.distance(place)).clamp((upper - lower).abs() + 1e-3, upper + lower - 1e-3);
    let cos = (upper * upper + lower * lower - far * far) / (2.0 * upper * lower);
    let bent = (a - b)
        .cross(c - b)
        .normalize_or((a - b).cross(-Vec3::Y).normalize_or(Vec3::X));
    let opens = cos.clamp(-1.0, 1.0).acos() - (a - b).angle_between(c - b);
    body.turn(middle, Quat::from_axis_angle(bent, opens));
    points(body, [top, end], place - a, 1.0);
    true
}

/// Bends a leg so that its ankle is at `place`, with the foot turned as `foot` has it.
fn stands(body: &mut impl Body, side: usize, (place, foot): (Vec3, Quat)) {
    let [thigh, knee, ankle] = [Joint::Thigh(side), Joint::Knee(side), Joint::Ankle(side)];
    if reaches(body, [thigh, knee, ankle], place) {
        faces(body, ankle, foot, 1.0);
    }
}

/// Turns a limb about the line from `top` to `end` until its middle joint points toward
/// `way`, `share` (0 to 1) of the way.
fn elbows(body: &mut impl Body, [top, middle, end]: [Joint; 3], way: Vec3, share: f32) {
    let (Some(a), Some(b), Some(c)) = (body.at(top), body.at(middle), body.at(end)) else {
        return;
    };
    let Some(line) = (c - a).try_normalize() else {
        return;
    };
    let (now, way) = ((b - a).reject_from(line), way.reject_from(line));
    if now.length() > 1e-3 && way.length() > 1e-3 {
        let angle = now.cross(way).dot(line).atan2(now.dot(way));
        body.turn(top, Quat::from_axis_angle(line, angle * share));
    }
}

/// Bends the fingers of a hand by `degrees` at each joint, toward the palm. `each` adds to
/// one finger (degrees).
fn curls(body: &mut impl Body, side: usize, degrees: f32, each: impl Fn(usize) -> f32) {
    let (Some(first), Some(last), Some(wrist)) = (
        body.at(Joint::Finger(side, 0)),
        body.at(Joint::Finger(side, 3)),
        body.at(Joint::Wrist(side)),
    ) else {
        return;
    };
    // Across the palm, from the little finger to the first one. The palm of a left hand is
    // on the other side of it than that of a right hand.
    let across = (first - last).normalize_or_zero() * [-1.0, 1.0][side.min(1)];
    if across == Vec3::ZERO || first.distance(wrist) < 1e-4 {
        return;
    }
    for finger in 0..4 {
        let bend = degrees + each(finger);
        body.turn(Joint::Finger(side, finger), turn(across, bend));
        body.turn(Joint::FingerTip(side, finger), turn(across, bend * 0.8));
    }
}

/// What the caster's right hand has to do with a weapon while it casts.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum RightHand {
    /// There is none.
    #[default]
    Free,
    /// It hangs on the belt. The caster takes it once the cast is over, so its hand goes there
    /// in the last quarter of a second.
    Takes,
    /// It is in the hand. The arm stays low and stretched out behind, so that a lit blade is
    /// away from the caster's head.
    Holds,
}

/// Turns the caster's joints `at` seconds into its animation, `weight` (0 to 1) of the way.
/// `weapon` says what its right hand has to do with a weapon.
pub fn caster(body: &mut impl Body, now: Moment, weight: f32, weapon: RightHand) {
    if weight <= 0.0 {
        return;
    }
    let at = now.clip();
    let (left, right) = (0, 1);
    let up = Vec3::Z;
    let feet = [left, right].map(|side| {
        let foot = Joint::Ankle(side);
        Some((body.at(foot)?, body.turned(foot)?))
    });
    let winds = rises(at, 0.02, 0.20) * (1.0 - rises(at, 0.26, 0.44));
    let thrust = rings(at, 0.42, 2.4, 0.15);
    let (strain, jerks) = squeezes(now);
    let slams = slams(at);
    let lands = rings(at, LANDS_S, 2.6, 0.12) * (1.0 - rises(at, 1.86, 2.0));
    let shakes = |limb: f32, most: f32| trembles(now.since, limb) * most * strain * weight;

    let sinks = 0.045 * winds + 0.050 * strain + 0.012 * jerks + 0.085 * slams + 0.015 * lands;
    body.shift(-up * sinks * weight);
    // The feet stay where the animation has them, and are lifted where it slides them along
    // the floor.
    for (side, foot) in feet.into_iter().enumerate() {
        if let Some((place, turned)) = foot {
            stands(body, side, (place + up * steps(side, at) * weight, turned));
        }
    }
    let bows =
        -7.0 * winds + 6.0 * thrust + 4.0 * strain + 2.5 * jerks + 21.0 * slams + 4.0 * lands;
    let twists = -14.0 * winds + 7.0 * thrust - 2.0 * jerks + 9.0 * slams;
    body.turn(
        Joint::Waist,
        lean(bows * 0.45 * weight, 0.0, twists * 0.4 * weight),
    );
    body.turn(
        Joint::Chest,
        lean(
            bows * 0.55 * weight + shakes(1.0, 0.7),
            shakes(2.0, 0.8),
            twists * 0.6 * weight,
        ),
    );
    caster_head(body, now, weight);

    // The arm that is stretched out.
    let shrugs = 11.0 * strain + 3.0 * jerks - 2.0 * slams;
    swings(
        body,
        [Joint::Collar(left), Joint::Shoulder(left)],
        up,
        shrugs * weight,
    );
    let reach = [Joint::Shoulder(left), Joint::Elbow(left)];
    swings(
        body,
        reach,
        up,
        shakes(4.0, 1.8) + (2.5 * jerks - 15.0 * slams) * weight,
    );
    let arm = [
        Joint::Shoulder(left),
        Joint::Elbow(left),
        Joint::Wrist(left),
    ];
    let bent = 9.0 * winds - 6.0 * thrust + 12.0 * strain + 5.0 * jerks - 26.0 * slams;
    bends(body, arm, bent * weight + shakes(5.0, 2.0), up);
    hand(body, now, weight);

    // The other arm strains with it. One with a weapon stays low.
    let holds = f32::from(weapon == RightHand::Holds);
    let back = [Joint::Shoulder(right), Joint::Elbow(right)];
    let drawn = 8.0 * winds + 9.0 * strain + 3.0 * jerks + 12.0 * slams;
    swings(
        body,
        back,
        -Vec3::Y,
        drawn * 0.7 * weight + shakes(12.0, 1.1),
    );
    let arm = [
        Joint::Shoulder(right),
        Joint::Elbow(right),
        Joint::Wrist(right),
    ];
    let bent = (8.0 * strain + 4.0 * jerks) * (1.0 - holds);
    bends(body, arm, bent * weight + shakes(13.0, 1.6), up);
    let laid = rises(at, 0.36, 0.72) * (1.0 - rises(at, 1.84, 2.0));
    let [from, to, back_from, back_to] = BLADE_ROLLS_S;
    let rolled = rises(at, from, to) * (1.0 - rises(at, back_from, back_to));
    lays_blade(body, holds * laid * weight, rolled);
    if weapon == RightHand::Takes {
        takes(body, rises(at, 1.72, 1.96) * weight);
    }
}

/// Lays the blade in the right hand along the way of the forearm, `share` (0 to 1) of the way
/// and `rolled` (0 to 1) to its outer side (`BLADE_OFF`, `BLADE_ROLLS`). The hand stays where
/// it is.
fn lays_blade(body: &mut impl Body, share: f32, rolled: f32) {
    let (elbow, wrist) = (Joint::Elbow(1), Joint::Wrist(1));
    let along = body.at(elbow).zip(body.at(wrist)).map(|(a, b)| b - a);
    let Some(along) = along.and_then(Vec3::try_normalize).filter(|_| share > 0.0) else {
        return;
    };
    let Some(runs) = body
        .turned(Joint::Weapon(1))
        .map(|turned| turned * BLADE_RUNS)
    else {
        return;
    };
    let rolls = BLADE_ROLLS * share * rolled;
    for joint in [elbow, wrist] {
        body.turn(joint, turn(along, rolls * 0.5));
    }
    let runs = turn(along, rolls) * runs;
    if let Some(axis) = runs.cross(along).try_normalize() {
        let [off, most] = BLADE_OFF;
        let bends = (runs.angle_between(along).to_degrees() - off).clamp(0.0, most);
        body.turn(wrist, turn(axis, bends * share));
    }
}

/// Brings the right hand to the weapon that hangs beside the right hip, `share` (0 to 1) of
/// the way, with the elbow behind.
fn takes(body: &mut impl Body, share: f32) {
    let arm = [Joint::Shoulder(1), Joint::Elbow(1), Joint::Wrist(1)];
    let (Some(hip), Some(hips), Some(wrist)) = (
        body.at(Joint::Thigh(1)),
        body.turned(Joint::Hips),
        body.at(arm[2]),
    ) else {
        return;
    };
    if share > 0.0 {
        let place = hip + hips * AT_THE_HIP;
        reaches(body, arm, wrist.lerp(place, share));
        elbows(body, arm, hips * Vec3::new(0.35, -0.90, 0.0), share);
    }
}

/// Turns the caster's head `at` seconds into its animation, `weight` (0 to 1) of the way. It
/// looks at its victim, who goes up and then drops, and it nods as it squeezes. The chest is
/// turned side-on then, so the head looks over the left shoulder.
pub fn caster_head(body: &mut impl Body, now: Moment, weight: f32) {
    let at = now.clip();
    let (strain, jerks) = squeezes(now);
    let looks_up = 9.0 * rises(at, 0.55, 1.45) - 8.0 * rises(at, FIST_S, 1.75);
    let nods = 3.0 * strain + 2.5 * jerks - 2.0 * rings(at, 0.42, 2.4, 0.15) + 6.0 * slams(at);
    let looks = lean(
        nods - looks_up,
        trembles(now.since, 3.0) * 1.1 * strain,
        LOOKS_ASIDE,
    );
    faces(body, Joint::Head, looks, rises(at, 0.02, 0.25) * weight);
}

/// How high (metres) the caster lifts the foot of side `side` off the floor `at` seconds into
/// its animation: both as it steps into its stand, and the left one as it lunges.
fn steps(side: usize, at: f32) -> f32 {
    let lifts = |from: f32, to: f32, most: f32| {
        let share = ((at - from) / (to - from)).clamp(0.0, 1.0);
        most * (std::f32::consts::PI * share).sin()
    };
    match side {
        0 => lifts(0.0, 0.17, 0.07) + lifts(0.22, 0.44, 0.06),
        _ => lifts(0.03, 0.20, 0.05),
    }
}

/// How hard the caster squeezes `at` seconds into its animation (0 to 1), and how it jerks as
/// it squeezes harder.
fn squeezes(now: Moment) -> (f32, f32) {
    let at = now.clip();
    let strain = rises(at, 0.50, 1.36) * (1.0 - rises(at, FIST_S - 0.03, FIST_S + 0.05));
    let jerks = (now.squeezes().iter())
        .map(|&(from, ..)| rings(now.since, from, 4.6, 0.07))
        .sum();
    (strain, jerks)
}

/// How far the caster's arm is pulled down (0 to 1) `at` seconds into its animation.
fn slams(at: f32) -> f32 {
    rises(at, FIST_S - 0.01, LANDS_S + 0.01) * (1.0 - rises(at, 1.76, 2.0))
}

/// The moment of KOTOR 2's animation that has the fingers of the caster's left hand as they are
/// here `at` seconds into the cast (seconds).
///
/// The victim resists the hand. The fingers come only a part of their way as it begins to
/// crumple, and snap shut as its back keels over. In KOTOR 2 they are shut 0.1 s earlier.
pub fn fingers_at(now: Moment) -> f32 {
    let at = now.clip();
    let ([from, to], [snaps, shut]) = (CLOSES_S, SNAPS_SHUT_S);
    if at <= from || at >= shut {
        return at.min(HOLDS_S);
    }
    let given = from + (to - from) * GIVES * rises(at, from, snaps);
    given + (shut - given) * rises(at, snaps, shut)
}

/// Turns only the caster's outstretched left hand, whose fingers are as KOTOR 2's animation has
/// them at `fingers_at`. They bend further like claws and tremble until they snap shut. The
/// fist tightens as the arm goes down. A player who casts in first person sees this hand too
/// (`own_hand`).
pub fn hand(body: &mut impl Body, now: Moment, weight: f32) {
    let (left, at) = (0, now.clip());
    let (strain, jerks) = squeezes(now);
    let shakes = |limb: f32, most: f32| trembles(now.since, limb) * most * strain * weight;
    if let (Some(elbow), Some(wrist)) = (body.at(Joint::Elbow(left)), body.at(Joint::Wrist(left))) {
        let along = (wrist - elbow).normalize_or(Vec3::Y);
        let tilt = 13.0 * strain + 5.0 * jerks - 16.0 * slams(at);
        if let Some(axis) = along.cross(Vec3::Z).try_normalize() {
            body.turn(
                Joint::Wrist(left),
                turn(axis, tilt * weight + shakes(6.0, 2.4)),
            );
        }
        body.turn(Joint::Wrist(left), turn(along, shakes(7.0, 2.6)));
    }
    let [snaps, ended] = SNAPS_SHUT_S;
    let shut = rises(at, snaps, ended);
    let claw = (CLAW * strain + 7.0 * jerks) * (1.0 - shut);
    let tighter = TIGHTER * shut * (1.0 - rises(at, 1.85, 2.0));
    curls(body, left, (claw + tighter) * weight, |finger| {
        shakes(8.0 + finger as f32, FINGERS_TREMBLE) + CLAWS[finger.min(3)] * strain * weight
    });
}

/// How the caster's own eyes see its left hand: where the wrist is from them, which way the
/// fingers run and which way the palm faces (each to the right, ahead and up).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OwnHand {
    pub wrist: Vec3,
    pub fingers: Vec3,
    pub palm: Vec3,
}

/// Where the eyes are in KOTOR 2's animation, from the joint that the head hangs at (to the
/// right, ahead and up, metres).
const EYES: Vec3 = Vec3::new(0.055, 0.025, 0.185);
/// How a caster that is looked through its own eyes has its left hand `at` seconds into the
/// animation. `body` stands in KOTOR 2's animation alone.
///
/// The hand goes as it does there. The open palm reaches out to the enemy, the forearm turns
/// until the palm faces the caster as the hand lifts, the hand closes, and the fist is pulled
/// straight down with the palm still to the caster. The player sent a clip of that. kjk adds
/// a tremble that grows, a pull at each squeeze, and a harder stop at the end of the pull.
pub fn own_hand(body: &impl Body, now: Moment) -> Option<OwnHand> {
    let (left, at) = (0, now.clip());
    let wrist = body.at(Joint::Wrist(left))?;
    let from_eyes = wrist - body.at(Joint::Head)? - EYES;
    let [first, second, third, last] =
        [0, 1, 2, 3].map(|finger| body.at(Joint::Finger(left, finger)));
    let fingers = ((second? + third?) / 2.0 - wrist).try_normalize()?;
    let palm = fingers.cross(first? - last?).try_normalize()?;
    let (strain, jerks) = squeezes(now);
    let shakes = |limb: f32| trembles(now.since, limb) * 0.005 * strain;
    let stops = rings(at, LANDS_S, 5.0, 0.07);
    let more = Vec3::new(
        shakes(1.0),
        shakes(2.0) - 0.014 * jerks,
        shakes(3.0) - 0.012 * jerks - 0.045 * stops,
    );
    Some(OwnHand {
        wrist: from_eyes + more,
        fingers,
        palm,
    })
}

/// How far the victim is folded up `at` seconds into its animation (0 to 1). Nothing folds it
/// before the fist closes. Then its body snaps.
fn folds(at: f32) -> f32 {
    rises(at, FIST_S - 0.02, FIST_S + 0.045)
}

/// How far the victim is wrung backwards `at` seconds into its animation (0 to 1), as KOTOR 2's
/// is before it breaks. Each squeeze wrings it further. It resists, so a part of that is lost
/// again after each of them.
fn wrings(now: Moment) -> f32 {
    let since = now.since;
    let squeezed: f32 = (now.squeezes().iter())
        .map(|&(from, on, back)| {
            let gives = rises(since, from + 0.08, from + 0.20);
            on * rises(since, from, from + 0.07) - back * gives
        })
        .sum();
    0.28 * rises(since, 0.62, 0.90) + squeezed
}

/// How much higher the victim of a longer cast is lifted than in KOTOR 2's animation (metres):
/// so much all the time that it rises, and so much with each squeeze. Its feet are 2 m off the
/// ground at the end, higher than the caster's hand.
const STEADY_M: f32 = 0.52;
const PULLS_M: f32 = 0.09;

/// How much of that it is lifted by now (metres). Each squeeze pulls it up, and it sinks back a
/// little as it resists.
fn heaves(now: Moment) -> f32 {
    if now.longer <= 0.0 {
        return 0.0;
    }
    let since = now.since;
    let pulled: f32 = (now.squeezes().iter())
        .map(|&(from, ..)| {
            rises(since, from - 0.02, from + 0.13) - 0.3 * rises(since, from + 0.12, from + 0.27)
        })
        .sum();
    let steady = rises(since, 0.55, FIST_S + now.longer - 0.12);
    (STEADY_M * steady + PULLS_M * pulled) * now.room.clamp(0.0, 1.0)
}

/// How a joint of a victim that is wrung backwards is turned, and which way each part of its
/// limbs points, the left one first. The chest and the head are thrown back over the hips, the
/// arms are dragged behind the back, both knees are forced to its right, and the feet are
/// twisted back to its left. KOTOR 2's victim has this pose, only weaker. Bent back further,
/// the head went out of sight behind the shoulders for the caster.
const WRUNG_HIPS: [f32; 3] = [-6.0, 14.0, -16.0];
const WRUNG_WAIST: [f32; 3] = [-32.0, 6.0, 2.0];
const WRUNG_CHEST: [f32; 3] = [-50.0, -12.0, 24.0];
const WRUNG_HEAD: [f32; 3] = [-62.0, -18.0, 34.0];
const WRUNG_THIGHS: [Vec3; 2] = [Vec3::new(0.44, -0.12, -0.89), Vec3::new(0.62, 0.02, -0.78)];
const WRUNG_SHINS: [Vec3; 2] = [
    Vec3::new(-0.50, -0.66, -0.56),
    Vec3::new(-0.66, -0.56, -0.50),
];
const WRUNG_ARMS: [Vec3; 2] = [
    Vec3::new(-0.62, -0.62, -0.48),
    Vec3::new(0.66, -0.60, -0.45),
];
const WRUNG_FOREARMS: [Vec3; 2] = [Vec3::new(-0.42, -0.62, 0.66), Vec3::new(0.24, -0.80, -0.55)];

/// How a joint of a body is turned whose back has snapped. It is doubled over and twisted.
const HEAP_HIPS: [f32; 3] = [-8.0, 12.0, 10.0];
const HEAP_WAIST: [f32; 3] = [26.0, 20.0, 28.0];
const HEAP_CHEST: [f32; 3] = [62.0, 32.0, 52.0];
const HEAP_HEAD: [f32; 3] = [92.0, 48.0, 66.0];
/// Which way each part of the arms points while that body flies down, and after it stopped, the
/// left one first.
const TRAILING_ARMS: [Vec3; 2] = [Vec3::new(-0.72, 0.20, 0.66), Vec3::new(0.74, -0.38, 0.56)];
const TRAILING_FOREARMS: [Vec3; 2] = [Vec3::new(-0.30, 0.40, 0.87), Vec3::new(0.30, -0.10, 0.95)];
const DROPPED_ARMS: [Vec3; 2] = [Vec3::new(-0.20, 0.66, -0.72), Vec3::new(0.62, 0.30, -0.72)];
const DROPPED_FOREARMS: [Vec3; 2] = [Vec3::new(-0.36, 0.42, -0.83), Vec3::new(0.20, 0.62, -0.76)];
/// Which way each part of the legs points as the feet hit the ground. They are nearly straight,
/// and still go a little to one side, so that it shows how they break.
const LANDS_THIGHS: [Vec3; 2] = [Vec3::new(-0.10, 0.24, -0.97), Vec3::new(0.40, 0.10, -0.91)];
const LANDS_SHINS: [Vec3; 2] = [Vec3::new(-0.30, 0.02, -0.95), Vec3::new(0.10, -0.30, -0.95)];
/// Which way each knee breaks (to the right and ahead). The left one is bent backwards, and the
/// right one goes out to the side.
const BROKEN_KNEES: [[f32; 2]; 2] = [[0.34, -0.94], [0.94, -0.34]];
/// How far each foot rolls over and turns with that (degrees).
const BROKEN_FEET: [[f32; 2]; 2] = [[-30.0, 24.0], [52.0, -46.0]];
/// How far an elbow and a knee bend at most (degrees). Those of the ragdoll bend by 145° and
/// 150° (`ragdoll::humanoid`).
const ELBOW_BENDS: f32 = 140.0;
const KNEE_BENDS: f32 = 146.0;

/// What the Force does to the victim `at` seconds into its animation (each 0 to 1).
struct Throes {
    /// How far its limbs are pulled apart, how far it is wrung backwards, and how far it is
    /// folded up.
    apart: f32,
    wrung: f32,
    folded: f32,
    /// Whether its body has snapped, how hard it resists before that, and how limp it hangs
    /// after that.
    snapped: f32,
    resists: f32,
    limp: f32,
    /// How it rings on after the snap and after each squeeze.
    jolt: f32,
    shaken: f32,
}

impl Throes {
    fn at(now: Moment) -> Throes {
        let at = now.clip();
        // The Force catches it and pulls its limbs apart, a little at first and wide as it is
        // lifted.
        let caught = rises(at, 0.22, 0.46);
        let pulled = 0.45 * caught + 0.55 * rises(at, 0.50, 0.70);
        let snapped = rises(at, FIST_S - 0.02, FIST_S + 0.06);
        Throes {
            apart: pulled * (1.0 - rises(at, 0.80, 1.08)),
            wrung: wrings(now) * (1.0 - snapped),
            folded: folds(at),
            snapped,
            resists: (0.45 * caught + 0.55 * rises(at, 0.9, 1.45)) * (1.0 - snapped),
            // The Force lets go of the arms and the head first.
            limp: rises(at, LANDS_S + 0.02, LANDS_S + 0.16),
            jolt: rings(at, FIST_S + 0.03, 5.5, 0.08),
            shaken: (now.squeezes().iter())
                .map(|&(from, ..)| rings(now.since, from, 5.5, 0.07))
                .sum(),
        }
    }

    /// How a limb trembles (degrees), `most` at most. `limb` is any number of its own.
    fn shakes(&self, now: Moment, limb: f32, most: f32) -> f32 {
        let after = 0.35 * self.snapped * (1.0 - self.limp);
        trembles(now.since, limb) * most * (self.resists + after)
    }
}

/// Turns the victim's head `at` seconds into its animation, `weight` (0 to 1) of the way. It
/// is thrown back as the limbs are pulled apart, and then pressed onto the knees. `who` is as
/// in `victim`.
pub fn victim_head(body: &mut impl Body, moment: Moment, weight: f32, who: f32) {
    let now = Throes::at(moment);
    let [bows, tilts, twists] = HEAP_HEAD;
    let pressed = now.folded * weight * (0.9 - 0.15 * now.limp);
    let [back, aside, about] = WRUNG_HEAD;
    faces(
        body,
        Joint::Head,
        lean(back, aside, about),
        now.wrung * weight,
    );
    faces(body, Joint::Head, lean(bows, tilts, twists), pressed);
    let shakes = |limb: f32, most: f32| now.shakes(moment, limb + who, most) * weight;
    let sways = (std::f32::consts::TAU * 1.3 * moment.since + 1.1 + who).sin();
    let stops = whips(moment.clip());
    body.turn(
        Joint::Head,
        lean(
            (-14.0 * now.apart + 8.0 * now.shaken + 9.0 * now.jolt + 16.0 * stops) * weight
                + shakes(3.0, 3.0),
            shakes(3.5, 2.5),
            8.0 * sways * now.resists * weight,
        ),
    );
}

/// How low the feet of a body are: the lowest of its toes and heels.
fn soles(body: &impl Body) -> f32 {
    [0, 1]
        .into_iter()
        .filter_map(|side| {
            let foot = Joint::Ankle(side);
            let (ankle, turned) = (body.at(foot)?, body.turned(foot)?);
            let ends = [Vec3::new(0.0, 0.17, -0.08), Vec3::new(0.0, -0.05, -0.08)];
            Some(ends.map(|end| (ankle + turned * end).z))
        })
        .flatten()
        .fold(f32::MAX, f32::min)
}

/// Turns the victim's joints `at` seconds into its animation, `weight` (0 to 1) of the way.
/// `who` is any number of its own, so that two victims do not move alike.
pub fn victim(body: &mut impl Body, moment: Moment, weight: f32, who: f32) {
    if weight <= 0.0 {
        return;
    }
    let at = moment.clip();
    let up = Vec3::Z;
    let floor = soles(body);
    let turns = std::f32::consts::TAU * moment.since;
    let wave = |hertz: f32, late: f32| (hertz * turns + late + who).sin();
    let now = Throes::at(moment);
    let Throes {
        apart,
        wrung,
        folded,
        snapped,
        resists,
        limp,
        jolt,
        shaken,
    } = now;
    let shakes = |limb: f32, most: f32| now.shakes(moment, limb + who, most) * weight;
    let stops = whips(at);

    let lifted = rises(at, 0.50, 1.45) * 0.20 + heaves(moment);
    let sway = rises(at, 0.6, 1.0);
    let drifts = Vec3::new(0.025 * wave(0.7, 0.0), 0.018 * wave(0.9, 1.3), 0.0) * sway;
    body.shift((up * lifted + drifts) * weight);

    // The trunk: arched while it is pulled apart, wrung backwards, then bent into the heap.
    let heap = |[bows, tilts, twists]: [f32; 3]| lean(bows, tilts, twists);
    let (into, back) = (folded * weight, wrung * weight);
    faces(body, Joint::Hips, heap(WRUNG_HIPS), back);
    faces(body, Joint::Hips, heap(HEAP_HIPS), into * 0.8);
    body.turn(
        Joint::Hips,
        lean(
            (-6.0 * apart + 4.0 * jolt) * weight,
            (3.0 * wave(0.6, 2.0) * sway) * weight,
            (5.0 * wave(0.45, 0.6) * sway + 9.0 * rises(at, 1.6, 2.0)) * weight,
        ),
    );
    for (joint, wrung, stand, share, limb) in [
        (Joint::Waist, WRUNG_WAIST, HEAP_WAIST, 0.9, 1.0),
        (Joint::Chest, WRUNG_CHEST, HEAP_CHEST, 0.95, 2.0),
    ] {
        faces(body, joint, heap(wrung), back);
        faces(body, joint, heap(stand), into * share);
        body.turn(
            joint,
            lean(
                (-7.0 * apart + 4.0 * shaken + 5.0 * jolt + 7.0 * stops) * weight
                    + shakes(limb, 1.5),
                shakes(limb + 0.5, 1.4),
                (4.0 * wave(1.6, 0.4) * resists) * weight,
            ),
        );
    }
    victim_head(body, moment, weight, who);

    for (side, out) in [(0, -Vec3::X), (1, Vec3::X)] {
        let late = [0.0, 2.5][side];
        // A ragdoll has no collar and no lower half of the upper arm of its own. Both are at
        // rest by the time that it falls, so that its arms begin where they were.
        let collar = Joint::Collar(side);
        swings(
            body,
            [collar, Joint::Shoulder(side)],
            up,
            9.0 * apart * weight,
        );
        if let Some(chest) = body.turned(Joint::Chest) {
            faces(body, collar, chest, into);
        }
        if let Some(arm) = body.turned(Joint::Shoulder(side)) {
            faces(body, Joint::UpperArm(side), arm, into);
        }
        // The arms are pulled out to the sides and then dragged behind the back.
        let upper = [Joint::Shoulder(side), Joint::Elbow(side)];
        let lower = [Joint::Elbow(side), Joint::Wrist(side)];
        points(
            body,
            upper,
            out + up * 0.22 - Vec3::Y * 0.10,
            0.75 * apart * weight,
        );
        points(
            body,
            lower,
            out - up * 0.10 - Vec3::Y * 0.05,
            0.70 * apart * weight,
        );
        points(body, upper, WRUNG_ARMS[side], back * 0.9);
        points(body, lower, WRUNG_FOREARMS[side], back * 0.9);
        // They trail behind as the body flies down, and whip down as it stops.
        let trails = rises(at, FIST_S, FIST_S + 0.05) * weight;
        let drops = rises(at, LANDS_S, LANDS_S + 0.07) * weight;
        points(body, upper, TRAILING_ARMS[side], trails * 0.9);
        points(body, lower, TRAILING_FOREARMS[side], trails * 0.9);
        points(body, upper, DROPPED_ARMS[side], drops * 0.94);
        points(body, lower, DROPPED_FOREARMS[side], drops * 0.94);
        swings(body, upper, out, shakes(4.0 + late, 4.0));
        swings(body, lower, up, shakes(5.0 + late, 6.0));
        let arm = [
            Joint::Shoulder(side),
            Joint::Elbow(side),
            Joint::Wrist(side),
        ];
        hinged(body, arm, (Vec3::Y, ELBOW_BENDS), into.max(back));
        let grabs = 34.0 * resists + 40.0 * snapped * (1.0 - 0.6 * limp);
        curls(body, side, grabs * weight, |finger| {
            shakes(9.0 + late + finger as f32, 7.0)
        });

        // The legs are pulled apart and kick. Then they are bent to one side, and they reach
        // for the ground as the body flies down.
        let thigh = [Joint::Thigh(side), Joint::Knee(side)];
        let shin = [Joint::Knee(side), Joint::Ankle(side)];
        points(
            body,
            thigh,
            out * 0.34 - up - Vec3::Y * 0.08,
            0.7 * apart * weight,
        );
        let kicks = wave(1.9, late) * resists * (1.0 - 0.8 * wrung) * rises(at, 0.5, 0.7);
        swings(body, thigh, Vec3::Y, 14.0 * kicks * weight);
        points(body, thigh, WRUNG_THIGHS[side], back * 0.95);
        points(body, shin, WRUNG_SHINS[side], back * 0.95);
        let reaches = rises(at, FIST_S - 0.01, FIST_S + 0.055) * weight;
        points(body, thigh, LANDS_THIGHS[side], reaches * 0.95);
        points(body, shin, LANDS_SHINS[side], reaches * 0.95);
        swings(body, thigh, Vec3::Y, shakes(6.0 + late, 2.5));
        swings(
            body,
            shin,
            -Vec3::Y,
            10.0 * kicks * weight + shakes(7.0 + late, 3.0),
        );
        let leg = [Joint::Thigh(side), Joint::Knee(side), Joint::Ankle(side)];
        hinged(body, leg, (-Vec3::Y, KNEE_BENDS), into.max(back));
    }
    // The feet do not go through the floor before it is lifted.
    let sunk = (floor - soles(body)).max(0.0) * (1.0 - rises(at, 0.75, 1.0));
    if sunk.is_finite() {
        body.shift(up * sunk);
    }
    lands(body, at, weight, who);
}

/// How the trunk and the head go on `at` seconds into the animation as the feet stop (-1 to 1).
fn whips(at: f32) -> f32 {
    rings(at, LANDS_S, 5.0, 0.06)
}

/// Slams the victim onto its feet `at` seconds into its animation, `weight` (0 to 1) of the way,
/// and breaks its legs there. `who` is as in `victim`.
fn lands(body: &mut impl Body, at: f32, weight: f32, who: f32) {
    let up = Vec3::Z;
    let above = soles(body).max(0.0);
    let down = (fallen(at) / fallen(LANDS_S)).min(1.0);
    if down <= 0.0 || !above.is_finite() {
        return;
    }
    body.shift(up * -above * down * weight);
    let breaks = rises(at, LANDS_S, BREAKS_S) * weight;
    if breaks <= 0.0 {
        return;
    }
    // The feet stay where they hit the ground. The hips go on down, and each knee goes where no
    // knee bends.
    let feet = [0, 1].map(|side| {
        let foot = Joint::Ankle(side);
        Some((body.at(foot)?, body.turned(foot)?))
    });
    body.shift(-up * BREAKS_M * breaks);
    let (mirrored, sign) = mirrored(who);
    for (side, foot) in feet.into_iter().enumerate() {
        let Some((place, turned)) = foot else {
            continue;
        };
        let own = if mirrored { 1 - side } else { side };
        let [way, aside] = BROKEN_KNEES[own];
        let [rolls, about] = BROKEN_FEET[own].map(|most| most * sign * breaks);
        let leg = [Joint::Thigh(side), Joint::Knee(side), Joint::Ankle(side)];
        reaches(body, leg, place);
        elbows(body, leg, Vec3::new(way * sign, aside, 0.0), breaks);
        let twisted = turn(up, about) * turn(Vec3::Y, rolls) * turned;
        faces(body, Joint::Ankle(side), twisted, 1.0);
    }
}

/// Whether the body with the number `who` is the mirror image of the others, and the sign that
/// each of its sides has for that.
pub fn mirrored(who: f32) -> (bool, f32) {
    let mirrored = who % 2.0 >= 1.0;
    (mirrored, if mirrored { -1.0 } else { 1.0 })
}

/// How far a victim would have fallen `at` seconds into its animation if nothing stopped it
/// (metres).
fn fallen(at: f32) -> f32 {
    let since = (at - SLAMS_S).max(0.0);
    let speeds_up = since.min(FALLS_M_S / SLAMS_M_S2);
    SLAMS_M_S2 / 2.0 * speeds_up * speeds_up + FALLS_M_S * (since - speeds_up)
}
