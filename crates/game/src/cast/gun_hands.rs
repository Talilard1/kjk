//! The hands that hold guns, closed round them (`asset_ja::trigger`).
//!
//! - Every finger goes round the grip of the very gun that is in the hand, and the
//!   first one goes to where its trigger is. That is so before the own eyes and seen
//!   from outside, and for as long as the gun is in the hand: carried low, held up and
//!   aimed.
//! - A gun lies up to a few centimetres off the place where KOTOR hangs it, where that
//!   lets the fingers go round its grip. The weapon node of the hand stands there
//!   (`Hands::in_hands`), so what aims the gun aims it from there.
//! - How a hand holds a gun takes some milliseconds to work out. It is done once for
//!   each body, hand and gun, on another thread. The hand closes when it is known.
//! - The left hand under a rifle, a bowcaster or a repeating blaster closes round it the
//!   same way, as far as it is on the gun.
//! - The left hand on a pistol in both hands holds it as a trained shooter does. Its palm
//!   fills the open side of the grip, its fingers go over those of the right hand, and
//!   both thumbs point ahead along the side of the pistol. The hand comes to the pistol from where its forearm is, so how it is
//!   turned there differs, and the hold is worked out for the way that it is turned
//!   (`Hands::turned`).
//! - A body without fingers of KOTOR's kind keeps the hand that it has.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, PoisonError};

use asset_ja::rig::{PALM, Side, SupportWay};
use asset_ja::trigger::{Hold, OpenHand, Other, Stock};
use asset_odyssey::model::ModelIr;
use bevy::prelude::*;
use bevy::tasks::{AsyncComputeTaskPool, TaskPool};

use super::{Rest, Transforms, edit};
use crate::weapons::WEAPON_NODES;

/// How long the fingers take to close round a gun and to open again (seconds, the time
/// constant).
const CLOSES_S: f32 = 0.06;
/// A gap between two frames (seconds) past which nothing is eased.
const GAP_S: f32 = 0.5;
/// A gun that is drawn smaller before the eyes (`weapons::eye_scale`) has its hold
/// worked out in steps of this size, as a share of its model's size.
const SCALE_STEP: f32 = 0.1;

/// Something that is worked out once and kept.
enum Kept<V> {
    /// It is being worked out.
    Asked,
    /// None where there is nothing to find.
    Done(Option<Arc<V>>),
}

type Table<K, V> = Mutex<BTreeMap<K, Kept<V>>>;

/// What `table` has for `key`. The first time it is asked for, `work` says what is to be
/// done for it on another thread, and there is nothing until that is done.
fn once<K, V, W>(table: &'static Table<K, V>, key: K, work: impl FnOnce() -> W) -> Option<Arc<V>>
where
    K: Ord + Copy + Send + 'static,
    V: Send + Sync + 'static,
    W: FnOnce() -> Option<V> + Send + 'static,
{
    let mut kept = table.lock().unwrap_or_else(PoisonError::into_inner);
    match kept.get(&key) {
        Some(Kept::Done(value)) => return value.clone(),
        Some(Kept::Asked) => return None,
        None => kept.insert(key, Kept::Asked),
    };
    drop(kept);
    let work = work();
    AsyncComputeTaskPool::get_or_init(TaskPool::new)
        .spawn(async move {
            let value = Kept::Done(work().map(Arc::new));
            (table.lock().unwrap_or_else(PoisonError::into_inner)).insert(key, value);
        })
        .detach();
    None
}

/// The shapes of the grips of guns, by the model of the gun.
static STOCKS: Table<u64, Stock> = Mutex::new(BTreeMap::new());
/// How each body holds each gun: by its model, whether it is the left hand, the gun,
/// and how large the gun is (`SCALE_STEP`).
static HOLDS: Table<(usize, bool, u64, u8), Hold> = Mutex::new(BTreeMap::new());
/// How each body holds each long gun from below with its left hand: by the model of the
/// body, the gun, whether it is looked at through the own eyes, and how far ahead of the grip
/// the hand holds it (millimetres). That place is not the same in both views
/// (`GunShape::foregrip_outside`), and neither is how the hand runs (`under`).
static UNDERS: Table<(usize, u64, bool, i32), Other> = Mutex::new(BTreeMap::new());
/// How each body holds each pistol with its left hand too: by the model of the body, the
/// gun, how large it is, and how the hand is turned (`TURN_STEP_DEG`).
static BESIDES: Table<(usize, u64, u8, [i8; 2]), Other> = Mutex::new(BTreeMap::new());
/// The open left hand of each body.
static OPENS: Table<usize, OpenHand> = Mutex::new(BTreeMap::new());

/// The hold of the left hand on a pistol is worked out for turns of the hand in steps of
/// this size (degrees). The hand goes over to another one of them once it is turned this
/// much further than half of a step.
const TURN_STEP_DEG: f32 = 12.0;
const TURN_KEEPS_DEG: f32 = 2.5;
/// The turns that they are worked out for: down, and to the right, in steps.
const TURNS: [(i8, i8); 2] = [(-1, 5), (-2, 3)];
/// How the hand is turned before that is known: before the eyes, and seen from outside.
const TURNED_FIRST: [[i8; 2]; 2] = [[3, 0], [1, 1]];

/// The grip of a gun for the hands that hold it: which gun it is, and how large it is
/// drawn, as a share of its model's size.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GunGrip {
    gun: u64,
    scale: f32,
}

impl GunGrip {
    /// The grip of `gun`, whose barrel runs along `barrel` with `up` its up. None for a
    /// model that was not read from a file.
    pub(crate) fn of(gun: &ModelIr, barrel: Vec3, up: Vec3) -> Option<GunGrip> {
        if gun.id == 0 {
            return None;
        }
        let read = || {
            let gun = gun.clone();
            move || Stock::of(&gun, barrel, up)
        };
        once(&STOCKS, gun.id, read);
        Some(GunGrip {
            gun: gun.id,
            scale: 1.0,
        })
    }

    /// The same gun drawn `scale` times as large.
    pub(crate) fn scaled(self, scale: f32) -> GunGrip {
        GunGrip {
            scale: self.scale * scale,
            ..self
        }
    }

    /// Its shape, once it has been read.
    fn stock(self) -> Option<Arc<Stock>> {
        match STOCKS
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&self.gun)
        {
            Some(Kept::Done(stock)) => stock.clone(),
            _ => None,
        }
    }

    /// How large it is, in steps of `SCALE_STEP`.
    fn steps(self) -> u8 {
        (self.scale / SCALE_STEP).round().clamp(1.0, 50.0) as u8
    }

    /// How the hand on the side `side` of `body` holds it. None until that is known,
    /// and for a hand that cannot close round it.
    fn held_by(self, body: &'static ModelIr, side: Side) -> Option<Arc<Hold>> {
        let stock = self.stock()?;
        let steps = self.steps();
        let left = side == Side::Left;
        let key = (std::ptr::from_ref(body) as usize, left, self.gun, steps);
        once(&HOLDS, key, || {
            let stock = stock.scaled(f32::from(steps) * SCALE_STEP);
            let node = WEAPON_NODES[usize::from(left)];
            move || asset_ja::trigger::hold(body, node, &stock)
        })
    }
}

/// A long gun that the left hand holds from below: its grip, the place that the hand is
/// asked to hold, and its barrel and its up.
#[derive(Debug, Clone, Copy)]
pub(super) struct Below {
    pub grip: GunGrip,
    pub at: Vec3,
    pub barrel: Vec3,
    pub up: Vec3,
    pub way: SupportWay,
    /// Whether the four fingers find their ways round the gun together (`trigger::under`). Those
    /// of HK-47 are wider than a person's and would go through each other.
    pub together: bool,
}

/// How the left hand runs under a long gun: `looked` at through the own eyes, or seen from
/// outside.
pub(super) fn under(looked: bool) -> SupportWay {
    if looked {
        SupportWay::Under
    } else {
        SupportWay::UnderAcross
    }
}

impl Below {
    /// How the left hand of `body` holds it.
    fn held_by(self, body: &'static ModelIr) -> Option<Arc<Other>> {
        let stock = self.grip.stock()?;
        let ahead = (self.at.dot(self.barrel) * 1000.0).round() as i32;
        let looked = self.way == SupportWay::Under;
        let key = (
            std::ptr::from_ref(body) as usize,
            self.grip.gun,
            looked,
            ahead,
        );
        once(&UNDERS, key, || {
            let (way, facing) = self.way.hand(self.barrel, self.up);
            let place = (self.at, way, facing);
            move || {
                let together = self.together;
                asset_ja::trigger::under(body, WEAPON_NODES[1], &stock, place, PALM, together)
            }
        })
    }
}

/// A pistol that both hands hold: its grip, and its barrel and its up.
#[derive(Debug, Clone, Copy)]
pub(super) struct Both {
    pub grip: GunGrip,
    pub barrel: Vec3,
    pub up: Vec3,
}

impl Both {
    /// How the left hand of `body` holds it, turned by `turned`.
    fn held_by(self, body: &'static ModelIr, turned: [i8; 2]) -> Option<Arc<Other>> {
        let stock = self.grip.stock()?;
        let hold = self.grip.held_by(body, Side::Right)?;
        let steps = self.grip.steps();
        let key = (
            std::ptr::from_ref(body) as usize,
            self.grip.gun,
            steps,
            turned,
        );
        once(&BESIDES, key, || {
            let side = self.barrel.cross(self.up);
            let [down, right] = turned.map(|step| (f32::from(step) * TURN_STEP_DEG).to_radians());
            let level = self.barrel * right.cos() + side * right.sin();
            let way = level * down.cos() - self.up * down.sin();
            let stock = stock.scaled(f32::from(steps) * SCALE_STEP);
            move || {
                let held = (&stock, &*hold);
                asset_ja::trigger::beside(body, WEAPON_NODES[1], held, (way, side), PALM)
            }
        })
    }
}

/// The step of `TURN_STEP_DEG` for a hand that is turned by `degrees` now and was in the
/// step `was`. It stays in that one until it is turned well out of it, so that a hand that
/// sways a little keeps its hold.
fn step_of(degrees: f32, was: i8, (least, most): (i8, i8)) -> i8 {
    let steps = degrees / TURN_STEP_DEG;
    if (steps - f32::from(was)).abs() <= 0.5 + TURN_KEEPS_DEG / TURN_STEP_DEG {
        return was;
    }
    (steps.round() as i8).clamp(least, most)
}

/// What the left hand does with the gun in the right one.
#[derive(Debug, Clone, Copy)]
pub(super) enum Helps {
    Below(Below),
    Both(Both),
}

/// The open left hand of `body`. None until that is known, and for a body without one.
pub(super) fn open_hand(body: &'static ModelIr) -> Option<Arc<OpenHand>> {
    once(&OPENS, std::ptr::from_ref(body) as usize, || {
        move || OpenHand::of(body, WEAPON_NODES[1], PALM)
    })
}

/// One hand as it holds a gun.
#[derive(Debug, Clone, Default)]
struct Hand {
    /// How far it is closed round the gun (0 to 1).
    closed: f32,
    /// The turns of its fingers' nodes when it is.
    fingers: Vec<(usize, Quat)>,
    /// How far the gun then lies from where KOTOR hangs it: in the gun's own space, and
    /// in the space of the hand's bone (metres).
    seat: Vec3,
    in_hand: Vec3,
}

/// The two hands of a body, the right one first.
#[derive(Debug, Clone, Default)]
pub(super) struct Hands {
    hands: [Hand; 2],
    /// The left hand on the gun in the right one. Its `seat` is where its palm lies
    /// against the gun, in the gun's own space.
    other: Hand,
    /// How far that hand is on the gun (0 to 1), as last aimed.
    on: f32,
    /// How it is turned on a pistol, in steps of `TURN_STEP_DEG`: down, and to the right.
    turned: Option<[i8; 2]>,
    ms: Option<f64>,
}

impl Hand {
    /// Goes `by` of the way to a hold: the turns of the fingers, and how the gun lies in
    /// it. A hand that is open takes the gun as this one is held. One that is closed goes
    /// over to it.
    fn takes(&mut self, (fingers, seat, in_hand): (&[(usize, Quat)], Vec3, Vec3), by: f32) {
        let same = self.closed > 0.0
            && self.fingers.len() == fingers.len()
            && (self.fingers.iter().zip(fingers)).all(|(a, b)| a.0 == b.0);
        if same {
            for ((_, turn), (_, to)) in self.fingers.iter_mut().zip(fingers) {
                *turn = turn.slerp(*to, by).normalize();
            }
            self.seat = self.seat.lerp(seat, by);
            self.in_hand = self.in_hand.lerp(in_hand, by);
        } else {
            self.fingers = fingers.to_vec();
            (self.seat, self.in_hand) = (seat, in_hand);
        }
        self.closed += (1.0 - self.closed) * by;
    }
}

impl Hands {
    /// Goes on to `ms` (sim ms) with the hands of `body`, which hold the guns `guns`. A
    /// hand that has none lets go. One that `drops` its gun does so at once, because
    /// something else is in it now. The left hand may help with the right one's gun, as
    /// `helps` says. `looked` says that the body is looked through its own eyes.
    pub(super) fn step(
        &mut self,
        body: Option<&'static ModelIr>,
        (guns, drops): ([Option<GunGrip>; 2], [bool; 2]),
        (helps, looked): (Option<Helps>, bool),
        ms: f64,
    ) {
        let gone = self.ms.map(|was| ((ms - was) / 1000.0) as f32);
        self.ms = Some(ms);
        let gone = gone.filter(|gone| (0.0..GAP_S).contains(gone));
        let by = gone.map_or(1.0, |gone| 1.0 - (-gone / CLOSES_S).exp());
        if !matches!(helps, Some(Helps::Both(_))) {
            self.turned = None;
        }
        let first = TURNED_FIRST[usize::from(!looked)];
        let turned = self.turned.unwrap_or(first);
        let other = helps.zip(body).and_then(|(helps, body)| match helps {
            Helps::Below(below) => below.held_by(body),
            Helps::Both(both) => both.held_by(body, turned),
        });
        match other {
            Some(other) => self.other.takes((&other.fingers, other.at, Vec3::ZERO), by),
            // One that is still worked out for another turn of the hand is waited for.
            None if self.turned.is_some() && helps.is_some() => {}
            None => self.other = Hand::default(),
        }
        for (index, hand) in self.hands.iter_mut().enumerate() {
            let side = if index == 0 { Side::Right } else { Side::Left };
            let hold = guns[index]
                .zip(body)
                .and_then(|(gun, body)| gun.held_by(body, side));
            if drops[index] {
                hand.closed = 0.0;
            }
            let Some(hold) = hold else {
                hand.closed -= hand.closed * by;
                if hand.closed < 1e-3 {
                    hand.closed = 0.0;
                }
                continue;
            };
            hand.takes((&hold.fingers, hold.seat, hold.in_hand), by);
        }
    }

    /// Takes in how the left hand is turned on the pistol in the right one, as they are
    /// drawn. `way` is the way that the hand runs from its wrist to its knuckles. `gun` is
    /// how the pistol is turned, whose barrel and up are `barrel` and `up` in its own space.
    pub(super) fn turned(
        &mut self,
        (way, gun): (Vec3, Quat),
        (barrel, up): (Vec3, Vec3),
        looked: bool,
    ) {
        let way = (gun.inverse() * way).normalize_or(barrel);
        let down = -way.dot(up).clamp(-1.0, 1.0).asin();
        let right = way.dot(barrel.cross(up)).atan2(way.dot(barrel));
        let was = self.turned.unwrap_or(TURNED_FIRST[usize::from(!looked)]);
        let angles = [down, right].map(f32::to_degrees);
        self.turned = Some([0, 1].map(|k| step_of(angles[k], was[k], TURNS[k])));
    }

    /// How far the gun in the hand on the side `side` lies now from where KOTOR hangs
    /// it, in the gun's own space (metres).
    pub(super) fn seat(&self, side: Side) -> Vec3 {
        let hand = &self.hands[usize::from(side == Side::Left)];
        hand.seat * hand.closed
    }

    /// Where the left hand holds the gun in the right one. Until its hold is known that
    /// is `at` (both in the gun's own space).
    pub(super) fn helps_at(&self, at: Vec3) -> Vec3 {
        at.lerp(self.other.seat, self.other.closed)
    }

    /// Takes in how far the left hand is on the gun in the right one now (0 to 1).
    pub(super) fn on_gun(&mut self, on: f32) {
        self.on = on.clamp(0.0, 1.0);
    }

    /// The same for both hands in the space of each hand's bone (`rig::Eased::seat`).
    pub(super) fn in_hands(&self) -> [Vec3; 2] {
        self.hands.each_ref().map(|hand| hand.in_hand * hand.closed)
    }

    /// Whether the hand on the side `side` closes round its gun by this.
    pub(super) fn holds(&self, side: Side) -> bool {
        self.hands[usize::from(side == Side::Left)].closed > 0.0
    }

    /// The turns of the fingers' nodes as they are now over the turns `was` of the pose
    /// that they stand in.
    /// The left hand closes round the gun in the right one as far as it is on it.
    pub(super) fn close(&self, mut turn: impl FnMut(usize, &dyn Fn(Quat) -> Quat)) {
        let own = self.hands.iter().map(|hand| (hand, hand.closed));
        let other = (&self.other, self.other.closed * self.on);
        for (hand, share) in own.chain([other]).filter(|(_, share)| *share > 0.0) {
            for &(node, closed) in &hand.fingers {
                turn(node, &|was: Quat| was.slerp(closed, share).normalize());
            }
        }
    }

    /// Closes the hands of a body that is posed in `nodes`.
    pub(super) fn close_on(&self, nodes: &[Entity], transforms: &mut impl Transforms) {
        self.close(|node, closed| {
            if let Some(&entity) = nodes.get(node) {
                edit(transforms, entity, |t| t.rotation = closed(t.rotation));
            }
        });
    }

    /// Puts the weapon nodes of a body that a KOTOR clip poses where the guns lie in its
    /// hands. `hooks` are those nodes.
    pub(super) fn seat_on(
        &self,
        (nodes, rest): (&[Entity], &Rest),
        hooks: [Option<usize>; 2],
        transforms: &mut impl Transforms,
    ) {
        for (hand, hook) in self.hands.iter().zip(hooks) {
            let Some(node) = hook.filter(|_| hand.closed > 0.0) else {
                continue;
            };
            if let (Some(&entity), Some(&(_, place, _))) = (nodes.get(node), rest.get(node)) {
                let to = place + hand.in_hand * hand.closed;
                edit(transforms, entity, |t| t.translation = to);
            }
        }
    }
}
