//! Voice tuning: every parameter that shapes a voice, saved with it and used everywhere the voice speaks.
//! The acting group reaches the model and needs a new recording. The others are applied to the recording, so they are heard at once.
use crate::audio::SR;
use serde::{Deserialize, Serialize};
use std::f32::consts::PI;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tuning {
    /// Standing direction, added to the direction of every tone.
    pub direction: String,
    pub adherence: f32,
    pub steps: usize,
    pub faithful: bool,
    pub seed: Option<u64>,
    /// -12 to 6 dB, compared with the other voices.
    pub volume: f64,
    #[serde(flatten)]
    pub sound: Sound,
}
impl Default for Tuning {
    fn default() -> Self {
        Self { direction: String::new(), adherence: 2.0, steps: 10, faithful: false, seed: None, volume: 0.0, sound: Sound::default() }
    }
}

/// What is applied after the recording.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Sound {
    pub speed: f64,
    /// Semitones.
    pub pitch: f64,
    /// Length of the silences inside a line: 1 leaves them as recorded.
    pub pauses: f32,
    /// Decibels at low, middle and high frequencies.
    pub warmth: f32,
    pub presence: f32,
    pub brightness: f32,
    /// The next four go from 0 to 100.
    pub evenness: f32,
    pub radio: f32,
    pub room: f32,
    pub room_size: f32,
}
impl Default for Sound {
    fn default() -> Self {
        Self { speed: 1.0, pitch: 0.0, pauses: 1.0, warmth: 0.0, presence: 0.0, brightness: 0.0, evenness: 0.0, radio: 0.0, room: 0.0, room_size: 40.0 }
    }
}

impl Tuning {
    /// Values may come from a shared voice set, so nothing is trusted.
    pub fn checked(mut self) -> Self {
        fn within(v: &mut f32, min: f32, max: f32, base: f32) {
            *v = if v.is_finite() { v.clamp(min, max) } else { base };
        }
        self.direction = self.direction.replace(['(', ')', '\n', '\r'], " ").trim().chars().take(200).collect();
        within(&mut self.adherence, 1.0, 5.0, 2.0);
        self.steps = self.steps.clamp(4, 50);
        self.volume = if self.volume.is_finite() { self.volume.clamp(-12.0, 6.0) } else { 0.0 };
        let s = &mut self.sound;
        s.speed = if s.speed.is_finite() { s.speed.clamp(0.5, 2.0) } else { 1.0 };
        s.pitch = if s.pitch.is_finite() { s.pitch.clamp(-8.0, 8.0) } else { 0.0 };
        within(&mut s.pauses, 0.3, 2.5, 1.0);
        for v in [&mut s.warmth, &mut s.presence, &mut s.brightness] {
            within(v, -10.0, 10.0, 0.0);
        }
        for v in [&mut s.evenness, &mut s.radio, &mut s.room, &mut s.room_size] {
            within(v, 0.0, 100.0, 0.0);
        }
        self
    }
}

impl Sound {
    /// Everything except speed and pitch, which are applied together with those of the single line.
    pub fn apply(&self, mut x: Vec<f32>) -> Vec<f32> {
        if x.is_empty() {
            return x;
        }
        if (self.pauses - 1.0).abs() > 0.01 {
            x = stretch_pauses(&x, self.pauses);
        }
        if self.warmth != 0.0 {
            Biquad::low_shelf(220.0, self.warmth).run(&mut x);
        }
        if self.presence != 0.0 {
            Biquad::peak(2800.0, 0.8, self.presence).run(&mut x);
        }
        if self.brightness != 0.0 {
            Biquad::high_shelf(6500.0, self.brightness).run(&mut x);
        }
        if self.evenness > 0.0 {
            compress(&mut x, self.evenness / 100.0);
        }
        if self.radio > 0.0 {
            old_radio(&mut x, self.radio / 100.0);
        }
        if self.room > 0.0 {
            x = reverb(&x, self.room / 100.0, self.room_size / 100.0);
        }
        x
    }
}

/// Second-order filter, from the formulas of R. Bristow-Johnson's Audio EQ Cookbook.
struct Biquad {
    b: [f32; 3],
    a: [f32; 2],
}
impl Biquad {
    fn new(b: [f32; 3], a: [f32; 3]) -> Self {
        Self { b: b.map(|v| v / a[0]), a: [a[1] / a[0], a[2] / a[0]] }
    }
    fn shelf(hz: f32, db: f32, high: bool) -> Self {
        let g = 10f32.powf(db / 40.0);
        let (sin, cos) = (2.0 * PI * hz / SR as f32).sin_cos();
        let slope = 2.0 * g.sqrt() * sin / 2.0 * std::f32::consts::SQRT_2;
        // The high shelf is the low one mirrored.
        let c = if high { -cos } else { cos };
        let m = if high { -1.0 } else { 1.0 };
        Self::new(
            [g * ((g + 1.0) - (g - 1.0) * c + slope), m * 2.0 * g * ((g - 1.0) - (g + 1.0) * c), g * ((g + 1.0) - (g - 1.0) * c - slope)],
            [(g + 1.0) + (g - 1.0) * c + slope, m * -2.0 * ((g - 1.0) + (g + 1.0) * c), (g + 1.0) + (g - 1.0) * c - slope],
        )
    }
    fn low_shelf(hz: f32, db: f32) -> Self {
        Self::shelf(hz, db, false)
    }
    fn high_shelf(hz: f32, db: f32) -> Self {
        Self::shelf(hz, db, true)
    }
    fn peak(hz: f32, q: f32, db: f32) -> Self {
        let g = 10f32.powf(db / 40.0);
        let (sin, cos) = (2.0 * PI * hz / SR as f32).sin_cos();
        let al = sin / (2.0 * q);
        Self::new([1.0 + al * g, -2.0 * cos, 1.0 - al * g], [1.0 + al / g, -2.0 * cos, 1.0 - al / g])
    }
    fn pass(hz: f32, high: bool) -> Self {
        let (sin, cos) = (2.0 * PI * hz / SR as f32).sin_cos();
        let al = sin / std::f32::consts::SQRT_2;
        let k = if high { 1.0 + cos } else { 1.0 - cos };
        Self::new([k / 2.0, if high { -k } else { k }, k / 2.0], [1.0 + al, -2.0 * cos, 1.0 - al])
    }
    fn run(&self, x: &mut [f32]) {
        let (mut s1, mut s2) = (0f32, 0f32);
        for v in x {
            let y = self.b[0] * *v + s1;
            s1 = self.b[1] * *v - self.a[0] * y + s2;
            s2 = self.b[2] * *v - self.a[1] * y;
            *v = y;
        }
    }
}

/// Lengthens or shortens the silences longer than 160 ms, leaving 60 ms untouched on both sides.
fn stretch_pauses(x: &[f32], k: f32) -> Vec<f32> {
    const FRAME: usize = SR as usize / 100;
    const EDGE: usize = 6;
    let level: Vec<f32> = x.chunks(FRAME).map(|c| (c.iter().map(|v| v * v).sum::<f32>() / c.len() as f32).sqrt()).collect();
    let quiet = level.iter().fold(0f32, |a, v| a.max(*v)) * 0.018;
    let mut out = Vec::with_capacity(x.len());
    let mut i = 0;
    while i < level.len() {
        let end = (i..level.len()).find(|&j| level[j] > quiet).unwrap_or(level.len());
        let inner = i > 0 && end < level.len() && end - i >= 16;
        if inner {
            let (from, to) = ((i + EDGE) * FRAME, (end - EDGE) * FRAME);
            let middle = &x[from..to];
            let target = (((end - i) as f32 * k - 2.0 * EDGE as f32).max(2.0) * FRAME as f32) as usize;
            out.extend_from_slice(&x[i * FRAME..from]);
            // The middle is background noise: repeated back and forth it has no clicks.
            out.extend((0..target).map(|n| {
                let p = n % (2 * middle.len());
                middle[if p < middle.len() { p } else { 2 * middle.len() - 1 - p }]
            }));
            out.extend_from_slice(&x[to..end * FRAME]);
            i = end;
        } else {
            let to = (end + 1).min(level.len());
            out.extend_from_slice(&x[i * FRAME..(to * FRAME).min(x.len())]);
            i = to;
        }
    }
    out
}

/// Brings loud and soft words closer. The threshold follows the level of the speech.
fn compress(x: &mut [f32], amount: f32) {
    let voiced: Vec<f32> = x.iter().map(|v| v * v).filter(|v| *v > 1e-6).collect();
    let rms = (voiced.iter().sum::<f32>() / voiced.len().max(1) as f32).sqrt().max(1e-5);
    let threshold = 20.0 * rms.log10() - 14.0 * amount;
    let slope = 1.0 - 1.0 / (1.0 + 5.0 * amount);
    let (attack, release) = ((-1.0 / (0.006 * SR as f32)).exp(), (-1.0 / (0.14 * SR as f32)).exp());
    let mut envelope = 0f32;
    for v in x {
        let level = v.abs();
        let c = if level > envelope { attack } else { release };
        envelope = c * envelope + (1.0 - c) * level;
        let over = 20.0 * envelope.max(1e-6).log10() - threshold;
        if over > 0.0 {
            *v *= 10f32.powf(-over * slope / 20.0);
        }
    }
}

/// Narrow band and a little saturation, mixed with the clean voice.
fn old_radio(x: &mut [f32], amount: f32) {
    let mut y = x.to_vec();
    for _ in 0..2 {
        Biquad::pass(420.0, true).run(&mut y);
        Biquad::pass(3000.0, false).run(&mut y);
    }
    let peak = y.iter().fold(1e-5f32, |a, v| a.max(v.abs()));
    for (v, w) in x.iter_mut().zip(y) {
        let dirty = (w / peak * 3.5).tanh() * peak * 0.8;
        *v = *v * (1.0 - amount) + dirty * amount;
    }
}

/// Freeverb: eight comb filters in parallel, then four all-pass filters. The tail is part of the result.
fn reverb(x: &[f32], amount: f32, size: f32) -> Vec<f32> {
    let tail = ((0.35 + 2.4 * size * size) * SR as f32) as usize;
    let feedback = 0.62 + 0.32 * size;
    let scaled = |n: usize| (n as f32 * SR as f32 / 44_100.0 * (0.55 + 0.45 * size)) as usize;
    let delay = (SR as f32 * (0.004 + 0.022 * size)) as usize;
    let mut wet = vec![0f32; x.len() + tail];
    for n in [1116, 1188, 1277, 1356, 1422, 1491, 1557, 1617] {
        let (mut line, mut i, mut soft) = (vec![0f32; scaled(n)], 0, 0f32);
        for (t, w) in wet.iter_mut().enumerate() {
            let input = t.checked_sub(delay).and_then(|t| x.get(t)).copied().unwrap_or(0.0);
            let y = line[i];
            soft = y * 0.72 + soft * 0.28;
            line[i] = input + soft * feedback;
            i = (i + 1) % line.len();
            *w += y * 0.125;
        }
    }
    for n in [556, 441, 341, 225] {
        let (mut line, mut i) = (vec![0f32; scaled(n)], 0);
        for w in wet.iter_mut() {
            let y = line[i];
            line[i] = *w + y * 0.5;
            *w = y - *w * 0.5;
            i = (i + 1) % line.len();
        }
    }
    let n = wet.len();
    let level = 0.9 * amount * amount + 0.25 * amount;
    wet.iter_mut().enumerate().for_each(|(i, w)| {
        let fade = ((n - i) as f32 / (tail as f32 * 0.5)).min(1.0);
        *w = *w * level * fade + x.get(i).copied().unwrap_or(0.0) * (1.0 - 0.35 * amount);
    });
    wet
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two words separated by 300 ms of silence.
    fn words(hz: f32) -> Vec<f32> {
        let n = SR as usize;
        (0..n).map(|i| if (n / 3..n / 3 + n * 3 / 10).contains(&i) { 0.0 } else { (2.0 * PI * hz * i as f32 / n as f32).sin() * 0.3 }).collect()
    }
    fn rms(x: &[f32]) -> f32 {
        (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt()
    }
    fn gain(hz: f32, s: Sound) -> f32 {
        20.0 * (rms(&s.apply(words(hz))) / rms(&words(hz))).log10()
    }

    #[test]
    fn neutral_changes_nothing() {
        assert_eq!(Sound::default().apply(words(200.0)), words(200.0));
        assert!(Sound::default().apply(vec![]).is_empty());
    }
    #[test]
    fn tone_controls_move_their_own_band() {
        let d = Sound::default;
        assert!((gain(60.0, Sound { warmth: 6.0, ..d() }) - 6.0).abs() < 0.6);
        assert!(gain(8000.0, Sound { warmth: 6.0, ..d() }).abs() < 0.3);
        assert!((gain(2800.0, Sound { presence: -6.0, ..d() }) + 6.0).abs() < 0.6);
        assert!((gain(15000.0, Sound { brightness: 6.0, ..d() }) - 6.0).abs() < 0.8);
        assert!(gain(200.0, Sound { brightness: 6.0, ..d() }).abs() < 0.3);
        assert!(gain(100.0, Sound { radio: 100.0, ..d() }) < -12.0);
    }
    #[test]
    fn pauses_and_room_change_the_length() {
        let x = words(200.0);
        let ms = |k: f32| (Sound { pauses: k, ..Default::default() }.apply(x.clone()).len() as f32 - x.len() as f32) / SR as f32 * 1000.0;
        assert!((ms(2.0) - 300.0).abs() < 30.0, "{}", ms(2.0));
        assert!((ms(0.5) + 150.0).abs() < 30.0, "{}", ms(0.5));
        let y = Sound { room: 60.0, room_size: 90.0, ..Default::default() }.apply(x.clone());
        assert!(y.len() > x.len() + SR as usize);
        assert!(rms(&y[x.len()..x.len() + 9600]) > 1e-3 && y.iter().all(|v| v.is_finite() && v.abs() < 2.0));
    }
    #[test]
    fn evenness_reduces_the_distance_between_loud_and_soft() {
        let n = SR as usize;
        let x: Vec<f32> = (0..2 * n).map(|i| (2.0 * PI * 200.0 * i as f32 / n as f32).sin() * if i < n { 0.5 } else { 0.05 }).collect();
        let distance = |x: &[f32]| rms(&x[n / 2..n]) / rms(&x[n + n / 2..]);
        assert!(distance(&Sound { evenness: 100.0, ..Default::default() }.apply(x.clone())) < distance(&x) * 0.4);
    }
    #[test]
    fn values_from_others_are_checked() {
        let t: Tuning = serde_json::from_str(r#"{"adherence":99,"steps":9999,"pitch":-80,"room":1e30,"direction":"calm) (loud\nnow"}"#).unwrap();
        let t = t.checked();
        assert_eq!((t.adherence, t.steps, t.sound.pitch, t.sound.room), (5.0, 50, -8.0, 100.0));
        assert_eq!(t.direction, "calm   loud now");
        assert_eq!(serde_json::from_str::<Tuning>("{}").unwrap(), Tuning::default());
        assert_eq!(serde_json::from_value::<Tuning>(serde_json::to_value(&t).unwrap()).unwrap(), t);
    }
}
