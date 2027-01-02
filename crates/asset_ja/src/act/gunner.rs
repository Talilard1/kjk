//! One body with a gun, from frame to frame.
//!
//! - As it stands, its hips, its chest and its feet go where the stance of its gun has them
//!   (`Stance`). The feet stay where they are on the floor and step to follow the body.
//! - As it walks or runs, its hips and its legs are JA's own. The trunk keeps the stance over
//!   them and leans into the way the body goes (`Lean`).
//! - Each hand goes with the chest, and the arm is solved again for it. A left hand that holds
//!   nothing goes where the stance has it, or swings with the steps.

use glam::{Quat, Vec3};

use super::curve::{Spring, Turner, turn};
use super::feet::{self, Feet, Pace, Sole, Stood, ankle};
use super::lean::Lean;
use super::skel::{End, Held, LEFT, Puppet, RIGHT, Skel, short, smooth};
use super::{Manner, Moment, Now, Stance};

/// How long the pose takes to come over JA's own, and to leave it (seconds).
const SHARE_S: f32 = 0.18;
/// How long the legs take to go over from JA's own to feet that stand, and back (seconds).
const GOES_OVER_S: f32 = 0.16;
/// How long a body takes to go into a stance, and from one to another (seconds, the time
/// constant).
const STANCE_S: f32 = 0.07;
/// The same for a left arm that holds nothing, which goes from its swing to the chest and back.
const FREE_ARM_S: f32 = 0.11;
/// How long that arm takes to go over from the swing of one animation of the legs to that of
/// another one (seconds).
const SWINGS_OVER_S: f32 = 0.22;
/// How long after a shot JA's torso is on its way to the ready pose, and when the turn of the
/// shot does not count any more (seconds, `Gunner::follow_shot`).
const SHOT_ENDS_S: (f32, f32) = (0.18, 0.30);
/// How far the hips go back for each degree that they tip forward in a stance (metres).
const TIPPED_BACK_M: f32 = 0.003;
/// How long the hips, the pelvis and the chest take to go where the pose wants them (seconds),
/// and how far they go past it (1 not at all).
const BODY_HIPS: (f32, f32) = (0.16, 0.80);
const BODY_PELVIS: (f32, f32) = (0.12, 0.80);
const BODY_CHEST: (f32, f32) = (0.13, 0.78);
/// The same for how high the hips are.
const BODY_SINKS: (f32, f32) = (0.10, 0.66);
/// How fast a body drops onto a foot that lands far off (metres a second).
const DROPS_M_S: f32 = 1.0;
/// How far ahead (ms) JA's feet are read for a body that stands. By then JA has gone over from a
/// run to its stand, and the feet step straight there.
const STANDS_AHEAD_MS: f32 = 150.0;
/// How long after a run has stopped the feet still hurry to where they stand, and by when they
/// do not any more (seconds).
const HURRIES_S: (f32, f32) = (0.2, 0.5);
/// How much of its lean (`Lean`) the trunk has at the chest.
const CHEST_LEANS: f32 = 0.42;

/// A trunk that moves as a body with some weight does.
#[derive(Debug, Clone, Default)]
struct Body {
    hips: Spring<Vec3>,
    pelvis: Turner,
    chest: Turner,
}

/// How an arm points: the ways from its shoulder to its elbow and from there to its hand, and
/// how the hand is turned.
#[derive(Debug, Clone, Copy)]
struct Points {
    upper: Vec3,
    lower: Vec3,
    hand: Quat,
}

impl Points {
    /// This arm `share` of the way (0 to 1) to another one. Each of its parts goes round its
    /// joint, so the arm keeps clear of the body.
    fn toward(self, to: Points, share: f32) -> Points {
        Points {
            upper: (self.upper.lerp(to.upper, share)).normalize_or(to.upper),
            lower: (self.lower.lerp(to.lower, share)).normalize_or(to.lower),
            hand: short(self.hand, to.hand, share),
        }
    }
}

/// The left arm in the animation of the legs (`Stance::loose`).
#[derive(Debug, Clone, Copy)]
struct Swing {
    /// Which animation it is (`Plays::key`).
    key: (i32, i32),
    now: Points,
    /// How the arm was when the legs changed to it, and how long ago that was (seconds).
    from: Points,
    since: f32,
}

impl Swing {
    /// How the arm points now.
    fn points(&self) -> Points {
        (self.from).toward(self.now, smooth(0.0, SWINGS_OVER_S, self.since))
    }
}

/// How the last shot of a gun turns the chest (`Gunner::follow_shot`).
#[derive(Debug, Clone, Copy, Default)]
struct Shot {
    /// The frame of JA's that the torso showed before it. None while the body shoots without
    /// having held the gun ready before.
    ready: Option<i32>,
    /// Which shot it is (`Plays::key`), and how far its last frame has the chest turned on the
    /// hips from there.
    key: (i32, i32),
    ends: Quat,
    /// How long ago it ended (seconds).
    over: f32,
    /// The same turn over the hips as they are, and how much it counts now (0 to 1).
    turns: Quat,
    counts: f32,
}

#[derive(Debug, Clone, Default)]
pub struct Gunner {
    /// How much of its own pose shows over JA's (0 to 1).
    share: Spring<f32>,
    /// How far it stands on feet of its own (0 to 1). The hips and the legs are JA's whenever
    /// the body walks or runs.
    steps: Spring<f32>,
    /// How far the body has sunk from a landing (metres).
    dip: Spring<f32>,
    fell: f32,
    in_air: bool,
    /// Where the feet of a body that stands should be, in the space of the way it looks.
    stood: [Sole; 2],
    feet: Feet,
    soles: [Sole; 2],
    heels: [f32; 2],
    manner: Manner,
    lean: Lean,
    /// How it stands (`Stance`), as far as it has got there.
    stance: Stance,
    /// How long it has stood on feet of its own (seconds).
    stands: f32,
    faced: Option<f32>,
    /// Where the trunk is on its way there, and where JA has it now: the hips' middle, and the
    /// turns of the pelvis and the chest.
    body: Body,
    raw_hips: Vec3,
    raw: [Quat; 2],
    /// Its last shot.
    shot: Shot,
    /// How its left arm swings that holds nothing, once it has walked or run.
    swing: Option<Swing>,
}

impl Gunner {
    /// Whether it changes the body now.
    pub fn acts(&self) -> bool {
        self.share.at > 1e-3
    }

    /// The body goes on in another cell of the world (`Act::turn`). Its feet are put down anew
    /// there, because they are kept in the places of the cell that it left.
    pub(super) fn turn(&mut self, yaw: f32) {
        self.faced = self.faced.map(|was| was + yaw);
        self.feet = Feet::default();
    }

    pub(super) fn step(&mut self, skel: &Skel, now: &Now, dt: f32) {
        self.manner = now.manner;
        // The trunk leans over legs that stand, walk or run. One that has a stance keeps it over
        // legs that crouch and in a jump too.
        let stands = steps(now.legs.name);
        let kept = now.stance.is_some() && rides_on(now.legs.name);
        let holds = !now.melee && (stands || kept);
        let wanted = holds && (now.grounded || kept);
        self.land(now, dt);
        let fresh = self.share.at <= 1e-3;
        self.take_stance(now.stance.filter(|_| holds), fresh, dt);
        self.follow_swing(skel, now, dt);
        if holds && stands {
            self.stood = feet_of(skel, now, STANDS_AHEAD_MS).map(|(sole, _)| Sole {
                at: sole.at.with_z(0.0),
                ..sole
            });
            // A stance has places of its own for the feet.
            let share = self.stance.stands;
            for (side, sole) in self.stood.iter_mut().enumerate() {
                let x = if side == RIGHT { 1.0 } else { -1.0 };
                let [ahead, out, toes] = self.stance.feet[side];
                sole.at = sole.at.lerp(Vec3::new(out * x, ahead, 0.0), share);
                sole.toes += (-toes * x - sole.toes) * share;
            }
        }
        self.share
            .follow(if wanted { 1.0 } else { 0.0 }, SHARE_S, dt);
        let turned = self.faced.map_or(0.0, |was| {
            (now.faces - was + 180.0).rem_euclid(360.0) - 180.0
        });
        self.faced = Some(now.faces);
        let steps = holds && stands && now.grounded && !goes(now.legs.name);
        let flat = now.velocity.truncate();
        self.lean.step(flat, turned, dt);
        if wanted {
            let goal = if steps { 1.0 } else { 0.0 };
            if fresh {
                self.steps = Spring::new(goal);
            }
            self.steps.follow(goal, GOES_OVER_S, dt);
        }
        self.carry(skel, now, fresh, dt);
        self.stand(skel, now, (steps, turned), dt);
    }

    /// The feet stand where the stance wants them (`steps`), and step to follow it. The body has
    /// `turned` that far to the left since the last frame (degrees).
    fn stand(&mut self, skel: &Skel, now: &Now, (steps, turned): (bool, f32), dt: f32) {
        let flat = now.velocity.truncate();
        let stood = Stood {
            at: now.place,
            yaw: now.faces,
        };
        self.stands = if steps { self.stands + dt } else { 0.0 };
        if !steps {
            // JA's feet carry it. Its own stay on their spots of the floor until they no longer
            // show. From then on they are where JA's are, and take over from there when they are
            // needed.
            if self.steps.at.min(self.share.at) < 0.04 {
                let feet = feet_of(skel, now, 0.0);
                self.soles = feet.map(|(sole, _)| sole);
                self.heels = feet.map(|(_, heel)| heel);
            } else {
                let back = Quat::from_rotation_z(-turned.to_radians());
                for sole in &mut self.soles {
                    sole.at = back * (sole.at - (flat * dt).extend(0.0));
                    sole.toes -= turned;
                }
            }
            self.feet.take(self.soles, &stood);
            return;
        }
        let pace = Pace {
            haste: smooth(HURRIES_S.1, HURRIES_S.0, self.stands),
            goes: Quat::from_rotation_z(now.faces.to_radians()) * flat.extend(0.0),
        };
        self.soles = self.feet.stand(self.stood, &stood, &pace, dt);
        // The body drops onto a foot that lands far off, and the knee gives under it.
        self.dip.speed += smooth(0.25, 0.85, self.feet.landed()) * DROPS_M_S;
        let turning = self.feet.pivots();
        for (side, heel) in self.heels.iter_mut().enumerate() {
            let steps = smooth(0.0, 0.08, self.soles[side].at.z) * 14.0;
            let turns = smooth(60.0, 260.0, turning[side]) * 13.0;
            *heel += (turns + steps - *heel) * (1.0 - (-dt / 0.035).exp());
        }
    }

    /// The trunk goes where the stance wants it, as a body with some weight does.
    fn carry(&mut self, skel: &Skel, now: &Now, fresh: bool, dt: f32) {
        let ja = now.body(0.0);
        self.raw = [ja.q[skel.pelvis], ja.q[skel.spine[2]]];
        self.follow_shot(skel, now, dt);
        self.raw_hips = skel.middle(&ja);
        let (hips, pelvis, chest) = self.wanted(skel, &ja);
        if fresh {
            self.body.chest = Turner::new(chest);
        }
        self.body.chest.swing(chest, BODY_CHEST, dt);
        if fresh {
            self.body.hips = Spring::new(hips);
            self.body.pelvis = Turner::new(pelvis);
            return;
        }
        // It sinks and rises quicker than it goes along the floor.
        let was = self.body.hips;
        self.body.hips.swing(hips, BODY_HIPS, dt);
        let mut height = Spring {
            at: was.at.z,
            speed: was.speed.z,
        };
        height.swing(hips.z, BODY_SINKS, dt);
        (self.body.hips.at.z, self.body.hips.speed.z) = (height.at, height.speed);
        self.body.pelvis.swing(pelvis, BODY_PELVIS, dt);
    }

    /// A shot does not turn the chest of a body that aims a gun (`Stance::aims`).
    ///
    /// JA's shot ends with the arms out and the chest turned by 16 degrees. A body that aims is
    /// drawn in that last pose already (`Figure::raise` in the crate `game`), and its stance is
    /// laid over the turn (`stands`). While JA's torso plays the shot, the turn is JA's own and
    /// nothing is laid over it. The chest therefore went back by those 16 degrees for 0.7
    /// seconds with each shot. The elbow of a single pistol dropped, and the left arm of a pair
    /// went straight. JA's look also turns the spine by 14 degrees less for a moment after the
    /// shot, while the shot goes over into the ready pose. The turn of the shot's last frame
    /// counts until that is done.
    fn follow_shot(&mut self, skel: &Skel, now: &Now, dt: f32) {
        let own = &mut self.shot;
        let Some(stance) = now.stance else {
            *own = Shot::default();
            return;
        };
        let torso = &now.torso;
        let last = torso.first + torso.count.max(1) - 1;
        if !matches!(torso.name, "BOTH_ATTACK2" | "BOTH_ATTACK3") {
            own.over += dt;
            own.counts = (own.counts).min(smooth(SHOT_ENDS_S.1, SHOT_ENDS_S.0, own.over));
            if own.ready.is_none() || own.counts <= 0.0 {
                let shown = torso.first + (torso.through * torso.count as f32) as i32;
                own.ready = Some(shown.min(last));
                own.key = (0, 0);
            }
            return;
        }
        let Some(ready) = own.ready else {
            return;
        };
        if own.key != torso.key() {
            let [from, to] = [ready, last].map(|frame| {
                let body = skel.frame(now.player, frame);
                body.q[skel.pelvis].inverse() * body.q[skel.spine[2]]
            });
            (own.key, own.ends) = (torso.key(), to * from.inverse());
        }
        let hips = self.raw[0];
        own.turns = (hips * own.ends * hips.inverse()).normalize();
        (own.counts, own.over) = (stance.aims.clamp(0.0, 1.0), 0.0);
    }

    /// The body sinks as it lands, the further the faster it fell, and
    /// comes up again.
    fn land(&mut self, now: &Moment, dt: f32) {
        if now.grounded {
            if self.in_air {
                let hit = ((-self.fell - 1.5) * 0.52).clamp(0.0, 3.2);
                self.dip.speed += hit;
            }
            self.fell = 0.0;
        } else {
            self.fell = now.velocity.z;
        }
        self.in_air = !now.grounded;
        self.dip.swing(0.0, (0.34, 0.72), dt);
    }

    /// Where the hips go and how the pelvis and the chest are turned, over JA's body `was` (its
    /// space turned to the way the character looks). The chest leans, and the hips sink as the
    /// body lands.
    fn wanted(&self, skel: &Skel, was: &Puppet) -> (Vec3, Quat, Quat) {
        let lean = self.lean.at(self.manner) * CHEST_LEANS;
        let leans = turn(lean.y, lean.x, 0.0);
        let chest = leans * was.q[skel.spine[2]];
        let dip = self.dip.at.clamp(-0.02, 0.26);
        let hips = skel.middle(was) - Vec3::Z * dip;
        let own = &self.stance;
        let faces = |right: f32| Quat::from_rotation_z(-right.to_radians());
        let bows = Quat::from_rotation_x(-own.bows.to_radians());
        let looks = Quat::from_rotation_x(-own.looks.to_radians());
        let chest = short(chest, looks * leans * faces(own.chest) * bows, own.trunk);
        // Hips that tip forward go back, so that the body does not fall over its feet.
        let over = Vec3::new(0.0, -own.tips * TIPPED_BACK_M, hips.z - own.sinks);
        let tips = Quat::from_rotation_x(-own.tips.to_radians());
        let pelvis = short(was.q[skel.pelvis], faces(own.hips) * tips, own.stands);
        (hips.lerp(over, own.stands), pelvis, chest.normalize())
    }

    /// How much of its stance its trunk has now (0 to 1).
    pub fn in_stance(&self) -> f32 {
        self.share.at.clamp(0.0, 1.0) * self.stance.trunk.clamp(0.0, 1.0)
    }

    /// Its stance goes on toward the one that is asked for.
    fn take_stance(&mut self, wanted: Option<Stance>, fresh: bool, dt: f32) {
        let own = &mut self.stance;
        let to = wanted.unwrap_or(Stance {
            stands: 0.0,
            trunk: 0.0,
            free: (own.free.0, own.free.1, 0.0),
            ..*own
        });
        let arm_by = if fresh || dt <= 0.0 {
            1.0
        } else {
            1.0 - (-dt / FREE_ARM_S).exp()
        };
        let by = if fresh || dt <= 0.0 {
            1.0
        } else {
            1.0 - (-dt / STANCE_S).exp()
        };
        let mix = |a: &mut f32, b: f32| *a += (b - *a) * by;
        // A stance that does not show yet begins as it is asked for.
        if own.stands.max(own.trunk) < 1e-3 {
            (own.sinks, own.hips, own.chest, own.bows) = (to.sinks, to.hips, to.chest, to.bows);
            (own.looks, own.feet, own.tips) = (to.looks, to.feet, to.tips);
            (own.free.0, own.free.1) = (to.free.0, to.free.1);
            (own.loose, own.shoulder) = (to.loose, to.shoulder);
        }
        own.shoulder += (to.shoulder - own.shoulder) * by;
        for (a, b) in [
            (&mut own.stands, to.stands),
            (&mut own.trunk, to.trunk),
            (&mut own.sinks, to.sinks),
            (&mut own.hips, to.hips),
            (&mut own.tips, to.tips),
            (&mut own.chest, to.chest),
            (&mut own.bows, to.bows),
            (&mut own.looks, to.looks),
            (&mut own.free.2, to.free.2),
        ] {
            mix(a, b);
        }
        for (a, b) in own
            .feet
            .iter_mut()
            .flatten()
            .zip(to.feet.into_iter().flatten())
        {
            mix(a, b);
        }
        for (a, b) in [(&mut own.free.0, to.free.0), (&mut own.free.1, to.free.1)] {
            (a.iter_mut().zip(b)).for_each(|(a, b)| *a += (b - *a) * arm_by);
        }
        own.loose += (to.loose - own.loose) * arm_by;
    }

    /// Reads the left arm of the animation that the legs walk or run in (`Stance::loose`).
    fn follow_swing(&mut self, skel: &Skel, now: &Now, dt: f32) {
        let count = now.legs.count.max(1);
        let limb = &skel.arms[LEFT];
        // The legs play what the first bone over them that has an animation of its own plays.
        let mut bone = Some(skel.legs[LEFT].upper);
        let mut frame = None;
        while let (Some(at), None) = (bone, frame) {
            frame = now.player.frame_at(at, now.ms as f32);
            bone = skel.parent(at);
        }
        let Some(frame) = frame.filter(|_| self.stance.free.2 > 1e-3 && goes(now.legs.name)) else {
            return;
        };
        let low = frame.floor();
        let next = now.legs.first + (low as i32 + 1 - now.legs.first).rem_euclid(count);
        let [a, b] = [low as i32, next].map(|frame| skel.frame(now.player, frame));
        let body = skel.mix(&a, &b, frame - low);
        let [shoulder, elbow, hand] = [limb.upper, limb.lower, limb.end].map(|bone| body.p[bone]);
        let points = Points {
            upper: (elbow - shoulder).normalize_or(Vec3::NEG_Z),
            lower: (hand - elbow).normalize_or(Vec3::NEG_Z),
            hand: body.q[limb.end],
        };
        let key = now.legs.key();
        self.swing = Some(match self.swing {
            Some(was) if was.key == key => Swing {
                now: points,
                since: was.since + dt,
                ..was
            },
            was => Swing {
                key,
                now: points,
                from: was.map_or(points, |was| was.points()),
                since: 0.0,
            },
        });
    }

    /// The body `was` in this pose.
    pub fn apply(&self, skel: &Skel, was: &Puppet) -> Puppet {
        let share = self.share.at.clamp(0.0, 1.0);
        let mut out = skel.held(was, &self.held(skel, was, share));
        self.arms(skel, was, &mut out, share);
        self.legs(skel, was, &mut out);
        out
    }

    /// How the trunk of the body `was` is held, with `share` of the pose (0 to 1).
    fn held(&self, skel: &Skel, was: &Puppet, share: f32) -> Held {
        let [low, middle, high] = skel.spine;
        // JA's body turns after the look, which its clips do not know of.
        let looks = |bone: usize, raw: Quat| (was.q[bone] * raw.inverse()).normalize();
        let [raw_pelvis, raw_chest] = self.raw;
        let hips = self.body.hips.at + skel.middle(was) - self.raw_hips;
        let pelvis = looks(skel.pelvis, raw_pelvis) * self.body.pelvis.at;
        // A chest that JA turns for a shot is not turned by it again.
        let shot = self.shot.counts * self.stance.trunk.clamp(0.0, 1.0);
        let chest = short(looks(high, raw_chest), self.shot.turns, shot) * self.body.chest.at;
        // The hips settle with some weight as it stands. As it walks or runs they are JA's own,
        // just as the legs that hang from them are.
        let stands = self.steps.at.clamp(0.0, 1.0);
        let hips = skel.middle(was).lerp(hips, stands);
        let pelvis = short(was.q[skel.pelvis], pelvis, stands);
        let head = was.q[skel.head];
        let mix = |bone: usize, to: Quat| short(was.q[bone], to, share);
        Held {
            hips: skel.middle(was).lerp(hips, share),
            pelvis: mix(skel.pelvis, pelvis),
            spine: [
                mix(low, short(pelvis, chest, 0.34)),
                mix(middle, short(pelvis, chest, 0.70)),
                mix(high, chest),
            ],
            neck: mix(skel.neck, short(chest, head, 0.5)),
            head,
        }
    }

    fn arms(&self, skel: &Skel, was: &Puppet, out: &mut Puppet, share: f32) {
        let chest = skel.spine[2];
        let turned = (out.q[chest] * was.q[chest].inverse()).normalize();
        for side in [RIGHT, LEFT] {
            let limb = &skel.arms[side];
            let x = if side == RIGHT { 1.0 } else { -1.0 };
            let (to, hand) = (out.p[limb.end], out.q[limb.end]);
            // The shoulder goes toward a hand far from it, and to the stock of a gun.
            let reach = to - out.p[limb.upper];
            let whole = limb.lengths[0] + limb.lengths[1];
            let far = smooth(0.86, 1.10, reach.length() / whole);
            let to_stock = match side {
                RIGHT => self.stance.shoulder * self.in_stance(),
                _ => Vec3::ZERO,
            };
            skel.shrug(
                out,
                side,
                reach.normalize_or_zero() * (0.055 * far) + to_stock,
            );
            let pole = turned * skel.pole(was, limb);
            // A left hand without a gun is where its stance has it, and lies along its forearm.
            let (at, elbow, waits) = self.stance.free;
            let waits = waits * share;
            if side == RIGHT || waits <= 1e-3 {
                skel.reach_toward(was, out, limb, (to, End::Turned(hand)), pole);
                continue;
            }
            let own = |[ahead, aside, down]: [f32; 3]| Vec3::new(aside * x, ahead, -down);
            let shoulder = out.p[limb.upper];
            let to = to.lerp(shoulder + own(at), waits);
            let pole = pole.lerp(own(elbow), waits);
            skel.reach_toward(was, out, limb, (to, End::Rides(Quat::IDENTITY)), pole);
            let [root, bend, tip] = [limb.upper, limb.lower, limb.end].map(|bone| out.p[bone]);
            let mut arm = Points {
                upper: (bend - root).normalize_or(Vec3::NEG_Z),
                lower: (tip - bend).normalize_or(Vec3::NEG_Z),
                hand: short(hand, out.q[limb.end], waits),
            };
            // In a walk and a run it swings as JA has it.
            if let Some(swing) = &self.swing {
                arm = arm.toward(swing.points(), self.stance.loose * waits);
            }
            let (upper, lower) = (arm.upper * limb.lengths[0], arm.lower * limb.lengths[1]);
            let to = (shoulder + upper + lower, End::Turned(arm.hand));
            skel.reach_toward(was, out, limb, to, upper);
        }
    }

    /// The legs are JA's, which hang from JA's hips, or go on feet of their
    /// own (`steps`).
    fn legs(&self, skel: &Skel, was: &Puppet, out: &mut Puppet) {
        let share = self.share.at.clamp(0.0, 1.0) * self.steps.at.clamp(0.0, 1.0);
        if share <= 1e-3 {
            return;
        }
        for side in [RIGHT, LEFT] {
            let limb = &skel.legs[side];
            let (place, foot) = ankle(&self.soles[side], self.heels[side]);
            let place = was.p[limb.end].lerp(place, share);
            let foot = short(was.q[limb.end], foot, share);
            let x = if side == RIGHT { 1.0 } else { -1.0 };
            let toes = Quat::from_rotation_z(self.soles[side].toes.to_radians());
            let knee = toes * Vec3::new(0.18 * x, 1.0, 0.15);
            let pole = skel.pole(was, limb).lerp(knee, share);
            skel.reach_toward(was, out, limb, (place, End::Turned(foot)), pole);
        }
    }
}

/// Where JA's animation has the feet `ahead` milliseconds from now, in the
/// space of the way the character looks, and how far each heel is lifted
/// (`feet::sole`).
fn feet_of(skel: &Skel, now: &Now, ahead: f32) -> [(Sole, f32); 2] {
    let body = now.body(ahead);
    [RIGHT, LEFT].map(|side| {
        let foot = skel.legs[side].end;
        feet::sole((body.p[foot], body.q[foot]))
    })
}

/// Whether the legs stand, walk or run plainly.
fn steps(name: &str) -> bool {
    walks(name) || matches!(name, "BOTH_STAND1" | "BOTH_STAND1IDLE1" | "BOTH_STAND2")
}

/// Whether the legs crouch, jump, fall or land plainly. A trunk that has a stance with
/// a gun keeps it over them.
fn rides_on(name: &str) -> bool {
    let plain = name.strip_prefix("BOTH_").unwrap_or(name);
    [
        "CROUCH1",
        "JUMP",
        "INAIR",
        "LAND",
        "FORCEJUMP",
        "FORCEINAIR",
        "FORCELAND",
    ]
    .iter()
    .any(|what| plain.starts_with(what))
}

/// Whether the legs walk or run plainly.
fn walks(name: &str) -> bool {
    matches!(
        name,
        "BOTH_RUN1"
            | "BOTH_RUN2"
            | "BOTH_WALK1"
            | "BOTH_WALK2"
            | "BOTH_RUNBACK1"
            | "BOTH_RUNBACK2"
            | "BOTH_WALKBACK1"
            | "BOTH_WALKBACK2"
    )
}

/// Whether the legs take the body somewhere, crouched ones too.
fn goes(name: &str) -> bool {
    name.contains("WALK") || name.contains("RUN")
}
