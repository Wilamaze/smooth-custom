//! The looks of the panels. A design decides the colours of the glass and how the controls on it are drawn; the views
//! ask it for both. Every kind of panel can have its own.
use crate::color::{rgb, Color, Palette};
use crate::config::{Colors, Design};

impl Design {
    pub fn name(self) -> &'static str {
        match self {
            Design::Ink => "Black",
            Design::Frost => "Glass",
            Design::Steps => "Bars",
            Design::Dials => "Dials",
            Design::Blocks => "Bold",
            Design::Wire => "Outline",
            Design::Paper => "Warm",
            Design::Aura => "Tinted",
        }
    }
    pub fn about(self) -> &'static str {
        match self {
            Design::Ink => "Solid black and quiet cards",
            Design::Frost => "See-through glass, like Windows",
            Design::Steps => "Charcoal, with tall sliders in steps",
            Design::Dials => "Round gauges to turn",
            Design::Blocks => "Big numbers on big colours",
            Design::Wire => "Thin lines and nothing else",
            Design::Paper => "Warm, like a notebook",
            Design::Aura => "Black with a glow of your colour",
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
            Design::Steps => 10.0,
            Design::Paper => 12.0,
            Design::Blocks => 20.0,
            Design::Wire => 14.0,
            _ => 16.0,
        }
    }
    /// The colours. `body`: how much of what is behind the panel is covered, 0.3–0.95, from the settings.
    pub fn palette(self, dark: bool, accent: Color, body: f32) -> Palette {
        let p = Palette::new(dark, accent, body);
        if self == Design::Frost {
            return p;
        }
        // The middle of the setting is already solid here; below it one can see through.
        let a = (0.55 + (body.clamp(0.3, 0.95) - 0.3) / 0.3 * 0.45).min(1.0);
        let accent = p.accent;
        let glass = |top: u32, bottom: u32| (rgb(top).alpha(a), rgb(bottom).alpha(a));
        let (w, k) = (Color::WHITE, Color::BLACK);
        if dark {
            let base = Palette { card: w.alpha(0.075), track: w.alpha(0.12), well: w.alpha(0.06), raised: w.alpha(0.18), line: w.alpha(0.08), rim: w.alpha(0.1), solid: rgb(0x0a0b0d), tint: glass(0x0c0d0f, 0x08090b), ..p };
            match self {
                Design::Steps => Palette { tint: glass(0x1d2024, 0x17191d), solid: rgb(0x1a1d21), card: k.alpha(0.24), well: k.alpha(0.28), track: w.alpha(0.1), rim: w.alpha(0.07), ..base },
                Design::Dials => Palette { tint: glass(0x131417, 0x0b0c0e), solid: rgb(0x0f1013), track: w.alpha(0.14), ..base },
                Design::Blocks => Palette { tint: glass(0x000000, 0x000000), solid: k, card: w.alpha(0.11), well: w.alpha(0.09), ..base },
                Design::Wire => Palette { tint: glass(0x0b0b0d, 0x0b0b0d), solid: rgb(0x0b0b0d), card: w.alpha(0.0), line: w.alpha(0.17), rim: w.alpha(0.28), track: w.alpha(0.13), well: w.alpha(0.0), ..base },
                Design::Paper => {
                    let ink = rgb(0xf4ead9);
                    Palette { tint: glass(0x2b251d, 0x241f18), solid: rgb(0x28221b), text: ink, dim: ink.alpha(0.7), faint: ink.alpha(0.46), card: ink.alpha(0.07), track: ink.alpha(0.13), well: ink.alpha(0.06), raised: ink.alpha(0.17), line: ink.alpha(0.12), rim: ink.alpha(0.14), glow: ink.alpha(0.06), ..base }
                }
                Design::Aura => {
                    let deep = accent.mix(k, 0.72);
                    Palette { tint: (deep.alpha(a), rgb(0x060608).alpha(a)), solid: accent.mix(k, 0.85), rim: accent.mix(w, 0.3).alpha(0.3), card: w.alpha(0.085), ..base }
                }
                _ => base,
            }
        } else {
            let base = Palette { card: k.alpha(0.045), track: k.alpha(0.08), well: k.alpha(0.05), raised: w, line: k.alpha(0.08), rim: k.alpha(0.09), solid: rgb(0xfafafb), tint: glass(0xffffff, 0xf6f6f8), ..p };
            match self {
                Design::Steps => Palette { tint: glass(0xe9ebee, 0xe0e3e7), solid: rgb(0xe5e7ea), card: w.alpha(0.62), well: w.alpha(0.45), ..base },
                Design::Dials => Palette { tint: glass(0xf6f6f8, 0xebecef), solid: rgb(0xf1f1f4), card: w.alpha(0.8), ..base },
                Design::Blocks => Palette { card: k.alpha(0.065), ..base },
                Design::Wire => Palette { card: w.alpha(0.0), line: k.alpha(0.2), rim: k.alpha(0.35), well: w.alpha(0.0), raised: k.alpha(0.08), ..base },
                Design::Paper => {
                    let ink = rgb(0x33291c);
                    Palette { tint: glass(0xfbf5e9, 0xf5ecdb), solid: rgb(0xf8f1e2), text: ink, dim: ink.alpha(0.72), faint: ink.alpha(0.52), card: ink.alpha(0.055), track: ink.alpha(0.1), well: ink.alpha(0.05), raised: rgb(0xfffdf8), line: ink.alpha(0.12), rim: ink.alpha(0.14), glow: ink.alpha(0.05), ..base }
                }
                Design::Aura => Palette { tint: (accent.mix(w, 0.76).alpha(a), w.alpha(a)), solid: accent.mix(w, 0.88), card: w.alpha(0.6), ..base },
                _ => base,
            }
        }
    }
}

/// Colours to begin with: a name, the background above and below, and the text. The first is what the style has itself.
pub const THEMES: [(&str, &str, &str, &str); 12] = [
    ("Original", "", "", ""),
    ("Night", "#000000", "#000000", ""),
    ("Charcoal", "#24262b", "#191a1e", ""),
    ("Midnight", "#121a30", "#0a0f1e", ""),
    ("Ocean", "#0c2a38", "#071821", ""),
    ("Forest", "#142a1f", "#0b1811", ""),
    ("Plum", "#281638", "#160c20", ""),
    ("Wine", "#33121c", "#1c0a10", ""),
    ("Coffee", "#2e241b", "#1d1711", "#f4ead9"),
    ("Snow", "#ffffff", "#f1f2f6", ""),
    ("Sand", "#f8f0e0", "#eee2cb", "#33291c"),
    ("Sky", "#eaf3fd", "#d8e6f7", ""),
];

impl Colors {
    /// What a style looks like with these colours. Words can be read on it whatever somebody has chosen.
    pub fn on(&self, d: Design, dark: bool, accent: Color, body: f32) -> Palette {
        let accent = Color::parse(&self.accent).unwrap_or(accent);
        let Some(top) = Color::parse(&self.back) else {
            return self.finish(d.palette(dark, accent, body));
        };
        let low = Color::parse(&self.fade).unwrap_or_else(|| top.mix(Color::BLACK, if top.luminance() < 0.18 { 0.3 } else { 0.05 }));
        let solid = top.mix(low, 0.5);
        // The background says whether this is a dark one, not the setting for everything.
        let dark = solid.contrast(Color::WHITE) >= solid.contrast(Color::BLACK);
        let mut p = d.palette(dark, accent, body);
        if d == Design::Paper {
            // Its cards are tinted to go with its own paper.
            let plain = Design::Ink.palette(dark, accent, body);
            p = Palette { tint: p.tint, ..plain };
        }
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
        self.finish(p)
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
        for c in [&mut p.rim, &mut p.line] {
            c.a = (c.a * self.edges).min(1.0);
        }
        p
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_design_can_be_read() {
        for &d in Design::ALL {
            for dark in [true, false] {
                for h in (0..360).step_by(30) {
                    let p = d.palette(dark, crate::color::vivid(Color::from_hsl(h as f32, 0.9, 0.5)), 0.62);
                    assert!(p.text.contrast(p.solid) > 7.0, "{d:?} {dark}");
                    if d != Design::Frost {
                        assert!(p.text.contrast(p.tint.0) > 7.0 && p.text.contrast(p.tint.1) > 7.0, "{d:?} {dark} {h}");
                        assert_eq!(p.tint.0.a, 1.0);
                    }
                }
            }
        }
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
            let p = c.on(Design::ALL[i % 8], i % 7 < 3, Color::WHITE, 0.62);
            assert!(p.text.contrast(p.solid) >= 3.9, "{c:?} {}", p.text.contrast(p.solid));
            assert!(p.accent.contrast(p.solid) >= 1.6, "{c:?} {}", p.accent.contrast(p.solid));
            assert!(p.on_accent.contrast(p.accent) >= 4.0, "{c:?}");
        }
        // Nothing chosen changes nothing.
        for &d in Design::ALL {
            assert_eq!(Colors::default().on(d, true, Color::WHITE, 0.62), d.palette(true, Color::WHITE, 0.62));
        }
        for t in THEMES {
            let c = Colors { back: t.1.into(), fade: t.2.into(), text: t.3.into(), ..Default::default() };
            let p = c.on(Design::Ink, true, rgb(0x7aa2f7), 0.62);
            assert!(p.text.contrast(p.tint.0) > 7.0 && p.text.contrast(p.tint.1) > 7.0, "{}", t.0);
        }
    }
    /// None of the styles brings a colour along, apart from the two that are about it.
    #[test]
    fn styles_are_neutral() {
        for &d in Design::ALL {
            if !matches!(d, Design::Paper | Design::Aura | Design::Frost) {
                for dark in [true, false] {
                    let (_, s, _) = d.palette(dark, rgb(0xff0000), 0.62).solid.hsl();
                    assert!(s < 0.16, "{d:?} {s}");
                }
            }
        }
    }
    #[test]
    fn round_and_round() {
        let mut d = Design::Ink;
        for _ in 0..Design::ALL.len() {
            assert_eq!(d.step(1).step(-1), d);
            d = d.step(1);
        }
        assert_eq!(d, Design::Ink);
        assert!(Design::Ink.palette(true, Color::WHITE, 0.3).tint.0.a < 0.6);
    }
}
