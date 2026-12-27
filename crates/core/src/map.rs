//! The map in the weather panel: the outlines around a town, and the forecast for a grid of points on it.
//!
//! The outlines are in the program (Natural Earth, public domain; `tools/map.py` makes the file), so nobody else hears
//! which map is looked at. The forecast for the grid comes from Open-Meteo like the rest of the weather.
use crate::color::{rgb, Color};
use crate::config::Layer;
use crate::feeds::Town;
use serde_json::Value;
use std::f64::consts::PI;

static DATA: &[u8] = include_bytes!("map.bin");
/// What the numbers in the file are multiplied with.
const STEP: f64 = 500.0;

/// How many points of the forecast there are across and down.
pub const COLS: usize = 12;
pub const ROWS: usize = 8;
/// Hours to look ahead.
pub const HOURS: usize = 24;
/// Kilometres from one side to the other, from near to far.
pub const ZOOMS: [f64; 5] = [160.0, 320.0, 640.0, 1300.0, 2600.0];

pub type Line = Vec<(f32, f32)>;

/// A piece of the world, seen from above. Mercator, so that shapes look as people know them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    /// The middle.
    pub lat: f64,
    pub lon: f64,
    /// The town, which is somewhere else once the map has been moved.
    pub home: (f64, f64),
    pub zoom: usize,
    pub w: f32,
    pub h: f32,
}

fn mercator(lat: f64) -> f64 {
    let a = lat.clamp(-84.0, 84.0) * PI / 180.0;
    (a.tan() + 1.0 / a.cos()).ln() * 180.0 / PI
}
fn latitude(y: f64) -> f64 {
    (y * PI / 180.0).sinh().atan() * 180.0 / PI
}
/// The shorter way round.
fn wrap(d: f64) -> f64 {
    (d + 180.0).rem_euclid(360.0) - 180.0
}

impl View {
    pub fn new(t: &Town, zoom: usize, w: f32, h: f32) -> View {
        let lat = t.lat.clamp(-80.0, 80.0);
        View { lat, lon: t.lon, home: (lat, t.lon), zoom: zoom.min(ZOOMS.len() - 1), w, h }
    }
    /// The same map with its middle somewhere else.
    pub fn middle(self, lat: f64, lon: f64) -> View {
        View { lat: lat.clamp(-78.0, 78.0), lon: wrap(lon), ..self }
    }
    /// After somebody has pulled it by so much.
    pub fn pulled(self, dx: f32, dy: f32) -> View {
        let (lat, lon) = self.place(self.w / 2.0 - dx, self.h / 2.0 - dy);
        self.middle(lat, lon)
    }
    /// How far to the right and down of the middle of `o` this one has its middle, in parts of the view.
    pub fn from(&self, o: &View) -> (f32, f32) {
        let k = self.scale();
        ((wrap(self.lon - o.lon) * k) as f32 / self.w, ((mercator(o.lat) - mercator(self.lat)) * k) as f32 / self.h)
    }
    /// Units of the interface for a degree of longitude. It goes by the town, so that nothing changes its size while the map is moved.
    fn scale(&self) -> f64 {
        let across = ZOOMS[self.zoom] / (111.32 * (self.home.0 * PI / 180.0).cos());
        self.w as f64 / across.min(150.0)
    }
    pub fn at(&self, lat: f64, lon: f64) -> (f32, f32) {
        let k = self.scale();
        ((self.w as f64 / 2.0 + wrap(lon - self.lon) * k) as f32, (self.h as f64 / 2.0 - (mercator(lat) - mercator(self.lat)) * k) as f32)
    }
    /// Latitude and longitude of a point.
    pub fn place(&self, x: f32, y: f32) -> (f64, f64) {
        let k = self.scale();
        (latitude(mercator(self.lat) - (y as f64 - self.h as f64 / 2.0) / k), wrap(self.lon + (x as f64 - self.w as f64 / 2.0) / k))
    }
    /// What to ask Open-Meteo: the town first, then the grid row by row, from edge to edge.
    pub fn address(&self) -> String {
        let mut p = vec![self.home];
        for j in 0..ROWS {
            p.extend((0..COLS).map(|i| self.place(self.w * i as f32 / (COLS - 1) as f32, self.h * j as f32 / (ROWS - 1) as f32)));
        }
        let list = |f: fn(&(f64, f64)) -> f64| p.iter().map(|x| format!("{:.2}", f(x))).collect::<Vec<_>>().join(",");
        format!(
            "https://api.open-meteo.com/v1/forecast?latitude={}&longitude={}&hourly=precipitation,temperature_2m,wind_speed_10m,wind_direction_10m&timezone=auto&timeformat=unixtime&forecast_hours={}",
            list(|x| x.0),
            list(|x| x.1),
            HOURS + 2
        )
    }
}

/// The outlines in a view, cut off at its rounded corners.
#[derive(Clone, Debug, Default)]
pub struct Base {
    pub land: Vec<Line>,
    pub lakes: Vec<Line>,
    pub coast: Vec<Line>,
    pub countries: Vec<Line>,
    pub states: Vec<Line>,
    /// The most important first.
    pub places: Vec<(&'static str, f32, f32)>,
}

struct Reader(&'static [u8]);
impl Reader {
    fn number(&mut self) -> Option<i64> {
        let (mut n, mut shift) = (0u64, 0);
        loop {
            let (b, rest) = self.0.split_first()?;
            self.0 = rest;
            n |= ((b & 127) as u64) << shift;
            shift += 7;
            if b & 128 == 0 || shift > 56 {
                return Some((n >> 1) as i64 ^ -((n & 1) as i64));
            }
        }
    }
    fn shape(&mut self, mut each: impl FnMut(i64, i64)) -> Option<()> {
        let (mut x, mut y) = (0, 0);
        for _ in 0..self.number()? {
            (x, y) = (x + self.number()?, y + self.number()?);
            each(x, y);
        }
        Some(())
    }
}

/// Where a shape is in the file, and between which numbers it lies.
struct Entry {
    at: usize,
    x: (i64, i64),
    y: (i64, i64),
}
/// Land, lakes, countries and states, and where the places begin. While the map is being moved there is no time to read
/// all of the file for every picture.
struct Index([Vec<Entry>; 4], usize);
impl Index {
    fn read() -> Option<Index> {
        let mut r = Reader(DATA);
        let at = |r: &Reader| DATA.len() - r.0.len();
        let mut all: [Vec<Entry>; 4] = Default::default();
        for v in &mut all {
            for _ in 0..r.number()? {
                let mut e = Entry { at: at(&r), x: (i64::MAX, i64::MIN), y: (i64::MAX, i64::MIN) };
                r.shape(|x, y| (e.x, e.y) = ((e.x.0.min(x), e.x.1.max(x)), (e.y.0.min(y), e.y.1.max(y))))?;
                v.push(e);
            }
        }
        Some(Index(all, at(&r)))
    }
    fn get() -> Option<&'static Index> {
        static INDEX: std::sync::OnceLock<Option<Index>> = std::sync::OnceLock::new();
        INDEX.get_or_init(Index::read).as_ref()
    }
}

/// The corners of a rounded box, clockwise on the screen.
fn frame(w: f32, h: f32, r: f32) -> Line {
    let mut v = vec![];
    for (cx, cy, from) in [(w - r, r, -90.0f32), (w - r, h - r, 0.0), (r, h - r, 90.0), (r, r, 180.0)] {
        v.extend((0..=6).map(|i| {
            let a = (from + 15.0 * i as f32).to_radians();
            (cx + r * a.cos(), cy + r * a.sin())
        }));
    }
    v.dedup();
    v
}
/// How far `p` is on the inner side of the edge from `a` to `b`, times its length.
fn side(a: (f32, f32), b: (f32, f32), p: (f32, f32)) -> f32 {
    (b.0 - a.0) * (p.1 - a.1) - (b.1 - a.1) * (p.0 - a.0)
}
fn between(p: (f32, f32), q: (f32, f32), t: f32) -> (f32, f32) {
    (p.0 + (q.0 - p.0) * t, p.1 + (q.1 - p.1) * t)
}
/// The part of an area inside a convex frame.
fn cut_area(p: &[(f32, f32)], frame: &[(f32, f32)]) -> Line {
    let mut out = p.to_vec();
    for i in 0..frame.len() {
        let (a, b) = (frame[i], frame[(i + 1) % frame.len()]);
        if out.iter().all(|p| side(a, b, *p) >= 0.0) {
            continue;
        }
        let old = std::mem::take(&mut out);
        for (k, q) in old.iter().enumerate() {
            let p = old[(k + old.len() - 1) % old.len()];
            let (s, t) = (side(a, b, p), side(a, b, *q));
            if (s >= 0.0) != (t >= 0.0) {
                out.push(between(p, *q, s / (s - t)));
            }
            if t >= 0.0 {
                out.push(*q);
            }
        }
    }
    out
}
/// The parts of a line inside a convex frame.
fn cut_line(p: &[(f32, f32)], frame: &[(f32, f32)], out: &mut Vec<Line>) {
    let mut now: Line = vec![];
    let mut done = |now: &mut Line| {
        let l = std::mem::take(now);
        out.extend((l.len() > 1).then_some(l));
    };
    for w in p.windows(2) {
        let (mut from, mut to) = (0.0f32, 1.0f32);
        for i in 0..frame.len() {
            let (a, b) = (frame[i], frame[(i + 1) % frame.len()]);
            let (s, t) = (side(a, b, w[0]), side(a, b, w[1]));
            match (s >= 0.0, t >= 0.0) {
                (true, true) => {}
                (true, false) => to = to.min(s / (s - t)),
                (false, true) => from = from.max(s / (s - t)),
                (false, false) => to = -1.0,
            }
        }
        if from >= to {
            done(&mut now);
            continue;
        }
        if from > 0.0 || now.is_empty() {
            done(&mut now);
            now.push(between(w[0], w[1], from));
        }
        now.push(between(w[0], w[1], to));
        if to < 1.0 {
            done(&mut now);
        }
    }
    done(&mut now);
}

impl Base {
    pub fn new(v: &View, radius: f32) -> Base {
        let mut b = Base::default();
        b.read(v, radius);
        b
    }
    fn read(&mut self, v: &View, radius: f32) -> Option<()> {
        let index = Index::get()?;
        let frame = frame(v.w, v.h, radius);
        let k = v.scale();
        let top = mercator(v.lat);
        // The shapes in the units of the view, when they touch it. The world is a strip here that goes on at both ends.
        let seen = |e: &Entry| -> Vec<Line> {
            let ((x0, x1), (y0, y1)) = (e.x, e.y);
            let y = |n: i64| (v.h as f64 / 2.0 - (mercator(n as f64 / STEP) - top) * k) as f32;
            if y(y0) < 0.0 || y(y1) > v.h {
                return vec![];
            }
            let mut p: Vec<(i64, i64)> = vec![];
            let mut out = vec![];
            for turn in [-360.0, 0.0, 360.0] {
                let x = |n: i64| (v.w as f64 / 2.0 + (n as f64 / STEP + turn - v.lon) * k) as f32;
                if x(x1) < 0.0 || x(x0) > v.w {
                    continue;
                }
                if p.is_empty() {
                    let _ = Reader(&DATA[e.at..]).shape(|x, y| p.push((x, y)));
                }
                // Points closer together than anybody can see only cost time.
                let mut l: Line = vec![];
                for (i, q) in p.iter().enumerate() {
                    let q = (x(q.0), y(q.1));
                    // A detour that lies all beside the map does not change what is on it.
                    if let [.., a, b] = &l[..] {
                        let beside = |f: fn((f32, f32), &View) -> bool| f(*a, v) && f(*b, v) && f(q, v);
                        if beside(|p, _| p.0 < 0.0) || beside(|p, v| p.0 > v.w) || beside(|p, _| p.1 < 0.0) || beside(|p, v| p.1 > v.h) {
                            l.pop();
                            l.push(q);
                            continue;
                        }
                    }
                    if i + 1 == p.len() || l.last().is_none_or(|o| (o.0 - q.0).abs() + (o.1 - q.1).abs() > 0.6) {
                        l.push(q);
                    }
                }
                out.push(l);
            }
            out
        };
        let [land, lakes, countries, states] = &index.0;
        for (all, into) in [(land, &mut self.land), (lakes, &mut self.lakes)] {
            for l in all.iter().flat_map(&seen) {
                let a = cut_area(&l, &frame);
                if a.len() > 2 {
                    into.push(a);
                    cut_line(&l, &frame, &mut self.coast);
                }
            }
        }
        for (all, into) in [(countries, &mut self.countries), (states, &mut self.states)] {
            for l in all.iter().flat_map(&seen) {
                cut_line(&l, &frame, into);
            }
        }
        let mut r = Reader(&DATA[index.1..]);
        for _ in 0..r.number()? {
            let (lon, lat, n) = (r.number()?, r.number()?, r.number()? as usize);
            let (name, rest) = r.0.split_at_checked(n)?;
            r.0 = rest;
            let (x, y) = v.at(lat as f64 / STEP, lon as f64 / STEP);
            if x > 8.0 && y > 8.0 && x < v.w - 8.0 && y < v.h - 8.0 {
                self.places.push((std::str::from_utf8(name).ok()?, x, y));
            }
        }
        Some(())
    }
}

/// The weather at one point in one hour: rain in mm, degrees Celsius, wind in km/h, and where that comes from.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Spot {
    pub rain: f32,
    pub temp: f32,
    pub wind: f32,
    pub from: f32,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Forecast {
    /// The first hour, in seconds by the clocks of the town.
    pub start: i64,
    /// By hour, and in there the town first and then the grid row by row.
    pub hours: Vec<Vec<Spot>>,
}

pub fn forecast(json: &str) -> Option<Forecast> {
    let v: Value = serde_json::from_str(json).ok()?;
    let all = v.as_array().filter(|a| a.len() == 1 + COLS * ROWS)?;
    let town = &all[0];
    let times = town["hourly"]["time"].as_array()?;
    let start = times.first()?.as_i64()?.checked_add(town["utc_offset_seconds"].as_i64()?).filter(|t| (0..1 << 36).contains(t))?;
    // Rain is what fell in the hour before, so the one that begins now is in the next line.
    let n = times.len().min(HOURS + 2).checked_sub(1).filter(|n| *n > 0)?;
    let num = |p: &Value, k: &str, i: usize| p["hourly"][k][i].as_f64().filter(|x| x.abs() < 1e5).map(|x| x as f32);
    num(town, "temperature_2m", 0)?;
    let mut hours: Vec<Vec<Spot>> = Vec::with_capacity(n);
    for h in 0..n {
        let spots = all.iter().enumerate().map(|(i, p)| {
            // What a model does not know for the last hours stays as it was.
            let old = hours.last().map_or(Spot::default(), |o| o[i]);
            Spot {
                rain: num(p, "precipitation", h + 1).unwrap_or(0.0).max(0.0),
                temp: num(p, "temperature_2m", h).unwrap_or(old.temp),
                wind: num(p, "wind_speed_10m", h).unwrap_or(old.wind).max(0.0),
                from: num(p, "wind_direction_10m", h).unwrap_or(old.from),
            }
        });
        let spots = spots.collect();
        hours.push(spots);
    }
    Some(Forecast { start, hours })
}

impl Spot {
    pub fn value(&self, l: Layer) -> f32 {
        match l {
            Layer::Rain => self.rain,
            Layer::Temperature => self.temp,
            Layer::Wind => self.wind,
        }
    }
    fn mix(self, o: Spot, t: f32) -> Spot {
        let m = |a: f32, b: f32| a + (b - a) * t;
        let turn = (o.from - self.from + 180.0).rem_euclid(360.0) - 180.0;
        Spot { rain: m(self.rain, o.rain), temp: m(self.temp, o.temp), wind: m(self.wind, o.wind), from: self.from + turn * t }
    }
}

/// Four numbers in a row, and a soft curve between the middle ones.
fn curve([a, b, c, d]: [f32; 4], t: f32) -> f32 {
    let y = b + 0.5 * t * (c - a + t * (2.0 * a - 5.0 * b + 4.0 * c - d + t * (3.0 * (b - c) + d - a)));
    // It must not make up weather that is higher or lower than all around.
    y.clamp(a.min(b).min(c).min(d), a.max(b).max(c).max(d))
}

impl Forecast {
    /// The last hour that can be shown.
    pub fn last(&self) -> f32 {
        (self.hours.len() - 1).min(HOURS) as f32
    }
    /// The town and the grid at some time between two hours.
    pub fn when(&self, hour: f32) -> Vec<Spot> {
        let h = hour.clamp(0.0, self.last());
        let (i, t) = (h as usize, h.fract());
        let next = &self.hours[(i + 1).min(self.hours.len() - 1)];
        self.hours[i].iter().zip(next).map(|(a, b)| a.mix(*b, t)).collect()
    }
    /// The most rain anywhere, at any time.
    pub fn wettest(&self) -> f32 {
        self.hours.iter().flatten().map(|s| s.rain).fold(0.0, f32::max)
    }
}

/// One number of the grid at a point of the view, 0–1 across and down. `now` is what `when` gave.
pub fn value(now: &[Spot], l: Layer, x: f32, y: f32) -> f32 {
    let split = |v: f32, n: usize| {
        let v = v.clamp(0.0, 1.0) * (n - 1) as f32;
        let i = (v as usize).min(n - 2);
        (i as isize, v - i as f32)
    };
    let ((i, t), (j, u)) = (split(x, COLS), split(y, ROWS));
    let at = |i: isize, j: isize| now[1 + j.clamp(0, ROWS as isize - 1) as usize * COLS + i.clamp(0, COLS as isize - 1) as usize].value(l);
    let row = |j: isize| curve([at(i - 1, j), at(i, j), at(i + 1, j), at(i + 2, j)], t);
    curve([row(j - 1), row(j), row(j + 1), row(j + 2)], u)
}

/// The colours of a layer and the numbers they stand for.
pub fn ramp(l: Layer) -> &'static [(f32, Color)] {
    const RAIN: &[(f32, Color)] = &[
        (0.05, rgb(0x8ad4ff).alpha(0.0)),
        (0.3, rgb(0x6cc3ff).alpha(0.5)),
        (1.0, rgb(0x3f8cff).alpha(0.72)),
        (2.5, rgb(0x3a5cf0).alpha(0.82)),
        (5.0, rgb(0x8a42ee).alpha(0.88)),
        (10.0, rgb(0xd83fd6).alpha(0.9)),
        (20.0, rgb(0xff4d6d).alpha(0.94)),
    ];
    const TEMP: &[(f32, Color)] = &[
        (-25.0, rgb(0x8f5fd0).alpha(0.62)),
        (-12.0, rgb(0x4a6be6).alpha(0.62)),
        (0.0, rgb(0x3fb2f2).alpha(0.62)),
        (10.0, rgb(0x4ccf94).alpha(0.62)),
        (20.0, rgb(0xf0d44c).alpha(0.62)),
        (30.0, rgb(0xf58a3a).alpha(0.66)),
        (40.0, rgb(0xe0373a).alpha(0.7)),
    ];
    const WIND: &[(f32, Color)] = &[
        (0.0, rgb(0x4a86c5).alpha(0.16)),
        (15.0, rgb(0x3fc0b4).alpha(0.45)),
        (30.0, rgb(0x7fd06a).alpha(0.58)),
        (50.0, rgb(0xefc94c).alpha(0.66)),
        (75.0, rgb(0xf08a3c).alpha(0.74)),
        (110.0, rgb(0xd8407a).alpha(0.84)),
    ];
    match l {
        Layer::Rain => RAIN,
        Layer::Temperature => TEMP,
        Layer::Wind => WIND,
    }
}
pub fn color(l: Layer, v: f32) -> Color {
    let r = ramp(l);
    match r.partition_point(|s| s.0 <= v) {
        0 => r[0].1,
        i if i == r.len() => r[i - 1].1,
        i => r[i - 1].1.mix(r[i].1, (v - r[i - 1].0) / (r[i].0 - r[i - 1].0)),
    }
}

/// The colours over the map as premultiplied BGRA. `off`: how far the map has been moved since the forecast came,
/// in parts of the view; there is nothing where it does not reach.
pub fn paint(now: &[Spot], l: Layer, w: usize, h: usize, off: (f32, f32)) -> Vec<u8> {
    let mut out = Vec::with_capacity(w * h * 4);
    let still = off == (0.0, 0.0);
    for y in 0..h {
        for x in 0..w {
            let (u, v) = (x as f32 / (w - 1) as f32 + off.0, y as f32 / (h - 1) as f32 + off.1);
            // Its end is a soft one.
            let reach = if still { 1.0 } else { (u.min(1.0 - u).min(v).min(1.0 - v) * 16.0).clamp(0.0, 1.0) };
            let c = if reach > 0.0 { color(l, value(now, l, u, v)) } else { Color::BLACK };
            let a = c.a * reach;
            let b = |v: f32| (v * a * 255.0).round() as u8;
            out.extend([b(c.b), b(c.g), b(c.r), (a * 255.0).round() as u8]);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    fn town(lat: f64, lon: f64) -> Town {
        Town { name: "T".into(), region: String::new(), lat, lon }
    }
    fn area(p: &Line) -> f32 {
        (0..p.len()).map(|i| (p[i], p[(i + 1) % p.len()])).map(|(a, b)| a.0 * b.1 - b.0 * a.1).sum::<f32>().abs() / 2.0
    }
    #[test]
    fn there_and_back() {
        for (lat, lon) in [(38.9, -77.0), (-33.9, 151.2), (64.1, -21.9), (-17.8, 179.9)] {
            for zoom in 0..ZOOMS.len() {
                let v = View::new(&town(lat, lon), zoom, 520.0, 320.0);
                assert_eq!(v.at(lat, lon), (260.0, 160.0));
                let (a, b) = v.place(30.0, 300.0);
                let (x, y) = v.at(a, b);
                assert!((x - 30.0).abs() < 0.01 && (y - 300.0).abs() < 0.01, "{x} {y}");
            }
        }
    }
    #[test]
    fn moves_with_the_pointer() {
        for (lat, lon) in [(38.9, -77.0), (-17.8, 179.9), (64.1, -21.9)] {
            for zoom in 0..ZOOMS.len() {
                let v = View::new(&town(lat, lon), zoom, 520.0, 320.0);
                let place = v.place(100.0, 200.0);
                let m = v.pulled(60.0, -45.0);
                let (x, y) = m.at(place.0, place.1);
                assert!((x - 160.0).abs() < 0.05 && (y - 155.0).abs() < 0.05, "{x} {y}");
                let off = m.from(&v);
                assert!((off.0 + 60.0 / 520.0).abs() < 1e-3 && (off.1 - 45.0 / 320.0).abs() < 1e-3, "{off:?}");
                assert_eq!(m.home, v.home);
                // It is still the town that the forecast begins with, whose clock counts.
                assert!(m.address().contains(&format!("latitude={lat:.2},")));
            }
        }
        // Nobody falls off the world.
        let mut v = View::new(&town(60.0, 170.0), 4, 520.0, 320.0);
        for _ in 0..40 {
            v = v.pulled(-300.0, 300.0);
        }
        assert!(v.lat <= 78.0 && v.lon.abs() <= 180.0);
    }
    #[test]
    fn old_weather_ends_where_nobody_knows_it() {
        let now = vec![Spot { temp: 20.0, ..Default::default() }; 1 + COLS * ROWS];
        let alpha = |off, i: usize| paint(&now, Layer::Temperature, 20, 10, off)[i * 4 + 3];
        assert!(alpha((0.0, 0.0), 19) > 100);
        assert!(alpha((0.5, 0.0), 5 * 20) > 100);
        assert_eq!(alpha((0.5, 0.0), 5 * 20 + 19), 0);
    }
    #[test]
    #[ignore]
    fn how_long_an_outline_takes() {
        for zoom in 0..ZOOMS.len() {
            let v = View::new(&town(38.9, -77.04), zoom, 524.0, 320.0);
            let t = std::time::Instant::now();
            for i in 0..20 {
                std::hint::black_box(Base::new(&v.pulled(i as f32, 0.0), 16.0));
            }
            println!("{zoom}: {:?}", t.elapsed() / 20);
            assert!(t.elapsed().as_millis() < 20 * 40);
        }
    }
    #[test]
    fn the_right_places_are_on_the_map() {
        let v = View::new(&town(38.9, -77.04), 1, 520.0, 320.0);
        let b = Base::new(&v, 16.0);
        let names: Vec<_> = b.places.iter().map(|p| p.0).collect();
        assert!(names.contains(&"Baltimore") && !names.contains(&"London"), "{names:?}");
        assert!(!b.land.is_empty() && !b.states.is_empty() && b.countries.is_empty());
        for l in b.land.iter().chain(&b.lakes).chain(&b.coast).chain(&b.states) {
            assert!(l.iter().all(|p| p.0 > -0.1 && p.1 > -0.1 && p.0 < 520.1 && p.1 < 320.1));
        }
        // All of the file can be read, wherever somebody is, also where the world is cut open.
        for (lat, lon) in [(0.0, 0.0), (-17.8, 179.9), (-17.8, -179.9), (80.0, 0.0), (-80.0, 100.0), (51.5, -0.1)] {
            for zoom in 0..ZOOMS.len() {
                assert_eq!(Base::default().read(&View::new(&town(lat, lon), zoom, 520.0, 320.0), 16.0), Some(()));
            }
        }
        // Far inland there is nothing but land.
        let b = Base::new(&View::new(&town(39.0, -99.0), 0, 520.0, 320.0), 16.0);
        let all: f32 = b.land.iter().map(area).sum();
        assert!((all - 520.0 * 320.0).abs() < 300.0, "{all}");
    }
    #[test]
    fn cuts_at_the_frame() {
        let f = [(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)];
        assert_eq!(area(&cut_area(&[(-5.0, -5.0), (5.0, -5.0), (5.0, 5.0), (-5.0, 5.0)], &f)), 25.0);
        assert!(cut_area(&[(20.0, 0.0), (30.0, 0.0), (30.0, 9.0)], &f).is_empty());
        let mut out = vec![];
        cut_line(&[(-5.0, 5.0), (5.0, 5.0), (15.0, 5.0), (15.0, 2.0), (5.0, 2.0)], &f, &mut out);
        assert_eq!(out, [vec![(0.0, 5.0), (5.0, 5.0), (10.0, 5.0)], vec![(10.0, 2.0), (5.0, 2.0)]]);
    }
    fn answer(n: usize) -> String {
        let hours = HOURS + 2;
        let one = |i: usize| {
            let list = |f: &dyn Fn(usize) -> String| (0..hours).map(f).collect::<Vec<_>>().join(",");
            format!(
                r#"{{"utc_offset_seconds":-18000,"hourly":{{"time":[{}],"precipitation":[{}],"temperature_2m":[{}],"wind_speed_10m":[{}],"wind_direction_10m":[{}]}}}}"#,
                list(&|h| (1_800_000_000 + h * 3600).to_string()),
                list(&|h| if h == 2 { "3.5".into() } else { "0".into() }),
                list(&|h| if h > 20 { "null".into() } else { (h + i).to_string() }),
                list(&|_| "10".into()),
                list(&|h| if h == 0 { "350".into() } else { "10".into() }),
            )
        };
        format!("[{}]", (0..n).map(one).collect::<Vec<_>>().join(","))
    }
    #[test]
    fn reads_the_grid() {
        let f = forecast(&answer(1 + COLS * ROWS)).unwrap();
        assert_eq!((f.start, f.hours.len(), f.last()), (1_800_000_000 - 18000, HOURS + 1, 24.0));
        // Rain that is reported at two has fallen since one.
        assert_eq!((f.hours[1][0].rain, f.hours[2][0].rain, f.wettest()), (3.5, 0.0, 3.5));
        assert_eq!((f.hours[20][3].temp, f.hours[24][3].temp), (23.0, 23.0));
        let half = f.when(0.5);
        assert_eq!((half[0].temp, half[0].rain, half[0].from), (0.5, 1.75, 360.0));
        assert_eq!(f.when(99.0).len(), 1 + COLS * ROWS);
        assert_eq!(value(&f.when(0.0), Layer::Temperature, 0.0, 0.0), 1.0);
        assert_eq!(value(&f.when(0.0), Layer::Temperature, 1.0, 1.0), (COLS * ROWS) as f32);
        assert_eq!(paint(&f.when(1.0), Layer::Rain, 40, 30, (0.0, 0.0)).len(), 4800);
        // Numbers that cannot be are left out.
        let odd = forecast(&answer(1 + COLS * ROWS).replace("[3,4,", "[3,1e300,")).unwrap();
        assert_eq!(odd.hours[1][3].temp, 3.0);
        for bad in ["", "{}", "[]", r#"{"error":true,"reason":"x"}"#, &answer(3)] {
            assert_eq!(forecast(bad), None);
        }
    }
    #[test]
    fn asks_for_the_town_and_the_grid() {
        let u = View::new(&town(38.9, -77.04), 1, 520.0, 320.0).address();
        assert!(u.starts_with("https://api.open-meteo.com/v1/forecast?latitude=38.90,"));
        assert_eq!(u.matches(',').count(), 2 * COLS * ROWS + 3);
        assert!(u.len() < 2048, "{}", u.len());
    }
    #[test]
    fn colours_follow_the_numbers() {
        for l in [Layer::Rain, Layer::Temperature, Layer::Wind] {
            assert!(ramp(l).windows(2).all(|w| w[0].0 < w[1].0));
            assert_eq!(color(l, -1000.0), ramp(l)[0].1);
            assert_eq!(color(l, 1000.0), ramp(l).last().unwrap().1);
        }
        assert_eq!(color(Layer::Rain, 0.0).a, 0.0);
    }
}
