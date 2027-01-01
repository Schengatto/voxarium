//! Recordings that sound bad. Each voice remembers them, with the settings they came from, and stops using those settings for that tone.

use crate::app::{App, Take, finitura, impronta, leggi_json, scrivi_json};
use crate::audio::Segno;
use crate::motore::Lavoro;
use crate::tr;
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::path::PathBuf;

const MOST: usize = 200;

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Ban {
    pub id: String,
    pub when: u64,
    /// The speech model: the same numbers mean something else to another one.
    pub model: String,
    pub tone: String,
    pub language: String,
    pub text: String,
    pub seed: u64,
    pub adherence: f32,
    pub steps: usize,
    pub seconds: f32,
    pub shape: Option<Segno>,
    /// What was wrong with it, one of `memory::REASONS`. Empty: it sounded bad.
    pub reason: String,
    /// Where it was, so that a ban by mistake can be undone.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from: Option<From>,
}
#[derive(Clone, Serialize, Deserialize)]
pub struct From {
    pub project: String,
    pub line: String,
    pub take: Take,
    pub chosen: bool,
}

/// The settings to use for a tone: those asked for, or the closest ones that were banned less. A little less adherence and a few more steps
/// give a cleaner and more natural sound, at the cost of some acting and time.
pub fn steer(bans: &[Ban], model: &str, tone: &str, adherence: f32, steps: usize) -> (f32, usize) {
    // Too fast or too theatrical says nothing against the settings: the memory of the voice takes care of that.
    let bad = |b: &Ban| matches!(b.reason.as_str(), "" | "croaky" | "other");
    let count = |a: f32, s: usize| bans.iter().filter(|b| bad(b) && b.model == model && b.tone.eq_ignore_ascii_case(tone) && b.steps == s && (b.adherence - a).abs() < 0.05).count();
    (0..4).map(|i| (((adherence - 0.2 * i as f32).max(1.0) * 100.0).round() / 100.0, (steps + 2 * i).min(50))).min_by_key(|x| count(x.0, x.1)).unwrap_or((adherence, steps))
}

impl App {
    pub fn bans(&self, voice: &str) -> Vec<Ban> {
        self.cartella_voce(voice).and_then(|d| leggi_json(&d.join("bans.json"))).unwrap_or_default()
    }
    pub fn ban_audio(&self, voice: &str, id: &str) -> Result<PathBuf> {
        if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric()) {
            bail!("id");
        }
        Ok(self.cartella_voce(voice)?.join("bans").join(format!("{id}.wav")))
    }
    fn change_bans<T>(&self, voice: &str, f: impl FnOnce(&mut Vec<Ban>) -> Result<T>) -> Result<T> {
        let _g = self.ban_lock.lock().unwrap_or_else(|e| e.into_inner());
        let voice = self.voce(voice)?.nome;
        let mut v = self.bans(&voice);
        let r = f(&mut v)?;
        while v.len() > MOST {
            let _ = std::fs::remove_file(self.ban_audio(&voice, &v.remove(0).id)?);
        }
        scrivi_json(&self.cartella_voce(&voice)?.join("bans.json"), &v)?;
        Ok(r)
    }
    pub fn model_name(&self) -> String {
        self.modello().map(|m| m.id).unwrap_or_default()
    }
    /// Keeps a job away from what was banned for its voice, and gives it what the voice learned. `exact`: these settings were chosen on purpose, only the seed may change.
    pub fn avoid_bans(&self, voice: &str, tone: &str, exact: bool, l: &mut Lavoro) {
        if !exact {
            crate::memory::apply(&crate::memory::effect(&self.lessons(voice), tone), l);
        }
        let bans = self.bans(voice);
        if bans.is_empty() {
            return;
        }
        let model = self.model_name();
        if !exact {
            (l.cfg, l.passi) = steer(&bans, &model, tone, l.cfg, l.passi);
        }
        while bans.iter().any(|b| b.model == model && b.seed == l.seme) {
            l.seme = l.seme.wrapping_add(1013);
        }
    }
    /// A take of a project leaves its line and joins the bans of its voice.
    pub fn ban_take(&self, project: &str, line: &str, file: &str) -> Result<Value> {
        let d = self.progetto(project)?;
        let r = d.righe.iter().find(|r| r.id == line).context(tr!("Questa battuta non esiste più.", "This line no longer exists."))?;
        let t = r.takes.iter().find(|t| t.file == file).context(tr!("Questo take non esiste più.", "This take no longer exists."))?.clone();
        let voice = self.voce(&r.voce)?;
        // Takes made before settings were noted down: those of the voice are the best guess.
        let (cfg, steps) = if t.passi > 0 { (t.cfg, t.passi) } else { let x = voice.per_tono(&r.tono); (d.opzioni.adherence.unwrap_or(x.adherence), d.opzioni.steps.unwrap_or(x.steps)) };
        let b = Ban {
            id: impronta(&format!("{project}/{line}/{file}")), when: crate::ora_ms(), model: self.model_name(), tone: r.tono.clone(),
            language: if r.lingua.is_empty() { voice.lingua.clone() } else { r.lingua.clone() }, text: r.testo.clone(), seed: t.seme, adherence: cfg, steps, seconds: t.durata,
            shape: Some(t.segno.clone()), from: Some(From { project: project.into(), line: line.into(), chosen: r.scelto.as_deref() == Some(file), take: t }), reason: String::new(),
        };
        let audio = self.ban_audio(&voice.nome, &b.id)?;
        std::fs::create_dir_all(audio.parent().unwrap())?;
        let old = self.cartella_progetto(project)?.join("take").join(file);
        std::fs::copy(&old, &audio).context(tr!("Questa registrazione non si può leggere.", "This recording can't be read."))?;
        let id = b.id.clone();
        self.change_bans(&voice.nome, |v| {
            v.retain(|x| x.id != b.id);
            v.push(b);
            Ok(())
        })?;
        self.modifica(project, |d| {
            if let Some(r) = d.righe.iter_mut().find(|r| r.id == line) {
                r.takes.retain(|t| t.file != file);
                if r.scelto.as_deref() == Some(file) {
                    (r.scelto, r.manuale) = (r.takes.last().map(|t| t.file.clone()), false);
                }
            }
            Ok(())
        })?;
        let _ = std::fs::remove_file(old);
        self.cambiato();
        Ok(json!({"voice": voice.nome, "id": id}))
    }
    /// A recording that is in no project and no tone joins the bans.
    pub fn ban_recording(&self, voice: &str, raw: &std::path::Path, b: Ban) -> Result<()> {
        let audio = self.ban_audio(voice, &b.id)?;
        std::fs::create_dir_all(audio.parent().unwrap())?;
        std::fs::copy(raw, &audio)?;
        self.change_bans(voice, |v| {
            v.push(b);
            Ok(())
        })?;
        self.cambiato();
        Ok(())
    }
    /// The recorded example of a tone joins the bans, and the tone waits for a new one.
    pub fn ban_sample(&self, voice: &str, key: &str) -> Result<Value> {
        let voice = self.voce(voice)?;
        let d = self.cartella_voce(&voice.nome)?.join("provini");
        let mut i = self.provini(&voice.nome);
        let p = i.get(key).cloned().context(tr!("Questa registrazione non c'è più: registrala di nuovo.", "This recording is gone: record it again."))?;
        let (tone, t) = (p["tono"].as_str().unwrap_or("").to_string(), voice.per_tono(p["tono"].as_str().unwrap_or("")));
        let b = Ban {
            id: impronta(&format!("{key}/{}", p["quando"])), when: crate::ora_ms(), model: self.model_name(), tone, language: p["lingua"].as_str().unwrap_or("").into(),
            text: p["testo"].as_str().unwrap_or("").into(), seed: p["seed"].as_u64().unwrap_or(0),
            adherence: p["adherence"].as_f64().map_or(t.adherence, |x| (x as f32 * 100.0).round() / 100.0), steps: p["steps"].as_u64().map_or(t.steps, |x| x as usize),
            seconds: p["durata"].as_f64().unwrap_or(0.0) as f32, shape: serde_json::from_value(p["segno"].clone()).ok(), from: None, reason: String::new(),
        };
        let audio = self.ban_audio(&voice.nome, &b.id)?;
        std::fs::create_dir_all(audio.parent().unwrap())?;
        let raw = d.join(format!("{key}.raw.wav"));
        let raw = if raw.exists() { raw } else { d.join(format!("{key}.wav")) };
        std::fs::copy(raw, &audio).context(tr!("Questa registrazione non si può leggere.", "This recording can't be read."))?;
        let id = b.id.clone();
        self.change_bans(&voice.nome, |v| {
            v.push(b);
            Ok(())
        })?;
        i.as_object_mut().unwrap().remove(key);
        scrivi_json(&d.join("indice.json"), &i)?;
        self.cambiato();
        Ok(json!({"voice": voice.nome, "id": id}))
    }
    /// Lifts one ban, or all of them with an empty `id`. `restore` also puts the take back in its line.
    pub fn unban(&self, voice: &str, id: &str, restore: bool) -> Result<()> {
        let gone = self.change_bans(voice, |v| {
            let (gone, stay): (Vec<Ban>, Vec<Ban>) = v.drain(..).partition(|b| id.is_empty() || b.id == id);
            *v = stay;
            Ok(gone)
        })?;
        self.forget_bans(voice, &gone.iter().map(|b| b.id.clone()).collect::<Vec<_>>())?;
        for b in gone {
            let audio = self.ban_audio(voice, &b.id)?;
            if let (true, Some(f)) = (restore, b.from) {
                std::fs::copy(&audio, self.cartella_progetto(&f.project)?.join("take").join(&f.take.file))?;
                self.modifica(&f.project, |d| {
                    if let Some(r) = d.righe.iter_mut().find(|r| r.id == f.line) {
                        if f.chosen {
                            r.scelto = Some(f.take.file.clone());
                        }
                        r.takes.push(f.take);
                    }
                    Ok(())
                })?;
            }
            let _ = std::fs::remove_file(audio);
        }
        self.cambiato();
        Ok(())
    }
    /// Says what was wrong with a banned recording, so that the voice learns from it.
    pub fn explain_ban(&self, voice: &str, id: &str, reason: &str, note: &str, by: &str) -> Result<()> {
        let tone = self.bans(voice).into_iter().find(|b| b.id == id).context(tr!("Questa registrazione non c'è più: registrala di nuovo.", "This recording is gone: record it again."))?.tone;
        let l = self.remember(voice, crate::memory::Lesson { by: by.into(), tone, reason: reason.into(), note: note.into(), ban: id.into(), ..Default::default() })?;
        self.change_bans(voice, |v| {
            v.iter_mut().filter(|b| b.id == id).for_each(|b| b.reason = l.reason.clone());
            Ok(())
        })
    }
    /// The banned recording as it was heard, with the sound of the voice.
    pub fn hear_ban(&self, voice: &str, id: &str) -> Result<Vec<u8>> {
        let v = self.voce(voice)?;
        let b = self.bans(&v.nome).into_iter().find(|b| b.id == id).context(tr!("Questa registrazione non c'è più: registrala di nuovo.", "This recording is gone: record it again."))?;
        crate::audio::wav(&crate::audio::rifinisci(&self.ban_audio(&v.nome, id)?, finitura(v.per_tono(&b.tone), &b.tone))?, crate::audio::SR)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn ban(tone: &str, adherence: f32, steps: usize) -> Ban {
        Ban { model: "m".into(), tone: tone.into(), adherence, steps, ..Default::default() }
    }
    #[test]
    fn banned_settings_are_avoided_and_come_back() {
        let mut b = vec![];
        assert_eq!(steer(&b, "m", "triste", 2.0, 10), (2.0, 10));
        b.push(ban("triste", 2.0, 10));
        assert_eq!(steer(&b, "m", "triste", 2.0, 10), (1.8, 12));
        assert_eq!(steer(&b, "m", "allegro", 2.0, 10), (2.0, 10), "other tones are not touched");
        assert_eq!(steer(&b, "other", "triste", 2.0, 10), (2.0, 10), "other models are not touched");
        b.extend([ban("triste", 1.8, 12), ban("triste", 1.6, 14)]);
        assert_eq!(steer(&b, "m", "triste", 2.0, 10), (1.4, 16));
        b.push(ban("triste", 1.4, 16));
        assert_eq!(steer(&b, "m", "triste", 2.0, 10), (2.0, 10), "with every choice banned, the first one is as good as any");
        b.remove(0);
        b.pop();
        assert_eq!(steer(&b, "m", "triste", 2.0, 10), (2.0, 10));
        assert_eq!(steer(&[ban("triste", 1.0, 50)], "m", "triste", 1.0, 50), (1.0, 50), "never out of range");
    }
}
