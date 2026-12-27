//! The looks of the panels. A design decides the colours of the glass and how the controls on it are drawn; the views
//! ask it for both. Every kind of panel can have its own.
use crate::color::{rgb, Color, Palette};
use crate::config::Design;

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
                Design::Dials => Palette { tint: glass(0x0f121b, 0x0a0c13), solid: rgb(0x0c0f17), card: rgb(0x9db4ff).alpha(0.075), track: rgb(0x9db4ff).alpha(0.14), ..base },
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
                Design::Dials => Palette { tint: glass(0xf4f6fd, 0xe9edf9), solid: rgb(0xeff2fb), card: w.alpha(0.8), ..base },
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
