//! Makes a piece of a sound longer or shorter without changing its pitch.
//!
//! The new piece is put together from short overlapping bits of the old one. Each bit is taken
//! from near where it should come from, at the place where it goes on best from the bit before
//! it. The beginning and the end are the old sound itself, so that they stay as hard as they
//! were.

use std::ops::Range;

/// How long a bit is, how far from its place it may be taken, and how much of the beginning and
/// of the end is the old sound itself and how long that takes to fade into the rest (seconds).
const BIT_S: f32 = 0.050;
const STRAYS_S: f32 = 0.012;
const EDGE_S: [f32; 2] = [0.060, 0.040];

/// The `piece` of `sound` (samples of one channel at `rate` a second) made `length` samples long.
pub fn stretched(sound: &[f32], rate: u32, piece: Range<usize>, length: usize) -> Vec<f32> {
    let samples = |seconds: f32| (seconds * rate as f32) as usize;
    let step = samples(BIT_S) / 2;
    let (whole, strays) = (step * 2, samples(STRAYS_S) as isize);
    let (from, to) = (piece.start.min(sound.len()), piece.end.min(sound.len()));
    if step == 0 || from >= to || length == 0 {
        return vec![0.0; length];
    }
    // The old sound from `at` samples after the beginning of the piece. There is nothing before it.
    let old = |at: isize| -> f32 {
        let sample = usize::try_from(at).ok().and_then(|at| sound.get(from + at));
        sample.copied().unwrap_or(0.0)
    };
    let shape: Vec<f32> = (0..whole)
        .map(|at| {
            let turn = std::f32::consts::TAU * (at as f32 + 0.5) / whole as f32;
            0.5 - 0.5 * turn.cos()
        })
        .collect();
    let mut out = vec![0.0; length];
    let mut shares = vec![0.0; length];
    let mut last: Option<isize> = None;
    let pace = (to - from) as f64 / length as f64;
    for bit in 0..=length.div_ceil(step) {
        let wanted = (bit as f64 * step as f64 * pace).round() as isize - step as isize;
        let best = last.map_or(wanted, |last| {
            let follows: Vec<f32> = (0..whole as isize)
                .map(|at| old(last + step as isize + at))
                .collect();
            let like = |start: isize| {
                let (mut both, mut own) = (0.0f32, 0.0f32);
                for (at, &follows) in follows.iter().enumerate() {
                    let sample = old(start + at as isize);
                    both += sample * follows;
                    own += sample * sample;
                }
                both / (own + 1e-6).sqrt()
            };
            (-strays..=strays)
                .step_by(2)
                .map(|stray| (like(wanted + stray), wanted + stray))
                .max_by(|a, b| a.0.total_cmp(&b.0))
                .map_or(wanted, |(_, start)| start)
        });
        for (at, &share) in shape.iter().enumerate() {
            let place = (bit * step + at).checked_sub(step);
            if let Some(place) = place.filter(|&place| place < length) {
                out[place] += old(best + at as isize) * share;
                shares[place] += share;
            }
        }
        last = Some(best);
    }
    for (sample, share) in out.iter_mut().zip(&shares) {
        *sample /= share.max(1e-3);
    }
    let [keeps, fades] = EDGE_S.map(samples);
    let edge = keeps + fades;
    if edge * 2 < length && edge * 2 < to - from {
        let share = |at: usize| {
            let faded = at.saturating_sub(keeps) as f32 / fades.max(1) as f32;
            faded.clamp(0.0, 1.0) * std::f32::consts::FRAC_PI_2
        };
        for at in 0..edge {
            let (new, old) = share(at).sin_cos();
            out[at] = out[at] * new + sound[from + at] * old;
            let end = length - 1 - at;
            out[end] = out[end] * new + sound[to - 1 - at] * old;
        }
    }
    out
}
