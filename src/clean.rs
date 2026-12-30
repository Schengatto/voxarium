//! Cleans a recording before it becomes a voice. Noise goes with DeepFilterNet3, which is inside the program; music, applause and everything that is
//! not a voice go with Kim Vocal 2, a separation network downloaded the first time. Both run on the processor, and nothing leaves the computer.
use crate::app::App;
use crate::audio::{SR, ricampiona};
use crate::scarica::{Cosa, Scaricatore, Voce};
use crate::tr;
use anyhow::{Context, Result, anyhow, bail};
use realfft::{RealFftPlanner, num_complex::Complex32};
use std::path::{Path, PathBuf};
use tract_onnx::prelude::*;

/// The author published it under the MIT license: github.com/KimberleyJensen/Mel-Band-Roformer-Vocal-Model/issues/18
const URL: &str = "https://github.com/TRvlvr/model_repo/releases/download/all_public_uvr_models/Kim_Vocal_2.onnx";
const SHA: &str = "ce74ef3b6a6024ce44211a07be9cf8bc6d87728cc852a68ab34eb8e58cde9c8b";
const BYTES: u64 = 66_759_214;
/// A little more than the longest sample of a voice.
pub const LONGEST: f32 = 32.0;

pub struct Cleaner {
    loader: Scaricatore,
    one: std::sync::Mutex<()>,
}
impl Default for Cleaner {
    fn default() -> Self {
        Self { loader: Scaricatore::new(), one: std::sync::Mutex::default() }
    }
}
fn file(app: &App) -> PathBuf {
    app.impostazioni.lock().unwrap().modelli.join("clean").join("Kim_Vocal_2.onnx")
}
pub fn ready(app: &App) -> bool {
    file(app).metadata().is_ok_and(|m| m.len() == BYTES)
}

/// One channel at 48 kHz in, the same length out.
pub fn clean(app: &App, x: &[f32], music: bool) -> Result<Vec<f32>> {
    if x.len() as f32 / SR as f32 > LONGEST {
        bail!(tr!("Scegli prima il pezzo da usare: si puliscono al massimo 30 secondi.", "Choose the part to use first: 30 seconds at most can be cleaned."));
    }
    let _one = app.cleaner.one.lock().unwrap_or_else(|e| e.into_inner());
    let mut y = x.to_vec();
    if music {
        if !ready(app) {
            let (f, l) = (file(app), &app.cleaner.loader);
            l.vai(vec![Cosa::File(vec![Voce::pinned(URL.into(), f.clone(), BYTES, SHA.into(), "Kim Vocal 2".into())])], f.parent().unwrap().parent().unwrap(), || Ok(()));
            if !ready(app) {
                return Err(anyhow!("{}", l.stato.lock().unwrap().errore)).context(tr!("Non riesco a scaricare lo strumento che toglie la musica: controlla la connessione.", "The tool that removes music can't be downloaded: check the connection."));
            }
        }
        y = voice_only(&y, &file(app)).map_err(|e| anyhow!("{e:#}")).context(tr!("La pulizia non è riuscita.", "The cleaning failed."))?;
    }
    denoise(&y).map_err(|e| anyhow!("{e:#}")).context(tr!("La pulizia non è riuscita.", "The cleaning failed."))
}

fn denoise(x: &[f32]) -> Result<Vec<f32>> {
    use deep_filter_rt::tract::DfTract;
    let mut d = DfTract::default();
    // Some of the background stays, very low: a silence that is too perfect makes the voice sound cut out.
    d.set_atten_lim(34.0);
    let (hop, late) = (d.hop_size, d.delay());
    let mut padded = x.to_vec();
    padded.resize((x.len() + late).next_multiple_of(hop), 0.0);
    let mut out = Vec::with_capacity(padded.len());
    let mut y = ndarray::Array2::zeros((1, hop));
    for c in padded.chunks_exact(hop) {
        d.process(ndarray::ArrayView2::from_shape((1, hop), c)?, y.view_mut()).map_err(|e| anyhow!("{e:#}"))?;
        out.extend(y.iter().copied());
    }
    out.drain(..late);
    out.truncate(x.len());
    Ok(out)
}

// The network sees pieces of 5.9 seconds of a stereo spectrogram at 44.1 kHz. These numbers are part of how it was trained.
const RATE: u32 = 44_100;
const SIZE: usize = 7680;
const HOP: usize = 1024;
const BINS: usize = 3072;
const FRAMES: usize = 256;
const EDGE: usize = SIZE / 2;
const PIECE: usize = HOP * (FRAMES - 1);
const USED: usize = PIECE - 2 * EDGE;
const LEVEL: f32 = 1.009;

fn voice_only(x: &[f32], model: &Path) -> Result<Vec<f32>> {
    let wide = ricampiona(x, SR, RATE)?;
    let net = tract_onnx::onnx().model_for_path(model)?.with_input_fact(0, f32::fact([1, 4, BINS, FRAMES]).into())?.into_optimized()?.into_runnable()?;
    let starts: Vec<usize> = (0..wide.len()).step_by(USED).collect();
    let workers = std::thread::available_parallelism().map_or(1, |n| n.get() / 2).clamp(1, 4);
    let mut out = vec![0f32; starts.len() * USED];
    let next = std::sync::atomic::AtomicUsize::new(0);
    let slots: Vec<std::sync::Mutex<&mut [f32]>> = out.chunks_mut(USED).map(std::sync::Mutex::new).collect();
    std::thread::scope(|s| {
        let all: Vec<_> = (0..workers.min(starts.len())).map(|_| s.spawn(|| -> Result<()> {
            loop {
                let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let Some(&from) = starts.get(i) else { return Ok(()) };
                let y = piece(&wide, from, |t| Ok(net.run(tvec!(t.into()))?.remove(0).into_tensor()))?;
                slots[i].lock().unwrap().copy_from_slice(&y);
            }
        })).collect();
        all.into_iter().try_for_each(|h| h.join().map_err(|_| anyhow!("thread"))?)
    })?;
    drop(slots);
    out.truncate(wide.len());
    let mut y = ricampiona(&out, RATE, SR)?;
    y.resize(x.len(), 0.0);
    Ok(y)
}
fn piece(x: &[f32], from: usize, run: impl Fn(Tensor) -> Result<Tensor>) -> Result<Vec<f32>> {
    let window: Vec<f32> = (0..SIZE).map(|i| 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / SIZE as f32).cos()).collect();
    let mut p = RealFftPlanner::<f32>::new();
    let (fwd, inv) = (p.plan_fft_forward(SIZE), p.plan_fft_inverse(SIZE));
    // The piece, with a margin on both sides, and mirrored beyond its ends.
    let at = |i: isize| {
        let n = PIECE as isize;
        let i = if i < 0 { -i } else if i >= n { 2 * n - 2 - i } else { i };
        usize::try_from(from as isize + i - EDGE as isize).ok().and_then(|k| x.get(k)).copied().unwrap_or(0.0)
    };
    let mut a = tract_ndarray::Array4::<f32>::zeros((1, 4, BINS, FRAMES));
    let (mut time, mut freq) = (fwd.make_input_vec(), fwd.make_output_vec());
    for k in 0..FRAMES {
        time.iter_mut().enumerate().for_each(|(i, v)| *v = at((k * HOP + i) as isize - EDGE as isize) * window[i]);
        fwd.process(&mut time, &mut freq)?;
        for (q, c) in freq.iter().enumerate().take(BINS).skip(3) {
            for side in [0, 2] {
                (a[[0, side, q, k]], a[[0, side + 1, q, k]]) = (c.re, c.im);
            }
        }
    }
    let r = run(a.into_tensor())?;
    let r = r.to_plain_array_view::<f32>()?;
    let (mut y, mut w) = (vec![0f32; PIECE + SIZE], vec![0f32; PIECE + SIZE]);
    for k in 0..FRAMES {
        freq.fill(Complex32::default());
        for (q, c) in freq.iter_mut().enumerate().take(BINS).skip(1) {
            *c = Complex32::new((r[[0, 0, q, k]] + r[[0, 2, q, k]]) / 2.0, (r[[0, 1, q, k]] + r[[0, 3, q, k]]) / 2.0);
        }
        inv.process(&mut freq, &mut time)?;
        for (i, v) in time.iter().enumerate() {
            y[k * HOP + i] += v * window[i] / SIZE as f32;
            w[k * HOP + i] += window[i] * window[i];
        }
    }
    Ok((2 * EDGE..2 * EDGE + USED).map(|i| y[i] / w[i].max(1e-6) * LEVEL).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn error_db(x: &[f32], y: &[f32]) -> f32 {
        let (e, d) = x.iter().zip(y).fold((0f32, 0f32), |(e, d), (a, b)| (e + a * a, d + (a - b).powi(2)));
        10.0 * (d / e).log10()
    }
    #[test]
    fn pieces_join_without_a_seam() {
        // With a network that gives back what it gets, two pieces side by side are the original.
        let x: Vec<f32> = (0..2 * USED).map(|i| (i as f32 * 0.05).sin() * 0.4 + (i as f32 * 0.31).sin() * 0.2).collect();
        let y: Vec<f32> = [0, USED].iter().flat_map(|f| piece(&x, *f, Ok).unwrap()).map(|v| v / LEVEL).collect();
        assert!(error_db(&x[8000..2 * USED - 8000], &y[8000..2 * USED - 8000]) < -40.0, "{}", error_db(&x, &y));
    }
    #[test]
    fn noise_goes_and_the_length_stays() {
        let mut r = fastrand::Rng::with_seed(1);
        let x: Vec<f32> = (0..SR as usize * 3 + 77).map(|_| (r.f32() - 0.5) * 0.1).collect();
        let y = denoise(&x).unwrap();
        let level = |v: &[f32]| 10.0 * (v.iter().map(|a| a * a).sum::<f32>() / v.len() as f32).log10();
        assert_eq!(y.len(), x.len());
        assert!(level(&y[SR as usize..]) < level(&x) - 15.0, "{} {}", level(&x), level(&y));
    }
}
