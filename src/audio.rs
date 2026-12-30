//! Lettura, rifinitura, montaggio, esportazione e "segno" (il tratto dell'intonazione).
use crate::tr;
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use std::path::Path;

pub const SR: u32 = 48_000;

pub fn leggi(p: &Path) -> Result<Vec<f32>> {
    if !p.exists() {
        bail!(tr!("Questa registrazione non c'è più: registrala di nuovo.", "This recording is gone: record it again."));
    }
    let (x, sr) = voxcpm_rs::audio::load_audio(p).with_context(|| tr!("Non riesco a leggere questa registrazione: {}", "Can't read this recording: {}", p.file_name().unwrap_or_default().to_string_lossy()))?;
    ricampiona(&x, sr, SR)
}

/// Sinc con finestra di Hann: preciso e senza ritardo, basta per la voce.
pub fn ricampiona(x: &[f32], da: u32, a: u32) -> Result<Vec<f32>> {
    if da == a || x.is_empty() {
        return Ok(x.to_vec());
    }
    if da == 0 || a == 0 {
        bail!(tr!("frequenza di campionamento non valida", "invalid sample rate"));
    }
    let passo = da as f64 / a as f64;
    let taglio = (1.0 / passo).min(1.0) * 0.96;
    let raggio = 24.0 / taglio;
    // Nucleo tabulato con interpolazione lineare.
    const RIS: usize = 512;
    let tab: Vec<f32> = (0..=(raggio as usize + 1) * RIS)
        .map(|i| {
            let d = i as f64 / RIS as f64;
            if d >= raggio {
                return 0.0;
            }
            let s = if d < 1e-9 { 1.0 } else { (std::f64::consts::PI * d * taglio).sin() / (std::f64::consts::PI * d * taglio) };
            (s * taglio * (0.5 + 0.5 * (std::f64::consts::PI * d / raggio).cos())) as f32
        })
        .collect();
    let n = (x.len() as f64 / passo).round() as usize;
    Ok((0..n)
        .map(|k| {
            let c = k as f64 * passo;
            let (i0, i1) = ((c - raggio).ceil().max(0.0) as usize, ((c + raggio).floor() as usize).min(x.len() - 1));
            (i0..=i1)
                .map(|i| {
                    let d = (i as f64 - c).abs() * RIS as f64;
                    let j = d as usize;
                    let f = (d - j as f64) as f32;
                    x[i] * (tab[j] * (1.0 - f) + tab.get(j + 1).copied().unwrap_or(0.0) * f)
                })
                .sum()
        })
        .collect())
}

/// Toglie il silenzio ai bordi: le pause le decide il copione.
pub fn rifila(x: &[f32]) -> Vec<f32> {
    let attivo = |v: &f32| v.abs() > 0.005;
    let (Some(i), Some(j)) = (x.iter().position(attivo), x.iter().rposition(attivo)) else { return x.to_vec() };
    let m = SR as usize * 6 / 100;
    let mut y = x[i.saturating_sub(m)..(j + m).min(x.len())].to_vec();
    let r = (SR as usize / 100).min(y.len() / 2);
    let n = y.len();
    for k in 0..r {
        let g = k as f32 / r as f32;
        y[k] *= g;
        y[n - 1 - k] *= g;
    }
    y
}

pub fn volume(x: &mut [f32], lufs: f64) -> Result<()> {
    volume_con_picco(x, lufs, -1.0)
}
pub fn volume_con_picco(x: &mut [f32], lufs: f64, picco: f64) -> Result<()> {
    if x.len() > SR as usize / 2 {
        let mut m = ebur128::EbuR128::new(1, SR, ebur128::Mode::I)?;
        m.add_frames_f32(x)?;
        let l = m.loudness_global()?;
        if l.is_finite() {
            let g = 10f64.powf((lufs - l) / 20.0) as f32;
            x.iter_mut().for_each(|v| *v *= g);
        }
    }
    limita(x, 10f32.powf(picco as f32 / 20.0));
    Ok(())
}

/// Abbassa solo i picchi oltre il tetto, 4 ms prima che arrivino: il resto della voce resta al volume chiesto.
fn limita(x: &mut [f32], tetto: f32) {
    const PRIMA: usize = SR as usize / 250;
    if x.iter().all(|v| v.abs() <= tetto) {
        return;
    }
    let mut g: Vec<f32> = x.iter().map(|v| (tetto / v.abs().max(1e-9)).min(1.0)).collect();
    let rilascio = 1.0 - (-1.0 / (0.06 * SR as f32)).exp();
    let mut ora = 1f32;
    for v in g.iter_mut() {
        ora = v.min(ora + (1.0 - ora) * rilascio);
        *v = ora;
    }
    // All'indietro: la discesa comincia prima del picco.
    let passo = 1.0 / PRIMA as f32;
    for i in (0..g.len().saturating_sub(1)).rev() {
        g[i] = g[i].min(g[i + 1] + passo);
    }
    x.iter_mut().zip(g).for_each(|(v, g)| *v = (*v * g).clamp(-tetto, tetto));
}

/// Cambia la durata senza toccare l'altezza (WSOLA).
pub fn velocita(x: &[f32], v: f64) -> Vec<f32> {
    if (v - 1.0).abs() < 0.005 || x.len() < SR as usize / 5 {
        return x.to_vec();
    }
    const N: usize = 1920;
    const S: usize = 480;
    const H: usize = N / 2;
    let fin: Vec<f32> = (0..N).map(|i| 0.5 - 0.5 * (2.0 * std::f32::consts::PI * i as f32 / N as f32).cos()).collect();
    let testa = S + N;
    let mut y = vec![0f32; testa];
    y.extend_from_slice(x);
    y.resize(y.len() + 3 * N + 3 * S, 0.0);
    let utile = (x.len() as f64 / v) as usize;
    let passi = utile / H + 2;
    let mut out = vec![0f32; passi * H + N];
    let mut peso = out.clone();
    let mut pos = testa - H;
    for k in 0..passi {
        if k > 0 {
            let ideale = (((testa - H) as f64 + k as f64 * H as f64 * v) as usize).min(y.len() - N - S - 1);
            let atteso = pos + H;
            pos = ideale;
            if atteso + N <= y.len() {
                // Prima grossolano (un campione su quattro), poi rifinito attorno al migliore.
                let punteggio = |o: usize, salto: usize| {
                    let (mut c, mut e) = (0f32, 1e-6f32);
                    for i in (0..N).step_by(salto) {
                        c += y[o + i] * y[atteso + i];
                        e += y[o + i] * y[o + i];
                    }
                    c / e.sqrt()
                };
                let migliore = |it: &mut dyn Iterator<Item = usize>, salto| {
                    it.map(|o| (punteggio(o, salto), o)).max_by(|a, b| a.0.total_cmp(&b.0)).unwrap().1
                };
                let g = migliore(&mut (ideale - S..=ideale + S).step_by(4), 4);
                pos = migliore(&mut (g.saturating_sub(4)..=g + 4), 1);
            }
        }
        for i in 0..N {
            out[k * H + i] += y[pos + i] * fin[i];
            peso[k * H + i] += fin[i];
        }
    }
    (H..H + utile).map(|i| out[i] / peso[i].max(0.1)).collect()
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Finitura {
    pub velocita: f64,
    pub altezza: f64,
    pub volume: f64,
    pub lufs: f64,
    pub picco: f64,
    pub suono: crate::tuning::Sound,
}
impl Default for Finitura {
    fn default() -> Self {
        Self { velocita: 1.0, altezza: 0.0, volume: 0.0, lufs: -16.0, picco: -1.0, suono: Default::default() }
    }
}

/// Take grezzo -> audio come si sentira' alla fine.
pub fn rifinisci(p: &Path, f: Finitura) -> Result<Vec<f32>> {
    let mut x = rifila(&leggi(p)?);
    let altezza = (f.altezza + f.suono.pitch).clamp(-12.0, 12.0);
    let k = 2f64.powf(altezza / 12.0);
    if altezza.abs() > 0.01 {
        x = ricampiona(&x, (SR as f64 * k).round() as u32, SR)?;
    }
    let mut x = f.suono.apply(velocita(&x, (f.velocita * f.suono.speed).clamp(0.4, 2.5) / k));
    volume_con_picco(&mut x, f.lufs + f.volume, f.picco)?;
    Ok(x)
}

pub fn wav(x: &[f32], sr: u32) -> Result<Vec<u8>> {
    // PCM a 16 bit scritto a mano: 44 byte di intestazione.
    let n = (x.len() * 2) as u32;
    let mut b = Vec::with_capacity(44 + n as usize);
    b.extend(b"RIFF");
    b.extend((36 + n).to_le_bytes());
    b.extend(b"WAVEfmt ");
    b.extend(16u32.to_le_bytes());
    b.extend(1u16.to_le_bytes());
    b.extend(1u16.to_le_bytes());
    b.extend(sr.to_le_bytes());
    b.extend((sr * 2).to_le_bytes());
    b.extend(2u16.to_le_bytes());
    b.extend(16u16.to_le_bytes());
    b.extend(b"data");
    b.extend(n.to_le_bytes());
    for v in x {
        b.extend(((v.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
    }
    Ok(b)
}

/// Il tratto della voce: per ogni istante altezza (0 grave, 1 acuta) e forza (0 silenzio, 1 massimo).
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Segno {
    pub y: Vec<f32>,
    pub e: Vec<f32>,
}

/// Intonazione media in hertz, dai soli tratti in cui la voce vibra.
pub fn intonazione(x: &[f32]) -> Option<f32> {
    const R: usize = 8000;
    const FIN: usize = 360;
    const LAG: usize = R / 65;
    let x = ricampiona(x, SR, R as u32).ok()?;
    let mut v: Vec<f32> = Vec::new();
    for i in (0..x.len().saturating_sub(FIN + LAG)).step_by(400) {
        let a = &x[i..i + FIN];
        let ea: f32 = a.iter().map(|v| v * v).sum();
        if ea / (FIN as f32) < 1e-4 {
            continue;
        }
        let corr: Vec<f32> = (0..=LAG).map(|lag| {
            let b = &x[i + lag..i + lag + FIN];
            let eb: f32 = b.iter().map(|v| v * v).sum();
            a.iter().zip(b).map(|(p, q)| p * q).sum::<f32>() / (ea * eb).sqrt().max(1e-9)
        }).collect();
        let max = corr[R / 420..].iter().fold(0f32, |m, v| m.max(*v));
        if max > 0.6 && let Some(l) = (R / 420 + 1..LAG).find(|&l| corr[l] > 0.9 * max && corr[l] >= corr[l - 1] && corr[l] >= corr[l + 1]) {
            v.push(R as f32 / l as f32);
        }
    }
    v.sort_by(f32::total_cmp);
    v.get(v.len() / 2).copied()
}

pub fn segno(x: &[f32], punti: usize) -> Segno {
    const R: usize = 8000;
    let Ok(x) = ricampiona(x, SR, R as u32) else { return Segno::default() };
    const FIN: usize = R * 45 / 1000;
    const LAG: usize = R / 65; // voce piu' grave: 65 Hz
    let serve = FIN + LAG;
    if x.len() < serve + punti {
        return Segno { y: vec![0.5; punti], e: vec![0.0; punti] };
    }
    let mut f0 = vec![None; punti];
    let mut en = vec![0f32; punti];
    for k in 0..punti {
        let i = k * (x.len() - serve) / (punti - 1);
        let a = &x[i..i + FIN];
        let ea: f32 = a.iter().map(|v| v * v).sum();
        en[k] = (ea / FIN as f32).sqrt();
        let mut corr = vec![0f32; LAG + 1];
        for (lag, c) in corr.iter_mut().enumerate().skip(R / 420) {
            let b = &x[i + lag..i + lag + FIN];
            let eb: f32 = b.iter().map(|v| v * v).sum();
            *c = a.iter().zip(b).map(|(p, q)| p * q).sum::<f32>() / (ea * eb).sqrt().max(1e-9);
        }
        let max = corr.iter().fold(0f32, |m, v| m.max(*v));
        // Il primo picco quasi massimo evita di scendere di un'ottava.
        if max > 0.5 {
            f0[k] = (R / 420 + 1..LAG)
                .find(|&l| corr[l] > 0.9 * max && corr[l] >= corr[l - 1] && corr[l] >= corr[l + 1])
                .map(|l| (R as f32 / l as f32).log2() * 12.0);
        }
    }
    let forte = en.iter().fold(1e-5f32, |m, v| m.max(*v));
    let e: Vec<f32> = en.iter().map(|v| (v / forte).powf(0.7)).collect();
    let mut noti: Vec<f32> = f0.iter().zip(&e).filter(|(_, e)| **e > 0.12).filter_map(|(f, _)| *f).collect();
    noti.sort_by(f32::total_cmp);
    let mediana = noti.get(noti.len() / 2).copied().unwrap_or(0.0);
    let mut y: Vec<Option<f32>> = f0
        .iter()
        .zip(&e)
        .map(|(f, e)| f.filter(|_| *e > 0.12).map(|f| (0.5 + (f - mediana) / 13.0).clamp(0.0, 1.0)))
        .collect();
    // Unisce i tratti senza voce.
    let mut prec = 0.5;
    for k in 0..punti {
        if y[k].is_none() {
            let dopo = y[k..].iter().position(|v| v.is_some());
            y[k] = Some(match dopo {
                Some(d) => prec + (y[k + d].unwrap() - prec) / (d as f32 + 1.0),
                None => prec + (0.5 - prec) * 0.1,
            });
        }
        prec = y[k].unwrap();
    }
    let y: Vec<f32> = y.into_iter().flatten().collect();
    let media = |v: &[f32], k: usize| {
        let s = &v[k.saturating_sub(1)..(k + 2).min(v.len())];
        (s.iter().sum::<f32>() / s.len() as f32 * 100.0).round() / 100.0
    };
    Segno { y: (0..punti).map(|k| media(&y, k)).collect(), e: (0..punti).map(|k| media(&e, k)).collect() }
}

#[cfg(test)]
mod prove {
    use super::*;
    fn tono(hz: f32, s: f32) -> Vec<f32> {
        (0..(SR as f32 * s) as usize).map(|i| 0.3 * (2.0 * std::f32::consts::PI * hz * i as f32 / SR as f32).sin()).collect()
    }
    fn hz(x: &[f32]) -> f32 {
        let z = &x[4800..x.len() - 4800];
        z.windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count() as f32 * SR as f32 / z.len() as f32
    }
    #[test]
    fn tempo_e_altezza() {
        let x = tono(200.0, 3.0);
        for v in [0.6, 0.8, 1.25, 1.6] {
            let y = velocita(&x, v);
            assert!((y.len() as f64 / x.len() as f64 * v - 1.0).abs() < 1e-3);
            assert!((hz(&y) - 200.0).abs() < 1.5, "{v}: {}", hz(&y));
            assert!(y[4800..y.len() - 4800].iter().fold(0f32, |m, v| m.max(v.abs())) < 0.302);
        }
        for s in [-3.0f64, 3.0] {
            let k = 2f64.powf(s / 12.0);
            let y = velocita(&ricampiona(&x, (SR as f64 * k) as u32, SR).unwrap(), 1.0 / k);
            assert!((y.len() as f32 / x.len() as f32 - 1.0).abs() < 1e-3);
            assert!((hz(&y) as f64 - 200.0 * k).abs() < 2.0, "{s}: {}", hz(&y));
        }
    }
    #[test]
    fn ricampionamento() {
        let x = tono(440.0, 1.0);
        let y = ricampiona(&ricampiona(&x, SR, 22_050).unwrap(), 22_050, SR).unwrap();
        assert!(x[2000..46000].iter().zip(&y[2000..]).all(|(a, b)| (a - b).abs() < 2e-3));
        let alto = ricampiona(&tono(15_000.0, 1.0), SR, 16_000).unwrap();
        assert!(alto[500..15_000].iter().all(|v| v.abs() < 3e-3), "alias");
    }
    #[test]
    fn livello_e_formati() {
        let mut x = tono(500.0, 2.0);
        volume(&mut x, -20.0).unwrap();
        let mut m = ebur128::EbuR128::new(1, SR, ebur128::Mode::I).unwrap();
        m.add_frames_f32(&x).unwrap();
        assert!((m.loudness_global().unwrap() + 20.0).abs() < 0.1);
        // Un colpo forte non abbassa tutto il resto.
        x[48_000] = 3.0;
        limita(&mut x, 0.5);
        assert!(x.iter().all(|v| v.abs() <= 0.5));
        let forza = |x: &[f32]| (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt();
        assert!((forza(&x[72_000..]) / forza(&x[..40_000]) - 1.0).abs() < 0.05);
    }
    #[test]
    fn intonazione_sale() {
        let mut fase = 0f32;
        let x: Vec<f32> = (0..96_000)
            .map(|i| {
                fase += (120.0 + i as f32 / 96_000.0 * 100.0) / SR as f32;
                0.3 * (2.0 * std::f32::consts::PI * fase).sin() + 0.1 * (4.0 * std::f32::consts::PI * fase).sin()
            })
            .collect();
        let s = segno(&x, 100);
        assert!(s.y[95] > s.y[50] && s.y[50] > s.y[5], "{:?}", s.y);
        assert!(s.y.windows(2).all(|w| (w[1] - w[0]).abs() < 0.08), "{:?}", s.y);
    }
}
