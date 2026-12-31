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

/// What the usual pointer looks like. The first three point with their tip, a few more do, too; the rest with their middle.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Form {
    #[default]
    Arrow,
    Classic,
    Dart,
    Corner,
    Pixel,
    Pen,
    Crosshair,
    Target,
    Plus,
    Diamond,
    Ring,
    Dot,
}
impl Form {
    pub const ALL: [(Form, &'static str); 12] = [
        (Form::Arrow, "Arrow"),
        (Form::Classic, "Classic"),
        (Form::Dart, "Dart"),
        (Form::Corner, "Corner"),
        (Form::Pixel, "Pixel"),
        (Form::Pen, "Pen"),
        (Form::Crosshair, "Crosshair"),
        (Form::Target, "Target"),
        (Form::Plus, "Plus"),
        (Form::Diamond, "Diamond"),
        (Form::Ring, "Ring"),
        (Form::Dot, "Dot"),
    ];
    /// Whether it points with its upper left end.
    fn tip(self) -> Option<P> {
        Some(match self {
            Form::Arrow | Form::Classic | Form::Dart | Form::Corner | Form::Pixel => TIP,
            Form::Pen => PEN,
            _ => return None,
        })
    }
}
/// Everything is drawn on a square of this size and made larger or smaller from there.
const BOX: f32 = 32.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Paint {
    pub fill: Color,
    pub edge: Color,
    /// What goes around while something loads.
    pub mark: Color,
    pub form: Form,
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
/// The outermost point of those that point with a tip.
const TIP: P = (5.0, 4.0);
const PEN: P = (5.0, 4.4);
const MID: P = (16.0, 16.0);
/// How wide the outline is, and how round the corners are that lie outside and inside.
const EDGE: f32 = 1.3;
const SOFT: f32 = 0.75;

/// The shapes with corners as they are with their outline, from the tip on.
const ARROW: [P; 4] = [(0.0, 0.0), (5.3, 19.6), (9.9, 11.3), (18.7, 8.0)];
const CLASSIC: [P; 7] = [(0.0, 0.0), (0.0, 18.2), (4.3, 14.3), (7.3, 21.2), (10.9, 19.6), (7.9, 13.0), (13.6, 12.7)];
const DART: [P; 4] = [(0.0, 0.0), (6.4, 20.6), (8.8, 10.1), (19.4, 7.6)];
const CORNER: [P; 3] = [(0.0, 0.0), (0.0, 15.4), (15.4, 0.0)];
const NIB: [P; 5] = [(0.0, 0.0), (1.9, 7.6), (15.2, 20.9), (20.6, 15.5), (7.3, 2.2)];
/// Row by row, what is outline (1) and what is inside (2).
const PIXEL: [&[u8]; 17] = [
    b"1", b"11", b"121", b"1221", b"12221", b"122221", b"1222221", b"12222221", b"122222221", b"1222222221", b"12222211111", b"1221221", b"121 1221", b"11  1221", b"1    1221", b"     1221", b"      11",
];

/// All corners of a shape moved inwards, so that its sides lie `by` further in.
fn inner<const N: usize>(v: &[P; N], by: f32) -> [P; N] {
    std::array::from_fn(|i| {
        let (a, b, c) = (v[(i + N - 1) % N], v[i], v[(i + 1) % N]);
        let side = |a: P, b: P| {
            let (x, y) = (b.0 - a.0, b.1 - a.1);
            let l = x.hypot(y).max(1e-6);
            (y / l, -x / l)
        };
        let (n, m) = (side(a, b), side(b, c));
        // They run around the other way than the sun does.
        let k = by / (1.0 + n.0 * m.0 + n.1 * m.1).max(0.12);
        (b.0 - (n.0 + m.0) * k * -1.0, b.1 - (n.1 + m.1) * k * -1.0)
    })
}
/// How far it is to the outline and to what is inside of that.
fn sharp<const N: usize>((x, y): P, tip: P, v: &[P; N], edge: f32) -> (f32, f32) {
    let p = (x - tip.0, y - tip.1);
    (shape(p, &inner(v, SOFT), SOFT), shape(p, &inner(v, edge + SOFT * 0.6), SOFT * 0.6))
}
/// Its squares are whole pixels of the screen, `k` of which are one unit here.
fn pixel((x, y): P, k: f32) -> (f32, f32) {
    let one = (1.25 * k).round().max(1.0) / k;
    let (x, y) = ((x - (TIP.0 * k).floor() / k) / one, (y - (TIP.1 * k).floor() / k) / one);
    let (cx, cy) = (x.floor() as i32, y.floor() as i32);
    let at = |c: i32, r: i32| PIXEL.get(r as usize).and_then(|v| v.get(c as usize)).copied().unwrap_or(b' ');
    // To the next square of the other kind, or out of this one.
    let far = |on: &dyn Fn(u8) -> bool| {
        let inside = on(at(cx, cy));
        let mut d = 2.0f32;
        for (c, r) in (-2..=2).flat_map(|c| (-2..=2).map(move |r| (cx + c, cy + r))).filter(|(c, r)| on(at(*c, *r)) != inside) {
            d = d.min(((x - c as f32 - 0.5).abs() - 0.5).max(0.0).hypot(((y - r as f32 - 0.5).abs() - 0.5).max(0.0)));
        }
        d * one * if inside { -1.0 } else { 1.0 }
    };
    (far(&|v| v != b' '), far(&|v| v == b'2'))
}
fn formed(f: Form, p: P, edge: f32, k: f32) -> (f32, f32) {
    let around = |d: f32| (d - edge, d);
    let q = ((p.0 - 16.0).abs(), (p.1 - 16.0).abs());
    let long = if q.0 > q.1 { q } else { (q.1, q.0) };
    match f {
        Form::Arrow => sharp(p, TIP, &ARROW, edge),
        Form::Classic => sharp(p, TIP, &CLASSIC, edge),
        Form::Dart => sharp(p, TIP, &DART, edge),
        Form::Corner => sharp(p, TIP, &CORNER, edge),
        Form::Pixel => pixel(p, k),
        Form::Pen => {
            let (out, fill) = sharp(p, PEN, &NIB, edge);
            // A line between the wood and the rest.
            let t = (p.0 - PEN.0 + p.1 - PEN.1) / std::f32::consts::SQRT_2;
            (out, fill.max(edge * 0.4 - (t - 9.0).abs()))
        }
        Form::Crosshair => around(line(long, (4.0, 0.0), (10.0, 0.0), 0.9).min((p.0 - 16.0).hypot(p.1 - 16.0) - 0.9)),
        Form::Target => around(ring(p, MID, 7.0, 0.95).min(line(long, (5.4, 0.0), (10.4, 0.0), 0.95)).min((p.0 - 16.0).hypot(p.1 - 16.0) - 1.3)),
        Form::Plus => around(line(long, (0.0, 0.0), (7.6, 0.0), 1.5)),
        Form::Diamond => {
            let d = shape(p, &[(16.0, 9.6), (22.4, 16.0), (16.0, 22.4), (9.6, 16.0)], 0.9);
            around(d)
        }
        Form::Ring => around(ring(p, MID, 6.8, 1.35)),
        Form::Dot => around((p.0 - 16.0).hypot(p.1 - 16.0) - 4.6),
    }
}

/// Two heads and a line, lying.
fn both(p: P) -> f32 {
    let q = ((p.0 - 16.0).abs(), p.1 - 16.0);
    let head = shape(q, &[(6.2, -2.7), (6.2, 2.7), (9.4, 0.0)], 0.8);
    head.min(line(q, (0.0, 0.0), (6.4, 0.0), 1.15))
}
fn ring(p: P, c: P, r: f32, thick: f32) -> f32 {
    ((p.0 - c.0).hypot(p.1 - c.1) - r).abs() - thick
}
/// How far a point is from the outline of what is drawn, and from what is inside of it.
fn far(k: Kind, form: Form, p: P, edge: f32, s: f32) -> (f32, f32) {
    let d = match k {
        Kind::Arrow | Kind::Working(_) => return formed(form, p, edge, s),
        Kind::Hand => {
            let fingers = [((13.2, 7.4), (13.2, 17.6), 1.75), ((16.7, 13.2), (16.7, 18.0), 1.7), ((20.0, 13.9), (20.0, 18.0), 1.65), ((23.1, 15.1), (23.1, 19.0), 1.5), ((9.0, 16.6), (12.9, 21.6), 1.7)];
            let palm = shape(p, &[(13.1, 16.4), (22.8, 16.4), (22.8, 20.2), (21.0, 23.6), (15.4, 23.6)], 1.8);
            fingers.iter().map(|f| line(p, f.0, f.1, f.2)).fold(palm, f32::min)
        }
        Kind::Text => {
            let q = ((p.0 - 16.0).abs(), (p.1 - 16.0).abs());
            line(q, (0.0, 0.0), (0.0, 6.5), 0.62).min(line(q, (0.0, 6.5), (2.1, 7.7), 0.62))
        }
        Kind::Size(n) => both(turn(p, MID, -(n as f32) * std::f32::consts::FRAC_PI_4)),
        Kind::Move => both(p).min(both((p.1, p.0))),
        Kind::Cross => line(p, (16.0, 7.6), (16.0, 24.4), 0.75).min(line(p, (7.6, 16.0), (24.4, 16.0), 0.75)),
        Kind::Up => shape(p, &[(16.0, 7.4), (12.0, 12.2), (20.0, 12.2)], 1.0).min(line(p, (16.0, 11.0), (16.0, 23.4), 1.3)),
        Kind::No => ring(p, MID, 7.6, 1.2).min(line(p, (10.9, 10.9), (21.1, 21.1), 1.2)),
        Kind::Busy(_) => ring(p, MID, 7.4, 1.8),
    };
    (d - edge, d)
}
pub fn hot(k: Kind, form: Form) -> P {
    match k {
        Kind::Arrow | Kind::Working(_) => form.tip().unwrap_or(MID),
        Kind::Hand => (13.2, 5.4),
        Kind::Up => (16.0, 6.2),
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
    let h = hot(k, paint.form);
    // There is no room for this one to turn as far as the others.
    let lean = if paint.form == Form::Corner { lean * 0.4 } else { lean };
    let tip = matches!(k, Kind::Arrow | Kind::Working(_)) && paint.form.tip().is_some();
    // The outline never gets thinner than a pixel that can be seen.
    let edge = if k == Kind::Text { 0.95 } else { EDGE }.max(1.0 / s);
    // In whole pixels: the point it has for Windows, and the column where the tip begins. At the right end of the screen
    // nothing of a pointer with a tip is left, so it can be moved out of the way.
    let at = |v: f32| ((v * s) as u32).min(size - 1);
    let hot = (at(h.0).saturating_sub(tip as u32), at(h.1));
    let from = if tip { hot.0 + 1 } else { 0 };
    let mut bgra = vec![0u8; (size * size * 4) as usize];
    let cover = |d: f32| (0.5 - d * s).clamp(0.0, 1.0);
    let back = |x: f32, y: f32| {
        let q = turn((x, y), h, -lean);
        (h.0 + (q.0 - h.0) / press, h.1 + (q.1 - h.1) / press)
    };
    let small: P = if tip { (22.6, 22.6) } else { (26.0, 26.0) };
    for (i, px) in bgra.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let (x, y) = (((i as u32 % size) as f32 + 0.5) / s, ((i as u32 / size) as f32 + 0.5) / s);
        let p = back(x, y);
        if (i as u32 % size) < from {
            continue;
        }
        let (rim, d) = far(k, paint.form, p, edge, s);
        let (rim, d) = (rim * press, d * press);
        // A soft shadow below, so it can be seen on any ground. It begins where the tip does.
        let below = far(k, paint.form, back(x - 0.25, y - 0.9), edge, s).0 * press;
        let near = if tip { ((x - from as f32 / s) / 1.6).clamp(0.0, 1.0) } else { 1.0 };
        let mut out = (Color::BLACK, 0.34 * near * (1.0 - below / 2.2).clamp(0.0, 1.0).powi(2));
        let mut over = |c: Color, a: f32| {
            let all = a + out.1 * (1.0 - a);
            if all > 0.0 {
                let mix = |n: f32, o: f32| (n * a + o * out.1 * (1.0 - a)) / all;
                out = (Color { r: mix(c.r, out.0.r), g: mix(c.g, out.0.g), b: mix(c.b, out.0.b), a: 1.0 }, all);
            }
        };
        over(paint.edge, cover(rim));
        over(paint.fill, cover(d));
        match k {
            Kind::Busy(at) => over(paint.mark, cover(ring(p, MID, 7.4, 1.8)) * lit(p, MID, at)),
            Kind::Working(at) => {
                let r = ring(p, small, 3.7, 1.15);
                over(paint.edge, cover(r - edge));
                over(paint.fill, cover(r));
                over(paint.mark, cover(r) * lit(p, small, at));
            }
            _ => {}
        }
        let b = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
        *px = [b(out.0.b), b(out.0.g), b(out.0.r), b(out.1)];
    }
    Picture { size, bgra, hot }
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
    const PAINT: Paint = Paint { fill: Color::WHITE, edge: Color::BLACK, mark: Color::BLACK, form: Form::Arrow };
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
                    let n = if matches!(k, Kind::Arrow | Kind::Working(_)) { 1 + size / 24 } else { 0 };
                    assert!(a(p.hot.0 + n, p.hot.1 + n) > 90, "{k:?} at {size}: {}", a(p.hot.0 + n, p.hot.1 + n));
                }
            }
        }
    }
    /// At the right end of the screen only what is left of its point can be seen, and that point.
    #[test]
    fn it_can_be_moved_out_of_sight() {
        for (form, _) in Form::ALL.into_iter().filter(|f| f.0.tip().is_some()) {
            for size in [24u32, 32, 40, 48, 64, 80, 96, 128, 224] {
                let p = draw(Kind::Arrow, size, &Paint { form, ..PAINT }, 0.0, 1.0);
                let a = |x: u32, y: u32| p.bgra[((y * size + x) * 4 + 3) as usize];
                assert!((0..size).all(|y| (0..=p.hot.0).all(|x| a(x, y) == 0)), "{form:?} at {size}");
                // And yet it begins right there.
                let first = (0..size).find(|x| (0..size).any(|y| a(*x, y) > 100)).unwrap();
                assert!(first - p.hot.0 <= 2 + size / 32, "{form:?} at {size}: {first} {:?}", p.hot);
            }
        }
    }
    #[test]
    fn every_form_fits_and_leaning_keeps_its_point() {
        for (form, _) in Form::ALL {
            let paint = Paint { form, ..PAINT };
            for size in [32u32, 48, 64, 96] {
                let still = draw(Kind::Arrow, size, &paint, 0.0, 1.0);
                for (lean, press) in [(0.0, 1.0), (-Sway::MOST, 0.8), (0.2, 1.0), (Sway::MOST, 0.8)] {
                    let p = draw(Kind::Arrow, size, &paint, lean, press);
                    assert_eq!(p.hot, still.hot);
                    let a = |x: u32, y: u32| p.bgra[((y * size + x) * 4 + 3) as usize];
                    let rim = (0..size).flat_map(|i| [(i, 0), (0, i), (i, size - 1), (size - 1, i)]).map(|(x, y)| a(x, y)).max().unwrap();
                    assert!(rim < 90, "{form:?} at {size}, {lean}: {rim}");
                }
            }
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
        let pink = Paint { fill: Color::parse("#F0488C").unwrap(), edge: Color::WHITE, mark: Color::WHITE, form: Form::Arrow };
        let dark = Paint { fill: Color::parse("#17181C").unwrap(), edge: Color::WHITE, mark: Color::parse("#F0488C").unwrap(), form: Form::Arrow };
        let light = Paint { fill: Color::WHITE, edge: Color::parse("#17181C").unwrap(), mark: Color::parse("#F0488C").unwrap(), form: Form::Arrow };
        let kinds = all();
        let mut out = vec![];
        for p in [light, dark, pink] {
            for size in [32, 48, 96] {
                for k in &kinds {
                    out.push(draw(*k, size, &p, 0.0, 1.0));
                }
            }
        }
        for p in [light, dark, pink] {
            for size in [48, 96, 160] {
                Form::ALL.iter().for_each(|f| out.push(draw(Kind::Arrow, size, &Paint { form: f.0, ..p }, 0.0, 1.0)));
                out.push(draw(Kind::Arrow, size, &p, 0.0, 1.0));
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
