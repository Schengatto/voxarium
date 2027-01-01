//! speed-test MODEL_FOLDER OUT_FOLDER [SAMPLE.wav] : runs each way in a process of its own, because one may crash, and adds to OUT_FOLDER/results.txt.
#![recursion_limit = "256"]
use burn::prelude::Backend;
use std::{io::Write, path::{Path, PathBuf}, process::Command, time::{Duration, Instant}};
use voxcpm_rs::{GenerateOptions, Prompt, VoxCPM};

const BUILD: &str = if cfg!(feature = "tuned") { "tuned" } else if cfg!(feature = "vulkan") { "vulkan" } else { "today" };
const LINES: [&str; 8] = [
    "Quella porta è rimasta aperta per tutta la notte, e nessuno se n'è accorto.",
    "Il treno parte tra dieci minuti, e io non ho ancora fatto il biglietto.",
    "Ho trovato una lettera nel cassetto, e indovina da chi arrivava!",
    "Non so se tornerà mai più, ma io lo aspetto lo stesso.",
    "C'era una volta, in fondo al bosco, una casa con le finestre accese.",
    "Domani mattina andiamo al mercato a comprare il pane e le mele.",
    "Mia nonna raccontava sempre la stessa storia, ma ogni volta era diversa.",
    "Se guardi bene dietro la collina, puoi vedere il mare che brilla.",
];
struct Log;
impl log::Log for Log {
    fn enabled(&self, _: &log::Metadata) -> bool { true }
    fn log(&self, r: &log::Record) {
        let t = r.args().to_string();
        if r.target().starts_with("cubecl_wgpu") && t.contains("name: \"") {
            let part = |k: &str| t.split(k).nth(1).and_then(|x| x.split('"').next()).unwrap_or("?").to_string();
            println!("  card: {}, driver {}, {}", part("name: \""), part("driver_info: \""), t.rsplit("backend: ").next().unwrap_or("").chars().take(12).collect::<String>());
        }
    }
    fn flush(&self) {}
}

fn run<B: Backend>(model: &Path, out: &Path, sample: Option<&Path>, name: &str, groups: &[usize], n: usize) -> Result<(), Box<dyn std::error::Error>> {
    let dev = B::Device::default();
    let t = Instant::now();
    let m: VoxCPM<B> = VoxCPM::from_local(model, &dev)?;
    println!("  loaded in {:.0} s", t.elapsed().as_secs_f32());
    let prompt = || sample.map_or(Prompt::None, |p| Prompt::Reference { audio: p.to_path_buf().into() });
    let opt = |max| GenerateOptions::builder().cfg(2.0).timesteps(10).max_len(max).prompt(prompt()).build();
    let t = Instant::now();
    m.generate("Ciao a tutti.", opt(12))?;
    println!("  first line {:.1} s (it compiles the programs of the card)", t.elapsed().as_secs_f32());
    let sr = m.sample_rate();
    let keep = |k: String, x: &[f32]| -> Result<String, Box<dyn std::error::Error>> {
        let (peak, bad) = (x.iter().fold(0f32, |a, v| a.max(v.abs())), x.iter().any(|v| !v.is_finite()));
        voxcpm_rs::audio::write_wav(out.join(format!("{name}-{k}.wav")), x, sr)?;
        Ok(if bad { " NOT A NUMBER".into() } else if peak < 0.01 { " SILENT".into() } else { String::new() })
    };
    for &g in groups {
        let (mut seconds, mut note, t) = (0.0, String::new(), Instant::now());
        for (k, lines) in LINES[..n].chunks(g).enumerate() {
            B::seed(&dev, 5 + k as u64);
            let made = if g == 1 { vec![m.generate(lines[0], opt(150))?] } else {
                let mut b = m.batch();
                for l in lines { b = b.add(*l, prompt()) }
                b.run(opt(150))?
            };
            for (i, x) in made.iter().enumerate() {
                seconds += x.len() as f32 / sr as f32;
                note += &keep(format!("{g}-{}", k * g + i + 1), x)?;
            }
        }
        let t = t.elapsed().as_secs_f32();
        println!("  {g} at a time: {:.2} s of work for a second of voice ({t:.1} s for {seconds:.1} s of voice){note}", t / seconds);
    }
    // Where the time goes, for one line. It waits for the card at every step, so its total says nothing.
    unsafe { std::env::set_var("VOXCPM_PROFILE", "1") };
    m.generate(LINES[0], opt(150))?;
    Ok(())
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    if a.len() < 3 { eprintln!("speed-test MODEL_FOLDER OUT_FOLDER [SAMPLE.wav]"); std::process::exit(2) }
    let (model, out) = (PathBuf::from(&a[1]), PathBuf::from(&a[2]));
    let sample = a.get(3).filter(|x| !x.is_empty()).map(PathBuf::from);
    if let Ok(kind) = std::env::var("SPEED_KIND") {
        let _ = log::set_logger(&Log);
        log::set_max_level(log::LevelFilter::Info);
        let groups: Vec<usize> = std::env::var("SPEED_GROUPS").unwrap_or("1,2,4,8".into()).split(',').filter_map(|x| x.parse().ok()).collect();
        let n = std::env::var("SPEED_LINES").ok().and_then(|x| x.parse().ok()).unwrap_or(8usize).clamp(1, 8);
        let name = format!("{BUILD}-{kind}");
        let (m, o, s) = (&model, &out, sample.as_deref());
        let r = match kind.as_str() {
            #[cfg(feature = "vulkan")]
            "f16" => run::<burn::backend::Vulkan<half::f16, i32>>(m, o, s, &name, &groups, n),
            #[cfg(feature = "vulkan")]
            "bf16" => run::<burn::backend::Vulkan<half::bf16, i32>>(m, o, s, &name, &groups, n),
            _ => run::<burn::backend::Wgpu<f32, i32>>(m, o, s, &name, &groups, n),
        };
        if let Err(e) = r { println!("  FAILED: {e}"); std::process::exit(1) }
        return;
    }
    std::fs::create_dir_all(&out).expect("the folder for the results");
    let kinds: Vec<String> = std::env::var("SPEED_KINDS").unwrap_or(if cfg!(feature = "vulkan") { "bf16,f16,f32" } else { "f32" }.into()).split(',').map(str::to_string).collect();
    for kind in kinds {
        let title = format!("== {BUILD}, numbers in {kind}");
        println!("{title}");
        let log = out.join(format!("{BUILD}-{kind}.log"));
        let f = std::fs::File::create(&log).unwrap();
        let mut c = Command::new(std::env::current_exe().unwrap());
        // The old way is known to be slow: one line at a time is enough.
        if BUILD == "today" && std::env::var_os("SPEED_GROUPS").is_none() { c.env("SPEED_GROUPS", "1,4"); }
        let mut c = c.args(&a[1..]).env("SPEED_KIND", &kind).stdout(f.try_clone().unwrap()).stderr(f).spawn().unwrap();
        let (t, most) = (Instant::now(), std::env::var("SPEED_MINUTES").ok().and_then(|x| x.parse().ok()).unwrap_or(12u64));
        let end = loop {
            match c.try_wait().unwrap() {
                Some(e) => break if e.success() { String::new() } else { format!("  ended badly: {e}\n") },
                None if t.elapsed() > Duration::from_secs(most * 60) => { let _ = c.kill(); let _ = c.wait(); break format!("  stopped after {most} minutes\n") }
                None => std::thread::sleep(Duration::from_millis(300)),
            }
        };
        let said = String::from_utf8_lossy(&std::fs::read(&log).unwrap_or_default()).lines().filter(|l| l.starts_with("  ") || l.contains("[profile]") || l.contains("panicked") || (!end.is_empty() && !l.trim().is_empty())).map(|l| format!("{}\n", l.chars().take(300).collect::<String>())).collect::<String>();
        print!("{said}{end}");
        let _ = std::fs::OpenOptions::new().create(true).append(true).open(out.join("results.txt")).and_then(|mut f| write!(f, "{title}\n{said}{end}\n"));
    }
}
