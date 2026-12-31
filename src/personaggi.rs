//! Gli attori della compagnia: chi sono e quale sta meglio con una voce.
use serde::Deserialize;
use std::sync::LazyLock;

#[derive(Deserialize)]
pub struct Personaggio {
    pub n: u8,
    pub en: String,
    sesso: char,
    eta: i32,
    /// Iniziali: caldo (w), profondo (d), delicato (g), brillante (b), graffiato (r), acuto (h).
    timbri: String,
    /// Iniziali: racconta (n), amico (f), speaker (p), cartone (c), insegna (t).
    stili: String,
    parole: Vec<String>,
    /// Animals, monsters and puppets: they play a voice only if its name, its description or a cartoon style calls for them.
    #[serde(default)]
    creature: bool,
}

pub const DATI: &str = include_str!("../risorse/personaggi.json");
pub static TUTTI: LazyLock<Vec<Personaggio>> = LazyLock::new(|| serde_json::from_str(DATI).expect("personaggi.json"));

pub fn esiste(n: u64) -> bool {
    (1..=TUTTI.len() as u64).contains(&n)
}
pub fn di(n: u8) -> Option<&'static Personaggio> {
    TUTTI.get((n as usize).checked_sub(1)?)
}

macro_rules! figure {
    ($($n:literal)*) => { &[$(include_bytes!(concat!("../ui/personaggi/", $n, ".webp"))),*] };
}
static FIGURE: &[&[u8]] = figure!(1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 22 23 24 25 26 27 28 29 30 31 32 33 34 35 36
    37 38 39 40 41 42 43 44 45 46 47 48 49 50 51 52 53 54 55 56 57 58 59 60 61 62 63 64 65 66 67 68 69 70 71 72
    73 74 75 76 77 78 79 80 81 82 83 84 85 86 87 88 89 90 91 92 93 94 95 96 97 98 99 100);
pub fn figura(n: usize) -> Option<&'static [u8]> {
    FIGURE.get(n.checked_sub(1)?).copied()
}

/// L'attore piu' adatto. Contano, nell'ordine: sesso ed eta', un mestiere citato nel nome o nella descrizione, timbro e stile;
/// chi ha gia' una voce passa in fondo. `hz` e' l'intonazione media del campione, per le voci clonate che non hanno descrizione.
pub fn scegli(nome: &str, descrizione: &str, hz: Option<f32>, usati: &[u8]) -> u8 {
    let testo = format!("{nome} {descrizione}").to_lowercase();
    let parole: Vec<&str> = testo.split(|c: char| !c.is_alphanumeric()).filter(|p| !p.is_empty()).collect();
    let ha = |v: &[&str]| parole.iter().any(|p| v.contains(p));
    let bimbo = ha(&["little", "child", "kid", "bambino", "bambina", "bimbo", "bimba"]);
    let donna = ha(&["female", "woman", "girl", "lady", "femminile", "donna", "ragazza", "bambina", "bimba", "signora", "nonna", "grandma"]);
    let uomo = ha(&["male", "man", "boy", "gentleman", "maschile", "uomo", "ragazzo", "bambino", "bimbo", "signore", "nonno", "grandpa"]);
    let (sesso, eta) = match (donna, uomo, hz) {
        (true, false, _) => (Some('F'), None),
        (false, true, _) => (Some('M'), None),
        (_, _, Some(h)) if h > 285.0 => (None, Some(8)),
        (_, _, Some(h)) => (Some(if h > 160.0 { 'F' } else { 'M' }), None),
        _ => (None, None),
    };
    let eta = if bimbo { Some(8) } else if ha(&["teenage", "teenager", "teen", "adolescente", "ragazzo", "ragazza"]) { Some(15) }
        else if ha(&["elderly", "old", "aged", "seventies", "eighties", "anziano", "anziana", "vecchio", "vecchia", "nonna", "nonno", "grandma", "grandpa"]) { Some(74) }
        else if ha(&["fifties", "sixties", "cinquant", "sessant"]) { Some(51) } else if ha(&["forties", "quarant"]) { Some(43) }
        else if ha(&["thirties", "trent"]) { Some(31) } else if ha(&["twenties", "young", "vent", "giovane"]) { Some(24) } else { eta };
    const TIMBRI: [(char, &[&str]); 6] = [
        ('w', &["warm", "caldo", "calda"]), ('d', &["deep", "resonant", "low", "profondo", "profonda", "grave"]),
        ('g', &["soft", "gentle", "whispery", "delicato", "delicata", "dolce"]), ('b', &["bright", "crisp", "clear", "brillante", "squillante"]),
        ('r', &["raspy", "textured", "hoarse", "gravelly", "graffiato", "roca", "rauca"]), ('h', &["high", "pitched", "playful", "acuto", "acuta", "giocoso"]),
    ];
    const STILI: [(char, &[&str]); 5] = [
        ('n', &["narrator", "storyteller", "audiobook", "narratore", "storia", "storie"]), ('f', &["friend", "chatting", "amico", "amica"]),
        ('p', &["professional", "announcer", "over", "speaker", "professionista"]), ('c', &["cartoon", "theatrical", "animated", "cartone", "cartoni"]),
        ('t', &["teacher", "patient", "insegnante", "maestra", "maestro"]),
    ];
    // Stesso nome, stesso attore: a parita' di punti decide un'impronta del nome.
    let caso = |n: u8| nome.bytes().fold(n as u32 * 7919 + 17, |h, b| (h ^ b as u32).wrapping_mul(16_777_619)) % 100;
    TUTTI.iter().max_by_key(|p| {
        let mut v = 0i32;
        if sesso.is_some_and(|s| s != p.sesso) { v -= 1000 }
        match eta {
            Some(e) => v -= (e - p.eta).abs() * if e < 18 || p.eta < 18 { 30 } else { 14 },
            // Eta' ignota: un adulto, non un bambino.
            None if p.eta < 20 => v -= 400,
            None => {}
        }
        // "narrator" e "teacher" sono anche stili: come mestiere pesano solo se stanno nel nome della voce.
        let nel_nome = |w: &String| nome.to_lowercase().split(|c: char| !c.is_alphanumeric()).any(|x| x == w);
        if p.parole.iter().any(nel_nome) { v += 500 }
        else if p.parole.iter().any(|w| !["narrator", "teacher", "narratore", "maestra", "speaker"].contains(&w.as_str()) && parole.contains(&w.as_str())) { v += 300 }
        else if p.creature { v -= 600 }
        v += TIMBRI.iter().filter(|(k, w)| p.timbri.contains(*k) && ha(w)).count() as i32 * 60;
        v += STILI.iter().filter(|(k, w)| p.stili.contains(*k) && ha(w)).count() as i32 * 70;
        v -= usati.iter().filter(|u| **u == p.n).count() as i32 * 90;
        v * 100 + caso(p.n) as i32
    }).map_or(20, |p| p.n)
}

#[cfg(test)]
mod prove {
    use super::*;
    #[test]
    fn compagnia_completa() {
        assert_eq!(TUTTI.len(), FIGURE.len());
        assert!(TUTTI.iter().enumerate().all(|(i, p)| p.n as usize == i + 1 && figura(p.n as usize).is_some_and(|b| b.starts_with(b"RIFF"))));
        assert!(figura(0).is_none() && figura(FIGURE.len() + 1).is_none() && di(0).is_none());
    }
    #[test]
    fn scelta() {
        let s = |n: &str, d: &str| di(scegli(n, d, None, &[])).unwrap();
        for (sesso, chi) in [('F', "Female"), ('M', "Male")] {
            for (eta, fascia) in [("in the twenties", 20..33), ("in the thirties", 24..42), ("in the fifties", 42..60), ("elderly", 65..90)] {
                for timbro in ["warm", "deep and resonant", "soft and gentle", "bright and crisp", "raspy and textured", "high-pitched and playful"] {
                    let p = s("Prova", &format!("{chi} native Italian speaker, {eta}, {timbro} voice, speaking like an engaging audiobook narrator"));
                    assert!(p.sesso == sesso && fascia.contains(&p.eta), "{chi} {eta} {timbro}: {}", p.en);
                }
            }
        }
        let bimbo = s("X", "Little girl native Italian speaker, warm voice, speaking like someone chatting naturally with a friend");
        assert!(bimbo.sesso == 'F' && bimbo.eta < 11);
        assert_eq!(s("Nonna Rosa", "Female native Italian speaker, elderly, warm voice, speaking like an engaging audiobook narrator").n, 19);
        assert_eq!(s("Strega", "Female native Italian speaker, in the fifties, raspy and textured voice").n, 15);
        assert_eq!(s("Io", "").sesso, di(scegli("Io", "", None, &[])).unwrap().sesso);
        assert_eq!(di(scegli("Io", "", Some(110.0), &[])).unwrap().sesso, 'M');
        assert!(di(scegli("Io", "", Some(320.0), &[])).unwrap().eta < 12);
        // An ordinary voice is never given to a beast, a named one is.
        for d in ["Male native Italian speaker, in the forties, deep and resonant voice", "Male native Italian speaker, in the fifties, raspy and textured voice", "Male native Italian speaker, elderly, warm voice"] {
            assert!((0..40).all(|i| !di(scegli(&format!("Voce {i}"), d, None, &[])).unwrap().creature), "{d}");
        }
        for (name, n) in [("Lupo", 78), ("Drago", 89), ("Robin Hood", 74), ("Orco", 79), ("Troll", 76)] {
            assert_eq!(s(name, "Male native Italian speaker, in the forties, warm voice").n, n, "{name}");
        }
        assert_eq!(s("Pinocchio", "Little boy native Italian speaker").n, 85);
        // Due voci uguali non finiscono sullo stesso attore.
        let d = "Male native Italian speaker, elderly, warm voice, speaking like an engaging audiobook narrator";
        let a = scegli("A", d, None, &[]);
        assert_ne!(a, scegli("A", d, None, &[a]));
    }
}
