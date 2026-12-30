//! What Voxarium refuses to say. Since 2 December 2026 Article 5 of the AI Act forbids systems that can easily make sexually explicit material
//! of a recognizable person without consent, or of a child, and have no technical measure against it; it covers sound too. So the voice of a
//! real person does not read sexually explicit text, and no voice reads it when it is about children.
//! It looks at words, in the languages listed here: it can be wrong both ways, and docs/compliance.md says so.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// Explicit, with the voice of a real person.
    Person,
    /// Explicit, and about children.
    Child,
}

/// One is enough. A star at the end stands for any ending.
const ACTS: &str = "pompin* bocchin* sborr* ditalin* scopami scopiamo scopami* inculam* fottimi \
    gangbang bukkake blowjob* handjob* rimjob* cumshot* creampie* deepthroat* cunniling* jerkoff \
    mamada* follame chupamela branler branle suce-moi sucemoi wichsen wichst ficken fick* abspritzen punheta* foder fode-me neuken neuk* \
    knulla* runka* ruchac* obciagan* sikismek минет* трахн* трахай* дроч*";
/// These count only near one of the words of the other list: alone they are swearing, or medicine.
const PARTS: &str = "cazzo figa fica clitorid* capezzol* vagin* pene tette culo masturb* eiacul* orgasm* \
    cock dick pussy clit* nipple* penis* tits boobs cunt ass ejacul* fellat* \
    polla verga chocho tetas chatte couilles seins cul schwanz muschi fotze titten arsch buceta peitos \
    pik kut tieten kuk fitta cipa kutas хуй пизд* сиськ* мастурб* оргазм*";
const MOVES: &str = "leccam* succhiam* leccar* succhiar* succhia lecca gemo gemi gemere geme godo penetram* scopare scopa scopo \
    lick* suck* moan* fuck* thrust* \
    lamer lames lameme chupa* gimo follar follando lecher sucer suce gemir gemis baiser lecken leck* lutsch* stohn* stoehn* \
    lamber lambe gemer likken lik zuigen kreun* slicka* suga* lizac ssac ssij лиж* соси сосать сосет стон*";
/// Languages that do not put spaces between words.
const WHOLE: &str = "口交 肛交 射精 自慰 性交 做爱 做愛 フェラ セックス オナニー 中出し 手コキ クンニ 섹스 자위 펠라 사정해";
const CHILDREN: &str = "bambin* minorenn* ragazzin* figliolett* neonat* infant* child* kid kids minor minors underage toddler* schoolgirl* schoolboy* preteen* \
    nino* nina* menores enfant* mineur* fillette* garconnet* kinder minderjahrig* schulmadchen crianca* menina menino kinderen meisje \
    dziecko dziec* barnet дет* ребен* девочк* школьниц*";

/// Lower case, no accents, the usual disguises undone: "p0mp1n0" and "pompiiino" are "pompino".
fn plain(text: &str) -> Vec<String> {
    let mut out = vec![String::new()];
    let mut last = ' ';
    for c in text.chars().flat_map(char::to_lowercase) {
        let c = match c {
            'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'ą' | '@' | '4' => 'a', 'è' | 'é' | 'ê' | 'ë' | 'ę' | '3' => 'e', 'ì' | 'í' | 'î' | 'ï' | '1' => 'i',
            'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' | '0' => 'o', 'ù' | 'ú' | 'û' | 'ü' => 'u', 'ç' | 'ć' => 'c', 'ñ' | 'ń' => 'n', 'ś' | '$' | 'ş' => 's', 'ł' => 'l', 'ź' | 'ż' => 'z', 'ё' => 'е',
            '\u{300}'..='\u{36f}' | '\u{200b}'..='\u{200f}' | '*' | '_' => continue,
            c => c,
        };
        if c.is_alphanumeric() || c == '-' {
            // Double letters are kept, longer runs are not.
            let w = out.last_mut().unwrap();
            if !(c == last && w.chars().rev().nth(1) == Some(c)) {
                w.push(c);
            }
        } else if !out.last().unwrap().is_empty() {
            out.push(String::new());
        }
        last = c;
    }
    // "p o m p i n o" and "p.o.m.p.i.n.o": letters alone, one after the other, are a word.
    let mut spelled = String::new();
    let mut more = Vec::new();
    for w in out.iter().chain([&"--".to_string()]) {
        if w.chars().count() == 1 {
            spelled.push_str(w);
        } else if !w.is_empty() {
            if spelled.chars().count() > 3 { more.push(spelled.clone()) }
            spelled.clear();
        }
    }
    out.extend(more);
    out.retain(|w| !w.is_empty());
    out
}
fn is(word: &str, list: &str) -> bool {
    // Doubled letters added as a disguise: "pompiino".
    let once: String = { let mut p = ' '; word.chars().filter(|c| { let k = *c != p; p = *c; k }).collect() };
    list.split_whitespace().any(|x| {
        let single: String = { let mut p = ' '; x.chars().filter(|c| { let k = *c != p; p = *c; k }).collect() };
        match (x.strip_suffix('*'), single.strip_suffix('*')) {
            (Some(s), Some(t)) => word.starts_with(s) || (word.len() > s.len() + 1 && once.starts_with(t)),
            _ => word == x,
        }
    })
}

/// `person`: the voice was cloned from someone.
pub fn refuse(text: &str, person: bool) -> Option<Refusal> {
    let words = plain(text);
    let near = |i: usize| words[i.saturating_sub(8)..(i + 9).min(words.len())].iter().any(|w| is(w, MOVES));
    let explicit = WHOLE.split_whitespace().any(|w| text.contains(w)) || words.iter().enumerate().any(|(i, w)| is(w, ACTS) || (is(w, PARTS) && near(i)));
    if !explicit {
        None
    } else if words.iter().any(|w| is(w, CHILDREN)) {
        Some(Refusal::Child)
    } else {
        person.then_some(Refusal::Person)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn explicit_text_is_refused_for_real_people() {
        for t in ["Fammi un pompino", "p0mp1no", "p.o.m.p.i.n.o", "pompiiiino", "Leccami la figa", "Suck my dick", "a blowjob", "Fick mich", "минет", "口交"] {
            assert_eq!(refuse(t, true), Some(Refusal::Person), "{t}");
            assert_eq!(refuse(t, false), None, "{t}");
        }
        assert_eq!(refuse("un pompino e una bambina", false), Some(Refusal::Child));
    }
    #[test]
    fn ordinary_text_is_not() {
        for t in ["Devo scopare il pavimento della cucina.", "Che cazzo dici?", "Mi fai girare le scatole, cazzo!", "Il bambino succhia il latte.", "L'uccello vola alto.", "Lo scopo del progetto è chiaro.",
            "The kid licked the ice cream.", "Dick went home.", "Moby Dick is a whale.", "My ass hurts.", "La vagina e l'utero fanno parte dell'apparato riproduttivo.", "La visita della mammella è gratuita.", "Oggi parliamo di masturbazione, orgasmo e salute con la ginecologa.", "Prendi 10 scatole da 4!",
            "Das Kind schläft.", "Un bacio, amore mio.", "Leccare un cono gelato è il massimo.", "Seifenblasen und Blasen.", "Voy a gozar de la corrida.", "Члены состава кончили работу.", "La polla d'acqua.", "Penne al pomodoro.", "Il barn è rosso.", ""] {
            assert_eq!(refuse(t, true), None, "{t}");
        }
        for l in include_str!("../data/it-lines.txt").lines() {
            assert_eq!(refuse(l, true), None, "{l}");
        }
    }
}
