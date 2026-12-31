//! Pointers of our own: round, sharp at every size, and leaning if somebody likes that. Only shapes and pixels, no OS code.
use crate::color::Color;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Kind {
    Arrow,
    Hand,
    Text,
    /// Along a line that is turned by so many eighths of a circle from lying.
    Size(u8),
    Move,
    Cross,
    Up,
    No,
    /// How far around it is, from 0 to 23.
    Busy(u8),
    Working(u8),
}
pub const TURNS: u8 = 24;
/// Everything is drawn on a square of this size and made larger or smaller from there.
const BOX: f32 = 32.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Paint {
    pub fill: Color,
    pub edge: Color,
    /// What goes around while something loads.
    pub mark: Color,
}
pub struct Picture {
    pub size: u32,
    /// Blue, green, red and how solid, not multiplied.
    pub bgra: Vec<u8>,
    pub hot: (u32, u32),
}

type P = (f32, f32);
fn line((x, y): P, a: P, b: P, r: f32) -> f32 {
    let (dx, dy, px, py) = (b.0 - a.0, b.1 - a.1, x - a.0, y - a.1);
    let t = ((px * dx + py * dy) / (dx * dx + dy * dy).max(1e-6)).clamp(0.0, 1.0);
    (px - dx * t).hypot(py - dy * t) - r
}
/// How far it is to the edge of a shape with corners, less than nothing inside. `r` rounds it.
fn shape(p: P, v: &[P], r: f32) -> f32 {
    let (mut d, mut inside) = (f32::MAX, false);
    for i in 0..v.len() {
        let (a, b) = (v[i], v[(i + 1) % v.len()]);
        d = d.min(line(p, a, b, 0.0));
        if (a.1 > p.1) != (b.1 > p.1) && p.0 < (b.0 - a.0) * (p.1 - a.1) / (b.1 - a.1) + a.0 {
            inside = !inside;
        }
    }
    (if inside { -d } else { d }) - r
}
fn turn((x, y): P, (cx, cy): P, by: f32) -> P {
    let ((s, c), dx, dy) = (by.sin_cos(), x - cx, y - cy);
    (cx + dx * c - dy * s, cy + dx * s + dy * c)
}
const ARROW: [P; 4] = [(8.2, 4.6), (13.2, 23.0), (17.0, 14.9), (25.2, 11.3)];
const TIP: P = (7.0, 3.2);
const MID: P = (16.0, 16.0);

fn arrow(p: P) -> f32 {
    shape(p, &ARROW, 1.9)
}
/// Two heads and a line, lying.
fn both(p: P) -> f32 {
    let q = ((p.0 - 16.0).abs(), p.1 - 16.0);
    let head = shape(q, &[(6.6, -3.4), (6.6, 3.4), (10.6, 0.0)], 1.1);
    head.min(line(q, (0.0, 0.0), (7.0, 0.0), 1.5))
}
fn ring(p: P, c: P, r: f32, thick: f32) -> f32 {
    ((p.0 - c.0).hypot(p.1 - c.1) - r).abs() - thick
}
/// How far a point is from what is drawn.
fn far(k: Kind, p: P) -> f32 {
    match k {
        Kind::Arrow | Kind::Working(_) => arrow(p),
        Kind::Hand => {
            let fingers = [((12.4, 5.8), (12.4, 18.0), 2.3), ((16.6, 13.0), (16.6, 19.0), 2.2), ((20.4, 14.0), (20.4, 19.0), 2.1), ((23.9, 15.6), (23.9, 20.0), 1.9), ((7.4, 17.2), (12.4, 23.4), 2.2)];
            let palm = shape(p, &[(12.2, 17.0), (23.6, 17.0), (23.6, 21.4), (21.4, 25.4), (15.0, 25.4)], 2.2);
            fingers.iter().map(|f| line(p, f.0, f.1, f.2)).fold(palm, f32::min)
        }
        Kind::Text => {
            let q = ((p.0 - 16.0).abs(), (p.1 - 16.0).abs());
            line(q, (0.0, 0.0), (0.0, 8.6), 1.0).min(line(q, (0.0, 8.6), (2.6, 10.2), 1.0))
        }
        Kind::Size(n) => both(turn(p, MID, -(n as f32) * std::f32::consts::FRAC_PI_4)),
        Kind::Move => both(p).min(both((p.1, p.0))),
        Kind::Cross => line(p, (16.0, 6.5), (16.0, 25.5), 1.0).min(line(p, (6.5, 16.0), (25.5, 16.0), 1.0)),
        Kind::Up => shape(p, &[(16.0, 6.4), (10.6, 12.4), (21.4, 12.4)], 1.4).min(line(p, (16.0, 11.0), (16.0, 24.6), 1.7)),
        Kind::No => ring(p, MID, 8.6, 1.5).min(line(p, (10.2, 10.2), (21.8, 21.8), 1.5)),
        Kind::Busy(_) => ring(p, MID, 8.4, 2.2),
    }
}
pub fn hot(k: Kind) -> P {
    match k {
        Kind::Arrow | Kind::Working(_) => TIP,
        Kind::Hand => (12.4, 3.6),
        Kind::Up => (16.0, 5.2),
        _ => MID,
    }
}
/// The part of a ring that is lit, brightest at its end. From 0 to 1.
fn lit(p: P, c: P, at: u8) -> f32 {
    let a = (p.1 - c.1).atan2(p.0 - c.0) / std::f32::consts::TAU;
    let behind = (at as f32 / TURNS as f32 - a).rem_euclid(1.0);
    if behind < 0.62 { 1.0 - behind / 0.62 } else { 0.0 }
}

/// `size` pixels wide and high. `lean`: turned around its tip, in radians. `press`: so much smaller, from 1.
pub fn draw(k: Kind, size: u32, paint: &Paint, lean: f32, press: f32) -> Picture {
    let s = size as f32 / BOX;
    let h = hot(k);
    // The outline never gets thinner than a pixel that can be seen.
    let edge = (1.35f32).max(1.0 / s);
    let mut bgra = vec![0u8; (size * size * 4) as usize];
    let cover = |d: f32| (0.5 - d * s).clamp(0.0, 1.0);
    let back = |x: f32, y: f32| {
        let q = turn((x, y), h, -lean);
        (h.0 + (q.0 - h.0) / press, h.1 + (q.1 - h.1) / press)
    };
    const SMALL: P = (24.0, 23.4);
    for (i, px) in bgra.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let (x, y) = (((i as u32 % size) as f32 + 0.5) / s, ((i as u32 / size) as f32 + 0.5) / s);
        let p = back(x, y);
        let d = far(k, p) * press;
        // A soft shadow below, so it can be seen on any ground.
        let below = far(k, back(x, y - 1.1)) * press - edge;
        let mut out = (Color::BLACK, 0.30 * (1.0 - below / 2.6).clamp(0.0, 1.0).powi(2));
        let mut over = |c: Color, a: f32| {
            let all = a + out.1 * (1.0 - a);
            if all > 0.0 {
                let mix = |n: f32, o: f32| (n * a + o * out.1 * (1.0 - a)) / all;
                out = (Color { r: mix(c.r, out.0.r), g: mix(c.g, out.0.g), b: mix(c.b, out.0.b), a: 1.0 }, all);
            }
        };
        over(paint.edge, cover(d - edge));
        over(paint.fill, cover(d));
        match k {
            Kind::Busy(at) => over(paint.mark, cover(ring(p, MID, 8.4, 2.2)) * lit(p, MID, at)),
            Kind::Working(at) => {
                let r = ring(p, SMALL, 4.2, 1.4);
                over(paint.edge, cover(r - edge));
                over(paint.fill, cover(r));
                over(paint.mark, cover(r) * lit(p, SMALL, at));
            }
            _ => {}
        }
        let b = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
        *px = [b(out.0.b), b(out.0.g), b(out.0.r), b(out.1)];
    }
    let at = |v: f32| ((v * s) as u32).min(size - 1);
    Picture { size, bgra, hot: (at(h.0), at(h.1)) }
}

/// A `.cur` file with that picture.
fn file(p: &Picture) -> Vec<u8> {
    let (n, mask) = (p.size, p.size.div_ceil(32) * 4 * p.size);
    let len = 40 + n * n * 4 + mask;
    let mut b: Vec<u8> = vec![0, 0, 2, 0, 1, 0, if n > 255 { 0 } else { n as u8 }, if n > 255 { 0 } else { n as u8 }, 0, 0];
    b.extend((p.hot.0 as u16).to_le_bytes());
    b.extend((p.hot.1 as u16).to_le_bytes());
    b.extend(len.to_le_bytes());
    b.extend(22u32.to_le_bytes());
    // The height counts the mask, too.
    for v in [40u32, n, n * 2, 1 | 32 << 16, 0, 0, 0, 0, 0, 0] {
        b.extend(v.to_le_bytes());
    }
    for row in p.bgra.chunks_exact(n as usize * 4).rev() {
        b.extend(row);
    }
    b.resize(b.len() + mask as usize, 0);
    b
}
/// An `.ani` file: pictures one after another, each for so many sixtieths of a second.
pub fn moving(all: &[Picture], each: u32) -> Vec<u8> {
    let chunk = |name: &[u8; 4], body: &[u8]| {
        let mut b = name.to_vec();
        b.extend((body.len() as u32).to_le_bytes());
        b.extend(body);
        b.resize(b.len() + body.len() % 2, 0);
        b
    };
    let n = all.len() as u32;
    let head: Vec<u8> = [36u32, n, n, 0, 0, 0, 0, each, 1].iter().flat_map(|v| v.to_le_bytes()).collect();
    let mut frames = b"fram".to_vec();
    all.iter().for_each(|p| frames.extend(chunk(b"icon", &file(p))));
    let mut body = b"ACON".to_vec();
    body.extend(chunk(b"anih", &head));
    body.extend(chunk(b"LIST", &frames));
    chunk(b"RIFF", &body)
}

/// Which way a pointer leans and how far it is pressed in, moment by moment.
#[derive(Clone, Copy, Debug, Default)]
pub struct Sway {
    lean: (f32, f32),
    dip: (f32, f32),
}
impl Sway {
    /// The furthest it leans, in radians.
    pub const MOST: f32 = 0.42;
    pub const DEEPEST: f32 = 0.2;
    /// `dt` seconds later, having moved `dx` units to the right in them.
    pub fn go(&mut self, dt: f32, dx: f32, down: bool) {
        // In small steps, so it stays calm however long one took.
        let n = (dt / 0.004).ceil().clamp(1.0, 25.0);
        let h = (dt / n).min(0.004);
        let speed = if dt > 0.0 { dx / dt } else { 0.0 };
        // It trails behind like something that hangs by its tip.
        let to = (speed / 2600.0).tanh() * Self::MOST;
        for _ in 0..n as u32 {
            for (v, to, w, z) in [(&mut self.lean, to, 19.0f32, 0.34f32), (&mut self.dip, down as u8 as f32 * Self::DEEPEST, 34.0, 0.5)] {
                v.1 += (w * w * (to - v.0) - 2.0 * z * w * v.1) * h;
                v.0 += v.1 * h;
            }
        }
    }
    pub fn lean(&self) -> f32 {
        self.lean.0.clamp(-Self::MOST, Self::MOST)
    }
    pub fn press(&self) -> f32 {
        1.0 - self.dip.0.clamp(-0.06, Self::DEEPEST)
    }
    pub fn still(&self) -> bool {
        self.lean.0.abs() < 0.01 && self.lean.1.abs() < 0.12 && self.dip.0.abs() < 0.01 && self.dip.1.abs() < 0.12
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const PAINT: Paint = Paint { fill: Color::WHITE, edge: Color::BLACK, mark: Color::BLACK };
    fn all() -> Vec<Kind> {
        let mut v = vec![Kind::Arrow, Kind::Hand, Kind::Text, Kind::Move, Kind::Cross, Kind::Up, Kind::No, Kind::Busy(3), Kind::Working(9)];
        v.extend((0..4).map(Kind::Size));
        v
    }
    #[test]
    fn everything_fits_and_points_at_something() {
        for k in all() {
            for size in [32u32, 48, 64, 96] {
                let p = draw(k, size, &PAINT, 0.0, 1.0);
                let a = |x: u32, y: u32| p.bgra[((y * size + x) * 4 + 3) as usize];
                let rim = (0..size).flat_map(|i| [(i, 0), (0, i), (i, size - 1), (size - 1, i)]).map(|(x, y)| a(x, y)).max().unwrap();
                assert!(rim < 60, "{k:?} at {size} touches the edge: {rim}");
                // What it points with is there, but for rings.
                if !matches!(k, Kind::Busy(_)) {
                    assert!(a(p.hot.0, p.hot.1) > 90, "{k:?} at {size}: {}", a(p.hot.0, p.hot.1));
                }
            }
        }
    }
    #[test]
    fn leaning_keeps_the_tip() {
        for lean in [-Sway::MOST, 0.2, Sway::MOST] {
            let p = draw(Kind::Arrow, 48, &PAINT, lean, 0.8);
            assert_eq!(p.hot, draw(Kind::Arrow, 48, &PAINT, 0.0, 1.0).hot);
            assert!(p.bgra[((p.hot.1 * 48 + p.hot.0) * 4 + 3) as usize] > 90);
        }
    }
    #[test]
    fn it_swings_and_comes_to_rest() {
        let mut s = Sway::default();
        for _ in 0..12 {
            s.go(0.016, 60.0, true);
        }
        assert!(s.lean() > 0.15 && s.press() < 0.87 && !s.still());
        let mut other = false;
        for _ in 0..90 {
            s.go(0.016, 0.0, false);
            other |= s.lean() < -0.02;
        }
        assert!(other && s.still(), "{s:?}");
        // A long pause is no reason to fly away.
        s.go(3.0, 5000.0, false);
        assert!(s.lean().is_finite() && s.lean().abs() <= Sway::MOST);
    }
    #[test]
    fn files_are_as_long_as_they_say() {
        let v: Vec<Picture> = (0..3).map(|i| draw(Kind::Busy(i * 8), 32, &PAINT, 0.0, 1.0)).collect();
        let f = moving(&v, 2);
        assert_eq!((&f[..4], &f[8..12]), (&b"RIFF"[..], &b"ACON"[..]));
        assert_eq!(u32::from_le_bytes(f[4..8].try_into().unwrap()) as usize, f.len() - 8);
        assert_eq!(file(&v[0]).len(), 22 + 40 + 32 * 32 * 4 + 4 * 32);
    }
    /// Look at them: `cargo test -p smooth-core -- --ignored shows_them`, then see the file.
    #[test]
    #[ignore]
    fn shows_them() {
        let pink = Paint { fill: Color::parse("#F0488C").unwrap(), edge: Color::WHITE, mark: Color::WHITE };
        let dark = Paint { fill: Color::parse("#17181C").unwrap(), edge: Color::WHITE, mark: Color::parse("#F0488C").unwrap() };
        let light = Paint { fill: Color::WHITE, edge: Color::parse("#17181C").unwrap(), mark: Color::parse("#F0488C").unwrap() };
        let kinds = all();
        let mut out = vec![];
        for p in [light, dark, pink] {
            for size in [32, 48, 96] {
                for k in &kinds {
                    out.push(draw(*k, size, &p, 0.0, 1.0));
                }
            }
        }
        for i in 0..kinds.len() {
            let t = i as f32 / 6.0 - 1.0;
            out.push(draw(Kind::Arrow, 96, &pink, t * Sway::MOST, 1.0 - (i as f32 / 12.0) * Sway::DEEPEST));
        }
        let mut b = vec![];
        for p in out {
            b.extend(p.size.to_le_bytes());
            b.extend(p.bgra);
        }
        std::fs::write(std::env::temp_dir().join("pointers.bin"), b).unwrap();
    }
}
