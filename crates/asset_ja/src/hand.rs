//! The right and the left hand of a body: the fingers, the thumb and the palm, and the skin of
//! each of them. How a hand closes round a gun is in `trigger`.
//!
//! A KOTOR finger has two parts, which turn at the knuckle and at the joint. Lengths are metres.
//! Everything is worked out in the space of the hand's weapon node, along whose Z axis the grip
//! of a weapon runs.

use asset_odyssey::model::ModelIr;
use glam::{Mat3, Mat4, Quat, Vec3};

/// How far along the grip the palm is looked at from its middle.
const PALM_HALF_M: f32 = 0.05;
/// How many points of the palm are looked at, at most.
const PALM_POINTS: usize = 500;

/// One finger, or the thumb: its two nodes, the knuckle and the joint, and the
/// points of its skin.
pub(crate) struct Finger {
    pub nodes: [usize; 2],
    pub thumb: bool,
    pub knuckle: Vec3,
    pub joint: Vec3,
    /// Where its end is at rest.
    pub end: Vec3,
    /// How thick the flesh of its two parts is on the side of the palm, from the bone.
    pub thick: [f32; 2],
    /// The points that move with its first part and not with its end, and those of
    /// its end: at rest, and how much each part moves them.
    first: Vec<(Vec3, [f32; 2])>,
    last: Vec<(Vec3, [f32; 2])>,
}

pub(crate) struct Hand {
    /// The turn of the weapon node under the hand.
    pub seat: Quat,
    /// The fingers from the one beside the thumb to the little one, then the thumb.
    pub fingers: Vec<Finger>,
    pub palm: Vec<Vec3>,
    /// The way into the palm, square to the grip.
    pub into: Vec3,
}

/// The place of a node of `body` in the model at rest.
fn world(body: &ModelIr, node: usize) -> Mat4 {
    Mat4::from_cols_array_2d(&body.nodes[node].world).transpose()
}

impl Hand {
    /// The hand of `body` that holds a weapon at the node `weapon`. None for one
    /// whose fingers have not two parts each, or no mesh of their own.
    pub(crate) fn of(body: &ModelIr, weapon: &str) -> Option<Hand> {
        let seat = (body.nodes.iter()).find(|node| node.name.eq_ignore_ascii_case(weapon))?;
        let hand = seat.parent?;
        let (at, turn) = (
            Vec3::from_array(seat.translation),
            Quat::from_array(seat.rotation).normalize(),
        );
        let own = |p: Vec3| turn.inverse() * (p - at);
        let thumb = |name: &str| {
            let name = name.to_ascii_lowercase();
            (name.contains("fngr") || name.contains("thumb")).then(|| name.contains("thumb"))
        };
        let under = |parent: usize| {
            (body.nodes.iter().enumerate())
                .filter(move |(_, node)| node.parent == Some(parent))
                .filter_map(move |(index, node)| Some((index, node, thumb(&node.name)?)))
        };
        let mut fingers: Vec<Finger> = Vec::new();
        let mut names: Vec<&str> = Vec::new();
        for (base, first, thumb) in under(hand) {
            // Some bodies have a second set of the same joints that moves nothing.
            let Some((end, last, _)) = under(base).next() else {
                continue;
            };
            if names
                .iter()
                .any(|name| name.eq_ignore_ascii_case(&first.name))
            {
                continue;
            }
            names.push(&first.name);
            let from = Vec3::from_array(first.translation);
            let bone = Quat::from_array(first.rotation) * Vec3::from_array(last.translation);
            fingers.push(Finger {
                nodes: [base, end],
                thumb,
                knuckle: own(from),
                joint: own(from + bone),
                end: own(from + bone * 1.6),
                thick: [0.0; 2],
                first: Vec::new(),
                last: Vec::new(),
            });
        }
        let straight = fingers.iter().filter(|finger| !finger.thumb);
        let flat = |v: Vec3| Vec3::new(v.x, v.y, 0.0);
        let along = straight.clone().map(|f| flat(f.joint - f.knuckle));
        let along = along.sum::<Vec3>().try_normalize()?;
        let knuckles = straight.clone().map(|f| f.knuckle).sum::<Vec3>();
        let into = flat(knuckles);
        let into = (into - along * into.dot(along)).try_normalize()?;
        let base = fingers.iter().find(|finger| finger.thumb).map(|f| f.joint);
        let from_thumb = |f: &Finger| base.map_or(-f.knuckle.z, |at| f.knuckle.distance(at));
        fingers.sort_by(|a, b| {
            let order = |f: &Finger| (f.thumb, from_thumb(f));
            let (a, b) = (order(a), order(b));
            a.0.cmp(&b.0).then(a.1.total_cmp(&b.1))
        });
        let mut hand = Hand {
            seat: turn,
            fingers,
            palm: Vec::new(),
            into,
        };
        hand.skin(body, hand_node(body, weapon)?, &own);
        let whole = !hand.palm.is_empty() && (hand.fingers.iter()).all(|f| !f.last.is_empty());
        (whole && hand.fingers.len() > 2).then_some(hand)
    }

    /// Reads the skin of the hand at the node `hand` of `body` from its meshes. `own`
    /// takes a point of the hand's space to the weapon node's.
    fn skin(&mut self, body: &ModelIr, hand: usize, own: &impl Fn(Vec3) -> Vec3) {
        // Which finger's part each node is, or the hand itself. What hangs from the
        // end of a finger goes with it.
        let parts: Vec<Option<(usize, usize)>> = (0..body.nodes.len())
            .map(|node| {
                let mut at = Some(node);
                while let Some(now) = at {
                    let found = (self.fingers.iter().enumerate()).find_map(|(f, finger)| {
                        Some((f, finger.nodes.iter().position(|&n| n == now)?))
                    });
                    if found.is_some() {
                        return found;
                    }
                    at = body.nodes[now].parent;
                }
                None
            })
            .collect();
        let count = self.fingers.len();
        let to_hand = world(body, hand).inverse();
        for mesh in &body.meshes {
            let place = to_hand * world(body, mesh.node);
            // Each corner at rest, and how much of it the hand and each finger's
            // two parts move.
            let corner = |index: usize| {
                let at = mesh.positions.get(index)?;
                let mut shares = vec![[0.0f32; 2]; count];
                let mut whole = 0.0;
                let mut add = |node: usize, weight: f32| match parts[node] {
                    Some((f, part)) => shares[f][part] += weight,
                    None if node == hand => whole += weight,
                    None => {}
                };
                match &mesh.skin {
                    Some(skin) => {
                        let (slots, weights) = (
                            skin.vertex_joints.get(index)?,
                            skin.vertex_weights.get(index)?,
                        );
                        for (&slot, &weight) in slots.iter().zip(weights) {
                            if let Some(&node) = skin.joints.get(usize::from(slot)) {
                                add(node, weight);
                            }
                        }
                    }
                    // A droid's hand is made of stiff pieces.
                    None => add(mesh.node, 1.0),
                }
                let of_hand = whole + shares.iter().flatten().sum::<f32>();
                (of_hand > 0.3).then(|| {
                    (
                        own(place.transform_point3(Vec3::from_array(*at))),
                        shares,
                        whole,
                    )
                })
            };
            for corners in mesh.indices.as_chunks::<3>().0 {
                let [Some(a), Some(b), Some(c)] = corners.map(|i| corner(i as usize)) else {
                    continue;
                };
                // The corners, the middles of the sides and some points between.
                const BETWEEN: [[f32; 3]; 10] = [
                    [1.0, 0.0, 0.0],
                    [0.0, 1.0, 0.0],
                    [0.0, 0.0, 1.0],
                    [0.5, 0.5, 0.0],
                    [0.0, 0.5, 0.5],
                    [0.5, 0.0, 0.5],
                    [0.34, 0.33, 0.33],
                    [0.6, 0.2, 0.2],
                    [0.2, 0.6, 0.2],
                    [0.2, 0.2, 0.6],
                ];
                for [i, j, k] in BETWEEN {
                    let at = a.0 * i + b.0 * j + c.0 * k;
                    if a.2 * i + b.2 * j + c.2 * k > 0.7 && at.z.abs() < PALM_HALF_M {
                        self.palm.push(at);
                    }
                    for (f, finger) in self.fingers.iter_mut().enumerate() {
                        let share = [0, 1].map(|n| a.1[f][n] * i + b.1[f][n] * j + c.1[f][n] * k);
                        // The thumb's root is part of the palm.
                        let bone = finger.joint - finger.knuckle;
                        let rooted = finger.thumb
                            && (share[0] < 0.45
                                || (at - finger.knuckle).dot(bone.normalize_or_zero()) < 0.012);
                        if share[1] > 0.55 {
                            finger.last.push((at, share));
                        }
                        if share[0] > 0.25 && share[1] < 0.6 && !rooted {
                            finger.first.push((at, share));
                        }
                    }
                }
            }
        }
        let every = self.palm.len().div_ceil(PALM_POINTS).max(1);
        self.palm = self.palm.iter().copied().step_by(every).collect();
        let out = -self.into;
        for finger in &mut self.fingers {
            finger.measure(out);
        }
    }
}

/// The node of the hand of `body` that the weapon node `weapon` hangs from.
fn hand_node(body: &ModelIr, weapon: &str) -> Option<usize> {
    (body.nodes.iter())
        .find(|node| node.name.eq_ignore_ascii_case(weapon))?
        .parent
}

impl Finger {
    /// Finds where its end is, and how thick its flesh is on the side that `out`
    /// points to, out of the palm.
    fn measure(&mut self, out: Vec3) {
        let own: Vec<Vec3> = (self.last.iter())
            .filter(|(_, share)| share[1] > 0.8)
            .map(|(at, _)| *at)
            .collect();
        if !own.is_empty() {
            let middle = own.iter().sum::<Vec3>() / own.len() as f32;
            let bone = self.joint - self.knuckle;
            let way = (middle - self.joint).normalize_or(bone.normalize_or_zero());
            let long = (own.iter())
                .map(|at| (*at - self.joint).dot(way))
                .fold(0.01, f32::max);
            self.end = self.joint + way * long;
        }
        let thick = |points: &[(Vec3, [f32; 2])], part: usize, (from, to): (Vec3, Vec3)| {
            let (bone, long) = (to - from, from.distance(to).max(1e-4));
            let way = bone / long;
            let side = (out - way * out.dot(way)).normalize_or(out);
            let mut found: Vec<f32> = (points.iter())
                .filter(|(at, share)| {
                    let along = (*at - from).dot(way) / long;
                    share[part] > 0.6 && (0.25..0.9).contains(&along)
                })
                .map(|(at, _)| (*at - from).dot(side))
                .collect();
            found.sort_by(f32::total_cmp);
            let at = (found.len() as f32 * 0.9) as usize;
            (found.get(at).copied().unwrap_or(0.006)).clamp(0.002, 0.012)
        };
        self.thick = [
            thick(&self.first, 0, (self.knuckle, self.joint)),
            thick(&self.last, 1, (self.joint, self.end)),
        ];
    }

    /// How long its two parts are.
    pub(crate) fn lengths(&self) -> [f32; 2] {
        [
            self.knuckle.distance(self.joint),
            self.joint.distance(self.end),
        ]
    }

    /// The turns that take its two parts from rest to the ways `ways`, with the flesh
    /// on the side of the palm toward `sides`. At rest that side is `out`.
    pub(crate) fn turned(&self, ways: [Vec3; 2], sides: [Vec3; 2], out: Vec3) -> [Quat; 2] {
        let rest = [self.joint - self.knuckle, self.end - self.joint];
        std::array::from_fn(|part| {
            let frame = |way: Vec3, side: Vec3| {
                let way = way.normalize_or(Vec3::Y);
                let side = side - way * side.dot(way);
                let side = side.normalize_or(way.any_orthonormal_vector());
                Quat::from_mat3(&Mat3::from_cols(way, side, way.cross(side))).normalize()
            };
            (frame(ways[part], sides[part]) * frame(rest[part], out).inverse()).normalize()
        })
    }

    /// `turned` for a thumb, whose flesh does not say which side of it is which: the
    /// shortest turns to the ways `ways`.
    pub(crate) fn swung(&self, ways: [Vec3; 2]) -> [Quat; 2] {
        let rest = [self.joint - self.knuckle, self.end - self.joint];
        let [first, last] = ways.map(|way| way.normalize_or(Vec3::Y));
        let base = Quat::from_rotation_arc(rest[0].normalize_or(Vec3::Y), first);
        let carried = (base * rest[1]).normalize_or(first);
        let end = Quat::from_rotation_arc(carried, last) * base;
        [base, end.normalize()]
    }

    /// Where the point `at` of its skin is with its two parts turned. `shares` say how
    /// much each of them moves it.
    fn moved(&self, (at, [first, last]): (Vec3, [f32; 2]), turns: [Quat; 2]) -> Vec3 {
        let joint = self.knuckle + turns[0] * (self.joint - self.knuckle);
        let by_first = self.knuckle + turns[0] * (at - self.knuckle);
        let by_last = joint + turns[1] * (at - self.joint);
        at * (1.0 - first - last) + by_first * first + by_last * last
    }

    /// Where the skin of its end is with its two parts turned.
    pub(crate) fn end_skin(&self, turns: [Quat; 2]) -> impl Iterator<Item = Vec3> {
        self.last.iter().map(move |&point| self.moved(point, turns))
    }
}

impl Hand {
    /// The turns of the fingers' nodes under their parents, for the turns `turns` of each
    /// finger's two parts in the weapon node's space.
    pub(crate) fn under_parents(&self, body: &ModelIr, turns: &[[Quat; 2]]) -> Vec<(usize, Quat)> {
        (self.fingers.iter().zip(turns))
            .flat_map(|(finger, turns)| self.nodes_turned(body, finger, *turns))
            .collect()
    }

    /// The same for the one finger `finger` of it.
    pub(crate) fn nodes_turned(
        &self,
        body: &ModelIr,
        finger: &Finger,
        turns: [Quat; 2],
    ) -> [(usize, Quat); 2] {
        let rest = finger
            .nodes
            .map(|node| Quat::from_array(body.nodes[node].rotation).normalize());
        // The turns in the hand's own space.
        let [first, last] = turns.map(|turn| self.seat * turn * self.seat.inverse());
        let base = (first * rest[0]).normalize();
        let end = (last * rest[0] * rest[1]).normalize();
        let [knuckle, joint] = finger.nodes;
        [(knuckle, base), (joint, (base.inverse() * end).normalize())]
    }

    /// Points of its skin with each finger's two parts turned by `turns`.
    pub(crate) fn closed_skin(&self, turns: &[[Quat; 2]]) -> Vec<Vec3> {
        let mut skin = self.palm.clone();
        for (finger, turns) in self.fingers.iter().zip(turns) {
            for points in [&finger.first, &finger.last] {
                skin.extend(points.iter().map(|&point| finger.moved(point, *turns)));
            }
        }
        skin
    }
}
