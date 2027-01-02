//! The heavy half of Whisper on the graphics card: it listens to all the takes of a group at once, right after they are recorded. The words are
//! then written by the other half, on the processor: see orecchio.rs. On the processor alone a line took from 7 to 17 seconds, and the card,
//! which gets its orders from the same processor, waited.

use crate::orecchio::{FULL, filtri_mel, log_mel};
use anyhow::{Context, Result};
use burn::prelude::*;
use burn::tensor::{TensorData, activation, module, ops::ConvOptions};
use std::path::{Path, PathBuf};

const HEADS: usize = 20;
/// Takes listened to at once.
const TOGETHER: usize = 4;

struct Linear<B: Backend>(Tensor<B, 2>, Option<Tensor<B, 1>>);
impl<B: Backend> Linear<B> {
    fn run(&self, x: Tensor<B, 3>) -> Tensor<B, 3> {
        let y = x.matmul(self.0.clone().unsqueeze());
        match &self.1 {
            Some(b) => y + b.clone().unsqueeze(),
            None => y,
        }
    }
}
struct Norm<B: Backend>(Tensor<B, 1>, Tensor<B, 1>);
impl<B: Backend> Norm<B> {
    fn run(&self, x: Tensor<B, 3>) -> Tensor<B, 3> {
        let x = x.clone() - x.mean_dim(2);
        // Divided by the largest first: the squares would not fit in the half-size numbers.
        let large = x.clone().abs().max_dim(2) + 1e-3;
        let x = x / large.clone();
        let size = (x.clone().powi_scalar(2).mean_dim(2) + 1e-7).sqrt();
        x / size * self.0.clone().unsqueeze() + self.1.clone().unsqueeze()
    }
}
struct Block<B: Backend> {
    before: Norm<B>,
    query: Linear<B>,
    key: Linear<B>,
    value: Linear<B>,
    out: Linear<B>,
    between: Norm<B>,
    wide: Linear<B>,
    narrow: Linear<B>,
}
pub struct EarCard<B: Backend> {
    first: (Tensor<B, 3>, Tensor<B, 1>),
    second: (Tensor<B, 3>, Tensor<B, 1>),
    places: Tensor<B, 2>,
    blocks: Vec<Block<B>>,
    last: Norm<B>,
    filters: Vec<Vec<f32>>,
    dev: B::Device,
}

/// The waves that tell the model where each moment is.
fn places<B: Backend>(size: usize, dev: &B::Device) -> Tensor<B, 2> {
    let (half, moments) = (size / 2, FULL / 2);
    let step = 10_000f64.ln() / (half - 1) as f64;
    let wave = |t: usize, i: usize| {
        let x = t as f64 * (-step * (i % half) as f64).exp();
        (if i < half { x.sin() } else { x.cos() }) as f32
    };
    Tensor::from_data(TensorData::new((0..moments * size).map(|k| wave(k / size, k % size)).collect::<Vec<_>>(), [moments, size]), dev)
}

impl<B: Backend> EarCard<B> {
    pub fn open(dir: &Path, dev: &B::Device) -> Result<Self> {
        // SAFETY: nobody changes the file of the model while it is read.
        let f = unsafe { candle_core::safetensors::MmapedSafetensors::new(dir.join("model.safetensors"))? };
        let cpu = candle_core::Device::Cpu;
        Self::from_weights(dev, |name| Ok(f.load(&format!("model.encoder.{name}"), &cpu)?))
    }
    fn from_weights(dev: &B::Device, get: impl Fn(&str) -> Result<candle_core::Tensor>) -> Result<Self> {
        let raw = |name: &str| -> Result<TensorData> {
            let t = get(name).with_context(|| name.to_string())?;
            let shape = t.dims().to_vec();
            Ok(TensorData::new(t.to_dtype(candle_core::DType::F32)?.flatten_all()?.to_vec1::<f32>()?, shape))
        };
        let one = |n: &str| Ok::<_, anyhow::Error>(Tensor::<B, 1>::from_data(raw(n)?, dev));
        let linear = |n: String, bias: bool| -> Result<Linear<B>> {
            // Ready to be multiplied from the right.
            let w = Tensor::<B, 2>::from_data(raw(&format!("{n}.weight"))?, dev).transpose();
            Ok(Linear(w, if bias { Some(one(&format!("{n}.bias"))?) } else { None }))
        };
        let norm = |n: String| -> Result<Norm<B>> { Ok(Norm(one(&format!("{n}.weight"))?, one(&format!("{n}.bias"))?)) };
        let conv = |n: &str| -> Result<(Tensor<B, 3>, Tensor<B, 1>)> { Ok((Tensor::from_data(raw(&format!("{n}.weight"))?, dev), one(&format!("{n}.bias"))?)) };
        let mut blocks = Vec::new();
        while get(&format!("layers.{}.fc1.bias", blocks.len())).is_ok() {
            let n = |x: &str| format!("layers.{}.{x}", blocks.len());
            blocks.push(Block {
                before: norm(n("self_attn_layer_norm"))?, query: linear(n("self_attn.q_proj"), true)?, key: linear(n("self_attn.k_proj"), false).or_else(|_| linear(n("self_attn.k_proj"), true))?,
                value: linear(n("self_attn.v_proj"), true)?, out: linear(n("self_attn.out_proj"), true)?,
                between: norm(n("final_layer_norm"))?, wide: linear(n("fc1"), true)?, narrow: linear(n("fc2"), true)?,
            });
            // The bias of the keys exists in some versions of the model.
            if let Ok(b) = one(&format!("layers.{}.self_attn.k_proj.bias", blocks.len() - 1)) {
                blocks.last_mut().unwrap().key.1 = Some(b);
            }
        }
        let first = conv("conv1")?;
        let size = first.0.dims()[0];
        Ok(Self { filters: filtri_mel(first.0.dims()[1]), first, second: conv("conv2")?, places: places(size, dev), blocks, last: norm("layer_norm".into())?, dev: dev.clone() })
    }

    /// `mel`: [takes, filters, frames]. Returns [takes, frames / 2, size].
    fn run(&self, mel: Tensor<B, 3>) -> Tensor<B, 3> {
        let conv = |x, w: &(Tensor<B, 3>, Tensor<B, 1>), stride| activation::gelu(module::conv1d(x, w.0.clone(), Some(w.1.clone()), ConvOptions::new([stride], [1], [1], 1)));
        let x = conv(conv(mel, &self.first, 1), &self.second, 2).swap_dims(1, 2);
        let [takes, frames, size] = x.dims();
        let mut x = x + self.places.clone().slice([0..frames, 0..size]).unsqueeze();
        let part = size / HEADS;
        let heads = |t: Tensor<B, 3>| t.reshape([takes, frames, HEADS, part]).swap_dims(1, 2);
        for b in &self.blocks {
            let y = b.before.run(x.clone());
            let (q, k, v) = (heads(b.query.run(y.clone())), heads(b.key.run(y.clone())), heads(b.value.run(y)));
            let scale = (part as f64).powf(-0.5);
            let y = activation::softmax(q.mul_scalar(scale).matmul(k.swap_dims(2, 3)), 3).matmul(v);
            x = x + b.out.run(y.swap_dims(1, 2).reshape([takes, frames, size]));
            x = x.clone() + b.narrow.run(activation::gelu(b.wide.run(b.between.run(x))));
        }
        self.last.run(x)
    }

    /// Listens to some recordings and leaves what it heard next to each one. Those of more than 30 seconds are left to the processor.
    pub fn listen(&self, files: &[PathBuf]) -> Result<()> {
        let mut mels = Vec::new();
        for f in files {
            let (x, sr) = voxcpm_rs::audio::load_audio(f)?;
            let x = crate::audio::ricampiona(&x, sr, 16_000)?;
            if x.len() <= FULL * 160 {
                mels.push((f, log_mel(&x, &self.filters, FULL)));
            }
        }
        for some in mels.chunks(TOGETHER) {
            let all: Vec<f32> = some.iter().flat_map(|m| m.1.iter().copied()).collect();
            let y = self.run(Tensor::from_data(TensorData::new(all, [some.len(), self.filters.len(), FULL]), &self.dev));
            let each = y.dims()[1] * y.dims()[2];
            let y = y.into_data().convert::<f32>().to_vec::<f32>().map_err(|e| anyhow::anyhow!("{e:?}"))?;
            anyhow::ensure!(y.iter().all(|v| v.is_finite()), "the numbers make no sense");
            for (m, y) in some.iter().zip(y.chunks(each)) {
                crate::app::scrivi(&beside(m.0), y.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>())?;
            }
        }
        Ok(())
    }
}

/// Where what was heard in a recording is kept until its words are written.
pub fn beside(recording: &Path) -> PathBuf {
    recording.with_extension("ear")
}
/// Takes it from there.
pub fn heard(recording: &Path) -> Option<Vec<f32>> {
    let f = beside(recording);
    let x = std::fs::read(&f).ok()?;
    let _ = std::fs::remove_file(f);
    Some(x.as_chunks::<4>().0.iter().map(|b| f32::from_le_bytes(*b)).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use candle_core::{DType, Device};
    use candle_transformers::models::whisper::{Config, model::Whisper};

    /// The same numbers as the version that runs on the processor, with a small model made up on the spot.
    #[test]
    fn same_as_on_the_processor() {
        let c: Config = serde_json::from_str(r#"{"num_mel_bins":80,"max_source_positions":1500,"d_model":40,"encoder_attention_heads":20,"encoder_layers":2,"vocab_size":50,"max_target_positions":8,"decoder_attention_heads":20,"decoder_layers":1,"suppress_tokens":[]}"#).unwrap();
        let (cpu, weights) = (Device::Cpu, candle_nn::VarMap::new());
        let mut theirs = Whisper::load(&candle_nn::VarBuilder::from_varmap(&weights, DType::F32, &cpu), c).unwrap();
        for v in weights.data().lock().unwrap().values() {
            v.set(&candle_core::Tensor::randn(0f32, 0.3, v.dims(), &cpu).unwrap()).unwrap();
        }
        let theirs_again = candle_nn::VarBuilder::from_tensors(weights.data().lock().unwrap().iter().map(|(k, v)| (k.clone(), v.as_tensor().clone())).collect(), DType::F32, &cpu);
        theirs = Whisper::load(&theirs_again, theirs.config.clone()).unwrap();
        type T = burn::backend::NdArray<f32>;
        let ours = EarCard::<T>::from_weights(&Default::default(), |n| {
            weights.data().lock().unwrap().get(&format!("model.encoder.{n}")).map(|v| v.as_tensor().clone()).context("missing")
        }).unwrap();
        assert_eq!(ours.blocks.len(), 2);
        let mel = candle_core::Tensor::randn(0f32, 1.0, (2, 80, 300), &cpu).unwrap();
        let a = theirs.encoder.forward(&mel, true).unwrap().flatten_all().unwrap().to_vec1::<f32>().unwrap();
        let b = ours.run(Tensor::from_data(TensorData::new(mel.flatten_all().unwrap().to_vec1::<f32>().unwrap(), [2, 80, 300]), &Default::default())).into_data().to_vec::<f32>().unwrap();
        let far = a.iter().zip(&b).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
        assert!(a.len() == b.len() && far < 0.02, "{far}");
    }

    /// On a graphics card, also a simulated one, with the sizes of the real model: VOXARIUM_EAR_CARD=bf16, f16 or f32, and how many layers.
    #[test]
    fn on_a_card() {
        let Ok(kind) = std::env::var("VOXARIUM_EAR_CARD") else { return };
        let (kind, layers) = kind.split_once(',').unwrap();
        match kind {
            "bf16" => sizes::<burn::backend::Vulkan<half::bf16, i32>>(layers.parse().unwrap()),
            "f16" => sizes::<burn::backend::Vulkan<half::f16, i32>>(layers.parse().unwrap()),
            _ => sizes::<burn::backend::Wgpu<f32, i32>>(layers.parse().unwrap()),
        }
    }
    fn sizes<B: Backend>(layers: usize) {
        let dev = B::Device::default();
        let get = |n: &str| -> Result<candle_core::Tensor> {
            anyhow::ensure!(!n.starts_with(&format!("layers.{layers}.")) && !n.ends_with("k_proj.bias"));
            let d: &[usize] = match n.rsplit('.').collect::<Vec<_>>()[..] {
                ["weight", "conv1"] => &[1280, 128, 3],
                ["weight", "conv2"] => &[1280, 1280, 3],
                ["weight", "fc1", ..] => &[5120, 1280],
                ["weight", "fc2", ..] => &[1280, 5120],
                ["bias", "fc1", ..] => &[5120],
                ["weight", x, ..] if x.ends_with("_proj") => &[1280, 1280],
                _ => &[1280],
            };
            Ok(candle_core::Tensor::randn(0f32, 0.02, d, &Device::Cpu)?)
        };
        let e = EarCard::<B>::from_weights(&dev, get).unwrap();
        println!("loaded {}", e.blocks.len());
        for takes in [1, 4] {
            let t = std::time::Instant::now();
            let y = e.run(Tensor::ones([takes, 128, FULL], &dev)).into_data().convert::<f32>().to_vec::<f32>().unwrap();
            println!("{takes} takes, {:.1} s, {} numbers, sound: {}", t.elapsed().as_secs_f32(), y.len(), y.iter().all(|v| v.is_finite()));
        }
    }
}
