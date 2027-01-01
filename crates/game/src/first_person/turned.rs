//! How the drawn head stands against the view, for the first-person camera.
//!
//! In a normal step or stance the head goes with the view, but for a lean
//! and a sway of a few degrees. A roll, a flip or a cartwheel turns it right
//! over or right round. `Turned` tells the two apart from the drawn head
//! itself (`Turned::share`).
//!
//! The view stays level while the body turns under it. The eyes of a head
//! that has turned away from the view look out of its side or its back, and
//! from there the own neck and shoulders stand before the camera. So the eye
//! stands where this head would have its eyes if it looked along the view
//! (`DrawnHead::level`). It is as far above the joint that the head turns
//! on, along the way the head points now, and as far ahead of it along the
//! view.

use bevy::prelude::*;

/// How far the head has turned away from how it stood before a move as the
/// move begins to count as one that turns the body over, and from where on it
/// is one altogether (degrees).
const TURNS_DEG: [f32; 2] = [40.0, 80.0];
/// How far the head may stand from straight ahead and upright for its stance
/// to be taken as the one that a move is measured from (degrees), and how
/// long it takes to be (seconds, the time constant).
const STANCE_DEG: f32 = 35.0;
const STANCE_S: f32 = 0.4;

/// The drawn head this frame (game space, metres).
#[derive(Debug, Clone, Copy)]
pub(crate) struct DrawnHead {
    /// Where its eyes are.
    pub eyes: Vec3,
    /// The joint that it turns on, and its turn from the model's rest, in
    /// which it looks along +Y with +Z up. None for a head whose joint is not
    /// known.
    pub turned: Option<(Vec3, Quat)>,
}

impl From<Vec3> for DrawnHead {
    fn from(eyes: Vec3) -> DrawnHead {
        DrawnHead { eyes, turned: None }
    }
}

impl DrawnHead {
    /// Where the eyes of this head would be if it looked along the level way
    /// `yaw` (radians), without turning anything but itself on its joint.
    pub fn level(&self, yaw: f32) -> Vec3 {
        let Some((joint, turn)) = self.turned else {
            return self.eyes;
        };
        let local = turn.inverse() * (self.eyes - joint);
        let ahead = Vec3::new(yaw.cos(), yaw.sin(), 0.0);
        joint + turn * Vec3::Z * local.z + ahead * local.y
    }

    /// The head's turn against the level view along `yaw` (radians), in the
    /// view's own frame: x ahead, y to the left, z up. It is no turn at all
    /// for a head that looks straight along the view.
    fn against(&self, yaw: f32) -> Option<Quat> {
        let (_, turn) = self.turned?;
        let to_view = Quat::from_rotation_z(-yaw);
        Some((to_view * turn * Quat::from_rotation_z(std::f32::consts::FRAC_PI_2)).normalize())
    }
}

/// The head's turn against the view from frame to frame.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Turned {
    /// How the head stood against the view before the move (the view's
    /// frame).
    stance: Quat,
    /// How far the head is in a move that turns it (`share`).
    share: f32,
}

/// The angle of the turn `turn` (degrees, 0 to 180).
fn angle(turn: Quat) -> f32 {
    2.0 * turn.w.abs().clamp(0.0, 1.0).acos().to_degrees()
}

impl Turned {
    /// How far the drawn head is turned away from the view as it is only in a
    /// roll, a flip or a cartwheel (0 to 1). It goes with the head's angle, so
    /// whatever follows it neither jumps nor trails the head.
    pub fn share(&self) -> f32 {
        self.share
    }

    /// Takes the head as drawn this frame, `dt` seconds after the last one,
    /// against the view along `yaw` (radians). `tumbles` says that the body
    /// rolls, flips or turns a cartwheel (`Planning::tumbling`).
    pub fn step(&mut self, head: &DrawnHead, yaw: f32, tumbles: bool, dt: f32) {
        let Some(now) = head.against(yaw) else {
            *self = Turned::default();
            return;
        };
        let [from, whole] = TURNS_DEG;
        let far = (angle(now * self.stance.inverse()) - from) / (whole - from);
        self.share = crate::fp_hands::smoothstep(0.0, 1.0, far);
        if self.share <= 0.0 && !tumbles && angle(now) < STANCE_DEG && dt > 0.0 {
            let share = 1.0 - (-dt / STANCE_S).exp();
            self.stance = self.stance.slerp(now, share).normalize();
        }
    }
}

/// The eye through a stance that leans, a turn on the spot and a roll ahead, with no
/// blade in hand. The body looks 40° to the left and its head turns on a joint 1.6 m
/// up, with the eyes 9 cm ahead of it and 7 cm over it. Through the turn and the roll the
/// eye has to stand within 3 cm of where the head would have it looking along the view.
/// Every frame is told how far off it was at most.
#[cfg(feature = "probes")]
pub(crate) fn eye_keeps_to_the_body() -> Result<String, String> {
    use super::{FirstPerson, Planning};
    use std::f32::consts::{FRAC_PI_2, TAU};
    let yaw = 40f32.to_radians();
    let view = Quat::from_rotation_z(yaw);
    let lean =
        Quat::from_rotation_y(15f32.to_radians()) * Quat::from_rotation_x(10f32.to_radians());
    let run = |rolls: bool| {
        let mut first = FirstPerson::default();
        let mut off = 0.0f32;
        let dt = 1.0 / 60.0;
        for frame in 0..120 {
            let t = frame as f32 * dt;
            // The move takes 0.6 s, from the first second on.
            let through = ((t - 1.0) / 0.6).clamp(0.0, 1.0);
            let by = crate::fp_hands::smoothstep(0.0, 1.0, through) * TAU;
            let moved = if rolls {
                Quat::from_rotation_y(by)
            } else {
                Quat::from_rotation_z(by)
            };
            let planning = Planning {
                eye_height: Vec3::Z * 1.65,
                over_origin: 1.65,
                angles: [0.0, 40.0, 0.0],
                blade: false,
                stepped: 0.0,
                dt,
                tumbling: through > 0.0 && through < 1.0,
                sighted: 0.0,
                gun: true,
                droid: false,
            };
            let turn = view * moved * lean * Quat::from_rotation_z(-FRAC_PI_2);
            let joint = Vec3::Z * 1.6;
            let head = DrawnHead {
                eyes: joint + turn * Vec3::new(0.0, 0.09, 0.07),
                turned: Some((joint, turn)),
            };
            first.plan(&planning);
            let (shown, _) = first.seen(&planning, Some(head), 0.0);
            if (0.4..0.7).contains(&through) {
                let eye = planning.eye_height + shown;
                off = off.max(eye.distance(head.level(yaw)));
            }
        }
        off
    };
    let off = [false, true].map(run);
    sim::probe::check(
        off.iter().all(|&off| off < 0.03),
        format!("off the head's place (m), turning on the spot and rolling: {off:.3?}"),
    )
}
