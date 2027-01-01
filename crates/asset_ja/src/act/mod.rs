//! How a body with a gun in its hands stands, walks and runs, how a body throws a grenade,
//! and how the two bodies of Force Crush move. All of it is for the view alone. The sim plays
//! JA's own sequences and decides from them where the body is and how long a throw takes. What
//! is here changes only how the body is drawn meanwhile.
//!
//! It is only for a body that is seen from outside. A body that is looked through its own eyes
//! moves as JA has it (`cast::place`). One with a lightsaber or another blade in its hands does
//! too, unless it throws a grenade.

pub mod crush;
pub mod curve;
pub mod feet;
pub mod gunner;
pub mod lean;
pub mod skel;
pub mod throw;

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use glam::{Quat, Vec3};

pub use skel::{Puppet, Skel};
pub use throw::Throwing;

use crate::angles::Angles;
use crate::g2::{Local, Player};

/// What a part of the body plays at a moment.
#[derive(Debug, Clone, Copy, Default)]
pub struct Plays<'a> {
    /// The sequence's name, in capitals (`BOTH_ROLL_F`).
    pub name: &'a str,
    /// How far through it is (0 to 1).
    pub through: f32,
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

/// How a body stands with a gun, where that is not JA's own way. The numbers are for JA's
/// skeleton (metres, degrees).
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
    /// How that hand swings with the steps: how far ahead it goes for each metre that the
    /// right foot is ahead of the left one, and how much higher and how much further in it is
    /// for each metre that it goes ahead.
    pub swings: [f32; 3],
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
    /// How it moves (metres a second): to its right, the way it looks, and
    /// up.
    pub velocity: Vec3,
    /// How far its legs are turned from the way it looks (degrees, to the
    /// left above 0).
    pub legs_off: f32,
    /// The bones that are turned over what its legs and its torso play, and
    /// how far (`Player::turn`): the look up and down, and the torso that
    /// faces ahead over legs that run to a side.
    pub turns: &'a [(usize, Angles)],
    pub grounded: bool,
    /// Where it stands in the world (metres) and the way it looks there
    /// (degrees, to the left above 0).
    pub place: Vec3,
    pub faces: f32,
    /// It has a gun in its hands, and no blade.
    pub gun: bool,
    /// What its right hand does with a grenade.
    pub throwing: Throwing,
    pub manner: Manner,
    /// How it stands with the gun in its hands.
    pub stance: Option<Stance>,
    /// The two frames of JA's that show over what it plays in a dodge roll
    /// to a side, how far it is from the one to the other, and how much of
    /// them shows (0 to 1).
    pub dives: Option<(f32, f32, f32, f32)>,
}

/// A moment with the body as JA's animations have it then and a little later. Each such time is
/// read once.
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

/// What one body adds to JA's animations, from frame to frame.
#[derive(Debug, Clone)]
pub struct Act {
    skel: Arc<Skel>,
    ms: Option<f64>,
    legs_off: f32,
    gunner: gunner::Gunner,
    throw: throw::Throw,
}

impl Act {
    pub fn new(skel: Arc<Skel>) -> Act {
        Act {
            skel,
            ms: None,
            legs_off: 0.0,
            gunner: gunner::Gunner::default(),
            throw: throw::Throw::default(),
        }
    }

    /// Takes in what the body does now, as `player` plays it. Once a frame.
    pub fn step(&mut self, player: &Player, now: &Moment) {
        let dt = self.ms.map_or(0.0, |was| ((now.ms - was) / 1000.0) as f32);
        self.ms = Some(now.ms);
        if !(0.0..GAP_S).contains(&dt) {
            self.gunner = gunner::Gunner::default();
            self.throw = throw::Throw::default();
        }
        let dt = dt.clamp(0.0, GAP_S);
        self.legs_off = now.legs_off;
        self.throw.step(&now.throwing, dt);
        let skel = self.skel.clone();
        let now = &Now {
            moment: now,
            skel: &skel,
            player,
            bodies: RefCell::default(),
        };
        self.gunner.step(&skel, (now, &self.throw), dt);
    }

    /// Lets the body go: JA's pose shows as it is, and the next step starts
    /// afresh.
    pub fn rest(&mut self) {
        self.ms = None;
        self.gunner = gunner::Gunner::default();
        self.throw = throw::Throw::default();
    }

    /// Whether anything of its own shows now.
    pub fn acts(&self) -> bool {
        self.gunner.acts() || self.throw.acts()
    }

    /// How much of its stance with a gun its trunk has now (0 to 1, `Stance`).
    pub fn in_stance(&self) -> f32 {
        self.gunner.in_stance()
    }

    /// How much of a grenade's throw shows (0 to 1).
    pub fn throws(&self) -> f32 {
        self.throw.share
    }

    /// `pose` (`g2::Player::pose`, not yet turned to the legs' yaw) as the
    /// body is drawn now.
    pub fn apply(&self, pose: &mut [Local]) {
        if !self.acts() {
            return;
        }
        // Worked out in the space of the way the character looks.
        let off = Quat::from_rotation_z(self.legs_off.to_radians());
        let mut body = self.skel.read(pose);
        body.turned(off);
        if self.gunner.acts() {
            body = self.gunner.apply(&self.skel, &body);
        }
        if self.throw.acts() {
            body = self.throw.apply(&self.skel, &body, self.gunner.still());
        }
        body.turned(off.inverse());
        self.skel.write(&body, pose);
    }
}
