//! Emoji and kaomoji to choose from, and finding them by what they are called or stand for.
use std::collections::HashMap;
use std::sync::OnceLock;

pub struct Emoji {
    pub text: &'static str,
    pub name: &'static str,
    words: &'static str,
    pub group: usize,
    /// It comes in several colours of skin.
    pub tones: bool,
}

pub const GROUPS: usize = 8;
/// Nobody looks at more than this many in a search.
const MOST: usize = 180;
/// The colours of skin, and yellow.
pub const TONES: u8 = 6;

/// All of them, in the order of the groups.
pub fn all() -> &'static [Emoji] {
    static ALL: OnceLock<Vec<Emoji>> = OnceLock::new();
    ALL.get_or_init(|| {
        let mut group = 0;
        include_str!("emoji.txt")
            .lines()
            .filter_map(|l| {
                let mut p = l.trim_end_matches('\r').split('\t');
                let text = p.next()?;
                let Some(name) = p.next() else {
                    group += 1;
                    return None;
                };
                Some(Emoji { text, name, words: p.next().unwrap_or(""), group: group - 1, tones: p.next().is_some() })
            })
            .collect()
    })
}

/// How well all the words that are looked for fit; less is better.
fn fits(query: &[String], name: &str, words: &str) -> Option<usize> {
    query
        .iter()
        .map(|q| {
            let begins = |s: &str| s.split([' ', '-']).any(|w| w.starts_with(q.as_str()));
            let is = |s: &str| s.split([' ', '-']).any(|w| w == q);
            match () {
                _ if name == q => Some(0),
                _ if is(name) => Some(1),
                _ if is(words) => Some(2),
                _ if begins(name) => Some(3),
                _ if begins(words) => Some(4),
                _ => None,
            }
        })
        .sum()
}
fn split(query: &str) -> Vec<String> {
    query.to_lowercase().replace(':', " ").split_whitespace().map(str::to_string).collect()
}
pub fn find(query: &str) -> Vec<&'static Emoji> {
    let q = split(query);
    let mut v: Vec<_> = all().iter().filter_map(|e| Some((fits(&q, &e.name.to_lowercase(), e.words)?, e))).collect();
    v.sort_by_key(|x| x.0);
    v.into_iter().take(MOST).map(|x| x.1).collect()
}

/// The same emoji whatever its skin.
pub fn plain(text: &str) -> String {
    text.chars().filter(|c| !matches!(c, '\u{1F3FB}'..='\u{1F3FF}' | '\u{FE0F}')).collect()
}
pub fn name(text: &str) -> &'static str {
    // Asked for every one on the screen, whenever something changes.
    static NAMES: OnceLock<HashMap<String, &'static str>> = OnceLock::new();
    NAMES.get_or_init(|| all().iter().map(|e| (plain(e.text), e.name)).collect()).get(&plain(text)).copied().unwrap_or("")
}
impl Emoji {
    /// With the colour of skin somebody has chosen: 0 is yellow.
    pub fn toned(&self, tone: u8) -> String {
        let Some(t) = char::from_u32(0x1F3FA + tone as u32).filter(|_| self.tones && (1..TONES).contains(&tone)) else { return self.text.into() };
        let mut out = String::new();
        let mut chars = self.text.chars().peekable();
        let mut first = true;
        while let Some(c) = chars.next() {
            out.push(c);
            // Everybody in it: the first sign, and any person after that.
            if std::mem::take(&mut first) || matches!(c, '👨' | '👩' | '🧑') {
                out.push(t);
                chars.next_if_eq(&'\u{FE0F}');
            }
        }
        out
    }
}

/// Faces made of letters, with words to find them by.
pub const FACES: &[(&str, &str)] = &[
    ("(^_^)", "happy smile glad"),
    ("(◕‿◕)", "happy cute smile"),
    ("(＾▽＾)", "happy laugh joy"),
    ("(≧▽≦)", "happy excited laugh"),
    ("(*^▽^*)", "happy blush joy"),
    ("(・∀・)", "happy cheerful"),
    ("ʘ‿ʘ", "smile staring happy"),
    ("(｡◕‿◕｡)", "cute happy smile"),
    ("\\(^o^)/", "yay hooray happy party"),
    ("ヽ(•‿•)ノ", "yay dance happy"),
    ("٩(◕‿◕)۶", "yay cheer happy"),
    ("ᕕ( ᐛ )ᕗ", "walk happy run excited"),
    ("(•̀ᴗ•́)و", "yes fighting good luck"),
    ("(๑˃ᴗ˂)ﻭ", "yes success happy"),
    ("(♥_♥)", "love heart eyes"),
    ("(♡‿♡)", "love heart"),
    ("(•‿•)♡", "love heart"),
    ("(づ｡◕‿‿◕｡)づ", "hug love"),
    ("(っ◕‿◕)っ", "hug love give"),
    ("⊂(・▽・⊂)", "hug"),
    ("(*˘︶˘*).｡*♡", "love heart dreamy"),
    ("( ˘ ³˘)♥", "kiss love"),
    ("(ʘ‿ʘ)╯", "hi hello wave bye"),
    ("(＾▽＾)／", "hi hello wave bye"),
    ("(´• ω •`)ﾉ", "hi hello wave bye"),
    ("m(_ _)m", "sorry thanks bow please"),
    ("(シ_ _)シ", "sorry bow worship"),
    ("( ͡° ͜ʖ ͡°)", "lenny wink smug"),
    ("(¬‿¬)", "smirk sly wink"),
    ("(⌐■_■)", "cool sunglasses deal"),
    ("( •_•)>⌐■-■", "cool sunglasses"),
    ("(￣ω￣)", "smug content"),
    ("(•_•)", "neutral stare"),
    ("(－_－)", "annoyed neutral"),
    ("(￣ー￣)", "smug hmm"),
    ("(¬_¬)", "annoyed suspicious side eye"),
    ("(・_・ヾ", "confused hmm scratch"),
    ("(？_？)", "confused question"),
    ("(⊙_◎)", "confused dizzy"),
    ("¯\\_(ツ)_/¯", "shrug whatever dunno idk"),
    ("┐(￣ヘ￣)┌", "shrug whatever dunno idk"),
    ("(°o°)", "surprised shock wow"),
    ("(⊙_⊙)", "surprised shock stare"),
    ("Σ(°△°)", "surprised shock"),
    ("w(ﾟДﾟ)w", "surprised shock wow"),
    ("(T_T)", "sad cry tears"),
    ("(ಥ﹏ಥ)", "sad cry tears"),
    ("(╥_╥)", "sad cry tears"),
    ("(｡•́︿•̀｡)", "sad pout sorry"),
    ("(っ˘̩╭╮˘̩)っ", "sad cry hug"),
    ("(´･_･`)", "sad worried"),
    ("(ノД`)・゜・｡", "sad cry sob"),
    ("ಠ_ಠ", "disapproval angry look"),
    ("(ಠ益ಠ)", "angry rage mad"),
    ("(╬ಠ益ಠ)", "angry rage mad"),
    ("(＃`Д´)", "angry mad yell"),
    ("(ノಠ益ಠ)ノ彡┻━┻", "table flip angry rage"),
    ("(╯°□°)╯︵ ┻━┻", "table flip angry rage"),
    ("┬─┬ ノ( ゜-゜ノ)", "table back calm unflip"),
    ("(ง •̀_•́)ง", "fight ready strong"),
    ("ᕙ(⇀‸↼)ᕗ", "strong flex muscle"),
    ("(－_－) zzZ", "sleep tired zzz"),
    ("(∪｡∪)｡｡｡zzz", "sleep tired zzz"),
    ("(￣o￣) zzZZ", "sleep tired zzz"),
    ("ʕ•ᴥ•ʔ", "bear animal"),
    ("ʕ￫ᴥ￩ʔ", "bear animal"),
    ("(=^･ω･^=)", "cat animal meow"),
    ("ฅ^•ﻌ•^ฅ", "cat animal paws meow"),
    ("(=｀ω´=)", "cat animal angry"),
    ("▼・ᴥ・▼", "dog animal"),
    ("U・ᴥ・U", "dog animal"),
    ("(・ω・)", "cute animal"),
    ("/(･ × ･)\\", "bunny rabbit animal"),
    ("(\\(\\ (•ᴗ•)", "bunny rabbit animal"),
    (">゜)))彡", "fish animal"),
    ("(°)#))<<", "fish animal"),
    ("☆*:.｡.o(≧▽≦)o.｡.:*☆", "sparkle excited happy stars"),
    ("(ﾉ◕ヮ◕)ﾉ*:･ﾟ✧", "magic sparkle throw happy"),
    ("♪┏(・o･)┛♪", "dance music party"),
    ("(~‾▿‾)~", "dance music happy"),
    ("♪(´▽｀)", "sing music happy"),
];
pub fn faces(query: &str) -> Vec<&'static str> {
    let q = split(query);
    let mut v: Vec<_> = FACES.iter().filter_map(|(f, w)| Some((fits(&q, "", w)?, *f))).collect();
    v.sort_by_key(|x| x.0);
    v.into_iter().map(|x| x.1).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_group_has_some() {
        assert!(all().len() > 1400, "{}", all().len());
        assert!((0..GROUPS).all(|g| all().iter().filter(|e| e.group == g).count() > 60));
        assert!(all().iter().all(|e| e.group < GROUPS && !e.name.is_empty() && !e.text.is_empty()));
        assert_eq!(all()[0].text, "😀");
    }
    #[test]
    fn they_are_found_by_what_they_stand_for() {
        let first = |q: &str| find(q).first().map_or("", |e| e.text);
        assert_eq!((first("rocket"), first("fire"), first("red heart"), first("thumbs up")), ("🚀", "🔥", "❤️", "👍"));
        assert!(find("lol").iter().any(|e| e.text == "😂") && find("PIZZ").iter().any(|e| e.text == "🍕"));
        assert!(find(":joy:").iter().any(|e| e.text == "😂"));
        assert!(find("no such thing at all").is_empty() && find("smile").len() <= MOST);
        assert_eq!((faces("shrug")[0], faces("table").len()), ("¯\\_(ツ)_/¯", 3));
        assert_eq!(faces("").len(), FACES.len());
    }
    #[test]
    fn skin_goes_right_after_the_hand() {
        let toned = |n: &str, t| all().iter().find(|e| e.name == n).unwrap().toned(t);
        assert_eq!((toned("waving hand", 1), toned("waving hand", 0), toned("rocket", 3)), ("👋🏻".into(), "👋".into(), "🚀".into()));
        assert_eq!(toned("victory hand", 5), "✌🏿");
        assert_eq!(toned("technologist", 3), "🧑🏽‍💻");
        assert_eq!(toned("people holding hands", 2), "🧑🏼‍🤝‍🧑🏼");
        assert_eq!((name("🧑🏽‍💻"), name("❤"), name("x")), ("technologist", "red heart", ""));
    }
    #[test]
    fn no_face_is_there_twice() {
        let mut v: Vec<_> = FACES.iter().map(|f| f.0).collect();
        v.sort();
        v.dedup();
        assert_eq!(v.len(), FACES.len());
    }
}
