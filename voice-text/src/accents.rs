//! Italian words that are written alike and said in two ways, and the written accent that tells them apart. The models follow it most of the times.
use crate::italian;

pub struct Doubt {
    pub word: String,
    /// In characters, from the start of the text.
    pub at: usize,
    /// The word with its accent, what it means in Italian and in English. The first is the most common.
    pub options: [(String, &'static str, &'static str); 2],
}
/// Word, then the two readings. A sentence says which one is right: no rule here tries to guess.
const PAIRS: &str = "ancora|ancóra,di nuovo,still, again|àncora,della nave,anchor
principi|princìpi,regole o inizi,principles|prìncipi,figli di re,princes
subito|sùbito,adesso,right away|subìto,sofferto,suffered
capitano|capitàno,chi comanda,captain|càpitano,succedono,they happen
capitani|capitàni,chi comanda,captains|càpitani,ti succeda,may happen to you
ambito|àmbito,settore,field|ambìto,desiderato,coveted
circuito|circùito,percorso,circuit|circuìto,raggirato,deceived
desideri|desidèri,voglie,wishes|desìderi,tu vuoi,you wish
nocciolo|nòcciolo,del frutto o della questione,core|nocciòlo,l'albero,hazel tree
perdono|perdóno,il gesto,forgiveness|pèrdono,non vincono,they lose
compito|cómpito,da svolgere,task|compìto,educato,polite
regia|regìa,del film,direction|règia,del re,royal
balia|balìa,in potere di,mercy (at the mercy of)|bàlia,che allatta,wet nurse
seguito|séguito,il resto,follow-up|seguìto,pedinato,followed
tendine|tèndine,del muscolo,tendon|tendìne,alla finestra,little curtains
viola|viòla,il colore o il fiore,violet|vìola,trasgredisce,violates
retina|rètina,dell'occhio,retina|retìna,piccola rete,small net
condomini|condòmini,chi ci abita,residents|condomìni,gli edifici,blocks of flats
intuito|intùito,la dote,intuition|intuìto,capito,sensed
maledico|maledìco,io impreco,I curse|malèdico,che sparla,slanderous
altero|àltero,io modifico,I alter|altèro,superbo,haughty
impari|ìmpari,non equo,uneven|impàri,tu apprendi,you learn
rubino|rubìno,la pietra,ruby|rùbino,che portino via,may they steal
turbine|tùrbine,di vento,whirlwind|turbìne,le macchine,turbines
decade|dècade,dieci giorni o anni,decade|decàde,va in rovina,it declines
bacino|bacìno,d'acqua o del corpo,basin|bàcino,che diano baci,may they kiss
formica|formìca,l'insetto,ant|fòrmica,il materiale,laminate
frustino|frustìno,da cavallo,riding crop|frùstino,che colpiscano,may they whip
predico|prèdico,io esorto,I preach|predìco,io prevedo,I foretell
pettino|pèttino,i capelli,I comb|pettìno,del vestito,bib";

fn parse() -> Vec<(&'static str, [(&'static str, &'static str, &'static str); 2])> {
    PAIRS.lines().filter_map(|l| {
        let mut p = l.split('|');
        let word = p.next()?;
        let mut one = || { let mut f = p.next()?.splitn(3, ','); Some((f.next()?, f.next()?, f.next()?)) };
        let (a, b) = (one()?, one()?);
        (a.0 != b.0 && !a.1.is_empty()).then_some((word, [a, b]))
    }).collect()
}
/// The words of a text that could be said in two ways. Those that already carry an accent are clear.
pub fn doubts(text: &str) -> Vec<Doubt> {
    let pairs = parse();
    let c: Vec<char> = text.chars().collect();
    let (mut out, mut i) = (Vec::new(), 0);
    while i < c.len() {
        let from = i;
        while i < c.len() && c[i].is_alphabetic() { i += 1 }
        if i > from {
            let word: String = c[from..i].iter().collect();
            let low = word.to_lowercase();
            // Very common words are asked about only where the rarer reading is possible: "l'ancora", "ha subito".
            let before: String = c[..from].iter().collect::<String>().trim_end().to_lowercase();
            let last = before.split_whitespace().last().unwrap_or("").to_string();
            let sure = match low.as_str() {
                "ancora" => !(before.ends_with(['\'', '’']) || ["un", "la", "una", "senza", "con"].contains(&last.as_str())),
                "subito" => !["ho", "hai", "ha", "abbiamo", "avete", "hanno", "aver", "avere", "avendo", "aveva", "avevano", "danno", "torto", "furto", "stato", "è"].contains(&last.as_str()),
                _ => false,
            };
            if let Some((_, o)) = pairs.iter().find(|p| p.0 == low && !sure) {
                let like = |s: &str| if c[from].is_uppercase() { let mut x = s.chars(); x.next().map_or(String::new(), |f| f.to_uppercase().chain(x).collect()) } else { s.to_string() };
                out.push(Doubt { at: from, options: o.map(|(w, it, en)| (like(w), it, en)), word });
            }
        } else { i += 1 }
    }
    out
}

/// A word with its stress written, when it is not where most words have it and the spelling allows it. Used for words that came out wrong.
pub fn accented(word: &str) -> Option<String> {
    let low = word.to_lowercase();
    let chars: Vec<char> = low.chars().collect();
    if chars.iter().any(|c| "àèéìòóù".contains(*c)) { return None }
    let (s, at) = italian::compact(&low, true);
    let is = |c: char| "aeiouEO".contains(c);
    let rule = italian::letters(&chars, None);
    let (nuclei, places): (Vec<usize>, Vec<usize>) = ((0..s.len()).filter(|i| is(s[*i])).collect(), rule.iter().filter(|x| is(x.0)).map(|x| x.1).collect());
    let n = nuclei.iter().position(|i| Some(*i) == at)?;
    if nuclei.len() < 3 || nuclei.len() != places.len() { return None }
    let mark = match s[nuclei[n]] { 'a' => 'à', 'e' => 'é', 'E' => 'è', 'i' => 'ì', 'o' => 'ó', 'O' => 'ò', _ => 'ù' };
    let mut w: Vec<char> = word.chars().collect();
    w[places[n]] = if w[places[n]].is_uppercase() { mark.to_uppercase().next()? } else { mark };
    Some(w.into_iter().collect())
}

/// The accent where a phonetic spelling says: "ˈ" stands before the stressed vowel.
pub fn from_sounds(word: &str, sounds: &str) -> Option<String> {
    let before = sounds.split_once('ˈ')?;
    let n = before.0.chars().filter(|c| "aeiouɛɔ".contains(*c)).count();
    let vowel = before.1.chars().find(|c| "aeiouɛɔ".contains(*c))?;
    let low: Vec<char> = word.to_lowercase().chars().collect();
    let at = italian::letters(&low, None).iter().filter(|x| "aeiouEO".contains(x.0)).map(|x| x.1).nth(n)?;
    let mark = match vowel { 'a' => 'à', 'e' => 'é', 'ɛ' => 'è', 'i' => 'ì', 'o' => 'ó', 'ɔ' => 'ò', _ => 'ù' };
    let mut w: Vec<char> = word.chars().collect();
    w[at] = if w[at].is_uppercase() { mark.to_uppercase().next()? } else { mark };
    Some(w.into_iter().collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn two_readings() {
        let d = doubts("Ancora una volta il càpitano e l'ancora: subito! Ha subito un furto.");
        assert_eq!(d.iter().map(|x| (x.at, x.word.as_str(), x.options[1].0.as_str())).collect::<Vec<_>>(), [(33, "ancora", "àncora"), (52, "subito", "subìto")]);
        for (w, o) in parse() {
            for (x, ..) in o {
                let flat: String = x.chars().map(|c| match c { 'à' => 'a', 'è' | 'é' => 'e', 'ì' | 'ï' => 'i', 'ò' | 'ó' => 'o', 'ù' => 'u', c => c }).collect();
                assert_eq!(flat, w);
            }
        }
    }
    #[test]
    fn the_stress_in_writing() {
        for (w, a) in [("tavolo", "tàvolo"), ("abitano", "àbitano"), ("Medico", "Mèdico"), ("telefono", "telèfono")] {
            assert_eq!(accented(w).as_deref(), Some(a), "{w}");
        }
        assert_eq!(accented("città"), None);
        assert_eq!(accented("casa"), None);
        assert_eq!(from_sounds("Principi", "prˈintʃipi").as_deref(), Some("Prìncipi"));
        assert_eq!(from_sounds("principi", "printʃˈipi").as_deref(), Some("princìpi"));
        assert_eq!(from_sounds("pesca", "pˈɛska").as_deref(), Some("pèsca"));
    }
}
