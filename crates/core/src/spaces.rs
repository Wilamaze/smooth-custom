//! Spaces: apps that open together, each in its place. And the places windows can share a screen in.
use crate::{rect, Rect};
use serde::{Deserialize, Serialize};

/// One window of a space.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Seat {
    pub app: String,
    /// The screen, counted from the main one, and the part of it, 0–1.
    pub screen: usize,
    pub at: (f32, f32, f32, f32),
    #[serde(default)]
    pub full: bool,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Space {
    pub name: String,
    pub seats: Vec<Seat>,
    /// Do not disturb while it is on.
    #[serde(default)]
    pub quiet: bool,
    /// Websites that open with it.
    #[serde(default)]
    pub sites: Vec<String>,
}
/// Websites in one space.
pub const SITES: usize = 12;

/// What somebody typed as the address of a website, if it is one. Nothing but the web: no files, and nothing that starts a program.
pub fn site(typed: &str) -> Option<String> {
    let t = typed.trim();
    let low = t.to_lowercase();
    let full = if low.starts_with("https://") || low.starts_with("http://") { t.to_string() } else if t.contains("://") { return None } else { format!("https://{t}") };
    let host = full.split_once("://")?.1.split(['/', '?', '#']).next()?;
    let name = host.split(':').next()?;
    let fine = !name.is_empty() && !host.contains('@') && (name.contains('.') || name.eq_ignore_ascii_case("localhost")) && !name.starts_with('.') && !name.ends_with('.');
    (fine && full.len() < 2000 && !full.chars().any(|c| c.is_whitespace() || c.is_control() || "\"<>\\^`{|}".contains(c))).then_some(full)
}
/// Short enough to be read.
pub fn site_name(url: &str) -> &str {
    let s = url.split_once("://").map_or(url, |x| x.1);
    s.strip_prefix("www.").unwrap_or(s).trim_end_matches('/')
}
pub const MOST: usize = 9;

impl Seat {
    /// `r` on a screen of that size, as parts of it.
    pub fn new(app: &str, screen: usize, r: Rect, of: Rect, full: bool) -> Seat {
        let (w, h) = (of.w.max(1.0), of.h.max(1.0));
        let round = |v: f32| (v * 10_000.0).round() / 10_000.0;
        Seat { app: app.into(), screen, at: (round((r.x - of.x) / w), round((r.y - of.y) / h), round(r.w / w), round(r.h / h)), full }
    }
    /// Where it goes, on a screen that may be another one now. Always somewhere it can be seen.
    pub fn on(&self, of: Rect) -> Rect {
        let fine = |v: f32, or: f32| if v.is_finite() { v } else { or };
        let (w, h) = (fine(self.at.2, 0.5).clamp(0.1, 1.0), fine(self.at.3, 0.5).clamp(0.1, 1.0));
        let (x, y) = (fine(self.at.0, 0.0).clamp(0.0, 1.0 - w), fine(self.at.1, 0.0).clamp(0.0, 1.0 - h));
        rect((of.x + of.w * x).round(), (of.y + of.h * y).round(), (of.w * w).round(), (of.h * h).round())
    }
}
impl Space {
    /// Its apps, each once.
    pub fn apps(&self) -> Vec<&str> {
        let mut v: Vec<&str> = vec![];
        for s in &self.seats {
            if !v.contains(&s.app.as_str()) {
                v.push(&s.app);
            }
        }
        v
    }
}

/// How windows share a screen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tiling {
    /// The first takes the left half, the others share the right one.
    #[default]
    Main,
    Columns,
    Grid,
    Rows,
}
impl Tiling {
    pub const ALL: [Tiling; 4] = [Tiling::Main, Tiling::Columns, Tiling::Grid, Tiling::Rows];
    pub fn next(self) -> Tiling {
        Self::ALL[(Self::ALL.iter().position(|t| *t == self).unwrap_or(0) + 1) % 4]
    }
    pub fn name(self) -> &'static str {
        match self {
            Tiling::Main => "One large, the rest beside it",
            Tiling::Columns => "Columns",
            Tiling::Grid => "Grid",
            Tiling::Rows => "Rows",
        }
    }
    /// Places for `n` windows in `a`, with a gap around each.
    pub fn places(self, n: usize, a: Rect, gap: f32) -> Vec<Rect> {
        let a = a.inset(gap / 2.0, gap / 2.0);
        let cell = |x: f32, y: f32, w: f32, h: f32| rect(a.x + a.w * x, a.y + a.h * y, a.w * w, a.h * h).inset(gap / 2.0, gap / 2.0);
        let part = |i: usize, n: usize| (i as f32 / n as f32, 1.0 / n as f32);
        (0..n)
            .map(|i| match self {
                _ if n == 1 => cell(0.0, 0.0, 1.0, 1.0),
                Tiling::Main if i == 0 => cell(0.0, 0.0, 0.5, 1.0),
                Tiling::Main => {
                    let (y, h) = part(i - 1, n - 1);
                    cell(0.5, y, 0.5, h)
                }
                Tiling::Columns => {
                    let (x, w) = part(i, n);
                    cell(x, 0.0, w, 1.0)
                }
                Tiling::Rows => {
                    let (y, h) = part(i, n);
                    cell(0.0, y, 1.0, h)
                }
                Tiling::Grid => {
                    let cols = (n as f32).sqrt().ceil() as usize;
                    let rows = n.div_ceil(cols);
                    let row = i / cols;
                    // A last row that is not full is shared by those in it.
                    let in_row = if row + 1 == rows { n - row * cols } else { cols };
                    let ((x, w), (y, h)) = (part(i % cols, in_row), part(row, rows));
                    cell(x, y, w, h)
                }
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_websites_are_websites() {
        assert_eq!(site(" youtube.com ").as_deref(), Some("https://youtube.com"));
        assert_eq!(site("http://a.b/c?d=e#f").as_deref(), Some("http://a.b/c?d=e#f"));
        assert_eq!(site("localhost:8080/x").as_deref(), Some("https://localhost:8080/x"));
        for t in ["", "calc", "file:///c:/a.exe", "steam://run/1", "javascript:alert(1)", "C:\\a.exe", "a b.com", "https://", "https://me@evil.com", "\\\\server.com\\x", "ms-settings:a.b", ".com", "a.com\" --flag"] {
            assert_eq!(site(t), None, "{t}");
        }
        assert_eq!(site_name("https://www.youtube.com/"), "youtube.com");
    }
    #[test]
    fn tiles_fill_the_screen_without_touching() {
        let a = rect(100.0, 0.0, 1920.0, 1040.0);
        for t in Tiling::ALL {
            for n in 1..=9 {
                let v = t.places(n, a, 10.0);
                assert_eq!(v.len(), n);
                let sum: f32 = v.iter().map(|r| (r.w + 10.0) * (r.h + 10.0)).sum();
                assert!((sum - 1910.0 * 1030.0).abs() < 50.0, "{t:?} {n}");
                for (i, r) in v.iter().enumerate() {
                    assert!(r.x >= a.x && r.y >= a.y && r.right() <= a.right() && r.bottom() <= a.bottom());
                    assert!(v[..i].iter().all(|q| q.x >= r.right() || r.x >= q.right() || q.y >= r.bottom() || r.y >= q.bottom()), "{t:?} {n}");
                }
            }
        }
        assert_eq!((0..4).fold(Tiling::Main, |t, _| t.next()), Tiling::Main);
    }
    #[test]
    fn a_seat_finds_its_place_on_another_screen() {
        let s = Seat::new("a", 0, rect(960.0, 0.0, 960.0, 1040.0), rect(0.0, 0.0, 1920.0, 1040.0), false);
        assert_eq!(s.on(rect(0.0, 0.0, 1280.0, 700.0)), rect(640.0, 0.0, 640.0, 700.0));
        let odd = Seat { at: (f32::NAN, 5.0, 9.0, -1.0), ..s.clone() };
        let r = odd.on(rect(0.0, 0.0, 1000.0, 1000.0));
        assert!(r.x >= 0.0 && r.right() <= 1000.0 && r.bottom() <= 1000.0 && r.h > 50.0);
        let t = Space { name: "x".into(), seats: vec![s.clone(), s.clone()], quiet: false, sites: vec![] };
        assert_eq!(t.apps(), ["a"]);
        assert_eq!(serde_json::from_str::<Space>(&serde_json::to_string(&t).unwrap()).unwrap(), t);
    }
}
