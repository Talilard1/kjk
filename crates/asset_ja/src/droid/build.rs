//! What a droid built like a man has of its own: its joints, and the KOTOR
//! clips in its model that it stands, walks, runs, kneels, kicks, gets up and
//! shoots with.

use std::sync::Arc;

use asset_odyssey::anim::AnimationIr;
use asset_odyssey::model::ModelIr;
use glam::{Quat, Vec3};

use crate::rig::PALM;
use crate::trigger::OpenHand;

/// A joint from its parent: its place (metres) and its turn.
pub type Local = (Vec3, Quat);
/// A joint in the model's space.
pub type World = (Vec3, Quat);

/// Which side an arm, a leg or a gun is on.
pub const RIGHT: usize = 0;
pub const LEFT: usize = 1;

/// An arm: its shoulder, its elbow, its wrist, and the hook its gun hangs
/// from.
#[derive(Debug, Clone, Copy)]
pub(super) struct Arm {
    pub upper: usize,
    pub fore: usize,
    pub hand: usize,
    pub hook: usize,
}

/// A leg: its hip, its knee, its ankle, how long it is from the hip to the ankle
/// (metres), and where the ball of its foot is from the ankle.
#[derive(Debug, Clone, Copy)]
pub(super) struct Leg {
    pub thigh: usize,
    pub shin: usize,
    pub foot: usize,
    pub long: f32,
    pub ball: Vec3,
}

/// A clip and the track that moves each joint.
#[derive(Debug, Clone)]
pub(super) struct Clip {
    pub ir: Arc<AnimationIr>,
    tracks: Vec<Option<usize>>,
}

impl Clip {
    pub fn length(&self) -> f32 {
        self.ir.length.max(1e-3)
    }
}

/// A walk or a run.
#[derive(Debug, Clone)]
pub(super) struct Cycle {
    pub clip: Clip,
    /// How far through the clip the right foot is furthest ahead (0 to 1).
    /// Every cycle is counted from there, so that one goes over into another
    /// on the same foot.
    ahead: f32,
    /// How far through the cycle, counted so, each of the clip's own
    /// footsteps is (0 to 1).
    pub steps: Vec<f32>,
    /// How the chest is turned over an upright body in the middle of its sway.
    pub chest: Quat,
}

/// How a body shoots with one kind of weapon: the moment of each clip in which
/// it holds the gun on its target, and the part of the clip that is one shot
/// (seconds).
#[derive(Debug, Clone)]
pub(super) struct Shot {
    pub clip: Clip,
    pub holds: f32,
    pub kicks: (f32, f32),
}

/// What a body does with one of KOTOR's kinds of weapon.
#[derive(Debug, Clone)]
pub(super) struct Hold {
    /// The stance it stands ready in, with the gun held up.
    pub ready: Clip,
    /// From the hip, and aimed.
    pub hip: Option<Shot>,
    pub aimed: Option<Shot>,
}

/// KOTOR's numbers for the ways to hold a gun.
pub const PISTOL: u8 = 5;
pub const PISTOLS: u8 = 6;
pub const RIFLE: u8 = 7;
pub const HEAVY: u8 = 9;

/// The clips that a body shoots with, by the kind of weapon: from the hip and
/// aimed, each with when it holds the gun level and when it fires one shot.
type Fires = (&'static str, f32, (f32, f32));
const SHOTS: &[(u8, Fires, Fires)] = &[
    (
        PISTOL,
        ("b5a1", 0.53, (0.53, 0.93)),
        ("b5a3", 0.83, (0.85, 1.20)),
    ),
    (
        PISTOLS,
        ("b6a1", 0.60, (0.60, 1.00)),
        ("b6a1", 0.60, (0.60, 1.00)),
    ),
    (
        RIFLE,
        ("b7a1", 0.47, (0.47, 0.73)),
        ("b7a3", 0.70, (0.80, 1.13)),
    ),
    (
        HEAVY,
        ("b9a1", 0.47, (0.47, 0.73)),
        ("b9a3", 0.70, (0.80, 1.13)),
    ),
];

/// Whether such a droid shoots with the kind of weapon `wield` by its clips.
pub fn shoots(wield: u8) -> bool {
    SHOTS.iter().any(|(own, ..)| *own == wield)
}

/// A droid built like a man, as its model has it.
#[derive(Debug, Clone)]
pub struct Build {
    parents: Vec<Option<usize>>,
    rest: Vec<Local>,
    scale: f32,
    pub(super) root: usize,
    pub(super) torso: usize,
    pub(super) neck: usize,
    pub(super) head: usize,
    pub(super) pelvis: usize,
    pub(super) arms: [Arm; 2],
    pub(super) legs: [Leg; 2],
    /// The joints of the trunk, the head and the arms; those of the arms
    /// alone; and those of the hips and the legs.
    pub(super) upper: Vec<bool>,
    pub(super) limbs: Vec<bool>,
    pub(super) lower: Vec<bool>,
    pub(super) stands: Clip,
    /// Its walk and its run, its hands free, and with a rifle held up.
    pub(super) free: [Cycle; 2],
    pub(super) rifle: Option<[Cycle; 2]>,
    /// Its crouched walk.
    pub(super) sneaks: Option<Cycle>,
    /// The hips and the legs as it kneels at its lowest, from its clip for
    /// laying a mine.
    pub(super) knelt: Option<Vec<Local>>,
    /// Its kick, its fall onto its back, and how it gets up from there.
    pub(super) kick: Option<Clip>,
    /// How it throws a grenade.
    pub(super) throws: Option<Clip>,
    pub(super) falls: Option<Clip>,
    pub(super) rises: Option<Clip>,
    /// How far each joint of the trunk and the head turns as a hit jolts it.
    pub(super) jolts: Vec<(usize, Quat)>,
    pub(super) holds: Vec<(u8, Hold)>,
    /// Its open left hand, for how it holds a gun that the right one has.
    pub(super) open: Option<OpenHand>,
}

/// The clips for a hit, and when the trunk is furthest back in them
/// (seconds). They are the same but for the weapon.
const JOLTS: ([&str; 3], f32) = (["g7d1", "g5d1", "g6d1"], 0.11);
/// Where the right and the left hand are as it jumps with empty hands, from the middle
/// between its shoulders: ahead, out to their own side and down (metres).
const BRACES: [[f32; 3]; 2] = [[0.20, 0.38, 0.42], [0.27, 0.38, 0.40]];

impl Build {
    /// The body `ir`, whose joints have a man's names (`name_joints`). `clip`
    /// finds its clips by name, in its model or in a supermodel of it. A mod's
    /// HK-47 can have none in its own model. `None` for any other body, and
    /// for one without a walk, a run and a stand of its own.
    pub fn of(
        ir: &ModelIr,
        mut clip: impl FnMut(&str) -> Option<Arc<AnimationIr>>,
    ) -> Option<Build> {
        if !super::is_named(ir) {
            return None;
        }
        let node = |name: &str| ir.node_index(name);
        let under = |name: &str| -> Option<Vec<bool>> {
            node(name)?;
            Some((0..ir.nodes.len()).map(|at| ir.under(at, name)).collect())
        };
        let arm = |[upper, fore, hand, hook]: [&str; 4]| {
            Some(Arm {
                upper: node(upper)?,
                fore: node(fore)?,
                hand: node(hand)?,
                hook: node(hook)?,
            })
        };
        let arms = [
            arm(["rbicep_g", "rforearm_g", "rhand_g", "rhand"])?,
            arm(["lbicep_g", "lforearm_g", "lhand_g", "lhand"])?,
        ];
        let place = |at: usize| Vec3::from_array(ir.nodes[at].translation);
        let leg = |[thigh, shin, foot, toe]: [&str; 4]| {
            let [thigh, shin, foot] = [node(thigh)?, node(shin)?, node(foot)?];
            Some(Leg {
                thigh,
                shin,
                foot,
                long: place(shin).length() + place(foot).length(),
                ball: node(toe).map_or(Vec3::new(0.0, 0.17, -0.06), place),
            })
        };
        let legs = [
            leg(["rthigh_g", "rshin_g", "rfoot_g", "rfootT_g"])?,
            leg(["lthigh_g", "lshin_g", "lfoot_g", "lfootT_g"])?,
        ];
        let limbs = ["rbicep_g", "lbicep_g"].map(under);
        let [Some(right), Some(left)] = limbs else {
            return None;
        };
        let mut clip = |name: &str| -> Option<Clip> {
            let found = clip(name)?;
            Some(Clip {
                tracks: found.bind(ir),
                ir: found,
            })
        };
        let torso = node("torso_g")?;
        let mut build = Build {
            parents: ir.nodes.iter().map(|node| node.parent).collect(),
            rest: (ir.nodes.iter())
                .map(|node| {
                    let turn = Quat::from_array(node.rotation).normalize();
                    (Vec3::from_array(node.translation), turn)
                })
                .collect(),
            scale: ir.animation_scale,
            root: ir.nodes[torso].parent?,
            torso,
            neck: node("neck_g")?,
            head: node("head_g")?,
            pelvis: node("pelvis_g")?,
            arms,
            legs,
            upper: under("torso_g")?,
            limbs: right.iter().zip(&left).map(|(r, l)| *r || *l).collect(),
            lower: under("pelvis_g")?,
            stands: clip("pause1")?,
            free: [Cycle::empty(clip("walk")?), Cycle::empty(clip("run")?)],
            rifle: (clip("walkrf").zip(clip("runrf")))
                .map(|(walk, run)| [walk, run].map(Cycle::empty)),
            sneaks: clip("stealth").map(Cycle::empty),
            knelt: None,
            kick: clip("g8a2"),
            throws: clip("throwgren"),
            falls: clip("g1y1"),
            rises: clip("g1z1"),
            jolts: Vec::new(),
            holds: Vec::new(),
            open: OpenHand::of(ir, "lhand", PALM),
        };
        let (names, back) = JOLTS;
        if let Some(jolt) = names.into_iter().find_map(&mut clip) {
            let [stands, back] = [0.0, back].map(|at| build.sample(&jolt, at));
            build.jolts = (0..stands.len())
                .filter(|&at| build.upper[at] && !build.limbs[at])
                .map(|at| (at, (stands[at].1.inverse() * back[at].1).normalize()))
                .collect();
        }
        // The pelvis has to hang from where the trunk does.
        if build.parents[build.pelvis] != Some(build.root) {
            return None;
        }
        for number in 1..=9 {
            let Some(ready) = clip(&format!("g{number}r1")) else {
                continue;
            };
            let mut shot = |&(name, holds, kicks): &Fires| {
                let clip = clip(name).filter(|clip| clip.length() >= kicks.1)?;
                Some(Shot { clip, holds, kicks })
            };
            let shots = SHOTS.iter().find(|(own, ..)| *own == number);
            let hold = Hold {
                ready,
                hip: shots.and_then(|(_, hip, _)| shot(hip)),
                aimed: shots.and_then(|(_, hip, aimed)| shot(aimed).or_else(|| shot(hip))),
            };
            build.holds.push((number, hold));
        }
        let paced = |cycle: &Cycle| cycle.paced(&build);
        let free = build.free.each_ref().map(paced);
        let rifle = build.rifle.as_ref().map(|two| two.each_ref().map(paced));
        let sneaks = build.sneaks.as_ref().map(paced);
        let knelt = clip("setmine").map(|clip| build.lowest(&clip));
        (build.free, build.rifle, build.sneaks) = (free, rifle, sneaks);
        build.knelt = knelt;
        Some(build)
    }

    /// The joints that its moves turn and place.
    pub fn joints(&self) -> impl Iterator<Item = usize> + '_ {
        (0..self.rest.len()).filter(|&at| at == self.root || self.upper[at] || self.lower[at])
    }

    /// Those of its hips and its legs.
    pub fn legs(&self) -> impl Iterator<Item = usize> + '_ {
        (0..self.rest.len()).filter(|&at| self.lower[at])
    }

    /// Whether `at` is a joint of its trunk, its head or its arms.
    pub fn above_hips(&self, at: usize) -> bool {
        self.upper[at]
    }

    /// The joints in its right and in its left hand that a weapon hangs from.
    pub fn hooks(&self) -> [usize; 2] {
        self.arms.each_ref().map(|arm| arm.hook)
    }

    /// The way that its left hand runs in a pose with the joints `worlds`, and how the gun
    /// in its right one is turned there. None for a hand that is not like a man's.
    pub fn left_on_right(&self, worlds: &[World]) -> Option<(Vec3, Quat)> {
        let left = worlds.get(self.arms[LEFT].hand)?.1 * self.open?.along;
        Some((left, worlds.get(self.arms[RIGHT].hook)?.1))
    }

    /// The lowest joint of its trunk.
    pub fn waist(&self) -> usize {
        self.torso
    }

    /// Its hips, and the joint that they hang from.
    pub fn hips(&self) -> (usize, usize) {
        (self.pelvis, self.root)
    }

    /// The joints as `clip` has them `at` seconds in.
    pub(super) fn sample(&self, clip: &Clip, at: f32) -> Vec<Local> {
        (self.rest.iter().zip(&clip.tracks))
            .map(|(&(place, turn), track)| {
                if track.is_none() {
                    return (place, turn);
                }
                let rest = (place.to_array(), turn.to_array());
                let (place, turn) = clip.ir.local(*track, rest, self.scale, at);
                (Vec3::from_array(place), Quat::from_array(turn).normalize())
            })
            .collect()
    }

    /// The joints `through` a cycle (0 to 1, from the right foot ahead).
    pub(super) fn cycle(&self, cycle: &Cycle, through: f32) -> Vec<Local> {
        let at = (through + cycle.ahead).rem_euclid(1.0) * cycle.clip.length();
        self.sample(&cycle.clip, at)
    }

    /// Every joint of `pose` in the model's space.
    pub fn worlds(&self, pose: &[Local]) -> Vec<World> {
        let mut worlds: Vec<World> = Vec::with_capacity(pose.len());
        for (&(place, turn), parent) in pose.iter().zip(&self.parents) {
            // A joint comes after the one it hangs from.
            worlds.push(match parent.and_then(|parent| worlds.get(parent)) {
                Some(&(at, turned)) => (at + turned * place, (turned * turn).normalize()),
                None => (place, turn),
            });
        }
        worlds
    }

    /// Bends the limb `first`, `middle`, `last` so that its end comes to `place` and
    /// is turned as `turn` has it. Its middle joint stays on the side it is on, or
    /// comes that far toward the way `to_side`. A limb that is too short is
    /// stretched straight.
    pub(super) fn bend(
        &self,
        pose: &mut [Local],
        [first, middle, last]: [usize; 3],
        (place, turn): World,
        to_side: Vec3,
    ) {
        let worlds = self.worlds(pose);
        let [(from, upper), (elbow, fore), (hand, _)] = [first, middle, last].map(|at| worlds[at]);
        let place = place - from;
        let (one, two) = (elbow.distance(from), hand.distance(elbow));
        let old = (hand - from).normalize_or(Vec3::NEG_Z);
        let way = place.normalize_or(old);
        let far = (place.length()).clamp((one - two).abs() + 1e-3, (one + two) * 0.9995);
        let bends = (elbow - from) - old * (elbow - from).dot(old);
        let pole = Quat::from_rotation_arc(old, way) * bends.normalize_or_zero() + to_side;
        let pole = (pole - way * pole.dot(way)).normalize_or(way.any_orthonormal_vector());
        let along = (one * one - two * two + far * far) / (2.0 * far);
        let aside = (one * one - along * along).max(0.0).sqrt();
        let bent = way * along + pole * aside;
        let turned = |was: Vec3, is: Vec3| {
            Quat::from_rotation_arc(was.normalize_or(Vec3::Z), is.normalize_or(Vec3::Z))
        };
        let swings = turned(elbow - from, bent);
        let upper = (swings * upper).normalize();
        let folds = turned(swings * (hand - elbow), way * far - bent);
        let fore = (folds * swings * fore).normalize();
        let above = self.above(&worlds, first);
        pose[first].1 = (above.inverse() * upper).normalize();
        pose[middle].1 = (upper.inverse() * fore).normalize();
        pose[last].1 = (fore.inverse() * turn).normalize();
    }

    /// Brings its empty hands to where they are in a jump (`BRACES`), `share` (0 to 1) of
    /// the way. The elbows point back and out, and the hands go on as the forearms do.
    pub(super) fn brace(&self, pose: &mut [Local], share: f32) {
        let worlds = self.worlds(pose);
        let middle = (worlds[self.arms[RIGHT].upper].0 + worlds[self.arms[LEFT].upper].0) / 2.0;
        for (side, out) in [(RIGHT, 1.0), (LEFT, -1.0)] {
            let arm = self.arms[side];
            let (hand, turn) = worlds[arm.hand];
            let [ahead, aside, down] = BRACES[side];
            let place = hand.lerp(middle + Vec3::new(aside * out, ahead, -down), share);
            let own = pose[arm.hand].1;
            let to_side = Vec3::new(0.5 * out, -1.0, -0.2) * share;
            self.bend(
                pose,
                [arm.upper, arm.fore, arm.hand],
                (place, turn),
                to_side,
            );
            pose[arm.hand].1 = own;
        }
    }

    /// The foot of side `side` goes to `goal`. The knee stays on the side that it is on, and
    /// a straight leg bends to the front. It does not go by the foot, because the toes of a
    /// foot that hangs may point back. The left knee went through the right leg then.
    pub(super) fn step_to(&self, pose: &mut [Local], side: usize, goal: World) {
        let leg = self.legs[side];
        self.bend(pose, [leg.thigh, leg.shin, leg.foot], goal, Vec3::Y * 0.05);
    }

    /// How the joint that `node` hangs from is turned in the model's space.
    pub(super) fn above(&self, worlds: &[World], node: usize) -> Quat {
        self.parents[node].map_or(Quat::IDENTITY, |parent| worlds[parent].1)
    }

    /// The joint that both arms hang from.
    pub(super) fn chest(&self) -> usize {
        self.parents[self.arms[RIGHT].upper].unwrap_or(self.torso)
    }

    /// How the chest is turned over an upright body, of `worlds`.
    pub(super) fn chest_over_hips(&self, worlds: &[World]) -> Quat {
        let (lean, _) = parted(worlds[self.root].1);
        (lean.inverse() * worlds[self.chest()].1).normalize()
    }

    /// Whether `node` is `limb` or hangs from it.
    pub(super) fn hangs(&self, mut node: usize, limb: usize) -> bool {
        loop {
            if node == limb {
                return true;
            }
            match self.parents[node] {
                Some(parent) => node = parent,
                None => return false,
            }
        }
    }

    /// The moment of `clip` in which the hips are lowest.
    fn lowest(&self, clip: &Clip) -> Vec<Local> {
        const TAKES: usize = 60;
        let poses = (0..=TAKES).map(|k| {
            let pose = self.sample(clip, clip.length() * k as f32 / TAKES as f32);
            let high = self.worlds(&pose)[self.pelvis].0.z;
            (high, pose)
        });
        (poses.min_by(|a, b| a.0.total_cmp(&b.0))).map_or_else(Vec::new, |(_, pose)| pose)
    }
}

impl Cycle {
    fn empty(clip: Clip) -> Cycle {
        Cycle {
            clip,
            ahead: 0.0,
            steps: Vec::new(),
            chest: Quat::IDENTITY,
        }
    }

    /// The cycle with its feet timed on `build`.
    fn paced(&self, build: &Build) -> Cycle {
        const TAKES: usize = 96;
        let length = self.clip.length();
        let along = |k: usize| {
            let pose = build.sample(&self.clip, length * k as f32 / TAKES as f32);
            let worlds = build.worlds(&pose);
            let [right, left] = build.legs.map(|leg| worlds[leg.foot].0.y);
            right - left
        };
        let first = (0..TAKES).max_by(|&a, &b| along(a).total_cmp(&along(b)));
        let ahead = first.unwrap_or(0) as f32 / TAKES as f32;
        let steps = (self.clip.ir.events.iter())
            .filter(|(_, name)| name.eq_ignore_ascii_case("snd_footstep"))
            .map(|(at, _)| (at / length - ahead).rem_euclid(1.0))
            .collect();
        let turns = (0..TAKES).map(|k| {
            let pose = build.sample(&self.clip, length * k as f32 / TAKES as f32);
            build.chest_over_hips(&build.worlds(&pose))
        });
        let chest = turns.fold(Quat::from_xyzw(0.0, 0.0, 0.0, 0.0), |sum, turn| {
            sum + if sum.dot(turn) < 0.0 { -turn } else { turn }
        });
        Cycle {
            clip: self.clip.clone(),
            ahead,
            steps,
            chest: chest.normalize(),
        }
    }
}

/// `to` mixed into `pose` by `share` (0 to 1), in the joints that `of` takes.
pub(super) fn mix(pose: &mut [Local], to: &[Local], share: f32, of: impl Fn(usize) -> bool) {
    if share <= 1e-4 {
        return;
    }
    for (at, (now, then)) in pose.iter_mut().zip(to).enumerate() {
        if of(at) {
            *now = (now.0.lerp(then.0, share), short(now.1, then.1, share));
        }
    }
}

/// `turn` parted into its lean and its turn about the upright.
pub(super) fn parted(turn: Quat) -> (Quat, Quat) {
    let about = Quat::from_xyzw(0.0, 0.0, turn.z, turn.w);
    let about = if about.length_squared() > 1e-8 {
        about.normalize()
    } else {
        Quat::IDENTITY
    };
    ((turn * about.inverse()).normalize(), about)
}

/// The turn `share` of the way from `a` to `b`, the short way round.
pub(super) fn short(a: Quat, b: Quat, share: f32) -> Quat {
    let b = if a.dot(b) < 0.0 { -b } else { b };
    a.slerp(b, share.clamp(0.0, 1.0)).normalize()
}
