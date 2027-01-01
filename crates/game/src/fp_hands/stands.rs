//! How people stand with a gun seen from outside, and where they hold it in that stance.
//!
//! `OUTSIDE_RIFLE` and its like say where a gun is from the shoulders, as far as the trunk
//! stands as Jedi Academy's pose under it has it. In a fight a person stands in a stance of
//! its own (`Outside::stands`): the hips sink and turn, the trunk turns and bows into the gun,
//! and the feet stay where they are. The gun is held elsewhere then (`Outside::pose`). The body
//! takes the stance and `turned` says how far it is in it (`asset_ja::act::Act::in_stance`).
//!
//! - With two pistols both are held up beside the head (`UP_PAIR`). They come down onto the
//!   target for a shot and to aim, and go back up after it (`Carry::on_target`).
//! - One pistol in one hand is held up beside the head too (`UP_ONE`), and only the forearm
//!   tips down for a shot. The other arm hangs beside the hip and swings with the steps
//!   (`FREE_ARM`).
//! - One pistol in both hands is held before the chest, with the left foot ahead
//!   (`POINTED_STANDS_BOTH`).
//! - The stock of a rifle and of a repeating blaster lies in the shoulder, ready and aiming
//!   (`STANDS_LONG`).
//!
//! Lengths are metres for a body with a man's arms. A woman's arms are shorter and her
//! shoulders nearer to each other, so the places for her are moved by a few centimetres
//! (`WOMAN_ONE` and its like). Every part of her arms points nearly as his does then.

use asset_ja::act::{Manner, Stance};
use bevy::math::Vec3;

use super::{Carry, GunPose, Outside, Poses, smoothstep};
use crate::weapons::GunShape;

/// How a person points a pistol: the poses of the gun ready and aiming, as in `Poses`.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Pointed {
    ready: GunPose,
    aims: GunPose,
}

/// Where people point two pistols, the right one and the left one.
///
/// The right side of the chest is turned back. The left arm reaches out ahead, and the left
/// gun is 0.15 m ahead of the right one. Both elbows are only a little bent. Both guns are 5 cm
/// to the right of where the arms would have them by themselves, because the camera looks over
/// the right shoulder and the head would hide the left gun. Aiming brings them up to the height
/// of the chin.
const POINTED_PAIR: [Pointed; 2] = [
    Pointed {
        ready: GunPose::new([0.84, 0.18, -0.03], [3.00, 0.15, -0.03]),
        aims: GunPose::new([0.80, 0.17, -0.10], [3.00, 0.13, -0.10]),
    },
    Pointed {
        ready: GunPose::new([0.99, 0.08, 0.01], [3.00, 0.05, 0.01]),
        aims: GunPose::new([1.00, 0.06, -0.06], [3.00, 0.03, -0.06]),
    },
];
/// The same with one pistol in one hand. For a shot the forearm comes down until the pistol is
/// level, and the elbow opens from 67° to 115°, so the arm keeps a clear bend. The arm goes
/// further out to aim.
const POINTED_ONE: Pointed = Pointed {
    ready: GunPose::new([0.86, 0.29, 0.06], [3.00, 0.24, 0.02]),
    aims: GunPose::new([0.95, 0.14, -0.11], [3.00, 0.05, -0.11]),
};

/// How much further ahead, to its own side and down a woman holds a pistol than a man (metres,
/// one row for each pose).
///
/// One pistol in one hand: held up, held up in a run, pointing and aiming.
const WOMAN_ONE: [[f32; 3]; 4] = [
    [-0.030, 0.015, -0.010],
    [-0.015, 0.010, -0.040],
    [-0.020, 0.020, -0.030],
    [-0.030, 0.020, -0.050],
];
/// Two pistols, the right one and the left one: at ease, at ease in a run, held up, held up in
/// a run, pointing and aiming.
const WOMAN_PAIR: [[[f32; 3]; 6]; 2] = [
    [
        [0.035, 0.060, -0.020],
        [0.035, 0.015, -0.005],
        [-0.020, 0.010, -0.010],
        [0.010, 0.010, -0.040],
        [-0.020, 0.015, -0.030],
        [-0.020, 0.010, -0.030],
    ],
    [
        [0.025, 0.020, 0.060],
        [0.030, 0.020, 0.035],
        [0.030, 0.010, 0.005],
        [0.040, 0.010, -0.025],
        [0.020, 0.015, 0.005],
        [0.010, 0.015, -0.015],
    ],
];
/// One pistol in both hands: at ease, at ease in a run, ready, ready in a run and aiming.
const WOMAN_BOTH: [[f32; 3]; 5] = [
    [0.025, 0.010, -0.020],
    [0.030, 0.005, -0.005],
    [-0.015, 0.015, -0.030],
    [0.050, 0.005, -0.020],
    [-0.020, 0.015, -0.030],
];

/// How people hold two pistols while they are ready: up beside the head, the right one and the
/// left one, standing and in a run. Each hand is at the height of its shoulder and 0.25 m out
/// from the middle, with the elbow under it, and the pistol points 65° up. At the low ready
/// both arms hang at the sides (`OUTSIDE_PAIR`).
const UP_PAIR: [[GunPose; 2]; 2] = [
    [
        GunPose::new([0.27, 0.24, -0.27], [1.11, 0.15, -2.08]),
        GunPose::new([0.30, 0.22, -0.22], [1.29, 0.12, -1.95]),
    ],
    [
        GunPose::new([0.32, 0.24, -0.27], [1.16, 0.15, -2.08]),
        GunPose::new([0.32, 0.22, -0.22], [1.31, 0.12, -1.95]),
    ],
];
const UP_PAIR_ELBOWS: [f32; 2] = [18.0, 0.2];

/// Which way the elbows point as people point pistols (`Outside::elbows`), ready and aiming:
/// the right arm and the left arm with a pair, and the right arm with a single pistol in one
/// hand.
const POINTED_PAIR_ELBOWS: [[[f32; 2]; 2]; 2] =
    [[[14.0, 0.15], [14.0, 0.10]], [[30.0, 0.10], [28.0, 0.05]]];
const POINTED_ONE_ELBOWS: [[f32; 2]; 2] = [[10.0, 0.15], [12.0, 0.0]];
/// The same as a single pistol in one hand is held up (`UP_ONE`).
const UP_ONE_ELBOWS: [f32; 2] = [14.0, 0.05];
/// How far the top of a pair's left gun leans in toward the right one while it points
/// (degrees).
const LEFT_GUN_LEANS_DEG: f32 = 13.0;

/// How a person stands with a gun: how far the hips sink (metres) and how far they are turned
/// to the right (degrees), how far the chest is turned to the right and how far it bows
/// (degrees), and where the right and the left foot stand. A foot has how far ahead of the hips
/// it is, how far out to its side (metres), and how far its toes point out (degrees).
type Stand = [f32; 10];
/// The numbers for a gun that is ready and for one that aims.
type Stands = [Stand; 2];

const POINTED_STANDS_PAIR: Stands = [
    [
        0.070, 28.0, 28.0, 26.0, -0.165, 0.145, 32.0, 0.150, 0.155, 2.0,
    ],
    [
        0.080, 28.0, 29.0, 32.0, -0.165, 0.145, 32.0, 0.150, 0.155, 2.0,
    ],
];
const POINTED_STANDS_ONE: Stands = [
    [
        0.058, 16.0, -18.0, 16.0, -0.190, 0.165, 30.0, 0.190, 0.165, 4.0,
    ],
    [
        0.062, 16.0, -20.0, 20.0, -0.190, 0.165, 30.0, 0.190, 0.165, 4.0,
    ],
];
/// With a pistol in both hands, as the US Army's pistol manual (TC 3-23.35) describes it. The
/// left foot is a little ahead, the knees are bent, and the shoulders are in front of the hips.
/// The chest is nearly square to the target. Its right side is turned back by as much as it
/// takes for both arms to reach the pistol with the same bend of the elbow, since the pistol is
/// 4 cm to the right of the middle. The feet are about as far apart to the sides as in the walk
/// and the run.
const POINTED_STANDS_BOTH: Stands = [
    [
        0.045, 10.0, 7.0, 20.0, -0.150, 0.065, 20.0, 0.145, 0.065, 4.0,
    ],
    [
        0.055, 10.0, 7.0, 30.0, -0.155, 0.070, 20.0, 0.150, 0.070, 4.0,
    ],
];
/// With a rifle and with a repeating blaster lighter than the heavy one. The chest is turned as
/// far to the right ready as aiming, so the trunk does not swing as the gun comes up to the eye.
/// It is turned by as much as the left arm needs to reach along the gun.
const STANDS_LONG: Stands = [
    [
        0.050, 12.0, 18.0, 22.0, -0.170, 0.085, 22.0, 0.155, 0.085, 4.0,
    ],
    [
        0.065, 12.0, 18.0, 28.0, -0.185, 0.090, 22.0, 0.160, 0.090, 4.0,
    ],
];
/// With the heavy repeating blaster, which is held lower, so its holder stands lower. The feet
/// are a little further apart than with a rifle.
const STANDS_HEAVY: Stands = [
    [
        0.060, 14.0, 24.0, 20.0, -0.200, 0.110, 24.0, 0.140, 0.110, 5.0,
    ],
    [
        0.070, 14.0, 24.0, 28.0, -0.200, 0.115, 24.0, 0.140, 0.115, 5.0,
    ],
];
/// With two pistols held up beside the head. The feet and the hips are where they are as the
/// pistols point, so only the trunk moves as they come down. The chest is nearly square, so
/// that both pistols are the same distance from the head.
const UP_STANDS_PAIR: Stand = [
    0.060, 28.0, 10.0, 18.0, -0.165, 0.145, 32.0, 0.150, 0.155, 2.0,
];
/// With one pistol held up in one hand. The feet are 0.38 m apart ahead and behind and 0.33 m
/// apart to the sides, the left one ahead, and the knees are bent.
const UP_STANDS_ONE: Stand = [
    0.055, 16.0, -14.0, 14.0, -0.190, 0.165, 30.0, 0.190, 0.165, 4.0,
];
/// How the legs stand while a gun that both hands hold is lowered: the numbers of the hips and
/// of the feet in `Stand`, and how far the hips tip forward. The trunk and the arms are JA's
/// then. The feet are nearly where the ready stance has them, so they do not slide as the gun
/// comes up or goes down. JA's own are 0.37 m apart to the sides. With a pistol, with a long
/// gun, and with a heavy repeating blaster.
const LOWERED_STANDS_BOTH: [f32; 9] = [0.020, 8.0, -0.090, 0.070, 18.0, 0.100, 0.070, 5.0, 2.0];
const LOWERED_STANDS_LONG: [f32; 9] = [0.020, 8.0, -0.110, 0.120, 20.0, 0.110, 0.120, 8.0, 2.0];
const LOWERED_STANDS_HEAVY: [f32; 9] = [0.030, 10.0, -0.130, 0.125, 22.0, 0.120, 0.125, 8.0, 2.0];
/// How far the hips tip forward in a stance (degrees), so that the whole back leans into the
/// gun: as the pistols are held up, ready and aiming. With a rifle and a repeating blaster
/// lighter than the heavy one, with the heavy one, with two pistols, and with one pistol in
/// one hand and in both.
const TIPS_LONG: [f32; 3] = [8.0, 9.0, 14.0];
const TIPS_HEAVY: [f32; 3] = [5.0, 5.0, 9.0];
const TIPS_PAIR: [f32; 3] = [5.0, 7.0, 10.0];
const TIPS_ONE: [f32; 3] = [5.0, 6.0, 8.0];
const TIPS_BOTH: [f32; 3] = [6.0, 6.0, 10.0];

/// How far the right shoulder comes to the stock of a long gun in that stance: to its own
/// side, ahead and up (metres). A shooter rolls the shoulder forward into the stock. The pose of
/// Jedi Academy under it has a man's shoulder joint about 3 cm higher than at rest, and this takes
/// it down again, so that the sleeve runs on from the shoulder into the arm.
const SHOULDER_TO_STOCK: [f32; 3] = [0.0, 0.02, -0.025];
/// The same for a woman. The shoulder joints of the female skeleton are further behind the
/// chest than the male ones. Hers comes further ahead, so that her right arm points nearly as
/// a man's does.
const WOMAN_SHOULDER_TO_STOCK: [f32; 3] = [0.0, 0.05, 0.0];

/// Where a ready rifle is in that stance: its stock lies in the shoulder, and it points
/// level and ahead (`OUTSIDE_RIFLE`).
const RIFLE_IN_SHOULDER: GunPose = GunPose::new([0.015, 0.105, 0.0125], [3.00, 0.105, 0.0125]);
/// The same for a repeating blaster lighter than the heavy one (`OUTSIDE_REPEATER`), which is
/// held a little lower.
const REPEATER_IN_SHOULDER: GunPose = GunPose::new([0.0, 0.13, 0.0425], [3.00, 0.115, 0.0425]);
/// How much further ahead, to the right and down a woman holds the stock of a ready rifle and
/// of a ready repeating blaster (metres), which is what her shoulder does not make up for.
const WOMAN_STOCK: [f32; 3] = [0.035, 0.0, -0.0075];
const WOMAN_REPEATER_STOCK: [f32; 3] = [0.02, 0.0, 0.0125];
/// How much further back a man and a woman hold a ready rifle that has a stock, and then a
/// ready repeating blaster, than `RIFLE_IN_SHOULDER` and `REPEATER_IN_SHOULDER` say (metres).
/// The end of the stock is against the body then. A gun without a stock keeps its place.
const STOCK_BACK: [[f32; 2]; 2] = [[0.055, 0.095], [0.050, 0.050]];

/// How much further ahead than `asset_ja::rig::POCKET` and how much higher a man and a woman
/// hold the stock of a long gun that they aim (metres, below 0 further back and lower): level,
/// 35 degrees down and 35 degrees up. The chest bows as the gun points down, and leaves more
/// room behind the stock.
const SEATS: [[[f32; 2]; 3]; 2] = [
    [[-0.065, -0.010], [-0.080, -0.010], [-0.040, 0.0]],
    [[-0.035, -0.040], [-0.045, -0.040], [-0.010, -0.030]],
];
/// The same for a gun without a stock, which touches nothing.
const STOCKLESS_SEATS: [[f32; 2]; 2] = [[0.0, 0.0], [0.030, -0.010]];

/// Where the left hand is while the right one has a pistol by itself, from the left shoulder:
/// ahead, out to the left and down (metres). Then the way its elbow points.
///
/// - The first is for a pistol that points at something. The arm is nearly straight and goes
///   out and back, with the hand behind the hip.
/// - The second is for a pistol that is held up. The hand is beside the hip and the elbow a
///   little bent. The arm swings back from there as the pistol comes down for a shot or to
///   aim.
/// - The third is for a walk and the fourth for a run, in the middle of the swing
///   (`FREE_ARM_SWINGS`). The arm hangs loosely in a walk, and its elbow is bent by about 90°
///   in a run.
///
/// The arm swings about as far as it does in KOTOR's own walk and run. A body with a pistol bows
/// more than KOTOR's, so its hand is a little further ahead of it.
const FREE_ARM: [[f32; 6]; 4] = [
    [-0.26, 0.31, 0.32, -0.75, 0.40, 0.10],
    [0.08, 0.16, 0.43, -0.85, 0.45, 0.10],
    [0.07, 0.13, 0.45, -0.85, 0.40, 0.10],
    [0.05, 0.11, 0.34, -0.85, 0.40, 0.15],
];
const WOMAN_FREE_ARM: [[f32; 6]; 4] = [
    [-0.26, 0.31, 0.32, -0.75, 0.40, 0.10],
    [0.07, 0.13, 0.43, -0.92, 0.25, 0.10],
    [0.07, 0.12, 0.45, -0.90, 0.25, 0.10],
    [0.06, 0.11, 0.34, -0.90, 0.30, 0.15],
];
/// How that arm swings against the legs, in a walk and in a run (`asset_ja::act::Stance::swings`):
/// how far ahead the hand goes for each metre that the right foot is ahead of the left one, and
/// how much higher and further in it is for each metre that it goes ahead. The right foot gets
/// 0.56 m ahead in Jedi Academy's walk and 0.80 m in its run.
const FREE_ARM_SWINGS: [[f32; 3]; 2] = [[0.21, 0.20, 0.15], [0.21, 0.30, 0.24]];
const WOMAN_FREE_ARM_SWINGS: [[f32; 3]; 2] = [[0.23, 0.19, 0.08], [0.20, 0.31, 0.25]];
/// How much of its way back the arm still goes for a shot and to aim while the body walks, runs
/// or crouches (a share). Behind a body that crouches, the whole way would have the arm stand
/// out like a wing.
const FREE_ARM_BACK_MOVING: f32 = 0.35;

/// How much of a chest's turn to the side is left while the body walks (a share).
const WALKS_TURNED: f32 = 0.72;
/// How far a trunk bows with a look down and leans back with a look up, for each degree
/// of the look, and how far at most (degrees: down, up). Looking far down, less is left of
/// the bow that it stands in (a share).
const LOOK_BOWS: (f32, [f32; 2]) = (0.36, [22.0, 30.0]);
const LOOK_BOW_LEFT: f32 = 0.45;
/// How low a woman stands (a share of a man's number).
const WOMAN_SINKS: f32 = 0.85;
/// How much further out a woman puts each foot with a gun that both her hands hold (metres).
/// Those stances are narrow, and a woman's body moves each foot up to 3.5 cm in by itself
/// (`asset_ja::rig`).
const WOMAN_FEET_OUT: f32 = 0.04;
/// How much further a woman's hips tip forward and her chest bows with a long gun (degrees).
/// Her back is as far in front of her hips as a man's then.
const WOMAN_LEANS: [f32; 2] = [2.0, 2.0];

/// `b` as far as `share` says (0 to 1), and otherwise `a`.
fn mix<const N: usize>(a: [f32; N], b: [f32; N], share: f32) -> [f32; N] {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * share)
}

/// The point of a gun that goes into the shoulder of its holder (`GunShape::seat` in the gun's
/// own space), as far back as the holder has it (`SEATS`) with the gun pointing `down`
/// (degrees). A gun without a stock is held out in front of the shoulder (`GunShape::held_out`).
pub(crate) fn seat_of(shape: &GunShape, woman: bool, down: f32) -> Vec3 {
    let seat = shape.seat - shape.barrel * shape.held_out(woman, down);
    let [ahead, higher] = if shape.has_stock() {
        let [level, steep_down, steep_up] = SEATS[usize::from(woman)];
        let steep = (down / 35.0).clamp(-1.0, 1.0);
        let to = if steep > 0.0 { steep_down } else { steep_up };
        let [ahead, higher] = mix(level, to, steep.abs());
        [ahead.max(-shape.room_behind()), higher]
    } else {
        STOCKLESS_SEATS[usize::from(woman)]
    };
    seat - shape.barrel * ahead - shape.up * higher
}

impl Outside {
    /// The poses of the gun of a body whose trunk is `turned` of the way (0 to 1) in its
    /// stance (`stands`).
    fn poses_turned(self, turned: f32) -> Poses {
        let was = self.poses();
        let to = match self {
            Outside::Pair(left) => POINTED_PAIR[usize::from(left)],
            Outside::Pistol(_) => POINTED_ONE,
            Outside::Rifle | Outside::Repeater => {
                let to = match self {
                    Outside::Rifle => RIFLE_IN_SHOULDER,
                    _ => REPEATER_IN_SHOULDER,
                };
                return Poses {
                    ready: was.ready.toward(to, turned),
                    ..was
                };
            }
            Outside::Heavy => return was,
        };
        let turned = turned * self.points();
        Poses {
            ready: was.ready.toward(to.ready, turned),
            braced: was.braced.toward(to.aims, turned),
            ..was
        }
    }

    /// Where the gun is now, as `carry` has it, on a body whose trunk is `turned` of the
    /// way in its stance (`poses_turned`). Two pistols and a single one in one hand are held
    /// up while they are ready (`UP_PAIR`, `UP_ONE`), and come down onto the target.
    pub(crate) fn pose(self, carry: &Carry, turned: f32, woman: bool) -> GunPose {
        let mut poses = self.poses_turned(turned);
        let ease = |poses: &Poses| poses.relaxed.toward(poses.relaxed_run, carry.run);
        let down = |up: GunPose, poses: &Poses| {
            up.toward(poses.ready, carry.on_target())
                .toward(poses.braced, smoothstep(0.0, 1.0, carry.brace))
        };
        match self {
            Outside::Pair(left) => {
                let side = usize::from(left);
                let [mut stands, mut runs] = UP_PAIR[side];
                if woman {
                    let [relaxed, relaxed_run, up, up_run, ready, aims] = WOMAN_PAIR[side];
                    poses.relaxed = poses.relaxed.moved(relaxed);
                    poses.relaxed_run = poses.relaxed_run.moved(relaxed_run);
                    (stands, runs) = (stands.moved(up), runs.moved(up_run));
                    poses.ready = poses.ready.moved(ready);
                    poses.braced = poses.braced.moved(aims);
                }
                let up = stands.toward(runs, carry.run);
                let up = ease(&poses).toward(up, smoothstep(0.0, 1.0, carry.ready));
                down(up, &poses)
            }
            Outside::Pistol(both) => {
                let mut one = Outside::Pistol(0.0).poses_turned(turned);
                let mut two = Outside::Pistol(1.0).poses_turned(turned);
                if woman {
                    let [up, up_run, ready, aims] = WOMAN_ONE;
                    one.relaxed = one.relaxed.moved(up);
                    one.relaxed_run = one.relaxed_run.moved(up_run);
                    one.ready = one.ready.moved(ready);
                    one.braced = one.braced.moved(aims);
                    let [relaxed, relaxed_run, ready, ready_run, aims] = WOMAN_BOTH;
                    two.relaxed = two.relaxed.moved(relaxed);
                    two.relaxed_run = two.relaxed_run.moved(relaxed_run);
                    two.ready = two.ready.moved(ready);
                    two.ready_run = two.ready_run.moved(ready_run);
                    two.braced = two.braced.moved(aims);
                }
                down(ease(&one), &one).toward(carry.pose_outside(&two), both)
            }
            Outside::Rifle | Outside::Repeater | Outside::Heavy => {
                let by = match self {
                    Outside::Rifle if woman => WOMAN_STOCK,
                    Outside::Repeater if woman => WOMAN_REPEATER_STOCK,
                    _ => [0.0; 3],
                };
                poses.ready = poses.ready.moved(by.map(|by| by * turned));
                carry.pose_outside(&poses)
            }
        }
    }

    /// How far the gun is down on its target now (0 to 1), so that it follows the look and
    /// what is under the crosshair: two pistols and one in one hand as far as they are not
    /// held up, and any other gun as far as it is ready and the body does not run.
    pub(crate) fn follows(self, carry: &Carry) -> f32 {
        let ready = carry.follows_view() * (1.0 - carry.run.clamp(0.0, 1.0));
        ready + (carry.on_target() - ready) * self.points()
    }

    /// How far this gun is one that is held up and comes down to point (0 to 1): all the way
    /// for a pair and for a pistol in one hand, and not at all for a pistol in both hands or
    /// for any other gun.
    fn points(self) -> f32 {
        match self {
            Outside::Pair(_) => 1.0,
            Outside::Pistol(both) => 1.0 - both.clamp(0.0, 1.0),
            _ => 0.0,
        }
    }

    /// How a person stands with this gun, as `carry` has it, and with a look `pitch`
    /// degrees down. It shows as far as the gun is ready, and not in a run, where the arms
    /// carry the gun. The free arm beside a pistol in one hand is a part of it at all
    /// times.
    pub(crate) fn stands(self, carry: &Carry, pitch: f32, manner: Manner) -> Stance {
        let woman = matches!(manner, Manner::Woman);
        let aims = smoothstep(0.0, 1.0, carry.brace);
        let on = carry.on_target();
        let at = |[ready, aimed]: Stands| mix(ready, aimed, aims);
        // How the body stands, how far one hand has the gun by itself, and how far the trunk
        // bows with the look.
        let (stand, alone, looks) = match self {
            Outside::Pair(_) => (mix(UP_STANDS_PAIR, at(POINTED_STANDS_PAIR), on), 0.0, on),
            Outside::Pistol(both) => {
                let both = both.clamp(0.0, 1.0);
                let one = mix(UP_STANDS_ONE, at(POINTED_STANDS_ONE), on);
                let two = at(POINTED_STANDS_BOTH);
                (mix(one, two, both), 1.0 - both, on + (1.0 - on) * both)
            }
            Outside::Rifle | Outside::Repeater => (at(STANDS_LONG), 0.0, 1.0),
            Outside::Heavy => (at(STANDS_HEAVY), 0.0, 1.0),
        };
        let [mut sinks, mut hips, chest, bows, feet @ ..] = stand;
        let mut feet: [f32; 6] = feet;
        let run = carry.run.clamp(0.0, 1.0);
        let walks = smoothstep(0.08, 0.30, carry.pace);
        // A pistol in one hand is held up at ease too, and its holder stands so with it.
        let ready = smoothstep(0.0, 1.0, carry.ready).max(aims).max(alone);
        let trunk = ready * (1.0 - run);

        let tips = |[up, ready, aimed]: [f32; 3]| {
            let ready = up + (ready - up) * on;
            ready + (aimed - ready) * aims
        };
        let mut tips = match self {
            Outside::Rifle | Outside::Repeater => tips(TIPS_LONG),
            Outside::Heavy => tips(TIPS_HEAVY),
            Outside::Pair(_) => tips(TIPS_PAIR),
            Outside::Pistol(both) => {
                let [one, two] = [tips(TIPS_ONE), tips(TIPS_BOTH)];
                one + (two - one) * both.clamp(0.0, 1.0)
            }
        };
        let mut bows = bows;
        if woman && self.shouldered() {
            tips += WOMAN_LEANS[0];
            bows += WOMAN_LEANS[1];
        }

        // With a lowered gun that both hands hold only the legs have a stance.
        let (both, lowered) = match self {
            Outside::Pistol(both) => (both.clamp(0.0, 1.0), LOWERED_STANDS_BOTH),
            Outside::Rifle | Outside::Repeater => (1.0, LOWERED_STANDS_LONG),
            Outside::Heavy => (1.0, LOWERED_STANDS_HEAVY),
            Outside::Pair(_) => (0.0, LOWERED_STANDS_BOTH),
        };
        let low = (1.0 - ready) * both;
        let legs = (ready + low).min(1.0) * (1.0 - run);
        let share = low / (ready + low).max(1e-3);
        let [sunk, turned, places @ .., tipped] = lowered;
        let part = |own: &mut f32, to: f32| *own += (to - *own) * share;
        part(&mut sinks, sunk);
        part(&mut hips, turned);
        part(&mut tips, tipped);
        (feet.iter_mut().zip(places)).for_each(|(own, to)| part(own, to));
        let [
            right,
            mut right_out,
            right_toes,
            left,
            mut left_out,
            left_toes,
        ] = feet;
        if woman {
            right_out += WOMAN_FEET_OUT * both;
            left_out += WOMAN_FEET_OUT * both;
            sinks *= WOMAN_SINKS;
        }

        // The left arm would not reach a long gun over a chest that turns back.
        let keeps = if self.pistol() { WALKS_TURNED } else { 1.0 };
        let (each, [down, up]) = LOOK_BOWS;
        let steep = smoothstep(20.0, 75.0, pitch);
        let (free, swings) = free_arm(carry, woman);
        let [x, y, z, ex, ey, ez] = free;
        Stance {
            stands: legs,
            trunk,
            sinks,
            hips,
            tips,
            chest: chest * (1.0 + (keeps - 1.0) * walks),
            bows: bows * (1.0 + (LOOK_BOW_LEFT - 1.0) * steep),
            looks: (pitch * each).clamp(-up, down) * looks,
            feet: [[right, right_out, right_toes], [left, left_out, left_toes]],
            free: ([x, y, z], [ex, ey, ez], alone),
            swings,
            shoulder: match (self.shouldered(), woman) {
                (false, _) => Vec3::ZERO,
                (true, false) => SHOULDER_TO_STOCK.into(),
                (true, true) => WOMAN_SHOULDER_TO_STOCK.into(),
            },
            aims,
        }
    }

    /// How far the top of the gun leans to the left (degrees, `gun_up`), as `carry` has
    /// it and on a body `turned` of the way in its stance.
    pub(crate) fn leans(self, carry: &Carry, turned: f32) -> f32 {
        match self {
            // A left gun leans to the right, toward the other one.
            Outside::Pair(true) => -LEFT_GUN_LEANS_DEG * carry.on_target() * turned,
            _ => 0.0,
        }
    }

    /// How much further out than its pose a person has this ready long gun (metres), which is
    /// below 0 for one that is further back: one without a stock is held out
    /// (`GunShape::held_out`), and the end of a stock is against the body (`STOCK_BACK`) as far
    /// as the trunk is `turned` in its stance.
    pub(crate) fn out(self, shape: &GunShape, (woman, down, turned): (bool, f32, f32)) -> f32 {
        let back = STOCK_BACK[usize::from(self == Outside::Repeater)];
        let back = back[usize::from(woman)].min(shape.room_behind());
        shape.held_out(woman, down) - back * turned
    }

    /// Which way the gun arm's elbow points (`Outside::elbows`) in the stance, as `carry` has
    /// the gun and the trunk is `turned` of the way in it. `was` has the ways at ease, ready and
    /// aiming out of the stance.
    pub(super) fn elbows_turned(
        self,
        carry: &Carry,
        turned: f32,
        was: [[f32; 2]; 3],
    ) -> [[f32; 2]; 3] {
        let [relaxed, ready, braced] = was;
        let [to_ready, to_aims] = match self {
            Outside::Pair(left) => POINTED_PAIR_ELBOWS[usize::from(left)],
            Outside::Pistol(_) => POINTED_ONE_ELBOWS,
            _ => return was,
        };
        let turned = turned * self.points();
        let ready = mix(ready, to_ready, turned);
        let braced = mix(braced, to_aims, turned);
        // Pistols that are held up come down from there (`pose`).
        let on = carry.on_target();
        match self {
            Outside::Pistol(both) => {
                let one = 1.0 - both.clamp(0.0, 1.0);
                let held = mix(UP_ONE_ELBOWS, ready, on);
                [
                    mix(relaxed, UP_ONE_ELBOWS, one),
                    mix(ready, held, one),
                    braced,
                ]
            }
            _ => [relaxed, mix(UP_PAIR_ELBOWS, ready, on), braced],
        }
    }
}

/// Where the left hand is beside a pistol in the right one and which way its elbow points
/// (`FREE_ARM`), and how it swings with the steps (`FREE_ARM_SWINGS`).
fn free_arm(carry: &Carry, woman: bool) -> ([f32; 6], [f32; 3]) {
    let ([points, up, walks, runs], [walking, running]) = if woman {
        (WOMAN_FREE_ARM, WOMAN_FREE_ARM_SWINGS)
    } else {
        (FREE_ARM, FREE_ARM_SWINGS)
    };
    let run = carry.run.clamp(0.0, 1.0);
    let walk = smoothstep(0.08, 0.30, carry.pace);
    let goes = run.max(walk);
    let near = goes.max(carry.crouch);
    let back = carry.on_target() * (1.0 + (FREE_ARM_BACK_MOVING - 1.0) * near);
    let loose = mix(mix(up, walks, walk), runs, run);
    let mut swings = mix(walking, running, run);
    swings[0] *= goes * (1.0 - back);
    (mix(loose, points, back), swings)
}
