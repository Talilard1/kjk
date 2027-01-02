//! A droid built like a man, such as HK-47, in the action modes: what the sim
//! has it do, told to its own moves (`asset_ja::droid`), and its body posed by
//! them.
//!
//! - It is drawn on its own clips as any other droid is (`Look::Clips`). They
//!   play alone in the Classic mode, while a conversation holds the world, and
//!   while it is dead or gets up from its death. Everywhere else its moves are
//!   laid over them, and have its throws and its hits too. What a script plays
//!   on it comes on top of both.
//! - In first person its trunk and its arms are JA's, and they hold its gun
//!   before the eyes (`Body::eyes`). Its hips and its legs are its own there too.
//! - KOTOR has no clip of a roll, a jump or a somersault, and its own sneaking
//!   walk stands nearly upright. In these its body moves as every other
//!   character's does (`AsAll`). JA's skeleton turns the whole of it in a
//!   dodge roll and in a somersault. In a jump straight up, on a landing and in
//!   a sneaking walk only its hips and its legs are JA's. Its trunk and its
//!   arms are its own there and hold its gun its own way.
//! - Its footsteps are heard as its own walk and run have them.
//!
//! Only the view draws it this way. No hitbox moves.

use std::sync::Arc;

use asset_ja::droid::{Build, Down, Gun, Helps, Moment, Moves, Posed, Stow};
use asset_ja::rig::{Side, SupportWay};
use bevy::prelude::*;
use sim::motion::Anim;

use super::gun_hands::Hands as GunHands;
use super::{Blended, Figure, Rest, Transforms, crouches, edit, gun_aim, hand_shots};
use crate::draw_anim::DrawPose;
use crate::weapons::Wielded;
use asset_ja::UNIT;

/// How long its moves take to come over its clips, and to leave them
/// (seconds).
const SHARE_S: f32 = 0.22;
/// How long it takes to go over into a dodge roll or a somersault, and back to
/// its own moves (seconds). It starts to go back this far through the roll (0
/// to 1), as it comes up out of its crouch, and is in its own stance as the
/// roll ends. A somersault is upright again this far through it.
const ROLLS_S: (f32, f32) = (0.09, 0.26);
const ROLLED_AT: f32 = 0.70;
const FLIPPED_AT: f32 = 0.85;
/// How long it takes to go over onto legs that JA moves, and back onto its own
/// (seconds).
const STEPS_S: (f32, f32) = (0.12, 0.22);
/// A gap between two frames (seconds) past which nothing is eased.
const GAP_S: f32 = 0.5;

/// How much of it moves as every other character's body does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum AsAll {
    Nothing,
    /// Its hips and its legs.
    Legs,
    Whole,
}

/// Whether `legs` is one of the four dodge rolls.
fn dodges(legs: Anim) -> bool {
    matches!(
        legs,
        Anim::BOTH_ROLL_F | Anim::BOTH_ROLL_B | Anim::BOTH_ROLL_L | Anim::BOTH_ROLL_R
    )
}

/// Whether `legs` is one of JA's somersaults in a jump. It turns the whole
/// body over once, and keeps its last pose until the body is on the ground.
fn somersault(legs: Anim) -> bool {
    matches!(
        legs,
        Anim::BOTH_FLIP_F | Anim::BOTH_FLIP_B | Anim::BOTH_FLIP_L | Anim::BOTH_FLIP_R
    )
}

/// How much of it moves as every other character's body does with its legs
/// playing `legs`, `through` of the way (0 to 1).
pub(super) fn as_all((legs, through): (Anim, f32)) -> AsAll {
    let whole_until = |ends: f32, then: AsAll| if through < ends { AsAll::Whole } else { then };
    match legs {
        _ if dodges(legs) => whole_until(ROLLED_AT, AsAll::Nothing),
        _ if somersault(legs) => whole_until(FLIPPED_AT, AsAll::Legs),
        Anim::BOTH_JUMP1
        | Anim::BOTH_JUMPBACK1
        | Anim::BOTH_JUMPLEFT1
        | Anim::BOTH_JUMPRIGHT1
        | Anim::BOTH_INAIR1
        | Anim::BOTH_LAND1
        | Anim::BOTH_LANDBACK1
        | Anim::BOTH_FORCEJUMP1
        | Anim::BOTH_FORCEJUMPBACK1
        | Anim::BOTH_FORCEJUMPLEFT1
        | Anim::BOTH_FORCEJUMPRIGHT1
        | Anim::BOTH_FORCELAND1
        | Anim::BOTH_FORCELANDBACK1
        | Anim::BOTH_FORCELANDLEFT1
        | Anim::BOTH_FORCELANDRIGHT1
        | Anim::BOTH_CROUCH1WALK
        | Anim::BOTH_CROUCH1WALKBACK => AsAll::Legs,
        _ => AsAll::Nothing,
    }
}

/// One droid's moves as they are drawn.
pub(super) struct Droid {
    build: Arc<Build>,
    moves: Moves,
    posed: Posed,
    /// How far they show over its clips (0 to 1), as of when (sim ms).
    share: f32,
    ms: Option<f64>,
    /// How far JA's skeleton moves the whole of it, and how far its hips and
    /// its legs (`AsAll`, 0 to 1), as of when (sim ms).
    rolled: f32,
    stepped: f32,
    all_ms: Option<f64>,
    /// How far from its own moves its trunk stands over JA's hips (metres, in
    /// the game's space).
    moved: Vec3,
    /// How far its walk and its run go in a cycle (metres).
    strides: [f32; 2],
    /// How many hits had made it flinch when it was last asked (`hurt`).
    flinches: Option<u16>,
}

/// What its hands do: its weapons, whether they are out and how far on the
/// way there, and the throw of a grenade (`Moment::throw`).
#[derive(Clone, Copy)]
pub(super) struct Hands<'a> {
    pub wielded: Option<&'a Wielded>,
    pub armed: bool,
    pub drawn: Option<DrawPose>,
    pub throw: Option<(f32, f32)>,
}

impl Droid {
    /// The moves of the droid `build`. `strides` are how far its walk and its
    /// run go in a cycle (metres).
    pub(super) fn of(build: Arc<Build>, strides: [f32; 2]) -> Droid {
        Droid {
            moves: Moves::new(build.clone()),
            build,
            posed: Posed::default(),
            share: 0.0,
            ms: None,
            rolled: 0.0,
            stepped: 0.0,
            all_ms: None,
            moved: Vec3::ZERO,
            strides,
            flinches: None,
        }
    }

    /// Follows to `ms` (sim ms) how much of it moves as every other
    /// character's body does (`all`). Returns whether any of that shows.
    pub(super) fn follow_all(&mut self, all: AsAll, ms: f64) -> bool {
        let gone = self.all_ms.map(|was| ((ms - was) / 1000.0) as f32);
        self.all_ms = Some(ms);
        let gone = gone.filter(|gone| (0.0..GAP_S).contains(gone));
        let toward = |now: f32, on: bool, (comes, goes): (f32, f32)| {
            let goal = f32::from(on);
            let time = if on { comes } else { goes };
            gone.map_or(goal, |gone| {
                now + (goal - now).clamp(-gone / time, gone / time)
            })
        };
        self.rolled = toward(self.rolled, all == AsAll::Whole, ROLLS_S);
        self.stepped = toward(self.stepped, all != AsAll::Nothing, STEPS_S);
        let shows = self.rolled > 1e-3 || self.stepped > 1e-3;
        if !shows {
            self.moved = Vec3::ZERO;
        }
        shows
    }

    /// Whether its trunk and its arms are its own now, so that they throw a
    /// grenade as its own clip does.
    pub(super) fn throws(&self) -> bool {
        self.rolled < 0.5
    }

    /// Whether a hit made it flinch since the last frame. `flinches` counts
    /// them all.
    pub(super) fn hurt(&mut self, flinches: u16) -> bool {
        let was = self.flinches.replace(flinches);
        was.is_some_and(|was| was != flinches)
    }

    /// What it does at `ms` (sim ms), as `at` and its `figure` have it. `own`
    /// says that it is the player's own character, whose guns point at what is
    /// under the crosshair (`sighted`). With `looked` the view is from its eyes,
    /// and its guns point nowhere from here. `hurt` says that a hit made it
    /// flinch.
    pub(super) fn moment(
        &self,
        figure: &mut Figure,
        at: &Blended,
        hands: Hands,
        (soles, sighted, own): (Vec3, Option<Vec3>, bool),
        (looked, hurt): (bool, bool),
        ms: f64,
    ) -> Moment {
        let (legs, through) = figure.legs_at(ms).unwrap_or((at.state.legs.anim, 0.0));
        let name = legs.name();
        let down = if name.contains("KNOCKDOWN") {
            Some(Down::Falls(through))
        } else if name.contains("GETUP") {
            Some(Down::Rises(through))
        } else {
            None
        };
        let Hands {
            wielded,
            armed,
            drawn,
            throw,
        } = hands;
        let mut guns = [None; 2];
        let mut stows = [None; 2];
        let mut helps = None;
        if !looked && throw.is_none() {
            let to_game = Quat::IDENTITY;
            let aims = gun_aim(
                figure,
                at,
                (wielded, armed, drawn, 1.0),
                ms,
                (to_game, soles, None, sighted, own),
                1.0,
            );
            let pair = wielded.is_some_and(|held| held.pair() || held.hybrid());
            let shots = hand_shots(figure, pair).last;
            for aim in &aims {
                let side = usize::from(aim.side == Side::Left);
                // Its left hand holds the gun in the right one as everybody else's does.
                if let (Side::Right, Some(at)) = (aim.side, aim.support) {
                    let stowed = aim.stow.map_or(0.0, |stow| stow.share);
                    helps = Some(Helps {
                        way: aim.support_way,
                        barrel: aim.barrel,
                        up: aim.up,
                        at: at + figure.gun_hands.seat(Side::Right),
                        share: (1.0 - aim.support_free) * (1.0 - stowed),
                    });
                }
                let fired = shots[side].map(|shot| ((ms - shot) / 1000.0) as f32);
                // The gun lies in the hand where the fingers go round it, and its moves
                // know the hand's weapon node only as KOTOR has it.
                let seat = figure.gun_hands.seat(aim.side);
                guns[side] = Some(Gun {
                    // Over JA's hips its trunk stands lower than in its own
                    // moves, which point the gun.
                    target: aim.target - self.moved,
                    muzzle: aim.muzzle + seat,
                    barrel: aim.barrel,
                    fired: fired.filter(|since| *since >= 0.0),
                });
                stows[side] = aim.stow.map(|stow| Stow {
                    node: stow.node,
                    place: (stow.place.1 - stow.place.0 * seat, stow.place.0),
                    share: stow.share,
                });
            }
        }
        let in_hand = drawn.map_or(armed, |drawn| drawn.in_hand);
        let carry = &figure.carry;
        Moment {
            ms,
            velocity: Vec3::from_array(at.state.velocity) * UNIT,
            grounded: at.state.ground.is_some(),
            crouched: crouches(&at.state),
            view: [at.view[1], at.view[0]],
            stands: figure.yaw().unwrap_or(at.view[1]),
            rolls: as_all((legs, through)) == AsAll::Whole,
            kick: sim::motion::is_kick(legs).then(|| (kicks_to(name), through)),
            down,
            hurt,
            throw,
            wield: (in_hand && throw.is_none()).then_some(figure.breath.wield),
            ready: carry.ready > 0.5 && carry.run < 0.5,
            raised: figure.raise_share(ms),
            both: figure.grip.both(false),
            guns,
            helps,
            stows,
            strides: self.strides,
        }
    }

    /// Moves it on to `ms` (sim ms). `now` is what it does then, and none
    /// while its clips play alone. With `at_once` they take over in this very
    /// frame. Its hands close round its guns as `hands` has them.
    pub(super) fn step(
        &mut self,
        now: Option<&Moment>,
        at_once: bool,
        hands: &mut GunHands,
        ms: f64,
    ) {
        let gone = self.ms.map(|was| ((ms - was) / 1000.0) as f32);
        self.ms = Some(ms);
        let gone = gone.filter(|gone| (0.0..GAP_S).contains(gone) && !at_once);
        let by = gone.map_or(1.0, |gone| gone / SHARE_S);
        match now {
            Some(now) => {
                self.posed = self.moves.step(now);
                hands.on_gun(self.posed.helps);
                // How the left hand is turned on a pistol, for the hold of the next frame.
                let pistol = |helps: &Helps| helps.way == SupportWay::Beside;
                if let Some(helps) = now.helps.filter(pistol).filter(|_| self.posed.helps > 0.95) {
                    let worlds = self.build.worlds(&self.posed.joints);
                    if let Some(turns) = self.build.left_on_right(&worlds) {
                        hands.turned(turns, (helps.barrel, helps.up), false);
                    }
                }
                let joints = &mut self.posed.joints;
                hands.close(|node, closed| {
                    if let Some((_, turn)) = joints.get_mut(node) {
                        *turn = closed(*turn);
                    }
                });
                for (hook, side) in self
                    .build
                    .hooks()
                    .into_iter()
                    .zip([Side::Right, Side::Left])
                {
                    if let Some((place, turn)) = joints.get_mut(hook) {
                        *place += *turn * hands.seat(side);
                    }
                }
                self.share = (self.share + by).min(1.0);
            }
            None => {
                self.posed.steps = 0;
                self.share = (self.share - by).max(0.0);
            }
        }
    }

    /// How far its moves show now (0 to 1).
    fn shows(&self) -> f32 {
        if self.posed.joints.is_empty() {
            0.0
        } else {
            crate::fp_hands::smoothstep(0.0, 1.0, self.share)
        }
    }

    /// How much of them shows over the body that JA's skeleton moves (0 to 1):
    /// of its hips and its legs, and of its trunk and its arms.
    fn over(&self) -> [f32; 2] {
        let own = |gone: f32| 1.0 - crate::fp_hands::smoothstep(0.0, 1.0, gone);
        let upper = self.shows() * own(self.rolled);
        [upper * own(self.stepped), upper]
    }

    /// Whether its legs are its own, and not JA's.
    fn own_legs(&self) -> bool {
        self.stepped < 0.5
    }

    /// Whether its moves lead, rather than the clips under them.
    pub(super) fn leads(&self) -> bool {
        self.shows() > 0.5
    }

    /// Whether it walks or runs, so that its clips' own footsteps are heard.
    pub(super) fn walks(&self) -> bool {
        self.leads() && self.own_legs() && self.moves.walks()
    }

    /// How many of those footsteps were heard in this frame.
    pub(super) fn steps(&self) -> usize {
        if self.leads() && self.own_legs() {
            self.posed.steps
        } else {
            0
        }
    }

    /// Which way its body faces (game degrees), where its clips alone would
    /// have it face `faces`.
    pub(super) fn faces(&self, faces: f32) -> f32 {
        let off = (self.posed.yaw - faces + 180.0).rem_euclid(360.0) - 180.0;
        faces + off * self.shows()
    }

    /// Poses `nodes` by its moves, over the clips that they are posed in.
    pub(super) fn pose(&self, nodes: &[Entity], transforms: &mut impl Transforms) {
        let share = self.shows();
        if share <= 1e-3 {
            return;
        }
        for at in self.build.joints() {
            self.lay(at, nodes, share, transforms);
        }
    }

    fn lay(&self, at: usize, nodes: &[Entity], share: f32, transforms: &mut impl Transforms) {
        if let (Some(&entity), Some(&(place, turn))) = (nodes.get(at), self.posed.joints.get(at)) {
            edit(transforms, entity, |t| {
                t.translation = t.translation.lerp(place, share);
                t.rotation = t.rotation.slerp(turn, share).normalize();
            });
        }
    }

    /// Poses the body that JA's skeleton moves by its own moves, as far as
    /// they show over it (`over`). `to_model` turns game space into that
    /// body's own. With `looked` the view is from its eyes, and only its hips
    /// and its legs are its own.
    ///
    /// Both poses are mixed by how each joint is turned in the model's space,
    /// and not by how it is turned on the joint that it hangs from. In its own
    /// moves the hips may face to a side with the waist turned back to the
    /// front, and in JA's pose neither is turned. If they were mixed joint by
    /// joint, the whole body would turn round once on the way from one to the
    /// other.
    pub(super) fn cover(
        &mut self,
        (nodes, rest): (&[Entity], &Rest),
        (to_model, looked): (Quat, bool),
        transforms: &mut impl Transforms,
    ) {
        let [lower, upper] = self.over();
        if lower.max(if looked { 0.0 } else { upper }) <= 1e-3 {
            self.moved = Vec3::ZERO;
            return;
        }
        let share = |at: usize| {
            if self.build.above_hips(at) {
                upper
            } else {
                lower
            }
        };
        let (hips, root) = self.build.hips();
        let first = if looked { hips } else { root };
        let joints: Vec<usize> = if looked {
            self.build.legs().collect()
        } else {
            self.build.joints().collect()
        };
        let quarter = std::f32::consts::FRAC_PI_2;
        let turn = to_model * Quat::from_rotation_z(self.posed.yaw.to_radians() - quarter);
        let own = self.build.worlds(&self.posed.joints);
        // How each joint is turned now, and then how it is to be turned.
        let mut turned: Vec<Option<Quat>> = vec![None; rest.len()];
        let mut above = Transform::IDENTITY;
        for &at in &joints {
            let parent = rest.get(at).and_then(|rest| rest.0);
            if let Some(parent) = parent.filter(|parent| turned[*parent].is_none()) {
                let Some(placed) = super::placed_in_model(transforms, (nodes, rest), parent) else {
                    return;
                };
                turned[parent] = Some(placed.rotation);
                if at == first {
                    above = placed;
                }
            }
            let now = nodes.get(at).and_then(|&node| transforms.read(node));
            let Some(now) = now.map(|now| now.rotation) else {
                return;
            };
            let from = parent.and_then(|parent| turned[parent]);
            turned[at] = Some(from.unwrap_or(Quat::IDENTITY) * now);
        }
        for &at in &joints {
            if let Some(turned) = &mut turned[at] {
                *turned = turned.slerp(turn * own[at].1, share(at)).normalize();
            }
        }
        for &at in &joints {
            let (Some(&node), Some(to)) = (nodes.get(at), turned[at]) else {
                continue;
            };
            let parent = rest.get(at).and_then(|rest| rest.0);
            let from = parent.and_then(|parent| turned[parent]);
            let from = from.unwrap_or(Quat::IDENTITY);
            edit(transforms, node, |t| {
                // The first of these joints hangs from one that is not laid
                // over the body, in the body's own space.
                let place = if at == first {
                    let is = above.transform_point(t.translation);
                    let own = turn * own[at].0;
                    let to = if looked { is.with_z(own.z) } else { own };
                    above.rotation.inverse() * (to - above.translation)
                } else {
                    self.posed.joints[at].0
                };
                t.translation = t.translation.lerp(place, share(at));
                t.rotation = (from.inverse() * to).normalize();
            });
        }
        let waist = self.build.waist();
        let stands = (!looked)
            .then(|| super::placed_in_model(transforms, (nodes, rest), waist))
            .flatten();
        let moved = stands.map(|is| is.translation - turn * own[waist].0);
        self.moved = to_model.inverse() * moved.unwrap_or(Vec3::ZERO);
    }
}

/// Whether its moves have a shot of their own for the kind of weapon `wield`.
pub(super) fn shoots(wield: u8) -> bool {
    asset_ja::droid::shoots(wield)
}

/// Which way the kick `name` goes, to the left of the way the body looks
/// (degrees).
fn kicks_to(name: &str) -> f32 {
    let name = name.trim_end_matches("_AIR");
    if name.ends_with("_B") {
        180.0
    } else if name.ends_with("_L") {
        90.0
    } else if name.ends_with("_R") {
        -90.0
    } else {
        0.0
    }
}
