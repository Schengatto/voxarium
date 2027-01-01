//! What an agent needs to look for the right take: it tries variants of a line, reads what was measured in each, changes one thing at a time,
//! then keeps the best as the model of a tone, puts that very recording in the project, or rejects it.
use crate::app::{App, Esito, Opzioni, impronta, leggi_json, scrivi, scrivi_json};
use crate::audio;
use crate::bans::Ban;
use crate::output::Output;
use crate::tr;
use crate::tuning::Tuning;
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};
use std::sync::Arc;

const MOST: usize = 60;

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Variant {
    pub id: String,
    pub voice: String,
    pub tone: String,
    pub language: String,
    pub text: String,
    /// For this line only, besides the standing one in the settings.
    pub direction: String,
    pub settings: Tuning,
    pub seed: u64,
    pub follow_tone: bool,
    pub model: String,
}

fn folder() -> PathBuf {
    // Among the files that other computers of the network can take.
    crate::network::root().join("variants")
}
fn raw(id: &str) -> PathBuf {
    folder().join(format!("{id}.raw.wav"))
}
fn load(id: &str) -> Result<Variant> {
    let id = id.trim();
    let id = if id.starts_with('v') && id.len() < 20 && id.chars().all(|c| c.is_ascii_alphanumeric()) { id } else { "none" };
    leggi_json(&folder().join(format!("{id}.json"))).ok().filter(|_| raw(id).exists())
        .with_context(|| tr!("Questa variante non c'è più: provane di nuove.", "This variant is no longer there: try new ones."))
}

/// Names and limits of the settings, as agents see them. The same limits are in `Tuning::checked`.
pub fn ranges() -> Value {
    json!({
        "adherence": "1 to 5, default 2. How strongly the tone and direction are acted. Higher: more theatrical, but above 3 it can sound forced or croaky. Lower: more natural",
        "quality": "4 to 50, default 10. Steps of the model: 10 is full quality, fewer are faster and less accurate, more only take longer",
        "seed": "Whole number. The same seed and settings give the same reading; another seed gives another reading of the same line",
        "direction": "Acting direction in a few English words: pace, mood, manner. For example 'slow, tired, almost whispering'",
        "close_to_sample": "true or false. Continues from the sample: closest to it, but directions are ignored. Only with the full VoxCPM2",
        "follow_tone": "true or false. By default as the new lines of this tone, which start from the sample of the voice. With true it starts from the recording kept for this tone, if there is one: closer to that delivery, but less like the voice",
        "speed": "0.5 to 2, default 1", "pitch": "-8 to 8 semitones, default 0. Beyond 3 it sounds artificial", "volume": "-12 to 6 dB, default 0",
        "pauses": "0.3 to 2.5, default 1. Length of the silences inside the line",
        "warmth": "-10 to 10 dB, low frequencies", "presence": "-10 to 10 dB, clarity of the words", "brightness": "-10 to 10 dB, high frequencies",
        "evenness": "0 to 100, makes loud and quiet parts closer", "radio": "0 to 100, old radio effect", "room": "0 to 100, echo of a room", "room_size": "0 to 100, default 40",
    })
}
/// Settings by the names agents use, over a starting point. A wrong name is an error: silently ignoring it would mislead whoever compares.
fn merge(base: &Tuning, changes: &Value) -> Result<Tuning> {
    let mut v = serde_json::to_value(base)?;
    for (k, x) in changes.as_object().into_iter().flatten() {
        let key = match k.as_str() { "quality" => "steps", "close_to_sample" => "faithful", k => k };
        if ranges().get(k).is_none() || k == "follow_tone" {
            bail!("Unknown setting '{k}'. Use: {}.", ranges().as_object().unwrap().keys().filter(|k| *k != "follow_tone").cloned().collect::<Vec<_>>().join(", "));
        }
        v[key] = x.clone();
    }
    Ok(serde_json::from_value::<Tuning>(v).context("A setting has a value of the wrong kind.")?.checked())
}
/// Settings with the names agents use.
fn shown(t: &Tuning) -> Value {
    let mut v = serde_json::to_value(t).unwrap();
    let m = v.as_object_mut().unwrap();
    for (from, to) in [("steps", "quality"), ("faithful", "close_to_sample")] {
        if let Some(x) = m.remove(from) { m.insert(to.into(), x); }
    }
    for x in m.values_mut() {
        if let Some(n) = x.as_f64().filter(|n| n.fract() != 0.0) { *x = json!((n * 100.0).round() / 100.0); }
    }
    v
}
pub fn tone_of(app: &App, t: &str) -> Result<String> {
    let t = t.trim().to_lowercase();
    let t = crate::api::TONI_EN.iter().find(|x| x.1.eq_ignore_ascii_case(&t)).map_or(t, |x| x.0.into());
    let t = if t.is_empty() { "neutro".into() } else { t };
    if !app.toni().contains_key(&t) {
        bail!("There is no tone '{t}'. Call list_voices for the tones, and use 'direction' for anything else.");
    }
    Ok(t)
}
pub fn english(t: &str) -> &str {
    crate::api::tono_en(t).unwrap_or(t)
}

/// What can be said about a recording without hearing it.
fn measure(x: &[f32], text: &str) -> Value {
    let seconds = x.len() as f32 / audio::SR as f32;
    let round = |v: f32| (f64::from(v) * 10.0).round() / 10.0;
    let part = audio::SR as usize * 4 / 10;
    let pitch: Vec<f32> = x.chunks(part).filter(|c| c.len() == part).filter_map(audio::intonazione).map(|f| 12.0 * (f / 100.0).log2()).collect();
    let level: Vec<f32> = x.chunks(audio::SR as usize / 20).map(|c| 10.0 * (c.iter().map(|v| v * v).sum::<f32>() / c.len() as f32 + 1e-9).log10()).filter(|l| *l > -45.0).collect();
    let spread = |v: &[f32]| { let m = v.iter().sum::<f32>() / v.len().max(1) as f32; (v.iter().map(|x| (x - m).powi(2)).sum::<f32>() / v.len().max(1) as f32).sqrt() };
    json!({"seconds": round(seconds), "letters_per_second": round(text.chars().filter(|c| c.is_alphanumeric()).count() as f32 / seconds.max(0.1)),
        "pitch_hz": audio::intonazione(x).map(f32::round), "pitch_variation_semitones": round(spread(&pitch)), "loudness_variation_db": round(spread(&level))})
}

/// Different readings to start from when the agent has no idea yet: the settings of the voice, then bolder and calmer ones.
fn spread(n: usize, base: &Tuning) -> Vec<Value> {
    (0..n).map(|i| {
        let (a, q) = [(0.0, 0), (0.7, 2), (-0.5, 2), (0.0, 6), (1.2, 6), (-0.8, 4)][i % 6];
        json!({"adherence": base.adherence + a, "quality": base.steps + q})
    }).collect()
}

pub fn attempt(app: &Arc<App>, c: &Value) -> Result<Value> {
    let str = |k: &str| c[k].as_str().unwrap_or("").trim().to_string();
    let from = Some(str("from")).filter(|f| !f.is_empty()).map(|f| load(&f)).transpose()?;
    let or = |k: &str, f: fn(&Variant) -> &String| Some(str(k)).filter(|v| !v.is_empty()).or_else(|| from.as_ref().map(|v| f(v).clone())).unwrap_or_default();
    let text = or("text", |v| &v.text);
    if text.is_empty() {
        bail!("Pass 'text', or 'from' with a variant to start from.");
    }
    if text.chars().count() > 600 {
        bail!("Use a short text to look for the right sound, 600 characters at most. Then generate_voices reads the whole script.");
    }
    let voice = Some(or("voice", |v| &v.voice)).filter(|v| !v.is_empty()).unwrap_or_else(|| app.impostazioni.lock().unwrap().voce.clone());
    let v = app.voce(&app.current_name(&voice.replace(' ', "_"))).ok().with_context(|| format!("There is no voice '{voice}'. Call list_voices."))?;
    let tone = tone_of(app, &or("tone", |v| &v.tone))?;
    let language = Some(or("language", |v| &v.language)).filter(|l| !l.is_empty()).unwrap_or_else(|| v.lingua.clone()).to_lowercase();
    if voice_text::words::lingua_valida(&language) != language {
        bail!("Language '{language}' isn't supported. Call list_voices for the codes.");
    }
    let base = from.as_ref().map_or_else(|| v.per_tono(&tone).clone(), |f| f.settings.clone());
    let asked: Vec<Value> = match c["variants"].as_array().filter(|a| !a.is_empty()) {
        Some(a) if a.len() > 6 => bail!("6 variants at a time at most."),
        Some(a) => a.clone(),
        None => spread(c["count"].as_u64().unwrap_or(3).clamp(1, 6) as usize, &base),
    };
    let mut plan = Vec::new();
    for a in asked {
        let mut a = a.as_object().cloned().context("Each variant is an object with the settings to change.")?;
        let direction = a.remove("direction").and_then(|d| d.as_str().map(str::to_string)).unwrap_or_else(|| or("direction", |v| &v.direction));
        let follow_tone = a.remove("follow_tone").or_else(|| c.get("follow_tone").cloned()).and_then(|x| x.as_bool()).unwrap_or_else(|| from.as_ref().map_or_else(|| v.guided.contains(&tone), |f| f.follow_tone));
        let mut settings = merge(&base, &Value::Object(a))?;
        // Changing one thing of a variant must leave its reading as it is: the seed stays, unless another one is asked for.
        let seed = settings.seed.take().or_else(|| from.as_ref().filter(|_| !c["variants"].is_null()).map(|f| f.seed));
        let n = Variant { id: format!("v{:08x}", fastrand::u32(..)), voice: v.nome.clone(), tone: tone.clone(), language: language.clone(), text: text.clone(),
            direction: direction.replace(['(', ')', '\n'], " ").chars().take(300).collect(), seed: seed.unwrap_or_else(|| fastrand::u64(1..1 << 31)), settings, follow_tone, model: app.model_name() };
        // Speed, pitch and colour are applied after the recording: with everything else equal, the same recording is used again.
        let same = from.as_ref().filter(|f| f.model == n.model && f.text == n.text && f.tone == n.tone && f.voice == n.voice && f.language == n.language && f.direction == n.direction && f.seed == n.seed && f.follow_tone == n.follow_tone
            && f.settings.direction == n.settings.direction && f.settings.adherence == n.settings.adherence && f.settings.steps == n.settings.steps && f.settings.faithful == n.settings.faithful).map(|f| raw(&f.id));
        let mut cx = app.contesto();
        let mut tuned = v.clone();
        tuned.tuning = n.settings.clone();
        tuned.tones.clear();
        cx.voci.insert(v.nome.clone(), Some(tuned));
        let mut x = app.prepara(&v.nome, &tone, &n.direction, &text, &language, &Opzioni::default(), &mut cx);
        if n.follow_tone {
            app.follow_tone(&mut x, &tone, true);
        }
        x.allowed()?;
        let unclear = crate::phonetics::doubts(&text, &language);
        if !unclear.is_empty() && c["pronunciation"] != "as_written" {
            bail!("Some words can be said in two ways: write the one you mean and call again, or pass pronunciation: \"as_written\". {}", json!(unclear));
        }
        if x.detto.is_empty() {
            bail!("The text has nothing to say.");
        }
        plan.push((n, x, same));
    }
    std::fs::create_dir_all(folder())?;
    let total = plan.len();
    let mut results = app.esiti.lock().unwrap();
    let id = app.accoda(tr!("Un agente prova {total} varianti", "An agent tries {total} variants"), move |app| {
        app.vedi(|v| v.totale = total);
        let mine = app.corrente();
        for (n, x, same) in plan {
            if app.fermato() {
                bail!(tr!("Interrotto.", "Stopped."));
            }
            app.vedi(|v| v.ora = n.id.clone());
            let r = raw(&n.id);
            match same {
                Some(old) => { std::fs::copy(old, &r)?; }
                None => {
                    let mut l = x.lavoro(&r, 0);
                    l.seme = n.seed;
                    app.recita(l)?;
                }
            }
            let y = audio::rifinisci(&r, x.finitura(&n.tone))?;
            scrivi(&folder().join(format!("{}.wav", n.id)), audio::wav(&y, audio::SR)?)?;
            let mut note = json!({"variant": n.id, "file": folder().join(format!("{}.wav", n.id)), "seed": n.seed, "direction": n.direction, "settings": shown(&n.settings),
                "follows_recorded_tone": x.riferimento.file_name().is_some_and(|f| f != "riferimento.wav"), "measured": measure(&y, &x.detto)});
            note["settings"].as_object_mut().unwrap().remove("seed");
            if app.modello_orecchio().is_some() {
                let heard = app.trascrivi(&audio::leggi(&r)?, &x.lingua)?;
                let wrong = voice_text::words::errore(&x.detto, &heard, &x.lingua);
                note["words_right"] = json!(wrong < 0.08);
                if wrong >= 0.03 { note["heard"] = json!(heard); }
            }
            scrivi_json(&folder().join(format!("{}.json", n.id)), &n)?;
            index(&n)?;
            app.vedi(|v| v.fatto += 1);
            app.esito(mine, |e| { e.fatto += 1; e.file.push(note); });
        }
        Ok(())
    })?;
    results.insert(id, Esito { stato: "in coda", totale: total, ..Default::default() });
    Ok(json!({"lavoro": id.to_string()}))
}
/// The list other computers read, and the oldest variants away.
fn index(n: &Variant) -> Result<()> {
    let f = folder().join("voices.json");
    let mut m: Map<String, Value> = leggi_json(&f).unwrap_or_default();
    m.insert(n.id.clone(), json!({"file": format!("{}.wav", n.id), "hash": n.id, "text": n.text, "voice": n.voice, "tone": english(&n.tone), "language": n.language, "ai_generated": true, "when": crate::ora_ms()}));
    while m.len() > MOST {
        let Some(k) = m.iter().min_by_key(|x| x.1["when"].as_u64()).map(|x| x.0.clone()) else { break };
        m.remove(&k);
        forget(&k);
    }
    scrivi_json(&f, &m)
}
fn forget(id: &str) {
    for e in ["wav", "raw.wav", "json"] {
        let _ = std::fs::remove_file(folder().join(format!("{id}.{e}")));
    }
}

/// The variant becomes the way this voice does a tone: its settings, and its recording as the example to listen to.
pub fn keep(app: &App, c: &Value) -> Result<Value> {
    let v = load(c["variant"].as_str().unwrap_or(""))?;
    let tone = match c["tone"].as_str().unwrap_or("") { "" => v.tone.clone(), t => tone_of(app, t)? };
    let mut t = v.settings.clone();
    // The direction of the line was part of the sound that was chosen.
    t.direction = [t.direction.trim(), v.direction.trim()].iter().filter(|d| !d.is_empty()).copied().collect::<Vec<_>>().join(", ");
    app.keep_recording(&v.voice, &tone, &v.language, &v.text, &raw(&v.id), v.seed, t.checked())?;
    Ok(json!({"voice": v.voice, "tone": english(&tone), "settings": shown(app.voce(&v.voice)?.per_tono(&tone)),
        "note": "Every new line of this voice in this tone now uses these settings, and starts from the sample of the voice. To start from this recording instead, turn on 'recording_guides_new_lines' with set_voice_settings: the tone repeats more closely, but the voice is less alike. Files already generated stay as they are."}))
}
/// That very recording, in the format of the project.
pub fn export(c: &Value, id: &str, to: &Path, out: &Output) -> Result<Value> {
    let v = load(c["variant"].as_str().unwrap_or(""))?;
    let id = crate::app::nome_valido(if id.trim().is_empty() { &v.id } else { id })?;
    let f = to.join("voices.json");
    let overwrite = c["overwrite"] == true;
    let mut m = match crate::network::own_index(&f) { Err(_) if overwrite => Map::new(), x => x?.unwrap_or_default() };
    let name = format!("{id}.{}", out.format.extension());
    let dest = to.join(&name);
    if dest.exists() && !overwrite && !m.values().any(|x| x["file"] == *name) {
        bail!(tr!("{name} esiste già e non è stato creato da Voxarium. Cambia id o cartella, oppure passa overwrite=true.", "{name} already exists and wasn't created by Voxarium. Change id or folder, or pass overwrite=true."));
    }
    let y = audio::rifinisci(&raw(&v.id), audio::Finitura { lufs: out.voice_loudness(), picco: out.peak, ..crate::app::finitura(&v.settings, &v.tone) })?;
    std::fs::create_dir_all(to)?;
    scrivi(&dest, out.encode(&y)?)?;
    let mut note = json!({"text": v.text, "voice": v.voice, "tone": english(&v.tone), "language": v.language, "ai_generated": true, "file": name,
        "duration": ((y.len() as f64 / f64::from(audio::SR) + out.silence_before + out.silence_after) * 100.0).round() / 100.0, "hash": impronta(&format!("{}{}", v.id, json!(out)))});
    m.insert(id.clone(), note.clone());
    scrivi(&f, serde_json::to_string_pretty(&m)?)?;
    note["file"] = json!(dest);
    note["id"] = json!(id);
    note.as_object_mut().unwrap().remove("hash");
    Ok(json!({"stato": "finito", "fatto": 1, "totale": 1, "file": [note], "indice": f}))
}
/// It sounds bad: the voice will not use these settings for this tone again.
pub fn reject(app: &App, c: &Value) -> Result<Value> {
    let v = load(c["variant"].as_str().unwrap_or(""))?;
    let x = audio::rifila(&audio::leggi(&raw(&v.id))?);
    app.ban_recording(&v.voice, &raw(&v.id), Ban { id: impronta(&v.id), when: crate::ora_ms(), model: v.model.clone(), tone: v.tone.clone(), language: v.language.clone(), text: v.text.clone(), seed: v.seed,
        adherence: v.settings.adherence, steps: v.settings.steps, seconds: x.len() as f32 / audio::SR as f32, shape: Some(audio::segno(&x, 64)), from: None, reason: String::new() })?;
    let text = |k: &str| c[k].as_str().unwrap_or("").to_string();
    if !text("reason").is_empty() || !text("note").is_empty() {
        app.explain_ban(&v.voice, &impronta(&v.id), &text("reason"), &text("note"), "agent")?;
    }
    let f = folder().join("voices.json");
    let mut m: Map<String, Value> = leggi_json(&f).unwrap_or_default();
    m.remove(&v.id);
    scrivi_json(&f, &m)?;
    forget(&v.id);
    Ok(json!({"rejected": v.id, "note": "This voice avoids these settings for this tone from now on. The user can lift it from the page of the voice."}))
}

/// Everything that shapes a voice, tone by tone.
pub fn describe(app: &App, name: &str) -> Result<Value> {
    let v = app.voce(&app.current_name(&name.trim().replace(' ', "_"))).ok().with_context(|| format!("There is no voice '{name}'. Call list_voices."))?;
    let samples = app.provini(&v.nome);
    let bans = app.bans(&v.nome);
    let tones: Map<String, Value> = app.toni().iter().map(|(t, d)| {
        let kept: Vec<Value> = samples.as_object().into_iter().flatten().filter(|(_, p)| p["tono"] == **t).map(|(_, p)| json!({"language": p["lingua"], "text": p["testo"], "seconds": p["durata"].as_f64().map(|s| (s * 10.0).round() / 10.0)})).collect();
        let mut x = json!({"own_settings": v.tones.contains_key(t), "recorded": kept, "recording_guides_new_lines": t != "neutro" && !kept_empty(&samples, t) && v.guided.contains(t),
            "rejected_takes": bans.iter().filter(|b| b.tone.eq_ignore_ascii_case(t)).count(), "direction": crate::access::plain(d.as_str().unwrap_or(""), 300)});
        if let Some(own) = v.tones.get(t) { x["settings"] = shown(own); }
        (english(t).to_string(), x)
    }).collect();
    Ok(json!({"voice": v.nome, "language": v.lingua, "settings": shown(&v.tuning), "tones": tones, "corrections": app.corrections(&v.nome), "ranges": ranges()}))
}
fn kept_empty(samples: &Value, tone: &str) -> bool {
    !samples.as_object().into_iter().flatten().any(|(_, p)| p["tono"] == *tone)
}
pub fn change(app: &App, c: &Value) -> Result<Value> {
    let name = c["voice"].as_str().unwrap_or("");
    let v = app.voce(&app.current_name(&name.trim().replace(' ', "_"))).ok().with_context(|| format!("There is no voice '{name}'. Call list_voices."))?;
    let tone = Some(c["tone"].as_str().unwrap_or("")).filter(|t| !t.is_empty()).map(|t| tone_of(app, t)).transpose()?;
    let reset = c["reset"] == true;
    if !reset && c["settings"].as_object().is_none_or(Map::is_empty) && c["recording_guides_new_lines"].is_null() {
        bail!("Nothing to change: pass 'settings', 'reset' or 'recording_guides_new_lines'.");
    }
    match &tone {
        Some(t) => {
            let base = if reset { v.tuning.clone() } else { v.per_tono(t).clone() };
            let new = merge(&base, &c["settings"])?;
            if reset || new != base { app.set_tone_tuning(&v.nome, t, Some(new))?; }
            if let Some(on) = c["recording_guides_new_lines"].as_bool() { app.guide_tone(&v.nome, t, on)?; }
        }
        None => {
            let base = if reset { Tuning::default() } else { v.tuning.clone() };
            app.set_tuning(&v.nome, merge(&base, &c["settings"])?)?;
        }
    }
    let v = app.voce(&v.nome)?;
    Ok(json!({"voice": v.nome, "tone": tone.as_deref().map(english), "settings": shown(tone.as_deref().map_or(&v.tuning, |t| v.per_tono(t)))}))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn settings_have_one_name_in_and_out() {
        let t = merge(&Tuning::default(), &json!({"quality": 20, "adherence": 9, "pitch": -2, "close_to_sample": true})).unwrap();
        assert_eq!((t.steps, t.adherence, t.sound.pitch, t.faithful), (20, 5.0, -2.0, true));
        let s = shown(&t);
        assert!(s["quality"] == 20 && s.get("steps").is_none());
        for k in s.as_object().unwrap().keys() { assert!(ranges().get(k).is_some(), "{k} has no explanation"); }
        let mut again = s.clone();
        if again["seed"].is_null() { again.as_object_mut().unwrap().remove("seed"); }
        assert_eq!(merge(&Tuning::default(), &again).unwrap(), t);
        assert!(merge(&t, &json!({"steps": 3})).unwrap_err().to_string().contains("quality"));
        assert!(merge(&t, &json!({"pitch": "high"})).is_err());
    }
    #[test]
    fn a_lively_reading_measures_as_lively() {
        let sing = |sway: f32| { let mut p = 0f32; (0..audio::SR as usize * 3).map(|i| { p += 200.0 * 2f32.powf(sway * (i as f32 / audio::SR as f32 * 3.0).sin() / 12.0) / audio::SR as f32; (1..8).map(|k| (std::f32::consts::TAU * p * k as f32).sin() / k as f32).sum::<f32>() * 0.2 }).collect::<Vec<f32>>() };
        let v = |s| measure(&sing(s), "ciao")["pitch_variation_semitones"].as_f64().unwrap();
        assert!(v(0.0) < 0.5 && v(5.0) > v(0.0) + 1.5, "{} {}", v(0.0), v(5.0));
    }
}
