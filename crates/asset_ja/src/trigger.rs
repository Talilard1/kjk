//! A hand closed round the grip of a gun, with its first finger on the trigger.
//!
//! KOTOR hangs a gun at the weapon node of a hand. The hand itself keeps the open
//! fingers of the body's standing pose, or the one fist that KOTOR made for all
//! pistols. Neither knows where the trigger of a gun is. The open fingers stand out
//! past the front of the grip, and the first finger lies on the side of the gun above
//! the trigger guard.
//!
//! Here the hand is closed on the gun by the shapes of both ([`hold`]). The side of
//! the gun is read from its model first ([`Stock`]): the grip with its front and its
//! back, the underside of the gun over it, and the hole of the trigger guard between
//! them. KOTOR's models have no trigger, so the finger goes where it would hang, in
//! the hole just ahead of the grip.
//!
//! - The first finger lies along the side of the gun, and its second part goes through
//!   the trigger guard.
//! - The other three close round the front of the grip under the guard. They lie side
//!   by side, and their ends reach round to its far side.
//! - The thumb goes round the back of the grip and lies along the far side of the gun.
//! - The gun lies a little higher and further ahead in the hand than KOTOR hangs it,
//!   where that brings the fingers round the grip and under the guard
//!   (`Hold::seat`). Its muzzle stays where the arm is told to hold it, so it is the
//!   hand that comes lower on the gun.
//!
//! The other hand under a long gun is closed on it the same way ([`under`]). The palm
//! lies against the underside of the gun, and each finger goes up round its far side.
//!
//! The other hand on a pistol is held as a trained shooter holds it ([`beside`]). Its palm
//! fills the side of the grip that the first hand leaves open. Its fingers go over the
//! fingers of the first hand, the highest one right under the trigger guard, and its thumb
//! points ahead along the side of the pistol, under the thumb of the first hand.
//!
//! It is one rule for every body and every gun. A left hand is the mirror of a right
//! one. No gun and no body has numbers of its own.
//!
//! Lengths are metres. Everything is worked out in the space of the hand's weapon node,
//! which is the gun's own space.

use asset_odyssey::model::ModelIr;
use glam::{Mat3, Mat4, Quat, Vec2, Vec3};

mod hand;
use hand::{Finger, Hand};

/// The side view of a gun is read in cells this wide, from the first number to the
/// second ahead along the barrel and up from the grip.
const CELL_M: f32 = 0.002;
const AHEAD_M: (f32, f32) = (-0.13, 0.17);
const UP_M: (f32, f32) = (-0.15, 0.13);
/// How far ahead of the line of the grip's front the gun must be solid to be more than
/// the grip there: the trigger guard, or the gun over it.
const JOINS_M: f32 = 0.012;
/// The least height of the hole of a trigger guard.
const HOLE_LEAST_M: f32 = 0.011;
/// How far under the gun the trigger finger is, and how far over the guard at least.
const UNDER_M: f32 = 0.013;
const OVER_GUARD_M: f32 = 0.008;
/// How far ahead of the grip the trigger finger passes: this share of the way through
/// the guard, within these bounds.
const THROUGH: f32 = 0.42;
const THROUGH_M: (f32, f32) = (0.012, 0.019);
/// How far a finger is from the middle of its neighbour on the grip, as a share of how
/// far apart their knuckles are.
const BESIDE: f32 = 0.88;
/// How far apart the middle joints and the ends of the three lower fingers are at most on the
/// grip of a long gun (metres). With the knuckles' spacing gaps showed between them, and a
/// woman's fingers looked like a claw. Pistols are held as before.
const LONG_BESIDE_M: [f32; 2] = [0.015, 0.012];
/// A gun is a long one if it reaches further ahead of its grip than this (metres). The longest
/// pistol reaches 38 cm, and the shortest long gun 56 cm.
const LONG_AHEAD_M: f32 = 0.42;
/// How much of the flesh of a finger is pressed flat on the grip.
const PRESSED_M: f32 = 0.004;
/// Where the gun may lie in the hand from where KOTOR hangs it, ahead and up (the
/// least, the step, how many). It is looked for in these steps, and then in finer ones
/// about the best of them.
const SEAT_AHEAD: (f32, f32, usize) = (-0.026, 0.007, 10);
const SEAT_UP: (f32, f32, usize) = (-0.015, 0.007, 9);
const SEAT_FINER: [f32; 2] = [0.0035, 0.00175];
/// How far a finger's second part bends against its first at most (degrees).
const BENDS_MOST: f32 = 104.0;

/// How a hand holds a gun.
#[derive(Debug, Clone, PartialEq)]
pub struct Hold {
    /// The turns of the fingers' nodes under their parents.
    pub fingers: Vec<(usize, Quat)>,
    /// How far the gun lies from where KOTOR hangs it, in the space of the weapon node.
    pub seat: Vec3,
    /// The same in the space of the hand's bone.
    pub in_hand: Vec3,
    /// How far the middle of the first finger is from the trigger.
    pub off_trigger: f32,
    /// For the other three fingers: how far the middle joint stands ahead of the front
    /// of the grip (under 0 where the finger is too short to go round it), and how far
    /// the end stands out to the far side of the grip.
    pub ahead: [f32; 3],
    pub aside: [f32; 3],
    /// Points of the closed hand's skin, in the gun's own space.
    pub skin: Vec<Vec3>,
}

/// The shape of a gun as a hand holds it, seen from the side.
#[derive(Debug, Clone)]
pub struct Stock {
    barrel: Vec3,
    up: Vec3,
    /// To the gun's right.
    side: Vec3,
    /// How far the gun reaches to its left and to its right in each cell.
    cells: Vec<Option<(f32, f32)>>,
    /// For each row of cells: the back and the front of the grip.
    grip: Vec<Option<(f32, f32)>>,
    /// The front of the grip as a line: where it is at the height 0, and how much
    /// further ahead it is for each metre up.
    front: (f32, f32),
    /// Where the trigger finger passes: ahead and up.
    trigger: Vec2,
    /// The height that the other fingers have to stay under.
    under: f32,
    /// Points of its skin where the hands hold it: ahead, to its right and up.
    skin: Vec<Vec3>,
    /// How large the gun is, as a share of its model's size (`Stock::scaled`).
    scale: f32,
}

fn columns() -> usize {
    ((AHEAD_M.1 - AHEAD_M.0) / CELL_M) as usize
}

fn rows() -> usize {
    ((UP_M.1 - UP_M.0) / CELL_M) as usize
}

fn row_of(up: f32) -> Option<usize> {
    let row = ((up - UP_M.0) / CELL_M).floor();
    (row >= 0.0 && (row as usize) < rows()).then_some(row as usize)
}

fn column_of(ahead: f32) -> Option<usize> {
    let column = ((ahead - AHEAD_M.0) / CELL_M).floor();
    (column >= 0.0 && (column as usize) < columns()).then_some(column as usize)
}

fn height(row: usize) -> f32 {
    UP_M.0 + (row as f32 + 0.5) * CELL_M
}

fn reach(column: usize) -> f32 {
    AHEAD_M.0 + (column as f32 + 0.5) * CELL_M
}

impl Stock {
    /// Reads the shape of `gun`, whose barrel runs along `barrel` with `up` its up.
    /// None for a gun without a grip where KOTOR's hands hold it.
    pub fn of(gun: &ModelIr, barrel: Vec3, up: Vec3) -> Option<Stock> {
        let side = barrel.cross(up);
        let (cells, skin) = seen_from_the_side(gun, [barrel, up, side]);
        let columns = columns();
        let solid = |row: usize, column: usize| cells[row * columns + column].is_some();
        // The solid cells of a row that touch `near`, or are the nearest to it.
        let run = |row: usize, near: (usize, usize)| {
            let mut best: Option<(usize, usize, usize)> = None;
            let mut column = 0;
            while column < columns {
                if !solid(row, column) {
                    column += 1;
                    continue;
                }
                let from = column;
                while column < columns && solid(row, column) {
                    column += 1;
                }
                let to = column - 1;
                let off = from.saturating_sub(near.1).max(near.0.saturating_sub(to));
                if best.is_none_or(|(least, ..)| off < least) {
                    best = Some((off, from, to));
                }
            }
            best.filter(|(off, ..)| *off < 6)
                .map(|(_, from, to)| (from, to))
        };
        let middle = column_of(0.0)?;
        let start = (0..12)
            .filter_map(|step| row_of(-0.012 - 0.002 * step as f32))
            .find_map(|row| Some((row, run(row, (middle, middle))?)))?;
        let mut grip: Vec<Option<(f32, f32)>> = vec![None; rows()];
        let ends =
            |(from, to): (usize, usize)| (reach(from) - CELL_M / 2.0, reach(to) + CELL_M / 2.0);
        grip[start.0] = Some(ends(start.1));
        let mut last = start.1;
        for row in (0..start.0).rev() {
            let Some(found) = run(row, last) else { break };
            grip[row] = Some(ends(found));
            last = found;
        }
        let mut last = start.1;
        for (row, grip) in grip.iter_mut().enumerate().skip(start.0 + 1) {
            let Some(found) = run(row, last) else { break };
            *grip = Some(ends(found));
            // Over the grip a run is as long as the gun. The grip under it says where
            // to look on.
            if found.1 - found.0 < last.1 - last.0 + 8 {
                last = found;
            }
        }
        let front = front_line(&grip)?;
        let line = |up: f32| front.0 + front.1 * up;
        let joins =
            |row: usize| grip[row].is_some_and(|(_, front)| front > line(height(row)) + JOINS_M);
        // The hole of the guard ends under the gun, over the highest row where there is
        // nothing ahead of the grip.
        let from = row_of(-0.02)?;
        let to = row_of(0.10)?;
        let highest = (from..to)
            .rev()
            .find(|&row| grip[row].is_some() && !joins(row));
        let top = highest.map_or(0.03, |row| height(row) + CELL_M / 2.0);
        // Under it may be the guard.
        let guard = highest.and_then(|highest| {
            let over = (from..highest).rev().find(|&row| joins(row))?;
            let under = (0..over).rev().find(|&row| !joins(row))?;
            Some((height(under) + CELL_M / 2.0, height(over) + CELL_M / 2.0))
        });
        let guard = guard.filter(|(_, over)| top - over > HOLE_LEAST_M);
        let at = match guard {
            Some((_, over)) if top - over < UNDER_M + OVER_GUARD_M => (top + over) / 2.0,
            _ => top - UNDER_M,
        };
        let row = row_of(at)?;
        let strap = grip[row].map_or(line(at), |(_, front)| front.min(line(at) + JOINS_M));
        let ahead = (column_of(strap + 0.005)?..columns).find(|&column| solid(row, column));
        let hole = ahead.map_or(0.07, |column| reach(column) - strap).min(0.07);
        let through = (hole * THROUGH).clamp(THROUGH_M.0, THROUGH_M.1);
        let through = through.min((hole - 0.007).max(hole / 2.0));
        let under = guard.map_or(at - 0.008, |(under, _)| under.min(at - 0.008));
        Some(Stock {
            barrel,
            up,
            side,
            grip,
            front,
            trigger: Vec2::new(strap + through, at),
            under,
            scale: 1.0,
            cells,
            skin,
        })
    }

    /// The same gun drawn `scale` times as large about its origin.
    pub fn scaled(&self, scale: f32) -> Stock {
        Stock {
            scale,
            ..self.clone()
        }
    }

    /// Where the trigger finger passes through the guard, in the gun's own space.
    pub fn trigger(&self) -> Vec3 {
        let at = self.pulled();
        let (left, right) = self.wide((at.x - 0.02, at.x), at.y);
        self.barrel * at.x + self.up * at.y + self.side * (left + right) / 2.0
    }

    /// Where the trigger finger passes, ahead and up.
    fn pulled(&self) -> Vec2 {
        self.trigger * self.scale
    }

    /// The front of the grip at the height `up`.
    fn front(&self, up: f32) -> f32 {
        self.front_of(up / self.scale) * self.scale
    }

    fn front_of(&self, up: f32) -> f32 {
        let line = self.front.0 + self.front.1 * up;
        let own = row_of(up).and_then(|row| self.grip[row]);
        own.map_or(line, |(_, front)| front.min(line + 0.004).max(line - 0.012))
    }

    /// The back of the grip at the height `up`.
    fn back(&self, up: f32) -> f32 {
        let up = up / self.scale;
        let own = row_of(up).and_then(|row| self.grip[row]);
        own.map_or(self.front_of(up) - 0.05, |(back, _)| back) * self.scale
    }

    /// How far the gun reaches to its left and to its right between the places `from` and
    /// `to` ahead, within a finger's width of the height `up`.
    fn wide(&self, (from, to): (f32, f32), up: f32) -> (f32, f32) {
        let (from, to, up) = (from / self.scale, to / self.scale, up / self.scale);
        let mut wide = (f32::MAX, f32::MIN);
        let columns = columns();
        for step in -3i32..=3 {
            let Some(row) = row_of(up + step as f32 * CELL_M) else {
                continue;
            };
            let first = column_of(from.max(AHEAD_M.0 + CELL_M)).unwrap_or(0);
            let last = column_of(to.min(AHEAD_M.1 - CELL_M)).unwrap_or(columns - 1);
            for column in first..=last.max(first) {
                if let Some((left, right)) = self.cells[row * columns + column] {
                    wide = (wide.0.min(left), wide.1.max(right));
                }
            }
        }
        let (left, right) = if wide.0 > wide.1 {
            (-0.012, 0.012)
        } else {
            wide
        };
        (left * self.scale, right * self.scale)
    }
}

/// How far the end of the trigger finger passes the far side of the gun at most (metres).
const PASSES_M: f32 = 0.004;

/// How far apart the points of a gun's skin are kept (metres), and from where to where
/// ahead of the grip (`Stock::skin`).
const SKIN_STEP_M: f32 = 0.006;
const SKIN_AHEAD_M: (f32, f32) = (-0.10, 0.46);

/// How far `gun` reaches to both sides in each cell of its side view, and points of its
/// skin (`Stock::skin`).
fn seen_from_the_side(
    gun: &ModelIr,
    [barrel, up, side]: [Vec3; 3],
) -> (Vec<Option<(f32, f32)>>, Vec<Vec3>) {
    let (columns, rows) = (columns(), rows());
    let mut cells: Vec<Option<(f32, f32)>> = vec![None; columns * rows];
    let mut skin = std::collections::BTreeSet::new();
    let mut mark = |at: Vec3| {
        if (SKIN_AHEAD_M.0..SKIN_AHEAD_M.1).contains(&at.x) {
            let cell = [at.x, at.z, at.y].map(|v| (v / SKIN_STEP_M).round() as i32);
            skin.insert(cell);
        }
        let (Some(row), Some(column)) = (row_of(at.y), column_of(at.x)) else {
            return;
        };
        let cell = &mut cells[row * columns + column];
        let (left, right) = cell.unwrap_or((at.z, at.z));
        *cell = Some((left.min(at.z), right.max(at.z)));
    };
    for mesh in gun.meshes.iter().filter(|mesh| mesh.alpha > 0.5) {
        let place = Mat4::from_cols_array_2d(&gun.nodes[mesh.node].world).transpose();
        let corner = |i: u32| {
            let at = place.transform_point3(Vec3::from_array(*mesh.positions.get(i as usize)?));
            Some(Vec3::new(at.dot(barrel), at.dot(up), at.dot(side)))
        };
        for corners in mesh.indices.as_chunks::<3>().0 {
            let [Some(a), Some(b), Some(c)] = corners.map(corner) else {
                continue;
            };
            // Points on the triangle no further apart than a cell is wide, along lines from
            // the corner across from its shortest side.
            let [ab, bc, ca] = [a.distance(b), b.distance(c), c.distance(a)];
            let (a, b, c) = if ab <= bc.min(ca) {
                (c, a, b)
            } else if bc <= ca {
                (a, b, c)
            } else {
                (b, c, a)
            };
            let step = CELL_M * 0.8;
            let along = (a.distance(b).max(a.distance(c)) / step)
                .ceil()
                .clamp(1.0, 800.0) as usize;
            for i in 0..=along {
                let i = i as f32 / along as f32;
                let (from, to) = (a.lerp(b, i), a.lerp(c, i));
                let across = (from.distance(to) / step).ceil().clamp(1.0, 800.0) as usize;
                for j in 0..=across {
                    mark(from.lerp(to, j as f32 / across as f32));
                }
            }
        }
    }
    let point = |cell: [i32; 3]| Vec3::from_array(cell.map(|v| v as f32 * SKIN_STEP_M));
    (cells, skin.into_iter().map(point).collect())
}

/// The line that the front of the grip runs along, from the rows under the trigger
/// guard: where it is at the height 0, and how much further ahead for each metre up.
fn front_line(grip: &[Option<(f32, f32)>]) -> Option<(f32, f32)> {
    let lowest = grip.iter().position(Option::is_some)?;
    let known: Vec<(f32, f32)> = (lowest..row_of(0.012)?)
        .filter_map(|row| Some((height(row), grip[row]?.1)))
        .filter(|(up, _)| *up > height(lowest) + 0.012)
        .collect();
    let mut slopes = Vec::new();
    for (index, a) in known.iter().enumerate() {
        for b in &known[index + 1..] {
            if b.0 - a.0 > 0.011 {
                slopes.push((b.1 - a.1) / (b.0 - a.0));
            }
        }
    }
    let middle = |values: &mut Vec<f32>| {
        values.sort_by(f32::total_cmp);
        values.get(values.len() / 2).copied()
    };
    let slope = middle(&mut slopes).unwrap_or(0.4).clamp(-0.3, 1.0);
    let mut starts: Vec<f32> = known.iter().map(|(up, front)| front - slope * up).collect();
    Some((middle(&mut starts)?, slope))
}

/// A hand and a gun as they are looked at together: ahead along the barrel, up, and out
/// of the palm toward the far side of the gun.
struct Both<'a> {
    hand: &'a Hand,
    stock: &'a Stock,
    /// The way out of the palm.
    out: Vec3,
    /// 1 for a right hand, whose palm faces to the gun's left, and -1 for a left one.
    sign: f32,
}

/// Where the hand's fingers go on a gun that lies at a place in the hand.
struct Laid {
    ways: Vec<[Vec3; 2]>,
    sides: Vec<[Vec3; 2]>,
    badness: f32,
    off_trigger: f32,
    ahead: [f32; 3],
    aside: [f32; 3],
}

fn over(value: f32, most: f32) -> f32 {
    (value - most).max(0.0)
}

impl Both<'_> {
    /// A point of the hand as (ahead, out, up).
    fn seen(&self, at: Vec3) -> Vec3 {
        Vec3::new(
            at.dot(self.stock.barrel),
            at.dot(self.out),
            at.dot(self.stock.up),
        )
    }

    fn back(&self, seen: Vec3) -> Vec3 {
        self.stock.barrel * seen.x + self.out * seen.y + self.stock.up * seen.z
    }

    /// The near and the far side of the gun, seen from the palm, between two places
    /// ahead at a height (all in the gun's own space).
    fn sides(&self, ahead: (f32, f32), up: f32) -> (f32, f32) {
        let (left, right) = self.stock.wide(ahead, up);
        if self.sign > 0.0 {
            (-right, -left)
        } else {
            (left, right)
        }
    }

    /// Lays the fingers on the gun, which lies `seat` (ahead, up) from where KOTOR hangs
    /// it. `near`: how far apart the middle joints and the ends of the lower fingers are at most.
    fn laid(&self, seat: Vec2, near: Option<[f32; 2]>) -> Laid {
        let mut laid = Laid {
            ways: Vec::new(),
            sides: Vec::new(),
            badness: 8.0 * seat.length(),
            off_trigger: 0.0,
            ahead: [0.0; 3],
            aside: [0.0; 3],
        };
        let straight: Vec<&Finger> = self.hand.fingers.iter().filter(|f| !f.thumb).collect();
        self.pull(straight[0], seat, &mut laid);
        // Under the guard, side by side.
        let knuckles: Vec<f32> = straight.iter().map(|f| self.seen(f.knuckle).z).collect();
        let apart =
            (knuckles[1] - knuckles[knuckles.len() - 1]) / (knuckles.len() - 2).max(1) as f32;
        let apart = apart.clamp(0.012, 0.026) * BESIDE;
        let apart = near.map_or(apart, |[joints, _]| apart.min(joints));
        let highest = self.stock.under * self.stock.scale + seat.y - apart * 0.5;
        let natural = knuckles[1..].iter().sum::<f32>() / (knuckles.len() - 1) as f32
            + apart * (knuckles.len() - 2) as f32 / 2.0;
        let top = highest.min(natural);
        let middle = top - apart * (knuckles.len() - 2) as f32 / 2.0;
        for (index, finger) in straight.iter().enumerate().skip(1) {
            let at = top - apart * (index - 1) as f32;
            // The ends come nearer to the middle one of them than the joints are.
            let end_rises = near.map(|[joints, ends]| (middle - at) * (1.0 - ends / joints));
            self.close(finger, (index - 1, at, end_rises), seat, &mut laid);
        }
        if let Some(thumb) = self.hand.fingers.iter().find(|f| f.thumb) {
            self.thumb(thumb, seat, &mut laid);
        }
        laid
    }

    /// The first finger, along the side of the gun and through the trigger guard.
    fn pull(&self, finger: &Finger, seat: Vec2, laid: &mut Laid) {
        let from = self.seen(finger.knuckle);
        let [first, last] = finger.lengths();
        let Vec2 { x: ahead, y: up } = self.stock.pulled();
        let (near, far) = self.sides((ahead - 0.03, ahead - 0.008), up);
        let trigger = Vec3::new(ahead + seat.x, (near + far) / 2.0, up + seat.y);
        // The second part passes the trigger with its pad. The way it goes there is the
        // one that leaves the first part as long as it is.
        // The end of the finger does not stand out on the far side of the gun.
        let pad = (last * 0.58).max(last - (far - near) / 2.0 - PASSES_M);
        let rise = trigger.z - from.z;
        let mut best = (f32::MAX, Vec3::ZERO, Vec3::ZERO);
        for step in 0..=36 {
            let turn = (62.0 + 3.0 * step as f32).to_radians();
            let level = Vec3::new(turn.cos(), turn.sin(), 0.0);
            let way = (level + Vec3::Z * (rise * 0.25 / last).clamp(-0.3, 0.3)).normalize();
            let joint = trigger - way * pad;
            let off = (joint.distance(from) - first).abs();
            // The first part lies beside the gun, not in it.
            let at = joint.x - seat.x;
            let (beside, _) = self.sides((at - 0.02, at + 0.004), joint.z - seat.y);
            let inside = over(joint.y, beside.max(near) - finger.thick[0] + PRESSED_M);
            let bent = (turn.to_degrees() - 112.0).abs();
            let bad = off * 160.0 + inside * 60.0 + bent * 0.006;
            if bad < best.0 {
                best = (bad, joint, way);
            }
        }
        let way = (best.1 - from).normalize_or(Vec3::X);
        let joint = from + way * first;
        let to = trigger - joint;
        let second = to.normalize_or(best.2);
        laid.off_trigger = over(to.length(), last);
        laid.badness += best.0
            + 60.0 * laid.off_trigger
            + 0.05 * over((rise / first).abs().min(1.0).asin().to_degrees(), 12.0);
        let ways = [way, second];
        // Its flesh is toward the gun, and then toward the trigger.
        laid.push(self, ways, [Vec3::Y, Vec3::NEG_X]);
    }

    /// One of the other fingers, round the front of the grip at the height `at`. Its second
    /// part rises by `end_rises`, or goes on a little as the first part did.
    fn close(
        &self,
        finger: &Finger,
        (index, at, end_rises): (usize, f32, Option<f32>),
        seat: Vec2,
        laid: &mut Laid,
    ) {
        let from = self.seen(finger.knuckle);
        let [first, last] = finger.lengths();
        let rises = [
            (at - from.z).clamp(-0.85 * first, 0.6 * first),
            end_rises.unwrap_or((at - from.z).clamp(-0.02, 0.02) * 0.15),
        ];
        let level = |long: f32, rise: f32| (long * long - rise * rise).max(1e-6).sqrt();
        let lengths = [level(first, rises[0]), level(last, rises[1])];
        let up = from.z + rises[0] - seat.y;
        let front = self.stock.front(up);
        let (near, far) = self.sides((front - 0.02, front), up);
        let front = front + seat.x;
        let from = Vec2::new(from.x, from.y);
        // The first part passes the near edge of the front, and the second the far one.
        let edge = Vec2::new(front, near) - from;
        let thick = finger.thick.map(|thick| thick - PRESSED_M);
        let lean = (thick[0] / edge.length().max(1e-3)).clamp(-1.0, 1.0).asin();
        let mut way = edge.to_angle() - lean;
        let mut joint = from + Vec2::from_angle(way) * lengths[0];
        let ahead = joint.x - front;
        // One that is too short to pass it lies along the side of the grip.
        if ahead < thick[0] {
            let side = near - thick[0] - from.y;
            way = (side / lengths[0]).clamp(-0.5, 0.9).asin();
            joint = from + Vec2::from_angle(way) * lengths[0];
        }
        // The second part goes across the front and round the far edge. One that starts
        // beside the grip only goes round the near edge.
        let short = joint.x < front + thick[0] - 1e-4;
        let to = Vec2::new(front, if short { near } else { far }) - joint;
        let mut toward = to.to_angle();
        if toward < way {
            toward += std::f32::consts::TAU;
        }
        let mut turn = toward;
        let mut aside = 0.0;
        // As near to the front as it goes, and nearer where its end would stand out to
        // the far side.
        for step in 0..=5 {
            let off = thick[1] - 0.0025 * step as f32;
            let lean = (off / to.length().max(1e-3)).clamp(-1.0, 1.0).asin();
            turn = (toward - lean).min(way + BENDS_MOST.to_radians());
            let end = joint + Vec2::from_angle(turn) * lengths[1];
            aside = end.y - far;
            if short || aside < finger.thick[1] + 0.002 {
                break;
            }
        }
        let cm = 100.0;
        let steep = (rises[0] / first).abs().asin().to_degrees();
        laid.badness += 0.06 * over(steep, 22.0)
            + 2.6 * over(-(ahead - thick[0]) * cm, 0.0)
            // Some fingers are too long to lie on the front of any grip.
            + 0.55 * over(ahead * cm, 0.9).min(1.7)
            + 0.5 * over(aside * cm, 0.9);
        laid.ahead[index.min(2)] = ahead;
        laid.aside[index.min(2)] = aside;
        let flat = |angle: f32, long: f32, rise: f32, whole: f32| {
            let level = Vec2::from_angle(angle) * long / whole;
            Vec3::new(level.x, level.y, rise / whole)
        };
        let ways = [
            flat(way, lengths[0], rises[0], first),
            flat(turn, lengths[1], rises[1], last),
        ];
        let inner = |angle: f32| Vec3::new(-angle.sin(), angle.cos(), 0.0);
        laid.push(self, ways, [inner(way), inner(turn)]);
    }

    /// The thumb, round the back of the grip and along the far side of the gun.
    fn thumb(&self, finger: &Finger, seat: Vec2, laid: &mut Laid) {
        let from = self.seen(finger.knuckle);
        let [first, last] = finger.lengths();
        let mut best = (f32::MAX, [Vec3::X; 2]);
        for step in 0..=10 {
            let rise = first * (-0.30 + 0.09 * step as f32);
            for tip in [-0.25f32, 0.0, 0.25] {
                let up = from.z + rise;
                // How far out the gun is along the thumb's second part.
                let mut out = 0.0;
                let mut joint = from.x;
                for _ in 0..3 {
                    let span = (joint - 0.004 - seat.x, joint + last - seat.x);
                    let high = up + tip * last * 0.5 - seat.y;
                    let (_, far) = self.sides(span, high);
                    out = far + finger.thick[1] - PRESSED_M / 2.0;
                    let room = first * first - (out - from.y).powi(2) - rise * rise;
                    joint = from.x + room.max(0.0).sqrt();
                }
                let short = over((out - from.y).abs(), first);
                let at = Vec3::new(joint, out, up);
                let way = (at - from).normalize_or(Vec3::Y);
                // How deep the first part is in the back of the grip.
                let (near, far) = self.sides(
                    (
                        self.stock.back(up - seat.y),
                        self.stock.back(up - seat.y) + 0.02,
                    ),
                    up - seat.y,
                );
                let mut deep = 0.0f32;
                for k in 0..=6 {
                    let at = from + way * (first * k as f32 / 6.0);
                    if (near..far).contains(&at.y) {
                        deep = deep.max(at.x - self.stock.back(at.z - seat.y) - seat.x);
                    }
                }
                let along = Vec3::new((1.0 - tip * tip).sqrt(), 0.0, tip);
                let bad = 60.0 * short
                    + 55.0 * over(deep, 0.002)
                    + 25.0 * over(out, 0.022)
                    + 0.6 * tip.abs()
                    + 4.0 * (rise / first - 0.18).abs();
                if bad < best.0 {
                    best = (bad, [way, along]);
                }
            }
        }
        laid.badness += 0.35 * best.0;
        laid.push(self, best.1, [Vec3::NEG_Y; 2]);
    }
}

impl Laid {
    fn push(&mut self, both: &Both, ways: [Vec3; 2], sides: [Vec3; 2]) {
        self.ways.push(ways.map(|way| both.back(way)));
        self.sides.push(sides.map(|side| both.back(side)));
    }
}

/// The hand of `body` that holds a gun of the shape `stock` at the node `weapon`. None
/// for a body whose hand cannot be closed like this.
pub fn hold(body: &ModelIr, weapon: &str, stock: &Stock) -> Option<Hold> {
    let mut hand = Hand::of(body, weapon)?;
    let straight = hand.fingers.iter().filter(|finger| !finger.thumb);
    if straight.clone().count() < 3 {
        return None;
    }
    // The palm is on the gun's right for a right hand.
    let middle = straight.map(|finger| finger.knuckle).sum::<Vec3>();
    let sign = middle.dot(stock.side).signum();
    // The finger for the trigger is the highest one, whatever its place in the model.
    let high = |finger: &Finger| (finger.thumb, -finger.knuckle.dot(stock.up));
    (hand.fingers).sort_by(|a, b| {
        let (a, b) = (high(a), high(b));
        a.0.cmp(&b.0).then(a.1.total_cmp(&b.1))
    });
    let both = Both {
        hand: &hand,
        stock,
        out: stock.side * -sign,
        sign,
    };
    let mut best = (f32::MAX, Vec2::ZERO);
    let mut look = |seat: Vec2| {
        let badness = both.laid(seat, None).badness;
        if badness < best.0 {
            best = (badness, seat);
        }
        best.1
    };
    let mut seat = Vec2::ZERO;
    for i in 0..SEAT_AHEAD.2 {
        for j in 0..SEAT_UP.2 {
            seat = look(Vec2::new(
                SEAT_AHEAD.0 + SEAT_AHEAD.1 * i as f32,
                SEAT_UP.0 + SEAT_UP.1 * j as f32,
            ));
        }
    }
    for step in SEAT_FINER {
        let about = seat;
        for by in [Vec2::X, Vec2::Y, Vec2::ONE, Vec2::new(1.0, -1.0)] {
            look(about + by * step);
            seat = look(about - by * step);
        }
    }
    let laid = both.laid(seat, stock.long().then_some(LONG_BESIDE_M));
    let turns: Vec<_> = (hand.fingers.iter().zip(laid.ways.iter().zip(&laid.sides)))
        .map(|(finger, (ways, sides))| {
            if finger.thumb {
                finger.swung(*ways)
            } else {
                finger.turned(*ways, *sides, both.out)
            }
        })
        .collect();
    let seat = stock.barrel * seat.x + stock.up * seat.y;
    let skin = hand.closed_skin(&turns).into_iter().map(|p| p - seat);
    Some(Hold {
        skin: skin.collect(),
        fingers: hand.under_parents(body, &turns),
        seat,
        in_hand: hand.seat * seat,
        off_trigger: laid.off_trigger,
        ahead: laid.ahead,
        aside: laid.aside,
    })
}

/// How the other hand holds a gun.
#[derive(Debug, Clone, PartialEq)]
pub struct Other {
    /// The turns of the fingers' nodes under their parents.
    pub fingers: Vec<(usize, Quat)>,
    /// Where the middle of the palm lies against the gun, in the gun's own space.
    pub at: Vec3,
    /// How far each finger's end is from what it lies on (metres), and how far each finger
    /// is bent (degrees).
    pub off: Vec<f32>,
    pub bent: Vec<f32>,
}

/// How far to each side of a finger's middle it touches the gun, and the palm.
const LANE_M: f32 = 0.009;
const PALM_WIDE_M: f32 = 0.040;
/// How far a finger's two parts go up from the way of the open hand at most, and how far
/// the first goes down where the gun is in its way (degrees). Under a long gun the first part
/// goes up less (`ARCHES`). Its side is higher than a finger is long, so a finger that went
/// straight up would lie flat on it like an open hand's. It arches and its end presses
/// against the side.
const GOES_UP: [f32; 2] = [82.0, 165.0];
const ARCHES: f32 = 58.0;
/// The same for four fingers that go round a gun together (`Open::lies_together`), as they are
/// seen from outside. With 58° the middle joints stood off the gun like a claw.
const ARCHES_TOGETHER: f32 = 68.0;
const GOES_DOWN: f32 = -24.0;
/// In how many steps of 5° the first part of a finger tries to go up less far (`goes_up`).
const LESS_UP: i32 = 12;
/// How much further a finger is bent than its neighbour at most (degrees). One that meets
/// nothing would close to a fist beside the gun.
const BENDS_ALONE: f32 = 14.0;
/// How far the end of a finger is off the gun when it meets nothing there (metres), and how
/// much further up it goes than its neighbour then (degrees).
const MISSES_M: f32 = 0.008;
const GOES_ALONG: f32 = 4.0;
/// In what steps the first part of a finger tries to go up less far and its end tries to bend
/// less (degrees), and how many steps the end tries (`Open::lies_together`).
const WAYS_DEG: [f32; 2] = [3.0, 5.0];
const LESS_BENT: i32 = 6;
/// What counts against a way of four fingers round a long gun: each metre that an end is off
/// the gun, each degree that a part goes less far than the gun lets it, each degree that a
/// finger bends more than `BENT_DEG`, each degree that its first part goes up less than
/// `LOW_DEG`, because the gun is not in the palm then, each degree that its end goes up less
/// than `ENDS_DEG`, each metre that the palm is below the place that it is asked to hold, and
/// each metre that the middle joints or the ends of two neighbours are further apart than
/// `APART_M`. Also each metre that the middle joint of a finger is further off the gun than
/// `STANDS_M`, and each metre that the palm is to the side of the place that it is asked to
/// hold.
const OFF_COSTS: f32 = 8.0;
const LESS_COSTS: f32 = 0.0004;
const BENT_COSTS: f32 = 0.004;
const BENT_DEG: f32 = 80.0;
const LOW_COSTS: f32 = 0.004;
const LOW_DEG: f32 = 35.0;
const ENDS_COSTS: f32 = 0.01;
const ENDS_DEG: f32 = 95.0;
const BELOW_COSTS: f32 = 6.0;
const APART_COSTS: f32 = 10.0;
const APART_M: f32 = 0.004;
const STANDS_COSTS: f32 = 14.0;
const STANDS_M: f32 = 0.008;
const ASIDE_COSTS: f32 = 20.0;

/// An open hand that comes to a gun: along it from the wrist to the knuckles, the way its
/// palm faces, and across it. All are in the space of its weapon node.
struct Open {
    hand: Hand,
    wrist: Vec3,
    axes: [Vec3; 3],
    /// How far the knuckles are from the wrist.
    long: f32,
    /// Where the middle of its palm is: along it, and out of it.
    palm: Vec3,
}

/// Where the fingers of an open hand go that lies on something: how far out of the hand
/// that is, and for each finger the ways of its two parts (degrees up from the open hand)
/// and how far its end is from it. `closed`: the fingers come together sideways
/// (`Open::sideways`).
struct Lies {
    low: f32,
    fingers: Vec<([f32; 2], f32)>,
    closed: bool,
}

impl Open {
    fn of(body: &ModelIr, weapon: &str, palm: (f32, f32)) -> Option<Open> {
        let hand = Hand::of(body, weapon)?;
        let node = (body.nodes.iter()).find(|node| node.name.eq_ignore_ascii_case(weapon))?;
        let wrist = hand.seat.inverse() * -Vec3::from_array(node.translation);
        let straight: Vec<&Finger> = hand.fingers.iter().filter(|f| !f.thumb).collect();
        let (index, little) = (straight.first()?, straight.last()?);
        let knuckles = straight.iter().map(|f| f.knuckle).sum::<Vec3>() / straight.len() as f32;
        let long = (knuckles - wrist).length();
        let along = (knuckles - wrist).try_normalize()?;
        let face = (little.knuckle - index.knuckle).cross(along);
        let face = (face - along * face.dot(along)).try_normalize()?;
        // A right palm faces the other way.
        let face = if face.dot(-hand.into) < 0.0 {
            -face
        } else {
            face
        };
        Some(Open {
            axes: [along, face, along.cross(face)],
            wrist,
            long,
            palm: Vec3::new(long * palm.0, palm.1, 0.0),
            hand,
        })
    }

    fn straight(&self) -> impl Iterator<Item = &Finger> {
        self.hand.fingers.iter().filter(|finger| !finger.thumb)
    }

    /// A point of the hand along it, out of its palm and across it, from the middle of its
    /// palm.
    fn own(&self, p: Vec3) -> Vec3 {
        let p = p - self.wrist;
        let [along, face, across] = self.axes;
        Vec3::new(p.dot(along), p.dot(face), p.dot(across)) - self.palm
    }

    /// A way that is given so, in the space of the weapon node.
    fn back(&self, v: Vec3) -> Vec3 {
        let [along, face, across] = self.axes;
        along * v.x + face * v.y + across * v.z
    }

    /// How far out of the palm the points `gun` begin that the palm would touch, with the hand
    /// moved by `by`. None where it touches nothing.
    fn low(&self, gun: &[Vec3], by: Vec2) -> Option<f32> {
        let half = self.long - self.palm.x;
        let low = (gun.iter())
            .filter(|p| (p.x - by.x).abs() < half && (p.z - by.y).abs() < PALM_WIDE_M)
            .map(|p| p.y)
            .fold(f32::MAX, f32::min);
        (low < f32::MAX).then_some(low + PRESSED_M / 2.0)
    }

    /// Where the knuckle of `finger` is, and the points of `gun` that are before it, both along
    /// the hand and out of its palm. The palm lies `low` out of the hand.
    fn lane(&self, finger: &Finger, gun: &[Vec3], by: Vec2, low: f32) -> (Vec2, Vec<Vec2>) {
        let from = self.own(finger.knuckle);
        let lane = (gun.iter())
            .filter(|p| (p.z - by.y - from.z).abs() < LANE_M)
            .map(|p| Vec2::new(p.x - by.x, p.y - low))
            .collect();
        (from.truncate(), lane)
    }

    /// The same as `lies` for four fingers that reach round a long gun side by side. Each of
    /// them may go up less far than the gun lets it, or bend its end less, and of all that the
    /// four take what is best for the hand: every end on the gun, and neighbours that go nearly
    /// alike. Each finger by itself found another way round the gun, and the middle one
    /// stood up alone beside a woman's repeating blaster. Also what counts against it.
    fn lies_together(&self, gun: &[Vec3], by: Vec2, first_up: f32) -> Option<(f32, Lies)> {
        let low = self.low(gun, by)?;
        // The ways that each finger can go, each with what counts against it.
        let ways: Vec<Vec<Way>> = (self.straight())
            .map(|finger| {
                let (from, lane) = self.lane(finger, gun, by, low);
                let wraps = Wraps::new(finger, from, &lane, first_up);
                let steps = ((wraps.touches - GOES_DOWN) / WAYS_DEG[0]) as i32;
                (0..=steps)
                    .flat_map(|step| {
                        let less = WAYS_DEG[0] * step as f32;
                        let ([one, two], _) = wraps.goes(wraps.touches - less);
                        let wraps = &wraps;
                        (0..LESS_BENT).map(move |step| {
                            let less_bent = WAYS_DEG[1] * step as f32;
                            let ways = [one, (two - less_bent).max(one)];
                            let off = wraps.off(ways);
                            let bad = OFF_COSTS * off
                                + STANDS_COSTS * over(wraps.stands_off(ways), STANDS_M)
                                + LESS_COSTS * (less + less_bent)
                                + BENT_COSTS * over(ways[1] - ways[0], BENT_DEG)
                                + LOW_COSTS * over(LOW_DEG, one)
                                + ENDS_COSTS * over(ENDS_DEG, ways[1]);
                            let (long, at) = (wraps.lengths, wraps.at(ways));
                            Way {
                                ways,
                                off,
                                bad,
                                at,
                                long,
                            }
                        })
                    })
                    .collect()
            })
            .collect();
        // From the first finger to the little one, the least that counts against each way of a
        // finger together with the best ways of the fingers before it, and which of the ways of
        // its neighbour that was.
        let mut sums: Vec<Vec<(f32, usize)>> = Vec::new();
        for (at, own) in ways.iter().enumerate() {
            let sum = (own.iter())
                .map(|way| {
                    let Some(before) = at.checked_sub(1) else {
                        return (way.bad, 0);
                    };
                    let (least, best) = (ways[before].iter().zip(&sums[before]).enumerate())
                        .map(|(other, (beside, (sum, _)))| (sum + way.apart(beside), other))
                        .min_by(|a, b| a.0.total_cmp(&b.0))
                        .unwrap_or((0.0, 0));
                    (least + way.bad, best)
                })
                .collect();
            sums.push(sum);
        }
        let last = sums.last()?;
        let (mut take, (bad, _)) =
            (last.iter().enumerate()).min_by(|a, b| a.1.0.total_cmp(&b.1.0))?;
        let mut fingers = Vec::new();
        for (own, sum) in ways.iter().zip(&sums).rev() {
            fingers.push((own[take].ways, own[take].off));
            take = sum[take].1;
        }
        fingers.reverse();
        let bad = bad + BELOW_COSTS * over(-low, 0.0);
        let closed = true;
        Some((
            bad,
            Lies {
                low,
                fingers,
                closed,
            },
        ))
    }

    /// Lays it on the points `gun`, which are given as `own` gives the hand's, moved by
    /// `by` along it and across it. Its palm comes up until it touches them, and then each
    /// finger goes round them. The first part of a finger goes up by `first_up` degrees at most.
    fn lies(&self, gun: &[Vec3], by: Vec2, first_up: f32) -> Option<Lies> {
        let low = self.low(gun, by)?;
        let mut fingers: Vec<([f32; 2], f32)> = self
            .straight()
            .map(|finger| {
                let (from, lane) = self.lane(finger, gun, by, low);
                goes_up(&Wraps::new(finger, from, &lane, first_up))
            })
            .collect();
        // The finger that lies best leads. One that meets nothing goes as its neighbour does,
        // because it would stand up or hang open beside the gun by itself.
        let middle = fingers.len() / 2;
        let lies = |at: &usize| fingers[*at].1 + 0.001 * at.abs_diff(middle) as f32;
        let leads = (0..fingers.len())
            .min_by(|a, b| lies(a).total_cmp(&lies(b)))
            .unwrap_or(middle);
        let inner = (0..leads).rev().map(|at| (at, at + 1));
        let outer = (leads + 1..fingers.len()).map(|at| (at, at - 1));
        for (at, beside) in inner.chain(outer) {
            let [first, last] = fingers[beside].0;
            let (ways, off) = &mut fingers[at];
            if *off > MISSES_M {
                ways[0] = ways[0].min(first + GOES_ALONG);
                ways[1] = ways[1].min(last + GOES_ALONG);
            }
            ways[1] = ways[1].min(last + BENDS_ALONE).max(ways[0]);
        }
        let closed = false;
        Some(Lies {
            low,
            fingers,
            closed,
        })
    }

    /// The turns of the nodes of the fingers that lie as `lies` says.
    fn turned(&self, body: &ModelIr, lies: &Lies) -> Vec<(usize, Quat)> {
        let [along, face, across] = self.axes;
        let sideways = if lies.closed {
            self.sideways()
        } else {
            vec![[0.0; 2]; lies.fingers.len()]
        };
        (self.straight().zip(&lies.fingers).zip(sideways))
            .flat_map(|((finger, (ways, _)), aside)| {
                let [first, last] = ways.map(|deg| Vec2::from_angle(deg.to_radians()));
                let to = |v: Vec2| along * v.x + face * v.y;
                let inner = |v: Vec2| to(v.perp());
                let ways = [
                    (to(first) + across * aside[0]).normalize(),
                    (to(last) + across * aside[1]).normalize(),
                ];
                let turns = finger.turned(ways, [inner(first), inner(last)], face);
                self.hand.nodes_turned(body, finger, turns)
            })
            .collect()
    }

    /// How far the two parts of each finger lean across the hand (metres for each metre of
    /// their length), so that the middle joints and the ends of the fingers come together
    /// (`TOGETHER_M`). The middle of the hand stays where it is.
    fn sideways(&self) -> Vec<[f32; 2]> {
        let near = |from: &[f32], most: f32| -> Vec<f32> {
            let mut at = vec![0.0f32; from.len()];
            for k in 1..from.len() {
                at[k] = at[k - 1] + (from[k] - from[k - 1]).clamp(-most, most);
            }
            let back = (from.iter().sum::<f32>() - at.iter().sum::<f32>()) / from.len() as f32;
            at.iter().map(|own| own + back).collect()
        };
        let knuckles: Vec<f32> = self.straight().map(|f| self.own(f.knuckle).z).collect();
        let joints = near(&knuckles, TOGETHER_M[0]);
        let ends = near(&joints, TOGETHER_M[1]);
        (self.straight().enumerate())
            .map(|(k, finger)| {
                let [first, last] = finger.lengths();
                [
                    (joints[k] - knuckles[k]) / first,
                    (ends[k] - joints[k]) / last,
                ]
            })
            .collect()
    }

    /// The turns of the nodes of `thumb`, whose two parts go the ways `ways` until its end
    /// lies on the points `on`. The middle of the palm is at `at`, and the hand runs, faces and
    /// is wide as `axes` say. All of it is in the gun's own space.
    fn thumb_turned(
        &self,
        body: &ModelIr,
        thumb: &Finger,
        (at, axes): (Vec3, [Vec3; 3]),
        ways: [Vec3; 2],
        on: &[Vec3],
    ) -> [(usize, Quat); 2] {
        let to_own = |v: Vec3| self.back(Vec3::from(axes.map(|axis| v.dot(axis))));
        let turns = |ways: [Vec3; 2]| thumb.swung(ways.map(to_own));
        let skin = |ways: [Vec3; 2]| -> Vec<Vec3> {
            (thumb.end_skin(turns(ways)))
                .map(|p| {
                    let own = self.own(p);
                    at + axes[0] * own.x + axes[1] * own.y + axes[2] * own.z
                })
                .collect()
        };
        let ways = pressed(ways, thumb.lengths()[1], skin, on);
        self.hand.nodes_turned(body, thumb, turns(ways))
    }
}

/// How far apart the middle joints and the ends of two neighbours are at most when four fingers
/// lie together (metres). The knuckles of KOTOR's hands are 18 to 27 mm apart, and their
/// fingers are about 14 mm wide. Gaps of up to a finger's width showed between fingers that ran
/// straight on.
const TOGETHER_M: [f32; 2] = [0.018, 0.015];

/// How high (metres) the end of the thumb is over the palm under a long gun.
const THUMB_UP_M: f32 = 0.050;

/// How far the palm may be to the side of the place that it is asked to hold, toward the
/// ends of the fingers (the least, the step, how many).
const BESIDE_AT: (f32, f32, usize) = (-0.012, 0.004, 13);

/// The hand of `body` with the weapon node `weapon` that holds a gun of the shape `stock`
/// from below at `at` (the gun's own space). The open hand runs along `way` there, from
/// the wrist to the knuckles, and the palm faces `facing`. `palm` says where the middle of
/// the palm is: which share of the way to the knuckles, and how far out of the hand.
/// `together`: the four fingers choose their ways round the gun together, so that they lie
/// side by side. Otherwise each of them goes by itself.
/// None for a body whose hand cannot be closed like this.
pub fn under(
    body: &ModelIr,
    weapon: &str,
    stock: &Stock,
    (at, way, facing): (Vec3, Vec3, Vec3),
    palm: (f32, f32),
    together: bool,
) -> Option<Other> {
    let open = Open::of(body, weapon, palm)?;
    let (way, wide) = ways_of(way, facing)?;
    let gun: Vec<Vec3> = (stock.points())
        .map(|p| p - at)
        .map(|p| Vec3::new(p.dot(way), p.dot(facing), p.dot(wide)))
        .filter(|p| p.x.abs() < 0.14 && p.z.abs() < 0.08)
        .collect();
    let mut best: Option<(f32, f32, Lies)> = None;
    for step in 0..BESIDE_AT.2 {
        let beside = BESIDE_AT.0 + BESIDE_AT.1 * step as f32;
        let by = Vec2::new(beside, 0.0);
        let lies = if together {
            open.lies_together(&gun, by, ARCHES_TOGETHER)
        } else {
            open.lies(&gun, by, ARCHES).map(|lies| {
                let fingers = (lies.fingers.iter()).map(|(ways, off)| {
                    OFF_COSTS * off
                        + ENDS_COSTS * over(ENDS_DEG, ways[1])
                        + 0.004 * over(-ways[0], 0.0)
                });
                (fingers.sum(), lies)
            })
        };
        let Some((bad, lies)) = lies else {
            continue;
        };
        let aside = if together { ASIDE_COSTS } else { 9.0 };
        let bad = aside * beside.abs() + bad;
        if best.as_ref().is_none_or(|(least, ..)| bad < *least) {
            best = Some((bad, beside, lies));
        }
    }
    let (_, beside, lies) = best?;
    let palm = at + way * beside + facing * lies.low;
    let mut fingers = open.turned(body, &lies);
    // The thumb goes up the left side of the gun and points ahead there.
    if let Some(thumb) = open.hand.fingers.iter().find(|finger| finger.thumb) {
        let to_gun = |v: Vec3| way * v.x + facing * v.y + wide * v.z;
        let from = palm + to_gun(open.own(thumb.knuckle));
        let rest = to_gun(open.own(thumb.joint) - open.own(thumb.knuckle));
        let there: Vec<Vec3> = (stock.points())
            .filter(|p| p.distance(from) < 0.12)
            .collect();
        let left = |p: Vec3| {
            (there.iter())
                .map(|q| *q - p)
                .filter(|d| d.dot(stock.barrel).abs() < 0.012 && d.dot(stock.up).abs() < 0.012)
                .map(|d| (d + p).dot(stock.side))
                .fold(f32::MAX, f32::min)
        };
        let side = LeftSide {
            near: &thinned(&there),
            left: &left,
            high: palm.dot(stock.up) + THUMB_UP_M,
            steep: [7, 6],
            costs: if together {
                ROUND_THUMB
            } else {
                STRAIGHT_THUMB
            },
        };
        if let Some((_, ways)) = points_ahead(thumb, (from, rest), stock, (&side, f32::MAX)) {
            fingers.extend(open.thumb_turned(
                body,
                thumb,
                (palm, [way, facing, wide]),
                ways,
                &there,
            ));
        }
    }
    Some(Other {
        fingers,
        at: palm,
        off: lies.fingers.iter().map(|(_, off)| *off).collect(),
        bent: lies.fingers.iter().map(|(ways, _)| ways[1]).collect(),
    })
}

/// The way `way` square to `facing`, and the way across both.
fn ways_of(way: Vec3, facing: Vec3) -> Option<(Vec3, Vec3)> {
    let way = (way - facing * way.dot(facing)).try_normalize()?;
    Some((way, way.cross(facing)))
}

impl Stock {
    /// Whether the gun is a long one (`LONG_AHEAD_M`).
    fn long(&self) -> bool {
        (self.skin.iter()).any(|p| p.x * self.scale > LONG_AHEAD_M)
    }

    /// How high the trigger guard ends below, or the gun over the grip where it has none.
    fn guard_ends(&self) -> f32 {
        let ahead = (self.trigger.x, self.trigger.x + 0.035);
        let guard = (self.skin.iter())
            .filter(|p| p.x > ahead.0 && p.x < ahead.1 && p.z > -0.06)
            .map(|p| p.z)
            .fold(self.trigger.y, f32::min);
        guard * self.scale
    }

    /// Points of its skin in its own space.
    fn points(&self) -> impl Iterator<Item = Vec3> {
        (self.skin.iter())
            .map(|p| (self.barrel * p.x + self.side * p.y + self.up * p.z) * self.scale)
    }
}

/// Where the palm beside a pistol is looked for from the origin of the grip: ahead and up
/// (the least, the step, how many).
const PALM_AHEAD: (f32, f32, usize) = (-0.066, 0.006, 11);
const PALM_UP: (f32, f32, usize) = (-0.066, 0.006, 13);
/// How far to the side of the middle of the grip that palm is at most without being off it.
const PALM_ASIDE_M: f32 = 0.034;
/// How many of the best places for the four fingers are tried with the thumb.
const PALMS_TRIED: usize = 24;
/// How far apart the points of the pistol and the other hand are that the thumb is tried
/// against (metres).
const THIN_M: f32 = 0.005;
/// How often the end of the thumb is bent on until it touches the pistol or the other
/// hand, how near it has to come (metres), and how far it bends at most (degrees).
const PRESSES: usize = 14;
const TOUCHES_M: f32 = 0.003;
const THUMB_BENDS_MOST: f32 = 78.0;

/// The left hand of `body`, with the weapon node `weapon`, beside a pistol of the shape
/// `stock` that the right hand holds as `hold` says. The open hand runs along `way`, from
/// the wrist to the knuckles, and the palm faces `facing`. `palm` is as for [`under`].
/// None for a body whose hand cannot be closed like this.
pub fn beside(
    body: &ModelIr,
    weapon: &str,
    (stock, hold): (&Stock, &Hold),
    (way, facing): (Vec3, Vec3),
    palm: (f32, f32),
) -> Option<Other> {
    let open = Open::of(body, weapon, palm)?;
    let facing = facing.try_normalize()?;
    // The palm keeps as near as it can to facing the grip.
    let way = way.try_normalize()?;
    let facing = (facing - way * way.dot(facing)).try_normalize()?;
    let wide = way.cross(facing);
    let there: Vec<Vec3> = (stock.points().chain(hold.skin.iter().copied()))
        .filter(|p| p.dot(stock.barrel).abs() < 0.11 && p.dot(stock.up) < 0.08)
        .collect();
    let gun: Vec<Vec3> = (there.iter())
        .map(|p| Vec3::new(p.dot(way), p.dot(facing), p.dot(wide)))
        .collect();
    let under = stock.guard_ends();
    let mut places: Vec<(f32, Vec2, Lies)> = Vec::new();
    for i in 0..PALM_AHEAD.2 {
        for j in 0..PALM_UP.2 {
            let ahead = PALM_AHEAD.0 + PALM_AHEAD.1 * i as f32;
            let up = PALM_UP.0 + PALM_UP.1 * j as f32;
            let at = stock.barrel * ahead + stock.up * up;
            let by = Vec2::new(at.dot(way), at.dot(wide));
            let Some(lies) = open.lies(&gun, by, GOES_UP[0]) else {
                continue;
            };
            let mut bad = 0.0;
            for (index, (finger, (ways, off))) in open.straight().zip(&lies.fingers).enumerate() {
                // How high the finger passes the front of the grip.
                let [first, last] = ways.map(|deg| Vec2::from_angle(deg.to_radians()));
                let [long, end] = finger.lengths();
                let knuckle = open.own(finger.knuckle);
                let joint = knuckle.truncate() + first * long + last * end * 0.4;
                let place = way * (joint.x + by.x)
                    + facing * (joint.y + lies.low)
                    + wide * (knuckle.z + by.y);
                let high = place.dot(stock.up);
                if index == 0 {
                    // The first one is right under the guard.
                    let room = under - finger.thick[0];
                    bad += 64.0 * (room - high).abs();
                }
                bad += 9.0 * off + 0.022 * over(108.0, ways[1]) + 0.006 * over(-ways[0], 0.0);
            }
            // How far the palm is off the grip.
            let aside = -(way * by.x + facing * lies.low + wide * by.y).dot(stock.side);
            bad += 30.0 * over(aside, PALM_ASIDE_M);
            places.push((bad, by, lies));
        }
    }
    // The best places for the four fingers. Of these the hand takes the one where its
    // thumb lies well too.
    places.sort_by(|a, b| a.0.total_cmp(&b.0));
    places.truncate(PALMS_TRIED);
    let thumb = open.hand.fingers.iter().find(|finger| finger.thumb);
    let to_gun = |v: Vec3| way * v.x + facing * v.y + wide * v.z;
    let palm_at = |by: Vec2, lies: &Lies| way * by.x + facing * lies.low + wide * by.y;
    let mut best: Option<(f32, usize, [Vec3; 2])> = None;
    let sparse = thinned(&there);
    for (index, (bad, by, lies)) in places.iter().enumerate() {
        let least = best.map_or(f32::MAX, |(least, ..)| least);
        if *bad >= least {
            break;
        }
        let Some(thumb) = thumb else {
            best = Some((*bad, index, [Vec3::ZERO; 2]));
            break;
        };
        let from = palm_at(*by, lies) + to_gun(open.own(thumb.knuckle));
        let rest = to_gun(open.own(thumb.joint) - open.own(thumb.knuckle));
        let near: Vec<Vec3> = (sparse.iter().copied())
            .filter(|p| p.distance(from) < 0.11)
            .collect();
        let left = |p: Vec3| {
            let ahead = p.dot(stock.barrel);
            stock
                .wide((ahead - 0.006, ahead + 0.006), p.dot(stock.up))
                .0
        };
        // About as high as the finger on the trigger, over the palm that it belongs to.
        let side = LeftSide {
            near: &near,
            left: &left,
            high: stock.pulled().y,
            steep: [6, 3],
            costs: STRAIGHT_THUMB,
        };
        if let Some((off, ways)) = points_ahead(thumb, (from, rest), stock, (&side, least - bad)) {
            best = Some((bad + off, index, ways));
        }
    }
    let (_, index, ways) = best?;
    let (_, by, lies) = places.swap_remove(index);
    let at = palm_at(by, &lies);
    let mut fingers = open.turned(body, &lies);
    if let Some(thumb) = thumb {
        fingers.extend(open.thumb_turned(body, thumb, (at, [way, facing, wide]), ways, &there));
    }
    Some(Other {
        fingers,
        at,
        off: lies.fingers.iter().map(|(_, off)| *off).collect(),
        bent: lies.fingers.iter().map(|(ways, _)| ways[1]).collect(),
    })
}

/// The left side of a gun, where a thumb lies: the points `near` it, of the gun and of the
/// other hand, how far to the left the gun reaches at a place, how high the end of the thumb
/// is, how steep its two parts may go up (tens of degrees, nines of degrees), and what counts
/// against it there.
struct LeftSide<'a> {
    near: &'a [Vec3],
    left: &'a dyn Fn(Vec3) -> f32,
    high: f32,
    steep: [i32; 2],
    costs: ThumbCosts,
}

/// What counts against a thumb on the left side of a gun: how far its first part goes out to
/// the left, and each metre that its end is above or below the place that it is asked for.
/// Also how far to the left its second part may point (nines of degrees).
#[derive(Clone, Copy)]
struct ThumbCosts {
    out: f32,
    off_high: f32,
    left: i32,
}

/// The thumb beside a pistol, and the thumb of a hand that is seen through its own eyes.
const STRAIGHT_THUMB: ThumbCosts = ThumbCosts {
    out: 1.6,
    off_high: 5.0,
    left: 1,
};

/// The thumb under a long gun that is seen from outside. It goes out round the lower edge of
/// a wide gun and lies on the side of it. A thumb that ran straight ahead stayed below that
/// edge. The background showed between a woman's thumb and the ion rifle.
const ROUND_THUMB: ThumbCosts = ThumbCosts {
    out: 0.2,
    off_high: 10.0,
    left: 2,
};

/// The ways of the two parts of `thumb`, whose root is at `from`, so that it points ahead
/// along the left side of the gun `stock` and lies on it and not in what is near it
/// (`LeftSide`). `rest` is the way of its first part in the open hand. All of it
/// is in the gun's own space. Before them it gives back how badly the thumb lies there.
/// None where it lies as badly as `most` or worse.
fn points_ahead(
    thumb: &Finger,
    (from, rest): (Vec3, Vec3),
    stock: &Stock,
    (on, most): (&LeftSide, f32),
) -> Option<(f32, [Vec3; 2])> {
    let [first, last] = thumb.lengths();
    let rest = rest.normalize_or(stock.barrel);
    let way = |right: f32, up: f32| {
        let (right, up) = (right.to_radians(), up.to_radians());
        (stock.barrel * right.cos() * up.cos()
            + stock.side * right.sin() * up.cos()
            + stock.up * up.sin())
        .normalize_or(stock.barrel)
    };
    // How deep a part from `a` to `b` is in the points, and how far its end is off them.
    let lies = |a: Vec3, b: Vec3, thick: f32| {
        let along = b - a;
        let long = along.length_squared().max(1e-8);
        let (mut least, mut end) = (0.05_f32, 0.05_f32);
        for p in on.near {
            let t = (*p - a).dot(along) / long;
            least = least.min(p.distance(a + along * t.clamp(0.15, 1.0)));
            end = end.min(p.distance(a + along * t.clamp(0.7, 1.0)));
        }
        (over(thick, least), over(end, thick))
    };
    // What is on the wrong side of the gun is in it, however far its skin is.
    let inside = |p: Vec3, thick: f32| over(p.dot(stock.side) + thick, (on.left)(p));
    let mut best = (most, None);
    for right in (-4..=6).map(|k| 10.0 * k as f32) {
        for up in (-3..=on.steep[0]).map(|k| 10.0 * k as f32) {
            let one = way(right, up);
            let joint = from + one * first;
            let turned = one.angle_between(rest).to_degrees();
            let bad = 0.010 * over(turned, 40.0)
                + on.costs.out * over(-one.dot(stock.side), 0.05)
                + 0.5 * (1.0 - one.dot(stock.barrel));
            if bad >= best.0 {
                continue;
            }
            let (deep, off) = lies(from, joint, thumb.thick[0]);
            let deep = deep.max(inside(joint, thumb.thick[0]));
            let bad = bad + 70.0 * deep + 4.0 * off;
            for right in (-on.costs.left..=6).map(|k| 9.0 * k as f32) {
                for up in (-3..=on.steep[1]).map(|k| 9.0 * k as f32) {
                    let two = way(right, up);
                    let end = joint + two * last;
                    let bends = one.angle_between(two).to_degrees();
                    let high = (end.dot(stock.up) - on.high).abs();
                    let bad = bad
                        + on.costs.off_high * over(high, 0.004)
                        + 0.7 * (1.0 - two.dot(stock.barrel))
                        + 0.012 * over(bends, 55.0);
                    if bad >= best.0 {
                        continue;
                    }
                    let (deep, off) = lies(joint, end, thumb.thick[1]);
                    let deep = deep.max(inside(end, thumb.thick[1]));
                    let bad = bad + 70.0 * deep + 35.0 * off;
                    if bad < best.0 {
                        best = (bad, Some([one, two]));
                    }
                }
            }
        }
    }
    best.1.map(|ways| (best.0, ways))
}

/// One of the points `of` in each cell of `THIN_M`.
fn thinned(of: &[Vec3]) -> Vec<Vec3> {
    let mut cells = std::collections::BTreeMap::new();
    for p in of {
        let cell = (*p / THIN_M).round().as_ivec3().to_array();
        cells.entry(cell).or_insert(*p);
    }
    cells.into_values().collect()
}

/// The ways of the two parts of a thumb with its end, which is `long`, bent on until its
/// skin lies on the points `on`. `skin` says where that skin is.
fn pressed(
    mut ways: [Vec3; 2],
    long: f32,
    skin: impl Fn([Vec3; 2]) -> Vec<Vec3>,
    on: &[Vec3],
) -> [Vec3; 2] {
    for _ in 0..PRESSES {
        let mut skin = skin(ways);
        // Its tip counts, not what is beside its joint.
        let tip = (skin.iter())
            .map(|s| s.dot(ways[1]))
            .fold(f32::MIN, f32::max);
        skin.retain(|s| s.dot(ways[1]) > tip - long * 0.45);
        let Some(middle) =
            (skin.iter().copied().reduce(|a, b| a + b)).map(|s| s / skin.len() as f32)
        else {
            break;
        };
        let mut nearest = (f32::MAX, Vec3::ZERO);
        for p in on.iter().filter(|p| p.distance(middle) < 0.06) {
            for s in &skin {
                let far = s.distance_squared(*p);
                if far < nearest.0 {
                    nearest = (far, *p - *s);
                }
            }
        }
        let gap = nearest.1.length();
        let bends = ways[0].angle_between(ways[1]).to_degrees();
        if gap < TOUCHES_M || nearest.0 == f32::MAX || bends > THUMB_BENDS_MOST {
            break;
        }
        let by = (gap / long).min(0.15);
        ways[1] = (ways[1] + nearest.1 / gap * by).normalize_or(ways[1]);
    }
    ways
}

/// One finger that goes up round a gun from its knuckle at `from`. The points `gun` are before
/// it.
struct Wraps<'a> {
    from: Vec2,
    gun: &'a [Vec2],
    lengths: [f32; 2],
    thick: [f32; 2],
    /// How far its first part goes up until it touches the gun (degrees up from the open hand).
    touches: f32,
}

impl<'a> Wraps<'a> {
    /// The first part of the finger goes up by `first_up` degrees at most.
    fn new(finger: &Finger, from: Vec2, gun: &'a [Vec2], first_up: f32) -> Wraps<'a> {
        let mut wraps = Wraps {
            from,
            gun,
            lengths: finger.lengths(),
            thick: finger.thick.map(|thick| thick - PRESSED_M / 2.0),
            touches: 0.0,
        };
        let (long, thick) = (wraps.lengths[0], wraps.thick[0]);
        wraps.touches = wraps.up(from, long, thick, (GOES_DOWN, first_up));
        wraps
    }

    /// How far a part `long` metres long goes up from the way `start` until its flesh touches
    /// the gun.
    fn up(&self, from: Vec2, long: f32, thick: f32, (start, most): (f32, f32)) -> f32 {
        let mut way = most;
        for point in self.gun {
            let to = *point - from;
            let far = to.length().max(1e-4);
            if far > long + thick * 0.5 {
                continue;
            }
            let angle = to.to_angle().to_degrees();
            let angle = angle - (thick / far).min(1.0).asin().to_degrees();
            // What lies behind it is not in its way.
            if angle > start - 40.0 && angle < way {
                way = angle.max(start);
            }
        }
        way
    }

    /// The ways of its two parts with the first one `one` degrees up, and how far its end is
    /// from the gun then.
    fn goes(&self, one: f32) -> ([f32; 2], f32) {
        let ([first, last], thick) = (self.lengths, self.thick[1]);
        let joint = self.from + Vec2::from_angle(one.to_radians()) * first;
        let most = (one + BENDS_MOST).min(GOES_UP[1]);
        let ways = [one, self.up(joint, last, thick, (one, most.max(one)))];
        (ways, self.off(ways))
    }

    /// Where its middle joint and its end are when its two parts go `ways`.
    fn at(&self, ways: [f32; 2]) -> [Vec2; 2] {
        let [one, two] = ways.map(|deg| Vec2::from_angle(deg.to_radians()));
        let joint = self.from + one * self.lengths[0];
        [joint, joint + two * self.lengths[1]]
    }

    /// How far its end is from the gun when its two parts go `ways`.
    fn off(&self, ways: [f32; 2]) -> f32 {
        let [_, end] = self.at(ways);
        let off = (self.gun.iter())
            .map(|point| point.distance(end))
            .fold(0.05, f32::min);
        (off - self.thick[1]).max(0.0)
    }

    /// How far its middle joint is from the gun then.
    fn stands_off(&self, ways: [f32; 2]) -> f32 {
        let [joint, _] = self.at(ways);
        let off = (self.gun.iter())
            .map(|point| point.distance(joint))
            .fold(0.06, f32::min);
        (off - self.thick[0]).max(0.0)
    }
}

/// One of the ways that a finger can go round a long gun (`Open::lies_together`).
struct Way {
    /// The ways of its two parts (degrees up from the open hand), and how far its end is from
    /// the gun then.
    ways: [f32; 2],
    off: f32,
    /// What counts against it by itself.
    bad: f32,
    /// Where its middle joint and its end are, and how long its two parts are.
    at: [Vec2; 2],
    long: [f32; 2],
}

impl Way {
    /// What counts against it beside its neighbour that goes the way `beside`. A shorter
    /// finger may end that much further from the end of a longer one.
    fn apart(&self, beside: &Way) -> f32 {
        let mut shorter = 0.0;
        (0..2)
            .map(|part| {
                shorter += (self.long[part] - beside.long[part]).abs();
                let apart = self.at[part].distance(beside.at[part]);
                (apart - shorter - APART_M).max(0.0) * APART_COSTS
            })
            .sum()
    }
}

/// The ways of the two parts of a finger that goes up round a gun by itself, and how far its
/// end is from it.
fn goes_up(finger: &Wraps) -> ([f32; 2], f32) {
    let touches = finger.touches;
    // With the first part as far up as it goes, the end of a finger may pass a thin gun and
    // stand up beside it. The first part then goes up less far, so that the end comes down
    // on the gun.
    let mut best = finger.goes(touches);
    for less in (1..=LESS_UP).map(|step| step as f32 * 5.0) {
        if best.1 < 0.003 || touches - less < GOES_DOWN {
            break;
        }
        let own = finger.goes(touches - less);
        if own.1 + 0.001 < best.1 {
            best = own;
        }
    }
    best
}

/// An open hand in the space of its bone: the way that it runs from its wrist to its
/// knuckles, the way that its palm faces, and where the middle of its palm is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OpenHand {
    pub along: Vec3,
    pub faces: Vec3,
    pub palm: Vec3,
}

impl OpenHand {
    /// The hand of `body` that has the weapon node `weapon`. `palm` is as for [`under`].
    pub fn of(body: &ModelIr, weapon: &str, palm: (f32, f32)) -> Option<OpenHand> {
        let open = Open::of(body, weapon, palm)?;
        let [along, faces, _] = open.axes.map(|way| open.hand.seat * way);
        Some(OpenHand {
            along,
            faces,
            palm: along * open.palm.x + faces * open.palm.y,
        })
    }

    /// Where its bone is and how it is turned as the hand runs along `way`, with its palm
    /// facing `faces` and the middle of its palm at `at`.
    pub fn placed(&self, at: Vec3, way: Vec3, faces: Vec3) -> Option<(Vec3, Quat)> {
        let way = way.try_normalize()?;
        let faces = (faces - way * way.dot(faces)).try_normalize()?;
        let to = Mat3::from_cols(way, faces, way.cross(faces));
        let from = Mat3::from_cols(self.along, self.faces, self.along.cross(self.faces));
        let turn = Quat::from_mat3(&(to * from.transpose())).normalize();
        Some((at - turn * self.palm, turn))
    }
}
