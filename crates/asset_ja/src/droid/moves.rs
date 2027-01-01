//! How a droid built like a man, such as HK-47, moves and shoots in the
//! action modes. All of its poses are its own KOTOR clips
//! (`droid::Build`). KOTOR's characters always walk the way they face, stop
//! to shoot, and shoot straight ahead, so what is here fits those clips to a
//! body that does all of it at once:
//!
//! - **Legs.** They walk and run with its own walk and run, a cycle for each
//!   stride, and its footsteps are the clips' own. They face the way it goes.
//!   Going back it walks and runs the same clips backward.
//! - **Trunk.** It turns at the waist to where it looks, over legs that go
//!   another way.
//! - **Low ready.** It holds its gun up, as its ready stance and its walk and
//!   run with a rifle do.
//! - **Ready, aimed and shooting.** It holds the gun as the clip of its shot
//!   does, from the hip or aimed. The waist, the chest and the arms turn
//!   until the barrel points at the target. Each shot is one kick of the same
//!   clip.
//! - **Crouching.** It kneels as it does to lay a mine.
//! - **Dodging and jumping.** KOTOR has no clip of a roll or a somersault. It
//!   rolls and turns over as every other character does (`act::roll`), and
//!   what is here waits for the end of that (`Moment::rolls`). In a jump
//!   straight up and in a sneaking walk its hips and its legs are drawn as
//!   everybody else's too (`game::cast::droid::AsAll`). The trunk and the arms
//!   from here go on over them.
//! - **Throws, kicks, falls and get-ups.** They are its own clips, in the time
//!   that the sim takes for each. It throws with its whole body as it stands,
//!   and with its trunk and its arms over legs that walk or run.
//! - **Hits.** A hit jolts its trunk and its head back as its clip for a hit
//!   does, but only a part of the way. KOTOR plays that clip once a round, and
//!   it throws the gun up. Here a droid can be hit several times a second.

use std::sync::Arc;

use glam::{Quat, Vec3};

use super::build::{
    Build, Cycle, HEAVY, Hold, LEFT, Local, PISTOL, PISTOLS, RIFLE, RIGHT, Shot, World, mix,
    parted, short,
};
use super::leap::{Air, Leap};
use crate::act::curve::Spring;
use crate::rig::{SupportWay, support_way};

/// A gap between two moments (seconds) past which everything starts afresh.
const GAP_S: f32 = 0.5;
/// The speeds (metres a second) at which it starts to walk and stops, and at
/// which it starts to run and falls back into a walk.
const WALKS: (f32, f32) = (0.45, 0.25);
const RUNS: (f32, f32) = (3.3, 2.8);
/// How far off the way it looks it may go (degrees) before it goes backward
/// rather than ahead, and before it turns round again.
const BACKWARD: (f32, f32) = (118.0, 100.0);
/// How long its legs take to turn to another way (seconds), and how fast they
/// turn at most (degrees a second).
const TURNS_S: f32 = 0.07;
const TURNS_MOST: f32 = 900.0;
/// How long it takes to set off, to stop, to go from a walk into a run, and
/// to take its gun up or put it away (seconds).
const GOES_S: (f32, f32) = (0.20, 0.26);
const RUNS_S: f32 = 0.26;
const ARMS_S: f32 = 0.26;
/// How fast its legs still go as it stops (metres a second).
const COASTS: f32 = 0.85;
/// How much of the lean into a run is gone with legs that go to a side.
const ASIDE: f32 = 0.7;
/// How far the waist turns from the hips at most (degrees).
const WAIST_MOST: f32 = 88.0;
/// How long the gun takes to come down onto its target, to do so for a shot,
/// and to go up again (seconds). Its motors run at one speed.
const LEVELS_S: (f32, f32, f32) = (0.20, 0.09, 0.30);
/// How long the gun takes to come up to aim and to go back to the hip
/// (seconds).
const AIMS_S: f32 = 0.16;
/// The share of a look up or down that the chest bends with, and how far it
/// bends at most: back and down (degrees). The arms do the rest.
const BENDS: (f32, f32, f32) = (0.36, 24.0, 22.0);
/// How far off the look a gun points at most, to point at its target from where it
/// is (degrees). The camera looks over the shoulder, from higher up than the guns.
/// Looking down at the floor by its feet, what is under the crosshair is no further
/// ahead than the muzzle or even behind it. A gun nearer to its target than the
/// first of these distances (metres, along the look) points along the look, and one
/// further than the second at the target.
const OFF_MOST: f32 = 20.0;
const NEAR_M: (f32, f32) = (0.20, 0.90);
const STEEPEST: f32 = 85.0;
/// How steep a look is (its height for each metre) from when on the waist turns to
/// the look alone, and no more to what is under the crosshair.
const STEEP: (f32, f32) = (0.55, 0.85);
/// Where its eyes are from the joint of its head: ahead and up (metres).
const EYES: (f32, f32) = (0.12, 0.08);
/// How far under its eyes a single pistol is held as it is raised to aim (metres),
/// and how much of the way in front of the eyes it comes from the shoulder.
const SIGHTS: (f32, f32) = (0.07, 0.35);
/// How much of the sway of its walk and its run the trunk keeps while it holds a
/// pistol up in each hand, and how far it stays turned to its right then, as in its
/// stance (degrees). In the clips the arms swing and the chest turns against them,
/// by up to 18 degrees to each side. With both guns up beside the head that turned
/// the guns from side to side with every step.
const STEADY: (f32, f32) = (0.12, 8.0);
/// How much of its clips' kick a shot has.
const KICKS: f32 = 0.6;
/// How far the head turns from the chest to look where the body looks, and
/// how far it looks up and down (degrees).
const HEAD_MOST: (f32, f32) = (75.0, 55.0);
/// How much of that look the head has.
const LOOKS: f32 = 0.85;
/// How long it takes to kneel and to get up (seconds).
const KNEELS_S: f32 = 0.30;
/// How long its stride takes to come to the foot that it lands on, in a jump from
/// a run (seconds).
const LANDS_ON_S: f32 = 0.14;
/// How long it takes to go over into a kick and back (seconds), and by how
/// far through the sim's kick it is: where its own clip is (seconds). The
/// foot is out in the middle of the sim's.
const KICKS_S: (f32, f32) = (0.10, 0.18);
const KICKS_AT: &[(f32, f32)] = &[(0.0, 0.17), (0.5, 0.57), (1.0, 1.14)];
/// The same for a fall onto its back, and for how it gets up.
const DOWN_S: (f32, f32) = (0.10, 0.22);
const FALLS_AT: &[(f32, f32)] = &[(0.0, 0.05), (0.55, 0.62), (1.0, 1.45)];
const RISES_TO: &[(f32, f32)] = &[(0.0, 0.0), (1.0, 1.95)];
/// How much of its clip for a hit a hit has, how long the jolt takes to go
/// (seconds), and how fast it starts. The gun goes with half of it, and the
/// arms hold it steady against the rest.
const HURTS: f32 = 0.35;
const HURTS_S: f32 = 0.34;
const HURTS_AT: f32 = 32.0;

/// A gun in one of its hands.
#[derive(Debug, Clone, Copy)]
pub struct Gun {
    /// What it points at: from the body's soles, in the game's space
    /// (metres).
    pub target: Vec3,
    /// Its muzzle and the way of its barrel in the space of the hook that it
    /// hangs from.
    pub muzzle: Vec3,
    pub barrel: Vec3,
    /// How long ago it fired (seconds).
    pub fired: Option<f32>,
}

/// How its left hand holds the gun that is in the right one.
#[derive(Debug, Clone, Copy)]
pub struct Helps {
    /// Whether it lies beside a pistol's grip or under a long gun, and the gun's barrel
    /// and its up in the space of the hook that it hangs from.
    pub way: SupportWay,
    pub barrel: Vec3,
    pub up: Vec3,
    /// Where the middle of the palm lies on the gun, in the same space.
    pub at: Vec3,
    /// How far the hand is there (0 to 1).
    pub share: f32,
}

/// A gun on its way to or from where it is carried.
#[derive(Debug, Clone, Copy)]
pub struct Stow {
    /// The joint it is carried on, and its place under it.
    pub node: usize,
    pub place: Local,
    /// How far the hand is there (0 to 1).
    pub share: f32,
}

/// A body that is down.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Down {
    /// How far through its fall it is (0 to 1).
    Falls(f32),
    /// How far through getting up.
    Rises(f32),
}

/// What the body does at a moment.
#[derive(Debug, Clone, Copy, Default)]
pub struct Moment {
    pub ms: f64,
    /// Where its soles are in the game (metres).
    pub place: Vec3,
    /// How it moves in the game's space (metres a second), and whether it
    /// stands on the floor.
    pub velocity: Vec3,
    pub grounded: bool,
    pub crouched: bool,
    /// The way it looks: to the left, and down (degrees).
    pub view: [f32; 2],
    /// The way its legs face as it stands (degrees).
    pub stands: f32,
    /// It is in a dodge roll or a somersault, which is not drawn from here.
    pub rolls: bool,
    /// The way a kick goes, to the left of the way it looks (degrees), and
    /// how far through it is (0 to 1).
    pub kick: Option<(f32, f32)>,
    pub down: Option<Down>,
    /// It was hit since the last moment.
    pub hurt: bool,
    /// How far into its clip for a grenade's throw it is (seconds), and how
    /// much of that shows (0 to 1).
    pub throw: Option<(f32, f32)>,
    /// KOTOR's number for how it holds the weapon in its hands. `None` with
    /// its hands free.
    pub wield: Option<u8>,
    /// Its gun is held ready on its target rather than up, and how far it is
    /// raised to aim (0 to 1).
    pub ready: bool,
    pub raised: f32,
    /// How far a single pistol is held in both hands rather than in one (0 to 1),
    /// as the player's grip option has it.
    pub both: f32,
    /// The gun in each hand, the right one first.
    pub guns: [Option<Gun>; 2],
    pub helps: Option<Helps>,
    /// Where each hand goes for a gun that it draws or puts away.
    pub stows: [Option<Stow>; 2],
    /// How far a cycle of its walk and of its run goes (metres).
    pub strides: [f32; 2],
}

/// The body as it is drawn.
#[derive(Debug, Clone, Default)]
pub struct Posed {
    /// The way its legs and its model face (degrees).
    pub yaw: f32,
    /// Each joint from its parent.
    pub joints: Vec<Local>,
    /// How many footsteps of its clips were heard in this frame.
    pub steps: usize,
    /// How far its left hand is on the gun in the right one (0 to 1).
    pub helps: f32,
}

/// One droid's moves from frame to frame.
#[derive(Debug, Clone)]
pub struct Moves {
    build: Arc<Build>,
    ms: Option<f64>,
    heading: f32,
    moves: bool,
    back: bool,
    /// How far through its stride it is (0 to 1), from the right foot ahead.
    phase: f32,
    goes: Spring<f32>,
    runs: Spring<f32>,
    fast: bool,
    /// How far its hands are on a weapon, and which kind that is.
    armed: Spring<f32>,
    wield: u8,
    /// How far its trunk turns to where it looks, as it does with something in
    /// its hands (0 to 1).
    turns: Spring<f32>,
    /// How far the gun is down on its target (0 to 1), as its motors take it
    /// there.
    level: f32,
    raised: Spring<f32>,
    kneels: Spring<f32>,
    /// How far it is in a kick and how far through that is, and the same for
    /// a fall or for getting up.
    kicks: Spring<f32>,
    kicked: f32,
    downs: Spring<f32>,
    downed: Down,
    /// How far a hit has jolted it (1 at most for one hit).
    hurts: Spring<f32>,
    /// Its way through a jump, a fall and a landing.
    leap: Leap,
}

fn wrap(angle: f32) -> f32 {
    (angle + 180.0).rem_euclid(360.0) - 180.0
}

/// How far `way` points to the left of ahead, and up (degrees).
fn points(way: Vec3) -> [f32; 2] {
    let up = way.z.clamp(-1.0, 1.0).asin();
    [(-way.x).atan2(way.y).to_degrees(), up.to_degrees()]
}

fn yawed(angle: f32) -> Quat {
    Quat::from_rotation_z(angle.to_radians())
}

/// The way a gun with its muzzle at `from` points for `target`, of a body that looks
/// along `look` (`NEAR_M`). It points at most `STEEPEST` down and up, so that it never
/// points back at the feet of the body that holds it.
pub fn toward(target: Vec3, from: Vec3, look: Vec3) -> Vec3 {
    let way = target - from;
    let far = smooth((way.dot(look) - NEAR_M.0) / (NEAR_M.1 - NEAR_M.0));
    let turn = Quat::from_rotation_arc(look, way.normalize_or(look));
    let (axis, angle) = turn.to_axis_angle();
    let angle = angle.min(OFF_MOST.to_radians()) * far;
    let way = (Quat::from_axis_angle(axis, angle) * look).normalize_or(look);
    let level = look.with_z(0.0).normalize_or_zero();
    let short = STEEPEST.to_radians().cos() - way.dot(level);
    (way + level * short.max(0.0)).normalize_or(look)
}

/// The turn that takes something pointing `from` (left, up: degrees) to
/// `to`, without rolling it.
fn aimed(from: [f32; 2], to: [f32; 2]) -> Quat {
    let up = Quat::from_rotation_x((to[1] - from[1]).to_radians());
    (yawed(to[0]) * up * yawed(-from[0])).normalize()
}

/// The value at `t` on the straight lines through `keys`.
fn line(keys: &[(f32, f32)], t: f32) -> f32 {
    let of = |a: (f32, f32), b: (f32, f32)| {
        a.1 + (b.1 - a.1) * ((t - a.0) / (b.0 - a.0).max(1e-6)).clamp(0.0, 1.0)
    };
    let pair = keys.windows(2).find(|pair| t <= pair[1].0);
    pair.or(keys.windows(2).last())
        .map_or(0.0, |pair| of(pair[0], pair[1]))
}

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The trunk, the head and the arms apart from what they stand on: how the
/// trunk is turned over an upright body, and the joints above it.
#[derive(Debug, Clone)]
struct Upper {
    trunk: Quat,
    joints: Vec<Local>,
}

impl Upper {
    fn of(build: &Build, pose: Vec<Local>) -> Upper {
        let worlds = build.worlds(&pose);
        let (lean, _) = parted(worlds[build.root].1);
        Upper {
            trunk: (lean.inverse() * worlds[build.torso].1).normalize(),
            joints: pose,
        }
    }

    fn mix(&mut self, build: &Build, to: &Upper, share: f32, of: impl Fn(usize) -> bool) {
        self.trunk = short(self.trunk, to.trunk, share);
        mix(&mut self.joints, &to.joints, share, |at| {
            build.upper[at] && of(at)
        });
    }
}

impl Moves {
    pub fn new(build: Arc<Build>) -> Moves {
        Moves {
            build,
            ms: None,
            heading: 0.0,
            moves: false,
            back: false,
            phase: 0.5,
            goes: Spring::default(),
            runs: Spring::default(),
            fast: false,
            armed: Spring::default(),
            wield: 0,
            turns: Spring::default(),
            level: 0.0,
            raised: Spring::default(),
            kneels: Spring::default(),
            kicks: Spring::default(),
            kicked: 0.0,
            downs: Spring::default(),
            downed: Down::Rises(1.0),
            hurts: Spring::default(),
            leap: Leap::default(),
        }
    }

    /// Whether its own clips' footsteps are heard now.
    pub fn walks(&self) -> bool {
        self.moves
    }

    /// Whether its legs jump or fall. They keep the feet on the floor and reach for it by
    /// themselves then.
    pub fn leaps(&self) -> bool {
        self.leap.leaps()
    }

    /// Takes in what the body does now, once a frame, and gives back how it
    /// is drawn.
    pub fn step(&mut self, now: &Moment) -> Posed {
        let since = self.ms.map(|was| ((now.ms - was) / 1000.0) as f32);
        let since = since.filter(|since| (0.0..GAP_S).contains(since));
        if since.is_none() {
            *self = Moves::new(self.build.clone());
            self.heading = now.stands;
        }
        self.ms = Some(now.ms);
        let dt = since.unwrap_or(0.0);
        let steps = self.go(now, since, dt);
        // Both feet are heard as it lands.
        let steps = steps + usize::from(self.hold(now, since, dt));
        let (joints, helps) = self.pose(now);
        self.leap.stands(&self.build, &joints);
        Posed {
            yaw: self.heading,
            joints,
            steps,
            helps,
        }
    }

    /// Its legs go on. Gives back how many footsteps are heard.
    fn go(&mut self, now: &Moment, since: Option<f32>, dt: f32) -> usize {
        let flat = now.velocity.truncate();
        let speed = flat.length();
        let was = self.moves;
        let from = if was { WALKS.1 } else { WALKS.0 };
        let busy = now.rolls || now.kick.is_some() || now.down.is_some();
        self.moves = speed > from && !busy && (now.grounded || was);
        if speed > WALKS.1 {
            let off = wrap(flat.y.atan2(flat.x).to_degrees() - now.view[0]).abs();
            let most = if was && self.back {
                BACKWARD.1
            } else {
                BACKWARD.0
            };
            self.back = off > most;
        }
        let goal = if let Some((way, _)) = now.kick {
            now.view[0] + way
        } else if now.down.is_some() {
            self.heading
        } else if speed > WALKS.1 && (self.moves || now.rolls) {
            flat.y.atan2(flat.x).to_degrees() + if self.back { 180.0 } else { 0.0 }
        } else {
            now.stands
        };
        // The legs turn to another way by the front, where it looks. The short
        // way round from a run to the right to one to the left goes by the
        // back, and the waist cannot follow there.
        let off = if now.kick.is_some() {
            wrap(goal - self.heading)
        } else {
            wrap(goal - now.view[0]) - wrap(self.heading - now.view[0])
        };
        let most = TURNS_MOST * dt;
        let turn = (off * (1.0 - (-dt / TURNS_S).exp())).clamp(-most, most);
        self.heading = wrap(self.heading + if since.is_some() { turn } else { off });
        self.fast = speed > if self.fast { RUNS.1 } else { RUNS.0 };
        let runs = f32::from(self.fast && !now.crouched);
        let goes = f32::from(self.moves);
        if since.is_none() {
            self.runs = Spring::new(runs);
            self.goes = Spring::new(goes);
        }
        if self.moves && !was && self.goes.at < 0.15 {
            // It stands with its left foot ahead, and sets off from there.
            self.phase = if self.back { 0.47 } else { 0.53 };
            self.runs = Spring::new(runs);
        }
        let time = if self.moves { GOES_S.0 } else { GOES_S.1 };
        self.goes.follow(goes, time, dt);
        self.runs.follow(runs, RUNS_S, dt);
        let runs = self.runs.at.clamp(0.0, 1.0);
        let [walk, run] = now.strides;
        let stride = (walk + (run - walk) * runs).max(0.3);
        let pace = if self.moves {
            speed
        } else {
            COASTS * self.goes.at.clamp(0.0, 1.0)
        };
        let by = pace * dt / stride * if self.back { -1.0 } else { 1.0 };
        let before = self.phase;
        if let Some(at) = self.leap.comes_down_at().filter(|_| !now.grounded) {
            let to = (at - before + 0.5).rem_euclid(1.0) - 0.5;
            self.phase = (before + to * (1.0 - (-dt / LANDS_ON_S).exp())).rem_euclid(1.0);
            return 0;
        }
        self.phase = (before + by).rem_euclid(1.0);
        if !self.moves || !now.grounded {
            return 0;
        }
        let cycle = self
            .cycles(now)
            .map(|cycles| cycles[usize::from(runs > 0.5)]);
        let passed = |step: &&f32| {
            let ahead = (*step - before).rem_euclid(1.0);
            if by >= 0.0 {
                ahead > 0.0 && ahead <= by
            } else {
                ahead > 1.0 + by || ahead == 0.0 && by < 0.0
            }
        };
        cycle.map_or(0, |cycle| cycle.steps.iter().filter(passed).count())
    }

    /// The walk and the run it has now, its gun held up or its hands free.
    fn cycles(&self, now: &Moment) -> Option<[&Cycle; 2]> {
        if let Some(sneaks) = self.build.sneaks.as_ref().filter(|_| now.crouched) {
            return Some([sneaks; 2]);
        }
        let held = matches!(self.wield, RIFLE | HEAVY) && self.armed.at > 0.5;
        let own = self.build.rifle.as_ref().filter(|_| held);
        Some(own.unwrap_or(&self.build.free).each_ref())
    }

    /// Its hands, its gun, its knees and its way through the air go on. Gives back
    /// whether it landed in this frame.
    fn hold(&mut self, now: &Moment, since: Option<f32>, dt: f32) -> bool {
        let known = |number: u8| self.build.holds.iter().any(|(own, _)| *own == number);
        let wield = now.wield.filter(|&number| known(number));
        if let Some(wield) = wield {
            self.wield = wield;
        }
        let armed = f32::from(wield.is_some());
        let fired = |gun: &Gun| gun.fired.is_some_and(|since| since < 0.25);
        let shoots = now.guns.iter().flatten().any(fired);
        let busy = now.kick.is_some() || now.down.is_some();
        let levels = wield.is_some() && !busy && (now.ready || now.raised > 0.05 || shoots);
        let time = match (levels, shoots) {
            (true, true) => LEVELS_S.1,
            (true, false) => LEVELS_S.0,
            (false, _) => LEVELS_S.2,
        };
        let goal = f32::from(levels && now.guns.iter().any(Option::is_some));
        // It comes out of a roll with its gun where it had it before.
        let most = if now.rolls { 0.0 } else { dt / time };
        self.level += (goal - self.level).clamp(-most, most);
        self.raised.follow(now.raised, AIMS_S, dt);
        self.armed.follow(armed, ARMS_S, dt);
        let turns = f32::from(wield.is_some() || now.throw.is_some());
        self.turns.follow(turns, ARMS_S, dt);
        let kneels = now.crouched && !self.moves && now.grounded && !busy;
        self.kneels.follow(f32::from(kneels), KNEELS_S, dt);
        let time = |(comes, goes): (f32, f32), on: bool| if on { comes } else { goes };
        self.kicked = now.kick.map_or(self.kicked, |(_, through)| through);
        let kicks = now.kick.is_some();
        self.kicks
            .follow(f32::from(kicks), time(KICKS_S, kicks), dt);
        self.downed = now.down.unwrap_or(self.downed);
        let down = now.down.is_some();
        self.downs.follow(f32::from(down), time(DOWN_S, down), dt);
        if now.hurt {
            self.hurts.speed = self.hurts.speed.max(HURTS_AT);
        }
        self.hurts.follow(0.0, HURTS_S, dt);
        let to_own = yawed(90.0 - self.heading);
        let air = Air {
            grounded: now.grounded || since.is_none(),
            free: !now.rolls && !busy,
            place: now.place,
            to_own,
            velocity: to_own * now.velocity,
            runs: self.runs.at * self.goes.at,
            back: self.back,
            phase: self.phase,
        };
        let landed = self.leap.step(air, dt);
        if since.is_none() {
            self.armed = Spring::new(armed);
            self.turns = Spring::new(turns);
            self.level = goal;
            self.raised = Spring::new(now.raised);
            self.kneels = Spring::new(f32::from(kneels));
            self.downs = Spring::new(f32::from(down));
        }
        landed
    }

    fn held(&self) -> Option<&Hold> {
        let own = |(number, _): &&(u8, Hold)| *number == self.wield;
        self.build.holds.iter().find(own).map(|(_, hold)| hold)
    }

    /// Every joint now, and how far its left hand is on the gun in the right one (0 to 1).
    fn pose(&self, now: &Moment) -> (Vec<Local>, f32) {
        let build = &*self.build;
        let armed = self.armed.at.clamp(0.0, 1.0);
        let hold = self.held().filter(|_| armed > 1e-3);
        let looped = |clip: &super::build::Clip| {
            let length = clip.length();
            build.sample(clip, (now.ms / 1000.0).rem_euclid(f64::from(length)) as f32)
        };
        let ready = hold.map(|hold| looped(&hold.ready));
        let mut pose = match &ready {
            Some(ready) if armed >= 0.999 => ready.clone(),
            _ => looped(&build.stands),
        };
        if let Some(ready) = &ready {
            mix(&mut pose, ready, armed, |_| true);
        }
        let goes = self.goes.at.clamp(0.0, 1.0);
        if goes > 1e-3 {
            let gait = self.gait(now, ready.as_deref(), armed);
            mix(&mut pose, &gait, goes, |_| true);
        }
        let kicks = self.kicks.at.clamp(0.0, 1.0);
        if let Some(kick) = build.kick.as_ref().filter(|_| kicks > 1e-3) {
            // The hands keep their hold on a weapon.
            let kicked = build.sample(kick, line(KICKS_AT, self.kicked));
            mix(&mut pose, &kicked, kicks, |at| {
                !build.limbs[at] || armed < 0.5
            });
        }
        // Its arms are up in a jump with empty hands. In a run they swing as they do.
        let braces = self.leap.braces() * (1.0 - armed) * (1.0 - goes * self.runs.at);
        if braces > 1e-3 {
            build.brace(&mut pose, braces);
        }
        let mut upper = Upper::of(build, pose.clone());
        if let Some((clip, (at, share))) = build.throws.as_ref().zip(now.throw) {
            let thrown = build.sample(clip, at);
            let stands = if self.leap.shows() {
                0.0
            } else {
                share * (1.0 - goes)
            };
            mix(&mut pose, &thrown, stands, |at| {
                at == build.root || build.lower[at]
            });
            upper.mix(build, &Upper::of(build, thrown), share, |_| true);
        }
        self.kneel(&mut pose);
        self.leap.lay(build, &mut pose);
        let (bows, dips) = self.leap.upper();
        let lean = parted(pose[build.root].1).0;
        let lean = short(lean, Quat::IDENTITY, self.down());
        // Over legs that go to a side it leans less into its run.
        let turns = self.turns.at.clamp(0.0, 1.0);
        let looks = wrap(now.view[0] - self.heading);
        let aside = looks.to_radians().sin().abs() * turns;
        let lean = short(lean, Quat::IDENTITY, aside * ASIDE);
        let lean = (Quat::from_rotation_x(-bows.to_radians()) * lean).normalize();
        // The waist turns to the way it looks.
        let twist = looks * turns;
        let level = smooth(self.level) * armed;
        let raised = self.raised.at.clamp(0.0, 1.0);
        let flat = |shot: fn(&Hold) -> &Option<Shot>, at: &dyn Fn(&Shot) -> f32| {
            hold.and_then(|hold| shot(hold).as_ref())
                .map(|shot| Upper::of(build, build.sample(&shot.clip, at(shot))))
        };
        // KOTOR has it aim a single pistol in both hands. Here the grip says that,
        // and a pistol in one hand comes up to the eye in that hand (`aim`).
        let aimed = if self.wield == PISTOL {
            now.both.clamp(0.0, 1.0)
        } else {
            raised
        };
        let held = |at: &dyn Fn(&Shot) -> f32| {
            let mut hip = flat(|hold| &hold.hip, at)?;
            if let Some(aims) = flat(|hold| &hold.aimed, at).filter(|_| aimed > 1e-3) {
                hip.mix(build, &aims, aimed, |_| true);
            }
            Some(hip)
        };
        let mut kicked = None;
        if level > 1e-3
            && let Some(steady) = held(&|shot| shot.holds)
        {
            // Each shot kicks the arm of its own gun, and a gun in both hands
            // the whole trunk.
            let mut kicks: Option<Upper> = None;
            for (side, gun) in now.guns.iter().enumerate() {
                let Some(since) = gun.as_ref().and_then(|gun| gun.fired) else {
                    continue;
                };
                let at = |shot: &Shot| (shot.kicks.0 + since).min(shot.kicks.1);
                let over = |shot: &Shot| shot.kicks.0 + since >= shot.kicks.1;
                if hold.and_then(|hold| hold.hip.as_ref()).is_none_or(over) && aimed < 0.5 {
                    continue;
                }
                if let Some(kick) = held(&at) {
                    let into = kicks.get_or_insert_with(|| steady.clone());
                    let two = self.wield == PISTOLS;
                    let limb = build.arms[side].upper;
                    let own = |at: usize| !two || !build.limbs[at] || self.under(at, limb);
                    into.mix(build, &kick, KICKS, own);
                }
            }
            if let Some(kicks) = kicks {
                let mut whole = upper.clone();
                whole.mix(build, &kicks, level, |_| true);
                kicked = Some(whole);
            }
            upper.mix(build, &steady, level, |_| true);
        }
        let mut pose = self.aim(now, (pose, lean), (&upper, kicked.as_ref()), (twist, level));
        self.dip(&mut pose, dips);
        self.look(now, &mut pose, turns * LOOKS);
        self.jolt(&mut pose);
        let downs = self.downs.at.clamp(0.0, 1.0);
        let helps = self.help(&mut pose, now, [level, armed].map(|on| on * (1.0 - downs)));
        for (side, stow) in now.stows.iter().enumerate() {
            if let Some(stow) = stow.filter(|stow| stow.share > 1e-3) {
                self.stow(&mut pose, side, &stow);
            }
        }
        let (clip, at) = match self.downed {
            Down::Falls(through) => (&build.falls, line(FALLS_AT, through)),
            Down::Rises(through) => (&build.rises, line(RISES_TO, through)),
        };
        if let Some(clip) = clip.as_ref().filter(|_| downs > 1e-3) {
            mix(&mut pose, &build.sample(clip, at), downs, |_| true);
        }
        (pose, helps)
    }

    /// Its left hand takes its place on the gun in the right one, where its fingers can
    /// close round it. In its own clips that hand only comes near the gun, with straight
    /// fingers. A long gun is in both hands all the time, and a pistol as far as it is
    /// down on its target (`level`). Gives back how far the hand is there (0 to 1).
    fn help(&self, pose: &mut [Local], now: &Moment, [level, armed]: [f32; 2]) -> f32 {
        let build = &*self.build;
        let (Some(helps), Some(open)) = (&now.helps, &build.open) else {
            return 0.0;
        };
        let long = matches!(self.wield, RIFLE | HEAVY);
        let share = helps.share * if long { armed } else { level };
        if share <= 1e-3 {
            return 0.0;
        }
        let arm = build.arms[LEFT];
        let (hook, gun) = build.worlds(pose)[build.arms[RIGHT].hook];
        let (way, faces) = helps.way.hand(helps.barrel, helps.up);
        let place = |way: Vec3| {
            let (at, turn) = open.placed(helps.at, way, faces)?;
            Some((hook + gun * at, (gun * turn).normalize()))
        };
        let mut to = place(way);
        if helps.way == SupportWay::Beside {
            // Its wrist gives way toward the forearm, as everybody else's does.
            for _ in 0..2 {
                let Some(there) = to else { return 0.0 };
                let mut tried = pose.to_vec();
                build.bend(
                    &mut tried,
                    [arm.upper, arm.fore, arm.hand],
                    there,
                    Vec3::ZERO,
                );
                let worlds = build.worlds(&tried);
                let forearm = worlds[arm.hand].0 - worlds[arm.fore].0;
                to = place(support_way(way, gun.inverse() * forearm, 1.0));
            }
        }
        let Some(to) = to else { return 0.0 };
        self.reach(pose, LEFT, to, share);
        share
    }

    /// The hand of side `side` goes to a gun where it is carried, as far as
    /// `stow` says.
    fn stow(&self, pose: &mut [Local], side: usize, stow: &Stow) {
        let build = &*self.build;
        let worlds = build.worlds(pose);
        let Some(&(at, turned)) = worlds.get(stow.node) else {
            return;
        };
        let arm = &build.arms[side];
        let (hook, hangs) = pose[arm.hook];
        let gun = (turned * stow.place.1).normalize();
        let hand = (gun * hangs.inverse()).normalize();
        let to = at + turned * stow.place.0 - hand * hook;
        self.reach(pose, side, (to, hand), stow.share);
    }

    /// Its arms dip as it lands and as it pushes itself off the floor (metres).
    fn dip(&self, pose: &mut [Local], dips: f32) {
        if dips.abs() < 1e-3 {
            return;
        }
        for side in [RIGHT, LEFT] {
            let (at, turn) = self.build.worlds(pose)[self.build.arms[side].hand];
            self.reach(pose, side, (at - Vec3::Z * dips, turn), 1.0);
        }
    }

    /// Half of the jolt that a hit gives its trunk and its head.
    fn jolt(&self, pose: &mut [Local]) {
        let share = self.hurts.at.clamp(0.0, 1.5) * HURTS * 0.5;
        if share > 1e-3 {
            for &(at, turn) in &self.build.jolts {
                let turn = short(Quat::IDENTITY, turn, share);
                pose[at].1 = (pose[at].1 * turn).normalize();
            }
        }
    }

    fn under(&self, node: usize, limb: usize) -> bool {
        self.build.hangs(node, limb)
    }

    /// Its walk or its run now, with its gun held up as far as `armed` says.
    fn gait(&self, now: &Moment, ready: Option<&[Local]>, armed: f32) -> Vec<Local> {
        let build = &*self.build;
        let runs = self.runs.at.clamp(0.0, 1.0);
        let paced = |cycles: [&Cycle; 2]| {
            let mut gait = build.cycle(cycles[usize::from(runs > 0.5)], self.phase);
            let other = 1 - usize::from(runs > 0.5);
            let share = if other == 1 { runs } else { 1.0 - runs };
            if share > 1e-3 {
                mix(
                    &mut gait,
                    &build.cycle(cycles[other], self.phase),
                    share,
                    |_| true,
                );
            }
            gait
        };
        let sneaks = build.sneaks.as_ref().filter(|_| now.crouched);
        let mut gait = match sneaks {
            Some(sneaks) => build.cycle(sneaks, self.phase),
            None => paced(build.free.each_ref()),
        };
        if armed <= 1e-3 {
            return gait;
        }
        let rifle = build.rifle.as_ref();
        match rifle.filter(|_| matches!(self.wield, RIFLE | HEAVY)) {
            Some(rifle) => {
                let held = paced(rifle.each_ref());
                mix(&mut gait, &held, armed, |at| {
                    sneaks.is_none() || build.upper[at]
                });
            }
            None => {
                // A pistol is held up in the walk and in the run as in the
                // stance.
                if let Some(ready) = ready {
                    mix(&mut gait, ready, armed, |at| build.limbs[at]);
                }
                if self.wield == PISTOLS {
                    self.steady(&mut gait, armed);
                }
            }
        }
        gait
    }

    /// Its trunk keeps to the front over legs that walk or run, as far as `share`
    /// says, with a gun up in each hand (`STEADY`).
    fn steady(&self, gait: &mut [Local], share: f32) {
        let build = &*self.build;
        let worlds = build.worlds(gait);
        let (lean, _) = parted(worlds[build.root].1);
        let runs = self.runs.at.clamp(0.0, 1.0);
        let [walks, ran] = build.free.each_ref().map(|cycle| cycle.chest);
        let still = short(walks, ran, runs);
        let now = build.chest_over_hips(&worlds);
        let to = short(still, now, STEADY.0);
        let to = short(now, yawed(-STEADY.1) * to, share);
        // The waist takes the chest there.
        let by = lean * to * now.inverse() * lean.inverse();
        let above = build.above(&worlds, build.torso);
        gait[build.torso].1 = (above.inverse() * by * worlds[build.torso].1).normalize();
    }

    /// How far down on its knee it is (0 to 1).
    fn down(&self) -> f32 {
        self.kneels.at.clamp(0.0, 1.0)
    }

    fn kneel(&self, pose: &mut [Local]) {
        let build = &*self.build;
        let down = self.down();
        if let Some(knelt) = build.knelt.as_ref().filter(|_| down > 1e-3) {
            mix(pose, knelt, down, |at| at == build.root || build.lower[at]);
        }
    }

    /// `upper` set on the hips and the legs of `pose`, which lean by `lean`:
    /// its trunk turned by `twist` degrees and then by `bend`.
    fn set(&self, pose: &[Local], upper: &Upper, lean: Quat, twist: f32, bend: Quat) -> Vec<Local> {
        let build = &*self.build;
        let mut out = pose.to_vec();
        for (at, joint) in out.iter_mut().enumerate() {
            if build.upper[at] && at != build.torso {
                *joint = upper.joints[at];
            }
        }
        let trunk = bend * lean * yawed(twist) * upper.trunk;
        let above = pose[build.root].1;
        out[build.torso] = (
            upper.joints[build.torso].0,
            (above.inverse() * trunk).normalize(),
        );
        out
    }

    /// The upper body over the legs of `pose`, turned to the look, and its
    /// guns on their targets as far as `level` says.
    fn aim(
        &self,
        now: &Moment,
        (pose, lean): (Vec<Local>, Quat),
        (upper, kicked): (&Upper, Option<&Upper>),
        (twist, level): (f32, f32),
    ) -> Vec<Local> {
        let build = &*self.build;
        // The chest turns only so far from the hips. Over legs that walk or run that is
        // measured from the middle of the hips' swing, which is straight ahead. Measured
        // from the hips themselves, a chest at its limit swung with them.
        let face = |pose: &[Local], joint: usize| points(build.worlds(pose)[joint].1 * Vec3::Y)[0];
        let hips = face(&pose, build.pelvis) * (1.0 - self.goes.at.clamp(0.0, 1.0));
        let straight = self.set(&pose, upper, lean, 0.0, Quat::IDENTITY);
        let chest = face(&straight, build.chest());
        let held = |twist: f32| {
            let faces = wrap(chest + twist - hips);
            twist + faces.clamp(-WAIST_MOST, WAIST_MOST) - faces
        };
        let shown = kicked.unwrap_or(upper);
        let to_model = yawed(90.0 - self.heading);
        let guns = now.guns.map(|gun| {
            gun.map(|gun| Gun {
                target: to_model * gun.target,
                ..gun
            })
        });
        let [yaw, down] = now.view.map(f32::to_radians);
        let look = Vec3::new(yaw.cos() * down.cos(), yaw.sin() * down.cos(), -down.sin());
        let look = to_model * look;
        if level <= 1e-3 || guns.iter().all(Option::is_none) {
            let mut out = self.set(&pose, shown, lean, held(twist), Quat::IDENTITY);
            self.jolt(&mut out);
            return out;
        }
        // How far the first gun, or the two between them, is to the side of its
        // target. A steep look says that better than what is under the crosshair.
        let looks = points(look);
        let steep = smooth((look.z.abs() - STEEP.0) / (STEEP.1 - STEEP.0));
        let off = |worlds: &[World]| {
            let mut sum = 0.0_f32;
            let mut count = 0.0_f32;
            for (side, gun) in guns.iter().enumerate() {
                let Some(gun) = gun else { continue };
                let (at, turn) = worlds[build.arms[side].hook];
                let from = points((turn * gun.barrel).normalize_or(Vec3::Y));
                let to = points(toward(gun.target, at + turn * gun.muzzle, look));
                let to = looks[0] + wrap(to[0] - looks[0]) * (1.0 - steep);
                sum += wrap(to - from[0]);
                count += 1.0;
            }
            sum / count.max(1.0)
        };
        // The chest bends with the look, and the waist turns the guns to the side.
        let bends = (looks[1] * BENDS.0).clamp(-BENDS.2, BENDS.1) * level;
        let up = Quat::from_rotation_x(bends.to_radians());
        let bend = (yawed(looks[0]) * up * yawed(-looks[0])).normalize();
        let mut twist = twist;
        for _ in 0..2 {
            let turns = off(&build.worlds(&self.set(&pose, upper, lean, twist, bend)));
            twist += turns.clamp(-60.0, 60.0) * level;
        }
        // The arms take each gun the rest of the way, about its shoulder.
        let steady = build.worlds(&self.set(&pose, upper, lean, twist, bend));
        let lift = self.lift(&steady, &guns, look);
        let turns = [RIGHT, LEFT].map(|side| {
            let gun = guns[side]?;
            let shoulder = steady[build.arms[side].upper].0;
            let (at, turn) = steady[build.arms[side].hook];
            let muzzle = at + turn * gun.muzzle - shoulder;
            let from = points((turn * gun.barrel).normalize_or(Vec3::Y));
            // The nearer the target is, the more its way changes with where the arm
            // takes the muzzle, so the arm goes there in small parts.
            let mut turned = aimed(from, looks);
            for _ in 0..10 {
                let at = shoulder + lift + turned * muzzle;
                let to = aimed(from, points(toward(gun.target, at, look)));
                turned = short(turned, to, 0.45);
            }
            Some(turned)
        });
        let wanted = build.worlds(&self.set(&pose, shown, lean, twist, bend));
        let mut out = self.set(&pose, shown, lean, held(twist), bend);
        self.jolt(&mut out);
        for side in [RIGHT, LEFT] {
            // The left hand goes with the gun in the right one, as far as it is
            // on it.
            let leads = if turns[side].is_some() { side } else { RIGHT };
            let on = if side == leads {
                1.0
            } else {
                self.two_handed(now)
            };
            let Some(turn) = turns[leads].filter(|_| on > 1e-3) else {
                continue;
            };
            let shoulder = wanted[build.arms[leads].upper].0;
            let (at, held) = wanted[build.arms[side].hand];
            let to = shoulder + lift + turn * (at - shoulder);
            self.reach(&mut out, side, (to, (turn * held).normalize()), level * on);
        }
        out
    }

    /// How far a single pistol comes up from where the clip of its shot has it, as it is
    /// raised to aim: until its muzzle is a little under the line of the eyes.
    fn lift(&self, worlds: &[World], guns: &[Option<Gun>; 2], look: Vec3) -> Vec3 {
        let raised = self.raised.at.clamp(0.0, 1.0);
        let Some(gun) = guns[RIGHT].filter(|_| self.wield == PISTOL && raised > 1e-3) else {
            return Vec3::ZERO;
        };
        let build = &*self.build;
        let shoulder = worlds[build.arms[RIGHT].upper].0;
        let (at, turn) = worlds[build.arms[RIGHT].hook];
        let from = points((turn * gun.barrel).normalize_or(Vec3::Y));
        let muzzle = aimed(from, points(look)) * (at + turn * gun.muzzle - shoulder);
        let right = look.cross(Vec3::Z).normalize_or(Vec3::X);
        let over = right.cross(look);
        let (head, faces) = worlds[build.head];
        let eyes = head + Vec3::Z * EYES.1 + faces * Vec3::Y * EYES.0;
        let off = eyes - (shoulder + muzzle);
        let up = (off.dot(over) - SIGHTS.0).max(0.0);
        (over * up + right * off.dot(right) * SIGHTS.1) * raised
    }

    /// How far the left hand holds the gun that is in the right one (0 to 1).
    fn two_handed(&self, now: &Moment) -> f32 {
        match self.wield {
            RIFLE | HEAVY => 1.0,
            PISTOLS => 0.0,
            _ => now.both.clamp(0.0, 1.0),
        }
    }

    /// The hand of side `side` goes to `to`, `share` of the way (0 to 1), its
    /// elbow bent the way it was.
    fn reach(&self, pose: &mut [Local], side: usize, to: World, share: f32) {
        let arm = &self.build.arms[side];
        let (hand, held) = self.build.worlds(pose)[arm.hand];
        let to = (hand.lerp(to.0, share), short(held, to.1, share));
        let joints = [arm.upper, arm.fore, arm.hand];
        self.build.bend(pose, joints, to, Vec3::ZERO);
    }

    /// The head looks where the body looks, as far as it turns from the
    /// chest.
    fn look(&self, now: &Moment, pose: &mut [Local], share: f32) {
        let build = &*self.build;
        if share <= 1e-3 {
            return;
        }
        let worlds = build.worlds(pose);
        let chest = points(build.above(&worlds, build.neck) * Vec3::Y)[0];
        let looks = wrap(now.view[0] - self.heading);
        let off = wrap(looks - chest).clamp(-HEAD_MOST.0, HEAD_MOST.0);
        let up = (-now.view[1]).clamp(-HEAD_MOST.1, HEAD_MOST.1);
        let to = yawed(chest + off) * Quat::from_rotation_x(up.to_radians());
        let head = short(worlds[build.head].1, to, share);
        let above = build.above(&worlds, build.head);
        pose[build.head].1 = (above.inverse() * head).normalize();
    }
}
