//! A look as a short code that can be sent to somebody: the style and the colours, and nothing else. No names, no pictures, no
//! fonts and nothing about the computer it comes from. Only capital letters and digits, so that no chat changes it.
use crate::color::Color;
use crate::config::{Colors, Design, Glass, Look, Part, Theme};
use std::collections::BTreeMap;

pub const BEGIN: &str = "GUMDROP-";
/// Codes from before it had this name.
const BEFORE: &str = "SMOOTH-";
/// Newer kinds of codes get another number. The places of designs and panels in their lists are part of the code: new ones go
/// to the end.
const KIND: u8 = 1;
const LETTERS: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
/// Longer than any real one.
const LONGEST: usize = 600;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wrong {
    /// There is no code in it.
    Nothing,
    /// A part of it is missing or was changed.
    Damaged,
    /// It has something in it that this version does not know.
    Newer,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Shared {
    dark: bool,
    design: Design,
    tint: f32,
    accent: Color,
    colors: Colors,
    parts: BTreeMap<String, Design>,
    part_colors: BTreeMap<String, Colors>,
}

fn sum(b: &[u8]) -> [u8; 2] {
    let h = b.iter().fold(0x811C_9DC5u32, |h, b| (h ^ *b as u32).wrapping_mul(0x0100_0193));
    [(h >> 24 ^ h >> 8) as u8, (h >> 16 ^ h) as u8]
}
fn to_letters(b: &[u8]) -> String {
    let (mut out, mut have, mut bits) = (String::new(), 0u32, 0u32);
    for x in b {
        bits = bits << 8 | *x as u32;
        have += 8;
        while have >= 5 {
            have -= 5;
            out.push(LETTERS[(bits >> have & 31) as usize] as char);
        }
    }
    if have > 0 {
        out.push(LETTERS[(bits << (5 - have) & 31) as usize] as char);
    }
    out
}
fn from_letters(s: &str) -> Vec<u8> {
    let (mut out, mut have, mut bits) = (vec![], 0u32, 0u32);
    for c in s.bytes() {
        let Some(v) = LETTERS.iter().position(|l| *l == c.to_ascii_uppercase()) else { break };
        bits = bits << 5 | v as u32;
        have += 5;
        if have >= 8 {
            have -= 8;
            out.push((bits >> have) as u8);
        }
    }
    out
}

fn rgb(c: Color) -> [u8; 3] {
    [c.r, c.g, c.b].map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8)
}
fn hex(b: &[u8]) -> String {
    format!("#{:02x}{:02x}{:02x}", b[0], b[1], b[2])
}
/// A first byte that says what follows, and then only what is not as usual.
fn write(out: &mut Vec<u8>, c: &Colors) {
    let at = out.len();
    out.push(0);
    for (i, s) in [&c.back, &c.fade, &c.text, &c.accent].into_iter().enumerate() {
        if let Some(x) = Color::parse(s) {
            out[at] |= 1 << i;
            out.extend(rgb(x));
        }
    }
    let far = [c.cards, c.edges, c.round].map(|v| (v * 100.0).round().clamp(0.0, 200.0) as u8);
    if far != [100; 3] {
        out[at] |= 1 << 4;
        out.extend(far);
    }
    for (i, on) in [c.clear, c.liquid, c.glow].into_iter().enumerate() {
        out[at] |= (on as u8) << (5 + i);
    }
}
struct Bytes<'a>(&'a [u8]);
impl<'a> Bytes<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], Wrong> {
        let (a, b) = self.0.split_at_checked(n).ok_or(Wrong::Damaged)?;
        self.0 = b;
        Ok(a)
    }
    fn one(&mut self) -> Result<u8, Wrong> {
        self.take(1).map(|b| b[0])
    }
    fn design(&mut self) -> Result<Design, Wrong> {
        Design::ALL.get(self.one()? as usize).copied().ok_or(Wrong::Newer)
    }
    fn part(&mut self) -> Result<String, Wrong> {
        Part::ALL.get(self.one()? as usize).map(|p| p.key().to_string()).ok_or(Wrong::Newer)
    }
    fn colors(&mut self) -> Result<Colors, Wrong> {
        let what = self.one()?;
        let mut c = Colors::default();
        for (i, s) in [&mut c.back, &mut c.fade, &mut c.text, &mut c.accent].into_iter().enumerate() {
            if what & 1 << i != 0 {
                *s = hex(self.take(3)?);
            }
        }
        if what & 1 << 4 != 0 {
            let far = self.take(3)?;
            (c.cards, c.edges, c.round) = (far[0] as f32 / 100.0, far[1] as f32 / 100.0, far[2] as f32 / 100.0);
        }
        (c.clear, c.liquid, c.glow) = (what & 1 << 5 != 0, what & 1 << 6 != 0, what & 1 << 7 != 0);
        Ok(c)
    }
}

/// `dark` and `accent` are what is seen now: what follows Windows or the wallpaper would be something else elsewhere.
pub fn code(look: &Look, dark: bool, accent: Color) -> String {
    let place = |d: Design| Design::ALL.iter().position(|x| *x == d).unwrap_or(0) as u8;
    let part = |k: &str| Part::ALL.iter().position(|p| p.key() == k).map(|i| i as u8);
    let mut b = vec![KIND, dark as u8, place(look.design), (look.tint * 100.0).round() as u8];
    b.extend(rgb(accent));
    write(&mut b, &look.colors);
    let parts: Vec<_> = look.parts.iter().filter_map(|(k, d)| Some([part(k)?, place(*d)])).collect();
    b.push(parts.len() as u8);
    parts.iter().for_each(|p| b.extend(p));
    let own: Vec<_> = look.part_colors.iter().filter_map(|(k, c)| Some((part(k)?, c))).collect();
    b.push(own.len() as u8);
    for (p, c) in own {
        b.push(p);
        write(&mut b, c);
    }
    b.extend(sum(&b));
    format!("{BEGIN}{}", to_letters(&b))
}

/// Finds a code in what somebody was sent, also with words around it.
pub fn read(text: &str) -> Result<Shared, Wrong> {
    let upper = text.to_ascii_uppercase();
    let at = [BEGIN, BEFORE].iter().find_map(|b| Some(upper.find(b)? + b.len())).ok_or(Wrong::Nothing)?;
    let code: String = upper[at..].chars().take_while(|c| c.is_ascii_alphanumeric()).take(LONGEST).collect();
    let all = from_letters(&code);
    let (b, end) = all.split_at_checked(all.len().saturating_sub(2)).ok_or(Wrong::Damaged)?;
    if b.is_empty() || end != sum(b) {
        return Err(Wrong::Damaged);
    }
    let mut b = Bytes(b);
    if b.one()? != KIND {
        return Err(Wrong::Newer);
    }
    let (dark, design, tint) = (b.one()? != 0, b.design()?, b.one()? as f32 / 100.0);
    let accent = b.take(3)?;
    let accent = Color::parse(&hex(accent)).ok_or(Wrong::Damaged)?;
    let colors = b.colors()?;
    let (mut parts, mut part_colors) = (BTreeMap::new(), BTreeMap::new());
    for _ in 0..b.one()? {
        parts.insert(b.part()?, b.design()?);
    }
    for _ in 0..b.one()? {
        part_colors.insert(b.part()?, b.colors()?);
    }
    Ok(Shared { dark, design, tint, accent, colors, parts, part_colors })
}

impl Shared {
    /// Only what is in the code changes: one's own themes, picture, font and motion stay.
    pub fn wear(self, look: &mut Look) {
        let clear = self.colors.clear || self.part_colors.values().any(|c| c.clear);
        look.theme = if self.dark { Theme::Dark } else { Theme::Light };
        look.accent = self.accent.hex();
        (look.design, look.tint, look.colors, look.night) = (self.design, self.tint, self.colors, None);
        (look.parts, look.part_colors) = (self.parts, self.part_colors);
        if clear && look.glass == Glass::Solid {
            look.glass = Glass::Live;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fancy() -> Look {
        let mut l = Look { design: Design::Bubble, tint: 0.55, accent: "windows".into(), picture: r"C:\Users\Somebody\Pictures\me.jpg".into(), font: "Comic Sans MS".into(), ..Default::default() };
        l.colors = Colors { back: "#101820".into(), fade: "#0a0f14".into(), clear: true, liquid: true, round: 1.4, ..Default::default() };
        l.parts.insert("start".into(), Design::Mosaic);
        l.part_colors.insert("bar".into(), Colors { back: "#ffffff".into(), accent: "#fb7185".into(), glow: true, ..Default::default() });
        l
    }
    #[test]
    fn a_look_arrives_as_it_was() {
        let from = fancy();
        let accent = Color::parse("#7aa2f7").unwrap();
        let c = code(&from, true, accent);
        println!("{c} {}", c.len());
        assert!(c.len() < 80, "{} {c}", c.len());
        assert!(code(&Look::default(), true, accent).len() < 35);
        let mut to = Look { font: "Mine".into(), picture: "mine.png".into(), glass: Glass::Solid, ..Default::default() };
        to.themes.push(Default::default());
        read(&c).unwrap().wear(&mut to);
        assert_eq!((to.design, &to.colors, &to.parts, &to.part_colors), (from.design, &from.colors, &from.parts, &from.part_colors));
        assert_eq!((to.accent.as_str(), to.theme, to.glass), ("#7aa2f7", Theme::Dark, Glass::Live));
        assert!((to.tint - 0.55).abs() < 0.001);
        // What is one's own stays.
        assert_eq!((to.font.as_str(), to.picture.as_str(), to.themes.len()), ("Mine", "mine.png", 1));
        // And from there it is the same code again.
        assert_eq!(code(&to, true, accent), c);
    }
    #[test]
    fn it_is_found_among_other_words() {
        let c = code(&fancy(), false, Color::parse("#112233").unwrap());
        assert!(!read(&c).unwrap().dark);
        for t in [format!("try this: {c} :)"), format!("`{c}`\r\n"), c.to_lowercase(), format!("\u{e4}\u{130}\u{1F600} {c}.")] {
            assert_eq!(read(&t), read(&c), "{t}");
        }
    }
    #[test]
    fn what_is_no_code_changes_nothing() {
        assert_eq!(read("hello"), Err(Wrong::Nothing));
        assert_eq!(read(BEGIN), Err(Wrong::Damaged));
        let c = code(&fancy(), true, Color::parse("#7aa2f7").unwrap());
        for n in BEGIN.len()..c.len() - 1 {
            assert_eq!(read(&c[..n]), Err(Wrong::Damaged), "{n}");
        }
        for i in BEGIN.len()..c.len() - 1 {
            let other = if c.as_bytes()[i] == b'A' { "B" } else { "A" };
            assert!(read(&format!("{}{other}{}", &c[..i], &c[i + 1..])).is_err(), "{i}");
        }
        // From a version that has more styles.
        let mut b = vec![KIND, 1, 99, 60, 1, 2, 3, 0, 0, 0];
        b.extend(sum(&b.clone()));
        assert_eq!(read(&format!("{BEGIN}{}", to_letters(&b))), Err(Wrong::Newer));
        let _ = read(&format!("{BEGIN}{}", "7".repeat(5000)));
    }
}
