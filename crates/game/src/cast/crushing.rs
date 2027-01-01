//! Force Crush on the bodies of the caster and of the victim.
//!
//! - Seen from outside, both play KOTOR 2's own animations of Force Crush. The caster turns
//!   side-on, stretches its left hand out to the enemy, lifts it, closes the hand and pulls
//!   the arm down. The victim is lifted, crushed and slammed to the ground. More movement is
//!   added on top of both animations (`asset_ja::act::crush`).
//! - A player's cast lasts longer than the animations, so they go slower while the victim
//!   rises (`crush::Moment`, `Lasts`). It rises higher then than in KOTOR 2, but not through a
//!   ceiling.
//! - The victim goes on in its animation until it was slammed onto its feet and its legs are
//!   broken, although the sim has it fall or die a moment earlier (`slams`). It is a ragdoll
//!   from then on, whether it lives or dies (`ragdoll::World::drop_broken`).
//! - In real-time combat the caster may walk during the cast, and the animation has no
//!   steps. The hips and the legs then go on walking, and only the trunk, the head and the
//!   arms play the animation (`Below`).
//! - The hand points where the caster looks, also while the legs face another way.
//! - A caster that is looked through its own eyes does not play the animation, because the
//!   left shoulder would come before the eyes. Only its left arm does. The hand goes where the
//!   eyes would see it in the animation, turned as it is there (`own_arm`), and its fingers
//!   close as they do there (`own_hand`).
//! - A victim that is looked through its own eyes plays KOTOR 2's animation alone, so that
//!   the view does not shake.
//! - A caster whose weapons are put away takes them out only after the cast (`casts`). Its
//!   right hand goes to the belt as the cast ends (`crush::RightHand`) and takes the weapon
//!   there. Before the own eyes that is a tenth of a second later (`Weapon`).
//! - The head of either turns by itself (`Crush::head`). A head model that hangs on a body
//!   has a neck of its own, and that is the node which turns.

use asset_ja::act::crush::{self, Body, Joint, Moment, OwnHand, RightHand};
use asset_ja::rig::{HandTurn, Side, Touch};
use bevy::prelude::*;

use super::{BodyRig, Rest, Transforms, edit, placed_in_model, turn_in_model};
use crate::head_look::{Head, HeadBone, Hold};
use crate::scene::Animator;
use sim::combat::idle::Acting;

/// The joints that turn the trunk: the lower one at the waist, and the upper one that
/// has the arms and the head.
const TRUNK: [&str; 2] = ["torso_g", "torsoupr_g"];
/// The left hand's joint, and the node in it that a weapon hangs at.
const HAND: [&str; 2] = ["lhand_g", "lhand"];
/// How long the legs take from the walk into the animation's stand and back (seconds).
const EASES_S: f32 = 0.2;
/// A gap between two frames (seconds) past which nothing is eased.
const GAP_S: f32 = 0.5;
/// How long after its animation a body still counts as crushed when it falls (ms).
const FALLS_WITHIN_MS: f64 = 250.0;
/// How the own left hand of a caster comes before its eyes (`Crush::own_arm`).
///
/// - How far to the right of its place in the animation it is, and how far under it (metres).
///   With these the raised hand stands to the left of the middle of the view.
/// - How much is left of its height over the middle of the view (a share), so that the
///   fingers stay in the view at the top of the lift.
/// - The furthest that it is ahead of the eyes (metres). The animation stands side-on with
///   the left shoulder ahead, and a body that is looked through does not, so its arm does not
///   reach as far. What is further away comes nearer along the line from the eyes, and stays
///   where it is in the view.
/// - How much of its length the arm is stretched to at most (`Touch::stretch`), so that the
///   elbow stays bent and the forearm stands upright under the raised hand, and how far the
///   collar turns for that (degrees, `Touch::shrugs`).
/// - How far the elbow swings to under the hand (`Touch::elbow`).
/// - How far the chest turns to the right (degrees, `Touch::chest`). The left shoulder comes
///   ahead then, as it is in the animation, so the arm rises from the lower edge of the
///   picture and not from its left edge.
const OWN_HAND: [f32; 8] = [-0.02, 0.13, 0.40, 0.50, 0.88, 60.0, 0.9, 42.0];
/// Which way the own shoulder goes for that from the collar (to the right, ahead and up,
/// `Touch::shoulder`). It comes ahead under the view, as the shoulder of the animation does.
/// Drawn toward the hand, it would come into the lower left corner of the picture.
const OWN_SHOULDER: [f32; 3] = [-0.35, 0.80, -0.50];
/// The tangent of half the height of the view that `OWN_HAND` is for, which is 75° high. In a
/// narrower view the hand is nearer to the middle, so that it is in the same part of the
/// picture.
const VIEW_TALL: f32 = 0.767;
/// From when on in the cast the own hand is in its place in full (seconds). Before that it
/// comes there from where the pose has it.
const OWN_THERE_S: f32 = 0.6;
/// How fast the own fist sinks out of the view after the cast (metres a second), and how far
/// (metres). From when until when it then goes over to where the pose has it (seconds). The
/// pose under it has the arm still raised for a while after the cast.
const LEAVES_M_S: f32 = 1.5;
const LEAVES_M: f32 = 0.35;
const LETS_GO_S: [f32; 2] = [0.45, 0.75];

/// Whether the body `at` casts Force Crush at `ms` (sim ms).
pub(super) fn casts(at: &super::Blended, ms: f64) -> bool {
    (at.fighter.as_ref())
        .and_then(|fighter| fighter.acting)
        .is_some_and(|acting| {
            acting.animation == crate::acting::CRUSHING && acting.playing(ms.max(0.0) as u64)
        })
}

/// How long after the cast a caster that is looked through its own eyes takes the weapons that
/// were put away (ms). JA's pose has the right arm still raised until then, and a lit blade
/// would flash in the corner of the view.
const TAKES_MS: f64 = 110.0;

/// What a caster's right hand has to do with a weapon.
#[derive(Default)]
pub(super) struct Weapon {
    /// That from when its animation began, for as long as any of it shows.
    hand: Option<RightHand>,
    /// When it last cast with its weapons put away (ms).
    cast: Option<f64>,
}

impl Weapon {
    /// Whether weapons that are put away stay on the belt at `ms`. `casts` says that the body
    /// casts then, and `looked` that it is looked through its own eyes.
    pub(super) fn waits(&mut self, casts: bool, looked: bool, ms: f64) -> bool {
        if casts {
            self.cast = Some(ms);
        }
        let waits = if looked { TAKES_MS } else { 0.0 };
        casts || (self.cast).is_some_and(|cast| (0.0..waits).contains(&(ms - cast)))
    }
}

/// The left hand of a caster that is looked through its own eyes, as they last saw it cast.
pub(super) struct OwnCast {
    /// When that was (its own clock, ms).
    at: f64,
    hand: OwnHand,
    /// How its fingers were turned.
    fingers: Vec<(Entity, Quat)>,
}

impl OwnCast {
    /// How long ago that was at `ms` (seconds).
    fn since(&self, ms: f64) -> f32 {
        ((ms - self.at) / 1000.0) as f32
    }

    /// How much of its place in the cast the hand still has at `ms` (0 to 1).
    fn held(&self, ms: f64) -> f32 {
        let [from, to] = LETS_GO_S;
        1.0 - smooth((self.since(ms) - from) / (to - from))
    }

    /// Whether it still has any of it.
    pub(super) fn lasts(&self, ms: f64) -> bool {
        (0.0..LETS_GO_S[1]).contains(&self.since(ms))
    }
}

/// What a body plays: a clip, how far in it is (seconds) and how much of it shows (0 to 1).
pub(super) type Shown<'a> = (&'a Animator, f32, f32);

/// What a body of Force Crush plays: its animation, the moment of the cast and how much of the
/// animation shows (0 to 1).
type Casts<'a> = (&'a Animator, Moment, f32);

/// How long a body casts or is crushed, and how much higher than in KOTOR 2's animation there is
/// room for a victim. It is kept for as long as any of it shows.
#[derive(Clone, Copy)]
pub(super) struct Lasts {
    /// How much longer the cast is than the animations (seconds, `Moment::longer`).
    longer: f32,
    /// `Moment::room`, once it is known.
    room: Option<f32>,
    /// When the body was caught (sim ms).
    caught: u64,
}

impl Default for Lasts {
    fn default() -> Lasts {
        Lasts {
            longer: 0.0,
            room: None,
            caught: u64::MAX,
        }
    }
}

/// How high the head of a victim is that is lifted as in KOTOR 2's animation, and how much more
/// room one needs that is lifted as high as a player's is (metres over the ground).
const NEEDS_M: [f32; 2] = [2.45, 1.0];
/// Between which heights over the ground under a victim something may be in its way (metres).
pub(super) const LOOKS_UP_M: [f32; 2] = [1.2, 4.0];

impl Lasts {
    /// Follows the cast that the body plays (`acting`), if it plays one.
    pub(super) fn follow(&mut self, acting: Option<Acting>) {
        let ours =
            |a: &Acting| [crate::acting::CRUSHING, crate::acting::CRUSHED].contains(&a.animation);
        if let Some(acting) = acting.filter(ours) {
            let whole = if acting.ms == u32::MAX {
                crush::LASTS_S
            } else {
                acting.ms as f32 / 1000.0
            };
            self.longer = (whole - crush::LASTS_S).max(0.0);
        }
    }

    /// Whether the body at `at` is caught, and nobody has looked yet for how high it can go.
    pub(super) fn wants_room(&mut self, at: &super::Blended, ms: f64) -> bool {
        use sim::combat::effects::{Modifies, state};
        let held = (at.fighter.as_ref()).and_then(|fighter| {
            (fighter.effects.running(ms.max(0.0) as u64))
                .find(|l| l.modifies == Modifies::State && l.of == state::CRUSH)
                .map(|l| l.at)
        });
        if let Some(caught) = held.filter(|&caught| caught != self.caught) {
            (self.caught, self.room) = (caught, None);
        }
        held.is_some() && self.room.is_none()
    }

    /// There are `clear` metres between the ground under the victim and what is over it.
    pub(super) fn has_room(&mut self, clear: f32) {
        let [low, more] = NEEDS_M;
        self.room = Some(((clear - low) / more).clamp(0.0, 1.0));
    }

    /// The cast `since` seconds after it began.
    fn at(self, since: f32) -> Moment {
        Moment {
            since,
            longer: self.longer,
            room: self.room.unwrap_or(1.0),
        }
    }
}

/// A body's joints: its nodes' entities and its rig.
type Joints<'a> = (&'a [Entity], &'a BodyRig);

/// Whether `clip` is the one of animation `wanted` (`acting::clips`).
fn plays(clip: &Animator, wanted: u16) -> bool {
    crate::acting::clips()
        .find(|&(animation, _)| animation == wanted)
        .is_some_and(|(_, name)| clip.name().eq_ignore_ascii_case(name))
}

/// Force Crush on one body in one frame.
#[derive(Default)]
pub(super) struct Crush<'a> {
    /// The caster's animation, on a body seen from outside.
    caster: Option<Casts<'a>>,
    /// The same of the victim's animation, and whether it is looked through its own eyes.
    victim: Option<((Moment, f32), bool)>,
    /// What a caster would play that is looked through its own eyes.
    own: Option<Casts<'a>>,
    /// How far the caster's legs walk (0 to 1), and the turn (about the model's up axis)
    /// from the way they face to the way that the caster looks.
    walks: f32,
    turn: Quat,
    /// A number of the body's own, so that two victims do not move alike.
    who: f32,
    /// What the caster's right hand has to do with a weapon.
    weapon: RightHand,
    /// Whether the body has a head that turns by itself (`head`).
    has_head: bool,
}

impl<'a> Crush<'a> {
    /// Finds it among the clips that a body shows. A caster looked through its own eyes
    /// (`looked`) does not show its clip. The body has a weapon in its hand (`armed`) or has
    /// one at all (`equipped`), and it has a head that turns by itself or none (`has_head`).
    /// `weapon` keeps what its right hand has to do, and `lasts` how long the cast is. The
    /// animations go slower in a longer one, so their moment in `shown` becomes another one.
    pub(super) fn of(
        shown: &mut Vec<Shown<'a>>,
        looked: bool,
        root: Entity,
        (armed, equipped, has_head): (bool, bool, bool),
        (weapon, lasts): (&mut Weapon, Lasts),
    ) -> Crush<'a> {
        let find =
            |shown: &[Shown], wanted| shown.iter().position(|(clip, ..)| plays(clip, wanted));
        // What the body of clip `n` plays. The clip itself goes to the moment that it shows then.
        let casts_at = |shown: &mut [Shown<'a>], n: usize| -> Casts<'a> {
            let (clip, since, weight) = shown[n];
            let moment = lasts.at(since);
            shown[n].1 = moment.clip().clamp(0.0, clip.length());
            (clip, moment, weight)
        };
        let victim = find(shown, crate::acting::CRUSHED);
        if let Some((_, since, weight)) = victim.and_then(|n| shown.get_mut(n)) {
            *weight *= crush::catches(*since);
        }
        let victim = victim.map(|n| casts_at(shown, n));
        let victim = victim.map(|(_, moment, weight)| ((moment, weight), looked));
        let found = find(shown, crate::acting::CRUSHING);
        let casts = found.map(|n| casts_at(shown, n));
        let caster = casts.filter(|_| !looked);
        let now = match (armed, equipped) {
            (true, _) => RightHand::Holds,
            (false, true) => RightHand::Takes,
            (false, false) => RightHand::Free,
        };
        // The weapon is in the hand before the animation is gone. The hand would jump from the
        // belt to where the animation has it then.
        weapon.hand = caster.map(|_| weapon.hand.unwrap_or(now));
        Crush {
            caster,
            victim,
            own: (found.filter(|_| looked)).and_then(|n| {
                shown.remove(n);
                casts
            }),
            who: number_of(root),
            weapon: weapon.hand.unwrap_or(now),
            has_head,
            ..Crush::default()
        }
    }

    /// Whether it is on a body at all.
    fn on(&self) -> bool {
        self.caster.is_some() || self.victim.is_some()
    }

    /// The victim of the power, drawn at `ms`. None for any other body.
    pub(super) fn crushed(&self, ms: f64) -> Option<Crushed> {
        (self.victim).map(|((moment, _), _)| Crushed { at: ms, moment })
    }

    /// Whether a caster's legs walk, whose pose the animation does not have.
    pub(super) fn walks(&self) -> bool {
        self.caster.is_some() && self.walks > 0.0
    }

    /// Follows the caster's legs at `ms`: `moving` or not, `aside` degrees to the right of
    /// where the caster looks.
    pub(super) fn follow(&mut self, legs: &mut Walks, moving: bool, aside: f32, ms: f64) {
        self.walks = legs.follow(self.caster.is_some(), moving, ms);
        let shows = self.caster.map_or(0.0, |(_, _, weight)| weight);
        let aside = (aside + 180.0).rem_euclid(360.0) - 180.0;
        self.turn = Quat::from_rotation_z((aside * shows).to_radians());
    }

    /// The joints of the legs before the clips are laid over the body.
    pub(super) fn before(&self, transforms: &impl Transforms, body: Joints) -> Option<Below> {
        self.caster.and_then(|_| Below::of(transforms, body))
    }

    /// Adds the rest once the clips lie over the body.
    pub(super) fn after<T: Transforms>(
        &self,
        below: Option<Below>,
        transforms: &mut T,
        (nodes, rig): Joints,
    ) {
        if !self.on() {
            return;
        }
        if let Some(shown) = self.caster {
            bend_fingers(shown, transforms, (nodes, rig));
        }
        let mut body = Drawn {
            transforms,
            nodes,
            rig,
            has_head: self.has_head,
        };
        if let Some((_, moment, weight)) = self.caster {
            crush::caster(&mut body, moment, weight, self.weapon);
        }
        if let Some(((moment, weight), false)) = self.victim {
            crush::victim(&mut body, moment, weight, self.who);
        }
        if let Some(below) = below {
            below.walk_on(self.walks, self.turn, body.transforms, (nodes, &rig.rest));
        }
    }

    /// Turns the head `bone` of the caster or of the victim at `ms`. `level` holds it as far as
    /// the animation does not show yet, or no longer does. False for any other body, whose head
    /// goes on as it does without a cast.
    pub(super) fn head<T: Transforms>(
        &self,
        head: &mut Head,
        (bone, ms): (&HeadBone, f64),
        level: Hold,
        transforms: &mut T,
    ) -> bool {
        let shows = match (self.caster, self.victim) {
            (Some((_, _, weight)), _) | (None, Some(((_, weight), _))) => weight,
            _ => 0.0,
        };
        let level = Hold {
            share: level.share * (1.0 - shows.clamp(0.0, 1.0)),
            ..level
        };
        // The animation faces the way that the caster looks, and its legs may face another.
        let (faces, turns): (Quat, &dyn Fn(&mut HeadOnly)) = match (self.caster, self.victim) {
            (Some((_, at, weight)), _) => (self.turn, &move |body: &mut HeadOnly| {
                crush::caster_head(body, at, weight);
            }),
            (None, Some(((at, weight), false))) => (Quat::IDENTITY, &move |body: &mut HeadOnly| {
                crush::victim_head(body, at, weight, self.who);
            }),
            _ => return false,
        };
        let turn = |stands: Quat| {
            let mut only = HeadOnly {
                stands: (faces.inverse() * stands).normalize(),
                turned: Quat::IDENTITY,
            };
            turns(&mut only);
            (faces * only.turned * faces.inverse()).normalize()
        };
        head.turn_by(turn, (bone, ms), level, transforms);
        true
    }

    /// Where the left hand of a caster goes that is looked through its own eyes, at `ms`. The
    /// eyes are at `eyes` in the space of its model, look along `axes` (ahead, to the right
    /// and up), and see `view` (the tangents of half its height and of half its width). `out`
    /// says how far the hand is held out for the cast (0 to 1).
    ///
    /// Once the cast is over the fist sinks out of the view from where it was `last`.
    pub(super) fn own_arm<T: Transforms>(
        &self,
        last: &mut Option<OwnCast>,
        (eyes, axes, view): (Vec3, [Vec3; 3], [f32; 2]),
        (out, ms): (f32, f64),
        transforms: &mut T,
        body: Joints,
    ) -> Option<Touch> {
        let own = self.own_now();
        if let Some(own) = own
            && let Some(hand) = animated_hand(own, transforms, body)
        {
            let fingers = last.take().map_or(Vec::new(), |last| last.fingers);
            *last = Some(OwnCast {
                at: ms,
                hand,
                fingers,
            });
        }
        let last = last.as_ref().filter(|last| last.lasts(ms))?;
        let held = own.map_or(last.held(ms), |own| own_there(own, out));
        let sinks = (LEAVES_M_S * last.since(ms)).min(LEAVES_M);
        let [aside, under, high, reach, stretch, shrugs, hangs, turns] = OWN_HAND;
        let wrist = last.hand.wrist * (reach / last.hand.wrist.y.max(reach));
        let narrow = view[0] / VIEW_TALL;
        let over = if wrist.z > 0.0 { high } else { 1.0 };
        let wrist = Vec3::new(
            wrist.x * narrow + aside,
            wrist.y,
            wrist.z * narrow * over - under - sinks,
        );
        let [ahead, right, up] = axes;
        let to_model = |v: Vec3| right * v.x + ahead * v.y + up * v.z;
        Some(Touch {
            side: Side::Left,
            target: eyes + to_model(wrist),
            weight: held,
            window: None,
            hand: Some(HandTurn {
                fingers: to_model(last.hand.fingers),
                palm: to_model(last.hand.palm),
                weight: held,
            }),
            stretch,
            shrugs: shrugs.to_radians(),
            shoulder: Some(to_model(OWN_SHOULDER.into())),
            chest: -turns.to_radians(),
            elbow: Some((to_model(Vec3::new(-0.2, 0.0, -1.0)), hangs)),
        })
    }

    /// Closes the outstretched hand of a caster looked through its own eyes, as far as it is
    /// held out at `ms` (`out`, 0 to 1). Nothing else of the body moves. The fist stays closed
    /// as it sinks out of the view (`own_arm`), so its fingers are kept in `last`.
    pub(super) fn own_hand<T: Transforms>(
        &self,
        last: &mut Option<OwnCast>,
        (out, ms): (f32, f64),
        transforms: &mut T,
        (nodes, rig): Joints,
    ) {
        let Some(last) = last.as_mut().filter(|last| last.lasts(ms)) else {
            return;
        };
        let Some(own) = self.own_now() else {
            let held = last.held(ms);
            for &(finger, turn) in &last.fingers {
                edit(transforms, finger, |t| {
                    t.rotation = t.rotation.slerp(turn, held).normalize();
                });
            }
            return;
        };
        let (clip, moment, weight) = own;
        let weight = weight * own_there(own, out);
        let fingers = bend_fingers((clip, moment, weight), transforms, (nodes, rig));
        let mut body = Drawn {
            transforms: &mut *transforms,
            nodes,
            rig,
            has_head: true,
        };
        crush::hand(&mut body, moment, weight);
        last.fingers = (fingers.into_iter())
            .filter_map(|finger| Some((finger, transforms.read(finger)?.rotation)))
            .collect();
    }

    /// What a caster plays that is looked through its own eyes, while the cast lasts. The
    /// animation shows a little longer.
    fn own_now(&self) -> Option<Casts<'a>> {
        self.own
            .filter(|&(_, moment, _)| moment.clip() < crush::LASTS_S - 0.005)
    }
}

/// Bends the fingers of the left hand as the caster's animation has them, a little earlier or
/// later than the rest of it (`crush::fingers_at`). Nothing else of the body moves. Gives back
/// the fingers' nodes.
fn bend_fingers<T: Transforms>(
    (clip, moment, weight): Casts,
    transforms: &mut T,
    (nodes, rig): Joints,
) -> Vec<Entity> {
    let [hand, hook] = HAND.map(|name| named(rig, name));
    let Some(hand) = hand else {
        return Vec::new();
    };
    let finger = |node: usize| {
        node != hand
            && hangs_on(&rig.rest, node, hand)
            && !hook.is_some_and(|hook| hangs_on(&rig.rest, node, hook))
    };
    let others = Kept::of(transforms, nodes, |node| !finger(node));
    clip.pose_over(crush::fingers_at(moment), weight, transforms);
    others.put_back(1.0, transforms, nodes);
    (nodes.iter().enumerate())
        .filter(|&(node, _)| finger(node))
        .map(|(_, &entity)| entity)
        .collect()
}

/// How far the own hand is in its place in the cast that `own` shows (0 to 1), while it is held
/// out by `out`.
fn own_there((_, moment, _): Casts, out: f32) -> f32 {
    out.max(smooth(moment.since / OWN_THERE_S - 1.0))
}

/// A body in the hold of Force Crush: when it was last drawn so (ms), and at which moment of the
/// cast.
#[derive(Clone, Copy)]
pub(super) struct Crushed {
    at: f64,
    moment: Moment,
}

impl Crushed {
    /// The moment of the cast that it would be at `ms`, and when it goes limp (ms,
    /// `crush::LIMP_S`). None for one that did not fall out of that hold, but fell at another
    /// time (`fell`, ms).
    pub(super) fn goes_on(self, fell: f64, ms: f64) -> Option<(Moment, f64)> {
        let thrown = (self.at - fell).abs() < FALLS_WITHIN_MS;
        thrown.then(|| {
            let since = self.moment.since + ((ms - self.at) / 1000.0).max(0.0) as f32;
            let limp = self.moment.since_of(crush::LIMP_S) - self.moment.since;
            let moment = Moment {
                since,
                ..self.moment
            };
            (moment, self.at + f64::from(limp) * 1000.0)
        })
    }
}

/// Poses a victim that the power threw to the ground as it is at `moment` of the cast. The
/// animation goes on until the body is limp (`crush::LIMP_S`), and it stays in the pose that it
/// has then. `root` is its own. Whether it is the mirror image of others is returned
/// (`crush::mirrored`).
pub(super) fn slams<T: Transforms>(
    clip: &Animator,
    moment: Moment,
    transforms: &mut T,
    (nodes, rig): Joints,
    root: Entity,
) -> bool {
    at_rest(transforms, (nodes, rig));
    let limp = moment.since_of(crush::LIMP_S);
    let moment = Moment {
        since: moment.since.min(limp),
        ..moment
    };
    let seconds = moment.clip().min(crush::LASTS_S - 0.01);
    clip.pose_over(seconds, 1.0, transforms);
    let mut body = Drawn {
        transforms,
        nodes,
        rig,
        has_head: false,
    };
    let who = number_of(root);
    crush::victim(&mut body, moment, 1.0, who);
    crush::mirrored(who).0
}

/// Puts all joints of a body where they are at rest.
fn at_rest<T: Transforms>(transforms: &mut T, (nodes, rig): Joints) {
    for (node, &entity) in nodes.iter().enumerate() {
        if let Some(&(_, place, turn)) = rig.rest.get(node) {
            edit(transforms, entity, |t| {
                (t.translation, t.rotation) = (place, turn);
            });
        }
    }
}

/// How the eyes would see the left hand of the body `nodes` with `rig` in the animation `own`
/// (`crush::own_hand`). The body stands as it did afterwards.
fn animated_hand<T: Transforms>(
    (clip, moment, _): Casts,
    transforms: &mut T,
    (nodes, rig): Joints,
) -> Option<OwnHand> {
    let was = Kept::all(transforms, nodes);
    at_rest(transforms, (nodes, rig));
    clip.pose_over(moment.clip().min(crush::HOLDS_S), 1.0, transforms);
    let body = Drawn {
        transforms: &mut *transforms,
        nodes,
        rig,
        has_head: false,
    };
    let hand = crush::own_hand(&body, moment);
    was.put_back(1.0, transforms, nodes);
    hand
}

/// A number of a body's own, so that two victims do not move alike.
fn number_of(root: Entity) -> f32 {
    (root.index_u32() % 61) as f32
}

/// A drawn body, as `asset_ja::act::crush` turns its joints.
struct Drawn<'a, T> {
    transforms: &'a mut T,
    nodes: &'a [Entity],
    rig: &'a BodyRig,
    /// Whether its head turns by itself (`Crush::head`), so that it is not turned here.
    has_head: bool,
}

/// A body of which only the head is there: how its clips have it turned, and how much further
/// it has been turned since.
struct HeadOnly {
    stands: Quat,
    turned: Quat,
}

impl Body for HeadOnly {
    fn at(&self, _: Joint) -> Option<Vec3> {
        None
    }

    fn turned(&self, joint: Joint) -> Option<Quat> {
        (joint == Joint::Head).then(|| (self.turned * self.stands).normalize())
    }

    fn turn(&mut self, joint: Joint, turn: Quat) {
        if joint == Joint::Head {
            self.turned = (turn * self.turned).normalize();
        }
    }

    fn shift(&mut self, _: Vec3) {}
}

impl<T: Transforms> Drawn<'_, T> {
    fn node(&self, joint: Joint) -> Option<usize> {
        if joint == Joint::Head && self.has_head {
            return None;
        }
        joint
            .names()
            .into_iter()
            .find_map(|name| named(self.rig, name))
    }

    fn placed(&self, node: usize) -> Option<Transform> {
        placed_in_model(&*self.transforms, (self.nodes, &self.rig.rest), node)
    }
}

impl<T: Transforms> Body for Drawn<'_, T> {
    fn at(&self, joint: Joint) -> Option<Vec3> {
        self.placed(self.node(joint)?).map(|at| at.translation)
    }

    fn turned(&self, joint: Joint) -> Option<Quat> {
        let node = self.node(joint)?;
        let rest = crate::scene::to_mat4(&self.rig.ir.nodes.get(node)?.world)
            .to_scale_rotation_translation()
            .1;
        Some((self.placed(node)?.rotation * rest.inverse()).normalize())
    }

    fn turn(&mut self, joint: Joint, turn: Quat) {
        if let Some(node) = self.node(joint) {
            turn_in_model(self.transforms, (self.nodes, &self.rig.rest), node, turn);
        }
    }

    fn shift(&mut self, by: Vec3) {
        let Some(node) = self.node(Joint::Hips) else {
            return;
        };
        let above = (self.rig.rest.get(node).and_then(|rest| rest.0))
            .and_then(|parent| self.placed(parent))
            .map_or(Quat::IDENTITY, |parent| parent.rotation);
        if let Some(&entity) = self.nodes.get(node) {
            edit(self.transforms, entity, |t| {
                t.translation += above.inverse() * by;
            });
        }
    }
}

fn smooth(share: f32) -> f32 {
    let share = share.clamp(0.0, 1.0);
    share * share * (3.0 - 2.0 * share)
}

/// How far a caster's legs walk (0 to 1), eased.
#[derive(Default)]
pub(super) struct Walks {
    share: f32,
    at: Option<f64>,
}

impl Walks {
    /// Follows the body at `ms`: whether it `casts`, and whether it is `moving`. A cast
    /// begins with the legs as they are.
    fn follow(&mut self, casts: bool, moving: bool, ms: f64) -> f32 {
        let wanted = f32::from(u8::from(moving));
        let since = (self.at.replace(ms)).map_or(f32::MAX, |at| ((ms - at) / 1000.0) as f32);
        if casts && (0.0..GAP_S).contains(&since) {
            let step = since / EASES_S;
            self.share += (wanted - self.share).clamp(-step, step);
        } else {
            self.share = wanted;
        }
        smooth(self.share)
    }
}

/// The node of `rig`'s model called `wanted`.
fn named(rig: &BodyRig, wanted: &str) -> Option<usize> {
    let mut names = rig.ir.nodes.iter().map(|node| node.name.as_str());
    names.position(|name| name.eq_ignore_ascii_case(wanted))
}

/// Whether `node` is `top` or hangs on it.
fn hangs_on(rest: &Rest, node: usize, top: usize) -> bool {
    let mut at = Some(node);
    while let Some(node) = at.filter(|&node| node != top) {
        at = rest.get(node).and_then(|rest| rest.0);
    }
    at.is_some()
}

/// Joints of a body as they stood at one moment.
struct Kept(Vec<(usize, Transform)>);

impl Kept {
    /// All joints of `nodes`.
    fn all(transforms: &impl Transforms, nodes: &[Entity]) -> Kept {
        Kept::of(transforms, nodes, |_| true)
    }

    /// The joints of `nodes` that `keeps` names.
    fn of(transforms: &impl Transforms, nodes: &[Entity], keeps: impl Fn(usize) -> bool) -> Kept {
        let kept = (nodes.iter().enumerate())
            .filter(|&(node, _)| keeps(node))
            .filter_map(|(node, &entity)| Some((node, *transforms.read(entity)?)));
        Kept(kept.collect())
    }

    /// Puts them back, `share` (0 to 1) of the way.
    fn put_back(&self, share: f32, transforms: &mut impl Transforms, nodes: &[Entity]) {
        for (node, was) in &self.0 {
            if let Some(&entity) = nodes.get(*node) {
                edit(transforms, entity, |t| {
                    t.translation = t.translation.lerp(was.translation, share);
                    t.rotation = t.rotation.slerp(was.rotation, share);
                });
            }
        }
    }
}

/// The joints of a body that are not on its upper trunk, before the animation was laid
/// over the body.
pub(super) struct Below {
    trunk: [usize; 2],
    was: Kept,
}

impl Below {
    /// Reads them. None for a body without KOTOR's trunk.
    fn of(transforms: &impl Transforms, (nodes, rig): Joints) -> Option<Below> {
        let [waist, upper] = TRUNK.map(|name| named(rig, name));
        let (waist, upper) = (waist?, upper?);
        let below = |node: usize| !hangs_on(&rig.rest, node, upper);
        Some(Below {
            trunk: [waist, upper],
            was: Kept::of(transforms, nodes, below),
        })
    }

    /// Puts the joints back as far as the legs walk (`walks`, 0 to 1) after the animation
    /// was laid over the body. The trunk stays turned as the animation has it, and `turn`
    /// (about the model's up axis) further toward what the caster looks at. While the
    /// caster stands, the whole body turns so. Half of the trunk's own turn is at the waist
    /// and half above it.
    fn walk_on(
        self,
        walks: f32,
        turn: Quat,
        transforms: &mut impl Transforms,
        body: (&[Entity], &Rest),
    ) {
        let [waist, upper] = self.trunk;
        let Some(animated) = placed_in_model(transforms, body, upper) else {
            return;
        };
        let wanted = turn * animated.rotation;
        self.was.put_back(walks, transforms, body.0);
        let stands = Quat::IDENTITY.slerp(turn, 1.0 - walks);
        turn_in_model(transforms, body, 0, stands);
        for (node, share) in [(waist, 0.5), (upper, 1.0)] {
            if let Some(now) = placed_in_model(transforms, body, upper) {
                let left = Quat::IDENTITY.slerp(wanted * now.rotation.inverse(), share);
                turn_in_model(transforms, body, node, left);
            }
        }
    }
}
