//! A person says a line as it should sound, and the takes of a voice are compared with it. The timbre does not count, only how the line is said:
//! pace, pauses, melody, strength. Given straight to the model, such a recording brings its own voice along (trial in .github/scripts/guide.py on
//! the branch tone-guide): here it only sets the controls and tells which take is the closest.
use crate::audio;
use serde::{Deserialize, Serialize};

const POINTS: usize = 48;
const R: usize = 8000;
/// 20 ms.
const HOP: usize = 160;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Performance {
    pub seconds: f32,
    /// Letters in a second of speech, without the pauses.
    pub pace: f32,
    /// How much of the time is silence between the words, from 0 to 1.
    pub pauses: f32,
    /// How much of the speech has a note. Very little in a whisper.
    pub voiced: f32,
    /// How far the notes go from their middle, in semitones.
    pub moves: f32,
    /// The notes along the line, in semitones from their middle.
    pub melody: Vec<f32>,
    /// The strength along the line, in decibels from its middle.
    pub force: Vec<f32>,
}

pub fn analyze(x: &[f32], text: &str) -> Option<Performance> {
    let x = audio::ricampiona(&audio::rifila(x), audio::SR, R as u32).ok()?;
    let (win, low) = (R * 45 / 1000, R / 65);
    let frames = x.len().checked_sub(win + low)? / HOP;
    if frames < 20 {
        return None;
    }
    let mut db: Vec<f32> = Vec::with_capacity(frames);
    let mut note: Vec<Option<f32>> = Vec::with_capacity(frames);
    for i in (0..frames).map(|k| k * HOP) {
        let a = &x[i..i + win];
        let ea: f32 = a.iter().map(|v| v * v).sum();
        db.push(10.0 * (ea / win as f32 + 1e-10).log10());
        let corr: Vec<f32> = (0..=low).map(|lag| if lag < R / 450 { 0.0 } else {
            let b = &x[i + lag..i + lag + win];
            let eb: f32 = b.iter().map(|v| v * v).sum();
            a.iter().zip(b).map(|(p, q)| p * q).sum::<f32>() / (ea * eb).sqrt().max(1e-9)
        }).collect();
        let max = corr.iter().fold(0f32, |m, v| m.max(*v));
        note.push(if max < 0.6 { None } else {
            // The first peak that is almost the highest: the others are octaves below.
            (R / 450 + 1..low).find(|&l| corr[l] > 0.9 * max && corr[l] >= corr[l - 1] && corr[l] >= corr[l + 1]).map(|l| 12.0 * (R as f32 / l as f32 / 100.0).log2())
        });
    }
    // Loud and quiet are relative to this recording: every microphone has its own level.
    let mut sorted = db.clone();
    sorted.sort_by(f32::total_cmp);
    let loud = sorted[frames * 95 / 100];
    if loud < -70.0 {
        return None;
    }
    let floor = loud - 32.0;
    let spoken: Vec<usize> = (0..frames).filter(|&k| db[k] > floor).collect();
    if spoken.len() < 15 {
        return None;
    }
    let (first, last) = (spoken[0], spoken[spoken.len() - 1]);
    let mut notes: Vec<f32> = spoken.iter().filter_map(|&k| note[k]).collect();
    notes.sort_by(f32::total_cmp);
    let middle = notes.get(notes.len() / 2).copied().unwrap_or(0.0);
    // Beyond an octave from the middle it is a mistake of the measure.
    let near: Vec<(usize, f32)> = spoken.iter().enumerate().filter_map(|(n, &k)| note[k].map(|v| (n, v - middle))).filter(|(_, v)| v.abs() < 12.0).collect();
    let voiced = notes.len() as f32 / spoken.len() as f32;
    let moves = (near.iter().map(|(_, v)| v * v).sum::<f32>() / near.len().max(1) as f32).sqrt();
    let strong: Vec<(usize, f32)> = spoken.iter().enumerate().map(|(n, &k)| (n, db[k])).collect();
    let mean = strong.iter().map(|s| s.1).sum::<f32>() / strong.len() as f32;
    let letters = text.chars().filter(|c| c.is_alphanumeric()).count() as f32;
    let time = |n: usize| (n * HOP) as f32 / R as f32;
    Some(Performance {
        seconds: time(last - first + 1), pace: letters / time(spoken.len()), pauses: 1.0 - spoken.len() as f32 / (last - first + 1) as f32, voiced, moves,
        melody: if near.len() < 8 { vec![0.0; POINTS] } else { along(&near, spoken.len()) }, force: along(&strong, spoken.len()).into_iter().map(|v| v - mean).collect(),
    })
}
/// A curve with a fixed number of points: each is the mean of what is around it, more for what is nearer.
fn along(v: &[(usize, f32)], length: usize) -> Vec<f32> {
    let wide = length as f32 / POINTS as f32;
    (0..POINTS).map(|p| {
        let at = (p as f32 + 0.5) * wide;
        let (s, w) = v.iter().fold((0f32, 1e-9f32), |(s, w), (n, x)| { let g = (-((*n as f32 - at) / wide).powi(2) / 2.0).exp() + 1e-6; (s + x * g, w + g) });
        s / w
    }).collect()
}

/// How different two ways of saying the same line are. Zero is the same; from about 1.2 they no longer resemble each other.
pub fn distance(a: &Performance, b: &Performance) -> f32 {
    let curve = |x: &[f32], y: &[f32]| (x.iter().zip(y).map(|(p, q)| (p - q).powi(2)).sum::<f32>() / POINTS as f32).sqrt();
    let parts = [
        // The speed can be corrected afterwards, so it counts less.
        (a.pace.max(1.0) / b.pace.max(1.0)).log2() * 1.4, (a.pauses - b.pauses) / 0.13, (a.voiced - b.voiced) / 0.22, (a.moves - b.moves) / 1.6,
        curve(&a.melody, &b.melody) / 2.6 * a.voiced.min(b.voiced).sqrt() * 1.3, curve(&a.force, &b.force) / 6.0,
    ];
    (parts.iter().map(|p| p * p).sum::<f32>() / parts.len() as f32).sqrt()
}

/// The controls of the director's desk, from -2 to 2, that ask a voice for this way of speaking. `usual` is how the voice speaks by itself.
pub fn controls(p: &Performance, usual: &Performance) -> [(&'static str, i32); 3] {
    let step = |v: f32, at: [f32; 4]| if v < at[0] { -2 } else if v < at[1] { -1 } else if v > at[3] { 2 } else if v > at[2] { 1 } else { 0 };
    let whole = |p: &Performance| p.pace * (1.0 - p.pauses);
    let pace = step(whole(p) / whole(usual).max(1.0), [0.68, 0.87, 1.15, 1.4]);
    let whisper = p.voiced < 0.28 && usual.voiced > 0.4;
    // In a whisper there are no notes to judge.
    let melody = if whisper { 0 } else { step(p.moves / usual.moves.max(0.8), [0.5, 0.75, 1.35, 1.85]) };
    [("pace", pace), ("force", if whisper { -2 } else { 0 }), ("melody", melody)]
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Syllables with a melody: `sway` semitones, `speed`, `key` in hertz, and noise in place of the notes for a whisper.
    fn sing(sway: f32, speed: f32, key: f32, whisper: bool) -> Vec<f32> {
        let mut r = fastrand::Rng::with_seed(4);
        let (mut phase, sr) = (0f32, audio::SR as f32);
        (0..(sr * 3.0 / speed) as usize).map(|i| {
            let t = i as f32 / sr * speed;
            phase += key * 2f32.powf(sway * (t * 2.1).sin() / 12.0) / sr;
            let shape = (t * 4.0 * std::f32::consts::PI).sin().abs().powf(0.4) * 0.3;
            shape * if whisper { r.f32() - 0.5 } else { (1..8).map(|k| (std::f32::consts::TAU * phase * k as f32).sin() / k as f32).sum::<f32>() * 0.5 }
        }).collect()
    }
    const TEXT: &str = "Una frase di prova lunga abbastanza";

    #[test]
    fn who_speaks_does_not_count_how_does() {
        let p = |s, v, k, w| analyze(&sing(s, v, k, w), TEXT).unwrap();
        let mine = p(4.0, 1.0, 110.0, false);
        let same = distance(&mine, &p(4.0, 1.0, 215.0, false));
        let quiet: Vec<f32> = sing(4.0, 1.0, 110.0, false).iter().map(|v| v * 0.05).collect();
        assert!(same < 0.35, "another speaker, same way: {same}");
        assert!(distance(&mine, &analyze(&quiet, TEXT).unwrap()) < 0.1, "the level of the microphone does not count");
        for (what, other) in [("flat", p(0.0, 1.0, 215.0, false)), ("whispered", p(4.0, 1.0, 215.0, true)), ("fast", p(4.0, 1.9, 215.0, false))] {
            assert!(distance(&mine, &other) > same + 0.2, "{what}: {} against {same}", distance(&mine, &other));
        }
    }
    #[test]
    fn controls_follow_the_performance() {
        let p = |s, v, w| analyze(&sing(s, v, 150.0, w), TEXT).unwrap();
        let usual = p(3.0, 1.0, false);
        let get = |x: &Performance| controls(x, &usual).map(|c| c.1);
        assert_eq!(get(&usual), [0, 0, 0]);
        assert!(get(&p(3.0, 0.6, false))[0] == -2 && get(&p(3.0, 1.6, false))[0] == 2);
        assert_eq!(get(&p(3.0, 1.0, true))[1], -2);
        assert!(get(&p(0.3, 1.0, false))[2] == -2 && get(&p(7.0, 1.0, false))[2] == 2);
        assert!(analyze(&[0.0; 48000], TEXT).is_none());
    }
}
