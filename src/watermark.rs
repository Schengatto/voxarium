//! A mark inside the sound itself, for when the information in the file is lost: converting or trimming a file does not remove it.
//! The energy of small tiles, a sixth of an octave wide and 85 milliseconds long, is moved up or down by about one decibel
//! following a fixed pattern. It is too little to be heard, but over a couple of seconds the pattern stands out from chance.
//! It says "made with Voxarium" and nothing else: no name, computer or date.
use crate::audio::{SR, ricampiona};
use anyhow::Result;
use realfft::RealFftPlanner;
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::sync::LazyLock;

const SIZE: usize = 2048;
const HOP: usize = SIZE / 2;
const BANDS: usize = 22;
const LOW: f32 = 450.0;
const HIGH: f32 = 6300.0;
/// Frames in a tile, and tiles before the pattern starts again.
const LONG: usize = 4;
const PERIOD: usize = 32;
const STRENGTH_DB: f32 = 1.5;
/// Far beyond what unmarked audio reaches: see the tests.
const CERTAIN: f32 = 6.0;

static PATTERN: LazyLock<Vec<[f32; BANDS]>> = LazyLock::new(|| {
    (0..PERIOD).map(|t| {
        let h = Sha256::digest(format!("voxarium watermark 1/{t}"));
        std::array::from_fn(|b| if h[b / 8] >> (b % 8) & 1 == 1 { 1.0 } else { -1.0 })
    }).collect()
});
/// Band of each frequency of the transform.
static BAND: LazyLock<Vec<Option<usize>>> = LazyLock::new(|| {
    (0..=SIZE / 2).map(|i| {
        let f = i as f32 * SR as f32 / SIZE as f32;
        (LOW..HIGH).contains(&f).then(|| ((f / LOW).ln() / (HIGH / LOW).ln() * BANDS as f32) as usize)
    }).collect()
});
static WINDOW: LazyLock<Vec<f32>> = LazyLock::new(|| (0..SIZE).map(|i| (std::f32::consts::PI * (i as f32 + 0.5) / SIZE as f32).sin()).collect());

pub fn embed(x: &[f32]) -> Vec<f32> {
    let mut p = RealFftPlanner::<f32>::new();
    let (fwd, inv) = (p.plan_fft_forward(SIZE), p.plan_fft_inverse(SIZE));
    let (mut time, mut freq) = (fwd.make_input_vec(), fwd.make_output_vec());
    let up = 10f32.powf(STRENGTH_DB / 20.0);
    let at = |i: isize| if i >= 0 { x.get(i as usize).copied().unwrap_or(0.0) } else { 0.0 };
    let mut y = vec![0f32; x.len()];
    for f in 0..x.len().div_ceil(HOP) + 1 {
        let from = (f as isize - 1) * HOP as isize;
        time.iter_mut().enumerate().for_each(|(i, v)| *v = at(from + i as isize) * WINDOW[i]);
        fwd.process(&mut time, &mut freq).unwrap();
        let tile = &PATTERN[f / LONG % PERIOD];
        for (c, b) in freq.iter_mut().zip(BAND.iter()) {
            if let Some(b) = b {
                *c *= if tile[*b] > 0.0 { up } else { 1.0 / up };
            }
        }
        (freq[0].im, freq[SIZE / 2].im) = (0.0, 0.0);
        inv.process(&mut freq, &mut time).unwrap();
        for (i, v) in time.iter().enumerate() {
            let k = from + i as isize;
            if k >= 0 && (k as usize) < y.len() {
                y[k as usize] += v * WINDOW[i] / SIZE as f32;
            }
        }
    }
    y
}

#[derive(Debug, Serialize)]
pub struct Trace {
    pub found: bool,
    /// How far the pattern stands out, in standard deviations. Unmarked audio stays below 5.
    pub score: f32,
    pub seconds: f32,
}

pub fn detect(x: &[f32], rate: u32) -> Result<Trace> {
    let x = if rate == SR { x.to_vec() } else { ricampiona(x, rate, SR)? };
    let seconds = x.len() as f32 / SR as f32;
    let fwd = RealFftPlanner::<f32>::new().plan_fft_forward(SIZE);
    let (mut time, mut freq) = (fwd.make_input_vec(), fwd.make_output_vec());
    // Level of every band in every frame.
    let mut level: Vec<[f32; BANDS]> = Vec::new();
    for w in x.windows(SIZE).step_by(HOP).take(20_000) {
        time.iter_mut().zip(w).zip(WINDOW.iter()).for_each(|((t, v), w)| *t = v * w);
        fwd.process(&mut time, &mut freq).unwrap();
        let mut e = [1e-9f32; BANDS];
        for (c, b) in freq.iter().zip(BAND.iter()) {
            if let Some(b) = b {
                e[*b] += c.norm_sqr();
            }
        }
        level.push(e.map(|v| 10.0 * v.log10()));
    }
    let n = level.len();
    if n < 2 * LONG {
        return Ok(Trace { found: false, score: 0.0, seconds });
    }
    // Speech moves slowly across bands and time: what is left after removing the surroundings is mostly chance, plus the pattern.
    let near = |v: &dyn Fn(usize) -> f32, i: usize, r: usize, n: usize| { let (a, z) = (i.saturating_sub(r), (i + r + 1).min(n)); (a..z).map(v).sum::<f32>() / (z - a) as f32 };
    let flat: Vec<[f32; BANDS]> = level.iter().map(|l| std::array::from_fn(|b| l[b] - near(&|k| l[k], b, 2, BANDS))).collect();
    let rest: Vec<[f32; BANDS]> = (0..n).map(|t| std::array::from_fn(|b| (flat[t][b] - near(&|k| flat[k][b], t, 10, n)).clamp(-4.0, 4.0))).collect();
    // The file may have been cut anywhere: every starting point is tried, and the best is compared with all the others.
    let all: Vec<f32> = (0..LONG * PERIOD).map(|o| rest.iter().enumerate().map(|(t, r)| {
        let tile = &PATTERN[(t + o) / LONG % PERIOD];
        r.iter().zip(tile).map(|(a, b)| a * b).sum::<f32>()
    }).sum()).collect();
    let (best, top) = all.iter().copied().enumerate().max_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
    let others: Vec<f32> = all.iter().enumerate().filter(|(i, _)| { let d = i.abs_diff(best); d.min(all.len() - d) >= 2 * LONG }).map(|x| *x.1).collect();
    let mean = others.iter().sum::<f32>() / others.len() as f32;
    let spread = (others.iter().map(|v| (v - mean).powi(2)).sum::<f32>() / others.len() as f32).sqrt();
    let score = if spread > 0.0 { (top - mean) / spread } else { 0.0 };
    Ok(Trace { found: score >= CERTAIN, score, seconds })
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// Something between a voice and noise, different for every seed.
    pub fn murmur(seed: u64, seconds: f32) -> Vec<f32> {
        let mut r = fastrand::Rng::with_seed(seed);
        let (mut phase, mut hiss) = (0f32, 0f32);
        let (a, b, c) = (r.f32() * 6.0, 2.0 + r.f32() * 3.0, 100.0 + r.f32() * 120.0);
        (0..(seconds * SR as f32) as usize).map(|i| {
            let t = i as f32 / SR as f32;
            phase += c * (1.0 + 0.15 * (t * b + a).sin()) / SR as f32;
            hiss = 0.6 * hiss + 0.4 * (r.f32() - 0.5);
            let tone: f32 = (1..40).map(|k| (std::f32::consts::TAU * phase * k as f32).sin() / k as f32 * (1.0 + (t * b * 0.7 + k as f32 * 0.4).sin())).sum();
            (tone * 0.08 + hiss * 0.12) * (0.55 + 0.45 * (t * 9.0 + a).sin()) * 0.6
        }).collect()
    }

    #[test]
    fn found_when_present_and_only_then() {
        for s in 0..12 {
            let x = murmur(s, 5.0);
            assert!(detect(&x, SR).unwrap().score < 5.0, "{s}");
            let y = embed(&x);
            assert!(detect(&y, SR).unwrap().found, "{s}: {:?}", detect(&y, SR));
            // Cut at the start, quieter, and at another sample rate.
            let cut: Vec<f32> = y[31_234..].iter().map(|v| v * 0.3).collect();
            assert!(detect(&ricampiona(&cut, SR, 24_000).unwrap(), 24_000).unwrap().found, "{s}");
        }
    }
    #[test]
    fn instant_voices_carry_the_same_mark() {
        for (line, bits) in PATTERN.iter().zip(voice_text::mark::PATTERN) {
            assert_eq!(line.iter().enumerate().fold(0, |n, (b, v)| n | u32::from(*v > 0.0) << b), bits);
        }
        for s in 0..12 {
            let x = ricampiona(&murmur(s, 6.0), SR, 22_050).unwrap();
            // Three sentences made one after the other, with a pause between them.
            let (mut y, mut from) = (Vec::new(), 0.0);
            for part in x.chunks(x.len().div_ceil(3)) {
                y.extend(voice_text::mark::mark(part, 22_050, from));
                y.extend(vec![0f32; 3969]);
                from = y.len() as f32 / 22_050.0;
            }
            assert!(detect(&y, 22_050).unwrap().found, "{s}: {:?}", detect(&y, 22_050));
            let one = voice_text::mark::mark(&x, 22_050, 0.0);
            let (e, d) = one.iter().zip(&x).fold((0f32, 0f32), |(e, d), (y, x)| (e + x * x, d + (y - x).powi(2)));
            assert!(d / e < 0.05 && d / e > 0.001, "{}", d / e);
        }
    }
    #[test]
    fn chance_stays_far_from_certainty() {
        let top = (100..260).map(|s| detect(&murmur(s, 2.0 + (s % 9) as f32), SR).unwrap().score).fold(0f32, f32::max);
        println!("highest score without a mark: {top:.2}");
        assert!(top < 5.0, "{top}");
    }
    #[test]
    fn it_does_not_change_the_level() {
        let x = murmur(3, 4.0);
        let (e, d) = embed(&x).iter().zip(&x).fold((0f32, 0f32), |(e, d), (y, x)| (e + x * x, d + (y - x).powi(2)));
        assert!(d / e < 0.05, "{}", d / e);
    }
}
