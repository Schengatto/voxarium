//! rows MODEL_FOLDER OUT_FOLDER: several lines at once must sound as good as one, each with its own voice sample, guidance and limit.
#![recursion_limit = "256"]
use burn::{backend::NdArray, prelude::Backend};
use std::path::PathBuf;
use voxcpm_rs::{GenerateOptions, Prompt, VoxCPM};
type B = NdArray<f32>;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a: Vec<PathBuf> = std::env::args().skip(1).map(PathBuf::from).collect();
    let dev = Default::default();
    let m: VoxCPM<B> = VoxCPM::from_local(&a[0], &dev)?;
    println!("loaded");
    let opt = |cfg: f32, max: usize| GenerateOptions::builder().cfg(cfg).timesteps(6).max_len(max).build();
    let save = |name: &str, x: &[f32]| voxcpm_rs::audio::write_wav(a[1].join(format!("{name}.wav")), x, m.sample_rate());

    // The same seed and the same guidance, given for all or line by line: the same numbers.
    let pair = ["Ciao.", "Buongiorno a tutti."];
    let made = |rows: Option<Vec<(f32, usize)>>| {
        B::seed(&dev, 7);
        let mut b = m.batch();
        for t in pair { b = b.add(t, Prompt::None) }
        match rows { None => b.run(opt(2.5, 6)), Some(r) => b.run_rows(opt(1.0, 6), r).map(|x| x.0) }
    };
    let (x, y) = (made(None)?, made(Some(vec![(2.5, 6), (2.5, 6)]))?);
    let far = x.iter().flatten().zip(y.iter().flatten()).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
    println!("largest difference {far}");
    assert!(x.iter().map(Vec::len).eq(y.iter().map(Vec::len)) && far < 1e-3);
    // Each line ends at its own limit.
    let z = made(Some(vec![(2.5, 3), (2.5, 6)]))?;
    println!("samples with limits 3 and 6: {} {}", z[0].len(), z[1].len());
    assert!(z[0].len() < z[1].len());

    B::seed(&dev, 5);
    let voice = m.generate("Buongiorno, questa è la mia voce e vi racconto una storia.", opt(2.0, 60))?;
    save("0", &voice)?;
    let sample = a[1].join("0.wav");
    let lines = [("Il treno parte tra dieci minuti.", 2.0), ("(allegro)Ho trovato una lettera nel cassetto!", 3.0), ("Domani mattina andiamo al mercato a comprare il pane e le mele.", 1.6)];
    let mut b = m.batch();
    for l in lines { b = b.add(l.0, Prompt::Reference { audio: sample.clone().into() }) }
    let (x, steps) = b.run_rows(opt(2.0, 90), lines.iter().map(|l| (l.1, 90)).collect())?;
    println!("steps {steps:?}");
    for (i, x) in x.iter().enumerate() { save(&(i + 1).to_string(), x)? }
    Ok(())
}
