//! Small effects around the pointer: something for a click, and a trail. Each is started once and then runs in the
//! compositor on its own; the pointer waits for none of it. Sizes are physical pixels.
use crate::glass::{span, ui_color};
use crate::{Gfx, Painter};
use smooth_shapes::{color::Color, rect, Rect};
use std::collections::HashMap;
use std::f32::consts::{PI, TAU};
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::UI::Composition::*;
use windows_numerics::{Vector2, Vector3};

/// The same as in the settings, in the same order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Burst {
    None,
    Ripple,
    Sparkle,
    Burst,
    Confetti,
    Pop,
    Hearts,
    Puff,
}
impl Burst {
    pub const ALL: [Burst; 8] = [Burst::None, Burst::Ripple, Burst::Sparkle, Burst::Burst, Burst::Confetti, Burst::Pop, Burst::Hearts, Burst::Puff];
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trail {
    None,
    Line,
    Comet,
    Sparkles,
    Bubbles,
}
impl Trail {
    pub const ALL: [Trail; 5] = [Trail::None, Trail::Line, Trail::Comet, Trail::Sparkles, Trail::Bubbles];
}

type P = (f32, f32);
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Shape {
    Dot,
    Bit,
    Star,
    Heart,
    Ring,
    Bubble,
    Soft,
}
/// As they are painted once, in units. They are made smaller from there, so they stay sharp.
const SIDE: f32 = 32.0;
const WIDE: f32 = 96.0;

pub fn star(r: Rect) -> Vec<P> {
    (0..32).map(|i| {
        let a = i as f32 / 32.0 * TAU;
        // Four points with sides that bend inwards.
        (r.cx() + a.cos().powi(3) * r.w / 2.0, r.cy() + a.sin().powi(3) * r.h / 2.0)
    }).collect()
}
pub fn heart(r: Rect) -> Vec<P> {
    (0..48).map(|i| {
        let t = i as f32 / 48.0 * TAU;
        let (x, y) = (16.0 * t.sin().powi(3), -(13.0 * t.cos() - 5.0 * (2.0 * t).cos() - 2.0 * (3.0 * t).cos() - (4.0 * t).cos()));
        (r.cx() + x / 34.0 * r.w, r.cy() + (y - 2.5) / 34.0 * r.h)
    }).collect()
}
fn paint(p: &Painter, s: Shape, col: Color) {
    let a = p.area();
    let r = a.inset(1.5, 1.5);
    match s {
        Shape::Dot => p.circle(a.cx(), a.cy(), r.w / 2.0, col),
        Shape::Bit => p.fill(rect(r.x, a.cy() - r.h * 0.3, r.w, r.h * 0.6), r.w * 0.14, col),
        Shape::Star => p.areas(&[star(r)], col),
        Shape::Heart => p.areas(&[heart(r)], col),
        Shape::Ring => p.stroke(r.inset(3.0, 3.0), r.w / 2.0, 3.6, col),
        Shape::Bubble => {
            p.circle(a.cx(), a.cy(), r.w / 2.0, col.alpha(col.a * 0.2));
            p.stroke(r.inset(0.7, 0.7), r.w / 2.0, 1.7, col);
            p.circle(a.cx() - r.w * 0.19, a.cy() - r.w * 0.19, r.w * 0.09, col);
        }
        Shape::Soft => {}
    }
}

/// How something goes from here to there: when it is where.
type Way<T> = Vec<(f32, T)>;
struct Bit {
    shape: Shape,
    size: f32,
    col: Color,
    way: Way<P>,
    grow: Way<f32>,
    fade: Way<f32>,
    turn: Way<f32>,
    after: f32,
    time: f32,
}

/// A number that looks like chance and is the same every time.
fn dice(n: &mut u32) -> f32 {
    *n = n.wrapping_mul(1664525).wrapping_add(1013904223);
    (*n >> 8) as f32 / (1 << 24) as f32
}
/// What one effect is made of, in units around the pointer.
fn bits(kind: Burst, colors: &[Color], n: &mut u32) -> Vec<Bit> {
    let mut v = vec![];
    let col = |i: usize| colors[i % colors.len().max(1)];
    let out = |a: f32, d: f32| (a.cos() * d, a.sin() * d);
    match kind {
        Burst::None => {}
        Burst::Ripple => {
            for (i, (after, size)) in [(0.0, 62.0), (0.09, 40.0)].into_iter().enumerate() {
                v.push(Bit { shape: Shape::Ring, size, col: col(i), way: vec![], grow: vec![(0.0, 0.12), (1.0, 1.0)], fade: vec![(0.0, 0.0), (0.12, 0.95), (0.5, 0.6), (1.0, 0.0)], turn: vec![], after, time: 0.52 });
            }
        }
        Burst::Confetti => {
            for i in 0..18 {
                let (a, d) = (-PI / 2.0 + (dice(n) - 0.5) * PI * 1.25, 26.0 + dice(n) * 46.0);
                let (x, y) = out(a, d);
                let fall = 30.0 + dice(n) * 34.0;
                let spin = (dice(n) - 0.5) * 720.0;
                v.push(Bit { shape: if i % 4 == 0 { Shape::Dot } else { Shape::Bit }, size: 6.0 + dice(n) * 4.0, col: col(i), way: vec![(0.0, (0.0, 0.0)), (0.34, (x * 0.86, y)), (1.0, (x * 1.12, y + fall))], grow: vec![(0.0, 0.3), (0.15, 1.0), (1.0, 0.8)], fade: vec![(0.0, 1.0), (0.62, 1.0), (1.0, 0.0)], turn: vec![(0.0, spin * 0.2), (1.0, spin)], after: 0.0, time: 0.85 + dice(n) * 0.25 });
            }
        }
        Burst::Sparkle => {
            for i in 0..7 {
                let a = i as f32 / 7.0 * TAU + dice(n) * 0.7;
                let (x, y) = out(a, 15.0 + dice(n) * 17.0);
                v.push(Bit { shape: Shape::Star, size: 11.0 + dice(n) * 9.0, col: col(i), way: vec![(0.0, (x * 0.45, y * 0.45)), (1.0, (x, y))], grow: vec![(0.0, 0.0), (0.38, 1.0), (1.0, 0.0)], fade: vec![], turn: vec![(0.0, -30.0), (1.0, 40.0)], after: dice(n) * 0.12, time: 0.56 });
            }
        }
        Burst::Burst => {
            for i in 0..10 {
                let a = i as f32 / 10.0 * TAU - PI / 2.0;
                let (p, q) = (out(a, 11.0), out(a, if i % 2 == 0 { 34.0 } else { 26.0 }));
                let deg = a.to_degrees();
                v.push(Bit { shape: Shape::Bit, size: 11.0, col: col(i), way: vec![(0.0, p), (1.0, q)], grow: vec![(0.0, 0.3), (0.35, 1.0), (1.0, 0.0)], fade: vec![], turn: vec![(0.0, deg), (1.0, deg)], after: 0.0, time: 0.42 });
            }
        }
        Burst::Pop => {
            for i in 0..8 {
                let (x, up) = ((dice(n) - 0.5) * 46.0, 26.0 + dice(n) * 40.0);
                v.push(Bit { shape: Shape::Bubble, size: 9.0 + dice(n) * 11.0, col: col(i), way: vec![(0.0, (x * 0.2, 4.0)), (0.5, (x + 5.0, -up * 0.6)), (1.0, (x - 3.0, -up))], grow: vec![(0.0, 0.2), (0.4, 0.9), (0.86, 1.0), (1.0, 1.35)], fade: vec![(0.0, 0.0), (0.12, 1.0), (0.84, 0.9), (1.0, 0.0)], turn: vec![], after: dice(n) * 0.14, time: 0.8 + dice(n) * 0.3 });
            }
        }
        Burst::Puff => {
            for i in 0..7 {
                let (x, y) = out(i as f32 / 7.0 * TAU + 0.4, 15.0 + dice(n) * 7.0);
                v.push(Bit { shape: Shape::Soft, size: 30.0 + dice(n) * 12.0, col: col(i).alpha(0.75), way: vec![(0.0, (x * 0.2, y * 0.2)), (0.5, (x * 0.85, y * 0.85)), (1.0, (x, y - 3.0))], grow: vec![(0.0, 0.5), (1.0, 1.25)], fade: vec![(0.0, 0.0), (0.12, 1.0), (0.45, 0.65), (1.0, 0.0)], turn: vec![], after: 0.0, time: 0.62 });
            }
        }
        Burst::Hearts => {
            for i in 0..5 {
                let (x, up) = ((i as f32 - 2.0) * 11.0 + (dice(n) - 0.5) * 8.0, 32.0 + dice(n) * 28.0);
                let lean = (dice(n) - 0.5) * 34.0;
                v.push(Bit { shape: Shape::Heart, size: 13.0 + dice(n) * 8.0, col: col(i), way: vec![(0.0, (x * 0.3, 0.0)), (0.5, (x + 4.0, -up * 0.62)), (1.0, (x, -up))], grow: vec![(0.0, 0.0), (0.22, 1.12), (0.34, 1.0), (1.0, 0.85)], fade: vec![(0.0, 1.0), (0.6, 1.0), (1.0, 0.0)], turn: vec![(0.0, 0.0), (1.0, lean)], after: i as f32 * 0.035, time: 0.95 });
            }
        }
    }
    v
}

/// How it looks somewhere on its way, for a picture that does not move.
pub fn still(p: &mut Painter, r: Rect, kind: Burst, colors: &[Color]) {
    let mut n = 7;
    // How far apart and how large the pieces are here, so that each can be told from the others.
    let (k, big) = match kind {
        Burst::Confetti => (0.46, 0.8),
        Burst::Sparkle => (0.78, 0.95),
        Burst::Hearts => (0.95, 0.72),
        Burst::Pop => (0.72, 0.8),
        _ => (0.8, 0.8),
    };
    let at = |v: &Way<f32>, t: f32, or: f32| along(v, t, |a, b, t| a + (b - a) * t).unwrap_or(or);
    for b in bits(kind, colors, &mut n) {
        let t = match kind {
            Burst::Ripple => 0.62,
            Burst::Confetti | Burst::Puff => 0.5,
            _ => 0.4,
        };
        let (x, y) = along(&b.way, t, |a: P, b: P, t| (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)).unwrap_or_default();
        let (g, a) = (at(&b.grow, t, 1.0), at(&b.fade, t, 1.0));
        let s = b.size * g * big;
        let q = rect(r.cx() + x * k - s / 2.0, r.cy() + y * k - s / 2.0, s, s);
        let col = b.col.alpha(b.col.a * a.min(1.0));
        let turn = at(&b.turn, t, 0.0).to_radians();
        let spin = |v: Vec<P>| -> Vec<P> { v.into_iter().map(|(x, y)| (q.cx() + (x - q.cx()) * turn.cos() - (y - q.cy()) * turn.sin(), q.cy() + (x - q.cx()) * turn.sin() + (y - q.cy()) * turn.cos())).collect() };
        match b.shape {
            Shape::Dot => p.circle(q.cx(), q.cy(), s / 2.0, col),
            Shape::Bit => p.areas(&[spin(vec![(q.x, q.cy() - s * 0.24), (q.right(), q.cy() - s * 0.24), (q.right(), q.cy() + s * 0.24), (q.x, q.cy() + s * 0.24)])], col),
            Shape::Star => p.areas(&[spin(star(q))], col),
            Shape::Heart => p.areas(&[spin(heart(q))], col),
            Shape::Ring => p.stroke(q, s / 2.0, 1.6, col),
            Shape::Bubble => {
                p.circle(q.cx(), q.cy(), s / 2.0, col.alpha(col.a * 0.2));
                p.stroke(q, s / 2.0, 1.0, col);
            }
            Shape::Soft => p.circle(q.cx(), q.cy(), s * 0.34, col.alpha(col.a * 0.5)),
        }
    }
}
fn along<T: Copy>(v: &Way<T>, t: f32, mix: impl Fn(T, T, f32) -> T) -> Option<T> {
    let next = v.iter().position(|k| k.0 >= t).unwrap_or(v.len().checked_sub(1)?);
    let (a, b) = (v[next.saturating_sub(1)], v[next]);
    Some(if b.0 > a.0 { mix(a.1, b.1, ((t - a.0) / (b.0 - a.0)).clamp(0.0, 1.0)) } else { b.1 })
}

/// How many pieces of a trail there are at a time. Once they are used up the oldest one is taken again.
const POOL: usize = 40;
pub struct Fx {
    gfx: Rc<Gfx>,
    pub visual: ContainerVisual,
    k: f32,
    brushes: HashMap<(Shape, u32), CompositionBrush>,
    generation: u64,
    running: Vec<(ContainerVisual, Instant)>,
    pool: Vec<SpriteVisual>,
    next: usize,
    last: Option<(P, Instant)>,
    /// How far it is since the last piece of a trail that is not a line.
    gone: f32,
    n: u32,
}
impl Fx {
    pub fn new(gfx: &Rc<Gfx>, k: f32) -> Result<Fx> {
        Ok(Fx { visual: gfx.compositor.CreateContainerVisual()?, gfx: gfx.clone(), k, brushes: HashMap::new(), generation: gfx.generation(), running: vec![], pool: vec![], next: 0, last: None, gone: 0.0, n: 77 })
    }
    fn brush(&mut self, s: Shape, col: Color) -> Result<CompositionBrush> {
        if self.generation != self.gfx.generation() {
            (self.generation, _) = (self.gfx.generation(), self.brushes.clear());
        }
        let c = ui_color(col);
        let key = (s, u32::from_le_bytes([c.R, c.G, c.B, c.A]));
        if let Some(b) = self.brushes.get(&key) {
            return Ok(b.clone());
        }
        let b: CompositionBrush = if s == Shape::Soft {
            crate::play::light(&self.gfx.compositor, col)?.cast()?
        } else {
            let l = self.gfx.layer()?;
            let side = if s == Shape::Ring { WIDE } else { SIDE };
            l.paint(side, side, self.k.max(1.0), |p| paint(p, s, col))?;
            l.stretch()?;
            l.brush().cast()?
        };
        if self.brushes.len() > 60 {
            self.brushes.clear();
        }
        self.brushes.insert(key, b.clone());
        Ok(b)
    }
    pub fn burst(&mut self, kind: Burst, at: P, colors: &[Color]) -> Result<()> {
        if kind == Burst::None || colors.is_empty() {
            return Ok(());
        }
        // Whoever clicks very fast gets no more than can be seen.
        if self.running.len() >= 12 {
            let (v, _) = self.running.remove(0);
            self.visual.Children()?.Remove(&v)?;
        }
        let c = self.gfx.compositor.clone();
        let all = c.CreateContainerVisual()?;
        all.SetOffset(Vector3 { X: at.0, Y: at.1, Z: 0.0 })?;
        let list = bits(kind, colors, &mut self.n);
        let longest = list.iter().map(|b| b.after + b.time).fold(0.0, f32::max);
        for b in list {
            let brush = self.brush(b.shape, b.col)?;
            let v = c.CreateSpriteVisual()?;
            self.play(&v, &brush, &b, (0.0, 0.0))?;
            all.Children()?.InsertAtTop(&v)?;
        }
        self.visual.Children()?.InsertAtTop(&all)?;
        self.running.push((all, Instant::now() + Duration::from_secs_f32(longest + 0.05)));
        Ok(())
    }
    fn play(&self, v: &SpriteVisual, brush: &CompositionBrush, b: &Bit, at: P) -> Result<()> {
        let c = &self.gfx.compositor;
        let (k, s) = (self.k, b.size * self.k);
        v.SetBrush(brush)?;
        v.SetSize(Vector2 { X: s, Y: s })?;
        v.SetCenterPoint(Vector3 { X: s / 2.0, Y: s / 2.0, Z: 0.0 })?;
        let place = |p: P| Vector3 { X: at.0 + p.0 * k - s / 2.0, Y: at.1 + p.1 * k - s / 2.0, Z: 0.0 };
        let ease = c.CreateCubicBezierEasingFunction(Vector2 { X: 0.2, Y: 0.7 }, Vector2 { X: 0.4, Y: 1.0 })?;
        let (time, after) = (span(Duration::from_secs_f32(b.time)), span(Duration::from_secs_f32(b.after)));
        let ready = |a: &KeyFrameAnimation| -> Result<()> {
            a.SetDuration(time)?;
            a.SetDelayTime(after)?;
            a.SetDelayBehavior(AnimationDelayBehavior::SetInitialValueBeforeDelay)
        };
        let threes = |name: &HSTRING, keys: Vec<(f32, Vector3)>| -> Result<()> {
            let a = c.CreateVector3KeyFrameAnimation()?;
            keys.iter().try_for_each(|(t, p)| a.InsertKeyFrameWithEasingFunction(*t, *p, &ease))?;
            ready(&a.cast()?)?;
            v.StartAnimation(name, &a)
        };
        let ones = |name: &HSTRING, keys: &Way<f32>| -> Result<()> {
            let a = c.CreateScalarKeyFrameAnimation()?;
            keys.iter().try_for_each(|(t, p)| a.InsertKeyFrame(*t, *p))?;
            ready(&a.cast()?)?;
            v.StartAnimation(name, &a)
        };
        if b.way.is_empty() {
            v.SetOffset(place((0.0, 0.0)))?;
        } else {
            threes(h!("Offset"), b.way.iter().map(|w| (w.0, place(w.1))).collect())?;
        }
        threes(h!("Scale"), b.grow.iter().map(|w| (w.0, Vector3 { X: w.1, Y: w.1, Z: 1.0 })).collect())?;
        if !b.fade.is_empty() {
            ones(h!("Opacity"), &b.fade)?;
        }
        if !b.turn.is_empty() {
            ones(h!("RotationAngleInDegrees"), &b.turn)?;
        }
        Ok(())
    }
    /// The pointer is there now.
    pub fn trail(&mut self, kind: Trail, at: P, colors: &[Color]) -> Result<()> {
        let was = self.last.replace((at, Instant::now()));
        let Some((from, _)) = was.filter(|w| w.1.elapsed() < Duration::from_millis(120)) else { return Ok(()) };
        let (dx, dy) = (at.0 - from.0, at.1 - from.1);
        let len = dx.hypot(dy);
        if kind == Trail::None || colors.is_empty() || len < 1.0 || len > 900.0 * self.k {
            return Ok(());
        }
        let col = colors[(self.next / 5) % colors.len()];
        if kind == Trail::Line || kind == Trail::Comet {
            // One piece from there to here, which gets thinner and goes.
            let wide = if kind == Trail::Line { 3.4 } else { 9.0 } * self.k;
            let v = self.piece()?;
            v.SetBrush(&self.brush(if kind == Trail::Line { Shape::Dot } else { Shape::Soft }, col)?)?;
            let c = &self.gfx.compositor;
            if kind == Trail::Line {
                v.SetBrush(&c.CreateColorBrushWithColor(ui_color(col))?)?;
            }
            v.SetSize(Vector2 { X: len + wide * 0.5, Y: wide })?;
            v.SetCenterPoint(Vector3 { X: wide * 0.25, Y: wide / 2.0, Z: 0.0 })?;
            v.SetOffset(Vector3 { X: from.0 - wide * 0.25, Y: from.1 - wide / 2.0, Z: 0.0 })?;
            v.SetRotationAngle(dy.atan2(dx))?;
            let thin = c.CreateVector3KeyFrameAnimation()?;
            thin.InsertKeyFrame(0.0, Vector3 { X: 1.0, Y: 1.0, Z: 1.0 })?;
            thin.InsertKeyFrame(1.0, Vector3 { X: 1.0, Y: 0.05, Z: 1.0 })?;
            thin.SetDuration(span(Duration::from_millis(300)))?;
            v.StartAnimation(h!("Scale"), &thin)?;
            let gone = c.CreateScalarKeyFrameAnimation()?;
            gone.InsertKeyFrame(0.0, 0.85)?;
            gone.InsertKeyFrame(1.0, 0.0)?;
            gone.SetDuration(span(Duration::from_millis(300)))?;
            return v.StartAnimation(h!("Opacity"), &gone);
        }
        // One now and then, wherever that is on the way.
        self.gone += len;
        let each = 20.0 * self.k;
        let mut most = 4;
        while self.gone >= each && most > 0 {
            (self.gone, most) = (self.gone - each, most - 1);
            let t = 1.0 - (self.gone / len).min(1.0);
            let p = (from.0 + dx * t, from.1 + dy * t);
            let (a, b, d) = (dice(&mut self.n), dice(&mut self.n), dice(&mut self.n));
            let side = ((a - 0.5) * 14.0, (b - 0.5) * 14.0);
            let col = colors[self.next % colors.len()];
            let bit = if kind == Trail::Bubbles {
                Bit { shape: Shape::Bubble, size: 6.0 + d * 8.0, col, way: vec![(0.0, side), (1.0, (side.0 + (a - 0.5) * 10.0, side.1 - 22.0 - d * 14.0))], grow: vec![(0.0, 0.3), (0.3, 1.0), (1.0, 1.15)], fade: vec![(0.0, 0.0), (0.15, 0.95), (0.7, 0.8), (1.0, 0.0)], turn: vec![], after: 0.0, time: 0.8 }
            } else {
                Bit { shape: Shape::Star, size: 7.0 + d * 8.0, col, way: vec![(0.0, side), (1.0, (side.0, side.1 + 10.0))], grow: vec![(0.0, 0.2), (0.25, 1.0), (1.0, 0.0)], fade: vec![(0.0, 1.0), (1.0, 1.0)], turn: vec![(0.0, a * 60.0), (1.0, a * 60.0 + 70.0)], after: 0.0, time: 0.6 }
            };
            let v = self.piece()?;
            let brush = self.brush(bit.shape, col)?;
            self.play(&v, &brush, &bit, p)?;
        }
        if most == 0 {
            self.gone = 0.0;
        }
        Ok(())
    }
    /// The next piece of the trail, with nothing left of what it was before.
    fn piece(&mut self) -> Result<SpriteVisual> {
        let i = self.next % POOL;
        self.next = self.next.wrapping_add(1);
        if let Some(v) = self.pool.get(i) {
            for n in [h!("Offset"), h!("Scale"), h!("Opacity"), h!("RotationAngleInDegrees")] {
                v.StopAnimation(n)?;
            }
            v.SetRotationAngle(0.0)?;
            return Ok(v.clone());
        }
        let v = self.gfx.compositor.CreateSpriteVisual()?;
        self.visual.Children()?.InsertAtBottom(&v)?;
        self.pool.push(v.clone());
        Ok(v)
    }
    /// Take away what is over, and say when there is something to take away again.
    pub fn tick(&mut self, now: Instant) -> Option<Instant> {
        let all = self.visual.Children().ok()?;
        self.running.retain(|(v, t)| *t > now || all.Remove(v).is_err());
        self.running.iter().map(|r| r.1).min()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn effects_end_where_nobody_sees_them() {
        let mut n = 1;
        for kind in Burst::ALL.into_iter().filter(|k| *k != Burst::None) {
            let all = bits(kind, &[Color::WHITE, Color::BLACK], &mut n);
            assert!(!all.is_empty() && all.len() <= 20);
            for b in all {
                let end = |v: &Way<f32>| v.last().is_some_and(|k| k.1 == 0.0);
                assert!(end(&b.fade) || end(&b.grow), "{kind:?} is just gone at its end");
                assert!(b.after + b.time < 1.3 && b.size > 2.0);
                for w in [&b.grow, &b.fade, &b.turn] {
                    assert!(w.is_empty() || w[0].0 == 0.0 && w[w.len() - 1].0 == 1.0 && w.is_sorted_by(|a, b| a.0 < b.0));
                }
            }
        }
        assert_eq!(along(&vec![(0.0, 1.0), (0.5, 3.0), (1.0, 0.0)], 0.25, |a, b, t| a + (b - a) * t), Some(2.0));
    }
}
