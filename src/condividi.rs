//! Set di voci da condividere: un file .voxarium (zip) con campioni, trascrizioni e descrizioni.
use crate::tr;
use crate::app::{App, Voce};
use crate::audio;
use anyhow::{Context, Result, bail};
use serde_json::{Value, json};
use std::io::{Cursor, Read, Write};

const INDICE: &str = "voxarium.json";
/// Un campione di 31 secondi a 48 kHz pesa 3 MB: oltre, il file non e' nostro.
const MASSIMO: u64 = 12_000_000;

pub fn esporta(app: &App, nomi: &[String]) -> Result<Vec<u8>> {
    if nomi.is_empty() {
        bail!(tr!("Scegli almeno una voce da esportare.", "Choose at least one voice to export."));
    }
    let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let opz = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let mut voci = Vec::new();
    for (i, n) in nomi.iter().enumerate() {
        let v = app.voce(n)?;
        let file = format!("voci/{i}.wav");
        z.start_file(&file, opz)?;
        z.write_all(&std::fs::read(app.cartella_voce(&v.nome)?.join("riferimento.wav"))?)?;
        // The recordings that say how each tone sounds go with the voice.
        let mut auditions = Vec::new();
        for (k, mut p) in app.provini(&v.nome).as_object().cloned().unwrap_or_default() {
            if let Ok(b) = std::fs::read(app.cartella_voce(&v.nome)?.join("provini").join(format!("{k}.raw.wav"))) {
                let file = format!("toni/{i}-{}.wav", auditions.len());
                z.start_file(&file, opz)?;
                z.write_all(&b)?;
                p["file"] = json!(file);
                auditions.push(p);
            }
        }
        voci.push(json!({"nome": v.nome, "testo": v.testo, "descrizione": v.descrizione, "lingua": v.lingua, "personaggio": v.personaggio, "tuning": v.tuning, "tones": v.tones, "unguided": v.unguided, "auditions": auditions, "file": file}));
    }
    z.start_file(INDICE, opz)?;
    z.write_all(serde_json::to_string_pretty(&json!({"formato": 1, "voci": voci}))?.as_bytes())?;
    Ok(z.finish()?.into_inner())
}

pub fn importa(app: &App, b: &[u8]) -> Result<Value> {
    let mut z = zip::ZipArchive::new(Cursor::new(b)).ok().context(tr!("Questo file non è un set di voci.", "This file isn't a voice set."))?;
    let mut leggi = |n: &str| -> Result<Vec<u8>> {
        let mut out = Vec::new();
        // Limite sui byte estratti, non su quelli dichiarati.
        z.by_name(n)?.take(MASSIMO + 1).read_to_end(&mut out)?;
        if out.len() as u64 > MASSIMO {
            bail!(tr!("Il set contiene un file troppo grande.", "The set contains a file that is too large."));
        }
        Ok(out)
    };
    let i: Value = leggi(INDICE).ok().and_then(|b| serde_json::from_slice(&b).ok()).context(tr!("Questo file non è un set di voci.", "This file isn't a voice set."))?;
    if i["formato"] != 1 {
        bail!(tr!("Questo set viene da una versione più recente: aggiorna Voxarium.", "This set comes from a newer version: update Voxarium."));
    }
    // Prima si controlla tutto, poi si scrive: un set rovinato non lascia voci a meta'.
    let mut nuove = Vec::new();
    for v in i["voci"].as_array().filter(|v| !v.is_empty() && v.len() <= 200).context(tr!("Il set è vuoto.", "The set is empty."))? {
        let t = |k: &str, max: usize| v[k].as_str().unwrap_or("").chars().filter(|c| !c.is_control()).take(max).collect::<String>();
        let nome = crate::app::nome_valido(&t("nome", 60))?;
        let (x, sr) = voxcpm_rs::audio::load_audio_bytes(&leggi(v["file"].as_str().unwrap_or(""))?)
            .map_err(|_| anyhow::anyhow!(tr!("Il campione della voce «{nome}» è danneggiato.", "The sample for the voice “{nome}” is damaged.")))?;
        let x = audio::ricampiona(&x, sr, audio::SR)?;
        if !(2.0..=35.0).contains(&(x.len() as f32 / audio::SR as f32)) {
            bail!(tr!("Il campione della voce «{nome}» è danneggiato.", "The sample for the voice “{nome}” is damaged."));
        }
        let mut auditions = Vec::new();
        for p in v["auditions"].as_array().into_iter().flatten().take(60) {
            let said = |k: &str| p[k].as_str().unwrap_or("").chars().filter(|c| !c.is_control()).take(1000).collect::<String>();
            // A tone that can't be read is left out: it can be recorded again.
            let Some((y, r)) = leggi(&said("file")).ok().and_then(|b| voxcpm_rs::audio::load_audio_bytes(&b).ok()) else { continue };
            let y = audio::ricampiona(&y, r, audio::SR)?;
            if (0.3..=60.0).contains(&(y.len() as f32 / audio::SR as f32)) {
                auditions.push((said("tono"), said("lingua"), said("testo"), y, (p["seed"].as_u64().unwrap_or(1), p["adherence"].as_f64().unwrap_or(2.0) as f32, p["steps"].as_u64().unwrap_or(10) as usize)));
            }
        }
        let unguided: Vec<String> = serde_json::from_value(v["unguided"].clone()).unwrap_or_default();
        nuove.push((nome, x, t("testo", 2000), t("descrizione", 1000), t("lingua", 5), v["personaggio"].as_u64().filter(|n| crate::personaggi::esiste(*n)).unwrap_or(0) as u8, serde_json::from_value::<crate::tuning::Tuning>(v["tuning"].clone()).unwrap_or_default().checked(),
            serde_json::from_value::<std::collections::BTreeMap<String, crate::tuning::Tuning>>(v["tones"].clone()).unwrap_or_default(), auditions, unguided));
    }
    let (mut aggiunte, mut presenti) = (Vec::new(), Vec::new());
    for (nome, x, testo, descrizione, lingua, personaggio, tuning, tones, auditions, unguided) in nuove {
        let uguale = |v: &Voce| v.testo == testo && v.descrizione == descrizione && v.nome.starts_with(&nome);
        if app.voci().iter().any(uguale) {
            presenti.push(nome);
            continue;
        }
        let libero = (1..).map(|k| if k == 1 { nome.clone() } else { format!("{nome}_{k}") })
            .find(|n| !app.cartella_voce(n).is_ok_and(|d| d.exists())).unwrap();
        app.salva_voce(&libero, &x, &testo, &descrizione, &lingua, personaggio)?;
        app.set_tuning(&libero, tuning)?;
        for (tono, t) in tones {
            // A tone that this copy does not have is skipped.
            let _ = app.set_tone_tuning(&libero, &tono, Some(t));
        }
        for (tono, lingua, testo, y, used) in auditions {
            if app.toni().contains_key(&tono) {
                app.add_audition(&libero, &tono, &lingua, &testo, &y, used)?;
            }
        }
        for t in unguided {
            let _ = app.guide_tone(&libero, &t, false);
        }
        aggiunte.push(libero);
    }
    Ok(json!({"aggiunte": aggiunte, "presenti": presenti}))
}
