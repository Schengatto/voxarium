//! Records a script while the words of the earlier takes are being checked: the card never waits for the processor. A line is recorded again
//! only when its words came out wrong.

use crate::app::App;
use crate::catalog::FULL;
use crate::motore::Lavoro;
use crate::{audio, tr};
use anyhow::{Result, bail};
use std::collections::{HashMap, VecDeque};
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::Duration;

/// How many takes can wait for the check before the recording waits too.
const WAITING: usize = 80;
/// With the automatic number of takes, a line is recorded at most this many times.
pub const MOST: usize = 3;

pub trait Script {
    /// The next recording, its language, and the words it has to say. None: nobody wants the line any more, or there is nothing to do.
    fn job(&mut self, app: &App, line: usize, attempt: usize) -> Result<Option<(Lavoro, String, String)>>;
    fn recorded(&mut self, app: &App, line: usize, attempt: usize, file: &std::path::Path) -> Result<()>;
    /// What was heard in a take. Returns whether its words are right.
    fn heard(&mut self, app: &App, line: usize, attempt: usize, words: &str) -> Result<bool>;
    /// Nothing more will be recorded for this line.
    fn finished(&mut self, app: &App, line: usize) -> Result<()>;
}

/// Right enough not to be recorded again: one letter in twenty, or a single letter in a short line, is how the checker spells.
pub fn right(error: f32, said: &str) -> bool {
    error < 0.05 || error * said.chars().filter(|c| c.is_alphanumeric()).count() as f32 <= 1.01
}

/// Whether two recordings can be made at once.
fn goes_with(a: &Lavoro, b: &Lavoro) -> bool {
    !a.alone && !b.alone && a.passi == b.passi && a.lingua == b.lingua
}

impl App {
    /// `first` takes for each line, then others up to `most` while the words are wrong. False: it was stopped.
    pub fn perform(&self, s: &mut dyn Script, lines: usize, first: usize, most: usize, check: bool) -> Result<bool> {
        let check = check && (self.modello_orecchio().is_some() || fake_ear().is_some());
        let mut queue: VecDeque<(usize, usize)> = (0..lines).flat_map(|l| (0..first).map(move |a| (l, a))).collect();
        let mut waiting: Vec<(usize, usize, Receiver<Result<(String, f32)>>)> = Vec::new();
        let mut left = vec![first; lines];
        // Prepared, but waiting for others like them.
        let mut held = HashMap::<(usize, usize), (Lavoro, String, String)>::new();
        loop {
            if self.fermato() {
                return Ok(false);
            }
            let mut i = 0;
            while i < waiting.len() {
                let (line, attempt) = (waiting[i].0, waiting[i].1);
                let words = match waiting[i].2.try_recv() {
                    Err(TryRecvError::Empty) => {
                        i += 1;
                        continue;
                    }
                    Err(TryRecvError::Disconnected) => bail!(tr!("Il controllo delle parole si è interrotto.", "The word check stopped.")),
                    Ok(r) => {
                        let (words, took) = r.map_err(|e| e.context(tr!("Gli audio sono pronti, ma il controllo delle parole non è riuscito", "The audio is ready, but the word check failed")))?;
                        self.learn_pace(|p| &mut p.ear, took);
                        words
                    }
                };
                waiting.remove(i);
                left[line] -= 1;
                if s.heard(self, line, attempt, &words)? || first > 1 || attempt + 1 >= most {
                    if left[line] == 0 {
                        s.finished(self, line)?;
                    }
                } else {
                    left[line] += 1;
                    queue.push_front((line, attempt + 1));
                    self.vedi(|v| v.totale += 1);
                }
            }
            // As many as the card makes at once, with the same steps and language.
            let (most_together, mut group) = (self.together(), Vec::<(usize, usize, Lavoro, String, String)>::new());
            let mut others = Vec::new();
            let room = WAITING.saturating_sub(waiting.len());
            while group.len() < most_together.min(room) && others.len() < WAITING {
                let Some((line, attempt)) = queue.pop_front() else { break };
                if let Some((l, language, said)) = held.remove(&(line, attempt)) {
                    if group.first().is_none_or(|g| goes_with(&g.2, &l)) {
                        group.push((line, attempt, l, language, said));
                    } else {
                        held.insert((line, attempt), (l, language, said));
                        others.push((line, attempt));
                    }
                    continue;
                }
                match s.job(self, line, attempt)? {
                    None => left[line] -= 1,
                    Some((l, language, said)) if group.first().is_none_or(|g| goes_with(&g.2, &l)) => group.push((line, attempt, l, language, said)),
                    Some(x) => {
                        held.insert((line, attempt), x);
                        others.push((line, attempt));
                    }
                }
            }
            for x in others.into_iter().rev() {
                queue.push_front(x);
            }
            if group.is_empty() {
                if waiting.is_empty() && queue.is_empty() {
                    return Ok(true);
                }
                if !waiting.is_empty() {
                    self.vedi(|v| v.fase = "ascolto");
                    std::thread::sleep(Duration::from_millis(60));
                }
                continue;
            }
            // The full model brings its own ear.
            let ear = self.modello_orecchio().filter(|_| check && fake_ear().is_none() && self.modello().is_some_and(|m| m.id == FULL));
            self.recite(group.iter().map(|g| Lavoro { ear: ear.clone(), ..g.2.clone() }).collect())?;
            self.vedi(|v| (v.fatto, v.parte) = (v.fatto + group.len(), 0.0));
            for (line, attempt, l, language, said) in group {
                // Read first: who receives the file may move it away.
                let x = if check { audio::leggi(&l.uscita)? } else { Vec::new() };
                let heard = crate::ear_card::heard(&l.uscita);
                s.recorded(self, line, attempt, &l.uscita)?;
                if check {
                    waiting.push((line, attempt, match fake_ear() {
                        Some(wait) => pretend(wait, &l.testo, attempt),
                        None => self.listen(&x, &language, Some(said), heard)?,
                    }));
                } else {
                    left[line] -= 1;
                    if left[line] == 0 {
                        s.finished(self, line)?;
                    }
                }
            }
        }
    }
}

/// For the tests, with the test engine: how many milliseconds the check takes.
fn fake_ear() -> Option<u64> {
    std::env::var("VOXARIUM_FINTO_EAR").ok()?.parse().ok()
}
/// It hears the right words, unless the line says SBAGLIA: then the first take is wrong, and with SBAGLIA SEMPRE every take is.
fn pretend(wait: u64, text: &str, attempt: usize) -> Receiver<Result<(String, f32)>> {
    let (tx, rx) = std::sync::mpsc::channel();
    let words = if text.contains("SBAGLIA SEMPRE") || text.contains("SBAGLIA") && attempt == 0 { "tutt'altro".to_string() } else { text.to_string() };
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(wait));
        let _ = tx.send(Ok((words, wait as f32 / 1000.0)));
    });
    rx
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_spelling_of_the_checker_is_not_an_error() {
        let ok = |said: &str, heard: &str| super::right(crate::testo::errore(said, heard, "it"), said);
        // Real answers of Whisper to takes that sounded right.
        assert!(ok("Perché se n'è andato?", "Perché se ne è andato."));
        assert!(ok("Papà! Papà! Mi racconti una storia?", "Papà, papà, mi racconta una storia?"));
        assert!(ok("Come fai tu quando lavori al computer.", "Com fai tu quando lavori al computer?"));
        // And to takes that did not.
        assert!(!ok("Come me!", "Cami!"));
        assert!(!ok("Macinava i perché.", "La bacchina va, i perché?"));
        assert!(!ok("Papà! Papà! Mi racconti una storia?", "Pupè, pupè, mi racconti una storia?"));
    }
}
