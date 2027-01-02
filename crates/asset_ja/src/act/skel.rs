//! JA's skeleton as a puppet: a pose read as joints and turns in the space
//! of the body (`x` to its right, `y` ahead of it, `z` up from the floor,
//! metres), changed by moving the hips, the spine, the hands and the feet,
//! and written back as the bone locals of `g2::Player`.
//!
//! Every change keeps what the pose had where nothing asks for more: a pose
//! read and written back is the same pose, and a hand or a foot left alone
//! stays where it was while the body moves under it.

use fmt_ja::ghoul2::Gla;
use glam::{Mat3, Quat, Vec3};

use crate::angles::Angles;
use crate::g2::{Local, Player};
use crate::{ORIGIN_HEIGHT, UNIT};

/// The place of each side in the arrays of two: the right one first, as the
/// game counts its hands.
pub const RIGHT: usize = 0;
/// See `RIGHT`.
pub const LEFT: usize = 1;

/// A limb of two bones and what hangs from its end.
#[derive(Debug, Clone)]
pub struct Limb {
    /// The bone the limb hangs from.
    pub from: usize,
    pub upper: usize,
    pub lower: usize,
    pub end: usize,
    /// The bones that ride on the upper and on the lower bone.
    on_upper: Vec<usize>,
    on_lower: Vec<usize>,
    /// The bones that ride on the end though they hang from the lower bone
    /// (JA hangs a hand's fingers and its weapon tag from the forearm).
    on_end: Vec<usize>,
    /// The lengths of its two bones in the base pose.
    pub lengths: [f32; 2],
    /// The line its joint bends about in the base pose, for a limb held too
    /// straight to show one.
    hinge: Vec3,
}

/// The skeleton's bones by what they are.
#[derive(Debug, Clone)]
pub struct Skel {
    order: Vec<usize>,
    /// The bones of `order` that the acting looks at, without the fingers
    /// and the face.
    near: Vec<usize>,
    parent: Vec<Option<usize>>,
    base: Vec<Vec3>,
    pub root: usize,
    pub pelvis: usize,
    /// `lower_lumbar`, `upper_lumbar`, `thoracic`.
    pub spine: [usize; 3],
    pub neck: usize,
    pub head: usize,
    /// Right, left.
    pub collars: [usize; 2],
    pub arms: [Limb; 2],
    pub legs: [Limb; 2],
}

/// A pose: each bone's turn from the base pose and its joint's place, in
/// the body's space.
#[derive(Debug, Clone, Default)]
pub struct Puppet {
    pub q: Vec<Quat>,
    pub p: Vec<Vec3>,
}

impl Puppet {
    /// Turned as a whole about the up line through the body's middle.
    pub fn turned(&mut self, by: Quat) {
        for q in &mut self.q {
            *q = (by * *q).normalize();
        }
        for p in &mut self.p {
            *p = by * *p;
        }
    }
}

/// JA's space to the body's, or back. JA's model faces its −Y with its left
/// at +X, and the body's space has it face +Y with its right at +X: half a
/// turn about the up line, the same both ways.
fn flip(v: Vec3) -> Vec3 {
    Vec3::new(-v.x, -v.y, v.z)
}

fn flip_turn(q: Quat) -> Quat {
    Quat::from_xyzw(-q.x, -q.y, q.z, q.w)
}

impl Skel {
    /// `None` for a skeleton without JA's humanoid bones.
    pub fn new(gla: &Gla) -> Option<Skel> {
        let count = gla.bones.len();
        let bone = |name: &str| {
            gla.bones
                .iter()
                .position(|bone| bone.name.eq_ignore_ascii_case(name))
        };
        let parent: Vec<Option<usize>> = (gla.bones.iter())
            .map(|bone| usize::try_from(bone.parent).ok().filter(|&p| p < count))
            .collect();
        let mut order = Vec::with_capacity(count);
        let mut placed = vec![false; count];
        while order.len() < count {
            let before = order.len();
            for at in 0..count {
                if !placed[at] && parent[at].is_none_or(|p| placed[p]) {
                    placed[at] = true;
                    order.push(at);
                }
            }
            if order.len() == before {
                return None;
            }
        }
        let base: Vec<Vec3> = (gla.bones.iter())
            .map(|bone| {
                let m = &bone.base_pose;
                flip(Vec3::new(m[0][3], m[1][3], m[2][3]) * UNIT)
            })
            .collect();
        let limb = |names: [&str; 3], hand: bool| -> Option<Limb> {
            let [upper, lower, end] = [bone(names[0])?, bone(names[1])?, bone(names[2])?];
            let hangs = |from: usize| -> Vec<usize> {
                (0..count)
                    .filter(|&at| parent[at] == Some(from) && ![lower, end].contains(&at))
                    .collect()
            };
            // The forearm's own twist bone stays on it, and all else that
            // hangs from it is the hand's.
            let twist = |at: &usize| gla.bones[*at].name.to_ascii_lowercase().ends_with('x');
            let (on_lower, on_end) = if hand {
                hangs(lower).into_iter().partition(twist)
            } else {
                (hangs(lower), Vec::new())
            };
            let (first, second) = (base[lower] - base[upper], base[end] - base[lower]);
            // JA's elbows and knees are true hinges. Over every frame of its
            // skeleton file, the line a joint bends about lies still in the
            // lower bone: straight across the body, square to the bone.
            let along = second.try_normalize()?;
            let across = if hand { Vec3::X } else { Vec3::NEG_X };
            let hinge = (across - along * across.dot(along)).try_normalize()?;
            Some(Limb {
                from: parent[upper]?,
                upper,
                lower,
                end,
                on_upper: hangs(upper),
                on_lower,
                on_end,
                lengths: [first.length(), second.length()],
                hinge,
            })
        };
        let skel = Skel {
            near: Vec::new(),
            root: bone("model_root")?,
            pelvis: bone("pelvis")?,
            spine: [
                bone("lower_lumbar")?,
                bone("upper_lumbar")?,
                bone("thoracic")?,
            ],
            neck: bone("cervical")?,
            head: bone("cranium")?,
            collars: [bone("rclavical")?, bone("lclavical")?],
            arms: [
                limb(["rhumerus", "rradius", "rhand"], true)?,
                limb(["lhumerus", "lradius", "lhand"], true)?,
            ],
            legs: [
                limb(["rfemurYZ", "rtibia", "rtalus"], false)?,
                limb(["lfemurYZ", "ltibia", "ltalus"], false)?,
            ],
            order,
            parent,
            base,
        };
        Some(skel.nearing())
    }

    /// The same with the bones known that the acting looks at.
    fn nearing(mut self) -> Skel {
        let limbs = self.arms.iter().chain(&self.legs);
        let mut wanted: Vec<usize> = limbs
            .flat_map(|limb| [limb.upper, limb.lower, limb.end])
            .chain([self.root, self.pelvis, self.neck, self.head])
            .chain(self.spine)
            .chain(self.collars)
            .collect();
        let mut at = 0;
        while let Some(&bone) = wanted.get(at) {
            wanted.extend(self.parent[bone].filter(|parent| !wanted.contains(parent)));
            at += 1;
        }
        self.near = (self.order.iter().copied())
            .filter(|bone| wanted.contains(bone))
            .collect();
        self
    }

    /// The bone a bone hangs from.
    pub fn parent(&self, bone: usize) -> Option<usize> {
        self.parent[bone]
    }

    pub fn read(&self, pose: &[Local]) -> Puppet {
        self.read_of(pose, &self.order)
    }

    /// The body as `player` plays it at `ms`, but for its fingers and its
    /// face. `turns` are the bones turned over that (`super::Moment::turns`).
    pub fn plays(&self, player: &Player, ms: f32, turns: &[(usize, Angles)]) -> Puppet {
        let mut pose = player.pose_of(ms, &self.near);
        for &(bone, angles) in turns {
            player.turn(&mut pose, bone, angles);
        }
        self.read_of(&pose, &self.near)
    }

    /// The body in one frame of JA's, but for its fingers and its face.
    pub fn frame(&self, player: &Player, frame: i32) -> Puppet {
        let mut pose = vec![(Quat::IDENTITY, Vec3::ZERO); self.base.len()];
        for &bone in &self.near {
            pose[bone] = player.frame(bone, frame);
        }
        self.read_of(&pose, &self.near)
    }

    fn read_of(&self, pose: &[Local], bones: &[usize]) -> Puppet {
        let count = self.base.len();
        let floor = Vec3::Z * ORIGIN_HEIGHT;
        let mut finals: Vec<Local> = vec![(Quat::IDENTITY, Vec3::ZERO); count];
        let mut out = Puppet {
            q: vec![Quat::IDENTITY; count],
            p: vec![Vec3::ZERO; count],
        };
        for &bone in bones {
            let (q, t) = pose
                .get(bone)
                .copied()
                .unwrap_or((Quat::IDENTITY, Vec3::ZERO));
            let (q, t) = match self.parent[bone] {
                Some(parent) => {
                    let (pq, pt) = finals[parent];
                    ((pq * q).normalize(), pt + pq * t)
                }
                None => (q, t),
            };
            finals[bone] = (q, t);
            out.q[bone] = flip_turn(q);
            out.p[bone] = flip(t + q * flip(self.base[bone])) + floor;
        }
        out
    }

    pub fn write(&self, puppet: &Puppet, pose: &mut [Local]) {
        let floor = Vec3::Z * ORIGIN_HEIGHT;
        let mut finals: Vec<Local> = vec![(Quat::IDENTITY, Vec3::ZERO); self.base.len()];
        for &bone in &self.order {
            let q = flip_turn(puppet.q[bone]);
            let t = flip(puppet.p[bone] - floor) - q * flip(self.base[bone]);
            finals[bone] = (q, t);
            let Some(local) = pose.get_mut(bone) else {
                continue;
            };
            *local = match self.parent[bone] {
                Some(parent) => {
                    let (pq, pt) = finals[parent];
                    let back = pq.inverse();
                    ((back * q).normalize(), back * (t - pt))
                }
                None => (q, t),
            };
        }
    }

    /// `from` with its trunk turned as `held` says. The arms, the legs and
    /// all else ride along on the bones they hang from.
    pub fn held(&self, from: &Puppet, held: &Held) -> Puppet {
        let mut out = from.clone();
        for &bone in &self.order {
            let ride = match self.parent[bone] {
                Some(parent) => {
                    let turn = (out.q[parent] * from.q[parent].inverse()).normalize();
                    out.p[bone] = out.p[parent] + turn * (from.p[bone] - from.p[parent]);
                    (turn * from.q[bone]).normalize()
                }
                None => from.q[bone],
            };
            out.q[bone] = if bone == self.pelvis {
                held.pelvis
            } else if let Some(at) = self.spine.iter().position(|&s| s == bone) {
                held.spine[at]
            } else if bone == self.neck {
                held.neck
            } else if bone == self.head {
                held.head
            } else {
                ride
            };
            if bone == self.pelvis {
                // The hips' middle goes where it is asked to.
                let middle = self.middle(from);
                let turn = (out.q[bone] * from.q[bone].inverse()).normalize();
                out.p[bone] = held.hips + turn * (from.p[bone] - middle);
            }
        }
        out
    }

    /// The middle of the hips.
    pub fn middle(&self, puppet: &Puppet) -> Vec3 {
        (puppet.p[self.legs[0].upper] + puppet.p[self.legs[1].upper]) / 2.0
    }

    /// Bends `limb` of `to` so its end goes to `end` turned `turn`, the
    /// limb's bones keeping the twist they have in `from`, the pose that
    /// `to` was made from. The joint bends the way it does in `from`,
    /// carried round with the limb's line and swung about it by `swivel`
    /// (radians). An end out of reach stops short on the way there.
    pub fn reach(
        &self,
        from: &Puppet,
        to: &mut Puppet,
        limb: &Limb,
        (end, turn): (Vec3, End),
        swivel: f32,
    ) {
        let old = [limb.upper, limb.lower, limb.end].map(|bone| from.p[bone]);
        let pole = self.pole(from, limb);
        let start = to.p[limb.upper];
        let line = (end - start).normalize_or(old[2] - old[0]);
        let carried =
            Quat::from_rotation_arc((old[2] - old[0]).normalize_or(line), line.normalize()) * pole;
        let carried = Quat::from_axis_angle(line.normalize(), swivel) * carried;
        self.reach_toward(from, to, limb, (end, turn), carried);
    }

    /// The way `limb`'s joint stands off the line from its start to its end
    /// in `puppet`, square to that line.
    pub fn pole(&self, puppet: &Puppet, limb: &Limb) -> Vec3 {
        let line = (puppet.p[limb.end] - puppet.p[limb.upper]).normalize_or(Vec3::NEG_Z);
        line.cross(self.hinge(puppet, limb)).normalize_or(Vec3::Y)
    }

    /// The line `limb`'s joint bends about in `puppet`: from its two bones
    /// where it bends enough to tell, else from its lower bone's own turn.
    fn hinge(&self, puppet: &Puppet, limb: &Limb) -> Vec3 {
        let [a, b, c] = [limb.upper, limb.lower, limb.end].map(|bone| puppet.p[bone]);
        let (upper, lower) = ((b - a).normalize_or_zero(), (c - b).normalize_or_zero());
        let cross = upper.cross(lower);
        let own = puppet.q[limb.lower] * limb.hinge;
        let own = (own - lower * own.dot(lower)).normalize_or(limb.hinge);
        let share = smooth(0.04, 0.18, cross.length());
        let cross = cross.normalize_or_zero();
        // A joint bent the wrong way by a hair keeps its own side.
        let share = if cross.dot(own) < -0.2 && share < 1.0 {
            0.0
        } else {
            share
        };
        own.lerp(cross, share).normalize_or(own)
    }

    /// `reach` with the way the joint points given (`pole`, any vector off
    /// the limb's line).
    pub fn reach_toward(
        &self,
        from: &Puppet,
        to: &mut Puppet,
        limb: &Limb,
        (end, turn): (Vec3, End),
        pole: Vec3,
    ) {
        let old = [limb.upper, limb.lower, limb.end].map(|bone| from.p[bone]);
        let (long, short) = (old[1].distance(old[0]), old[2].distance(old[1]));
        let start = to.p[limb.upper];
        let whole = long + short;
        let was = old[2].distance(old[0]);
        // The last few centimetres of a reach come on softly, so a limb
        // never snaps straight. A pose already straighter keeps its own.
        let soft = (whole * 0.97).max(was.min(whole * 0.9995));
        let room = (whole * 0.9995 - soft).max(1e-4);
        let away = end - start;
        let far = away.length();
        let d = if far > soft {
            soft + room * (1.0 - (-(far - soft) / room).exp())
        } else {
            far
        }
        .max((long - short).abs() + 0.02);
        let line = away.normalize_or(Vec3::NEG_Z);
        let side = (pole - line * pole.dot(line))
            .try_normalize()
            .unwrap_or_else(|| {
                let any = self.pole(from, limb);
                (any - line * any.dot(line)).normalize_or(line.any_orthonormal_vector())
            });
        let cos = ((long * long + d * d - short * short) / (2.0 * long * d)).clamp(-1.0, 1.0);
        let joint = start + long * (line * cos + side * (1.0 - cos * cos).max(0.0).sqrt());
        let tip = start + line * d;
        let hinge = side.cross(line);
        let was_hinge = self.hinge(from, limb);
        let upper = turned((old[1] - old[0], was_hinge), (joint - start, hinge));
        let lower = turned((old[2] - old[1], was_hinge), (tip - joint, hinge));
        let ride = |to: &mut Puppet, bones: &[usize], (hub, change): (usize, Quat), place: Vec3| {
            for &bone in bones {
                to.q[bone] = (change * from.q[bone]).normalize();
                to.p[bone] = place + change * (from.p[bone] - from.p[hub]);
            }
        };
        ride(to, &[limb.upper], (limb.upper, upper), start);
        ride(to, &limb.on_upper, (limb.upper, upper), start);
        ride(to, &[limb.lower], (limb.lower, lower), joint);
        ride(to, &limb.on_lower, (limb.lower, lower), joint);
        let hand = match turn {
            End::Turned(turn) => (turn * from.q[limb.end].inverse()).normalize(),
            End::Rides(own) => (lower * own).normalize(),
        };
        ride(to, &[limb.end], (limb.end, hand), tip);
        ride(to, &limb.on_end, (limb.end, hand), tip);
    }

    /// Moves the shoulder of side `side` by `by` and turns its collar bone
    /// to it. The arm hangs from the chest, so it is solved after.
    pub fn shrug(&self, to: &mut Puppet, side: usize, by: Vec3) {
        let (collar, upper) = (self.collars[side], self.arms[side].upper);
        let (from, old) = (to.p[collar], to.p[upper]);
        let new = old + by;
        let turn = Quat::from_rotation_arc(
            (old - from).normalize_or(Vec3::X),
            (new - from).normalize_or(Vec3::X),
        );
        to.q[collar] = (turn * to.q[collar]).normalize();
        to.p[upper] = new;
    }

    /// `a` mixed toward `b` by `t`: the hips and the ends of the limbs go
    /// straight from the one's place to the other's, and the joints between
    /// bend to them.
    pub fn mix(&self, a: &Puppet, b: &Puppet, t: f32) -> Puppet {
        if t <= 0.0 {
            return a.clone();
        }
        if t >= 1.0 {
            return b.clone();
        }
        let mut out = a.clone();
        for &bone in &self.order {
            out.q[bone] = short(a.q[bone], b.q[bone], t);
        }
        // Joints from the root out, each a rigid step from its parent.
        for &bone in &self.order {
            out.p[bone] = match self.parent[bone] {
                Some(parent) if bone != self.pelvis => {
                    let step = |p: &Puppet| p.q[parent].inverse() * (p.p[bone] - p.p[parent]);
                    out.p[parent] + out.q[parent] * step(a).lerp(step(b), t)
                }
                _ => a.p[bone].lerp(b.p[bone], t),
            };
        }
        let base = out.clone();
        for limb in self.arms.iter().chain(&self.legs) {
            let end = a.p[limb.end].lerp(b.p[limb.end], t);
            let pole = self
                .pole(a, limb)
                .lerp(self.pole(b, limb), t)
                .try_normalize()
                .unwrap_or_else(|| self.pole(&base, limb));
            let turn = End::Turned(base.q[limb.end]);
            self.reach_toward(&base, &mut out, limb, (end, turn), pole);
        }
        out
    }
}

/// How the hand or the foot at the end of a limb is turned.
#[derive(Debug, Clone, Copy)]
pub enum End {
    /// This way in the body's space (its turn from the base pose).
    Turned(Quat),
    /// Along with the forearm or the shin, turned by this much of its own
    /// first (in the base pose's axes).
    Rides(Quat),
}

/// A trunk held a certain way (`Skel::held`): the place of the hips' middle,
/// and each bone's whole turn from the base pose.
#[derive(Debug, Clone, Copy)]
pub struct Held {
    pub hips: Vec3,
    pub pelvis: Quat,
    pub spine: [Quat; 3],
    pub neck: Quat,
    pub head: Quat,
}

/// The turn that takes a bone's line and hinge onto another's.
fn turned(from: (Vec3, Vec3), to: (Vec3, Vec3)) -> Quat {
    let frame = |(along, hinge): (Vec3, Vec3)| {
        let along = along.normalize_or(Vec3::NEG_Z);
        let side = (hinge - along * hinge.dot(along)).normalize_or(along.any_orthonormal_vector());
        Quat::from_mat3(&Mat3::from_cols(along, side, along.cross(side))).normalize()
    };
    (frame(to) * frame(from).inverse()).normalize()
}

/// `a` turned toward `b` by `t`, the short way round.
pub fn short(a: Quat, b: Quat, t: f32) -> Quat {
    let b = if a.dot(b) < 0.0 { -b } else { b };
    a.slerp(b, t).normalize()
}

/// 0 at `from`, 1 at `to`, with no jolt at either end. `from` may be the
/// larger.
pub fn smooth(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
