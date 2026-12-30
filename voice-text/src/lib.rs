//! Text as an instant voice reads it: numbers and symbols in words, then the sounds of the language. The same code runs in Voxarium and,
//! compiled to WebAssembly, inside the apps that use a voice.

pub mod accents;
pub mod guard;
pub mod italian;
pub mod mark;
#[cfg(target_arch = "wasm32")]
mod wasm;
pub mod words;

/// Languages an instant voice can speak today.
pub const LANGUAGES: [&str; 1] = ["it"];

/// The sounds of a text, in the IPA symbols Piper voices know.
pub fn sounds(text: &str, language: &str) -> String {
    let t = words::prepara(text, language, &[]);
    match language {
        _ => italian::sounds(&t),
    }
}

/// Sentences, so that the first one is heard while the others are still being made. A very long one is cut at a comma.
pub fn sentences(text: &str) -> Vec<String> {
    let (mut out, mut now): (Vec<String>, String) = (Vec::new(), String::new());
    let c: Vec<char> = text.chars().collect();
    for (i, &x) in c.iter().enumerate() {
        now.push(if x == '\n' { ' ' } else { x });
        let next = c.get(i + 1).copied().unwrap_or(' ');
        let long = now.chars().count();
        let end = x == '\n' || (matches!(x, '.' | '!' | '?' | '…') && (next.is_whitespace() || matches!(next, '"' | '»' | '”'))) || (matches!(x, ',' | ';' | ':') && next.is_whitespace() && long > 140);
        if end && now.trim().chars().any(char::is_alphanumeric) && !(x == '.' && abbreviation(&now)) {
            out.push(now.trim().to_string());
            now.clear();
        }
    }
    if now.trim().chars().any(char::is_alphanumeric) {
        out.push(now.trim().to_string());
    }
    out
}
fn abbreviation(s: &str) -> bool {
    let w = s.trim_end_matches('.').rsplit(|c: char| c.is_whitespace()).next().unwrap_or("").to_lowercase();
    matches!(w.as_str(), "sig" | "dott" | "prof" | "ing" | "avv" | "ecc" | "es" | "pag" | "art" | "n" | "mr" | "dr" | "st")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_text_is_cut_in_sentences() {
        assert_eq!(sentences("Ciao! Come stai? Il sig. Rossi paga 2.5 euro.\nFine"), ["Ciao!", "Come stai?", "Il sig. Rossi paga 2.5 euro.", "Fine"]);
        assert_eq!(sentences(" ... \n"), Vec::<String>::new());
    }
}
