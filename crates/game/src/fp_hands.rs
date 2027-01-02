//! How a gun is held in the first-person view.
//!
//! The first-person view looks through the eyes of the whole drawn body.
//! A lightsaber or a melee weapon is drawn there as the body's own
//! animations hold it, as Jedi Outcast's first-person lightsaber view does
//! (`cast`). A gun is different: the body's animations hold it at the hip,
//! out of the view, so the view places it (`cast::gun_aim`). This module
//! says where.
//!
//! - **The carry frame** (`carry_axes`): the view's forward, right and up,
//!   with the pitch limited. The gun is placed in it. A gun at ease stops
//!   following the look 55° down and 65° up (`CARRY_PITCH`), so it stays
//!   carried before the chest. A ready gun follows the look all the way down
//!   and 65° up (`READY_PITCH`), and its barrel runs to a point on the
//!   view's own line (`held_following`). So it points where the view looks
//!   however steeply, and keeps its place on the screen. A pistol before the
//!   eyes follows the look all the way down and up, at ease and ready
//!   (`follows_all_the_way`), so it and the hands keep their place on the
//!   screen on every look. The shoulders shrug toward the gun they hold
//!   (`asset_ja::rig::hold_collars`). The eye leans back over them as it
//!   looks up (`first_person::GUN_LEAN_UP_M`), and it leans further out as
//!   it looks down (`first_person::GUN_LEAN_DOWN_M`).
//! - **The holds** (`GunPose`, `Carry`): a ready hold after a modern
//!   shooter's, a hold at ease out of a fight, a run for each, a hold
//!   pulled in for a gun that is not raised to the eye, and the sights.
//! - **The sway** (`Carry::sway`): the gun moves a few millimetres with the
//!   steps, more the faster the character moves. It moves as a whole and
//!   does not turn.
//! - **The baton's hold** (`BATON`, `baton_held`): a stun baton or a plasma
//!   torch is held upright at the lower right, leaning forward and toward
//!   the middle of the screen.
//! - **The turn at the sights** (`Carry::turn`): a gun raised to the eye
//!   lags a little behind the view as the view turns, and the steps turn
//!   it by a fraction of a degree. It turns about a point near its rear
//!   sight, so the rear sight stays nearly still and the front of the gun
//!   moves. A gun at the hip does neither.
//! - **The raise to the eye** (`cant_deg`, `Carry::settle`): the gun rolls
//!   in as it starts up and rolls upright as it reaches the eye. As it
//!   arrives it rises a few millimetres past the line of sight and settles.
//!
//! Everything here is plain arithmetic on places and directions, so the
//! probes check it without a drawn body ("first person guns").

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use bevy::math::Vec3;

/// Whether [Aim] raises a gun to the eye in the first-person view (the
/// Combat options' "Aim down the sights"). The options set it as they are
/// applied (`settings`).
static SIGHTS: AtomicBool = AtomicBool::new(true);

/// Turns aiming down the sights on or off.
pub fn set_sights(on: bool) {
    SIGHTS.store(on, Ordering::Relaxed);
}

/// Whether [Aim] raises a gun to the eye in the first-person view. With it
/// off, a gun is pulled in toward the middle instead (`Poses::braced`), as
/// the Heavy Repeating Blaster always is, and the crosshair stays.
pub fn sights_on() -> bool {
    SIGHTS.load(Ordering::Relaxed)
}

/// Whether a single pistol is held in both hands in the first-person view
/// (the Combat option "Pistol grip"), at the hip, in the low ready and at
/// the sights alike. The options set it as they are applied (`settings`),
/// and the saber style key switches it (`grip_view`). It is off, one hand,
/// until the options say otherwise.
static BOTH_HANDS: AtomicBool = AtomicBool::new(false);

/// Says whether a single pistol is held in both hands.
pub fn set_pistol_grip(both: bool) {
    BOTH_HANDS.store(both, Ordering::Relaxed);
}

/// Whether a single pistol looked through the own eyes is held in both
/// hands. At the hip in both hands it takes the poses of `Hold::BothHands`,
/// and in one hand those of `Hold::Pistol`. At the sights it stands in the
/// same place either way, and the left hand holds it or not. Raising the
/// pistol to the eye keeps the grip. A pair of pistols is always held one
/// in each hand.
pub fn pistol_grip() -> bool {
    BOTH_HANDS.load(Ordering::Relaxed)
}

/// How long (ms) a player's own gun waits, out of a fight, before it goes
/// to the low ready by itself (the Combat option "Automatic low ready",
/// `cast::lowers_by_itself`). 0 means that the option is off. The options
/// set it as they are applied (`settings`). It is 4 seconds until they say
/// otherwise.
static LOW_READY_AFTER_MS: AtomicU32 = AtomicU32::new(4000);

/// Sets how long a player's own gun waits before it goes to the low ready
/// by itself. None turns the option off.
pub fn set_low_ready_after(ms: Option<u32>) {
    LOW_READY_AFTER_MS.store(ms.unwrap_or(0), Ordering::Relaxed);
}

/// How long (ms) a player's own gun waits, out of a fight, before it goes
/// to the low ready by itself. None while the option is off.
pub fn low_ready_after_ms() -> Option<f64> {
    match LOW_READY_AFTER_MS.load(Ordering::Relaxed) {
        0 => None,
        ms => Some(f64::from(ms)),
    }
}

/// The steps of a body, for what its hand carries to move with them: the
/// steps' phase and the pace they are taken at.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Stride {
    ms: Option<f64>,
    phase: f32,
    pace: f32,
}

impl Stride {
    /// Follows a body moving at `speed` (metres a second) over the ground
    /// (`grounded`) to `ms` (sim ms).
    pub(crate) fn step(&mut self, speed: f32, grounded: bool, ms: f64) {
        let dt = self
            .ms
            .map(|was| ((ms - was) / 1000.0) as f32)
            .filter(|dt| (0.0..0.25).contains(dt));
        self.ms = Some(ms);
        let pace = speed / RUN_SPEED;
        let Some(dt) = dt else {
            self.pace = pace;
            return;
        };
        self.pace += (pace - self.pace) * (1.0 - (-dt / PACE_S).exp());
        if grounded {
            let stride = 0.70 + 0.11 * speed;
            self.phase = (self.phase + std::f32::consts::PI * speed * dt / stride)
                .rem_euclid(std::f32::consts::TAU);
        }
    }

    /// How far the steps move a hand now (metres: to the right, and down).
    /// Walking, the hand moves 8 mm from side to side and 6 mm up and
    /// down. At a full run it moves 16 mm and 12 mm. Standing, it is still.
    pub(crate) fn bob(&self) -> [f32; 2] {
        let pace = self.pace.clamp(0.0, 1.15);
        let moving = smoothstep(0.02, 0.2, pace);
        [
            self.phase.sin() * (0.004 + 0.012 * pace) * moving,
            (2.0 * self.phase).cos() * (0.003 + 0.009 * pace) * moving,
        ]
    }
}

/// `x` kept between `low` and `high` without a corner: inside the middle
/// of the range it is unchanged, and within `soft` of either end it eases
/// toward that end and never passes it.
pub(crate) fn soft(x: f32, low: f32, high: f32, soft: f32) -> f32 {
    let soft = soft.min((high - low) / 2.0).max(1e-4);
    if x > high - soft {
        high - soft * (-(x - (high - soft)) / soft).exp()
    } else if x < low + soft {
        low + soft * ((x - (low + soft)) / soft).exp()
    } else {
        x
    }
}

/// How far down and how far up (degrees) the carry frame follows the view
/// with a gun at ease, and with a gun raised to the eye. Past `CARRY_SOFT`
/// short of each it eases to a stop (`soft`).
pub(crate) const CARRY_PITCH: [f32; 2] = [55.0, 65.0];
pub(crate) const SIGHTS_PITCH: [f32; 2] = [75.0, 80.0];
/// How far down and up the arms of a body seen from outside follow a look with pistols
/// (degrees). The barrels go on from there and point where the look does. With
/// `CARRY_PITCH` a ready pistol would point 55° down at the most.
pub(crate) const PISTOL_ARMS_PITCH: [f32; 2] = [72.0, 75.0];
const CARRY_SOFT: f32 = 12.0;
/// Whether a gun held as `hold`, one of a pair or not (`pair`), follows a
/// look all the way down and up while it is held before the eyes away from
/// the sights (`AT_EASE_PITCH`, `PISTOL_READY_PITCH`). Every pistol does: a
/// single pistol in one hand or in both, and each of a pair. A rifle, a
/// repeater, a bowcaster and a heavy repeater keep `CARRY_PITCH` at ease
/// and `READY_PITCH` ready.
pub(crate) fn follows_all_the_way(hold: Hold, pair: bool) -> bool {
    pair || matches!(hold, Hold::Pistol | Hold::BothHands)
}

/// How far down and how far up (degrees) the carry frame follows the view
/// with a ready gun (`Carry::follows_view`).
///
/// - Looking down it follows all the way. Its limit lies `CARRY_SOFT` past
///   straight down, so its ease never starts. The eye leans out past the
///   chest as it looks down (`first_person::LEAN_M`), so a ready gun has
///   room before the chest and keeps its place on the screen.
/// - Looking up it follows to 65°, as a gun at ease does. Its barrel still
///   points where the view looks (`held_following`).
///
/// A gun at ease keeps `CARRY_PITCH`. The arms cannot reach a ready gun
/// further up than 65°. The left gun of a pair would hang lower than the
/// right one and jerk after each shot, and the left hand would leave a
/// bowcaster.
pub(crate) const READY_PITCH: [f32; 2] = [90.0 + CARRY_SOFT, 65.0];

/// How far down and how far up (degrees) the carry frame follows the view
/// with a ready pistol (`follows_all_the_way`): all the way both ways.
///
/// A ready rifle's frame stops 65° up, but its barrel still runs to the
/// view's line, and it is long enough to stay in the view (`READY_PITCH`). A
/// pistol is short. With its frame stopped at 65°, it would sink under the
/// bottom of the screen as the look goes on up. A pistol's hold stands near
/// the chest, and the eye leans back over the shoulders on a look up
/// (`first_person::GUN_LEAN_UP_M`), so the arms reach it at every look.
pub(crate) const PISTOL_READY_PITCH: [f32; 2] = [90.0 + CARRY_SOFT, 90.0 + CARRY_SOFT];

/// How far down and how far up (degrees) the carry frame follows the view
/// with a pistol at ease before the eyes (`follows_all_the_way`): all the
/// way both ways, as a ready pistol's does (`PISTOL_READY_PITCH`). A pistol
/// at ease then keeps its place at the bottom of the screen on every look,
/// and so do the hands that hold it.
///
/// With `CARRY_PITCH`, which stops 55° down, a pistol at ease would stand a
/// third of the way up the screen while its holder looks straight down. The
/// hand and the forearm that hold it would then cover the middle of the
/// view. The other guns at ease, a stun baton before the eyes and a gun
/// carried by a body seen from outside still keep `CARRY_PITCH`.
pub(crate) const AT_EASE_PITCH: [f32; 2] = [90.0 + CARRY_SOFT, 90.0 + CARRY_SOFT];

/// The carry frame for the view angles `view` (degrees: pitch down, yaw
/// left, roll): the view's forward, right and up with the pitch kept
/// within `most` (degrees down, degrees up). The roll is left out.
pub(crate) fn carry_axes(view: [f32; 3], [down, up]: [f32; 2]) -> [Vec3; 3] {
    let pitch = soft(view[0], -up, down, CARRY_SOFT);
    let (forward, right, up) = collision::trig::angle_vectors([pitch, view[1], 0.0]);
    [forward, right, up].map(Vec3::from_array)
}

/// How a gun is held: by both hands with its stock toward the shoulder, as
/// a heavy repeater at the hip, in one hand, or a pistol in both hands (the
/// "Pistol grip" option, `pistol_grip`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Hold {
    Rifle,
    Heavy,
    Pistol,
    BothHands,
}

/// One way of holding a gun before the eyes, in the carry frame (metres:
/// ahead of the eyes, to the right, and down).
///
/// `anchor` is where the gun's seat stands, the point of a rifle that goes
/// toward the shoulder. A pistol has no seat, so its anchor is its muzzle.
/// `aim` is a point the barrel runs to. A gun held at the hip points at a
/// spot a metre or two ahead on the view's line rather than at the far
/// crosshair, so it runs from the screen's lower right toward the middle,
/// as a shooter's gun does.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct GunPose {
    pub anchor: [f32; 3],
    pub aim: [f32; 3],
}

impl GunPose {
    const fn new(anchor: [f32; 3], aim: [f32; 3]) -> GunPose {
        GunPose { anchor, aim }
    }

    /// This pose `share` of the way to `other`.
    pub(crate) fn toward(self, other: GunPose, share: f32) -> GunPose {
        let mix = |a: [f32; 3], b: [f32; 3]| std::array::from_fn(|i| a[i] + (b[i] - a[i]) * share);
        GunPose {
            anchor: mix(self.anchor, other.anchor),
            aim: mix(self.aim, other.aim),
        }
    }

    /// This pose with its anchor and its aim point both moved by `by`.
    pub(crate) fn moved(self, by: [f32; 3]) -> GunPose {
        GunPose {
            anchor: std::array::from_fn(|i| self.anchor[i] + by[i]),
            aim: std::array::from_fn(|i| self.aim[i] + by[i]),
        }
    }
}

/// The poses of one kind of hold: ready, ready at a run, at ease, at ease
/// at a run, and pulled in (a gun held closer to the middle while [Aim] is
/// held but the gun is not raised to the eye).
#[derive(Debug, Clone, Copy)]
pub(crate) struct Poses {
    pub ready: GunPose,
    pub ready_run: GunPose,
    pub relaxed: GunPose,
    pub relaxed_run: GunPose,
    pub braced: GunPose,
}

/// A rifle's poses. Ready, a rifle 0.75 m long from seat to muzzle holds
/// its muzzle 0.71 m ahead, 0.08 m right and 0.10 m below the eye. That is
/// 55% of the way across the screen and 61% of the way down it, where
/// Battlefield 4 holds a rifle at the hip.
///
/// At ease, the rifle is held across the chest. It is level and points 42°
/// to the left of the view, with its seat 0.21 m right of the eye and
/// 0.21 m below it. It runs from the screen's lower right corner to its
/// muzzle, 29% of the way across the screen and 74% of the way down it. At
/// a run it is carried the same way, turned 50° to the left with its
/// muzzle 10° up. The ready rifle at a run drops a little and turns
/// across the body.
const RIFLE: Poses = Poses {
    ready: GunPose::new([-0.03, 0.135, 0.17], [1.75, 0.0, 0.0]),
    ready_run: GunPose::new([-0.03, 0.15, 0.21], [1.20, -0.12, 0.06]),
    relaxed: GunPose::new([0.12, 0.21, 0.21], [1.606, -1.128, 0.21]),
    relaxed_run: GunPose::new([0.10, 0.22, 0.23], [1.366, -1.288, -0.118]),
    braced: GunPose::new([-0.01, 0.105, 0.15], [2.50, 0.0, 0.0]),
};

/// A repeating blaster's poses. It is fired from the hip, so it is held
/// lower than a rifle. With [Aim] held, a Repeating Blaster is raised to the
/// eye as a rifle is (`cast::sights_held`). The Heavy Repeating Blaster is
/// never raised to the eye (`weapons::Wielded::heavy_repeater`). It is
/// gripped and pulled 0.045 m toward the middle and 0.045 m up instead
/// (`braced`). At ease it is held across the body as a rifle is, turned 30°
/// to the left, and 38° at a run.
const HEAVY: Poses = Poses {
    ready: GunPose::new([0.0, 0.16, 0.235], [2.50, 0.02, 0.05]),
    ready_run: GunPose::new([0.0, 0.17, 0.26], [1.20, -0.12, 0.10]),
    relaxed: GunPose::new([0.10, 0.22, 0.25], [1.832, -0.78, 0.25]),
    relaxed_run: GunPose::new([0.10, 0.22, 0.26], [1.676, -1.011, 0.24]),
    braced: GunPose::new([0.02, 0.115, 0.19], [3.00, 0.0, 0.0]),
};

/// A single pistol's poses in the right hand alone (the Combat option
/// "Pistol grip" set to one hand). Ready, at the hip, the pistol is held
/// near and low. The muzzle
/// stands 0.5765 m ahead, 0.05 m right and 0.066 m down, 54% of the way
/// across the screen and 59% of the way down it. The hand that grips the
/// pistol stands 62% of the way across.
///
/// The barrel runs to a point on the view's line 1.3 m ahead of the eyes.
/// Any point on that line shows in the middle of the screen, so the barrel
/// runs on screen from the gun to the crosshair, and a bolt leaves along
/// it. The pistol turns 4° to the left and tips 5° up.
///
/// The elbow hangs 20° out from straight down (`PISTOL_ELBOW_DEG`), so the
/// forearm comes up to the grip from below and a little to the right. Drawn
/// from KOTOR's own models, the hand then bends about 66° up and 42° to the
/// side from the line of the forearm.
///
/// At a run the muzzle stands 0.506 m ahead, 0.018 m right and 0.10 m down,
/// and the pistol tips 3° up and turns 5° to the left. Pulled in, the muzzle
/// stands 0.487 m ahead, 0.03 m right and 0.062 m down, and the barrel also
/// runs to the view's line, 0.90 m ahead. The pistol then tips 8.5° up and
/// turns 4° to the left.
///
/// At ease the pistol is held at the low ready (`LOW_READY`): low before
/// the belly, pointing 16° to the left and 17° down.
const PISTOL: Poses = Poses {
    ready: GunPose::new([0.5765, 0.0499, 0.0662], [1.30, 0.0, 0.0]),
    ready_run: GunPose::new([0.506, 0.0184, 0.0997], [1.6998, -0.0856, 0.0367]),
    relaxed: LOW_READY,
    relaxed_run: LOW_READY_RUN,
    braced: GunPose::new([0.487, 0.0295, 0.0622], [0.90, 0.0, 0.0]),
};

/// Which way the right elbow points while a single pistol is held in one
/// hand before the eyes (degrees from straight down toward the outside of
/// the body, `pistol_elbow_deg`).
const PISTOL_ELBOW_DEG: f32 = 20.0;
/// Which way the right elbow points while a single pistol is held in both
/// hands before the eyes: straight down, so both forearms come up to the
/// grip from below, as they do in Ready or Not.
const BOTH_HANDS_ELBOW_DEG: f32 = 0.0;

/// Each pistol of a pair, for the right hand (the left hand's are mirrored).
/// Ready, the muzzle stands 0.50 m ahead, 0.10 m right and 0.06 m down, 60%
/// of the way across the screen and 59% of the way down it. At ease each
/// pistol is 0.045 m lower than ready and points a little down, still in
/// view beside the other.
const PAIR: Poses = Poses {
    ready: GunPose::new([0.50, 0.10, 0.06], [3.00, 0.02, -0.025]),
    ready_run: GunPose::new([0.45, 0.11, 0.085], [1.20, 0.06, -0.075]),
    relaxed: GunPose::new([0.47, 0.115, 0.13], [2.00, 0.08, 0.22]),
    relaxed_run: GunPose::new([0.43, 0.105, 0.15], [1.20, 0.08, 0.06]),
    braced: GunPose::new([0.50, 0.065, 0.075], [3.00, 0.0, 0.0]),
};

/// A single pistol at the low ready, the way it is held at ease in one hand
/// or in both. The pistol points 16° to the left and 17° down. Its muzzle
/// stands 0.522 m ahead of the eye, 0.049 m left and 0.1875 m below it,
/// 45% of the way across the screen and 77% of the way down it. The hand
/// that grips it stands 59% of the way across, under the screen's bottom
/// edge.
const LOW_READY: GunPose = GunPose::new([0.522, -0.0487, 0.1875], [1.4412, -0.3123, 0.4798]);

/// How a stun baton or a plasma torch is held before the eyes at one
/// moment (`baton_held`). `fist` is where the fist stands, in the carry
/// frame (metres: ahead of the eyes, to the right, and down). The baton
/// runs up out of the thumb's side of the fist, as KOTOR's swords do. It
/// leans `forward_deg` degrees forward from upright and `left_deg` degrees
/// to the left, toward the middle of the screen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct BatonPose {
    pub fist: [f32; 3],
    pub forward_deg: f32,
    pub left_deg: f32,
}

impl BatonPose {
    /// This pose `share` of the way to `other`.
    fn toward(self, other: BatonPose, share: f32) -> BatonPose {
        let mix = |a: f32, b: f32| a + (b - a) * share;
        BatonPose {
            fist: std::array::from_fn(|i| mix(self.fist[i], other.fist[i])),
            forward_deg: mix(self.forward_deg, other.forward_deg),
            left_deg: mix(self.left_deg, other.left_deg),
        }
    }
}

/// The holds of a stun baton or a plasma torch before the eyes: ready, ready
/// at a run, at ease, and at ease at a run.
///
/// Ready, the fist stands 0.42 m ahead of the eyes, 0.20 m to the right and
/// 0.22 m down, 73% of the way across the screen and 90% of the way down
/// it. The baton stands upright out of the fist, leaning 20° forward and
/// 15° to the left, toward the middle of the screen. The hand points ahead
/// and 10° in toward the middle, with the palm to the left, so the wrist is
/// straight. At a run the fist drops 2 cm and the baton leans 28° forward.
/// At ease the fist is 5 cm lower than ready and the baton leans 40°
/// forward and 10° to the left.
pub(crate) const BATON: [BatonPose; 4] = [
    BatonPose {
        fist: [0.42, 0.20, 0.22],
        forward_deg: 20.0,
        left_deg: 15.0,
    },
    BatonPose {
        fist: [0.42, 0.20, 0.24],
        forward_deg: 28.0,
        left_deg: 15.0,
    },
    BatonPose {
        fist: [0.42, 0.20, 0.27],
        forward_deg: 40.0,
        left_deg: 10.0,
    },
    BatonPose {
        fist: [0.42, 0.20, 0.28],
        forward_deg: 45.0,
        left_deg: 10.0,
    },
];

/// How far in toward the middle of the screen the hand that holds a baton
/// points (degrees, from straight ahead).
const BATON_INWARD_DEG: f32 = 10.0;

/// Where a baton held in `pose` stands (game space, relative to the eyes,
/// in the carry frame `axes`): the fist (metres), the way the hand points
/// from the wrist to the knuckles (unit), and the way the baton runs up out
/// of the fist (unit). The two ways are square to each other, so the hand
/// can be turned to both at once (`cast::gun_aim`).
pub(crate) fn baton_held(pose: BatonPose, [forward, right, up]: [Vec3; 3]) -> (Vec3, Vec3, Vec3) {
    let [ahead, aside, down] = pose.fist;
    let fist = forward * ahead + right * aside - up * down;
    let (lean, left) = (pose.forward_deg.to_radians(), pose.left_deg.to_radians());
    let stick = (up + forward * lean.tan() - right * left.tan()).normalize_or(up);
    let toward = (forward - right * BATON_INWARD_DEG.to_radians().tan()).normalize_or(forward);
    let way = (toward - stick * toward.dot(stick)).normalize_or(forward);
    (fist, way, stick)
}
/// The low ready at a run. The pistol is carried 0.03 m nearer the eye and
/// 0.03 m further right, pointing the same way. The muzzle stands 48% of the
/// way across the screen and 79% of the way down it.
const LOW_READY_RUN: GunPose = GunPose::new([0.492, -0.0187, 0.1875], [1.2733, -0.2428, 0.436]);

/// A single pistol's poses in both hands (`Hold::BothHands`, the Combat
/// option "Pistol grip" set to two hands).
///
/// Ready, at the hip, the pistol is held before the chest as Ready or Not
/// holds its pistol, a little further ahead than the low ready. The muzzle
/// stands 0.58 m ahead, 0.02 m right and 0.07 m down, 0.07 m further ahead
/// than the low ready's muzzle. The pistol tips 5° up and turns 3° to the
/// left. The top of K1's blaster pistol's rear end then stands 0.22 m ahead
/// of the eye, 58% of the way across the screen and 61% of the way down it,
/// about where Ready or Not shows the rear sight. The hands are at the
/// bottom of the screen under it, and both elbows hang straight down
/// (`BOTH_HANDS_ELBOW_DEG`). At a run the muzzle stands 0.54 m ahead and
/// 0.11 m down, and the pistol points down ahead. Pulled in, the muzzle
/// stands 0.52 m ahead, 0.03 m right and 0.08 m down.
///
/// At ease the pistol is held at the low ready, as it is in one hand
/// (`LOW_READY`).
const BOTH_HANDS_POSES: Poses = Poses {
    ready: GunPose::new([0.58, 0.02, 0.07], [3.564, -0.136, -0.191]),
    ready_run: GunPose::new([0.54, 0.04, 0.11], [1.60, -0.06, 0.27]),
    relaxed: LOW_READY,
    relaxed_run: LOW_READY_RUN,
    braced: GunPose::new([0.52, 0.03, 0.08], [3.515, -0.022, -0.077]),
};

/// A rifle's poses on a body seen from outside (`Outside::Rifle`). They are measured from
/// the middle between the shoulders, level with the floor: metres ahead, to the right, and
/// down. The first three numbers place the rifle's seat, where the stock meets the
/// shoulder, and the other three the point its barrel runs to.
///
/// - At the low ready the rifle is carried across the body, all of it before the body. Its
///   seat stands 0.14 m ahead of the shoulders, 0.17 m right and 0.10 m under them, before
///   the right shoulder. The barrel points 45° to the left and 30° down, so the muzzle is
///   before the left hip. At a run the rifle is carried the same way, turned 52° to the
///   left and 20° down.
/// - Ready, the stock stays near the right shoulder and the barrel points level and ahead.
///   Its seat stands 0.13 m ahead, 0.15 m right and 0.03 m under the shoulders. The rifle
///   fires from this stance when [Aim] is not held, so a shot does not move it. At a run
///   the ready rifle points 25° to the left and 15° down.
/// - Aiming, the stock goes into the shoulder and the rifle comes up to the eye
///   (`asset_ja::rig::Aim::butt`). This stance lets go of the rifle as far as it is raised,
///   so the pose here only says where the raise starts from.
///
/// The first-person poses stand high and near the eye, so that the gun shows on the screen.
const OUTSIDE_RIFLE: Poses = Poses {
    ready: GunPose::new([0.13, 0.15, 0.03], [3.00, 0.11, 0.03]),
    ready_run: GunPose::new([0.13, 0.17, 0.07], [1.44, -0.44, 0.46]),
    relaxed: GunPose::new([0.14, 0.17, 0.10], [1.06, -0.75, 0.85]),
    relaxed_run: GunPose::new([0.13, 0.18, 0.10], [1.00, -0.93, 0.61]),
    braced: GunPose::new([0.12, 0.17, 0.03], [2.12, 0.17, 0.03]),
};

/// The poses of KOTOR's Heavy Repeating Blaster on a body seen from outside
/// (`Outside::Heavy`), measured as a rifle's are. It is heavy, so it is
/// carried and fired under the right forearm and never put to the shoulder.
///
/// - At the low ready it is carried across the body as a rifle is, 0.12 m
///   lower. It points 40° to the left and 28° down, and at a run 48° to
///   the left and 18° down.
/// - Ready, it is held level under the right forearm and points ahead. Its
///   rear end stands 0.06 m behind the shoulders, 0.20 m right and 0.20 m
///   under them, which is the height of the lower ribs. The right hand
///   holds the grip beside the ribs, and the left arm reaches across to
///   the fore-end.
/// - Aiming, the holder pulls it up under the right arm. Its rear end
///   stands 0.03 m behind the shoulders, 0.19 m right and 0.13 m under
///   them, and it still points level.
const OUTSIDE_HEAVY: Poses = Poses {
    ready: GunPose::new([-0.06, 0.20, 0.20], [2.00, 0.14, 0.20]),
    ready_run: GunPose::new([0.12, 0.19, 0.18], [1.50, -0.31, 0.49]),
    relaxed: GunPose::new([0.12, 0.20, 0.22], [1.13, -0.65, 0.92]),
    relaxed_run: GunPose::new([0.12, 0.21, 0.22], [1.07, -0.85, 0.68]),
    braced: GunPose::new([-0.03, 0.19, 0.13], [3.00, 0.12, 0.13]),
};

/// The poses of a repeating blaster lighter than the heavy one on a body
/// seen from outside (`Outside::Repeater`), measured as a rifle's are. The
/// light and medium repeaters are held between a rifle and the heavy
/// repeater.
///
/// - At the low ready it is carried across the body, between where a rifle
///   and the heavy repeater are carried.
/// - Ready, its stock rests against the chest under the right shoulder,
///   and it points level and ahead. Its rear end stands 0.03 m ahead of
///   the shoulders, 0.18 m right and 0.11 m under them. A rifle's stock
///   stands 0.03 m under the shoulders, and the heavy repeater's rear end
///   0.20 m.
/// - Aiming, it goes to the shoulder as a rifle does (`Outside::shouldered`).
const OUTSIDE_REPEATER: Poses = Poses {
    ready: GunPose::new([0.03, 0.18, 0.11], [3.00, 0.12, 0.11]),
    ready_run: GunPose::new([0.12, 0.18, 0.13], [1.47, -0.37, 0.48]),
    relaxed: GunPose::new([0.13, 0.19, 0.16], [1.10, -0.70, 0.89]),
    relaxed_run: GunPose::new([0.12, 0.20, 0.16], [1.03, -0.89, 0.65]),
    braced: GunPose::new([0.12, 0.17, 0.03], [2.12, 0.17, 0.03]),
};

/// The poses of a long gun without a stock on a person seen from outside (`Outside::Short`),
/// measured as a rifle's are. The disruptor rifle and two of the blaster carbines have none, and
/// their rear end is only 7 cm behind the grip. The first three numbers place the grip and not
/// the rear end of the gun. The other three say where the barrel points from there.
///
/// - A soldier with a short gun pulls the right elbow back and holds the gun in against the
///   body, so the wrist stays straight. Ready, the grip is before the right side of the chest,
///   17 cm ahead of the shoulder joint, 17 cm under it, and 5 cm nearer to the middle of the
///   body. The elbow is 15 cm behind the joint, and the wrist is bent by 15°. The rear end of
///   the gun is against the chest, and the right hand is just clear of it.
/// - Aiming, the gun comes up by 3 cm and 2 cm nearer to the middle of the body, and the wrist
///   is bent by 27°. It is not put to the shoulder as a rifle is. With its rear end in the
///   shoulder the grip is so near to the joint that the arm folds up, and the wrist is bent by
///   more than 45°.
/// - At the low ready and at a run it is carried across the body as a rifle is, with the grip at
///   the right ribs.
const OUTSIDE_SHORT: Poses = Poses {
    ready: GunPose::new([0.105, 0.107, 0.183], [3.00, 0.107, 0.183]),
    ready_run: GunPose::new([0.135, 0.125, 0.22], [1.455, -0.495, 0.61]),
    relaxed: GunPose::new([0.125, 0.135, 0.25], [1.045, -0.785, 1.00]),
    relaxed_run: GunPose::new([0.125, 0.135, 0.25], [1.005, -0.975, 0.76]),
    braced: GunPose::new([0.12, 0.09, 0.153], [3.00, 0.09, 0.153]),
};
/// The disruptor rifle while a person aims it. It is 3 cm further back than a blaster carbine, so
/// the grip is as far ahead of the chest as while the rifle is ready. The trunk leans further
/// forward to aim, and the numbers go by the shoulders, which are then further ahead.
const DISRUPTOR_AIMS: GunPose = GunPose::new([0.09, 0.09, 0.153], [3.00, 0.09, 0.153]);
/// How much further ahead such a gun is held that points 35 degrees down (metres). The trunk
/// bows with the look, and without this the right elbow is as high as the shoulder.
const SHORT_AHEAD_DOWN: f32 = 0.08;
/// How much further ahead a woman has such a gun while it is ready and while it aims (metres). Her
/// chest is further ahead than a man's, and her right hand would be in it.
const SHORT_WOMAN_AHEAD: f32 = 0.022;

/// A single pistol held in one hand on a body seen from outside
/// (`Outside::Pistol`), for the right hand. The numbers are the muzzle and
/// the point the barrel runs to, in metres from the middle between the
/// shoulders: ahead, to the right, and down. A pistol is held so while the
/// Combat option "Pistol grip" says One hand.
///
/// - The pistol is held up beside the head as its holder stands, walks and
///   runs, at ease and in a fight (`UP_ONE`). The hand is 0.16 m over the
///   shoulders, 0.30 m ahead of them and 0.37 m to the right of the head,
///   with the elbow out and under it. The pistol points 78° up. It comes
///   down for a shot and to aim, and goes back up 0.7 seconds after the
///   last shot (`Outside::pose`).
/// - Ready, the elbow is bent and the forearm points ahead. The muzzle
///   stands 0.56 m ahead, 0.14 m right and 0.22 m under the shoulders, and
///   the pistol points level. It is as far to the right as while its holder aims.
/// - Aiming, the arm is pushed out before the shoulder. The muzzle stands
///   0.86 m ahead and 0.14 m right, level with the shoulders.
const OUTSIDE_PISTOL: Poses = Poses {
    ready: GunPose::new([0.56, 0.14, 0.22], [3.00, 0.10, 0.22]),
    ready_run: UP_ONE[1],
    relaxed: UP_ONE[0],
    relaxed_run: UP_ONE[1],
    braced: GunPose::new([0.86, 0.14, 0.00], [3.00, 0.10, 0.00]),
};

/// A single pistol in one hand, held up beside the head (`OUTSIDE_PISTOL`): as its holder
/// stands and walks, and in a run. The elbow is low and out, and the forearm is folded up, so
/// the hand is level with the shoulder and beside it.
const UP_ONE: [GunPose; 2] = [
    GunPose::new([0.21, 0.34, -0.40], [0.40, 0.42, -2.38]),
    GunPose::new([0.24, 0.31, -0.37], [0.60, 0.42, -2.31]),
];

/// A pair of pistols' poses on a body seen from outside (`Outside::Pair`).
/// The numbers are a gun's muzzle and the point
/// its barrel runs to, in metres from the middle between the shoulders:
/// ahead, out to the gun's own side, and down. The two guns take the same
/// poses, the left gun's mirrored (`cast::gun_aim`), so they always stand at
/// the same height.
///
/// - At the low ready both arms hang loosely at the sides with the elbows a
///   little bent. Each muzzle stands 0.40 m ahead, 0.24 m out and 0.68 m
///   under the shoulders, beside the thigh, and each gun points 45° down.
///   At a run each gun points 30° down. Only a droid comes to this pose. A
///   person holds both pistols up at the low ready (`UP_PAIR`).
/// - Ready, both elbows are bent and both forearms point ahead. Each muzzle
///   stands 0.60 m ahead, 0.21 m out and 0.22 m under the shoulders, and
///   both guns point level. At a run they are held 0.06 m lower and point
///   6° down.
/// - Aiming, with [Aim] held, both arms are pushed straight out before the
///   shoulders. Each muzzle stands 0.84 m ahead, 0.19 m out and 0.03 m under
///   the shoulders. The guns are 0.38 m apart, as wide as the shoulders,
///   and point level.
/// - A shot fired without [Aim] held leaves from the ready stance. Each
///   gun's muzzle flips up as its shot leaves (`recoil::PAIR_PUSH`). The
///   arms stay where they are, so the guns do not go up and down with
///   every shot.
///
/// Each elbow points down and a little out from the body
/// (`OUTSIDE_PAIR_ELBOWS`). The frame follows the look up and down, to 55°
/// down and 65° up (`carried_outside_looking`), so the arms rise and fall
/// with the aim.
const OUTSIDE_PAIR: Poses = Poses {
    ready: GunPose::new([0.60, 0.21, 0.22], [3.00, 0.21, 0.22]),
    ready_run: GunPose::new([0.58, 0.22, 0.28], [2.60, 0.22, 0.50]),
    relaxed: GunPose::new([0.40, 0.24, 0.68], [1.46, 0.24, 1.74]),
    relaxed_run: GunPose::new([0.42, 0.25, 0.58], [1.60, 0.25, 1.26]),
    braced: GunPose::new([0.84, 0.19, 0.03], [3.00, 0.19, 0.03]),
};

/// How long pistols that are held up take to come down onto the target, how long they take
/// for a shot, and how long they take back up (seconds, `Carry::on_target`).
const LEVELS_S: [f32; 3] = [0.20, 0.09, 0.30];

/// How a droid built like a man, such as HK-47, holds each kind of gun at ease in first
/// person. The first pose is for standing and walking, and the second is for running. Its own
/// KOTOR clips have the gun up when it is ready (`asset_ja::droid`), and these poses match
/// them.
///
/// - A rifle comes from the lower right corner of the screen. It points ahead and 36° up, and
///   its muzzle is 0.11 m above the eye. The clips `g7r1` and `walkrf` point it 21° to 29° up.
///   At a run it is across the chest and points 38° to the left and 17° up, as in `runrf`. Its
///   muzzle is left of the crosshair then.
/// - A heavy repeater is a little lower, and points 34° up.
/// - A pistol is upright at the right side of the view, as in `g5r1`. The other hand is not on
///   it. Each pistol of a pair is upright on its own side, as in `g6r1`.
const HIGH_RIFLE: [GunPose; 2] = [
    GunPose::new([-0.02, 0.26, 0.33], [1.60, 0.23, -0.85]),
    GunPose::new([0.00, 0.28, 0.29], [1.51, -0.90, -0.29]),
];
const HIGH_HEAVY: [GunPose; 2] = [
    GunPose::new([-0.02, 0.27, 0.37], [1.63, 0.25, -0.76]),
    GunPose::new([-0.04, 0.31, 0.32], [1.51, -0.86, -0.16]),
];
const HIGH_PISTOL: [GunPose; 2] = [
    GunPose::new([0.56, 0.29, -0.09], [1.06, 0.21, -1.97]),
    GunPose::new([0.56, 0.29, -0.05], [1.20, 0.17, -1.85]),
];

impl Hold {
    /// The poses of a gun of a droid that has it up at ease (`HIGH_RIFLE`).
    /// In all else they are `was`. Two pistols are not held so.
    pub(crate) fn held_high(self, was: Poses) -> Poses {
        let [relaxed, relaxed_run] = match self {
            Hold::Rifle => HIGH_RIFLE,
            Hold::Heavy => HIGH_HEAVY,
            Hold::Pistol | Hold::BothHands => HIGH_PISTOL,
        };
        Poses {
            relaxed,
            relaxed_run,
            ..was
        }
    }

    pub(crate) fn poses(self) -> Poses {
        match self {
            Hold::Rifle => RIFLE,
            Hold::Heavy => HEAVY,
            Hold::Pistol => PISTOL,
            Hold::BothHands => BOTH_HANDS_POSES,
        }
    }

    /// The poses of the gun in each hand of a pair of pistols (`pair`), or
    /// else this hold's own poses.
    pub(crate) fn poses_in(self, pair: bool) -> Poses {
        match self {
            Hold::Pistol if pair => PAIR,
            _ => self.poses(),
        }
    }
}

/// A single pistol's poses `both` of the way from one hand's
/// (`Hold::Pistol`) to both hands' (`Hold::BothHands`), for a grip being
/// switched (`Grip`). Each pose is mixed by its muzzle and its aim point.
pub(crate) fn pistol_poses(both: f32) -> Poses {
    let mix = |one: GunPose, two: GunPose| one.toward(two, both);
    Poses {
        ready: mix(PISTOL.ready, BOTH_HANDS_POSES.ready),
        ready_run: mix(PISTOL.ready_run, BOTH_HANDS_POSES.ready_run),
        relaxed: mix(PISTOL.relaxed, BOTH_HANDS_POSES.relaxed),
        relaxed_run: mix(PISTOL.relaxed_run, BOTH_HANDS_POSES.relaxed_run),
        braced: mix(PISTOL.braced, BOTH_HANDS_POSES.braced),
    }
}

/// Which way the right elbow points (degrees out from straight down toward
/// the outside of the body, `asset_ja::rig::Aim::elbow`) while a single
/// pistol is held at the hip before the eyes, `both` of the way from one
/// hand to both hands (`Grip`). A pistol in one hand has its elbow 20° out
/// (`PISTOL_ELBOW_DEG`), and a pistol in both hands has it straight down
/// (`BOTH_HANDS_ELBOW_DEG`). A rifle and a heavy repeater leave the elbow
/// where the pose has it.
pub(crate) fn pistol_elbow_deg(both: f32) -> f32 {
    PISTOL_ELBOW_DEG + (BOTH_HANDS_ELBOW_DEG - PISTOL_ELBOW_DEG) * both.clamp(0.0, 1.0)
}

/// How long a single pistol's grip takes to change between one hand and
/// two (seconds), as the player switches it (`Grip`).
pub(crate) const GRIP_SWITCH_S: f32 = 0.35;
/// How far a pistol at the hip dips (metres) halfway through a grip switch,
/// as the left hand takes it or lets it go. At the sights it dips
/// `GRIP_DIP_SIGHTS_M`.
pub(crate) const GRIP_DIP_M: f32 = 0.015;
pub(crate) const GRIP_DIP_SIGHTS_M: f32 = 0.005;
/// How far a pistol at the hip rolls its top toward the left hand
/// (degrees) halfway through a grip switch. At the sights it rolls half as
/// far.
pub(crate) const GRIP_ROLL_DEG: f32 = 7.0;

/// A single pistol's grip before the eyes as it changes between one hand
/// and two (`pistol_grip`). The player switches it with the saber style key
/// (`grip_view`), at the hip or at the sights. Raising the pistol to the eye
/// or lowering it keeps the grip.
///
/// The grip goes from one hand to two over `GRIP_SWITCH_S`, eased in and
/// out as the raise to the eye is (`smoothstep`). The hold moves from one
/// hand's poses to both hands' (`pistol_poses`), the elbow turns
/// (`pistol_elbow_deg`), and the left hand reaches onto the grip or lets it
/// go (`asset_ja::rig::Aim::support_free`). Halfway through, the pistol dips
/// `GRIP_DIP_M` and rolls its top `GRIP_ROLL_DEG` toward the left hand, and
/// both come back as the switch ends. A grip that was never stepped starts
/// where the options have it, without a switch.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Grip {
    /// How far the grip has gone toward both hands (0 to 1), before the
    /// ease.
    share: Option<f32>,
}

impl Grip {
    /// Steps the grip by `dt_s` seconds toward what `both` says (true for
    /// both hands).
    pub(crate) fn step(&mut self, both: bool, dt_s: f32) {
        let wanted = f32::from(both);
        let share = self.share.get_or_insert(wanted);
        let most = dt_s.max(0.0) / GRIP_SWITCH_S;
        *share += (wanted - *share).clamp(-most, most);
    }

    /// The grip set at once to what `both` says, without a switch: for a
    /// gun that is not a single pistol before the eyes.
    pub(crate) fn snap(&mut self, both: bool) {
        self.share = Some(f32::from(both));
    }

    /// How far the grip is in both hands (0 to 1), eased.
    pub(crate) fn both(&self, wanted: bool) -> f32 {
        smoothstep(0.0, 1.0, self.share.unwrap_or(f32::from(wanted)))
    }

    /// How far into a switch the pistol is (0 to 1 halfway and back to 0).
    fn swing(&self) -> f32 {
        self.share.map_or(0.0, |share| {
            (std::f32::consts::PI * smoothstep(0.0, 1.0, share)).sin()
        })
    }

    /// How far the pistol dips now (metres) for a switch under way, raised
    /// `up` of the way to the eye.
    pub(crate) fn dip_m(&self, up: f32) -> f32 {
        let up = up.clamp(0.0, 1.0);
        self.swing() * (GRIP_DIP_M + (GRIP_DIP_SIGHTS_M - GRIP_DIP_M) * up)
    }

    /// How far the pistol rolls its top to the left now (degrees) for a
    /// switch under way, raised `up` of the way to the eye.
    pub(crate) fn roll_deg(&self, up: f32) -> f32 {
        self.swing() * GRIP_ROLL_DEG * (1.0 - 0.5 * up.clamp(0.0, 1.0))
    }
}

/// A single pistol held in both hands on a body seen from outside, as a
/// trained shooter holds one. The numbers are the muzzle and the point
/// the barrel runs to, in metres from the middle between the shoulders:
/// ahead, to the right, and down.
///
/// - At the low ready the pistol is held before the belt, in the middle of
///   the body, and points 50° down. The elbows are out at the sides, and
///   the forearms lie before the belly.
/// - Ready, it is held out before the upper chest and points level. Its
///   muzzle stands 0.74 m ahead of the shoulders and 0.06 m under them.
///   The pistol fires from this stance when [Aim] is not held, so a shot
///   does not push it out and pull it back.
/// - Aiming, both arms push it out before the chin.
const OUTSIDE_PISTOL_BOTH: Poses = Poses {
    ready: GunPose::new([0.74, 0.03, 0.06], [3.00, 0.03, 0.06]),
    ready_run: GunPose::new([0.55, 0.04, 0.26], [1.97, 0.04, 0.64]),
    relaxed: GunPose::new([0.50, 0.04, 0.60], [1.46, 0.04, 1.75]),
    relaxed_run: GunPose::new([0.50, 0.05, 0.50], [1.65, 0.05, 1.46]),
    braced: GunPose::new([0.84, 0.02, -0.10], [3.00, 0.02, -0.10]),
};

/// How a gun is held by a body seen from outside (`cast::gun_aim`): which
/// poses it takes, which way its elbow points, and how its holder stands.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Outside {
    /// One gun of a pair of pistols, the left gun if true.
    Pair(bool),
    /// A single pistol, held in both hands as far as the share says (0 for
    /// one hand, 1 for both).
    Pistol(f32),
    /// A rifle, a carbine or a bowcaster, held in both hands.
    Rifle,
    /// A repeating blaster lighter than the heavy one. Its stock is tucked
    /// under the arm, and it goes to the shoulder to aim.
    Repeater,
    /// KOTOR's Heavy Repeating Blaster, carried under the forearm.
    Heavy,
    /// A rifle or a carbine without a stock in the hands of a person, held in against the chest,
    /// and whether it is the disruptor rifle (`DISRUPTOR_AIMS`).
    Short(bool),
}

/// How a person points a pistol: the poses of the gun ready and aiming, as in `Poses`.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Pointed {
    ready: GunPose,
    aims: GunPose,
}

/// How a person points two pistols, and one pistol in one hand.
///
/// - With two pistols the chest faces the target (`POINTED_STANDS_PAIR`). Both pistols are
///   as far ahead and as high as each other, each on its own side, and both elbows are bent
///   by the same amount. Until they come down for a shot or to aim, both are held up beside
///   the head (`UP_PAIR`). The trunk bows the way the chest faces. A chest that is turned
///   to the right would lean to the right of the hips.
/// - A single pistol in one hand is held up beside the head (`UP_ONE`). For a shot it comes
///   down and in until it is level. The grip is then 14 cm to the right of the middle between
///   the shoulders, as far as while its holder aims. The elbow opens from 67° to 104°, and the
///   left hand comes up before the chest (`FREE_ARM`). The arm goes further out to aim.
/// - A single pistol in both hands keeps its own holds (`OUTSIDE_PISTOL_BOTH`), in a stance
///   of its own (`POINTED_STANDS_BOTH`).
/// - Aiming brings the pistols up to the height of the chin and of the cheek.
///
/// A body shows them as far as its trunk stands as it goes with them
/// (`asset_ja::act::Act::in_stance`). Otherwise it holds its guns at the ready poses of
/// `OUTSIDE_PAIR` and `OUTSIDE_PISTOL`.
const POINTED_PAIR: Pointed = Pointed {
    ready: GunPose::new([0.84, 0.165, 0.00], [3.00, 0.15, 0.00]),
    aims: GunPose::new([0.87, 0.15, -0.08], [3.00, 0.13, -0.08]),
};
const POINTED_ONE: Pointed = Pointed {
    ready: GunPose::new([0.86, 0.14, 0.06], [3.00, 0.05, 0.02]),
    aims: GunPose::new([0.95, 0.14, -0.11], [3.00, 0.05, -0.11]),
};
/// How much further ahead, to its own side and down a woman holds a pistol than a man
/// (metres, three numbers for each pose). Her arms are 6 cm shorter than his and her
/// shoulders are nearer to each other. With his numbers her elbows were up to 60°
/// straighter. With these every part of her arms points nearly as his does. Small
/// differences in the stance still tell a woman from a man (`WOMAN_STANDS`).
///
/// - One pistol in one hand: held up, held up in a run, pointing and aiming.
/// - Two pistols, the right one and the left one: at ease, at ease in a run, held up, held
///   up in a run, pointing and aiming.
/// - One pistol in both hands: at ease, at ease in a run, ready, ready in a run and aiming.
const WOMAN_ONE: [f32; 12] = [
    -0.030, 0.015, -0.010, -0.015, 0.010, -0.040, -0.020, 0.020, -0.030, -0.030, 0.020, -0.050,
];
const WOMAN_PAIR: [[f32; 18]; 2] = [
    [
        0.035, 0.060, -0.020, 0.035, 0.015, -0.005, -0.020, 0.010, -0.010, 0.010, 0.010, -0.040,
        0.0, 0.012, -0.015, -0.005, 0.012, -0.022,
    ],
    [
        0.025, 0.020, 0.060, 0.030, 0.020, 0.035, 0.030, 0.010, 0.005, 0.040, 0.010, -0.025, 0.0,
        0.012, -0.015, -0.005, 0.012, -0.022,
    ],
];
const WOMAN_BOTH: [f32; 15] = [
    0.025, 0.010, -0.020, 0.030, 0.005, -0.005, -0.015, 0.015, -0.030, 0.050, 0.005, -0.020,
    -0.020, 0.015, -0.030,
];

/// The move of pose number `at` in such a list.
fn woman_moves<const N: usize>(numbers: [f32; N], at: usize) -> [f32; 3] {
    std::array::from_fn(|i| numbers[at * 3 + i])
}

/// How a person holds two pistols at ease and ready: up beside the head, the right one and
/// the left one, standing and in a run. Each hand is at the height of its shoulder and 0.25
/// m out from the middle, with the elbow under it, and the pistol points 65° up. They come
/// down onto the target for a shot and to aim, and go back up 0.7 seconds after the last
/// shot (`Carry::on_target`).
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

/// Which way the elbows point as people point pistols (`Outside::elbows`), ready and
/// aiming: with a pair, and the right arm with a single pistol in one hand.
const POINTED_PAIR_ELBOWS: [[f32; 2]; 2] = [[18.0, 0.12], [18.0, 0.08]];
const POINTED_ONE_ELBOWS: [[f32; 2]; 2] = [[10.0, 0.15], [12.0, 0.0]];
/// The same as a single pistol in one hand is held up (`UP_ONE`).
const UP_ONE_ELBOWS: [f32; 2] = [14.0, 0.05];

/// How a person stands who points a pistol: how far the hips sink (metres) and how far
/// they are turned to the right (degrees), how far the chest is turned to the right and
/// how far it bows (degrees), and where the right and the left foot stand. A foot has how
/// far ahead of the hips it is, how far out to its side (metres), and how far its toes
/// point out (degrees). Each has the numbers for a ready pistol and for one that aims.
type Stands = [[f32; 10]; 2];
/// The stance with two pistols, and then with one pistol in one hand.
///
/// With two pistols the turn of the chest is further to the left to aim, because Jedi Academy's
/// own pose under it turns the shoulders 14° to the right there. They face the target in both
/// poses.
const POINTED_STANDS_PAIR: Stands = [
    [
        0.060, 16.0, 2.0, 18.0, -0.165, 0.145, 32.0, 0.150, 0.155, 2.0,
    ],
    [
        0.070, 16.0, -12.0, 18.0, -0.165, 0.145, 32.0, 0.150, 0.155, 2.0,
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
/// How a person stands with a pistol in both hands, as trained shooters do. The left foot
/// is ahead, the knees are bent, the shoulders are in front of the hips, and the chest is
/// nearly square to the target with its right side a little back. The numbers go by motion
/// capture of two trained people and by the manuals of the US Army (TC 3-23.35) and the
/// Marine Corps (MCRP 3-01B). Jedi Academy's own stance turns the right side of the chest
/// ahead, which bends the right elbow by 80° and the left one by 31°.
///
/// The feet are 0.13 m apart to the sides, about as far as in the walk and the run.
const POINTED_STANDS_BOTH: Stands = [
    [
        0.045, 12.0, 8.0, 22.0, -0.150, 0.065, 22.0, 0.145, 0.065, 4.0,
    ],
    [
        0.055, 12.0, 9.0, 32.0, -0.160, 0.070, 22.0, 0.155, 0.070, 4.0,
    ],
];
/// How the legs of the same person stand while the pistol is lowered (the numbers of the hips
/// and of the feet in `Stands`, and how far the hips tip forward). The trunk and the arms are
/// JA's then (`OUTSIDE_PISTOL_BOTH`). JA's own legs stand 0.37 m apart there.
const LOWERED_STANDS_BOTH: [f32; 9] = [0.020, 8.0, -0.090, 0.070, 18.0, 0.100, 0.070, 5.0, 2.0];
/// The same with a lowered long gun, and with a lowered heavy repeating blaster. The feet are
/// 0.24 m apart to the sides. JA's own are 0.37 m apart, so they slid by 10 cm each as a rifle
/// came up or went down.
const LOWERED_STANDS_LONG: [f32; 9] = [0.020, 8.0, -0.110, 0.120, 20.0, 0.110, 0.120, 8.0, 2.0];
const LOWERED_STANDS_HEAVY: [f32; 9] = [0.030, 10.0, -0.130, 0.125, 22.0, 0.120, 0.125, 8.0, 2.0];
/// The same with a rifle and with a repeating blaster lighter than the heavy one. The chest
/// is turned as far to the right ready as aiming, so the trunk does not swing as the gun
/// comes up to the eye.
///
/// The hips tip forward (`TIPS_LONG`) and the back is rounded over them into the gun, more
/// to aim than ready. The shoulders are in front of the hips then, as those of a trained
/// shooter in motion capture are, whose line from the hips to the shoulders leans 19°. The
/// heavy repeating blaster is held lower, so its holder stands lower.
///
/// The trunk bows the way the chest faces. A chest that is turned and bowed further takes
/// the rifle out to the right of the hips and bends the neck far back.
const STANDS_LONG: Stands = [
    [
        0.050, 12.0, 18.0, 22.0, -0.170, 0.085, 22.0, 0.155, 0.085, 4.0,
    ],
    [
        0.065, 12.0, 18.0, 28.0, -0.185, 0.090, 22.0, 0.160, 0.090, 4.0,
    ],
];
/// How much further to the right a woman turns her chest with a blaster carbine that has a stock
/// (degrees). Her left hand does not reach in front of the magazine otherwise
/// (`weapons::GunShape::behind_magazine`).
pub(crate) const WOMAN_REACHES_OVER: f32 = 16.0;
/// How far the hips tip forward in a stance (degrees), so that the whole back leans into the
/// gun: as the pistols are held up, ready and aiming. With a rifle and a repeating blaster
/// lighter than the heavy one, with the heavy one, with two pistols, and with one pistol in
/// one hand and in both.
const TIPS_LONG: [f32; 3] = [8.0, 9.0, 14.0];
const TIPS_HEAVY: [f32; 3] = [5.0, 5.0, 9.0];
const TIPS_PAIR: [f32; 3] = [5.0, 6.0, 8.0];
const TIPS_ONE: [f32; 3] = [5.0, 6.0, 8.0];
const TIPS_BOTH: [f32; 3] = [6.0, 6.0, 11.0];
/// The same with the heavy repeating blaster. The feet are 0.22 m apart to the sides, a little
/// further than with a rifle.
const STANDS_HEAVY: Stands = [
    [
        0.060, 14.0, 24.0, 20.0, -0.200, 0.110, 24.0, 0.140, 0.110, 5.0,
    ],
    [
        0.070, 14.0, 24.0, 28.0, -0.200, 0.115, 24.0, 0.140, 0.115, 5.0,
    ],
];
/// How far the right shoulder comes to the stock of a long gun in that stance: to its own
/// side, ahead and up (metres). A shooter rolls the shoulder forward into the stock. The pose of
/// Jedi Academy under it has a man's shoulder joint about 3 cm higher than at rest, and this takes
/// it down again, so that the sleeve runs on from the shoulder into the arm.
const SHOULDER_TO_STOCK: [f32; 3] = [0.0, 0.02, -0.025];
/// The same with a gun that has no stock. Its holder pulls the elbow back, and the shoulder goes
/// back with it.
const SHOULDER_OF_SHORT: [f32; 3] = [0.0, -0.01, -0.025];
/// The same for a woman with a stock. The shoulder joints of the female skeleton are
/// further behind the chest than the male ones. Hers comes further ahead, so that her right
/// arm points nearly as a man's does.
const WOMAN_SHOULDER_TO_STOCK: [f32; 3] = [0.0, 0.05, 0.0];
/// How much further ahead, to the right and down a woman holds the stock of a ready rifle
/// (metres, `RIFLE_IN_SHOULDER`), which is what her shoulder does not make up for.
const WOMAN_STOCK: [f32; 3] = [0.035, 0.0, -0.0075];
/// The same with a repeating blaster (`REPEATER_IN_SHOULDER`).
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
/// The point of a gun that goes into the shoulder of its holder (`weapons::GunShape::seat`
/// in the gun's own space), as far back as the holder has it (`SEATS`) with the gun
/// pointing `down` (degrees). A gun without a stock is not put there (`OUTSIDE_SHORT`).
pub(crate) fn seat_of(shape: &crate::weapons::GunShape, woman: bool, down: f32) -> Vec3 {
    let seat = shape.seat - shape.barrel * shape.held_out(woman, down);
    if !shape.has_stock() {
        return seat;
    }
    let [[a, b], [c, d], [e, f]] = SEATS[usize::from(woman)];
    let steep = (down / 35.0).clamp(-1.0, 1.0);
    let to = if steep > 0.0 { [c, d] } else { [e, f] };
    let [ahead, higher] = [a + (to[0] - a) * steep.abs(), b + (to[1] - b) * steep.abs()];
    let ahead = ahead.max(-shape.room_behind());
    seat - shape.barrel * ahead - shape.up * higher
}

/// Where a ready rifle is in that stance: its stock lies in the shoulder, and it points
/// level and ahead (`OUTSIDE_RIFLE`).
const RIFLE_IN_SHOULDER: GunPose = GunPose::new([0.015, 0.105, 0.0125], [3.00, 0.105, 0.0125]);
/// The same for a repeating blaster lighter than the heavy one (`OUTSIDE_REPEATER`), which is
/// held a little lower and further out.
const REPEATER_IN_SHOULDER: GunPose = GunPose::new([0.0, 0.13, 0.0425], [3.00, 0.115, 0.0425]);
/// How a person stands with two pistols held up beside the head. The feet are where they are as
/// the pistols point. The chest is nearly square, so that both pistols are the same distance
/// from the head.
const UP_STANDS_PAIR: [f32; 10] = [
    0.060, 28.0, 10.0, 18.0, -0.165, 0.145, 32.0, 0.150, 0.155, 2.0,
];
/// The same with one pistol held up in one hand. The feet are 0.38 m apart ahead and behind
/// and 0.33 m apart to the sides, the left one ahead, and the knees are bent.
const UP_STANDS_ONE: [f32; 10] = [
    0.055, 16.0, -14.0, 14.0, -0.190, 0.165, 30.0, 0.190, 0.165, 4.0,
];
/// Where the left hand is while the right one has a pistol by itself, from the left
/// shoulder: ahead, out to the left and down (metres). Then the way its elbow points.
///
/// - The first is for a pistol that is held up. The hand is beside the hip and the elbow a
///   little bent.
/// - The second is for a pistol that points at something. Many people who shoot with one hand
///   draw the other one up to the chest as a fist, because that holds the body steady. The elbow
///   is low and close to the ribs. The arm goes there from its swing in about 0.25 seconds.
///
/// In a walk and a run the arm swings as Jedi Academy has it in the animation of the legs, whose
/// hands are empty (`asset_ja::act::Stance::loose`). The fist before the chest keeps
/// `FREE_ARM_KEEPS` of that swing, and it is never further back than the first place.
///
/// An arm that only follows the chest would swing 34 cm back for a shot and to aim.
const FREE_ARM: [[f32; 6]; 2] = [
    [0.08, 0.16, 0.43, -0.85, 0.45, 0.10],
    [0.19, -0.08, 0.19, -0.40, 0.35, 0.85],
];
const WOMAN_FREE_ARM: [[f32; 6]; 2] = [
    [0.07, 0.13, 0.43, -0.92, 0.25, 0.10],
    [0.18, -0.07, 0.18, -0.40, 0.30, 0.85],
];
/// How much of its swing that arm keeps in a walk and a run while the pistol points at
/// something (a share).
const FREE_ARM_KEEPS: f32 = 0.25;
/// How much of a chest's turn to the side is left while the body walks (a share).
const WALKS_TURNED: f32 = 0.72;
/// How far a trunk bows with a look down and leans back with a look up, for each degree
/// of the look, and how far at most (degrees: down, up). Looking far down, less is left of
/// the bow that it stands in (a share).
const LOOK_BOWS: (f32, [f32; 2]) = (0.36, [22.0, 30.0]);
const LOOK_BOW_LEFT: f32 = 0.45;
/// How wide and how low a woman stands (shares of a man's numbers). A woman's body moves
/// each foot up to 3.5 cm in by itself (`asset_ja::rig`), so her feet are 0.30 m apart
/// where his are 0.37 m.
const WOMAN_STANDS: (f32, f32) = (1.0, 0.85);
/// How much further out a woman puts each foot with a gun that both her hands hold (metres).
/// Those stances are narrow, and seen from the front her ankles were 10 to 12 cm apart in them,
/// where a man's are 24 to 25 cm apart.
const WOMAN_FEET_OUT: f32 = 0.04;
/// How much further a woman's hips tip forward and her chest bows with a long gun (degrees).
/// Her back is as far in front of her hips as a man's then.
const WOMAN_LEANS: [f32; 2] = [2.0, 2.0];

impl Outside {
    /// The stance of a gun held as `hold`: one of a `pair`, the `left` one,
    /// or a single pistol `both` of the way into both hands. `heavy` says
    /// that a repeating blaster is KOTOR's Heavy Repeating Blaster
    /// (`weapons::Wielded::heavy_repeater`).
    pub(crate) fn of(hold: Hold, (pair, left): (bool, bool), both: f32, heavy: bool) -> Outside {
        match hold {
            Hold::Pistol | Hold::BothHands if pair => Outside::Pair(left),
            Hold::Pistol | Hold::BothHands => Outside::Pistol(both.clamp(0.0, 1.0)),
            Hold::Rifle => Outside::Rifle,
            Hold::Heavy if heavy => Outside::Heavy,
            Hold::Heavy => Outside::Repeater,
        }
    }

    /// The same for a gun that has no stock in the hands of a person, and whether it is the
    /// disruptor rifle (`weapons::Wielded::disruptor_rifle`).
    pub(crate) fn without_stock(self, disruptor: bool) -> Outside {
        match self {
            Outside::Rifle | Outside::Repeater => Outside::Short(disruptor),
            _ => self,
        }
    }

    /// The poses of the gun, measured from the middle between the
    /// shoulders (`carried_outside_looking`).
    pub(crate) fn poses(self) -> Poses {
        match self {
            Outside::Pair(_) => OUTSIDE_PAIR,
            Outside::Pistol(both) => {
                let (one, two) = (OUTSIDE_PISTOL, OUTSIDE_PISTOL_BOTH);
                Poses {
                    ready: one.ready.toward(two.ready, both),
                    ready_run: one.ready_run.toward(two.ready_run, both),
                    relaxed: one.relaxed.toward(two.relaxed, both),
                    relaxed_run: one.relaxed_run.toward(two.relaxed_run, both),
                    braced: one.braced.toward(two.braced, both),
                }
            }
            Outside::Rifle => OUTSIDE_RIFLE,
            Outside::Repeater => OUTSIDE_REPEATER,
            Outside::Heavy => OUTSIDE_HEAVY,
            Outside::Short(false) => OUTSIDE_SHORT,
            Outside::Short(true) => Poses {
                braced: DISRUPTOR_AIMS,
                ..OUTSIDE_SHORT
            },
        }
    }

    /// The poses of the gun of a body whose trunk is `turned` of the way (0 to 1) in the
    /// stance that a person points a pistol in (`stands`).
    pub(crate) fn poses_turned(self, turned: f32) -> Poses {
        let was = self.poses();
        let to = match self {
            Outside::Pair(_) => POINTED_PAIR,
            Outside::Pistol(_) => POINTED_ONE,
            Outside::Rifle | Outside::Repeater => {
                let to = if self == Outside::Rifle {
                    RIFLE_IN_SHOULDER
                } else {
                    REPEATER_IN_SHOULDER
                };
                return Poses {
                    ready: was.ready.toward(to, turned),
                    ..was
                };
            }
            Outside::Heavy | Outside::Short(_) => return was,
        };
        // Both hands on a pistol hold it as they did.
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
                let [mut stands, mut runs] = UP_PAIR[usize::from(left)];
                if woman {
                    let by = |at| woman_moves(WOMAN_PAIR[usize::from(left)], at);
                    poses.relaxed = poses.relaxed.moved(by(0));
                    poses.relaxed_run = poses.relaxed_run.moved(by(1));
                    (stands, runs) = (stands.moved(by(2)), runs.moved(by(3)));
                    poses.ready = poses.ready.moved(by(4));
                    poses.braced = poses.braced.moved(by(5));
                }
                let up = stands.toward(runs, carry.run);
                let up = ease(&poses).toward(up, smoothstep(0.0, 1.0, carry.ready));
                down(up, &poses)
            }
            Outside::Pistol(both) => {
                let mut one = Outside::Pistol(0.0).poses_turned(turned);
                let mut two = Outside::Pistol(1.0).poses_turned(turned);
                if woman {
                    let by = |at| woman_moves(WOMAN_ONE, at);
                    one.relaxed = one.relaxed.moved(by(0));
                    one.relaxed_run = one.relaxed_run.moved(by(1));
                    one.ready = one.ready.moved(by(2));
                    one.braced = one.braced.moved(by(3));
                    let by = |at| woman_moves(WOMAN_BOTH, at);
                    two.relaxed = two.relaxed.moved(by(0));
                    two.relaxed_run = two.relaxed_run.moved(by(1));
                    two.ready = two.ready.moved(by(2));
                    two.ready_run = two.ready_run.moved(by(3));
                    two.braced = two.braced.moved(by(4));
                }
                down(ease(&one), &one).toward(carry.pose_outside(&two), both)
            }
            _ => {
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

    /// How far the frame that a person holds this gun in tips with a look up and down (0 to
    /// 1). Two pistols and one in one hand do not tip while they are held up, and any other
    /// gun tips as far as it is ready.
    ///
    /// A pistol that is held up points 84° up. If it tipped with the look, a look 6° up
    /// would take it past the vertical, and the hand would turn over by up to 161°.
    pub(crate) fn tips(self, carry: &Carry) -> f32 {
        let ready = carry.follows_view();
        ready + (carry.on_target() - ready) * self.points()
    }

    /// How far a person points this gun as `Pointed` has it (0 to 1): all
    /// of it with a pair and with a pistol in one hand, and nothing with a pistol in both
    /// hands or with any other gun.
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
    pub(crate) fn stands(
        self,
        carry: &Carry,
        pitch: f32,
        manner: asset_ja::act::Manner,
    ) -> asset_ja::act::Stance {
        let mix = |a: [f32; 10], b: [f32; 10], share: f32| -> [f32; 10] {
            std::array::from_fn(|i| a[i] + (b[i] - a[i]) * share)
        };
        let aims = smoothstep(0.0, 1.0, carry.brace);
        let (stands, alone, points) = match self {
            Outside::Pair(_) => {
                let [ready, aimed] = POINTED_STANDS_PAIR;
                let on = carry.on_target();
                (mix(UP_STANDS_PAIR, mix(ready, aimed, aims), on), 0.0, on)
            }
            Outside::Pistol(both) => {
                let both = both.clamp(0.0, 1.0);
                let [ready, aimed] = POINTED_STANDS_ONE;
                let on = carry.on_target();
                let one = mix(UP_STANDS_ONE, mix(ready, aimed, aims), on);
                let [ready, aimed] = POINTED_STANDS_BOTH;
                let two = mix(ready, aimed, aims);
                (mix(one, two, both), 1.0 - both, on + (1.0 - on) * both)
            }
            Outside::Rifle | Outside::Repeater | Outside::Short(_) => {
                let [ready, aimed] = STANDS_LONG;
                (mix(ready, aimed, aims), 0.0, 1.0)
            }
            Outside::Heavy => {
                let [ready, aimed] = STANDS_HEAVY;
                (mix(ready, aimed, aims), 0.0, 1.0)
            }
        };
        // The left arm would not reach a long gun over a chest that turns back.
        let keeps = if self.pistol() { WALKS_TURNED } else { 1.0 };
        let run = carry.run.clamp(0.0, 1.0);
        // A pistol in one hand is held up at ease too, and its holder stands so with it.
        let ready = smoothstep(0.0, 1.0, carry.ready).max(aims).max(alone);
        let held = ready * (1.0 - run);
        let [mut sinks, mut hips, chest, bows, a, b, c, d, e, f] = stands;
        let mut feet = [a, b, c, d, e, f];
        let walks = smoothstep(0.08, 0.30, carry.pace);
        let (narrow, low) = match manner {
            asset_ja::act::Manner::Woman => WOMAN_STANDS,
            asset_ja::act::Manner::Man => (1.0, 1.0),
        };
        let (each, [down, up]) = LOOK_BOWS;
        let steep = smoothstep(20.0, 75.0, pitch);
        let [hangs, guards] = match manner {
            asset_ja::act::Manner::Woman => WOMAN_FREE_ARM,
            asset_ja::act::Manner::Man => FREE_ARM,
        };
        let on = carry.on_target();
        let [x, y, z, ex, ey, ez]: [f32; 6] =
            std::array::from_fn(|i| hangs[i] + (guards[i] - hangs[i]) * on);
        let loose = run.max(walks) * (1.0 + (FREE_ARM_KEEPS - 1.0) * on);
        let tips = |[up, ready, aimed]: [f32; 3]| -> f32 {
            let ready = up + (ready - up) * carry.on_target();
            ready + (aimed - ready) * aims
        };
        let tips = match self {
            Outside::Rifle | Outside::Repeater | Outside::Short(_) => tips(TIPS_LONG),
            Outside::Heavy => tips(TIPS_HEAVY),
            Outside::Pair(_) => tips(TIPS_PAIR),
            Outside::Pistol(both) => {
                let [one, two] = [tips(TIPS_ONE), tips(TIPS_BOTH)];
                one + (two - one) * both.clamp(0.0, 1.0)
            }
        };
        let leans = match (
            manner,
            self.shouldered() || matches!(self, Outside::Short(_)),
        ) {
            (asset_ja::act::Manner::Woman, true) => WOMAN_LEANS,
            _ => [0.0; 2],
        };
        let (mut tips, bows) = (tips + leans[0], bows + leans[1]);
        // With a lowered gun that both hands hold only the legs have a stance.
        let mut legs = held;
        let lowered = match self {
            Outside::Pistol(both) => Some((both, LOWERED_STANDS_BOTH)),
            Outside::Rifle | Outside::Repeater | Outside::Short(_) => {
                Some((1.0, LOWERED_STANDS_LONG))
            }
            Outside::Heavy => Some((1.0, LOWERED_STANDS_HEAVY)),
            Outside::Pair(_) => None,
        };
        if let Some((both, [sunk, turned, places @ .., tipped])) = lowered {
            let low = (1.0 - ready) * both.clamp(0.0, 1.0);
            legs = (ready + low).min(1.0) * (1.0 - run);
            let share = low / (ready + low).max(1e-3);
            let part = |own: &mut f32, to: f32| *own += (to - *own) * share;
            part(&mut sinks, sunk);
            part(&mut hips, turned);
            part(&mut tips, tipped);
            feet.iter_mut().zip(places).for_each(|(a, b)| part(a, b));
        }
        let [a, mut b, c, d, mut e, f] = feet;
        if matches!(manner, asset_ja::act::Manner::Woman) {
            let both = match self {
                Outside::Pair(_) => 0.0,
                Outside::Pistol(both) => both.clamp(0.0, 1.0),
                _ => 1.0,
            };
            b += WOMAN_FEET_OUT * both;
            e += WOMAN_FEET_OUT * both;
        }
        asset_ja::act::Stance {
            stands: legs,
            trunk: held,
            sinks: sinks * low,
            hips,
            tips,
            chest: chest * (1.0 + (keeps - 1.0) * walks),
            bows: bows * (1.0 + (LOOK_BOW_LEFT - 1.0) * steep),
            looks: (pitch * each).clamp(-up, down) * points,
            feet: [[a * narrow, b * narrow, c], [d * narrow, e * narrow, f]],
            free: ([x, y, z], [ex, ey, ez], alone),
            loose,
            shoulder: match (self.shouldered(), manner) {
                (false, _) if matches!(self, Outside::Short(_)) => SHOULDER_OF_SHORT.into(),
                (false, _) => Vec3::ZERO,
                (true, asset_ja::act::Manner::Man) => SHOULDER_TO_STOCK.into(),
                (true, asset_ja::act::Manner::Woman) => WOMAN_SHOULDER_TO_STOCK.into(),
            },
            aims,
        }
    }

    /// How much further out than its pose a person has this ready long gun (metres), which is
    /// below 0 for one that is further back. The end of a stock is against the body
    /// (`STOCK_BACK`) as far as the trunk is `turned` in its stance. A gun without a stock is
    /// further ahead as it points down (`SHORT_AHEAD_DOWN`) and on a woman (`SHORT_WOMAN_AHEAD`).
    pub(crate) fn out(
        self,
        shape: &crate::weapons::GunShape,
        (woman, down, turned): (bool, f32, f32),
    ) -> f32 {
        let of = match self {
            Outside::Short(_) => {
                let own = if woman { SHORT_WOMAN_AHEAD } else { 0.0 };
                return own + SHORT_AHEAD_DOWN * (down / 35.0).clamp(0.0, 1.5);
            }
            Outside::Repeater => 1,
            _ => 0,
        };
        let back = STOCK_BACK[of][usize::from(woman)].min(shape.room_behind());
        shape.held_out(woman, down) - back * turned
    }

    /// Whether the gun is put to the shoulder as it is raised to aim
    /// (`asset_ja::rig::Aim::butt`). A rifle is, and so is a repeating
    /// blaster lighter than the heavy one. The heavy one stays under the
    /// arm.
    pub(crate) fn shouldered(self) -> bool {
        matches!(self, Outside::Rifle | Outside::Repeater)
    }

    /// Whether the gun is a pistol.
    pub(crate) fn pistol(self) -> bool {
        matches!(self, Outside::Pair(_) | Outside::Pistol(_))
    }

    /// Which way the gun arm's elbow points at the low ready, ready and
    /// aiming: degrees out from straight down, and how far back as a share
    /// of that way's length (`asset_ja::rig::Aim::elbow_back`). None for a
    /// rifle, whose elbows the stock at the shoulder and the carry place.
    fn elbows(self) -> Option<[[f32; 2]; 3]> {
        let was = match self {
            Outside::Pair(_) => OUTSIDE_PAIR_ELBOWS,
            Outside::Pistol(both) => {
                let (one, two) = (OUTSIDE_PISTOL_ELBOWS, OUTSIDE_PISTOL_BOTH_ELBOWS);
                std::array::from_fn(|pose| {
                    std::array::from_fn(|i| one[pose][i] + (two[pose][i] - one[pose][i]) * both)
                })
            }
            Outside::Rifle => return None,
            Outside::Repeater => OUTSIDE_REPEATER_ELBOWS,
            Outside::Heavy => OUTSIDE_HEAVY_ELBOWS,
            Outside::Short(_) => OUTSIDE_SHORT_ELBOWS,
        };
        Some(was)
    }

    /// The gun arm's elbow now, as `carry` has the gun: the angle out from
    /// straight down (radians) and how far back. The body is `turned` of the way in the
    /// stance that a person points a pistol in.
    pub(crate) fn elbow(self, carry: &Carry, turned: f32) -> Option<(f32, f32)> {
        let [relaxed, ready, braced] = self.elbows()?;
        let mix =
            |a: [f32; 2], b: [f32; 2], share: f32| [0, 1].map(|i| a[i] + (b[i] - a[i]) * share);
        let to = match self {
            Outside::Pair(_) => Some(POINTED_PAIR_ELBOWS),
            Outside::Pistol(_) => Some(POINTED_ONE_ELBOWS),
            _ => None,
        };
        let turned = turned * self.points();
        let [ready, braced] = match to {
            Some([to_ready, to_aims]) => {
                [mix(ready, to_ready, turned), mix(braced, to_aims, turned)]
            }
            None => [ready, braced],
        };
        // Pistols that are held up come down from there (`pose`).
        let (relaxed, ready) = match self {
            Outside::Pair(_) => {
                let up = UP_PAIR_ELBOWS;
                (relaxed, mix(up, ready, carry.on_target()))
            }
            Outside::Pistol(both) => {
                let up = UP_ONE_ELBOWS;
                let one = 1.0 - both.clamp(0.0, 1.0);
                let held = mix(up, ready, carry.on_target());
                (mix(relaxed, up, one), mix(ready, held, one))
            }
            _ => (relaxed, ready),
        };
        let part = |i: usize| carry.mix_outside([relaxed[i], ready[i], braced[i]]);
        Some((part(0).to_radians(), part(1)))
    }

    /// How the holder stands now, as `carry` has the gun: how far the
    /// trunk leans forward (radians) and how far the hips sink (metres).
    pub(crate) fn posture(self, carry: &Carry) -> (f32, f32) {
        let was = match self {
            Outside::Pair(_) => OUTSIDE_PAIR_POSTURE,
            Outside::Pistol(_) => OUTSIDE_PISTOL_POSTURE,
            Outside::Rifle | Outside::Short(_) => OUTSIDE_RIFLE_POSTURE,
            Outside::Repeater => OUTSIDE_REPEATER_POSTURE,
            Outside::Heavy => OUTSIDE_HEAVY_POSTURE,
        };
        let [relaxed, ready, braced] = was;
        let part = |i: usize| carry.mix_outside([relaxed[i], ready[i], braced[i]]);
        (part(0).to_radians(), part(1))
    }
}

/// Which way each elbow of a pair of pistols points at the low ready,
/// ready and aiming (`Outside::elbows`). At the low ready the arms hang,
/// and the elbows point back. Aiming, the arms are out and the elbows
/// point down and a little out.
const OUTSIDE_PAIR_ELBOWS: [[f32; 2]; 3] = [[12.0, 1.0], [20.0, 0.3], [25.0, 0.0]];
/// The same for a single pistol in one hand, and in both hands.
const OUTSIDE_PISTOL_ELBOWS: [[f32; 2]; 3] = [[18.0, 0.2], [20.0, 0.3], [20.0, 0.0]];
const OUTSIDE_PISTOL_BOTH_ELBOWS: [[f32; 2]; 3] = [[45.0, 0.0], [40.0, 0.3], [30.0, 0.0]];
/// The same for the heavy repeating blaster carried under the forearm, and for a lighter
/// repeating blaster with its stock under the arm. The elbow of a person with the heavy one
/// is closer to the body, so that the upper arm does not stand off it in an aim down. The
/// elbow of a person with a gun that has no stock points back, close to the body.
const OUTSIDE_SHORT_ELBOWS: [[f32; 2]; 3] = [[14.0, 1.5], [14.0, 1.5], [14.0, 1.5]];
const OUTSIDE_HEAVY_ELBOWS: [[f32; 2]; 3] = [[16.0, 1.5], [20.0, 1.3], [20.0, 1.3]];
const OUTSIDE_REPEATER_ELBOWS: [[f32; 2]; 3] = [[37.0, 1.1], [37.0, 1.1], [37.0, 1.1]];

/// How a man stands with each kind of gun at the low ready, ready and
/// aiming (`Outside::posture`): how far his trunk leans forward (degrees)
/// and how far his hips sink as his knees bend (metres). At the low ready
/// he stands upright. With two pistols ready he leans 5° forward and his
/// hips sink 3 cm. Aiming them, he leans 10° and sinks 5 cm. A single
/// pistol and a rifle take a degree or two more. A man with a repeating
/// blaster stands lower in every stance, since the gun is heavy: his hips
/// sink 7 cm while he aims.
const OUTSIDE_PAIR_POSTURE: [[f32; 2]; 3] = [[0.0, 0.0], [5.0, 0.03], [10.0, 0.05]];
const OUTSIDE_PISTOL_POSTURE: [[f32; 2]; 3] = [[0.0, 0.0], [6.0, 0.03], [11.0, 0.05]];
const OUTSIDE_RIFLE_POSTURE: [[f32; 2]; 3] = [[0.0, 0.0], [7.0, 0.03], [12.0, 0.05]];
const OUTSIDE_REPEATER_POSTURE: [[f32; 2]; 3] = [[1.0, 0.01], [7.0, 0.04], [12.0, 0.05]];
const OUTSIDE_HEAVY_POSTURE: [[f32; 2]; 3] = [[2.0, 0.02], [7.0, 0.05], [10.0, 0.07]];

/// How fast a character goes at a full run, for the sway and the run pose
/// (metres a second). KOTOR's player runs 5.4 m/s.
/// The speed of a run (metres a second), shared with `fp_block`.
pub(crate) const RUN_SPEED: f32 = 5.2;
/// From what share of a full run the run pose starts to show, and from
/// which it shows in full. A pad's stick pushed part of the way jogs below
/// it, so a jog keeps the ready hold or the hold at ease and only sways
/// more.
const RUN_FROM: (f32, f32) = (0.78, 0.96);
/// How long the gun takes to go between its poses (seconds, the time
/// constants): to ready, to ease, the run, and pulled in.
const READY_S: f32 = 0.09;
const RELAX_S: f32 = 0.16;
const RUN_S: f32 = 0.16;
const BRACE_S: f32 = 0.07;
/// How long the raise to the eye trails the sim's raise (seconds, the time
/// constant). The sim raises a gun over 200 ms and lowers it over 150 ms.
/// Eased a second time, the gun would reach the eye within two frames.
/// Trailing the sim's raise by this, it arrives over about a quarter of a
/// second.
const SIGHT_S: f32 = 0.035;
/// How long the pace the sway goes by takes to follow the speed (seconds).
const PACE_S: f32 = 0.12;
/// How much of the sway is left with the gun raised to the eye (a share).
const SWAY_AT_SIGHTS: f32 = 0.15;

/// How far behind the muzzle a gun held in one hand turns (metres): about
/// where the hand grips it (`Carry::turn`). A gun held in both hands turns
/// about its seat while it is at the hip. At the sights it turns about a
/// point `REAR_SIGHT_SHARE` of the way from its seat to its muzzle, about
/// where its rear sight is, so the rear sight stays nearly still.
pub(crate) const PISTOL_PIVOT_M: f32 = 0.15;
pub(crate) const REAR_SIGHT_SHARE: f32 = 0.4;

/// How far a gun raised to the eye lags behind the view as the view turns:
/// as far as the view turns in `LAG_S` seconds, and `LAG_MOST_DEG` degrees
/// at most. The lag comes and goes over `LAG_EASE_S` (seconds, the time
/// constant). A view turning at 100 degrees a second leaves the gun 0.6
/// degrees behind. A gun at the hip does not lag.
const LAG_S: f32 = 0.006;
const LAG_MOST_DEG: f32 = 1.2;
const LAG_EASE_S: f32 = 0.05;

/// How far the steps turn a gun raised to the eye (degrees). Walking, its
/// muzzle swings 0.17 degrees from side to side and 0.10 degrees up and
/// down. At a full run it swings 0.33 and 0.20 degrees. The first-person
/// tuning's `sway` scales it too.
const SIGHTS_SWAY_DEG: [[f32; 2]; 2] = [[0.08, 0.25], [0.05, 0.15]];

/// How far a gun rolls on its way up to the eye at most (degrees, its top
/// to the left). Metro Exodus rolls its guns about this far as they come
/// up to the eye (`cant_deg`).
const CANT_DEG: f32 = 10.0;

/// The settle as the gun arrives at the eye (`Carry::settle`). It starts
/// once the gun is `SETTLE_FROM` of the way up. At most the rear of the gun
/// rises `SETTLE_M` (metres) past the line of sight, and the gun rolls
/// `SETTLE_ROLL_DEG` (degrees) past upright. One swing takes
/// `SETTLE_SWING_S` (seconds), and the settle dies away over
/// `SETTLE_DIE_S` (seconds, the time constant). In all it rises 2.4 mm,
/// dips 0.8 mm and is gone within a quarter of a second.
const SETTLE_FROM: f32 = 0.97;
pub(crate) const SETTLE_M: f32 = 0.004;
pub(crate) const SETTLE_ROLL_DEG: f32 = 1.5;
const SETTLE_SWING_S: f32 = 0.16;
const SETTLE_DIE_S: f32 = 0.07;

/// What the gun's hold follows over time: how ready, how far into a run,
/// how far pulled in and how far raised it is (each 0 to 1), the steps'
/// phase and the pace.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Carry {
    ms: Option<f64>,
    pub(crate) ready: f32,
    pub(crate) run: f32,
    pub(crate) brace: f32,
    pub(crate) sight: f32,
    /// How far pistols that are held up are down on the target (0 to 1,
    /// `LEVELS_S`).
    level: f32,
    stride: f32,
    pace: f32,
    /// The view angles at the last step (degrees: pitch down, yaw left),
    /// and how far the gun lags behind the view's turn (degrees: muzzle up,
    /// muzzle to the left, `LAG_S`).
    view: Option<[f32; 2]>,
    lag: [f32; 2],
    /// When the raise to the eye last passed `SETTLE_FROM` on its way up
    /// (sim ms), for the settle (`settle`).
    arrived_ms: Option<f64>,
}

/// What the gun's holder does this frame, as `Carry::step` takes it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Doing {
    /// In a fight, or it fired or aimed a moment ago: the ready hold.
    pub ready: bool,
    /// It fired within the last moments, or it aims or charges a shot: no
    /// run pose, whatever its speed.
    pub shooting: bool,
    /// It fired within the last quarter of a second.
    pub fired: bool,
    /// It is a person with two pistols, or with one in one hand, seen from outside. They are
    /// held up while they are ready, and come down only for a shot and to aim (`UP_PAIR`,
    /// `UP_ONE`).
    pub holds_up: bool,
    /// How far the sim has the gun raised by [Aim] or a special (0 to 1,
    /// eased), and whether this gun goes to the eye for it. A gun that
    /// does not is pulled in instead (`Poses::braced`).
    pub raised: f32,
    pub to_eye: bool,
    /// How fast it moves over the ground (metres a second), and whether it
    /// stands on the ground.
    pub speed: f32,
    pub grounded: bool,
    /// Its view angles (degrees: pitch down, yaw left), for the gun's lag
    /// behind the view's turn.
    pub view: [f32; 2],
    /// Where its legs stand in their walk or run, from 0 to 1 over one
    /// cycle of two steps (`cast::step_cycle`), or none while they play no
    /// walk or run.
    pub cycle: Option<f32>,
}

impl Carry {
    /// Follows `doing` to `ms` (sim ms). The first step, and one after a
    /// gap of a quarter of a second, takes every value as it is.
    pub(crate) fn step(&mut self, doing: Doing, ms: f64) {
        let dt = self
            .ms
            .map(|was| ((ms - was) / 1000.0) as f32)
            .filter(|dt| (0.0..0.25).contains(dt));
        self.ms = Some(ms);
        let ready = if doing.ready { 1.0 } else { 0.0 };
        let pace = if doing.grounded {
            doing.speed / RUN_SPEED
        } else {
            0.0
        };
        let running = !doing.shooting && doing.grounded;
        let run = if running {
            smoothstep(RUN_FROM.0, RUN_FROM.1, pace)
        } else {
            0.0
        };
        let (brace, sight) = if doing.to_eye {
            (0.0, doing.raised)
        } else {
            (doing.raised, 0.0)
        };
        let view = self.view.replace(doing.view);
        // Two pistols that are held up come down as they are raised to aim and for a shot.
        // Those of a droid come down when they are ready and it does not run.
        let stays = |run: f32| {
            if doing.holds_up {
                doing.shooting
            } else {
                doing.ready && run < 0.5
            }
        };
        let on_target = stays(self.run) || doing.raised > 0.05 || doing.fired;
        let Some(dt) = dt else {
            (self.ready, self.run, self.brace, self.sight) = (ready, run, brace, sight);
            self.level = f32::from(stays(run) || doing.raised > 0.05);
            self.pace = pace;
            self.lag = [0.0; 2];
            self.arrived_ms = None;
            return;
        };
        let ease = |value: &mut f32, target: f32, seconds: f32| {
            *value += (target - *value) * (1.0 - (-dt / seconds).exp());
        };
        let ready_s = if ready > self.ready { READY_S } else { RELAX_S };
        let [down_s, shot_s, up_s] = LEVELS_S;
        self.level = if on_target {
            self.level + dt / if doing.fired { shot_s } else { down_s }
        } else {
            self.level - dt / up_s
        }
        .clamp(0.0, 1.0);
        let was_sight = self.sight;
        ease(&mut self.ready, ready, ready_s);
        ease(&mut self.run, run, RUN_S);
        ease(&mut self.brace, brace, BRACE_S);
        ease(&mut self.sight, sight, SIGHT_S);
        ease(&mut self.pace, pace, PACE_S);
        if was_sight < SETTLE_FROM && self.sight >= SETTLE_FROM {
            self.arrived_ms = Some(ms);
        } else if !doing.to_eye || (sight < was_sight && self.sight < SETTLE_FROM) {
            self.arrived_ms = None;
        }
        // The gun lags behind the view's turn: its muzzle stays up as the
        // view turns down, and to the right as the view turns left.
        // Integrating the angular delta directly and clamping after smoothing
        // makes lag invariant to frame rate vs input tick rate.
        let decay = (-dt / LAG_EASE_S).exp();
        let gain = if dt > 1e-4 {
            (1.0 - decay) / dt
        } else {
            1.0 / LAG_EASE_S
        };
        let impulse = match view {
            Some([pitch, yaw]) => {
                let down = doing.view[0] - pitch;
                let left = (doing.view[1] - yaw + 180.0).rem_euclid(360.0) - 180.0;
                [down, -left].map(|delta| delta * LAG_S * gain)
            }
            None => [0.0; 2],
        };
        for (lag, delta) in self.lag.iter_mut().zip(impulse) {
            *lag = (*lag * decay + delta).clamp(-LAG_MOST_DEG, LAG_MOST_DEG);
        }
        // The gun bobs in time with the legs' walk or run: a whole turn of
        // the stride for each cycle of the legs' animation, which takes two
        // steps. Where the legs play no walk or run, the gun bobs for a
        // step for every `stride` metres: longer steps the faster it goes.
        match doing.cycle.filter(|_| doing.grounded) {
            Some(cycle) => self.stride = cycle * std::f32::consts::TAU,
            None if doing.grounded => {
                let stride = 0.70 + 0.11 * doing.speed;
                self.stride = (self.stride + std::f32::consts::PI * doing.speed * dt / stride)
                    .rem_euclid(std::f32::consts::TAU);
            }
            None => {}
        }
    }

    /// The hold of a stun baton or a plasma torch now, before the sway
    /// (`BATON`), mixed as a gun's poses are: by how ready it is and how far
    /// into a run.
    pub(crate) fn baton(&self) -> BatonPose {
        let [ready, ready_run, relaxed, relaxed_run] = BATON;
        let ready = ready.toward(ready_run, self.run);
        let relaxed = relaxed.toward(relaxed_run, self.run);
        relaxed.toward(ready, smoothstep(0.0, 1.0, self.ready))
    }

    /// The pose held now for a first-person gun, before the steps' motion and
    /// the sights: `poses` mixed by how ready the gun is, how far into a run
    /// and how far pulled in, offset by `fp_tune::Tune::gun`.
    pub(crate) fn pose(&self, poses: &Poses) -> GunPose {
        self.pose_outside(poses).moved(crate::fp_tune::get().gun)
    }

    /// How far those pistols are on the target (0 to 1). They follow the view as far, as
    /// other guns do as far as they are ready (`follows_view`).
    pub(crate) fn on_target(&self) -> f32 {
        smoothstep(0.0, 1.0, self.level)
    }

    /// The pose held now for a third-person body seen from outside (no
    /// first-person `fp_tune::Tune::gun` offset).
    pub(crate) fn pose_outside(&self, poses: &Poses) -> GunPose {
        let ready = poses.ready.toward(poses.ready_run, self.run);
        let relaxed = poses.relaxed.toward(poses.relaxed_run, self.run);
        relaxed
            .toward(ready, smoothstep(0.0, 1.0, self.ready))
            .toward(poses.braced, smoothstep(0.0, 1.0, self.brace))
    }

    /// A number of a stance at the low ready, ready and aiming, mixed as
    /// `pose_outside` mixes the stance's poses.
    pub(crate) fn mix_outside(&self, [relaxed, ready, braced]: [f32; 3]) -> f32 {
        let held = relaxed + (ready - relaxed) * smoothstep(0.0, 1.0, self.ready);
        held + (braced - held) * smoothstep(0.0, 1.0, self.brace)
    }

    /// How far the steps move the gun now (metres: ahead, right, down, as
    /// `GunPose` has them). The whole gun moves by it and does not turn.
    ///
    /// Walking, the gun moves 3 mm from side to side and 2 mm up and down.
    /// At a full run it moves 8 mm and 6 mm, and up to 1.8 times that in
    /// the run pose. Standing, it is still. With the gun raised to the
    /// eye, 15% of it is left. The first-person tuning's `sway` scales all
    /// of it (`fp_tune::Tune::sway`).
    pub(crate) fn sway(&self) -> [f32; 3] {
        let pace = self.pace.clamp(0.0, 1.15);
        let moving = smoothstep(0.02, 0.2, pace);
        let wide = 1.0 + 0.8 * self.run;
        let steady = 1.0 - (1.0 - SWAY_AT_SIGHTS) * self.sight;
        let scale = moving * wide * steady * crate::fp_tune::get().sway;
        let (step, twice) = (self.stride.sin(), (2.0 * self.stride).cos());
        [
            0.0,
            step * (0.0015 + 0.006 * pace) * scale,
            twice * (0.001 + 0.0045 * pace) * scale,
        ]
    }

    /// Where the legs stand in their walk or run (radians, a whole turn for
    /// two steps), in time with which the gun moves.
    pub(crate) fn steps(&self) -> f32 {
        self.stride
    }

    /// How far a gun follows the view instead of the carry frame (0 to 1):
    /// all the way for a ready gun, which aims where the view looks, and not
    /// at all for a gun at ease, which is carried across the chest. It mixes
    /// the frame's limits (`READY_PITCH`) and turns the barrel toward the
    /// view's own line (`held_following`).
    pub(crate) fn follows_view(&self) -> f32 {
        smoothstep(0.0, 1.0, self.ready)
    }

    /// How far the raise to the eye has gone (0 to 1), as the view follows
    /// it.
    pub(crate) fn sighted(&self) -> f32 {
        self.sight.clamp(0.0, 1.0)
    }

    /// How far the gun is turned from its hold now (degrees: its muzzle up,
    /// and its muzzle to the left). It turns about a point near its rear
    /// (`PISTOL_PIVOT_M`, `REAR_SIGHT_SHARE`).
    ///
    /// A gun raised to the eye lags behind the view as the view turns
    /// (`LAG_S`). It no longer moves with the steps there (`sway`), so the
    /// steps turn it a little instead (`SIGHTS_SWAY_DEG`). Metro Exodus moves
    /// its sights so: the rear sight stays put and the front of the gun
    /// moves a little. Both grow as the gun comes up, and a gun at the hip
    /// is not turned.
    pub(crate) fn turn(&self) -> [f32; 2] {
        let sight = self.sighted();
        let lagged = sight;
        let pace = self.pace.clamp(0.0, 1.15);
        let moving = smoothstep(0.02, 0.2, pace);
        let swayed = sight * moving * crate::fp_tune::get().sway;
        let (step, twice) = (self.stride.sin(), (2.0 * self.stride).cos());
        let [[across, across_run], [rise, rise_run]] = SIGHTS_SWAY_DEG;
        [
            self.lag[0] * lagged - twice * (rise + rise_run * pace) * swayed,
            self.lag[1] * lagged - step * (across + across_run * pace) * swayed,
        ]
    }

    /// The settle as the gun arrives at the eye at `ms` (sim ms), between -1
    /// and 1. It is a swing that starts as the raise passes `SETTLE_FROM` on
    /// its way up and dies away (`SETTLE_SWING_S`, `SETTLE_DIE_S`). It is 0
    /// at any other time or once the gun leaves sights. The gun shifts up by
    /// `SETTLE_M` times it and rolls past upright by `SETTLE_ROLL_DEG` times
    /// it (`cast::gun_aim`).
    pub(crate) fn settle(&self, ms: f64) -> f32 {
        let Some(from) = self.arrived_ms else {
            return 0.0;
        };
        let t = ((ms - from) / 1000.0) as f32;
        if !(0.0..8.0 * SETTLE_DIE_S).contains(&t) {
            return 0.0;
        }
        (std::f32::consts::TAU * t / SETTLE_SWING_S).sin()
            * (-t / SETTLE_DIE_S).exp()
            * self.sighted()
    }
}

/// How far a gun `up` of the way raised to the eye is rolled (degrees, its
/// top to the left). It rolls in fast as the raise starts, is rolled
/// `CANT_DEG` a quarter of the way up, and rolls upright as it reaches the
/// eye, as Metro Exodus rolls its guns. A gun lowered from the eye rolls
/// the same way back.
pub(crate) fn cant_deg(up: f32) -> f32 {
    CANT_DEG * (std::f32::consts::PI * up.clamp(0.0, 1.0).sqrt()).sin()
}

/// Hermite's ease from 0 at `from` to 1 at `to`.
pub(crate) fn smoothstep(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Where a gun held in `pose` stands (game space, metres, relative to the
/// eyes): its muzzle, and the point its barrel runs to. `length` is how far
/// its muzzle stands from its seat along the barrel (0 for a pistol, whose
/// anchor is its muzzle). `side` is 1 for a gun in the right hand and -1
/// for one in the left, which is held mirrored. `sway` is `Carry::sway`'s.
pub(crate) fn held(
    pose: GunPose,
    shape: (f32, f32),
    sway: [f32; 3],
    axes: [Vec3; 3],
) -> (Vec3, Vec3) {
    held_following(pose, shape, sway, (axes, axes), 0.0)
}

/// Where a gun held in `pose` stands, as `held` gives it, with its barrel
/// turned toward the view.
///
/// - Its anchor stands in the carry frame `carry` (`carry_axes`), which
///   follows a steep look only so far. So the gun stays before the chest.
/// - Its aim point stands `follow` (0 to 1) of the way from where the carry
///   frame has it to where the view itself has it (`view`: the view's
///   forward, right and up, with no limit on the pitch). A ready gun
///   follows the view all the way (`Carry::follows_view`), so it points
///   where the view looks however steeply.
///
/// With its aim point in the carry frame too, a gun at the hip would point
/// no further than 55° down and 65° up while the view looks straight down
/// or straight up.
pub(crate) fn held_following(
    pose: GunPose,
    (length, side): (f32, f32),
    sway: [f32; 3],
    (carry, view): ([Vec3; 3], [Vec3; 3]),
    follow: f32,
) -> (Vec3, Vec3) {
    let place = |[forward, right, up]: [Vec3; 3], [ahead, aside, down]: [f32; 3]| {
        forward * (ahead + sway[0]) + right * ((aside + sway[1]) * side) - up * (down + sway[2])
    };
    let anchor = place(carry, pose.anchor);
    let aim = place(carry, pose.aim).lerp(place(view, pose.aim), follow.clamp(0.0, 1.0));
    let barrel = (aim - anchor).normalize_or(carry[0]);
    (anchor + barrel * length, aim)
}

/// The way a gun held before the eyes takes as its up: the view's up `up`
/// (turned with the camera), rolled `roll_deg` about the barrel `barrel`. A
/// positive roll takes the gun's top to the left. The rig stands the gun's
/// top as near this way as the barrel allows (`asset_ja::rig::Aim::upright`).
///
/// The world's up does not serve here. A gun that points steeply up or down
/// has the world's up nearly along its barrel, and it would turn over round
/// the barrel as the view moves from side to side or passes level. The
/// view's up keeps its place against the gun however the view looks.
pub(crate) fn gun_up(barrel: Vec3, up: Vec3, roll_deg: f32) -> Vec3 {
    bevy::math::Quat::from_axis_angle(barrel, -roll_deg.to_radians()) * up
}

/// Where a gun carried in `pose` by a body seen from outside stands (game
/// space, metres, from the middle between its shoulders): its muzzle, and
/// the point its barrel runs to. `shape` is `held`'s length and side. The
/// frame is level and turned `yaw` degrees to the left, the way the body
/// looks. It does not follow the look up or down: a body carries its gun
/// before its chest wherever its head looks.
pub(crate) fn carried_outside(pose: GunPose, shape: (f32, f32), yaw: f32) -> (Vec3, Vec3) {
    carried_outside_looking(pose, shape, [0.0, yaw], CARRY_PITCH)
}

/// Where a gun carried by a body seen from outside stands, as
/// `carried_outside` gives it, in a frame turned to the look's `pitch` as
/// well as its `yaw` (degrees, as the view's angles), its pitch limited as
/// a gun at ease's is (`CARRY_PITCH`). Every gun seen from outside is held
/// so (`Outside`).
pub(crate) fn carried_outside_looking(
    pose: GunPose,
    shape: (f32, f32),
    [pitch, yaw]: [f32; 2],
    most: [f32; 2],
) -> (Vec3, Vec3) {
    let axes = carry_axes([pitch, yaw, 0.0], most);
    held(pose, shape, [0.0; 3], axes)
}

/// The probes of this module (`kjk sim probes --only "first person guns"`).
#[cfg(feature = "probes")]
pub fn probes() -> sim::probe::Checks {
    vec![
        (
            "a body seen from outside carries its gun before its chest",
            checks::carried_before_chest(),
        ),
        (
            "a steep look leaves a gun at ease behind",
            checks::carry_stops_short(),
        ),
        (
            "a ready gun points where a steep look does",
            checks::ready_follows_view(),
        ),
        (
            "a gun's up keeps its place in the view",
            checks::gun_up_steady(),
        ),
        ("every hold shows on the screen", checks::holds_in_view()),
        (
            "the gun's hold follows what its holder does",
            checks::carry_follows(),
        ),
        ("the gun sways with the pace", checks::sway_by_pace()),
        (
            "a baton is held upright at the lower right",
            checks::baton_upright(),
        ),
        (
            "the left palm is held lower under a repeating blaster",
            checks::repeater_palm_lower(),
        ),
        ("the gun lags behind the view's turn", checks::lags_turn()),
        (
            "the gun rolls on its way to the eye and settles there",
            checks::rolls_and_settles(),
        ),
        (
            "a pistol's grip eases between one hand and two",
            checks::grip_switches(),
        ),
        (
            "a large pistol is shrunk before the eyes",
            checks::large_pistol(),
        ),
        (
            "a bolt fired at the sights is drawn along them",
            crate::cast::bolt_along_sights(),
        ),
        (
            "the own eyes' commands say the player looks through them",
            crate::play_view::own_eyes_held(),
        ),
        (
            "a player's quiet gun goes to the low ready by itself",
            crate::cast::lowers_by_itself_checks(),
        ),
    ]
}

#[cfg(feature = "probes")]
mod checks {
    use super::*;

    /// The tangents of half the height and half the width of the view with
    /// a gun in hand, on a 16:10 screen.
    const VIEW: [f32; 2] = [0.654, 1.046];

    fn check(ok: bool, what: String) -> Result<String, String> {
        if ok { Ok(what) } else { Err(what) }
    }

    /// The carry frame `CARRY_PITCH` follows the view up to a steep look and
    /// then stops: looking level it is the view's own, and looking straight
    /// down it points at most `CARRY_PITCH` down. A stun baton before the
    /// eyes and a gun carried by a body seen from outside keep it. A gun at
    /// ease before the eyes follows the look down all the way
    /// (`AT_EASE_PITCH`).
    pub(crate) fn carry_stops_short() -> Result<String, String> {
        let level = carry_axes([10.0, 30.0, 0.0], CARRY_PITCH);
        let (forward, ..) = collision::trig::angle_vectors([10.0, 30.0, 0.0]);
        let down = carry_axes([89.0, 30.0, 0.0], CARRY_PITCH);
        let pitch = (-down[0].z).asin().to_degrees();
        check(
            level[0].distance(Vec3::from_array(forward)) < 1e-4
                && pitch <= CARRY_PITCH[0]
                && pitch > CARRY_PITCH[0] - 3.0,
            format!("looking 89° down, a gun is carried {pitch:.1}° down"),
        )
    }

    /// The parts of `v` along the view's forward, right and up (`axes`).
    fn in_view(v: Vec3, [forward, right, up]: [Vec3; 3]) -> Vec3 {
        Vec3::new(v.dot(forward), v.dot(right), v.dot(up))
    }

    /// The view's forward, right and up for the view angles `view`.
    fn view_of(view: [f32; 3]) -> [Vec3; 3] {
        let (forward, right, up) = collision::trig::angle_vectors(view);
        [forward, right, up].map(Vec3::from_array)
    }

    /// A ready gun held as `held_following` holds it, for every kind of
    /// gun, on every look from 89° up to 89° down.
    ///
    /// - Its barrel runs to its pose's aim point in the view itself, so it
    ///   lines up with the crosshair as it does looking level.
    /// - Looking down it keeps its place on the screen: its muzzle and its
    ///   barrel stand in the view as they do looking level.
    /// - Looking up, its frame stops at 65° (`READY_PITCH`), and its barrel
    ///   still runs to the aim point.
    /// - A pistol at ease looking down keeps its place on the screen too
    ///   (`AT_EASE_PITCH`). Looking 89° down, it points more than 60° down,
    ///   and its muzzle stands in the view where it does looking level.
    pub(crate) fn ready_follows_view() -> Result<String, String> {
        let kinds = [
            ("rifle", RIFLE, 0.75),
            ("heavy repeater", HEAVY, 0.8),
            ("pistol", PISTOL, 0.0),
            ("pair", PAIR, 0.0),
            ("pistol in both hands", BOTH_HANDS_POSES, 0.0),
        ];
        let level_view = view_of([0.0, 30.0, 0.0]);
        let ready_hold = |pose: GunPose, length: f32, view: [f32; 3]| {
            let axes = view_of(view);
            let (muzzle, aim) = held_following(
                pose,
                (length, 1.0),
                [0.0; 3],
                (carry_axes(view, READY_PITCH), axes),
                1.0,
            );
            (muzzle, aim, axes)
        };
        let (mut off_aim, mut moved, mut turned) = (0.0_f32, 0.0_f32, 0.0_f32);
        for (_, poses, length) in kinds {
            let pose = poses.ready;
            let (level_muzzle, level_aim, _) = ready_hold(pose, length, [0.0, 30.0, 0.0]);
            let level_barrel = in_view((level_aim - level_muzzle).normalize(), level_view);
            let level_muzzle = in_view(level_muzzle, level_view);
            for step in -89..=89 {
                let view = [step as f32, 30.0, 0.0];
                let (muzzle, aim, axes) = ready_hold(pose, length, view);
                let [ahead, aside, down] = pose.aim;
                let at = in_view(aim, axes);
                off_aim = off_aim.max(at.distance(Vec3::new(ahead, aside, -down)));
                if step >= 0 {
                    moved = moved.max(in_view(muzzle, axes).distance(level_muzzle));
                    let barrel = in_view((aim - muzzle).normalize(), axes);
                    turned = turned.max(barrel.angle_between(level_barrel).to_degrees());
                }
            }
        }
        // A pistol at ease looking 89° down, and how far its muzzle stands
        // from where it stands in the view looking level.
        let at_ease_hold = |view: [f32; 3]| {
            held_following(
                PISTOL.relaxed,
                (0.0, 1.0),
                [0.0; 3],
                (carry_axes(view, AT_EASE_PITCH), view_of(view)),
                0.0,
            )
        };
        let at_ease = {
            let view = [89.0, 30.0, 0.0];
            let (muzzle, aim) = at_ease_hold(view);
            let level = in_view(at_ease_hold([0.0, 30.0, 0.0]).0, level_view);
            let moved = in_view(muzzle, view_of(view)).distance(level);
            ((-(aim - muzzle).normalize().z).asin().to_degrees(), moved)
        };
        check(
            off_aim < 1e-4 && moved < 1e-4 && turned < 0.05 && at_ease.1 < 1e-4 && at_ease.0 > 60.0,
            format!(
                "a ready gun's aim point stands {off_aim:.5} m off its place in the view; looking \
                 down its muzzle moves {moved:.5} m in the view and its barrel turns {turned:.3}°; \
                 a pistol at ease looking 89° down points {:.1}° down, its muzzle {:.5} m from \
                 its place in the view looking level",
                at_ease.0, at_ease.1
            ),
        )
    }

    /// A gun's up (`gun_up`), stood across its barrel as the rig stands it,
    /// for a ready gun and for one rolled 40° to the left, on every look
    /// from 89° up to 89° down in steps of a degree. It keeps its place in
    /// the view: from one step to the next it turns less than half a degree
    /// there.
    pub(crate) fn gun_up_steady() -> Result<String, String> {
        let ways = [
            ("ready", [1.0, 0.0, 0.0], 0.0),
            ("rolled", [1.0, 0.0, 0.0], 40.0),
        ];
        let stood = |barrel: Vec3, up: Vec3| (up - barrel * up.dot(barrel)).normalize_or_zero();
        let mut lines = Vec::new();
        let mut ok = true;
        for (name, [ahead, aside, down], roll) in ways {
            let (mut most, mut old_most) = (0.0_f32, 0.0_f32);
            let (mut was, mut old_was): (Option<Vec3>, Option<Vec3>) = (None, None);
            for step in -89..=89 {
                let axes @ [forward, right, up] = view_of([step as f32, 30.0, 0.0]);
                let barrel = (forward * ahead + right * aside - up * down).normalize();
                let now = in_view(stood(barrel, gun_up(barrel, up, roll)), axes);
                let old = in_view(stood(barrel, gun_up(barrel, Vec3::Z, roll)), axes);
                if let (Some(was), Some(old_was)) = (was, old_was) {
                    most = most.max(now.angle_between(was).to_degrees());
                    old_most = old_most.max(old.angle_between(old_was).to_degrees());
                }
                (was, old_was) = (Some(now), Some(old));
            }
            ok &= most < 0.5;
            lines.push(format!(
                "{name}: turns {most:.2}° a step at most (the world's up: {old_most:.1}°)"
            ));
        }
        check(ok, lines.join("; "))
    }

    /// Where a muzzle shows on the screen, as shares of the way across and
    /// down it, for a gun `length` long held in `pose`.
    fn on_screen(pose: GunPose, length: f32) -> [f32; 2] {
        let axes = [Vec3::X, -Vec3::Y, Vec3::Z];
        let (muzzle, _) = held(pose, (length, 1.0), [0.0; 3], axes);
        [
            0.5 + 0.5 * muzzle.dot(axes[1]) / muzzle.x / VIEW[1],
            0.5 - 0.5 * muzzle.z / muzzle.x / VIEW[0],
        ]
    }

    /// Every hold of every kind of gun shows its muzzle on the screen,
    /// between 20% and 62% of the way across and at most 85% of the way
    /// down. A gun held across the chest at ease points to the left. The
    /// ready rifle's muzzle stands where Battlefield 4 holds it. A hold at
    /// ease is lower than the ready one, and a pulled-in heavy repeater is
    /// nearer the middle than a ready one. A single pistol at ease is held
    /// at the low ready, in one hand or in both, and each pistol of a pair
    /// stays right of the middle.
    pub(crate) fn holds_in_view() -> Result<String, String> {
        let kinds = [
            (RIFLE, 0.75),
            (HEAVY, 0.8),
            (PISTOL, 0.0),
            (PAIR, 0.0),
            (BOTH_HANDS_POSES, 0.0),
        ];
        let mut shown = Vec::new();
        for (poses, length) in kinds {
            for pose in [
                poses.ready,
                poses.ready_run,
                poses.relaxed,
                poses.relaxed_run,
                poses.braced,
            ] {
                let [across, down] = on_screen(pose, length);
                if !(0.20..=0.62).contains(&across) || !(0.50..=0.85).contains(&down) {
                    return Err(format!(
                        "a muzzle shows {:.0}% across and {:.0}% down",
                        across * 100.0,
                        down * 100.0
                    ));
                }
                shown.push(down);
            }
        }
        // A droid's high ready. The muzzle is in the upper half of the screen and right of the
        // middle, and the barrel points at least 30° up. At a run no muzzle is before the
        // crosshair.
        for ([eased, run], length) in [(HIGH_RIFLE, 0.75), (HIGH_HEAVY, 0.8), (HIGH_PISTOL, 0.0)] {
            let [across, down] = on_screen(eased, length);
            let up = (eased.anchor[2] - eased.aim[2])
                .atan2(eased.aim[0] - eased.anchor[0])
                .to_degrees();
            let aside = on_screen(run, length)[0];
            if !(0.60..=0.85).contains(&across)
                || !(0.25..=0.45).contains(&down)
                || up < 30.0
                || (0.42..=0.60).contains(&aside)
            {
                return Err(format!(
                    "a droid's muzzle shows {:.0}% across and {:.0}% down, {up:.0}° up, and \
                     {:.0}% across at a run",
                    across * 100.0,
                    down * 100.0,
                    aside * 100.0
                ));
            }
        }
        let [across, down] = on_screen(RIFLE.ready, 0.75);
        let eased = on_screen(RIFLE.relaxed, 0.75)[1];
        let pistol = on_screen(PISTOL.relaxed, 0.0)[1];
        // A single pistol at ease is held at the low ready: well below the
        // ready pistol, pointing 12° to 20° to the left. Each of a pair stays
        // beside the other.
        let relaxed = PISTOL.relaxed;
        let left = (relaxed.anchor[1] - relaxed.aim[1])
            .atan2(relaxed.aim[0] - relaxed.anchor[0])
            .to_degrees();
        let low_ready = pistol > on_screen(PISTOL.ready, 0.0)[1] + 0.1
            && (12.0..20.0).contains(&left)
            && BOTH_HANDS_POSES.relaxed == PISTOL.relaxed
            && on_screen(PAIR.relaxed, 0.0)[0] > 0.55;
        // A pistol in both hands is held nearer the middle than one in the
        // right hand alone, by more than 2% of the screen's width. Both are
        // held near at the hip. The muzzle of one in the right hand stands at
        // most 0.58 m ahead and at least 55% of the way down the screen. That
        // pistol turns 3° to 5° to the left and tips 5° to 10° up, and its
        // barrel runs to a point on the view's line, ready and pulled in, so
        // it lines up with the crosshair. The muzzle of one in both hands
        // stands at most 0.60 m ahead and more than 0.05 m further ahead than
        // the low ready's.
        let [one, both] = [PISTOL, BOTH_HANDS_POSES].map(|poses| on_screen(poses.ready, 0.0)[0]);
        let tipped = |pose: GunPose| {
            (pose.anchor[2] - pose.aim[2])
                .atan2(pose.aim[0] - pose.anchor[0])
                .to_degrees()
        };
        let turned = |pose: GunPose| {
            (pose.anchor[1] - pose.aim[1])
                .atan2(pose.aim[0] - pose.anchor[0])
                .to_degrees()
        };
        let further = PISTOL.ready.anchor[0] <= 0.58
            && on_screen(PISTOL.ready, 0.0)[1] >= 0.55
            && (3.0..5.0).contains(&turned(PISTOL.ready))
            && (5.0..10.0).contains(&tipped(PISTOL.ready))
            && [PISTOL.ready, PISTOL.braced]
                .iter()
                .all(|pose| pose.aim[1] == 0.0 && pose.aim[2] == 0.0)
            && BOTH_HANDS_POSES.ready.anchor[0] <= 0.60
            && BOTH_HANDS_POSES.ready.anchor[0] > LOW_READY.anchor[0] + 0.05;
        check(
            (0.52..0.58).contains(&across)
                && (0.56..0.65).contains(&down)
                && eased > down + 0.05
                && on_screen(HEAVY.braced, 0.8)[0] < on_screen(HEAVY.ready, 0.8)[0]
                && both < one - 0.02
                && further
                && low_ready,
            format!(
                "the ready rifle's muzzle is {:.0}% across and {:.0}% down the screen; at ease \
                 {:.0}% down; a pistol at ease {:.0}% down, at the low ready {low_ready}; a ready \
                 pistol {:.0}% across in one hand and {:.0}% in both, held near {further}",
                across * 100.0,
                down * 100.0,
                eased * 100.0,
                pistol * 100.0,
                one * 100.0,
                both * 100.0
            ),
        )
    }

    /// Seen from outside, a rifle or a heavy repeater at ease or at a run
    /// keeps its grip at least 0.22 m ahead of the shoulders and its seat
    /// at least 0.10 m ahead of them, before the right shoulder, so that
    /// no part of it stands in the body. Its muzzle is lower than its seat
    /// and to the left. A pistol's muzzle stands at least 0.40 m ahead, to the
    /// right. A body turned a quarter left carries the gun the same way,
    /// turned with it.
    pub(crate) fn carried_before_chest() -> Result<String, String> {
        // How far along the barrel from the seat the right hand grips.
        const GRIP: f32 = 0.22;
        let ahead = |at: Vec3| at.x;
        let right = |at: Vec3| -at.y;
        let mut least = f32::MAX;
        for (poses, length) in [(OUTSIDE_RIFLE, 0.75), (OUTSIDE_HEAVY, 0.8)] {
            for pose in [poses.relaxed, poses.relaxed_run, poses.ready_run] {
                let (muzzle, aim) = carried_outside(pose, (length, 1.0), 0.0);
                let barrel = (aim - muzzle).normalize_or_zero();
                let seat = muzzle - barrel * length;
                let grip = seat + barrel * GRIP;
                least = least.min(ahead(grip));
                let ok = ahead(grip) >= 0.22
                    && ahead(seat) >= 0.10
                    && right(seat) > 0.1
                    && muzzle.z < seat.z
                    && right(muzzle) < 0.0;
                if !ok {
                    return Err(format!(
                        "a gun's seat {seat:.2}, grip {grip:.2} and muzzle {muzzle:.2}"
                    ));
                }
            }
        }
        for pose in [OUTSIDE_PAIR.relaxed, OUTSIDE_PAIR.relaxed_run] {
            let (muzzle, _) = carried_outside(pose, (0.0, 1.0), 0.0);
            if ahead(muzzle) < 0.40 || right(muzzle) < 0.1 || muzzle.z > -0.2 {
                return Err(format!("a pistol's muzzle {muzzle:.2}"));
            }
        }
        // A single pistol in one hand is held up beside the head.
        for pose in [OUTSIDE_PISTOL.relaxed, OUTSIDE_PISTOL.relaxed_run] {
            let (muzzle, aim) = carried_outside(pose, (0.0, 1.0), 0.0);
            let barrel = (aim - muzzle).normalize_or_zero();
            if muzzle.z < 0.15 || right(muzzle) < 0.15 || barrel.z < 0.8 {
                return Err(format!("a pistol held up has its muzzle at {muzzle:.2}"));
            }
        }
        // Turned a quarter left, ahead is the game's +Y.
        let (level, _) = carried_outside(OUTSIDE_RIFLE.relaxed, (0.75, 1.0), 0.0);
        let (turned, _) = carried_outside(OUTSIDE_RIFLE.relaxed, (0.75, 1.0), 90.0);
        let same = (turned.y - level.x).abs() < 1e-4
            && (turned.x + level.y).abs() < 1e-4
            && (turned.z - level.z).abs() < 1e-4;
        check(
            same,
            format!(
                "the grip is at least {least:.2} m ahead of the shoulders; a rifle's muzzle at \
                 ease stands {level:.2}, and {turned:.2} on a body turned a quarter left"
            ),
        )
    }

    /// The gun goes ready at once in a fight and eases after it. It takes
    /// the run pose at a full run, not at a jog and not while shooting. It
    /// reaches the eye a little after the sim's raise, never in one step.
    pub(crate) fn carry_follows() -> Result<String, String> {
        let doing = Doing {
            ready: false,
            shooting: false,
            fired: false,
            holds_up: false,
            raised: 0.0,
            to_eye: true,
            speed: 0.0,
            grounded: true,
            view: [0.0; 2],
            cycle: None,
        };
        let mut carry = Carry::default();
        let run = |carry: &mut Carry, doing: Doing, from: f64, ms: u32| {
            for step in 0..=ms / 8 {
                carry.step(doing, from + f64::from(step * 8));
            }
        };
        run(&mut carry, doing, 0.0, 1000);
        let relaxed = carry.ready;
        let fight = Doing {
            ready: true,
            ..doing
        };
        run(&mut carry, fight, 1000.0, 600);
        let ready = carry.ready;
        let jog = Doing {
            speed: 3.2,
            ..fight
        };
        run(&mut carry, jog, 1600.0, 1000);
        let jogging = carry.run;
        let sprint = Doing {
            speed: 5.4,
            ..fight
        };
        run(&mut carry, sprint, 2600.0, 1000);
        let running = carry.run;
        let shooting = Doing {
            shooting: true,
            ..sprint
        };
        run(&mut carry, shooting, 3600.0, 800);
        let shot = carry.run;
        // The raise: one sim step of it, then the whole of it.
        let aiming = Doing {
            raised: 1.0,
            speed: 0.0,
            ..fight
        };
        carry.step(aiming, 4408.0);
        let first = carry.sight;
        run(&mut carry, aiming, 4408.0, 300);
        let up = carry.sight;
        check(
            relaxed < 0.01
                && ready > 0.95
                && jogging < 0.01
                && running > 0.95
                && shot < 0.05
                && first < 0.25
                && up > 0.99,
            format!(
                "ready {relaxed:.2} then {ready:.2}; run pose at a jog {jogging:.2}, at a run \
                 {running:.2}, shooting {shot:.2}; raised {first:.2} after one step, {up:.2} \
                 after 0.3 s"
            ),
        )
    }

    /// The sway grows with the pace, a standing gun is still, and little
    /// of the sway is left at the sights.
    pub(crate) fn sway_by_pace() -> Result<String, String> {
        let widest = |speed: f32, raised: f32| {
            let doing = Doing {
                ready: true,
                shooting: raised > 0.0,
                fired: false,
                holds_up: false,
                raised,
                to_eye: true,
                speed,
                grounded: true,
                view: [0.0; 2],
                cycle: None,
            };
            let mut carry = Carry::default();
            let mut widest: f32 = 0.0;
            for step in 0..500 {
                carry.step(doing, f64::from(step * 8));
                if step > 250 {
                    widest = widest.max(carry.sway()[1].abs());
                }
            }
            widest * 1000.0
        };
        let (still, walk, jog, run, aimed) = (
            widest(0.0, 0.0),
            widest(1.6, 0.0),
            widest(3.2, 0.0),
            widest(5.4, 0.0),
            widest(1.6, 1.0),
        );
        check(
            still == 0.0 && walk > 1.5 && jog > walk * 1.2 && run > jog * 1.5 && aimed < walk * 0.3,
            format!(
                "the gun sways {still:.1} mm standing, {walk:.1} mm walking, {jog:.1} mm jogging, \
                 {run:.1} mm running and {aimed:.1} mm walking with the gun at the eye"
            ),
        )
    }

    /// A stun baton or a plasma torch held ready, looking level: the fist
    /// stands 73% of the way across the screen and 90% of the way down it.
    /// The baton leans 20° forward and 15° to the left. The hand points
    /// ahead, square to the baton (`baton_held`).
    pub(crate) fn baton_upright() -> Result<String, String> {
        let axes = carry_axes([0.0, 30.0, 0.0], CARRY_PITCH);
        let [forward, right, up] = axes;
        let (fist, way, stick) = baton_held(BATON[0], axes);
        let across = 0.5 + 0.5 * fist.dot(right) / fist.dot(forward) / VIEW[1];
        let down = 0.5 - 0.5 * fist.dot(up) / fist.dot(forward) / VIEW[0];
        let ahead = stick.dot(forward).atan2(stick.dot(up)).to_degrees();
        let left = (-stick.dot(right)).atan2(stick.dot(up)).to_degrees();
        let square = way.dot(stick).abs();
        check(
            (across - 0.73).abs() < 0.01
                && (down - 0.90).abs() < 0.01
                && (ahead - 20.0).abs() < 0.1
                && (left - 15.0).abs() < 0.1
                && square < 1e-4
                && way.dot(forward) > 0.9,
            format!(
                "the fist {:.0}% across and {:.0}% down; the baton leans {ahead:.1}° forward and \
                 {left:.1}° left; the hand points {:.2} ahead, {square:.5} along the baton",
                across * 100.0,
                down * 100.0,
                way.dot(forward)
            ),
        )
    }

    /// The other hand's palm is held 3.5 cm under a repeating blaster's
    /// underside, and against every other gun's (`weapons::support_drop`).
    pub(crate) fn repeater_palm_lower() -> Result<String, String> {
        use sim::combat::sheet::Blaster;
        let drops = [
            Some(Blaster::Repeater),
            Some(Blaster::Rifle),
            Some(Blaster::Bowcaster),
            None,
        ]
        .map(crate::weapons::support_drop);
        check(
            drops == [0.035, 0.0, 0.0, 0.0],
            format!("the palm drops {drops:?} m for a repeater, a rifle, a bowcaster and none"),
        )
    }

    /// A view turning left at 100 degrees a second, stepped at 125 steps a
    /// second for half a second, leaves a gun at the sights 0.6 degrees to
    /// the right, and a gun at the hip where it was. A view turning down at
    /// 100 degrees a second leaves the muzzle at the sights as far up. A
    /// flick of 1000 degrees a second leaves it `LAG_MOST_DEG` behind at
    /// most. Within 0.3 s of the turn's end the lag is gone.
    pub(crate) fn lags_turn() -> Result<String, String> {
        let behind = |raised: f32, rate: [f32; 2]| {
            let mut carry = Carry::default();
            let doing = |view: [f32; 2]| Doing {
                ready: true,
                shooting: false,
                fired: false,
                holds_up: false,
                raised,
                to_eye: true,
                speed: 0.0,
                grounded: true,
                view,
                cycle: None,
            };
            let mut view = [0.0_f32; 2];
            for step in 0..=62 {
                carry.step(doing(view), f64::from(step * 8));
                view = [view[0] + rate[0] * 0.008, view[1] + rate[1] * 0.008];
            }
            let turning = carry.turn();
            for step in 63..=100 {
                carry.step(doing(view), f64::from(step * 8));
            }
            (turning, carry.turn())
        };
        let (hip, _) = behind(0.0, [0.0, 100.0]);
        let (sights, after) = behind(1.0, [0.0, 100.0]);
        let (down, _) = behind(1.0, [100.0, 0.0]);
        let (flick, _) = behind(1.0, [0.0, 1000.0]);
        check(
            hip == [0.0; 2]
                && (sights[1] + 0.6).abs() < 0.03
                && (down[0] - 0.6).abs() < 0.03
                && (flick[1] + LAG_MOST_DEG).abs() < 0.03
                && after[1].abs() < 0.01,
            format!(
                "turning left the muzzle lags {:.2}° at the hip and {:.2}° at the sights; \
                 turning down it stays {:.2}° up; a flick leaves it {:.2}°; 0.3 s after the \
                 turn {:.3}°",
                hip[1], sights[1], down[0], flick[1], after[1]
            ),
        )
    }

    /// The cant is none at the hip and at the eye, and `CANT_DEG` a quarter
    /// of the way up. Raised as the sim raises it, over 200 ms, the gun's
    /// settle starts as it arrives, first lifts the rear, stays within -1
    /// to 1, and is gone 0.6 s after. A gun that is only lowered never
    /// settles.
    pub(crate) fn rolls_and_settles() -> Result<String, String> {
        let ends = [cant_deg(0.0), cant_deg(0.25), cant_deg(1.0)];
        let doing = |raised: f32| Doing {
            ready: true,
            shooting: false,
            fired: false,
            holds_up: false,
            raised,
            to_eye: true,
            speed: 0.0,
            grounded: true,
            view: [0.0; 2],
            cycle: None,
        };
        let mut carry = Carry::default();
        carry.step(doing(0.0), 0.0);
        let (mut first, mut most, mut started) = (None, 0.0_f32, None);
        for step in 1..=125 {
            let ms = f64::from(step * 8);
            let raised = crate::aim_pose::eased((ms / 200.0) as f32);
            carry.step(doing(raised), ms);
            let settle = carry.settle(ms);
            if settle != 0.0 {
                started.get_or_insert(ms);
                first.get_or_insert(settle);
                most = most.max(settle.abs());
            }
        }
        let gone = carry.settle(1600.0);
        let mut lowered = Carry::default();
        lowered.step(doing(1.0), 0.0);
        let never = (1..=60).all(|step| {
            let ms = f64::from(step * 8);
            lowered.step(doing(0.0), ms);
            lowered.settle(ms) == 0.0
        });
        check(
            ends[0] == 0.0
                && (ends[1] - CANT_DEG).abs() < 1e-3
                && ends[2].abs() < 1e-3
                && started.is_some_and(|ms| (150.0..400.0).contains(&ms))
                && first.is_some_and(|settle| settle > 0.0)
                && most <= 1.0
                && gone == 0.0
                && never,
            format!(
                "cant {ends:?}°; the settle starts at {started:?} ms, first {first:?}, at most \
                 {most:.2}, 0.6 s later {gone}; lowered alone it never settles {never}"
            ),
        )
    }

    /// A pistol's grip never stepped starts where the options have it. A
    /// switch from one hand to two is halfway after half of
    /// `GRIP_SWITCH_S` and done after all of it. Halfway, the pistol dips
    /// `GRIP_DIP_M` and rolls `GRIP_ROLL_DEG` at the hip, and both are gone
    /// once the switch is done. The mixed poses and elbow are one hand's at
    /// the start and both hands' at the end.
    pub(crate) fn grip_switches() -> Result<String, String> {
        let fresh = Grip::default().both(true);
        let mut grip = Grip::default();
        grip.step(false, 0.1);
        grip.step(true, GRIP_SWITCH_S / 2.0);
        let half = grip.both(true);
        let (dip, roll) = (grip.dip_m(0.0), grip.roll_deg(0.0));
        grip.step(true, GRIP_SWITCH_S / 2.0);
        let done = grip.both(true);
        let (dip_done, roll_done) = (grip.dip_m(0.0), grip.roll_deg(0.0));
        let near = |a: f32, b: f32| (a - b).abs() < 1e-4;
        let same = |a: GunPose, b: GunPose| {
            (0..3).all(|i| near(a.anchor[i], b.anchor[i]) && near(a.aim[i], b.aim[i]))
        };
        let ends = same(pistol_poses(0.0).ready, PISTOL.ready)
            && same(pistol_poses(1.0).ready, BOTH_HANDS_POSES.ready)
            && near(pistol_elbow_deg(0.0), PISTOL_ELBOW_DEG)
            && near(pistol_elbow_deg(1.0), BOTH_HANDS_ELBOW_DEG);
        check(
            fresh == 1.0
                && near(half, 0.5)
                && near(dip, GRIP_DIP_M)
                && near(roll, GRIP_ROLL_DEG)
                && done == 1.0
                && dip_done.abs() < 1e-4
                && roll_done.abs() < 1e-3
                && ends,
            format!(
                "unstepped {fresh}; halfway {half}, dipped {dip:.4} m and rolled {roll:.1}°; done \
                 {done}, dipped {dip_done:.5} m and rolled {roll_done:.4}°; mixed poses and elbow \
                 at the ends {ends}"
            ),
        )
    }

    /// A single pistol longer than 1.2 times KOTOR's blaster pistol is
    /// drawn before the eyes at 1.2 times the blaster pistol's length at the
    /// hip, and at 1.6 times its length at the sights. A pistol of a pair
    /// is drawn at the blaster pistol's length. The shrunk shape is that
    /// long. A shorter pistol keeps its size.
    pub(crate) fn large_pistol() -> Result<String, String> {
        use crate::weapons::{
            GunShape, KOTOR_PISTOL_LENGTH, SIGHTS_PISTOL_CAP, SINGLE_PISTOL_CAP, eye_scale,
        };
        let large = GunShape::probe_pistol(0.6);
        let small = GunShape::probe_pistol(0.15);
        let [single, pair] = [false, true].map(|pair| eye_scale(&large, pair, 0.0));
        let sighted = eye_scale(&large, false, 1.0);
        let shrunk = large.scaled(single);
        let paired = large.scaled(pair);
        let raised = large.scaled(sighted);
        let near = |a: f32, b: f32| (a - b).abs() < 1e-4;
        check(
            near(shrunk.length(), KOTOR_PISTOL_LENGTH * SINGLE_PISTOL_CAP)
                && near(raised.length(), KOTOR_PISTOL_LENGTH * SIGHTS_PISTOL_CAP)
                && near(paired.length(), KOTOR_PISTOL_LENGTH)
                && eye_scale(&large, true, 1.0) == pair
                && near(shrunk.muzzle.y, large.muzzle.y * single)
                && near(shrunk.top, large.top * single)
                && eye_scale(&small, false, 0.0) == 1.0
                && eye_scale(&small, false, 1.0) == 1.0
                && eye_scale(&small, true, 0.0) == 1.0,
            format!(
                "a pistol {:.2} m long is drawn {single:.2} times as large alone at the hip, {:.3} m \
                 long, {sighted:.2} times at the sights, {:.3} m long, and {pair:.2} times in a \
                 pair, {:.3} m long; one {:.2} m long {:.2} times",
                large.length(),
                shrunk.length(),
                raised.length(),
                paired.length(),
                small.length(),
                eye_scale(&small, false, 0.0)
            ),
        )
    }
}
