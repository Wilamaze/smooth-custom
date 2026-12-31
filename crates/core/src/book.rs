//! Whom one can call or write to: names and numbers from the phone, who is wanted most, and who has called.
use crate::phone::{clean, number};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Line {
    pub number: String,
    /// `mobile`, `home`, or whatever the phone calls it.
    pub label: String,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Person {
    pub name: String,
    pub company: String,
    pub lines: Vec<Line>,
    /// How often and how lately somebody has called or written to them. It fades.
    pub warm: f32,
    pub since: i64,
    /// The number that was taken last time.
    pub pick: String,
    pub star: bool,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Way {
    #[default]
    Out,
    In,
    Missed,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Call {
    pub name: String,
    pub number: String,
    pub way: Way,
    /// Seconds since 1970, in UTC.
    pub at: i64,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Book {
    pub people: Vec<Person>,
    /// The latest first.
    pub calls: Vec<Call>,
    /// When all contacts were read last.
    pub read: i64,
}
/// What was typed fits this person. The higher the better.
#[derive(Clone, Debug, PartialEq)]
pub struct Match {
    pub at: usize,
    pub score: f32,
}

/// Only the digits, to compare numbers however they are written.
pub fn digits(s: &str) -> String {
    s.chars().filter(char::is_ascii_digit).collect()
}
/// The same number, with or without the code of the country.
pub fn same_number(a: &str, b: &str) -> bool {
    let (a, b) = (digits(a), digits(b));
    let (long, short) = if a.len() >= b.len() { (&a, &b) } else { (&b, &a) };
    !short.is_empty() && (long == short || short.len() >= 7 && long.ends_with(short.trim_start_matches('0')) && long.len() - short.len() <= 4)
}
/// `(301) 555-0134`, for those that are written that way; others stay as they are.
pub fn pretty(s: &str) -> String {
    let d = digits(s);
    let cut = |d: &str| format!("({}) {}-{}", &d[..3], &d[3..6], &d[6..]);
    match d.len() {
        10 if !s.trim_start().starts_with('+') => cut(&d),
        11 if d.starts_with('1') => format!("+1 {}", cut(&d[1..])),
        _ => s.trim().to_string(),
    }
}

/// Letters without accents, small.
fn plain(s: &str) -> String {
    let base = |c: char| match c {
        'á' | 'à' | 'â' | 'ä' | 'ã' | 'å' | 'ā' | 'ą' => 'a',
        'é' | 'è' | 'ê' | 'ë' | 'ē' | 'ę' | 'ě' => 'e',
        'í' | 'ì' | 'î' | 'ï' | 'ī' | 'ı' => 'i',
        'ó' | 'ò' | 'ô' | 'ö' | 'õ' | 'ø' | 'ō' => 'o',
        'ú' | 'ù' | 'û' | 'ü' | 'ū' | 'ů' => 'u',
        'ñ' | 'ń' | 'ň' => 'n',
        'ç' | 'ć' | 'č' => 'c',
        'ś' | 'š' | 'ş' => 's',
        'ž' | 'ź' | 'ż' => 'z',
        'ł' => 'l',
        'ý' | 'ÿ' => 'y',
        'ř' => 'r',
        'ť' => 't',
        'ď' | 'đ' => 'd',
        c => c,
    };
    s.to_lowercase().chars().map(base).collect()
}
/// How many letters have to be changed, added, left out or swapped until `a` begins `b`.
fn slips(a: &[char], b: &[char]) -> usize {
    let w = b.len() + 1;
    let mut d = vec![vec![0usize; w]; a.len() + 1];
    d[0] = (0..w).collect();
    for i in 1..=a.len() {
        d[i][0] = i;
        for j in 1..w {
            let same = (a[i - 1] != b[j - 1]) as usize;
            d[i][j] = (d[i - 1][j] + 1).min(d[i][j - 1] + 1).min(d[i - 1][j - 1] + same);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                d[i][j] = d[i][j].min(d[i - 2][j - 2] + 1);
            }
        }
    }
    d[a.len()].iter().copied().min().unwrap_or(a.len())
}
/// How well one typed word fits one word of a name.
fn fits(q: &str, w: &str) -> f32 {
    if w == q {
        return 100.0;
    }
    if w.starts_with(q) {
        return 90.0 - (w.len() - q.len()) as f32 * 0.4;
    }
    let (a, b): (Vec<char>, Vec<char>) = (q.chars().collect(), w.chars().collect());
    // The first letter is rarely wrong, and one letter more or less says nothing about a short word.
    let may = match a.len() { 0..=2 => 0, 3..=5 => 1, _ => 2 };
    let n = if may > 0 { slips(&a, &b) } else { usize::MAX };
    let first = a.first() == b.first() || a.len() > 3 && a.get(1) == b.first() && a.first() == b.get(1);
    if n <= may && first {
        return 62.0 - 12.0 * (n - 1) as f32;
    }
    if q.len() >= 3 && w.contains(q) { 40.0 } else { 0.0 }
}

/// How fast somebody is forgotten: half of it is left after so many seconds.
const HALF: f32 = 21.0 * 86400.0;
const KEPT: usize = 60;
impl Person {
    pub fn warmth(&self, now: i64) -> f32 {
        self.warm * 0.5f32.powf((now - self.since).max(0) as f32 / HALF)
    }
    /// The number to take when nobody says which: the one of last time, or a mobile one.
    pub fn best(&self) -> Option<&Line> {
        let mobile = |l: &&Line| ["mobile", "iphone", "cell"].iter().any(|m| l.label.to_lowercase().contains(m));
        self.lines.iter().find(|l| !self.pick.is_empty() && same_number(&l.number, &self.pick)).or_else(|| self.lines.iter().find(mobile)).or(self.lines.first())
    }
    /// The first letters, for a picture where there is none.
    pub fn initials(&self) -> String {
        initials(&self.name)
    }
}
pub fn initials(name: &str) -> String {
    let w: Vec<char> = name.split_whitespace().filter_map(|w| w.chars().find(|c| c.is_alphanumeric())).collect();
    match &w[..] {
        [] => "#".into(),
        [a] => a.to_uppercase().collect(),
        [a, .., b] => a.to_uppercase().chain(b.to_uppercase()).collect(),
    }
}
impl Book {
    /// Somebody the phone knows. Returns whether that is news.
    pub fn learn(&mut self, name: &str, number: &str, label: &str, company: &str) -> bool {
        let name = clean(name);
        let Some(number) = crate::phone::number(number) else { return false };
        if name.is_empty() {
            return false;
        }
        let at = match self.people.iter().position(|p| p.name == name) {
            Some(i) => i,
            None => {
                self.people.push(Person { name, ..Default::default() });
                self.people.len() - 1
            }
        };
        let p = &mut self.people[at];
        if p.company.is_empty() {
            p.company = clean(company);
        }
        match p.lines.iter_mut().find(|l| same_number(&l.number, &number)) {
            Some(l) => {
                if !label.is_empty() {
                    l.label = clean(label);
                }
                false
            }
            None => {
                p.lines.push(Line { number, label: clean(label) });
                true
            }
        }
    }
    pub fn person(&self, name: &str) -> Option<&Person> {
        self.people.iter().find(|p| p.name == name)
    }
    pub fn whose(&self, number: &str) -> Option<&Person> {
        self.people.iter().find(|p| p.lines.iter().any(|l| same_number(&l.number, number)))
    }
    /// Somebody was called or written to with this number.
    pub fn used(&mut self, name: &str, number: &str, now: i64) {
        if let Some(p) = self.people.iter_mut().find(|p| p.name == name) {
            (p.warm, p.since) = (p.warmth(now) + 1.0, now);
            if !number.is_empty() {
                p.pick = number.into();
            }
        }
    }
    pub fn star(&mut self, name: &str) {
        if let Some(p) = self.people.iter_mut().find(|p| p.name == name) {
            p.star = !p.star;
        }
    }
    pub fn log(&mut self, c: Call) {
        // A phone that rings several times is still one call.
        if self.calls.first().is_some_and(|l| l.name == c.name && l.number == c.number && l.way == c.way && (c.at - l.at).abs() < 60) {
            return;
        }
        self.calls.insert(0, c);
        self.calls.truncate(KEPT);
    }
    /// The one that rang last was answered, or not.
    pub fn was(&mut self, way: Way) {
        if let Some(c) = self.calls.first_mut().filter(|c| c.way != Way::Out) {
            c.way = way;
        }
    }
    /// Everybody that fits what was typed, the best first.
    pub fn find(&self, typed: &str, now: i64) -> Vec<Match> {
        let q = plain(&clean(typed));
        let words: Vec<&str> = q.split_whitespace().collect();
        let d = digits(typed);
        if words.is_empty() {
            return vec![];
        }
        let mut out: Vec<Match> = vec![];
        for (at, p) in self.people.iter().enumerate() {
            let (name, firm) = (plain(&p.name), plain(&p.company));
            let own: Vec<&str> = name.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
            let theirs: Vec<&str> = firm.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
            let mut score = 0.0;
            // Every word has to be found somewhere, each in another place.
            let mut taken = vec![false; own.len()];
            for q in &words {
                let best = own.iter().enumerate().filter(|(i, _)| !taken[*i]).map(|(i, w)| (fits(q, w) + if i == 0 { 4.0 } else { 0.0 }, Some(i))).filter(|x| x.0 > 10.0).max_by(|a, b| a.0.total_cmp(&b.0));
                let firm = theirs.iter().map(|w| fits(q, w) * 0.6).fold(0.0, f32::max);
                let (s, i) = best.filter(|b| b.0 >= firm).unwrap_or((firm, None));
                if s <= 10.0 {
                    score = 0.0;
                    break;
                }
                if let Some(i) = i {
                    taken[i] = true;
                }
                score += s / words.len() as f32;
            }
            // `am` for Ann Miller, and names written as one word.
            if score == 0.0 && words.len() == 1 {
                let first: String = own.iter().filter_map(|w| w.chars().next()).collect();
                let joined: String = own.concat();
                if q.len() >= 2 && first == q {
                    score = 55.0;
                } else if q.len() >= 4 && joined.starts_with(&q) {
                    score = 70.0;
                }
            }
            if score == 0.0 && d.len() >= 3 && number_like(typed) && p.lines.iter().any(|l| digits(&l.number).contains(&d)) {
                score = 60.0;
            }
            if score > 0.0 {
                score += (p.warmth(now) * 6.0).min(24.0) + if p.star { 8.0 } else { 0.0 };
                out.push(Match { at, score });
            }
        }
        out.sort_by(|a, b| b.score.total_cmp(&a.score).then_with(|| self.people[a.at].name.cmp(&self.people[b.at].name)));
        out
    }
    pub fn stars(&self, now: i64) -> Vec<&Person> {
        let mut v: Vec<&Person> = self.people.iter().filter(|p| p.star).collect();
        v.sort_by(|a, b| b.warmth(now).total_cmp(&a.warmth(now)).then_with(|| a.name.cmp(&b.name)));
        v
    }
    /// Take over what was read from the phone just now. Whoever is not there any more goes, but nobody who is pinned.
    pub fn renew(&mut self, new: Book, now: i64) {
        let old = std::mem::take(&mut self.people);
        self.people = new.people;
        for p in old {
            match self.people.iter_mut().find(|x| x.name == p.name) {
                Some(x) => (x.warm, x.since, x.pick, x.star) = (p.warm, p.since, p.pick, p.star),
                None if p.star => self.people.push(p),
                None => {}
            }
        }
        self.read = now;
    }
}
fn number_like(s: &str) -> bool {
    s.chars().all(|c| !c.is_alphabetic())
}
/// A whole number was typed, and can be called as it is.
pub fn whole(typed: &str) -> Option<String> {
    number(typed).filter(|n| digits(n).len() >= 7)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn book() -> Book {
        let mut b = Book::default();
        for (n, k, l, c) in [
            ("Ann Miller", "+1 301 555 0134", "mobile", ""),
            ("Ann Miller", "(301) 555-0177", "work", ""),
            ("Annika Berg", "3015550135", "mobile", "Northwind"),
            ("Michael O\u{2019}Neil", "3015550136", "home", ""),
            ("José Ramírez", "3015550137", "mobile", "City Library"),
            ("Mom", "3015550138", "", ""),
        ] {
            b.learn(n, k, l, c);
        }
        b
    }
    fn names(b: &Book, q: &str) -> Vec<String> {
        b.find(q, 0).into_iter().map(|m| b.people[m.at].name.clone()).collect()
    }
    #[test]
    fn finds_people_as_one_types_them() {
        let b = book();
        assert_eq!((b.people.len(), b.people[0].lines.len()), (5, 2));
        for (q, who) in [("ann", "Ann Miller"), ("miller", "Ann Miller"), ("mill ann", "Ann Miller"), ("anika", "Annika Berg"), ("micheal", "Michael O\u{2019}Neil"), ("jose", "José Ramírez"), ("ramirez", "José Ramírez"), ("northw", "Annika Berg"), ("am", "Ann Miller"), ("mo", "Mom"), ("neil", "Michael O\u{2019}Neil"), ("555 0137", "José Ramírez"), ("annmil", "Ann Miller")] {
            assert_eq!(names(&b, q).first().map(String::as_str), Some(who), "{q}: {:?}", names(&b, q));
        }
        for q in ["", "  ", "zz", "ann xavier", "bo", "12"] {
            assert!(names(&b, q).is_empty(), "{q}: {:?}", names(&b, q));
        }
        assert_eq!(names(&b, "library"), ["José Ramírez"]);
    }
    #[test]
    fn whoever_is_wanted_most_comes_first() {
        let mut b = book();
        assert_eq!(names(&b, "an")[0], "Ann Miller");
        for i in 0..3 {
            b.used("Annika Berg", "3015550135", i);
        }
        assert_eq!(names(&b, "an")[0], "Annika Berg");
        let p = b.person("Annika Berg").unwrap();
        assert!(p.warmth(10) > 2.5 && p.warmth(90 * 86400) < 0.3);
        // The number of last time, and before that a mobile one.
        assert_eq!(b.person("Ann Miller").unwrap().best().unwrap().label, "mobile");
        b.used("Ann Miller", "3015550177", 5);
        assert_eq!(b.person("Ann Miller").unwrap().best().unwrap().label, "work");
        b.star("Mom");
        assert_eq!(b.stars(0).iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["Mom"]);
    }
    #[test]
    fn numbers_however_they_are_written() {
        assert!(same_number("+1 (301) 555-0134", "3015550134") && same_number("030 5550134", "+49305550134") && !same_number("5550134", "5550135") && !same_number("", ""));
        assert!(!same_number("911", "3015550911"));
        assert_eq!((pretty("3015550134").as_str(), pretty("+13015550134").as_str(), pretty("+49 30 5550134").as_str()), ("(301) 555-0134", "+1 (301) 555-0134", "+49 30 5550134"));
        assert_eq!((whole("301-555-0134"), whole("0134"), whole("ann")), (Some("3015550134".into()), None, None));
        assert_eq!((initials("Ann B. Miller"), initials("mom"), initials("+1")), ("AM".into(), "M".into(), "1".into()));
    }
    #[test]
    fn a_new_list_keeps_what_was_learned() {
        let mut b = book();
        b.star("Mom");
        b.used("Ann Miller", "3015550177", 7);
        let mut new = Book::default();
        new.learn("Ann Miller", "3015550177", "work", "");
        new.learn("Zoe", "3015550199", "", "");
        b.renew(new, 99);
        assert_eq!(b.people.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["Ann Miller", "Zoe", "Mom"]);
        assert!(b.people[0].warm > 0.9 && b.people[2].star && b.read == 99);
        let call = |at, way| Call { name: "Mom".into(), number: "1".into(), way, at };
        b.log(call(0, Way::Missed));
        b.log(call(20, Way::Missed));
        b.log(call(200, Way::Missed));
        assert_eq!(b.calls.len(), 2);
        b.was(Way::In);
        assert_eq!((b.calls[0].way, b.calls[1].way), (Way::In, Way::Missed));
        let s = serde_json::to_string(&b).unwrap();
        assert_eq!(serde_json::from_str::<Book>(&s).unwrap(), b);
    }
}
