//! The looks of the panels. A style decides the shapes: how tiles, sliders and lists are drawn and laid out. The colours
//! are a matter of their own and go with any style. Every kind of panel can have its own of both.
use crate::color::{rgb, Color, Palette};
use crate::config::{Colors, Design, Look, Part, SavedTheme, Theme, THEMES_KEPT};

impl Design {
    pub fn name(self) -> &'static str {
        match self {
            Design::Classic => "Classic",
            Design::Bubble => "Bubble",
            Design::Equalizer => "Equalizer",
            Design::Gauges => "Gauges",
            Design::Poster => "Poster",
            Design::List => "List",
            Design::Mosaic => "Mosaic",
            Design::Compact => "Compact",
        }
    }
    pub fn about(self) -> &'static str {
        match self {
            Design::Classic => "Rounded cards and wide sliders",
            Design::Bubble => "Circles and capsules, nothing with a corner",
            Design::Equalizer => "Tall sliders that fill in steps",
            Design::Gauges => "Round gauges to turn",
            Design::Poster => "Huge numbers on blocks of colour",
            Design::List => "Plain lines with switches, no cards",
            Design::Mosaic => "Square tiles, edge to edge",
            Design::Compact => "Small, with icons instead of words",
        }
    }
    /// Another one, further on or back.
    pub fn step(self, by: isize) -> Design {
        let n = Self::ALL.len() as isize;
        let i = Self::ALL.iter().position(|d| *d == self).unwrap_or(0) as isize;
        Self::ALL[(i + by).rem_euclid(n) as usize]
    }
    /// Corners of cards and tiles.
    pub fn round(self) -> f32 {
        match self {
            Design::Bubble => 31.0,
            Design::Equalizer => 10.0,
            Design::Poster => 20.0,
            Design::List => 8.0,
            Design::Mosaic => 0.0,
            Design::Compact => 14.0,
            _ => 16.0,
        }
    }
    /// Corners of the panels themselves, as a part of what is usual.
    pub fn panel(self) -> f32 {
        match self {
            Design::Bubble => 1.4,
            Design::Equalizer | Design::List => 0.72,
            Design::Mosaic => 0.0,
            _ => 1.0,
        }
    }
}

/// Black or white, for everything that has no colours of its own. `body`: how much of what is behind a panel is covered
/// when it lets something through, 0.3–0.95.
fn plain(dark: bool, accent: Color, body: f32, c: &Colors) -> Palette {
    let p = Palette::new(dark, accent, body);
    // Liquid glass covers much less of what is behind it.
    let part = (body.clamp(0.3, 0.95) - 0.3) / 0.65;
    let a = if !c.clear { 1.0 } else if c.liquid { 0.08 + part * 0.6 } else { 0.5 + part * 0.45 };
    let (w, k) = (Color::WHITE, Color::BLACK);
    let p = Palette { liquid: c.clear && c.liquid, ..p };
    if p.liquid {
        // Nearly nothing between the eye and what is behind: no frame, and what lies on it is only a breath lighter.
        let (ink, card, tint) = if dark { (w, w.alpha(0.09), rgb(0x101215)) } else { (k, w.alpha(0.34), rgb(0xf6f8fb)) };
        let a = if dark { a } else { a + 0.1 };
        return Palette {
            card,
            track: ink.alpha(if dark { 0.15 } else { 0.1 }),
            well: ink.alpha(if dark { 0.07 } else { 0.05 }),
            raised: w.alpha(if dark { 0.22 } else { 0.8 }),
            line: ink.alpha(0.09),
            rim: ink.alpha(0.07),
            // Fainter words would get lost on whatever comes by behind them.
            dim: ink.alpha(0.8),
            faint: ink.alpha(0.58),
            solid: tint,
            tint: (tint.alpha(a), tint.alpha(a)),
            ..p
        };
    }
    if dark {
        Palette { card: w.alpha(0.075), track: w.alpha(0.13), well: w.alpha(0.06), raised: w.alpha(0.18), line: w.alpha(0.09), rim: w.alpha(0.1), solid: rgb(0x0a0b0d), tint: (rgb(0x0c0d0f).alpha(a), rgb(0x08090b).alpha(a)), ..p }
    } else {
        Palette { card: k.alpha(0.045), track: k.alpha(0.09), well: k.alpha(0.05), raised: w, line: k.alpha(0.09), rim: k.alpha(0.1), solid: rgb(0xfafafb), tint: (rgb(0xffffff).alpha(a), rgb(0xf4f5f7).alpha(a)), ..p }
    }
}

/// Colours to begin with.
pub struct Preset {
    pub name: &'static str,
    /// The background above and below, and the accent; without one it follows the wallpaper.
    pub back: &'static str,
    pub fade: &'static str,
    pub accent: &'static str,
}
const fn preset(name: &'static str, back: &'static str, fade: &'static str, accent: &'static str) -> Preset {
    Preset { name, back, fade, accent }
}
/// The first two are the plain dark and the plain light one.
pub const PRESETS: [Preset; 6] = [
    preset("Dark", "#0c0d0f", "#08090b", ""),
    preset("Light", "#ffffff", "#f4f5f7", ""),
    preset("Dusk", "#2c1c55", "#5a2147", "#f0a0e0"),
    preset("Tide", "#0a2447", "#0d5563", "#6fdcec"),
    preset("Ember", "#3b1224", "#70331c", "#ffab70"),
    preset("Fern", "#0f2a26", "#2b5429", "#a9e887"),
];

impl Look {
    /// Put on one of the colours to begin with, as its picture shows it: a colour brings its accent along. The plain ones have
    /// none, so an accent that somebody has chosen stays there.
    pub fn wear_preset(&mut self, at: Option<Part>, i: usize) {
        let Some(p) = PRESETS.get(i) else { return };
        let own = self.accent_of(at);
        let theirs = own.is_empty() || PRESETS.iter().any(|p| p.accent == own);
        if at.is_none() && i < 2 {
            self.theme = if i == 0 { Theme::Dark } else { Theme::Light };
        }
        let c = self.colors_mut(at);
        // Everywhere, the plain ones are what there is without any colours. So they can follow Windows.
        let plain = at.is_none() && i < 2;
        (c.back, c.fade, c.text) = if plain { Default::default() } else { (p.back.into(), p.fade.into(), String::new()) };
        if theirs || !p.accent.is_empty() {
            self.set_accent(at, p.accent.into());
        }
    }
    /// Which of them it is now. `dark`: whether it is dark where nobody has chosen a background.
    pub fn preset(&self, at: Option<Part>, dark: bool) -> Option<usize> {
        let c = self.colors_of(at);
        if c.back.is_empty() {
            return c.text.is_empty().then_some(if dark { 0 } else { 1 });
        }
        PRESETS.iter().position(|p| (p.back, p.fade, "") == (&c.back, &c.fade, &c.text))
    }
    /// The accent somebody has chosen, for everything or for a panel with one of its own.
    pub fn accent_of(&self, at: Option<Part>) -> String {
        match at {
            Some(_) if !self.colors_of(at).accent.is_empty() => self.colors_of(at).accent.clone(),
            _ => self.accent.clone(),
        }
    }
    /// The accent that comes with the colours there are now. Empty: from the wallpaper.
    pub fn accent_with(&self, at: Option<Part>, dark: bool) -> String {
        self.preset(at, dark).map_or(String::new(), |i| PRESETS[i].accent.into())
    }
    pub fn set_accent(&mut self, at: Option<Part>, hex: String) {
        match at {
            Some(_) => self.colors_mut(at).accent = hex,
            None => self.accent = hex,
        }
    }
    /// All of it as one theme, to be kept.
    pub fn as_theme(&self, at: Option<Part>) -> Colors {
        let mut c = self.colors_of(at).clone();
        c.accent = Some(self.accent_of(at)).filter(|a| Color::parse(a).is_some()).unwrap_or_default();
        c
    }
    /// Put on one that somebody has made.
    pub fn wear_theme(&mut self, at: Option<Part>, i: usize) {
        let Some(t) = self.themes.get(i).map(|t| t.colors.clone()) else { return };
        if !t.accent.is_empty() {
            self.set_accent(at, t.accent.clone());
        }
        let accent = self.colors_of(at).accent.clone();
        *self.colors_mut(at) = Colors { accent, ..t };
    }
    /// Which of those it is now.
    pub fn theme(&self, at: Option<Part>) -> Option<usize> {
        let now = self.as_theme(at);
        self.themes.iter().position(|t| Colors { accent: String::new(), ..t.colors.clone() } == Colors { accent: String::new(), ..now.clone() } && (t.colors.accent.is_empty() || t.colors.accent == now.accent))
    }
    /// Keep the colours there are as a theme of one's own, to be changed from there. One that looks like another would be
    /// hard to tell apart, so it begins with another hue then. The number of the new one, or `None` when there are enough.
    pub fn add_theme(&mut self, at: Option<Part>, (top, low): (Color, Color), accent: Color) -> Option<usize> {
        let last = self.themes.len();
        if last >= THEMES_KEPT {
            return None;
        }
        let name = (1..).map(|n| format!("My theme {n}")).find(|n| !self.themes.iter().any(|t| t.name == *n))?;
        self.set_accent(at, accent.hex());
        for k in 0..=2 * THEMES_KEPT {
            let turn = |c: Color, least: f32| {
                let (h, s, v) = c.hsv();
                if k == 0 { c } else { Color::from_hsv((h + 50.0 * k as f32).rem_euclid(360.0), s.max(0.5), v.max(least)) }.hex()
            };
            let m = self.colors_mut(at);
            (m.back, m.fade) = (turn(top, 0.3), turn(low, 0.18));
            if self.theme(at).is_none() {
                break;
            }
        }
        let colors = self.as_theme(at);
        self.themes.push(SavedTheme { name, colors });
        Some(last)
    }
    /// Without the one that is worn there are the plain colours again.
    pub fn remove_theme(&mut self, at: Option<Part>, i: usize) {
        if i >= self.themes.len() {
            return;
        }
        let worn = self.theme(at) == Some(i);
        let t = self.themes.remove(i);
        if worn {
            if self.accent_of(at) == t.colors.accent {
                self.set_accent(at, String::new());
            }
            self.wear_preset(at, 0);
        }
    }
    /// From dark to light and back again to the colours there were.
    pub fn flip(&mut self, dark: bool) {
        let c = &mut self.colors;
        if dark {
            self.night = (!c.back.is_empty()).then(|| c.clone());
            (c.back, c.fade, c.text) = Default::default();
            self.theme = Theme::Light;
        } else {
            self.theme = Theme::Dark;
            match self.night.take() {
                Some(n) => *c = n,
                None => (c.back, c.fade, c.text) = Default::default(),
            }
        }
    }
    /// Light and dark together with Windows. That goes only without a background of one's own.
    pub fn follow(&mut self, on: bool, dark: bool) {
        if on {
            let c = &mut self.colors;
            (c.back, c.fade, c.text) = Default::default();
            self.theme = Theme::Auto;
        } else {
            self.theme = if dark { Theme::Dark } else { Theme::Light };
        }
    }
    pub fn follows(&self) -> bool {
        self.theme == Theme::Auto && self.colors.back.is_empty()
    }
}

impl Colors {
    /// What everything is painted with. Words can be read on it whatever somebody has chosen.
    pub fn on(&self, dark: bool, accent: Color, body: f32) -> Palette {
        let accent = Color::parse(&self.accent).unwrap_or(accent);
        let mut p = if let Some(top) = Color::parse(&self.back) {
            let low = Color::parse(&self.fade).unwrap_or_else(|| top.mix(Color::BLACK, if top.luminance() < 0.18 { 0.3 } else { 0.05 }));
            let solid = top.mix(low, 0.5);
            // The background says whether this is a dark one, not the setting for everything.
            let dark = solid.contrast(Color::WHITE) >= solid.contrast(Color::BLACK);
            let mut p = plain(dark, accent, body, self);
            p.tint = (top.alpha(p.tint.0.a), low.alpha(p.tint.1.a));
            p.solid = solid;
            // An accent that is nearly the background could not be seen.
            for _ in 0..12 {
                if p.accent.contrast(solid) >= 2.0 {
                    break;
                }
                p.accent = p.accent.mix(p.text, 0.12);
            }
            let k = rgb(0x101014);
            p.on_accent = if p.accent.contrast(k) >= p.accent.contrast(Color::WHITE) { k } else { Color::WHITE };
            p
        } else {
            plain(dark, accent, body, self)
        };
        if self.glow {
            let (top, a) = (p.tint.0.alpha(1.0), p.tint.0.a);
            p.tint.0 = top.mix(p.accent, if p.dark { 0.2 } else { 0.16 }).alpha(a);
            p.rim = p.accent.alpha(if p.liquid { 0.12 } else { 0.3 });
        }
        self.finish(p)
    }
    /// Lines around the panels and everything on them.
    pub fn outline(&self) -> bool {
        self.edges > 1.4
    }
    fn finish(&self, mut p: Palette) -> Palette {
        // On a colour in the middle neither light nor dark words can be read well; those that can be read better win.
        let best = if p.solid.contrast(Color::WHITE) >= p.solid.contrast(Color::BLACK) { Color::WHITE } else { Color::BLACK };
        if let Some(mut t) = Color::parse(&self.text) {
            for _ in 0..20 {
                if t.contrast(p.solid) >= 4.0 {
                    break;
                }
                t = t.mix(best, 0.15);
            }
            (p.text, p.dim, p.faint) = (t, t.alpha(p.dim.a), t.alpha(p.faint.a));
        }
        for c in [&mut p.card, &mut p.track, &mut p.well, &mut p.raised] {
            c.a = (c.a * self.cards).min(1.0);
        }
        // What is chosen and what is empty must be seen, however flat somebody likes it.
        (p.track.a, p.raised.a) = (p.track.a.max(0.05), p.raised.a.max(0.08));
        if self.outline() {
            (p.rim.a, p.line) = (p.rim.a.max(0.3), p.text.alpha(0.24));
        }
        p
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn plain_ones_can_be_read() {
        for dark in [true, false] {
            for glow in [true, false] {
                for h in (0..360).step_by(30) {
                    let p = Colors { glow, ..Default::default() }.on(dark, crate::color::vivid(Color::from_hsl(h as f32, 0.9, 0.5)), 0.62);
                    assert!(p.text.contrast(p.solid) > 7.0);
                    assert!(p.text.contrast(p.tint.0) > 7.0 && p.text.contrast(p.tint.1) > 7.0, "{dark} {glow} {h}");
                    assert_eq!(p.tint.0.a, 1.0);
                }
            }
        }
        let glass = |body| Colors { clear: true, liquid: true, ..Default::default() }.on(true, Color::WHITE, body);
        assert!(glass(0.3).tint.0.a < 0.1 && glass(0.95).tint.0.a > 0.6 && glass(0.5).rim.a < 0.1);
        assert!(!Colors { liquid: true, ..Default::default() }.on(true, Color::WHITE, 0.5).liquid);
        assert!(Colors { clear: true, ..Default::default() }.on(true, Color::WHITE, 0.3).tint.0.a < 0.6);
    }
    #[test]
    fn any_colours_can_be_read() {
        let mut n = 7u32;
        let mut next = || {
            n = n.wrapping_mul(1664525).wrapping_add(1013904223);
            format!("#{:06x}", n >> 8)
        };
        for i in 0..4000 {
            let c = Colors { back: next(), fade: if i % 3 == 0 { String::new() } else { next() }, text: if i % 2 == 0 { next() } else { String::new() }, accent: next(), cards: (i % 5) as f32 * 0.5, ..Default::default() };
            let p = c.on(i % 7 < 3, Color::WHITE, 0.62);
            assert!(p.text.contrast(p.solid) >= 3.9, "{c:?} {}", p.text.contrast(p.solid));
            assert!(p.accent.contrast(p.solid) >= 1.6, "{c:?} {}", p.accent.contrast(p.solid));
            assert!(p.on_accent.contrast(p.accent) >= 4.0, "{c:?}");
        }
    }
    #[test]
    fn presets_are_good_to_look_at() {
        for (i, t) in PRESETS.iter().enumerate() {
            let c = Colors { back: t.back.into(), fade: t.fade.into(), ..Default::default() };
            let p = c.on(true, Color::parse(t.accent).unwrap_or(rgb(0x7aa2f7)), 0.62);
            assert!(p.text.contrast(p.tint.0) > 7.0 && p.text.contrast(p.tint.1) > 7.0, "{}", t.name);
            assert!(p.accent.contrast(p.solid) > 4.0, "{} {}", t.name, p.accent.contrast(p.solid));
            assert_eq!(p.dark, i != 1);
            // Alike with and without colours of its own.
            if i < 2 {
                assert_eq!((p.tint, p.card), { let q = Colors::default().on(i == 0, rgb(0x7aa2f7), 0.62); (q.tint, q.card) });
            }
        }
    }
    #[test]
    fn themes_come_and_go() {
        let mut l = Look::default();
        l.wear_preset(None, 3);
        assert_eq!((l.preset(None, true), l.accent.as_str()), (Some(3), PRESETS[3].accent));
        // One's own accent stays, that of a preset goes with it.
        l.wear_preset(None, 0);
        assert_eq!((l.preset(None, true), l.accent.as_str(), l.theme), (Some(0), "", Theme::Dark));
        l.accent = "#afd033".into();
        l.wear_preset(None, 1);
        assert_eq!(l.accent, "#afd033");
        l.wear_preset(None, 2);
        assert_eq!((l.accent.as_str(), l.accent_with(None, true).as_str()), (PRESETS[2].accent, PRESETS[2].accent));
        l.accent = "#afd033".into();
        l.themes.push(SavedTheme { name: "Mine".into(), colors: l.as_theme(None) });
        assert_eq!(l.theme(None), Some(0));
        // To light and back.
        l.flip(true);
        assert_eq!((l.preset(None, false), l.theme(None)), (Some(1), None));
        l.flip(false);
        assert_eq!((l.preset(None, true), l.theme(None)), (Some(2), Some(0)));
        l.follow(true, true);
        assert!(l.follows() && l.preset(None, true) == Some(0));
        l.wear_theme(None, 0);
        assert!(!l.follows() && l.preset(None, true) == Some(2));
        // A single panel has its own, and the others do not notice.
        l.wear_preset(Some(Part::Home), 1);
        assert_eq!((l.preset(Some(Part::Home), true), l.preset(None, true)), (Some(1), Some(2)));
        l.set_accent(Some(Part::Home), "#ff0000".into());
        assert_eq!((l.accent_of(Some(Part::Home)).as_str(), l.accent_of(None).as_str(), l.accent_of(Some(Part::Bar)).as_str()), ("#ff0000", "#afd033", "#afd033"));
    }
    #[test]
    fn many_themes_of_ones_own() {
        let mut l = Look::default();
        let blue = rgb(0x7aa2f7);
        for i in 0..THEMES_KEPT {
            // Each time from the colours there are, without changing anything.
            let p = l.colors.on(true, blue, 0.62);
            assert_eq!(l.add_theme(None, (p.tint.0.alpha(1.0), p.tint.1.alpha(1.0)), blue), Some(i));
            assert_eq!(l.theme(None), Some(i), "{:?}", l.themes);
        }
        assert_eq!(l.add_theme(None, (blue, blue), blue), None);
        // One that is not worn goes without a change to the others.
        let now = l.colors.clone();
        l.remove_theme(None, 2);
        assert_eq!((l.themes.len(), &l.colors), (THEMES_KEPT - 1, &now));
        let i = l.theme(None).unwrap();
        l.remove_theme(None, i);
        assert_eq!((l.preset(None, true), l.accent.as_str(), l.theme(None)), (Some(0), "", None));
        l.remove_theme(None, 99);
    }
    #[test]
    fn round_and_round() {
        let mut d = Design::Classic;
        for _ in 0..Design::ALL.len() {
            assert_eq!(d.step(1).step(-1), d);
            d = d.step(1);
        }
        assert_eq!(d, Design::Classic);
    }
}
