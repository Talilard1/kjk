//! The sound of a player's Force Crush.
//!
//! KOTOR 2 has one sound for Force Crush. It begins with a rush of air, goes on with a loud
//! rumble, and then cracks. A player's cast lasts longer than KOTOR 2's animation
//! (`asset_ja::act::crush`), so the game makes a longer sound out of it when a session begins:
//!
//! - One hears the rush of air as the caster's hand shoots forward, not as the arm winds up.
//! - The rumble is longer (`audio::stretched`). It begins a moment before the first squeeze.
//! - The crack comes as the feet of the victim hit the ground.
//! - KOTOR 2's own long version of the sound is under it (`LONG`). A scene of KOTOR 2 plays it.
//! - The bones of the victim strain and crack under the rumble, and more of them do in the last
//!   crunch. They are the rancor's chewing from Jedi Academy.
//!
//! The sound of KOTOR 2 stays what one hears most. Every sound is read from the player's own
//! games. What a game does not have is left out.

use asset_ja::act::crush;
use audio::Clip;

use crate::sound::Bank;

/// The name of the sound in the bank.
pub const LONGER: &str = "made/force_crush";
/// KOTOR 2's sound of Force Crush, and its own long version of it.
pub const OWN: &str = "k1/v_imp_crush";
pub const LONG: &str = "k1/cs_playercrush";
/// The rancor's chewing and its bite.
pub const CHEWS: [&str; 4] = [
    "sound/chars/rancor/chew1.mp3",
    "sound/chars/rancor/chew2.mp3",
    "sound/chars/rancor/chew3.mp3",
    "sound/chars/rancor/chomp.mp3",
];

const RATE: u32 = 44_100;
/// When the victim's back snaps, and when its feet hit the ground (seconds after the cast).
const SNAPS_S: f32 = crush::FIST_S + crush::LONGER_S;
const LANDS_S: f32 = crush::LANDS_S + crush::LONGER_S;
/// When the rush of air begins (seconds after the cast). It is loud a tenth of a second later,
/// and that is when the caster's hand shoots forward.
const RUSHES_S: f32 = 0.12;
/// When the rumble begins in KOTOR 2's sound, and when the crack does. When the crack begins in
/// the long version (seconds).
const RUMBLES_S: f32 = 0.898;
const CRACKS_S: f32 = 1.612;
const LONG_CRACKS_S: f32 = 2.76;
/// How long the long version takes to come up (seconds).
const LONG_RISES_S: f32 = 0.35;
/// How loud KOTOR 2's sound is on the way to the crack: at which moments (seconds after the
/// cast), and how loud then (decibels). It leaves a little room for the bones, and is as loud as
/// it was from the crack on.
const HOLDS_BACK: [(f32, f32); 6] = [
    (RUSHES_S + RUMBLES_S - 0.03, 0.0),
    (RUSHES_S + RUMBLES_S + 0.06, -2.0),
    (SNAPS_S - 0.02, -2.5),
    (SNAPS_S, -4.0),
    (LANDS_S - 0.01, -5.0),
    (LANDS_S, 0.0),
];
/// How much later everything in the chewing is than `Bones::from` says (seconds). A decoder
/// begins an MP3 with one frame of silence, and the times are measured without it.
const CHEWS_LATE_S: f32 = 1152.0 / 44_100.0;
/// The pitch under which nothing of the chewing is heard (hertz). It would boom otherwise.
const CHEWS_OVER: f32 = 260.0;
/// How loud everything is together (decibels), and from which share of full on it is held down.
const ALL: f32 = -2.0;
const SOFT_OVER: f32 = 0.8;

/// A piece of the rancor's chewing.
struct Bones {
    /// Which of `CHEWS` it is from, and from when to when (seconds).
    of: usize,
    from: [f32; 2],
    /// How long it takes to come up, and to fade (seconds).
    fades: [f32; 2],
    /// How fast it plays.
    pace: f32,
    /// When it begins (seconds after the cast), and how loud it is (decibels).
    at: f32,
    loud: f32,
}

/// Bones that strain. They creak because they play slower.
const fn strain(of: usize, from: [f32; 2], pace: f32, at: f32, loud: f32) -> Bones {
    let fades = [0.05, 0.08];
    Bones {
        of,
        from,
        fades,
        pace,
        at,
        loud,
    }
}

/// One bone that breaks, or a piece of the last crunch.
const fn breaks(of: usize, from: [f32; 2], fades: [f32; 2], at: f32, loud: f32) -> Bones {
    Bones {
        of,
        from,
        fades,
        pace: 1.0,
        at,
        loud,
    }
}

const SNAP: [f32; 2] = [0.003, 0.03];
const BONES: [Bones; 15] = [
    strain(1, [0.03, 0.24], 0.66, 1.19, 6.0),
    strain(0, [0.62, 0.86], 0.66, 1.43, 8.0),
    strain(1, [0.05, 0.30], 0.72, 1.65, 9.5),
    strain(0, [0.56, 0.84], 0.76, 1.89, 11.0),
    breaks(2, [0.225, 0.297], SNAP, 1.63, -4.5),
    breaks(0, [0.196, 0.292], SNAP, 1.84, -2.5),
    breaks(2, [0.313, 0.372], SNAP, 1.96, -4.5),
    breaks(2, [0.474, 0.566], SNAP, 2.04, -1.0),
    breaks(1, [0.545, 0.612], SNAP, 2.11, -2.5),
    breaks(0, [0.317, 0.378], SNAP, 2.16, -1.5),
    // The back.
    breaks(2, [0.225, 0.300], SNAP, SNAPS_S - 0.008, 3.0),
    breaks(0, [0.196, 0.292], SNAP, SNAPS_S - 0.004, 1.5),
    // The legs, and everything else with them.
    breaks(3, [0.052, 0.800], [0.002, 0.25], LANDS_S - 0.006, -0.5),
    breaks(2, [0.178, 0.780], [0.002, 0.20], LANDS_S - 0.004, 1.5),
    breaks(0, [0.196, 0.860], [0.010, 0.20], LANDS_S + 0.10, -2.5),
];

/// Makes the sound out of those in `bank` and puts it there (`LONGER`). A bank without KOTOR 2's
/// sound stays as it is.
pub fn make(bank: &mut Bank) {
    if let Some(samples) = mixed(|name| bank.samples(name)) {
        let both = samples.into_iter().map(|sample| [sample; 2]).collect();
        bank.add(LONGER, Clip::from_stereo(RATE, both));
    }
    bank.stand_in(LONGER, OWN);
}

/// The sound (one channel at `RATE`), made of those that `sounds` has: their rate and samples.
pub fn mixed(sounds: impl Fn(&str) -> Option<(u32, Vec<f32>)>) -> Option<Vec<f32>> {
    let (rate, own) = sounds(OWN)?;
    let at = |seconds: f32| (seconds * rate as f32) as usize;
    let (rumbles, cracks) = (at(RUMBLES_S).min(own.len()), at(CRACKS_S).min(own.len()));
    let lasts = at(LANDS_S - RUSHES_S - RUMBLES_S);
    let mut whole = vec![0.0; at(RUSHES_S)];
    whole.extend(&own[..rumbles]);
    whole.extend(audio::stretched(&own, rate, rumbles..cracks, lasts));
    whole.extend(&own[cracks..]);
    let mut mix = at_rate(&whole, rate);
    for (at, sample) in mix.iter_mut().enumerate() {
        *sample *= gain(curve(&HOLDS_BACK, at as f32 / RATE as f32));
    }
    if let Some((rate, long)) = sounds(LONG) {
        let long = at_rate(&long, rate);
        let begins = samples(LONG_CRACKS_S - LANDS_S);
        for (at, (sample, own)) in mix.iter_mut().zip(long.iter().skip(begins)).enumerate() {
            let risen = (at as f32 / RATE as f32 - RUSHES_S) / LONG_RISES_S;
            *sample += own * risen.clamp(0.0, 1.0);
        }
    }
    let chews = CHEWS.map(|name| {
        let (rate, chew) = sounds(name)?;
        Some(over(&at_rate(&chew, rate), CHEWS_OVER))
    });
    for bones in &BONES {
        if let Some(chew) = &chews[bones.of] {
            add(&mut mix, chew, bones);
        }
    }
    let all = gain(ALL);
    for sample in &mut mix {
        *sample = softly(*sample * all);
    }
    Some(mix)
}

fn samples(seconds: f32) -> usize {
    (seconds.max(0.0) * RATE as f32) as usize
}

fn gain(decibels: f32) -> f32 {
    10.0f32.powf(decibels / 20.0)
}

/// The height of the line through `points` at `at`.
fn curve(points: &[(f32, f32)], at: f32) -> f32 {
    let after = points.iter().position(|&(x, _)| x > at);
    match after {
        Some(0) => points[0].1,
        None => points.last().map_or(0.0, |&(_, y)| y),
        Some(next) => {
            let ((x0, y0), (x1, y1)) = (points[next - 1], points[next]);
            y0 + (y1 - y0) * (at - x0) / (x1 - x0)
        }
    }
}

/// `sound` read `pace` times as fast.
fn paced(sound: &[f32], pace: f64) -> Vec<f32> {
    let length = (sound.len() as f64 / pace) as usize;
    (0..length)
        .map(|at| {
            let place = at as f64 * pace;
            let (left, share) = (place as usize, place.fract() as f32);
            let sample = |at: usize| sound.get(at).or(sound.last()).copied().unwrap_or(0.0);
            sample(left) * (1.0 - share) + sample(left + 1) * share
        })
        .collect()
}

/// `sound` of `rate` samples a second at `RATE`.
fn at_rate(sound: &[f32], rate: u32) -> Vec<f32> {
    match rate {
        RATE => sound.to_vec(),
        _ => paced(sound, f64::from(rate) / f64::from(RATE)),
    }
}

/// What of `sound` is higher than `hertz`. Two filters of the second order in a row.
fn over(sound: &[f32], hertz: f32) -> Vec<f32> {
    let mut out = sound.to_vec();
    for damping in [0.5412, 1.3066] {
        let turn = std::f32::consts::TAU * hertz / RATE as f32;
        let (sin, cos) = turn.sin_cos();
        let alpha = sin / (2.0 * damping);
        let scale = 1.0 / (1.0 + alpha);
        let (b0, b1) = ((1.0 + cos) / 2.0 * scale, -(1.0 + cos) * scale);
        let (a1, a2) = (-2.0 * cos * scale, (1.0 - alpha) * scale);
        let (mut x1, mut x2, mut y1, mut y2) = (0.0, 0.0, 0.0, 0.0);
        for sample in &mut out {
            let x = *sample;
            let y = b0 * (x + x2) + b1 * x1 - a1 * y1 - a2 * y2;
            (x2, x1, y2, y1) = (x1, x, y1, y);
            *sample = y;
        }
    }
    out
}

/// Adds a piece of `chew` to `mix`.
fn add(mix: &mut [f32], chew: &[f32], bones: &Bones) {
    let [from, to] = (bones.from).map(|at| samples(at + CHEWS_LATE_S).min(chew.len()));
    let mut piece = chew[from..to.max(from)].to_vec();
    let [comes, fades] = bones.fades.map(samples);
    let length = piece.len();
    for (at, sample) in piece.iter_mut().enumerate() {
        let up = (at as f32 / comes.max(1) as f32).min(1.0);
        let down = ((length - 1 - at) as f32 / fades.max(1) as f32).min(1.0);
        *sample *= up * down.powf(1.5);
    }
    let loud = gain(bones.loud);
    let into = mix.iter_mut().skip(samples(bones.at));
    for (sample, piece) in into.zip(paced(&piece, f64::from(bones.pace))) {
        *sample += piece * loud;
    }
}

/// A sample that is not over full. The nearer it comes to that, the more it is held down.
fn softly(sample: f32) -> f32 {
    let over = sample.abs() - SOFT_OVER;
    if over <= 0.0 {
        return sample;
    }
    let left = 0.99 - SOFT_OVER;
    sample.signum() * (SOFT_OVER + left * (over / left).tanh())
}
