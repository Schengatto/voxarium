//! How words are said, when the spelling is not enough. In English the pronunciation is written after the word, `read{R EH1 D}`, with the
//! symbols of the CMU dictionary: VoxCPM2 reads them, the other models see the plain word. In Italian the written accent is the only signal the models
//! understand: `prìncipi`.
use regex::Regex;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::io::Read;
use std::sync::LazyLock;
use voice_text::accents;

static NOTES: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"([\p{L}'’-]*)\{([A-Z0-9 ]+)\}").unwrap());
/// 126,000 words, from cmudict (BSD license, inside the archive).
static ENGLISH: LazyLock<HashMap<String, String>> = LazyLock::new(|| {
    let mut t = String::new();
    zip::ZipArchive::new(std::io::Cursor::new(include_bytes!("../risorse/cmudict.zip").as_slice())).unwrap().by_name("en.txt").unwrap().read_to_string(&mut t).unwrap();
    // Corrections come last, and win.
    t.lines().chain(["siobhan SH AH0 V AO1 N"]).filter_map(|l| l.split_once(' ')).map(|(w, p)| (w.into(), p.into())).collect()
});
/// Written alike, said in two ways.
const TWO: &str = "read|R IY1 D|present: I read every day|R EH1 D|past: I read it yesterday
lead|L IY1 D|to guide|L EH1 D|the metal
live|L IH1 V|the verb|L AY1 V|live music
wind|W IH1 N D|air|W AY1 N D|to wind a clock
tear|T IH1 R|from the eye|T EH1 R|to rip
bow|B OW1|of a violin, a ribbon|B AW1|to bend, of a ship
row|R OW1|a line, to row|R AW1|a quarrel
wound|W UW1 N D|an injury|W AW1 N D|past of wind
close|K L OW1 Z|to shut|K L OW1 S|near
use|Y UW1 Z|the verb|Y UW1 S|the noun
record|R EH1 K ER0 D|the noun|R IH0 K AO1 R D|the verb
present|P R EH1 Z AH0 N T|gift, now|P R IY0 Z EH1 N T|the verb
object|AA1 B JH EH0 K T|the noun|AH0 B JH EH1 K T|the verb
content|K AA1 N T EH0 N T|what is inside|K AH0 N T EH1 N T|happy
desert|D EH1 Z ER0 T|the place|D IH0 Z ER1 T|to abandon
minute|M IH1 N AH0 T|of an hour|M AY0 N UW1 T|tiny
bass|B EY1 S|the sound|B AE1 S|the fish
sow|S OW1|to plant|S AW1|the pig
dove|D AH1 V|the bird|D OW1 V|past of dive
polish|P AA1 L IH0 SH|to shine|P OW1 L IH0 SH|from Poland";

/// The text for whoever reads it.
pub fn plain(text: &str) -> String {
    NOTES.replace_all(text, "$1").into_owned()
}
/// What the model receives.
pub fn spoken(text: &str, follows: bool) -> String {
    NOTES.replace_all(text, |c: &regex::Captures| if follows || c[1].is_empty() { if follows { format!("{{{}}}", c[2].trim()) } else { String::new() } } else { c[1].to_string() }).into_owned()
}
fn known(word: &str) -> Option<&'static String> {
    let w = word.to_lowercase().replace('’', "'");
    ENGLISH.get(&w)
}

/// Words that can be said in two ways and carry no sign of which one is meant.
pub fn doubts(text: &str, language: &str) -> Vec<Value> {
    match language {
        "it" => accents::doubts(text).into_iter().map(|d| json!({"word": d.word, "at": d.at, "options": d.options.map(|(w, it, en)| json!({"write": w, "it": it, "en": en}))})).collect(),
        "en" => {
            let word = Regex::new(r"[A-Za-z']+").unwrap();
            word.find_iter(text).filter(|m| !text[m.end()..].starts_with('{') && !text[..m.start()].ends_with('{')).filter_map(|m| {
                let low = m.as_str().to_lowercase();
                let f: Vec<&str> = TWO.lines().find(|l| l.split('|').next() == Some(&low))?.split('|').collect();
                let one = |p: &str, what: &str| json!({"write": format!("{}{{{p}}}", m.as_str()), "it": what, "en": what});
                Some(json!({"word": m.as_str(), "at": text[..m.start()].chars().count(), "options": [one(f[1], f[2]), one(f[3], f[4])]}))
            }).collect()
        }
        _ => vec![],
    }
}

/// The same text with a sign on the words that were heard wrong, for the next attempt. The same text again if there is nothing to add.
pub fn correct(text: &str, heard: &str, language: &str) -> String {
    let flat = |t: &str| t.to_lowercase().chars().map(|c| match c { 'à' | 'á' => 'a', 'è' | 'é' => 'e', 'ì' | 'í' => 'i', 'ò' | 'ó' => 'o', 'ù' | 'ú' => 'u', '’' => '\'', c => c }).collect::<String>();
    let ears: std::collections::HashSet<String> = flat(heard).split(|c: char| !c.is_alphanumeric() && c != '\'').map(str::to_string).collect();
    static WORD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[\p{L}'’]+(\{[A-Z0-9 ]+\})?").unwrap());
    WORD.replace_all(text, |c: &regex::Captures| {
        let w = &c[0];
        if c.get(1).is_some() || w.chars().count() < 3 || ears.contains(&flat(w)) {
            return w.to_string();
        }
        match language {
            "en" => known(w).map_or_else(|| w.to_string(), |p| format!("{w}{{{p}}}")),
            "it" => {
                // "dell'ancora": the accent goes on the word after the apostrophe.
                let cut = w.rfind(['\'', '’']).map_or(0, |i| i + w[i..].chars().next().unwrap().len_utf8());
                accents::accented(&w[cut..]).map_or_else(|| w.to_string(), |a| format!("{}{a}", &w[..cut]))
            }
            _ => w.to_string(),
        }
    }).into_owned()
}

/// How to write a word so that it is said right, for agents.
pub fn look_up(word: &str, language: &str) -> Value {
    let d = doubts(word, language);
    if let Some(d) = d.first() {
        return json!({"word": word, "readings": d["options"]});
    }
    let write = match language { "en" => known(word).map(|p| format!("{word}{{{p}}}")), "it" => accents::accented(word), _ => None };
    match write {
        Some(w) => json!({"word": word, "readings": [{"write": w}]}),
        None if language == "en" => json!({"word": word, "readings": [], "note": "Not in the dictionary. Write the sounds yourself after the word, in CMU symbols with stress numbers: Siobhan{SH AH0 V AO1 N}"}),
        None => json!({"word": word, "readings": [], "note": "Nothing to add: the usual spelling is enough, or this language has no dictionary here."}),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn notes_reach_only_the_model_that_reads_them() {
        let t = "I read{R EH1 D} it to {SH AH0 V AO1 N}.";
        assert_eq!(spoken(t, true), "I {R EH1 D} it to {SH AH0 V AO1 N}.");
        assert_eq!(spoken(t, false), "I read it to .");
        assert_eq!(spoken("Set {x} = {1}?", true), "Set {x} = {1}?".replace("{1}", "{1}"));
    }
    #[test]
    fn a_wrong_word_gets_a_sign() {
        assert_eq!(correct("The colonel arrived.", "the kernel arrived", "en"), "The colonel{K ER1 N AH0 L} arrived.");
        assert_eq!(correct("I medici abitano qui.", "i medici abitàvano qui", "it"), "I medici àbitano qui.");
        assert_eq!(correct("Tutto bene.", "tutto bene", "it"), "Tutto bene.");
    }
    #[test]
    fn every_reading_exists_and_differs() {
        for l in TWO.lines() {
            let f: Vec<&str> = l.split('|').collect();
            assert!(f.len() == 5 && f[1] != f[3] && known(f[0]).is_some(), "{l}");
        }
        assert_eq!(doubts("I read the record{R EH1 K ER0 D}.", "en").len(), 1);
        assert_eq!(look_up("principi", "it")["readings"][1]["write"], "prìncipi");
    }
}
