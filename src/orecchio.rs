//! Whisper large-v3-turbo in Rust (candle, CPU): riascolta i take e ne trascrive le parole.
use anyhow::{Context, Result, anyhow};
use candle_core::{D, DType, Device, IndexOp, Tensor};
use candle_nn::VarBuilder;
use candle_transformers::models::whisper::{Config, model::Whisper};
use std::path::Path;
use tokenizers::Tokenizer;

const R: usize = 16_000;
const FFT: usize = 400;
const PASSO: usize = 160;
/// Measured on 44 lines: 7 s each instead of 23, with 12 good or doubtful lines rejected instead of 7. Below 10 seconds it starts repeating itself.
pub const SHORTEST: usize = 1000;
pub const FULL: usize = 3000;

#[derive(Clone)]
pub struct Orecchio {
    m: Whisper,
    tok: Tokenizer,
    filtri: Vec<Vec<f32>>,
    inizio: Vec<u32>,
    fine: u32,
    vietati: Vec<u32>,
    /// The shortest stretch to listen to, in hundredths of a second. The model was made for 30 seconds, and a short line filled up with
    /// silence to that length costs as much as a long one.
    pub shortest: usize,
}

/// Banco di filtri mel "slaney", lo stesso usato da OpenAI.
pub fn filtri_mel(n: usize) -> Vec<Vec<f32>> {
    let f_sp = 200.0 / 3.0;
    let (min_log, passo_log) = (1000.0f64, 6.4f64.ln() / 27.0);
    let mel = |h: f64| if h >= min_log { min_log / f_sp + (h / min_log).ln() / passo_log } else { h / f_sp };
    let hz = |m: f64| if m >= min_log / f_sp { min_log * (passo_log * (m - min_log / f_sp)).exp() } else { m * f_sp };
    let max = mel(R as f64 / 2.0);
    let p: Vec<f64> = (0..n + 2).map(|i| hz(max * i as f64 / (n + 1) as f64)).collect();
    (0..n)
        .map(|i| {
            (0..=FFT / 2)
                .map(|k| {
                    let f = (k * R) as f64 / FFT as f64;
                    let v = ((f - p[i]) / (p[i + 1] - p[i])).min((p[i + 2] - f) / (p[i + 2] - p[i + 1])).max(0.0);
                    (v * 2.0 / (p[i + 2] - p[i])) as f32
                })
                .collect()
        })
        .collect()
}

/// Spettrogramma log-mel [n_mel][frame] con lo stesso centraggio a specchio del riferimento.
pub fn log_mel(pcm: &[f32], filtri: &[Vec<f32>], frame: usize) -> Vec<f32> {
    let mut x = pcm.to_vec();
    x.resize(frame * PASSO, 0.0);
    let meta = FFT / 2;
    let mut y: Vec<f32> = (1..=meta).rev().map(|i| x[i]).collect();
    y.extend(&x);
    y.extend((0..meta).map(|i| x[x.len() - 2 - i]));
    let fft = realfft::RealFftPlanner::<f32>::new().plan_fft_forward(FFT);
    let (mut a, mut b) = (fft.make_input_vec(), fft.make_output_vec());
    let hann: Vec<f32> = (0..FFT).map(|i| 0.5 - 0.5 * (2.0 * std::f32::consts::PI * i as f32 / FFT as f32).cos()).collect();
    let mut out = vec![0f32; filtri.len() * frame];
    for t in 0..frame {
        for i in 0..FFT {
            a[i] = y[t * PASSO + i] * hann[i];
        }
        fft.process(&mut a, &mut b).unwrap();
        for (m, f) in filtri.iter().enumerate() {
            let v: f32 = f.iter().zip(&b).map(|(w, c)| w * c.norm_sqr()).sum();
            out[m * frame + t] = v.max(1e-10).log10();
        }
    }
    let max = out.iter().fold(f32::MIN, |m, v| m.max(*v)) - 8.0;
    out.iter_mut().for_each(|v| *v = (v.max(max) + 4.0) / 4.0);
    out
}

impl Orecchio {
    pub fn apri(dir: &Path) -> Result<Self> {
        let cfg: Config = serde_json::from_str(&std::fs::read_to_string(dir.join("config.json"))?)?;
        let tok = Tokenizer::from_file(dir.join("tokenizer.json")).map_err(|e| anyhow!("{e}"))?;
        let vb = unsafe { VarBuilder::from_mmaped_safetensors(&[dir.join("model.safetensors")], DType::F32, &Device::Cpu)? };
        let id = |t: &str| tok.token_to_id(t).with_context(|| format!("token {t} assente"));
        let inizio = ["<|startoftranscript|>", "<|transcribe|>", "<|notimestamps|>"].map(id).into_iter().collect::<Result<_>>()?;
        let fine = id("<|endoftext|>")?;
        Ok(Self { filtri: filtri_mel(cfg.num_mel_bins), vietati: cfg.suppress_tokens.clone(), m: Whisper::load(&vb, cfg)?, tok, inizio, fine, shortest: SHORTEST })
    }

    pub fn trascrivi(&mut self, audio: &[f32], sr: u32, lingua: &str) -> Result<String> {
        let ids = self.token(audio, sr, lingua)?;
        Ok(self.tok.decode(&ids, true).map_err(|e| anyhow!("{e}"))?.trim().to_string())
    }

    /// The words of a recording that the graphics card already listened to.
    pub fn words(&mut self, heard: Vec<f32>, seconds: f32, lingua: &str) -> Result<String> {
        let size = self.m.config.d_model;
        let heard = Tensor::from_vec(heard.clone(), (1, heard.len() / size, size), &Device::Cpu)?;
        let (inizio, mut out) = (self.opening(lingua)?, Vec::new());
        self.write(&heard, &inizio, seconds as usize, &mut out)?;
        Ok(self.tok.decode(&out, true).map_err(|e| anyhow!("{e}"))?.trim().to_string())
    }
    fn opening(&self, lingua: &str) -> Result<Vec<u32>> {
        let mut inizio = self.inizio.clone();
        inizio.insert(1, self.tok.token_to_id(&format!("<|{lingua}|>")).with_context(|| format!("Whisper: {lingua}?"))?);
        Ok(inizio)
    }

    fn token(&mut self, audio: &[f32], sr: u32, lingua: &str) -> Result<Vec<u32>> {
        let inizio = self.opening(lingua)?;
        let x = crate::audio::ricampiona(audio, sr, R as u32)?;
        let frame = self.m.config.max_source_positions * 2;
        let mut out = Vec::new();
        let most = frame;
        for pezzo in x.chunks(most * PASSO) {
            // A second and a half of silence at the end, and an even number of frames.
            let frame = (pezzo.len() / PASSO + 150).max(self.shortest).next_multiple_of(2).min(most);
            let mel = Tensor::from_vec(log_mel(pezzo, &self.filtri, frame), (1, self.filtri.len(), frame), &Device::Cpu)?;
            let enc = self.m.encoder.forward(&mel, true)?;
            self.write(&enc, &inizio, pezzo.len() / R, &mut out)?;
        }
        Ok(out)
    }

    fn write(&mut self, enc: &Tensor, inizio: &[u32], seconds: usize, out: &mut Vec<u32>) -> Result<()> {
            self.m.reset_kv_cache();
            let mut t = inizio.to_vec();
            // Una battuta parlata non supera ~8 token al secondo: oltre, il modello si e' inceppato.
            let max = (seconds * 8 + 24).min(self.m.config.max_target_positions / 2 - 4);
            for passo in 0..max {
                let y = self.m.decoder.forward(&Tensor::new(t.as_slice(), &Device::Cpu)?.unsqueeze(0)?, enc, passo == 0)?;
                let l = self.m.decoder.final_linear(&y.i((.., t.len() - 1..))?)?.flatten_all()?;
                let mut l: Vec<f32> = l.to_vec1()?;
                for v in &self.vietati {
                    if let Some(x) = l.get_mut(*v as usize) {
                        *x = f32::NEG_INFINITY;
                    }
                }
                // Niente token speciali (lingue, tempi) dentro il testo.
                for x in l.iter_mut().skip(self.fine as usize + 1) {
                    *x = f32::NEG_INFINITY;
                }
                let n = Tensor::from_vec(l, self.m.config.vocab_size, &Device::Cpu)?.argmax(D::Minus1)?.to_scalar::<u32>()?;
                if n == self.fine {
                    break;
                }
                t.push(n);
            }
            out.extend_from_slice(&t[inizio.len()..]);
            Ok(())
    }
}

#[cfg(test)]
mod prove {
    use super::*;
    /// Confronto con la libreria transformers su un modello in miniatura (VOXARIUM_PROVA_WHISPER).
    #[test]
    fn come_il_riferimento() {
        let Ok(d) = std::env::var("VOXARIUM_PROVA_WHISPER") else { return };
        let d = Path::new(&d);
        let rif: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(d.join("atteso.json")).unwrap()).unwrap();
        let (x, sr) = voxcpm_rs::audio::load_audio(d.join("audio.wav")).unwrap();
        let mut o = Orecchio::apri(d).unwrap();
        o.shortest = usize::MAX / 2;
        let m = log_mel(&x, &o.filtri, o.m.config.max_source_positions * 2);
        let atteso: Vec<f32> = serde_json::from_value(rif["mel"].clone()).unwrap();
        let diff = m.iter().zip(&atteso).fold(0f32, |a, (x, y)| a.max((x - y).abs()));
        assert!(m.len() == atteso.len() && diff < 2e-3, "mel {diff}");
        let ids: Vec<u32> = serde_json::from_value(rif["ids"].clone()).unwrap();
        let miei = o.token(&x, sr, "it").unwrap();
        let n = miei.len().min(ids.len());
        assert!(n > 8);
        assert_eq!(miei[..n], ids[..n]);
    }
    /// What the check hears, and how long it takes, when it listens to less than 30 seconds (VOXARIUM_EAR: the model, VOXARIUM_EAR_LINES: recordings named NN.wav with NN.txt).
    #[test]
    fn short_windows() {
        let (Ok(m), Ok(d)) = (std::env::var("VOXARIUM_EAR"), std::env::var("VOXARIUM_EAR_LINES")) else { return };
        let mut o = Orecchio::apri(Path::new(&m)).unwrap();
        let mut f: Vec<_> = std::fs::read_dir(d).unwrap().filter_map(|e| Some(e.ok()?.path())).filter(|p| p.extension().is_some_and(|e| e == "wav")).collect();
        f.sort();
        for w in [3000, 1500, 1000, 700, 500] {
            o.shortest = w;
            let (since, mut wrong, mut total) = (std::time::Instant::now(), 0, 0.0);
            for p in &f {
                let text = std::fs::read_to_string(p.with_extension("txt")).unwrap();
                let (x, sr) = voxcpm_rs::audio::load_audio(p).unwrap();
                let heard = o.trascrivi(&x, sr, "it").unwrap();
                let e = crate::testo::errore(&text, &heard, "it");
                total += e;
                if !crate::crew::right(e, &text) {
                    wrong += 1;
                    println!("  {w}: {e:.2} {} | {heard}", text.trim());
                }
            }
            println!("WINDOW {:.0} s: {:.2} s a line, {wrong} of {} rejected, mean error {:.3}", w as f32 / 100.0, since.elapsed().as_secs_f32() / f.len() as f32, f.len(), total / f.len() as f32);
        }
    }
}
