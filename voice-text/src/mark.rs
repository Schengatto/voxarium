//! The inaudible mark that says "made with AI, with Voxarium", put into the sound while an instant voice speaks. It is the same mark as
//! in every file Voxarium exports (src/watermark.rs), written without other libraries so that it stays small inside the apps.

/// One line for every 85 milliseconds, one bit for every band. A test in Voxarium checks that it is the pattern it looks for.
pub const PATTERN: [u32; 32] = [
    0x11e557, 0x2faac5, 0x3c05bf, 0x0255e4, 0x24400d, 0x3697d1, 0x0a9466, 0x2e18b4,
    0x1b5d01, 0x17561e, 0x11746b, 0x00d91d, 0x1d1ba0, 0x241481, 0x2cba97, 0x21eb19,
    0x0c6b77, 0x36d3cf, 0x287bd9, 0x0af610, 0x058ff8, 0x018783, 0x131e7c, 0x3543a3,
    0x0b3d78, 0x136f6e, 0x155742, 0x398636, 0x2ae01e, 0x075882, 0x1a7a03, 0x242b6c,
];
pub const BANDS: usize = 22;
const LOW: f32 = 450.0;
const HIGH: f32 = 6300.0;
/// Seconds between two frames, and frames in a line of the pattern.
const STEP: f32 = 1024.0 / 48_000.0;
const LONG: usize = 4;
const STRENGTH_DB: f32 = 1.5;

/// `from`: where this piece begins in what is being said, in seconds, so that the pattern goes on from one sentence to the next.
pub fn mark(x: &[f32], rate: u32, from: f32) -> Vec<f32> {
    let size = ((2048.0 * rate as f32 / 48_000.0) as usize).next_power_of_two().max(256);
    let (hop, up) = (size / 2, 10f32.powf(STRENGTH_DB / 20.0));
    let window: Vec<f32> = (0..size).map(|i| (std::f32::consts::PI * (i as f32 + 0.5) / size as f32).sin()).collect();
    let band: Vec<Option<usize>> = (0..=hop).map(|i| {
        let f = i as f32 * rate as f32 / size as f32;
        (LOW..HIGH).contains(&f).then(|| ((f / LOW).ln() / (HIGH / LOW).ln() * BANDS as f32) as usize)
    }).collect();
    let turns: Vec<(f32, f32)> = (0..hop).map(|i| { let a = -std::f32::consts::TAU * i as f32 / size as f32; (a.cos(), a.sin()) }).collect();
    let mut y = vec![0f32; x.len()];
    for f in 0..x.len().div_ceil(hop) + 1 {
        let first = f as isize * hop as isize - hop as isize;
        let mut z: Vec<(f32, f32)> = (0..size).map(|i| (usize::try_from(first + i as isize).ok().and_then(|k| x.get(k)).copied().unwrap_or(0.0) * window[i], 0.0)).collect();
        transform(&mut z, &turns, false);
        let line = PATTERN[((from + (f * hop) as f32 / rate as f32) / STEP + 0.5) as usize / LONG % PATTERN.len()];
        for i in 1..hop {
            if let Some(b) = band[i] {
                let g = if line >> b & 1 == 1 { up } else { 1.0 / up };
                for k in [i, size - i] {
                    z[k] = (z[k].0 * g, z[k].1 * g);
                }
            }
        }
        transform(&mut z, &turns, true);
        for (i, v) in z.iter().enumerate() {
            if let Some(o) = usize::try_from(first + i as isize).ok().and_then(|k| y.get_mut(k)) {
                *o += v.0 * window[i] / size as f32;
            }
        }
    }
    y
}

/// The Fourier transform, for sizes that are powers of two. Going back, the result is `size` times larger.
fn transform(z: &mut [(f32, f32)], turns: &[(f32, f32)], back: bool) {
    let n = z.len();
    let bits = n.trailing_zeros();
    for i in 0..n {
        let j = i.reverse_bits() >> (usize::BITS - bits);
        if i < j {
            z.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        for start in (0..n).step_by(len) {
            for k in 0..len / 2 {
                let (c, s) = turns[k * n / len];
                let s = if back { -s } else { s };
                let (a, b) = (z[start + k], z[start + k + len / 2]);
                let b = (b.0 * c - b.1 * s, b.0 * s + b.1 * c);
                (z[start + k], z[start + k + len / 2]) = ((a.0 + b.0, a.1 + b.1), (a.0 - b.0, a.1 - b.1));
            }
        }
        len *= 2;
    }
}
