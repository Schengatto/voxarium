//! Normalizzazione dell'italiano: numeri, ore, importi, date e sigle scritti come si leggono.
use regex::{Captures, Regex};
use std::sync::LazyLock;

const UNITA: [&str; 20] = [
    "zero", "uno", "due", "tre", "quattro", "cinque", "sei", "sette", "otto", "nove", "dieci", "undici", "dodici",
    "tredici", "quattordici", "quindici", "sedici", "diciassette", "diciotto", "diciannove",
];
const DECINE: [&str; 10] = ["", "", "venti", "trenta", "quaranta", "cinquanta", "sessanta", "settanta", "ottanta", "novanta"];
const MESI: [&str; 12] = [
    "gennaio", "febbraio", "marzo", "aprile", "maggio", "giugno", "luglio", "agosto", "settembre", "ottobre", "novembre",
    "dicembre",
];

fn sotto_mille(n: u64) -> String {
    let mut s = match n / 100 {
        0 => String::new(),
        1 => "cento".into(),
        c => format!("{}cento", UNITA[c as usize]),
    };
    let r = (n % 100) as usize;
    if r >= 20 {
        let (d, u) = (DECINE[r / 10], r % 10);
        // centottanta, non centoottanta
        if r / 10 == 8 && !s.is_empty() {
            s.pop();
        }
        match u {
            0 => s += d,
            1 | 8 => s += &format!("{}{}", &d[..d.len() - 1], UNITA[u]),
            3 => s += &format!("{d}tré"),
            _ => s += &format!("{d}{}", UNITA[u]),
        }
    } else if r > 0 {
        if r == 8 && !s.is_empty() {
            s.pop();
        }
        s += UNITA[r];
    }
    s
}

pub fn numero(n: u64) -> String {
    if n == 0 {
        return "zero".into();
    }
    let mut parti = Vec::new();
    let (miliardi, milioni) = (n / 1_000_000_000, n / 1_000_000 % 1000);
    if miliardi > 0 {
        parti.push(if miliardi == 1 { "un miliardo".into() } else { format!("{} miliardi", numero(miliardi)) });
    }
    if milioni > 0 {
        parti.push(if milioni == 1 { "un milione".into() } else { format!("{} milioni", sotto_mille(milioni)) });
    }
    let (mila, resto) = (n / 1000 % 1000, n % 1000);
    let mut coda = match mila {
        0 => String::new(),
        1 => "mille".into(),
        m => format!("{}mila", sotto_mille(m).replace('é', "e")),
    };
    if resto > 0 {
        coda += &sotto_mille(resto);
    }
    if !coda.is_empty() {
        parti.push(coda);
    }
    parti.join(" ")
}

fn ordinale(n: u64, femminile: bool) -> String {
    const PRIMI: [&str; 11] =
        ["zeresim", "prim", "second", "terz", "quart", "quint", "sest", "settim", "ottav", "non", "decim"];
    let base = if n <= 10 {
        PRIMI[n as usize].to_string()
    } else {
        let c = numero(n);
        match n % 10 {
            _ if (11..=19).contains(&(n % 100)) => format!("{}esim", &c[..c.len() - 1]),
            3 => format!("{}eesim", c.trim_end_matches('é')),
            6 => format!("{c}esim"),
            _ => format!("{}esim", &c[..c.len() - 1]),
        }
    };
    base + if femminile { "a" } else { "o" }
}

fn intero(s: &str) -> Option<u64> {
    s.replace('.', "").parse().ok()
}

fn cifre(s: &str) -> String {
    s.chars().filter_map(|c| c.to_digit(10)).map(|d| UNITA[d as usize]).collect::<Vec<_>>().join(" ")
}

fn centesimi(s: &str) -> u64 {
    let v: u64 = s.parse().unwrap_or(0);
    if s.len() == 1 { v * 10 } else { v }
}

/// Sostituzione con accesso ai caratteri vicini (la crate regex non ha lookaround).
fn sost(re: &Regex, t: &str, f: impl Fn(&Captures, Option<char>, Option<char>) -> Option<String>) -> String {
    let (mut out, mut da) = (String::with_capacity(t.len() * 2), 0);
    for c in re.captures_iter(t) {
        let m = c.get(0).unwrap();
        out += &t[da..m.start()];
        let (prima, dopo) = (t[..m.start()].chars().next_back(), t[m.end()..].chars().next());
        out += &f(&c, prima, dopo).unwrap_or_else(|| m.as_str().to_string());
        da = m.end();
    }
    out + &t[da..]
}

macro_rules! re {
    ($n:ident, $e:expr) => {
        static $n: LazyLock<Regex> = LazyLock::new(|| Regex::new($e).unwrap());
    };
}
re!(PARENTESI, r"\s*\(([^)]*)\)\s*");
re!(DATA, r"\d{1,2}/\d{1,2}/\d{4}");
re!(ORA, r"(\d{1,2}):(\d{2})");
re!(EURO_PRIMA, r"€\s*(\d{1,3}(?:\.\d{3})+|\d+)(?:,(\d{1,2}))?");
re!(EURO_DOPO, r"(\d{1,3}(?:\.\d{3})+|\d+)(?:,(\d{1,2}))?\s*(?:€|euro\b)");
re!(PERCENTO, r"(\d)\s*%");
re!(DECIMALE, r"(\d{1,3}(?:\.\d{3})+|\d+),(\d+)");
re!(ORDINALE, r"(\d+)([°ºª])");
re!(CODICE, r"\d+");
re!(VERSIONE, r"(\d+)\.(\d{1,2})");
re!(NUMERO, r"\d{1,3}(?:\.\d{3})+|\d+");
re!(PRIMA_PUNTO, r"\s+([,;:.!?])");
re!(VIRGOLA_PUNTO, r",\s*([,;:.!?])");
re!(SPAZI, r"\s+");

fn cifra(c: Option<char>) -> bool {
    c.is_some_and(|c| c.is_ascii_digit())
}
fn lettera(c: Option<char>) -> bool {
    c.is_some_and(|c| c.is_alphanumeric() || c == '_')
}

fn euro(c: &Captures) -> Option<String> {
    let n = intero(&c[1])?;
    let mut s = if n == 1 { "un euro".into() } else { format!("{} euro", numero(n)) };
    if let Some(x) = c.get(2).map(|m| centesimi(m.as_str())).filter(|x| *x > 0) {
        s += &format!(" e {}", numero(x));
    }
    Some(s)
}

fn pronuncia(mut t: String, pronunce: &[(String, String)]) -> String {
    let mut p: Vec<_> = pronunce.iter().filter(|(k, _)| !k.is_empty()).collect();
    p.sort_by_key(|(k, _)| std::cmp::Reverse(k.len()));
    for (k, v) in p {
        let re = Regex::new(&format!("(?i){}", regex::escape(k))).unwrap();
        t = sost(&re, &t, |_, a, b| (!lettera(a) && !lettera(b)).then(|| v.clone()));
    }
    t
}

pub fn normalizza(t: &str, pronunce: &[(String, String)]) -> String {
    let mut t = t.replace('’', "'").replace('…', "...");
    t = pronuncia(t, pronunce);
    // Una parentesi in testa verrebbe letta da VoxCPM2 come indicazione di tono.
    t = PARENTESI.replace_all(&t, ", $1, ").into_owned();
    t = sost(&DATA, &t, |c, a, b| {
        let v: Vec<u64> = c[0].split('/').filter_map(|x| x.parse().ok()).collect();
        if cifra(a) || cifra(b) || !(1..=31).contains(&v[0]) || !(1..=12).contains(&v[1]) {
            return None;
        }
        let g = if v[0] == 1 { "primo".into() } else { numero(v[0]) };
        Some(format!("{g} {} {}", MESI[v[1] as usize - 1], numero(v[2])))
    });
    t = sost(&ORA, &t, |c, a, b| {
        let (h, m): (u64, u64) = (c[1].parse().ok()?, c[2].parse().ok()?);
        if cifra(a) || cifra(b) || h > 23 || m > 59 {
            return None;
        }
        Some(if m == 0 { numero(h) } else { format!("{} e {}", numero(h), numero(m)) })
    });
    t = sost(&EURO_PRIMA, &t, |c, _, _| euro(c));
    t = sost(&EURO_DOPO, &t, |c, _, _| euro(c));
    t = PERCENTO.replace_all(&t, "$1 per cento").into_owned();
    t = sost(&DECIMALE, &t, |c, _, _| {
        let zeri = c[2].len() - c[2].trim_start_matches('0').len();
        let mut s = format!("{} virgola{}", numero(intero(&c[1])?), " zero".repeat(zeri));
        if let Ok(r) = c[2][zeri..].parse() {
            s += &format!(" {}", numero(r));
        }
        Some(s)
    });
    t = sost(&ORDINALE, &t, |c, _, _| Some(ordinale(c[1].parse().ok()?, &c[2] == "ª")));
    // Telefoni e codici (iniziano per zero o sono lunghi) cifra per cifra; 2.5 -> due punto cinque.
    t = sost(&CODICE, &t, |c, _, _| {
        ((c[0].len() > 1 && c[0].starts_with('0')) || c[0].len() >= 8).then(|| cifre(&c[0]))
    });
    t = sost(&VERSIONE, &t, |c, _, b| {
        (!cifra(b)).then(|| Some(format!("{} punto {}", numero(c[1].parse().ok()?), numero(c[2].parse().ok()?)))).flatten()
    });
    t = sost(&NUMERO, &t, |c, _, _| Some(numero(intero(&c[0])?)));
    t = t.replace('&', " e ");
    t = PRIMA_PUNTO.replace_all(&t, "$1").into_owned();
    t = VIRGOLA_PUNTO.replace_all(&t, "$1").into_owned();
    SPAZI.replace_all(&t, " ").trim_matches([' ', ',']).to_string()
}

/// Lingue di VoxCPM2: codice di Whisper e nome inglese, usato nella descrizione delle voci.
pub const LINGUE: [(&str, &str); 30] = [
    ("it", "Italian"), ("en", "English"), ("es", "Spanish"), ("fr", "French"), ("de", "German"), ("pt", "Portuguese"),
    ("nl", "Dutch"), ("pl", "Polish"), ("sv", "Swedish"), ("da", "Danish"), ("no", "Norwegian"), ("fi", "Finnish"),
    ("el", "Greek"), ("ru", "Russian"), ("tr", "Turkish"), ("ar", "Arabic"), ("he", "Hebrew"), ("hi", "Hindi"),
    ("zh", "Chinese"), ("ja", "Japanese"), ("ko", "Korean"), ("vi", "Vietnamese"), ("th", "Thai"), ("id", "Indonesian"),
    ("ms", "Malay"), ("tl", "Tagalog"), ("km", "Khmer"), ("lo", "Lao"), ("my", "Burmese"), ("sw", "Swahili"),
];
pub fn lingua_valida(l: &str) -> String {
    if LINGUE.iter().any(|(c, _)| *c == l) { l } else { "it" }.into()
}

/// Numeri, ore e importi si riscrivono solo in italiano; altrove li legge il modello.
pub fn prepara(t: &str, lingua: &str, pronunce: &[(String, String)]) -> String {
    if lingua == "it" {
        return normalizza(t, pronunce);
    }
    let t = PARENTESI.replace_all(&pronuncia(t.to_string(), pronunce), ", $1, ").into_owned();
    let t = PRIMA_PUNTO.replace_all(&t, "$1").into_owned();
    SPAZI.replace_all(&VIRGOLA_PUNTO.replace_all(&t, "$1"), " ").trim_matches([' ', ',']).to_string()
}

fn lettere(t: &str) -> Vec<char> {
    normalizza(t, &[])
        .to_lowercase()
        .chars()
        .filter_map(|c| match c {
            'à' | 'á' | 'â' => Some('a'),
            'è' | 'é' | 'ê' => Some('e'),
            'ì' | 'í' | 'î' => Some('i'),
            'ò' | 'ó' | 'ô' => Some('o'),
            'ù' | 'ú' | 'û' => Some('u'),
            'a'..='z' => Some(c),
            _ => None,
        })
        .collect()
}

/// Tasso di errore sulle lettere: 0 = identico. Tollera parole unite o spezzate.
pub fn errore(atteso: &str, sentito: &str, lingua: &str) -> f32 {
    // Pronunciations written after a word are not part of it. One alone stands for a word nobody can compare.
    static NOTES: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\{[A-Z0-9 ]+\}").unwrap());
    let atteso = &*NOTES.replace_all(atteso, "");
    let altre = |t: &str| t.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect::<Vec<_>>();
    let (a, b) = if lingua == "it" { (lettere(atteso), lettere(sentito)) } else { (altre(atteso), altre(sentito)) };
    let mut riga: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.iter().enumerate() {
        let mut prec = riga[0];
        riga[0] = i + 1;
        for (j, y) in b.iter().enumerate() {
            let v = (riga[j + 1] + 1).min(riga[j] + 1).min(prec + usize::from(x != y));
            prec = std::mem::replace(&mut riga[j + 1], v);
        }
    }
    riga[b.len()] as f32 / a.len().max(1) as f32
}

#[cfg(test)]
mod prove {
    use super::*;
    fn n(t: &str) -> String {
        normalizza(t, &[("SRL".into(), "esse erre elle".into()), ("AI".into(), "a i".into()), ("ecc.".into(), "eccetera".into())])
    }
    #[test]
    fn numeri() {
        for (x, s) in [(0, "zero"), (21, "ventuno"), (28, "ventotto"), (33, "trentatré"), (100, "cento"), (180, "centottanta"),
            (1000, "mille"), (1250, "milleduecentocinquanta"), (2026, "duemilaventisei"), (23000, "ventitremila"),
            (1_000_000, "un milione"), (2_300_001, "due milioni trecentomilauno")] {
            assert_eq!(numero(x), s);
        }
        assert_eq!(ordinale(23, false), "ventitreesimo");
        assert_eq!(ordinale(26, true), "ventiseiesima");
        assert_eq!(ordinale(11, false), "undicesimo");
        assert_eq!(ordinale(21, false), "ventunesimo");
    }
    #[test]
    fn frasi() {
        assert_eq!(n("Costa 1.250,50 € o 1 euro"), "Costa milleduecentocinquanta euro e cinquanta o un euro");
        assert_eq!(n("Il 3,05% del 28/12/2026 alle 9:05 e 15:00"),
            "Il tre virgola zero cinque per cento del ventotto dicembre duemilaventisei alle nove e cinque e quindici");
        assert_eq!(n("(ciao) come va (bene) oggi?"), "ciao, come va, bene, oggi?");
        assert_eq!(n("Il 1° piano, la 3ª volta"), "Il primo piano, la terza volta");
        assert_eq!(n("CODEPRESS SRL, AI ecc. MAIL"), "CODEPRESS esse erre elle, a i eccetera MAIL");
        assert_eq!(n("tel 0464 123, versione 2.5. Poi 3."), "tel zero quattro sei quattro centoventitré, versione due punto cinque. Poi tre.");
    }
    #[test]
    fn confronto() {
        assert_eq!(errore("sono le 15:30", "Sono le quindici e trenta.", "it"), 0.0);
        assert!((errore("ciao mondo", "ciao tondo", "it") - 1.0 / 9.0).abs() < 1e-6);
        assert_eq!(errore("ciao", "", "it"), 1.0);
        assert_eq!(errore("Hello, world!", "hello world", "en"), 0.0);
        assert_eq!(errore("今天天气很好。", "今天天气很好", "zh"), 0.0);
    }
    #[test]
    fn altre_lingue() {
        assert_eq!(prepara("(whispering) Hi (friend) , it's 3:30!", "en", &[]), "whispering, Hi, friend, it's 3:30!");
        assert_eq!(prepara("L'API coûte 3 €", "fr", &[("API".into(), "a pé i".into())]), "L'a pé i coûte 3 €");
    }
}
