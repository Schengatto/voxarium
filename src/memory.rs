//! What each voice learned from the corrections it received, by the user or by an agent. Some corrections have a known reason and change how the
//! voice is directed from then on; notes in free words are given to the agents that direct it. Nothing here touches the recordings that exist.

use crate::access::plain;
use crate::app::{App, impronta, leggi_json, scrivi_json};
use crate::motore::Lavoro;
use crate::tr;
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const MOST: usize = 80;
/// What can be wrong with a recording, and what it means for the next ones, for agents.
pub const REASONS: [(&str, &str); 8] = [
    ("croaky", "croaky, robotic or noisy: those settings are avoided"),
    ("too_acted", "too theatrical: more natural from now on"),
    ("too_flat", "too flat: more expressive from now on"),
    ("too_fast", "too fast: slower from now on"),
    ("too_slow", "too slow: faster from now on"),
    ("not_the_voice", "does not sound like the voice: closer to its sample from now on"),
    ("wrong_words", "words skipped or misread: nothing changes in the acting, fix the text with check_pronunciation"),
    ("other", "something else, said in the note"),
];

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Lesson {
    pub id: String,
    pub when: u64,
    /// "user" or "agent".
    pub by: String,
    /// Empty: every tone.
    pub tone: String,
    pub reason: String,
    pub note: String,
    /// The recording it comes from, among the banned ones.
    pub ban: String,
    /// Afterwards the user chose by ear how this tone sounds: that choice already holds the correction.
    pub settled: bool,
}

/// What the corrections of a tone ask for: how much to change the adherence, how many more steps, and how much more acting and speed, from -3 to 3.
#[derive(Debug, Default, PartialEq)]
pub struct Effect {
    pub adherence: f32,
    pub steps: usize,
    pub acting: i32,
    pub pace: i32,
}
pub fn effect(l: &[Lesson], tone: &str) -> Effect {
    let count = |r: &str| l.iter().filter(|x| x.reason == r && !x.settled && (x.tone.is_empty() || x.tone.eq_ignore_ascii_case(tone))).count() as i32;
    // Opposite corrections cancel out, and more than three of a kind do not push any further.
    let (acting, pace, far) = ((count("too_flat") - count("too_acted")).clamp(-3, 3), (count("too_slow") - count("too_fast")).clamp(-3, 3), count("not_the_voice").min(2));
    Effect { adherence: 0.25 * (acting - far) as f32, steps: 4 * far as usize, acting, pace }
}
/// Puts the corrections into a job. They count more than what the tone says, and less than what the line itself asks for.
pub fn apply(e: &Effect, l: &mut Lavoro) {
    l.cfg = ((l.cfg + e.adherence).clamp(1.0, 5.0) * 100.0).round() / 100.0;
    l.passi = (l.passi + e.steps).min(50);
    // With no direction the voice goes on from its sample, and words would take that away.
    if l.fedele && l.guida.is_empty() || e.acting == 0 && e.pace == 0 {
        return;
    }
    const SLOW: [&str; 3] = ["slow", "lent", "unhurried"];
    const FAST: [&str; 4] = ["fast", "quick", "veloc", "hurried"];
    let is = |t: &str, w: &[&str]| w.iter().any(|w| t.to_lowercase().contains(w)) && !(w == FAST && t.to_lowercase().contains("unhurried"));
    let mut words: Vec<String> = l.guida.split(", ").map(str::trim).filter(|w| !w.is_empty()).map(str::to_string).collect();
    if e.pace != 0 && !is(&l.asked, &SLOW) && !is(&l.asked, &FAST) {
        let (same, opposite): (&[&str], &[&str]) = if e.pace < 0 { (&SLOW, &FAST) } else { (&FAST, &SLOW) };
        // The tone already says it, and it was not enough.
        let more = e.pace.abs() + words.iter().any(|w| is(w, same)) as i32;
        words.retain(|w| !is(w, opposite) && !is(w, same));
        words.push(match (e.pace < 0, more > 1) { (true, false) => "speaking slowly", (true, true) => "very slow pace with long pauses", (false, false) => "faster pace", (false, true) => "very fast pace" }.into());
    }
    if e.acting != 0 {
        words.push(if e.acting < 0 { "natural delivery" } else { "more expressive" }.into());
    }
    l.guida = words.join(", ");
}

impl App {
    pub fn lessons(&self, voice: &str) -> Vec<Lesson> {
        self.cartella_voce(voice).and_then(|d| leggi_json(&d.join("memory.json"))).unwrap_or_default()
    }
    fn change_lessons<T>(&self, voice: &str, f: impl FnOnce(&mut Vec<Lesson>) -> Result<T>) -> Result<T> {
        let voice = self.voce(voice)?.nome;
        let _g = self.memory_lock.lock().unwrap_or_else(|e| e.into_inner());
        let mut v = self.lessons(&voice);
        let r = f(&mut v)?;
        while v.len() > MOST {
            // What no longer has an effect goes first, then the oldest.
            let i = v.iter().position(|x| x.settled).unwrap_or(0);
            v.remove(i);
        }
        scrivi_json(&self.cartella_voce(&voice)?.join("memory.json"), &v)?;
        self.cambiato();
        Ok(r)
    }
    /// Adds a correction. One that comes from a banned recording takes the place of the earlier one about it.
    pub fn remember(&self, voice: &str, l: Lesson) -> Result<Lesson> {
        let reason = if l.reason.is_empty() { "other" } else { l.reason.as_str() };
        if !REASONS.iter().any(|r| r.0 == reason) {
            bail!("Unknown reason '{reason}'. Use one of: {}.", REASONS.map(|r| r.0).join(", "));
        }
        let note = plain(&l.note, 300);
        if reason == "other" && note.is_empty() {
            bail!(tr!("Scrivi che cosa deve ricordare.", "Write what it should remember."));
        }
        let when = crate::ora_ms();
        let l = Lesson { id: impronta(&format!("{when}{reason}{note}{}{}", l.tone, fastrand::u32(..))), when, reason: reason.into(), note, tone: l.tone.trim().to_lowercase(), settled: false, ..l };
        if !l.tone.is_empty() && !self.toni().contains_key(&l.tone) {
            bail!(tr!("Questo tono non esiste.", "There is no such tone."));
        }
        let out = l.clone();
        self.change_lessons(voice, |v| {
            if !l.ban.is_empty() {
                v.retain(|x| x.ban != l.ban);
            }
            // A note said twice is one note.
            v.retain(|x| l.note.is_empty() || !(x.note.eq_ignore_ascii_case(&l.note) && x.tone == l.tone && x.reason == l.reason));
            v.push(l);
            Ok(())
        })?;
        Ok(out)
    }
    /// Forgets one correction, or all of them with an empty `id`.
    pub fn forget(&self, voice: &str, id: &str) -> Result<()> {
        self.change_lessons(voice, |v| {
            let before = v.len();
            v.retain(|x| !id.is_empty() && x.id != id);
            if before == v.len() && !id.is_empty() {
                bail!(tr!("Questa correzione non c'è più.", "This correction is no longer there."));
            }
            Ok(())
        })
    }
    /// The bans that were lifted take their correction with them.
    pub fn forget_bans(&self, voice: &str, bans: &[String]) -> Result<()> {
        if !self.lessons(voice).iter().any(|x| bans.contains(&x.ban)) {
            return Ok(());
        }
        self.change_lessons(voice, |v| {
            v.retain(|x| x.ban.is_empty() || !bans.contains(&x.ban));
            Ok(())
        })
    }
    /// The user chose the sound of a tone by ear, with the corrections already in it: applying them again would go too far.
    pub fn settle(&self, voice: &str, tone: &str) -> Result<()> {
        let mine = |x: &Lesson| !x.settled && x.tone.eq_ignore_ascii_case(tone) && !matches!(x.reason.as_str(), "other" | "wrong_words" | "croaky");
        if !self.lessons(voice).iter().any(mine) {
            return Ok(());
        }
        self.change_lessons(voice, |v| {
            v.iter_mut().filter(|x| mine(x)).for_each(|x| x.settled = true);
            Ok(())
        })
    }
    /// For the agents: what to keep in mind when directing this voice.
    pub fn corrections(&self, voice: &str) -> Value {
        self.lessons(voice).iter().rev().filter(|x| !x.settled).take(30).map(|x| {
            let mut j = json!({"id": x.id, "reason": x.reason, "by": x.by, "tone": if x.tone.is_empty() { "every tone" } else { crate::variants::english(&x.tone) }});
            if !x.note.is_empty() {
                j["note"] = json!(plain(&x.note, 300));
            }
            j
        }).collect()
    }
    pub fn mcp_remember(&self, c: &Value) -> Result<Value> {
        let voice = self.agent_voice(c)?;
        let tone = match c["tone"].as_str().unwrap_or("") {
            "" => String::new(),
            t => crate::variants::tone_of(self, t)?,
        };
        let text = |k: &str| c[k].as_str().unwrap_or("").to_string();
        let l = self.remember(&voice, Lesson { by: "agent".into(), tone, reason: text("reason"), note: text("note"), ..Default::default() })?;
        Ok(json!({"voice": voice, "remembered": l.id, "corrections": self.corrections(&voice),
            "note": "It counts from the next recordings on: files already made stay as they are. The user sees it, and can remove it, in the page of the voice."}))
    }
    pub fn mcp_forget(&self, c: &Value) -> Result<Value> {
        let voice = self.agent_voice(c)?;
        let id = c["id"].as_str().filter(|x| !x.is_empty()).context("Pass the 'id' of a correction, from get_voice.")?;
        self.forget(&voice, id)?;
        Ok(json!({"voice": voice, "corrections": self.corrections(&voice)}))
    }
    fn agent_voice(&self, c: &Value) -> Result<String> {
        let name = c["voice"].as_str().unwrap_or("");
        Ok(self.voce(&self.current_name(&name.trim().replace(' ', "_"))).ok().with_context(|| format!("There is no voice '{name}'. Call list_voices."))?.nome)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn l(tone: &str, reason: &str) -> Lesson {
        Lesson { tone: tone.into(), reason: reason.into(), ..Default::default() }
    }
    #[test]
    fn corrections_add_up_cancel_out_and_stop() {
        assert_eq!(effect(&[], "triste"), Effect::default());
        let mut v = vec![l("triste", "too_acted"), l("triste", "too_fast")];
        assert_eq!(effect(&v, "triste"), Effect { adherence: -0.25, steps: 0, acting: -1, pace: -1 });
        assert_eq!(effect(&v, "allegro"), Effect::default(), "other tones are not touched");
        v.extend([l("", "too_fast"), l("", "too_fast"), l("triste", "too_fast"), l("triste", "too_flat")]);
        assert_eq!(effect(&v, "triste"), Effect { adherence: 0.0, steps: 0, acting: 0, pace: -3 });
        assert_eq!(effect(&v, "allegro").pace, -2, "a correction without a tone is for all of them");
        v.iter_mut().for_each(|x| x.settled = true);
        assert_eq!(effect(&v, "triste"), Effect::default());
        assert_eq!(effect(&[l("triste", "wrong_words"), l("triste", "other"), l("triste", "croaky")], "triste"), Effect::default());
    }
    #[test]
    fn the_line_counts_more_than_the_corrections_and_they_more_than_the_tone() {
        let direct = |reasons: &[&str], guida: &str, asked: &str, fedele| {
            let mut a = Lavoro { guida: guida.into(), asked: asked.into(), cfg: 1.1, passi: 10, fedele, ..Default::default() };
            apply(&effect(&reasons.iter().map(|r| l("", r)).collect::<Vec<_>>(), "x"), &mut a);
            assert!(a.cfg >= 1.0);
            a.guida
        };
        assert_eq!(direct(&["too_fast", "too_acted"], "sad", "", false), "sad, speaking slowly, natural delivery");
        assert_eq!(direct(&["too_fast"], "sad, slow, low energy", "", false), "sad, low energy, very slow pace with long pauses", "the tone was already slow: more than that");
        assert_eq!(direct(&["too_fast"], "cheerful, slightly faster", "", false), "cheerful, speaking slowly");
        assert_eq!(direct(&["too_fast"], "sad, very fast", "very fast", false), "sad, very fast", "the line has the last word");
        assert_eq!(direct(&["too_slow"], "calm, unhurried", "", false), "calm, faster pace");
        assert_eq!(direct(&["too_fast"], "", "", true), "", "the closest likeness has no direction");
        assert_eq!(direct(&["croaky"], "sad, slow", "", false), "sad, slow");
    }
}
