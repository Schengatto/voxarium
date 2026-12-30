//! From Italian spelling to sounds. Spelling says almost everything; what it does not say (open or closed vowels, voiced z and s, a stressed i)
//! comes from `data/it.txt`, derived from Wiktionary through WikiPron (CC BY-SA 4.0). Where the stress falls comes from the rules below.

use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

/// Words whose sounds the rules get wrong, with the sounds written one character each (see `COMPACT`).
static SOUNDS: LazyLock<HashMap<&str, &str>> = LazyLock::new(|| include_str!("../data/it.txt").lines().chain(include_str!("../data/it-own.txt").lines()).filter_map(|l| l.split_once(' ')).collect());
/// Verbs whose third person plural and other forms are stressed on the third last syllable.
static STEMS: LazyLock<HashSet<&str>> = LazyLock::new(|| include_str!("../data/it-verbs.txt").lines().collect());
/// Frequent words stressed on the third last syllable, that no ending gives away. Without the last vowel, so that they stand for all their forms.
static THIRD_LAST: LazyLock<HashSet<&str>> = LazyLock::new(|| include_str!("../data/it-stress.txt").split_whitespace().collect());

/// Words that lean on the next one and carry no stress of their own.
const LIGHT: [&str; 72] = [
    "il", "lo", "la", "i", "gli", "le", "un", "uno", "una", "l", "d", "un'", "di", "a", "da", "in", "con", "su", "per", "tra", "fra", "e", "ed", "o", "od", "ad", "ma", "se", "che", "ne", "si", "mi", "ti", "ci",
    "vi", "me", "te", "ce", "ve", "del", "dello", "della", "dei", "degli", "delle", "al", "allo", "alla", "ai", "agli", "alle", "dal", "dallo", "dalla", "dai", "dagli", "dalle", "nel", "nello", "nella", "nei",
    "negli", "nelle", "sul", "sullo", "sulla", "sui", "sugli", "sulle", "col", "coi", "c",
];

/// One sound: C, D and Z stand for tʃ, dʒ and dz, T for ts; E and O are the open vowels; S is ʃ, N is ɲ, L is ʎ.
fn spell(c: char) -> &'static str {
    match c {
        'C' => "tʃ", 'D' => "dʒ", 'Z' => "dz", 'T' => "ts", 'E' => "ɛ", 'O' => "ɔ", 'S' => "ʃ", 'N' => "ɲ", 'L' => "ʎ", 'g' => "ɡ",
        'a' => "a", 'b' => "b", 'd' => "d", 'e' => "e", 'f' => "f", 'i' => "i", 'j' => "j", 'k' => "k", 'l' => "l", 'm' => "m", 'n' => "n", 'o' => "o",
        'p' => "p", 'r' => "r", 's' => "s", 't' => "t", 'u' => "u", 'v' => "v", 'w' => "w", 'z' => "z", _ => "",
    }
}
fn vowel(c: char) -> bool {
    matches!(c, 'a' | 'e' | 'i' | 'o' | 'u' | 'E' | 'O')
}
fn plain(c: char) -> char {
    match c { 'à' | 'á' | 'â' => 'a', 'è' | 'é' | 'ê' => 'e', 'ì' | 'í' | 'î' => 'i', 'ò' | 'ó' | 'ô' => 'o', 'ù' | 'ú' | 'û' => 'u', c => c }
}

/// Spelling to sounds, one character each, with no stress. `hiatus` holds the position of an i or u that is a vowel of its own.
pub fn letters(w: &[char], hiatus: Option<usize>) -> Vec<(char, usize)> {
    let at = |i: usize| w.get(i).map_or(' ', |c| plain(*c));
    let front = |c: char| matches!(c, 'e' | 'i');
    let v = |c: char| matches!(c, 'a' | 'e' | 'i' | 'o' | 'u');
    let marked = |i: usize| w.get(i).is_some_and(|c| plain(*c) != *c) || hiatus == Some(i);
    let mut o: Vec<(char, usize)> = Vec::new();
    let mut i = 0;
    while i < w.len() {
        let c = at(i);
        // Doubled letters: "cc", "gg", "zz" and the c of "cq" repeat the sound that follows.
        let twice = (at(i + 1) == c && !v(c)) || (c == 'c' && at(i + 1) == 'q');
        let j = if twice { i + 1 } else { i };
        let (n, m) = (at(j + 1), at(j + 2));
        // The i of "ci", "gi", "sci", "gli" before a vowel is only spelling, unless it is stressed.
        let mute = |k: usize| at(k) == 'i' && v(at(k + 1)) && !marked(k);
        let (s, used) = match c {
            'c' | 'q' if at(j) == 'q' => ('k', 1),
            's' if !twice && n == 'c' && front(m) => ('S', if mute(j + 2) { 3 } else { 2 }),
            'c' if n == 'h' => ('k', 2),
            'c' if front(n) => ('C', if mute(j + 1) { 2 } else { 1 }),
            'c' | 'k' | 'q' => ('k', 1),
            'g' if n == 'h' => ('g', 2),
            'g' if !twice && n == 'n' => ('N', 2),
            'g' if !twice && n == 'l' && m == 'i' && (i > 0 || w.len() == 3) => ('L', if mute(j + 2) { 3 } else { 2 }),
            'g' if front(n) => ('D', if mute(j + 1) { 2 } else { 1 }),
            'z' => (if i == 0 { 'Z' } else { 'T' }, 1),
            's' => {
                let before = i > 0 && v(at(i - 1));
                (if !twice && ((before && v(n) && !(i > 4 && at(i + 1) == 'e' && at(i + 2) == 'i' && i + 3 == w.len())) || matches!(n, 'b' | 'd' | 'g' | 'l' | 'm' | 'n' | 'r' | 'v')) { 'z' } else { 's' }, 1)
            }
            'x' => { o.push(('k', i)); ('s', 1) }
            'h' => (' ', 1),
            'j' | 'y' => (if v(n) { 'j' } else { 'i' }, 1),
            'i' if v(n) && !marked(i) && !(i > 0 && matches!(at(i - 1), 'r' | 'l') && i > 1 && !v(at(i - 2))) => ('j', 1),
            'u' if v(n) && !marked(i) && n != 'u' => ('w', 1),
            'i' if i > 0 && v(at(i - 1)) && at(i - 1) != 'i' && !marked(i) && !v(n) => ('j', 1),
            'u' if i > 0 && matches!(at(i - 1), 'a' | 'e') && !marked(i) => ('w', 1),
            c => (c, 1),
        };
        if s != ' ' {
            if twice { o.push((s, i)); }
            o.push((s, j));
        }
        i = j + used;
    }
    o
}

/// Which vowel is stressed, as an index in the sounds.
fn stress(word: &str, chars: &[char], s: &[(char, usize)]) -> Option<usize> {
    let nuclei: Vec<usize> = (0..s.len()).filter(|&i| vowel(s[i].0)).collect();
    if let Some(i) = s.iter().position(|(_, at)| plain(chars[*at]) != chars[*at]) {
        return Some(i);
    }
    let n = nuclei.len();
    // Cut words end in a stressed syllable: "andar", "signor", "nessun".
    if n > 1 && word.ends_with(['r', 'l', 'n']) && !word.ends_with("er") { return nuclei.last().copied() }
    if n > 1 && ["aver", "poter", "voler", "dover", "saper", "veder", "tener", "piacer", "goder", "cader", "biere"].iter().any(|e| word.ends_with(e)) { return nuclei.last().copied() }
    // "avrei", "pensai", "altrui": two vowels in the last syllable, and it is the stressed one.
    if n > 1 && s.len() > 2 && s[s.len() - 1].0 == 'j' { return nuclei.last().copied() }
    if n == 0 { return None }
    let by_rule = nuclei[(n - 1).saturating_sub(if n < 3 { 1 } else if s[s.len() - 2].0 == 'j' && ["io", "ia", "ie"].iter().any(|e| word.ends_with(e)) { 1 } else { back(word) })];
    // An open vowel is always stressed. With more than one ("lentamente") only the last counts, and the rule knows better.
    let open: Vec<usize> = nuclei.iter().copied().filter(|&i| matches!(s[i].0, 'E' | 'O')).collect();
    match open[..] { [i] if !word.ends_with("mente") => Some(i), _ => Some(by_rule) }
}
/// Where the rules alone put the stress in a word of `n` vowels, counting vowels from the first.
pub fn rule_vowel(word: &str, n: usize) -> usize {
    n.saturating_sub(1).saturating_sub(if n < 3 { 1 } else { back(word) })
}
fn stem(w: &str) -> &str {
    let r = w.strip_suffix(['a', 'e', 'i', 'o']).unwrap_or(w);
    r.strip_suffix('h').unwrap_or(r)
}
/// How many syllables come after the stressed one.
fn back(w: &str) -> usize {
    let ends = |l: &[&str]| l.iter().any(|e| w.ends_with(e) && w.len() > e.len());
    let is = |l: &[&str]| l.contains(&w);
    if is(&["capitano", "perdono", "destino", "ancora", "principio", "siano", "stiano", "diano", "consenso"]) { return if matches!(w, "siano" | "stiano" | "diano") { 2 } else { 1 } }
    // "facendolo", "parlandomi", "vedendosi", "metterlo", "scriverti".
    for c in ["mi", "ti", "lo", "la", "li", "le", "ne", "si", "ci", "vi", "gli", "sene", "selo"] {
        if let Some(r) = w.strip_suffix(c) {
            if r.len() > 4 && (r.ends_with("ando") || r.ends_with("endo")) { return 2 }
            if r.len() > 4 && r.ends_with("er") && !open_ere(r) { return 2 }
        }
    }
    // "parlano", "prendono" and, one syllable further, "abitano": the infinitive says that they are verbs.
    for (end, inf) in [("ano", "are"), ("ono", "ere"), ("ono", "ire"), ("ano", "ere"), ("ano", "ire")] {
        if let Some(r) = w.strip_suffix(end) {
            if r.len() > 1 && STEMS.contains(format!("{r}{inf}").as_str()) {
                return if inf == "are" && back(&format!("{r}a")) == 2 && r.chars().filter(|c| vowel(*c)).count() > 1 { 3 } else { 2 };
            }
        }
    }
    if ends(&["avano", "evano", "ivano", "arono", "erono", "irono", "assero", "essero", "issero", "bbero", "ettero", "ennero", "ossero", "ussero", "issimo", "issima", "issimi", "issime", "assimo", "essimo", "gono", "cono", "vono", "dono", "tono", "lono", "mono", "pono",
        "rono", "sono", "cquero", "rsero", "nsero", "lsero", "asero", "rsene", "rsela", "rselo", "rseli", "rcela", "rcelo", "rvelo", "rtelo", "rmelo", "rtela", "rmela", "esero", "isero", "usero", "osero"]) { return 2 }
    let s = stem(w);
    if THIRD_LAST.contains(s) { return 2 }
    let root = |l: &[&str]| l.iter().any(|e| s.ends_with(e) && s.len() > e.len());
    if root(&["metri", "iatri", "latri", "mbri", "legri"]) { return 1 }
    if ends(&["tria", "trio", "trie", "drio", "dria", "bria", "brio", "plio", "prio", "pria", "stia"]) { return 2 }
    if w.ends_with("ere") { return if open_ere(&w[..w.len() - 1]) { 1 } else { 2 } }
    if root(&["bil", "evol", "esim", "log", "graf", "metr", "udin", "aggin", "igin", "agin", "icol", "acol", "ecol", "ocol", "uncol", "uscol", "bol", "ul", "fer", "crat", "drom", "ane", "ene", "one", "ine", "ore", "ure", "ace", "ere", "gen", "fag", "fil", "fob", "font",
        "aul", "stic", "ologic"]) && !root(&["lavor", "favor", "signore", "sapor"]) { return 2 }
    if w.ends_with("fici") && ["uf", "edi", "bene", "sacri", "arti", "ori", "male"].iter().any(|e| w.strip_suffix("fici").is_some_and(|r| r.ends_with(e))) { return 1 }
    if s.ends_with("ic") && !(w.ends_with("trice") || w.ends_with("trici") && w != "elettrici") && !matches!(s, "amic" | "nemic" | "inimic" | "antic" | "mendic" | "ombelic" | "pudic" | "formic" | "fatic" | "vescic" | "ortic" | "rubric" | "radic" | "felic" | "infelic" | "cornic" | "vernic" | "pernic" | "naric" | "pendic" | "lombric" | "fenic" | "matric" | "cicatric" | "rusic" | "nutric") { return 2 }
    if root(&["id"]) && !["guid", "grid", "decid", "divid", "ccid", "sorrid", "condivid", "coincid", "corrid", "fid", "assid", "elid", "partid"].iter().any(|e| s.ends_with(e)) { return 2 }
    if matches!(w, "area" | "aree" | "linea" | "linee" | "video" | "aereo" | "aerei" | "aerea" | "aeree" | "abbiano" | "facciano" | "vadano" | "possano" | "vogliano" | "fecero" | "videro" | "diedero" | "stettero" | "dissero" | "vennero" | "furono" | "erano" | "parlino" | "mangino" | "arrivino" | "portino" | "trovino" | "restino" | "tornino") { return 2 }
    1
}
/// Infinitives in -ere stressed on the ending; the others ("scrivere", "mettere") are stressed before it. `r` ends in "er".
fn open_ere(r: &str) -> bool {
    ["aver", "poter", "volr", "voler", "dover", "saper", "veder", "vveder", "cader", "tener", "rimaner", "temer", "goder", "parer", "piacer", "tacer", "giacer", "seder", "suader", "valer", "doler", "soler", "mier", "tier", "nier", "dier", "vier", "rier", "lier", "sier", "zier", "chier", "banner", "mister"].iter().any(|e| r.ends_with(e))
        && !["bevader", "ricever"].contains(&r)
}

/// The sounds of a lowercase word, one character each, and which one is stressed. `lexicon`: false leaves the rules alone.
pub fn compact(w: &str, lexicon: bool) -> (Vec<char>, Option<usize>) {
    let chars: Vec<char> = w.chars().collect();
    let mut known: Option<String> = if lexicon { SOUNDS.get(w).map(|s| s.to_string()) } else { None };
    // "fotografie", "energie": as their singular says it.
    if let (true, None, Some(r)) = (lexicon, &known, w.strip_suffix("ie")) {
        known = SOUNDS.get(format!("{r}ia").as_str()).filter(|s| s.ends_with("ia")).map(|s| s[..s.len() - 1].to_string() + "e");
    }
    let mut s: Vec<(char, usize)> = match &known {
        // The lexicon does not say which letter a sound comes from: only a written accent, always on the last vowel, matters.
        Some(k) => { let first = chars.iter().position(|c| plain(*c) == *c).unwrap_or(0); let mut v: Vec<(char, usize)> = k.chars().map(|c| (c, first)).collect(); if let (Some(a), Some(l)) = (chars.iter().rposition(|c| plain(*c) != *c), v.iter().rposition(|x| vowel(x.0))) { v[l].1 = a } v }
        // "duecento", "duemila": the u is a vowel of its own.
        None => letters(&chars, if w.starts_with("duecent") || w.starts_with("duemila") { Some(1) } else { None }),
    };
    let at = if LIGHT.contains(&w) { None } else { stress(w, &chars, &s) };
    if let (None, Some(i)) = (&known, at) {
        // Without a lexicon: è and ò are open, and so are the vowels of "ie", "uo" and most third last syllables.
        let nuclei: Vec<usize> = (0..s.len()).filter(|&i| vowel(s[i].0)).collect();
        let written = chars[s[i].1];
        let open = matches!(written, 'è' | 'ò') || (plain(written) == written && ((i > 0 && matches!((s[i - 1].0, s[i].0), ('j', 'e') | ('w', 'o'))) || (nuclei.len() >= 3 && nuclei[nuclei.len() - 3] == i)));
        if open { s[i].0 = match s[i].0 { 'e' => 'E', 'o' => 'O', c => c } }
    }
    (s.into_iter().map(|x| x.0).collect(), at)
}

/// One word, in IPA with the stress before its vowel.
pub fn word(w: &str) -> String {
    let (s, at) = compact(&w.to_lowercase(), true);
    let mut o = String::new();
    let mut i = 0;
    while i < s.len() {
        let c = s[i];
        if Some(i) == at { o.push('ˈ') }
        // Stops are held, the other doubled sounds are repeated.
        if i + 1 < s.len() && s[i + 1] == c && matches!(c, 'p' | 'b' | 't' | 'd' | 'k' | 'g' | 'C' | 'D' | 'T' | 'Z') {
            o.push_str(spell(c));
            o.push('ː');
            i += 2;
            continue;
        }
        // A last i without stress is lighter.
        o.push_str(if c == 'i' && i + 1 == s.len() && Some(i) != at && s.len() > 1 { "ɪ" } else { spell(c) });
        i += 1;
    }
    o
}

pub fn sounds(t: &str) -> String {
    let mut o = String::new();
    let mut w = String::new();
    let flush = |w: &mut String, o: &mut String| if !w.is_empty() { o.push_str(&word(w)); w.clear() };
    // "dov'è", "l'acqua", "c'era": a word cut to one syllable leans on the next one.
    let lean = |w: &mut String, o: &mut String| if !w.is_empty() { let s = word(w); o.push_str(&if s.chars().filter(|c| "aeiouɛɔ".contains(*c)).count() < 2 { s.replace('ˈ', "").replace('ɛ', "e").replace('ɔ', "o") } else { s }); w.clear() };
    for c in t.chars() {
        match c {
            c if c.is_alphabetic() => w.push(c),
            '\'' | '’' => lean(&mut w, &mut o),
            _ => {
                flush(&mut w, &mut o);
                match c {
                    '.' | ',' | '!' | '?' | ';' | ':' => { while o.ends_with(' ') { o.pop(); } if !o.ends_with(c) { o.push(c) } }
                    '…' => if !o.ends_with('.') { o.push('.') },
                    _ if !o.ends_with(' ') && !o.is_empty() => o.push(' '),
                    _ => {}
                }
            }
        }
    }
    flush(&mut w, &mut o);
    let o = o.trim().to_string();
    if o.ends_with(['.', '!', '?', ',', ';', ':']) || o.is_empty() { o } else { o + "." }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn words() {
        for (w, s) in [("ciao", "tʃˈao"), ("gnomo", "ɲˈɔmo"), ("famiglia", "famˈiʎa"), ("tavolo", "tˈavolo"), ("italiano", "italjˈano"), ("parlano", "pˈarlano"), ("abitano", "ˈabitano"), ("mangiano", "mˈandʒano"),
            ("perché", "perkˈe"), ("città", "tʃitːˈa"), ("mezzo", "mˈɛdzːo"), ("pizza", "pˈitsːa"), ("scrivere", "skrˈivere"), ("vedere", "vedˈere"), ("felice", "felˈitʃe"), ("medico", "mˈɛdiko"), ("fotografie", "fotoɡrafˈie"),
            ("vorrei", "vorrˈɛj"), ("signor", "siɲˈor"), ("bellissimo", "bellˈissimo"), ("lentamente", "lentamˈente"), ("acqua", "ˈakːwa"), ("il", "il"), ("chiesa", "kjˈɛza"), ("vedendolo", "vedˈɛndolo")] {
            assert_eq!(word(w), s, "{w}");
        }
    }
    #[test]
    fn a_sentence() {
        assert_eq!(sounds("L'acqua, dov'è?"), "lˈakːwa, dovˈɛ?");
        assert_eq!(sounds("  (...)  "), ".");
        for odd in ["", "x", "ssss", "ù", "iiii", "qqq", "ghgh", "àèì", "Łódź", "漢字 ok", "c", "sc", "gli"] {
            sounds(odd);
        }
    }
}
