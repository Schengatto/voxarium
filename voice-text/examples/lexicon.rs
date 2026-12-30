//! Rebuilds `data/it.txt` and `data/it-verbs.txt` from the Italian file of WikiPron: `cargo run --example lexicon ita_latn_broad.tsv`.
use std::collections::BTreeMap;
use voice_text::italian::{compact, rule_vowel};

fn main() {
    let f = std::env::args().nth(1).expect("the file of WikiPron");
    let mut words: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for l in std::fs::read_to_string(f).unwrap().lines() {
        let Some((w, p)) = l.split_once('\t') else { continue };
        if w.is_empty() || !w.chars().all(|c| c.is_ascii_lowercase() || "àèéìòóù".contains(c)) { continue }
        let mut s = String::new();
        let mut odd = false;
        for x in p.split(' ') {
            s.push(match x { "t͡ʃ" => 'C', "d͡ʒ" => 'D', "d͡z" => 'Z', "t͡s" => 'T', "ɛ" => 'E', "ɔ" => 'O', "ʃ" => 'S', "ɲ" => 'N', "ʎ" => 'L', "ɡ" => 'g', "ʒ" => 'D', "ŋ" => 'n', "ɪ" => 'i', "ɾ" => 'r',
                x if x.len() == 1 && "abdefijklmnoprstuvwz".contains(x) => x.chars().next().unwrap(), _ => { odd = true; ' ' } });
        }
        // A sound and its beginning held before it: one long sound.
        let s = s.replace("dD", "DD").replace("tC", "CC").replace("tT", "TT").replace("dZ", "ZZ");
        if !odd { words.entry(w.to_string()).or_default().push(s) }
    }
    let (mut out, mut verbs, mut same) = (String::new(), String::new(), 0);
    for (w, p) in &words {
        if w.len() > 4 && ["are", "ere", "ire"].iter().any(|e| w.ends_with(e)) { verbs += w; verbs.push('\n') }
        let rule: String = compact(w, false).0.into_iter().collect();
        // Held or not between vowels, these sounds are always long: the lexicon writes them twice.
        let level = |s: &str| s.replace("SS", "S").replace("NN", "N").replace("LL", "L");
        // Among several readings: with the open vowel written, the voiced s, and two vowels in one syllable, as in the news and in dubbing.
        // An open vowel where the stress falls is worth keeping; elsewhere it is a trace of another word ("lento" in "lentamente").
        let open = |x: &str| {
            let v: Vec<char> = x.chars().filter(|c| "aeiouEO".contains(*c)).collect();
            match v.iter().position(|c| "EO".contains(*c)) { None => 0, Some(i) if i == rule_vowel(w, v.len()) => 1, _ => -1 }
        };
        let best = p.iter().max_by_key(|x| 3 * open(x) + 2 * x.contains('z') as i32 + x.chars().filter(|c| "wj".contains(*c)).count() as i32).unwrap();
        if level(best) == level(&rule) { same += 1; continue }
        out += &format!("{w} {}\n", level(best));
    }
    eprintln!("{} words, {same} from the rules alone", words.len());
    std::fs::write("data/it.txt", out).unwrap();
    std::fs::write("data/it-verbs.txt", verbs).unwrap();
}
