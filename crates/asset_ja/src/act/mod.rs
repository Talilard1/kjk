//! How a body with a gun in its hands stands and moves, for the view alone. The sim plays JA's own
//! sequences. What is here changes only how the body is drawn meanwhile.
//!
//! It is only for a body that is seen from outside. A body that is looked through its own eyes
//! moves as JA has it.

pub mod curve;
pub mod feet;
pub mod gunner;
pub mod lean;
pub mod skel;

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use glam::{Quat, Vec3};

pub use skel::{Puppet, Skel};

use crate::angles::Angles;
use crate::g2::{Local, Player};

/// What a part of the body plays at a moment.
#[derive(Debug, Clone, Copy, Default)]
pub struct Plays<'a> {
    /// The sequence's name, in capitals (`BOTH_ROLL_F`).
    pub name: &'a str,
    /// How far through it is (0 to 1), and how long it takes in all (ms).
    pub through: f32,
    pub length_ms: f32,
    /// Its first frame, how many it has, and whether it runs from the last
    /// to the first.
    pub first: i32,
    pub count: i32,
    pub backward: bool,
}

impl Plays<'_> {
    /// What tells the sequence, and the way it runs, from any other.
    fn key(&self) -> (i32, i32) {
        let count = if self.backward {
            -self.count
        } else {
            self.count
        };
        (self.first, count)
    }
}

/// What kind of body it is, which is built and stands in its own way.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Manner {
    #[default]
    Man,
    Woman,
}

/// How a body stands with a gun, where its holder's stance is not JA's own. The
/// numbers are for JA's skeleton (metres, degrees).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Stance {
    /// How much of the stance the hips and the feet of a body that stands still
    /// have, and how much of it the chest has (0 to 1).
    pub stands: f32,
    pub trunk: f32,
    /// How far the hips sink, and how far they are turned to the right.
    pub sinks: f32,
    pub hips: f32,
    /// How far they tip forward, so that the whole trunk leans over the legs.
    pub tips: f32,
    /// How far the chest is turned to the right, and how far it bows the way it
    /// faces then. `looks` is how far it bows with a look down, the way the character
    /// looks (under 0 for a look up).
    pub chest: f32,
    pub bows: f32,
    pub looks: f32,
    /// Where each foot stands, the right one first: ahead of the middle under the
    /// hips, out to its own side, and how far its toes point out.
    pub feet: [[f32; 3]; 2],
    /// Where a left hand without a gun is, from its shoulder: ahead, out to its own
    /// side and down. The same for the way its elbow points. Then how much of that it
    /// has (0 to 1).
    pub free: ([f32; 3], [f32; 3], f32),
    /// How much of the way of the left arm is that of the animation that the legs play, while
    /// they walk or run (0 to 1). Both hands are empty in those animations, and the arm swings
    /// against the leg of its own side there.
    pub loose: f32,
    /// How far the right shoulder is brought to the stock of a long gun: to its own
    /// side, ahead and up (metres).
    pub shoulder: Vec3,
    /// How far the gun aims (0 to 1). A shot does not turn a chest that aims.
    pub aims: f32,
}

/// What the body does at a moment.
#[derive(Debug, Clone, Copy, Default)]
pub struct Moment<'a> {
    pub ms: f64,
    pub legs: Plays<'a>,
    pub torso: Plays<'a>,
    /// How it moves (metres a second): to its right, the way it looks, and up.
    pub velocity: Vec3,
    /// How far its legs are turned from the way it looks (degrees, to the left above 0).
    pub legs_off: f32,
    /// The bones that are turned over what its legs and its torso play, and how far
    /// (`Player::turn`): the look up and down, and the torso that faces ahead over legs that run
    /// to a side.
    pub turns: &'a [(usize, Angles)],
    pub grounded: bool,
    /// Where it stands in the world (metres) and the way it looks there (degrees, to the left
    /// above 0).
    pub place: Vec3,
    pub faces: f32,
    /// It fights with a blade or with its bare hands. It moves as JA has it then.
    pub melee: bool,
    pub manner: Manner,
    /// How it stands with the gun in its hands.
    pub stance: Option<Stance>,
    /// The two frames of JA's that show over what it plays in a dodge roll to a side, how far it
    /// is from the one to the other, and how much of them shows (0 to 1).
    pub dives: Option<(f32, f32, f32, f32)>,
}

/// A moment with the body as JA's animations have it then and in the next
/// moments. Many parts of the acting look ahead, and each such time is read
/// once.
pub(crate) struct Now<'a> {
    moment: &'a Moment<'a>,
    skel: &'a Skel,
    player: &'a Player<'a>,
    bodies: RefCell<Vec<(f32, Rc<Puppet>)>>,
}

impl<'a> std::ops::Deref for Now<'a> {
    type Target = Moment<'a>;

    fn deref(&self) -> &Moment<'a> {
        self.moment
    }
}

impl Now<'_> {
    /// The body `ahead` milliseconds from now, in the space of the way the
    /// character looks.
    fn body(&self, ahead: f32) -> Rc<Puppet> {
        let mut bodies = self.bodies.borrow_mut();
        if let Some((_, body)) = bodies.iter().find(|(at, _)| (at - ahead).abs() < 0.5) {
            return Rc::clone(body);
        }
        let ms = self.ms as f32 + ahead;
        let mut body = self.skel.plays(self.player, ms, self.turns);
        if let Some((low, next, share, weight)) = self.dives {
            let [low, next] = [low, next].map(|frame| self.skel.frame(self.player, frame as i32));
            body = (self.skel).mix(&body, &self.skel.mix(&low, &next, share), weight);
        }
        body.turned(Quat::from_rotation_z(self.legs_off.to_radians()));
        let body = Rc::new(body);
        bodies.push((ahead, Rc::clone(&body)));
        body
    }
}

/// A gap between two moments (seconds) past which everything starts afresh.
const GAP_S: f32 = 0.5;

/// One body's acting, from frame to frame.
#[derive(Debug, Clone)]
pub struct Act {
    skel: Arc<Skel>,
    ms: Option<f64>,
    legs_off: f32,
    gunner: gunner::Gunner,
}

impl Act {
    pub fn new(skel: Arc<Skel>) -> Act {
        Act {
            skel,
            ms: None,
            legs_off: 0.0,
            gunner: gunner::Gunner::default(),
        }
    }

    /// Takes in what the body does now, as `player` plays it. Once a frame.
    pub fn step(&mut self, player: &Player, now: &Moment) {
        let dt = self.ms.map_or(0.0, |was| ((now.ms - was) / 1000.0) as f32);
        self.ms = Some(now.ms);
        if !(0.0..GAP_S).contains(&dt) {
            self.gunner = gunner::Gunner::default();
        }
        self.legs_off = now.legs_off;
        let skel = self.skel.clone();
        let now = &Now {
            moment: now,
            skel: &skel,
            player,
            bodies: RefCell::default(),
        };
        self.gunner.step(&skel, now, dt.clamp(0.0, GAP_S));
    }

    /// Lets the body go: JA's pose shows as it is, and the next step starts afresh.
    pub fn rest(&mut self) {
        self.ms = None;
        self.gunner = gunner::Gunner::default();
    }

    /// The body goes on in another cell of the world, whose places are turned by `yaw` (degrees to
    /// the left).
    pub fn turn(&mut self, yaw: f32) {
        self.gunner.turn(yaw);
    }

    /// Whether anything of its own shows now.
    pub fn acts(&self) -> bool {
        self.gunner.acts()
    }

    /// How much of its stance its trunk has now (0 to 1, `Stance`).
    pub fn in_stance(&self) -> f32 {
        self.gunner.in_stance()
    }

    /// `pose` (`g2::Player::pose`, not yet turned to the legs' yaw) as the body is drawn now.
    pub fn apply(&self, pose: &mut [Local]) {
        if !self.acts() {
            return;
        }
        // Worked out in the space of the way the character looks.
        let off = Quat::from_rotation_z(self.legs_off.to_radians());
        let mut body = self.skel.read(pose);
        body.turned(off);
        body = self.gunner.apply(&self.skel, &body);
        body.turned(off.inverse());
        self.skel.write(&body, pose);
    }
}

/// How far off the look a gun points at most, to point at its target from where it is
/// (degrees). The camera looks over the shoulder, from higher up than the guns. In a look down at
/// the floor by the feet, what is under the crosshair is no further ahead than the muzzle or even
/// behind it. A gun nearer to its target than the first of these distances (metres, along the
/// look) points along the look, and one further than the second points at the target.
const OFF_MOST: f32 = 20.0;
const NEAR_M: (f32, f32) = (0.20, 0.90);
/// How steeply a gun points down and up at most (degrees), so that it never points back at the
/// feet of the body that holds it.
const STEEPEST: f32 = 85.0;

/// The way a gun with its muzzle at `from` points for `target`, of a body that looks along `look`
/// (`NEAR_M`, `STEEPEST`).
pub fn toward(target: Vec3, from: Vec3, look: Vec3) -> Vec3 {
    let way = target - from;
    let far = ((way.dot(look) - NEAR_M.0) / (NEAR_M.1 - NEAR_M.0)).clamp(0.0, 1.0);
    let far = far * far * (3.0 - 2.0 * far);
    let turn = Quat::from_rotation_arc(look, way.normalize_or(look));
    let (axis, angle) = turn.to_axis_angle();
    let angle = angle.min(OFF_MOST.to_radians()) * far;
    let way = (Quat::from_axis_angle(axis, angle) * look).normalize_or(look);
    let level = look.with_z(0.0).normalize_or_zero();
    let short = STEEPEST.to_radians().cos() - way.dot(level);
    (way + level * short.max(0.0)).normalize_or(look)
}
