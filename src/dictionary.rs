//! The pronunciation dictionaries: the ones inside the program, and the changes of the user over them. They can be downloaded as a text file, changed with any
//! editor and loaded again. VoxCPM2 reads phonetic symbols only in English, so in the other languages the sounds become a spelling that is read that way.
use crate::app::{App, dati, leggi_json, scrivi_json};
use crate::tr;
use anyhow::{Result, bail};
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::Read;
use std::sync::LazyLock;

/// The languages that come with words. Every other language of the models has an empty dictionary, ready for the words of the user.
pub const LANGUAGES: [&str; 5] = ["it", "en", "fr", "es", "de"];
/// Written without spaces between words: here a word is looked for anywhere in the text.
const JOINED: [&str; 6] = ["zh", "ja", "th", "km", "lo", "my"];
fn exists(l: &str) -> bool {
    voice_text::words::LINGUE.iter().any(|x| x.0 == l)
}

/// A word as the user wants it. Either may be empty.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Entry {
    pub sounds: String,
    /// Letters to read in its place.
    pub read: String,
}
/// Lower case word -> what the user wrote.
pub type Own = BTreeMap<String, Entry>;

fn unpack(zip: &[u8], name: &str) -> String {
    let mut t = String::new();
    zip::ZipArchive::new(std::io::Cursor::new(zip)).unwrap().by_name(name).unwrap().read_to_string(&mut t).unwrap();
    t
}
type Words = HashMap<String, String>;
fn load(l: &str) -> Words {
    let t = if l == "en" { unpack(include_bytes!("../risorse/cmudict.zip"), "en.txt") + "\nsiobhan SH AH0 V AO1 N" } else { unpack(include_bytes!("../risorse/ipa.zip"), &format!("{l}.txt")) };
    t.lines().filter_map(|l| l.split_once(' ')).map(|(w, s)| (w.to_string(), s.to_string())).collect()
}
/// Each one takes some megabytes once open: only when its language is used.
fn built_in(l: &str) -> Option<&'static Words> {
    static ALL: [LazyLock<Words>; 5] = [
        LazyLock::new(|| unpack(include_bytes!("../risorse/ipa.zip"), "it.txt").lines().map(|w| (w.to_string(), voice_text::italian::word(w))).collect()),
        LazyLock::new(|| load("en")), LazyLock::new(|| load("fr")), LazyLock::new(|| load("es")), LazyLock::new(|| load("de")),
    ];
    static NONE: LazyLock<Words> = LazyLock::new(Words::new);
    LANGUAGES.iter().position(|x| *x == l).map(|i| &*ALL[i]).or_else(|| exists(l).then(|| &*NONE))
}
/// German nouns are written with a capital: the word as it is first, then the other ways.
fn in_words<'a>(d: &'a Words, w: &str) -> Option<(&'a String, &'a String)> {
    let w = w.replace('’', "'");
    let low = w.to_lowercase();
    let mut cap = low.chars();
    let cap = cap.next().map(|c| c.to_uppercase().chain(cap).collect::<String>()).unwrap_or_default();
    [w, low, cap].iter().find_map(|x| d.get_key_value(x))
}
pub fn sounds(language: &str, word: &str) -> Option<&'static String> {
    in_words(built_in(language)?, word).map(|x| x.1)
}

fn file(l: &str) -> std::path::PathBuf {
    dati().join("dictionaries").join(format!("{l}.json"))
}
pub fn own(l: &str) -> Own {
    if exists(l) { leggi_json(&file(l)).unwrap_or_default() } else { Own::new() }
}
fn known(l: &str) -> Result<&'static Words> {
    built_in(l).ok_or_else(|| anyhow::anyhow!(tr!("Non c'è un vocabolario per questa lingua.", "There is no dictionary for this language.")))
}

/// Checks a word before it is kept: the error says what is wrong, for whoever is changing a long file.
fn check(l: &str, word: &str, e: &Entry) -> std::result::Result<(), String> {
    static WORD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[\p{L}\p{M}\d][\p{L}\p{M}\d'’\-.&]*$").unwrap());
    static CMU: LazyLock<HashSet<String>> = LazyLock::new(|| built_in("en").unwrap().values().flat_map(|v| v.split(' ')).map(str::to_string).collect());
    if !WORD.is_match(word) || word.chars().count() > 80 {
        return Err(tr!("«{word}» non è una parola sola", "“{word}” is not a single word"));
    }
    if e.read.chars().any(|c| "{}()[]<>\t\n".contains(c)) || e.read.chars().count() > 120 {
        return Err(tr!("«{word}»: in «leggi come» servono lettere normali", "“{word}”: “read as” takes ordinary letters"));
    }
    if l == "en" {
        if let Some(x) = e.sounds.split_whitespace().find(|x| !CMU.contains(*x)) {
            return Err(tr!("«{word}»: «{x}» non è un suono del CMU. Esempio: HH AH0 L OW1", "“{word}”: “{x}” is not a CMU sound. Example: HH AH0 L OW1"));
        }
    } else {
        const IPA: &str = "abcdefghijklmnopqrstuvwxyzæøœðθŋɐɑɒɓɔɕɖɘəɛɜɡɢɣɤɥɦɧɨɪɫɬɮɯɱɲɳɵɸɹɻɽɾʀʁʂʃʈʉʊʋʌʎʏʐʑʒʔʝçβχˈˌːˑ. \u{303}\u{329}\u{32f}\u{361}\u{325}\u{30a}\u{31d}\u{320}ãõ̃ẽĩũ";
        if let Some(x) = e.sounds.chars().find(|c| !IPA.contains(*c)) {
            return Err(tr!("«{word}»: «{x}» non è un simbolo fonetico (IPA)", "“{word}”: “{x}” is not a phonetic symbol (IPA)"));
        }
        if l == "it" && !e.sounds.is_empty() && !e.sounds.contains('ˈ') && e.sounds.chars().filter(|c| "aeiouɛɔ".contains(*c)).count() > 1 {
            return Err(tr!("«{word}»: segna l'accento con ˈ prima della vocale, per esempio prˈintʃipi", "“{word}”: mark the stress with ˈ before the vowel, for example prˈintʃipi"));
        }
    }
    Ok(())
}

/// Keeps some words. Both fields empty, or the same as the program's: the word goes back to how it was.
pub fn keep(app: &App, l: &str, words: Vec<(String, Entry)>) -> Result<Value> {
    let all = known(l)?;
    let wrong: Vec<String> = words.iter().filter(|(w, e)| !(e.read.is_empty() && in_words(all, w).is_some_and(|x| *x.1 == e.sounds))).filter_map(|(w, e)| check(l, w, e).err()).collect();
    if !wrong.is_empty() {
        let more = if wrong.len() > 8 { tr!("\n… e altre {}", "\n… and {} more", wrong.len() - 8) } else { String::new() };
        bail!(tr!("Non ho cambiato nulla. Righe da correggere: {}.\n{}{more}", "Nothing was changed. Lines to fix: {}.\n{}{more}", wrong.len(), wrong[..wrong.len().min(8)].join("\n")));
    }
    let mut mine = own(l);
    let (mut set, mut back) = (0, 0);
    for (w, mut e) in words {
        e = Entry { sounds: e.sounds.trim().into(), read: e.read.trim().into() };
        if in_words(all, &w).is_some_and(|x| *x.1 == e.sounds) {
            e.sounds.clear();
        }
        let key = w.replace('’', "'").to_lowercase();
        if e == Entry::default() {
            back += usize::from(mine.remove(&key).is_some());
        } else if mine.get(&key) != Some(&e) {
            mine.insert(key, e);
            set += 1;
        }
    }
    std::fs::create_dir_all(file(l).parent().unwrap())?;
    scrivi_json(&file(l), &mine)?;
    app.cambiato();
    Ok(json!({"changed": set, "restored": back, "own": mine.len()}))
}
pub fn reset(app: &App, l: &str) -> Result<()> {
    known(l)?;
    if file(l).exists() {
        std::fs::remove_file(file(l))?;
    }
    app.cambiato();
    Ok(())
}
pub fn list() -> Value {
    // The sizes are written here so that showing the page does not open the dictionaries: a test checks them.
    let words = |l: &str| LANGUAGES.iter().position(|x| *x == l).map_or(0, |i| SIZES[i]);
    voice_text::words::LINGUE.iter().map(|(l, _)| json!({"language": l, "words": words(l), "own": own(l).len()})).collect()
}
const SIZES: [usize; 5] = [77_917, 125_897, 85_468, 132_176, 52_631];

/// A word as it is now, or the first ones that begin like this.
pub fn find(l: &str, q: &str) -> Result<Value> {
    let (all, mine) = (known(l)?, own(l));
    let q = q.trim().replace('’', "'");
    let low = q.to_lowercase();
    let show = |w: &str| {
        let (e, b) = (mine.get(&w.to_lowercase()), in_words(all, w));
        json!({"word": b.map_or(w, |x| x.0), "sounds": e.map(|e| e.sounds.clone()).filter(|s| !s.is_empty()).or(b.map(|x| x.1.clone())).unwrap_or_default(), "read": e.map(|e| e.read.clone()).unwrap_or_default(),
            "own": e.is_some(), "known": b.is_some(), "becomes": hint(l, w, &e.cloned().unwrap_or_else(|| Entry { sounds: b.map(|x| x.1.clone()).unwrap_or_default(), read: String::new() }))})
    };
    if low.is_empty() {
        return Ok(mine.keys().take(200).map(|w| show(w)).collect());
    }
    let mut v: Vec<&str> = all.keys().map(String::as_str).chain(mine.keys().map(String::as_str)).filter(|w| w.to_lowercase().starts_with(&low)).collect();
    v.sort_by_key(|w| (w.chars().count(), w.to_lowercase()));
    let mut seen = HashSet::new();
    v.retain(|w| seen.insert(w.to_lowercase()));
    let mut out: Vec<Value> = v.into_iter().take(12).map(show).collect();
    if !out.iter().any(|x| x["word"].as_str().is_some_and(|w| w.to_lowercase() == low)) {
        out.insert(0, show(&q));
    }
    Ok(json!(out))
}

/// The whole dictionary, with the changes of the user, as a file for any editor.
pub fn export(l: &str) -> Result<String> {
    let (all, mine) = (known(l)?, own(l));
    let name = |it: &'static str, en: &'static str| if crate::inglese() { en } else { it };
    let what = match l { "it" => name("italiano", "Italian"), "en" => name("inglese", "English"), "fr" => name("francese", "French"), "es" => name("spagnolo", "Spanish"), "de" => name("tedesco", "German"), l => voice_text::words::LINGUE.iter().find(|x| x.0 == l).map_or("", |x| x.1) };
    let (kind, example) = match l {
        "en" => (name("simboli del CMU, separati da spazi, con il numero dell'accento sulle vocali", "CMU symbols separated by spaces, with the stress number on the vowels"), "siobhan\tSH AH0 V AO1 N\t"),
        "it" => (name("alfabeto fonetico IPA, con ˈ prima della vocale accentata", "phonetic alphabet, IPA, with ˈ before the stressed vowel"), "principi\tprˈintʃipi\t"),
        "fr" => (name("alfabeto fonetico IPA", "phonetic alphabet, IPA"), "oignon\tɔɲɔ̃\tognon"),
        "es" => (name("alfabeto fonetico IPA", "phonetic alphabet, IPA"), "hobby\txobi\tjobi"),
        "de" => (name("alfabeto fonetico IPA", "phonetic alphabet, IPA"), "Garage\tɡaʁaːʒə\tGarasche"),
        _ => (name("alfabeto fonetico IPA, solo come appunto: in questa lingua conta «leggi come»", "phonetic alphabet, IPA, only as a note: in this language “read as” is what counts"), "OpenAI\t\topen ei ai"),
    };
    let mut o = if crate::inglese() {
        format!("# Voxarium: {what} dictionary\n#\n# Each line has three columns separated by a TAB: word, sounds, read as.\n#   sounds    {kind}\n#   read as   optional: ordinary letters to read in place of the word. It wins over the sounds\n# Example:\n#   {example}\n#\n\
            # Change the lines you want, or add new ones, then load the file from Settings, Tones and pronunciations.\n# You can also load a file that holds only your lines: the others stay as they are.\n# To bring a word back to how it was, write the word alone.\n# What you change is always used. The other words help only when one comes out wrong.\n# Keep the file as UTF-8 text. Lines that begin with # are not read.\n")
    } else {
        format!("# Voxarium: vocabolario {what}\n#\n# Ogni riga ha tre colonne separate da un TAB: parola, suoni, leggi come.\n#   suoni        {kind}\n#   leggi come   facoltativo: lettere normali da leggere al posto della parola. Vince sui suoni\n# Esempio:\n#   {example}\n#\n\
            # Cambia le righe che vuoi, o aggiungine di nuove, poi ricarica il file da Impostazioni, Toni e pronunce.\n# Puoi anche caricare un file con le sole righe tue: le altre restano come sono.\n# Per riportare una parola com'era, scrivi la parola da sola.\n# Quello che cambi viene usato sempre. Le altre parole aiutano solo quando una esce male.\n# Salva il file come testo UTF-8. Le righe che cominciano con # non vengono lette.\n")
    };
    let mut lines: BTreeMap<String, (String, String, String)> = all.iter().map(|(w, s)| (format!("{}\t{w}", w.to_lowercase()), (w.clone(), s.clone(), String::new()))).collect();
    for (w, e) in &mine {
        let word = in_words(all, w).map_or(w, |x| x.0);
        let s = if e.sounds.is_empty() { in_words(all, w).map(|x| x.1.clone()).unwrap_or_default() } else { e.sounds.clone() };
        lines.insert(format!("{}\t{word}", w.to_lowercase()), (word.clone(), s, e.read.clone()));
    }
    for (w, s, r) in lines.into_values() {
        o += &format!("{w}\t{s}\t{r}\n");
    }
    Ok(o)
}
pub fn import(app: &App, l: &str, text: &str) -> Result<Value> {
    known(l)?;
    let mut last: HashMap<String, usize> = HashMap::new();
    let mut words: Vec<(String, Entry)> = Vec::new();
    for line in text.trim_start_matches('\u{feff}').lines().filter(|l| !l.trim().is_empty() && !l.trim_start().starts_with('#')) {
        // A spreadsheet may give semicolons, and may put quotes around.
        let cut: Vec<&str> = if line.contains('\t') { line.split('\t').collect() } else { line.split(';').collect() };
        let f = |i: usize| cut.get(i).map_or("", |x| x.trim().trim_matches('"')).to_string();
        // The same word twice, as "Weg" and "weg": the change is the one that differs from the program.
        let e = Entry { sounds: f(1), read: f(2) };
        let low = f(0).to_lowercase();
        let same = e.read.is_empty() && built_in(l).unwrap().get(&f(0)).is_some_and(|s| *s == e.sounds);
        match last.get(&low) {
            Some(_) if same => {}
            Some(i) => words[*i] = (f(0), e),
            None => { last.insert(low, words.len()); words.push((f(0), e)); }
        }
    }
    if words.is_empty() {
        bail!(tr!("In questo file non ci sono parole: ogni riga deve avere parola, suoni e «leggi come», separati da un TAB.", "There are no words in this file: each line needs word, sounds and “read as”, separated by a TAB."));
    }
    keep(app, l, words)
}

/// What to write after or in place of a word so that a model says it like this. None: nothing better than its spelling.
pub fn hint(l: &str, word: &str, e: &Entry) -> Option<String> {
    let new = if !e.read.is_empty() {
        format!("{word}{{{}}}", e.read)
    } else if e.sounds.is_empty() {
        return None;
    } else {
        match l {
            "en" => format!("{word}{{{}}}", e.sounds),
            "it" => voice_text::accents::from_sounds(word, &e.sounds)?,
            // No rules here to turn sounds into letters: only "read as" works.
            l if !LANGUAGES.contains(&l) => return None,
            _ => { let r = respell(l, &e.sounds); if r.to_lowercase() == word.to_lowercase() || r.is_empty() { return None } format!("{word}{{{r}}}") }
        }
    };
    Some(new)
}
/// The words the user changed, wherever they are in a text.
pub fn apply(text: &str, l: &str, own: &Own) -> String {
    if own.is_empty() {
        return text.to_string();
    }
    if JOINED.contains(&l) {
        let mut all: Vec<_> = own.iter().filter(|x| !x.1.read.is_empty()).collect();
        all.sort_by_key(|x| std::cmp::Reverse(x.0.chars().count()));
        return all.into_iter().fold(text.to_string(), |t, (w, e)| t.replace(w.as_str(), &e.read));
    }
    static WORD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[\p{L}\p{M}\d]+(?:['’\-.&][\p{L}\p{M}\d]+)*(\{[^{}]*\})?").unwrap());
    WORD.replace_all(text, |c: &regex::Captures| {
        let w = &c[0];
        if c.get(1).is_some() {
            return w.to_string();
        }
        let one = |w: &str| own.get(&w.replace('’', "'").to_lowercase()).and_then(|e| hint(l, w, e));
        // "l'oignon": the word after the apostrophe, when the two together are not in the dictionary.
        one(w).or_else(|| { let i = w.rfind(['\'', '’'])?; let i = i + w[i..].chars().next()?.len_utf8(); one(&w[i..]).map(|x| format!("{}{x}", &w[..i])) }).unwrap_or_else(|| w.to_string())
    }).into_owned()
}

/// Sounds into the plainest spelling of the language, the one a reader cannot get wrong.
pub fn respell(l: &str, ipa: &str) -> String {
    let s: Vec<char> = ipa.chars().filter(|c| !"ˈˌ. \u{361}\u{329}\u{32f}ʔ".contains(*c)).collect();
    let at = |i: usize| s.get(i).copied().unwrap_or(' ');
    let front = |c: char| "eiɛɪyøœʏ".contains(c);
    let vowel = |c: char| "aeiouyɑɔəɛøœɪʊʏɐ".contains(c);
    let (mut o, mut i) = (String::new(), 0);
    while i < s.len() {
        let (c, n) = (s[i], at(i + 1));
        let nasal = n == '\u{303}';
        let long = n == 'ː' || (nasal && at(i + 2) == 'ː');
        let next = at(i + 1 + usize::from(nasal) + usize::from(long));
        let before = if i > 0 { s[..i].iter().rev().find(|c| **c != 'ː' && **c != '\u{303}').copied().unwrap_or(' ') } else { ' ' };
        let mut used = 1 + usize::from(nasal) + usize::from(long);
        let x: &str = match (l, c) {
            ("fr", 'ɑ') if nasal => "an", ("fr", 'ɛ') if nasal => "in", ("fr", 'œ') if nasal => "un", ("fr", 'ɔ') if nasal => "on",
            ("fr", 'ɑ') => "â", ("fr", 'e') => "é", ("fr", 'ɛ') => "è", ("fr", 'ə') => "e", ("fr", 'ɔ') => "o", ("fr", 'o') => "ô", ("fr", 'u') => "ou", ("fr", 'y') => "u", ("fr", 'ø' | 'œ') => "eu",
            ("fr", 'w') if n == 'a' => { used = 2; "oi" } ("fr", 'w') => "ou", ("fr", 'ɥ') => "u", ("fr", 'j') if i == 0 || !vowel(before) => "i", ("fr", 'j') => "ill",
            ("fr", 'ʁ') => "r", ("fr", 'ʃ') => "ch", ("fr", 'ʒ') if vowel(n) && !front(n) => "j", ("fr", 'ʒ') => "j", ("fr", 'ɡ') if front(n) => "gu", ("fr", 'ɡ') => "g", ("fr", 'ɲ') => "gn", ("fr", 'ŋ') => "ng",
            ("fr", 's') if vowel(before) && (vowel(n) || "jwɥ".contains(n) || i + 1 == s.len()) => "ss",
            ("es", 'x') => "j", ("es", 'θ') if front(n) => "c", ("es", 'θ') => "z", ("es", 'k') if front(n) => "qu", ("es", 'k') => "c", ("es", 'ɡ') if front(n) => "gu", ("es", 'ɡ') => "g", ("es", 'ɲ') => "ñ", ("es", 'ʎ') => "ll", ("es", 'ʝ') => "y",
            ("es", 't') if n == 'ʃ' => { used = 2; "ch" } ("es", 'ʃ') => "sh", ("es", 'ɾ') => "r", ("es", 'r') if vowel(before) => "rr", ("es", 'j') => "i", ("es", 'w') if i == 0 => "hu", ("es", 'w') => "u",
            ("de", 'ɑ' | 'a' | 'ɔ' | 'ɛ') if nasal => match c { 'ɔ' => "ong", 'ɛ' => "eng", _ => "ang" },
            ("de", 'a') if n == 'ɪ' || n == 'i' => { used = 2; "ei" } ("de", 'a') if n == 'ʊ' || n == 'u' => { used = 2; "au" } ("de", 'ɔ') if n == 'ʏ' || n == 'y' || n == 'ɪ' => { used = 2; "eu" }
            ("de", 'a') if long => "ah", ("de", 'e') if long => "eh", ("de", 'ɛ') if long => "äh", ("de", 'i') if long => "ie", ("de", 'o') if long => "oh", ("de", 'u') if long => "uh", ("de", 'y') if long => "üh", ("de", 'ø') if long => "öh", ("de", 'ɔ') if long => "oh",
            ("de", 'ɛ' | 'ə') => "e", ("de", 'ɪ') => "i", ("de", 'ʊ') => "u", ("de", 'ʏ' | 'y') => "ü", ("de", 'ɔ') => "o", ("de", 'œ' | 'ø') => "ö", ("de", 'ɐ') if vowel(before) => "r", ("de", 'ɐ') => "er",
            ("de", 't') if n == 's' => { used = 2; "z" } ("de", 't') if n == 'ʃ' => { used = 2; "tsch" } ("de", 'd') if n == 'ʒ' => { used = 2; "dsch" }
            ("de", 'ʃ' | 'ʒ') => "sch", ("de", 'ç' | 'x') => "ch", ("de", 'ŋ') => "ng", ("de", 'v') => "w", ("de", 'z') => "s", ("de", 's') if vowel(before) && vowel(n) => if s[i - 1] == 'ː' || (i > 1 && vowel(s[i - 2])) { "ß" } else { "ss" }, ("de", 'ʁ') => "r", ("de", 'ɡ') => "g",
            _ => { o.push(c); i += used; continue }
        };
        o.push_str(x);
        // A nasal vowel before n or m would lose its sound without a break.
        if l == "fr" && nasal && "nm".contains(next) { o.push('-') }
        i += used;
    }
    // In French a last consonant is heard only with an e after it.
    if l == "fr" && s.last().is_some_and(|c| "bdfgklmnpstvzʃʒɡɲ".contains(*c)) { o.push('e') }
    o
}

#[cfg(test)]
mod tests {
    use super::*;
    fn e(s: &str, r: &str) -> Entry { Entry { sounds: s.into(), read: r.into() } }

    #[test]
    fn every_dictionary_opens() {
        assert_eq!(LANGUAGES.map(|l| built_in(l).unwrap().len()), SIZES);
        for (l, w, s) in [("fr", "oignon", "ɔɲɔ̃"), ("de", "garage", "ɡaʁaːʒə"), ("es", "hobby", "xobi"), ("en", "Colonel", "K ER1 N AH0 L"), ("it", "principi", "prˈintʃipɪ")] {
            assert_eq!(sounds(l, w).map(String::as_str), Some(s), "{w}");
        }
        // What is inside passes the same checks as what the user writes.
        for l in LANGUAGES {
            for (w, s) in built_in(l).unwrap() { if l != "it" { assert_eq!(check(l, w, &e(s, "")), Ok(()), "{l} {w}"); } }
        }
    }
    #[test]
    fn sounds_as_spelling() {
        for (l, s, r) in [("fr", "ɔɲɔ̃", "ognon"), ("fr", "fam", "fame"), ("fr", "məsjø", "messieu"), ("fr", "waɲɔ̃", "oignon"), ("fr", "fis", "fisse"), ("fr", "ʁɛstɔʁɑ̃", "rèstoran"), ("es", "xobi", "jobi"), ("es", "θiwdad", "ciudad"), ("es", "kesadiʝa", "quesadiya"),
            ("de", "ɡaʁaːʒə", "garahsche"), ("de", "ʃaŋsə", "schangse"), ("de", "ʃøːn", "schöhn"), ("de", "haʊ̯s", "haus"), ("de", "ʃtʁaːsə", "schtrahße"), ("de", "vasɐ", "wasser")] {
            assert_eq!(respell(l, s), r, "{s}");
        }
    }
    #[test]
    fn changes_of_the_user_reach_the_text() {
        let own: Own = [("oignon".to_string(), e("ɔɲɔ̃", "")), ("gars".to_string(), e("", "gâ")), ("c.e.".to_string(), e("", "cé eu"))].into();
        assert_eq!(apply("L'oignon du Gars{ga} et le gars.", "fr", &own), "L'oignon{ognon} du Gars{ga} et le gars{gâ}.");
        assert_eq!(apply("I Principi", "it", &[("principi".to_string(), e("prˈintʃipi", ""))].into()), "I Prìncipi");
        assert_eq!(apply("我在重庆。", "zh", &[("重庆".to_string(), e("", "崇庆"))].into()), "我在崇庆。");
        assert_eq!(apply("O WhatsApp caiu.", "pt", &[("whatsapp".to_string(), e("", "uatsápi"))].into()), "O WhatsApp{uatsápi} caiu.");
        assert_eq!(apply("Ask Siobhan.", "en", &[("siobhan".to_string(), e("SH AH0 V AO1 N", ""))].into()), "Ask Siobhan{SH AH0 V AO1 N}.");
    }
    #[test]
    fn mistakes_are_explained() {
        for (l, w, s, r) in [("en", "hello", "HH XX", ""), ("en", "two words", "HH", ""), ("fr", "oui", "w1", ""), ("it", "principi", "printʃipi", ""), ("de", "Weg", "", "{x}")] {
            assert!(check(l, w, &e(s, r)).is_err(), "{w}");
        }
    }
}
