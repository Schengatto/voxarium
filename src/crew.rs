//! Records a script while the words of the earlier takes are being checked: the card never waits for the processor. A line is recorded again
//! only when its words came out wrong.

use crate::app::App;
use crate::motore::Lavoro;
use crate::{audio, tr};
use anyhow::{Result, bail};
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::Duration;

/// How many takes can wait for the check before the recording waits too.
const WAITING: usize = 6;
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

impl App {
    /// `first` takes for each line, then others up to `most` while the words are wrong. False: it was stopped.
    pub fn perform(&self, s: &mut dyn Script, lines: usize, first: usize, most: usize, check: bool) -> Result<bool> {
        let check = check && (self.modello_orecchio().is_some() || fake_ear().is_some());
        let mut queue: VecDeque<(usize, usize)> = (0..lines).flat_map(|l| (0..first).map(move |a| (l, a))).collect();
        let mut waiting: Vec<(usize, usize, Receiver<Result<(String, f32)>>)> = Vec::new();
        let mut left = vec![first; lines];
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
            let next = if waiting.len() < WAITING { queue.pop_front() } else { None };
            let Some((line, attempt)) = next else {
                if waiting.is_empty() && queue.is_empty() {
                    return Ok(true);
                }
                self.vedi(|v| v.fase = "ascolto");
                std::thread::sleep(Duration::from_millis(60));
                continue;
            };
            let Some((l, language, said)) = s.job(self, line, attempt)? else {
                left[line] -= 1;
                continue;
            };
            let (file, text) = (PathBuf::from(&l.uscita), l.testo.clone());
            self.recita(l)?;
            self.vedi(|v| v.fatto += 1);
            // Read first: who receives the file may move it away.
            let x = if check { audio::leggi(&file)? } else { Vec::new() };
            s.recorded(self, line, attempt, &file)?;
            if check {
                waiting.push((line, attempt, match fake_ear() {
                    Some(wait) => pretend(wait, &text, attempt),
                    None => self.listen(&x, &language, Some(said))?,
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
