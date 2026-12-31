//! The weather as something to look at: a sky with what moves in it, a sign, and words that come and go. Everything that
//! moves is a loop that the compositor plays by itself; this program does nothing while it runs.
use crate::glass::{fade, go, scale, span, ui_color};
use crate::parts::Frame;
use crate::play::light;
use crate::{Gfx, Painter, TextStyle};
use smooth_motion::Spring;
use smooth_shapes::color::{rgb, Color};
use smooth_shapes::{rect, Rect};
use std::rc::Rc;
use std::time::Duration;
use windows::core::*;
use windows::UI::Composition::*;
use windows_numerics::{Vector2, Vector3};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Air {
    Clear,
    Partly,
    Cloudy,
    Fog,
    Rain,
    Snow,
    Storm,
}
/// A line of text on it. `each`: its signs come in one after another.
#[derive(Clone, Debug, PartialEq)]
pub struct Word {
    pub key: &'static str,
    pub text: String,
    pub at: Rect,
    pub style: TextStyle,
    pub each: bool,
}
/// What is to be seen, in units of the interface.
#[derive(Clone, Debug, PartialEq)]
pub struct Card {
    pub r: Rect,
    pub round: f32,
    pub air: Air,
    pub day: bool,
    /// Its colours above and below, and that of the chosen day.
    pub ground: (Color, Color),
    pub pick: Color,
    pub icon: Rect,
    pub words: Vec<Word>,
    /// The day that is chosen.
    pub tab: Option<(Rect, f32)>,
}
/// How it moves.
#[derive(Clone, Copy, Debug)]
pub struct Play {
    pub follow: Option<Spring>,
    pub bounce: Option<Spring>,
    /// Nothing moves by itself.
    pub still: bool,
}

const SUN: Color = rgb(0xffd257);
const WHITE: Color = Color::WHITE;

/// Above and below. White can be read on all of them.
pub fn colors(a: Air, day: bool) -> (Color, Color) {
    let (x, y) = match (a, day) {
        (Air::Clear, true) => (0x1f6ed4, 0x5a9fe8),
        (Air::Clear, false) => (0x0b1330, 0x2b3a78),
        (Air::Partly, true) => (0x2f72bd, 0x6f9fce),
        (Air::Partly, false) => (0x121a35, 0x38456f),
        (Air::Cloudy, true) => (0x52657a, 0x7b8fa4),
        (Air::Cloudy, false) => (0x1c2433, 0x404c61),
        (Air::Fog, true) => (0x66727e, 0x8b98a4),
        (Air::Fog, false) => (0x252c36, 0x4b5561),
        (Air::Rain, true) => (0x3e5168, 0x64788f),
        (Air::Rain, false) => (0x182231, 0x37465b),
        (Air::Snow, true) => (0x5d7793, 0x8ba4bd),
        (Air::Snow, false) => (0x243147, 0x4c5e78),
        (Air::Storm, true) => (0x2c3448, 0x545d78),
        (Air::Storm, false) => (0x141826, 0x343a52),
    };
    (rgb(x), rgb(y))
}

type P = (f32, f32);
/// Where two circles meet, the point that lies higher.
fn meet(a: (f32, f32, f32), b: (f32, f32, f32)) -> P {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let d = dx.hypot(dy).max(1e-6);
    let along = (a.2 * a.2 - b.2 * b.2 + d * d) / (2.0 * d);
    let off = (a.2 * a.2 - along * along).max(0.0).sqrt();
    let (x, y) = (a.0 + dx * along / d, a.1 + dy * along / d);
    let (p, q) = ((x + dy * off / d, y - dx * off / d), (x - dy * off / d, y + dx * off / d));
    if p.1 < q.1 { p } else { q }
}
/// The outline of a cloud in a box from 0 to 1. It stands on a flat ground.
fn cloud() -> Vec<P> {
    let (a, b, c) = ((0.255, 0.635, 0.165), (0.475, 0.45, 0.235), (0.745, 0.60, 0.20));
    let arc = |c: (f32, f32, f32), from: P, to: P| {
        let of = |p: P| (p.1 - c.1).atan2(p.0 - c.0);
        let (s, mut e) = (of(from), of(to));
        // Always the way over the top.
        if e < s {
            e += std::f32::consts::TAU;
        }
        (0..=22).map(move |i| s + (e - s) * i as f32 / 22.0).map(move |t| (c.0 + c.2 * t.cos(), c.1 + c.2 * t.sin())).collect::<Vec<_>>()
    };
    let (ab, bc) = (meet(a, b), meet(b, c));
    let mut v = arc(a, (a.0, a.1 + a.2), ab);
    v.extend(arc(b, ab, bc));
    v.extend(arc(c, bc, (c.0, c.1 + c.2)));
    v
}
fn into(r: Rect, v: &[P]) -> Vec<P> {
    v.iter().map(|p| (r.x + p.0 * r.w, r.y + p.1 * r.h)).collect()
}
fn paint_cloud(p: &Painter, r: Rect, col: Color) {
    p.areas(&[into(r, &cloud())], col);
}
fn paint_rays(p: &Painter, r: Rect) {
    let (x, y, k) = (r.cx(), r.cy(), r.w.min(r.h));
    let all: Vec<_> = (0..8)
        .map(|i| {
            let (s, c) = (i as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
            vec![(x + c * k * 0.36, y + s * k * 0.36), (x + c * k * 0.45, y + s * k * 0.45)]
        })
        .collect();
    p.lines(&all, k * 0.075, SUN);
}
fn paint_disc(p: &Painter, r: Rect) {
    p.circle(r.cx(), r.cy(), r.w.min(r.h) * 0.235, SUN);
}
fn paint_moon(p: &Painter, r: Rect) {
    let k = r.w.min(r.h);
    let (big, small) = ((0.48f32, 0.52f32, 0.33f32), (0.64f32, 0.38f32, 0.27f32));
    // Along the outer side, then back along the inner one.
    let round = |c: (f32, f32, f32), n: usize| (0..n).map(move |i| i as f32 / n as f32 * std::f32::consts::TAU).map(move |t| (c.0 + c.2 * t.cos(), c.1 + c.2 * t.sin()));
    let outer: Vec<P> = round(big, 180).filter(|q| (q.0 - small.0).hypot(q.1 - small.1) >= small.2).collect();
    let inner: Vec<P> = round(small, 180).filter(|q| (q.0 - big.0).hypot(q.1 - big.1) <= big.2).collect();
    // Both begin somewhere; turn them so that each starts at its gap.
    let turn = |v: Vec<P>| {
        let at = (0..v.len()).max_by(|a, b| {
            let gap = |i: usize| (v[i].0 - v[(i + v.len() - 1) % v.len()].0).hypot(v[i].1 - v[(i + v.len() - 1) % v.len()].1);
            gap(*a).total_cmp(&gap(*b))
        });
        let mut v = v;
        v.rotate_left(at.unwrap_or(0));
        v
    };
    let mut v = turn(outer);
    v.extend(turn(inner).into_iter().rev());
    let r = r.center(k, k);
    p.areas(&[into(r, &v)], rgb(0xf3ecd2));
}
fn paint_drop(p: &Painter, r: Rect) {
    p.lines(&[vec![(r.x + r.w * 0.6, r.y + r.h * 0.2), (r.x + r.w * 0.4, r.y + r.h * 0.8)]], r.w * 0.32, rgb(0xbfe0ff));
}
fn paint_flake(p: &Painter, r: Rect) {
    let k = r.w.min(r.h) * 0.4;
    let all: Vec<_> = (0..3)
        .map(|i| {
            let (s, c) = (i as f32 * std::f32::consts::PI / 3.0 + 0.5).sin_cos();
            vec![(r.cx() - c * k, r.cy() - s * k), (r.cx() + c * k, r.cy() + s * k)]
        })
        .collect();
    p.lines(&all, r.w * 0.14, WHITE);
}
fn paint_bolt(p: &Painter, r: Rect) {
    p.areas(&[into(r, &[(0.62, 0.0), (0.18, 0.58), (0.46, 0.58), (0.36, 1.0), (0.84, 0.38), (0.54, 0.38)])], SUN);
}
fn paint_bar(p: &Painter, r: Rect) {
    p.fill(r, r.h / 2.0, WHITE.alpha(0.75));
}

/// A piece of the sign: where it is in its box, how it is painted, and how it moves.
#[derive(Clone, Copy)]
struct Piece {
    at: (f32, f32, f32, f32),
    paint: fn(&Painter, Rect),
    alpha: f32,
    moves: Moves,
}
#[derive(Clone, Copy, PartialEq)]
enum Moves {
    Not,
    /// Around itself, once in so many seconds.
    Turns(f32),
    /// To the side and back, by that part of the box, in so many seconds.
    Sways(f32, f32),
    /// Down and gone, beginning at that part of the time.
    Falls(f32),
    Rocks,
    Flashes,
    Breathes(f32),
}
fn white_cloud(p: &Painter, r: Rect) {
    paint_cloud(p, r, rgb(0xf6f9fd));
}
fn grey_cloud(p: &Painter, r: Rect) {
    paint_cloud(p, r, rgb(0xb9c7d6));
}
fn pieces(a: Air, day: bool) -> Vec<Piece> {
    let one = |at, paint, moves| Piece { at, paint, alpha: 1.0, moves };
    let low = |all: &mut Vec<Piece>, paint: fn(&Painter, Rect), k: f32| {
        for (i, x) in [0.25f32, 0.47, 0.69].into_iter().enumerate() {
            all.push(one((x, 0.70, k, k), paint, Moves::Falls([0.0, 0.42, 0.74][i])));
        }
    };
    let mut v = vec![];
    match (a, day) {
        (Air::Clear, true) => v.extend([one((0.0, 0.0, 1.0, 1.0), paint_rays, Moves::Turns(36.0)), one((0.0, 0.0, 1.0, 1.0), paint_disc, Moves::Not)]),
        (Air::Clear, false) => v.push(one((0.0, 0.0, 1.0, 1.0), paint_moon, Moves::Rocks)),
        (Air::Partly, true) => v.extend([one((0.36, 0.0, 0.64, 0.64), paint_rays, Moves::Turns(36.0)), one((0.36, 0.0, 0.64, 0.64), paint_disc, Moves::Not), one((0.0, 0.18, 0.92, 0.92), white_cloud, Moves::Sways(0.03, 7.0))]),
        (Air::Partly, false) => v.extend([one((0.42, 0.02, 0.52, 0.52), paint_moon, Moves::Rocks), one((0.0, 0.18, 0.92, 0.92), white_cloud, Moves::Sways(0.03, 7.0))]),
        (Air::Cloudy, _) => v.extend([one((0.32, -0.02, 0.72, 0.72), grey_cloud, Moves::Sways(-0.05, 8.0)), one((0.0, 0.14, 0.94, 0.94), white_cloud, Moves::Sways(0.03, 8.0))]),
        (Air::Fog, _) => v.extend([one((0.05, -0.06, 0.9, 0.9), white_cloud, Moves::Not), one((0.12, 0.72, 0.60, 0.075), paint_bar, Moves::Sways(0.08, 6.0)), one((0.30, 0.86, 0.56, 0.075), paint_bar, Moves::Sways(-0.08, 6.0))]),
        (Air::Rain, _) => {
            low(&mut v, paint_drop, 0.17);
            v.push(one((0.02, -0.06, 0.96, 0.96), white_cloud, Moves::Sways(0.02, 7.0)));
        }
        (Air::Snow, _) => {
            low(&mut v, paint_flake, 0.17);
            v.push(one((0.02, -0.06, 0.96, 0.96), white_cloud, Moves::Sways(0.02, 7.0)));
        }
        (Air::Storm, _) => v.extend([
            one((0.18, 0.70, 0.17, 0.17), paint_drop, Moves::Falls(0.1)),
            one((0.70, 0.70, 0.17, 0.17), paint_drop, Moves::Falls(0.6)),
            one((0.38, 0.56, 0.30, 0.42), paint_bolt, Moves::Flashes),
            one((0.02, -0.08, 0.96, 0.96), grey_cloud, Moves::Sways(0.02, 7.0)),
        ]),
    }
    v
}
fn within(r: Rect, at: (f32, f32, f32, f32)) -> Rect {
    rect(r.x + at.0 * r.w, r.y + at.1 * r.h, at.2 * r.w, at.3 * r.h)
}
/// The sign, at rest.
pub fn icon(p: &Painter, r: Rect, a: Air, day: bool) {
    for x in pieces(a, day) {
        (x.paint)(p, within(r, x.at));
    }
}

/// Numbers that look like chance and are always the same.
struct Dice(u32);
impl Dice {
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.0 >> 8) as f32 / (1u32 << 24) as f32
    }
    fn between(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.next()
    }
}
/// How far rain drifts to the side on its way down.
const SLANT: f32 = -0.2;

/// Everything at rest: for pictures of it, and where nothing may move.
pub fn draw(p: &mut Painter, c: &Card) {
    let (a, b) = c.ground;
    p.fill_gradient(c.r, c.round, &[(0.0, a), (1.0, b)], false);
    p.clip(c.r.inset(1.0, 1.0));
    let mut d = Dice(7);
    match c.air {
        Air::Rain | Air::Storm => {
            for _ in 0..24 {
                let (x, y, l) = (c.r.x + d.next() * c.r.w, c.r.y + d.next() * c.r.h, d.between(9.0, 19.0));
                p.lines(&[vec![(x, y), (x + SLANT * l, y + l)]], 1.2, WHITE.alpha(d.between(0.12, 0.34)));
            }
        }
        Air::Snow => (0..22).for_each(|_| p.circle(c.r.x + d.next() * c.r.w, c.r.y + d.next() * c.r.h, d.between(1.2, 2.6), WHITE.alpha(d.between(0.3, 0.75)))),
        Air::Clear if !c.day => (0..20).for_each(|_| p.circle(c.r.x + d.next() * c.r.w, c.r.y + d.next() * c.r.h * 0.7, d.between(0.6, 1.3), WHITE.alpha(d.between(0.3, 0.9)))),
        _ => {}
    }
    p.unclip();
    if let Some((r, q)) = c.tab {
        p.fill(r, q, c.pick);
    }
    icon(p, c.icon, c.air, c.day);
    for w in &c.words {
        p.text(&w.text, w.at, w.style);
    }
}

fn v3(x: f32, y: f32) -> Vector3 {
    Vector3 { X: x, Y: y, Z: 0.0 }
}
fn v2(x: f32, y: f32) -> Vector2 {
    Vector2 { X: x, Y: y }
}
fn secs(s: f32) -> Duration {
    Duration::from_secs_f32(s.max(0.05))
}
/// Again and again, from key to key at an even pace, or softly.
fn forever(v: &impl Interface, name: &HSTRING, keys: &[(f32, f32)], time: Duration, soft: bool) -> Result<()> {
    let v: Visual = v.cast()?;
    let c = v.Compositor()?;
    let a = c.CreateScalarKeyFrameAnimation()?;
    let even = c.CreateLinearEasingFunction()?;
    let calm = c.CreateCubicBezierEasingFunction(v2(0.4, 0.0), v2(0.6, 1.0))?;
    for (t, x) in keys {
        if soft {
            a.InsertKeyFrameWithEasingFunction(*t, *x, &calm)?;
        } else {
            a.InsertKeyFrameWithEasingFunction(*t, *x, &even)?;
        }
    }
    a.SetDuration(span(time))?;
    a.SetIterationBehavior(AnimationIterationBehavior::Forever)?;
    v.StartAnimation(name, &a)
}
/// The way from `from` to `to`, over and over. The first time it begins at `phase` of it.
fn travel(v: &impl Interface, from: P, to: P, phase: f32, time: Duration) -> Result<()> {
    let at = |t: f32| (from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t);
    let turn = (1.0 - phase).clamp(0.01, 0.99);
    for (name, pick) in [(h!("Offset.X"), (|p: P| p.0) as fn(P) -> f32), (h!("Offset.Y"), |p: P| p.1)] {
        if pick(from) != pick(to) {
            forever(v, name, &[(0.0, pick(at(phase))), (turn, pick(to)), (turn + 0.0005, pick(from)), (1.0, pick(at(phase)))], time, false)?;
        }
    }
    Ok(())
}

/// The moving picture of a `Card`. Its visual lies below what is painted on the page.
pub struct Scene {
    pub visual: ContainerVisual,
    ground: [CompositionColorGradientStop; 2],
    air: ContainerVisual,
    sign: ContainerVisual,
    text: ContainerVisual,
    words: Vec<(Word, ContainerVisual)>,
    tab: Option<Frame>,
    now: Card,
    k: f32,
    generation: u64,
}
/// Something on its way out: from where to take it, and after how long.
pub type Leaving = (ContainerVisual, Visual, Duration);

impl Scene {
    pub fn new(gfx: &Rc<Gfx>, card: &Card, k: f32, play: Play) -> Result<Scene> {
        let c = &gfx.compositor;
        let visual = c.CreateContainerVisual()?;
        let (w, h) = ((card.r.w * k).round(), (card.r.h * k).round());
        visual.SetOffset(v3((card.r.x * k).round(), (card.r.y * k).round()))?;
        visual.SetSize(v2(w, h))?;
        let geo = c.CreateRoundedRectangleGeometry()?;
        geo.SetSize(v2(w, h))?;
        let q = (card.round * k).min(w / 2.0).min(h / 2.0);
        geo.SetCornerRadius(v2(q, q))?;
        visual.SetClip(&c.CreateGeometricClipWithGeometry(&geo)?)?;
        let (a, b) = card.ground;
        let brush = c.CreateLinearGradientBrush()?;
        brush.SetStartPoint(v2(0.0, 0.0))?;
        brush.SetEndPoint(v2(0.0, 1.0))?;
        let ground = [c.CreateColorGradientStopWithOffsetAndColor(0.0, ui_color(a))?, c.CreateColorGradientStopWithOffsetAndColor(1.0, ui_color(b))?];
        ground.iter().try_for_each(|s| brush.ColorStops()?.Append(s))?;
        let base = c.CreateSpriteVisual()?;
        base.SetSize(v2(w, h))?;
        base.SetBrush(&brush)?;
        let kids = visual.Children()?;
        kids.InsertAtTop(&base)?;
        let (air, sign, text) = (Self::weather(gfx, card, k, play)?, Self::sign(gfx, card, k, play)?, c.CreateContainerVisual()?);
        kids.InsertAtTop(&air)?;
        kids.InsertAtTop(&sign)?;
        kids.InsertAtTop(&text)?;
        let mut s = Scene { visual, ground, air, sign, text, words: vec![], tab: None, now: card.clone(), k, generation: gfx.generation() };
        s.say(gfx, card, Play { follow: None, bounce: None, ..play })?;
        s.choose(gfx, card, None)?;
        Ok(s)
    }
    /// Another size, or a new device: then it takes a new one.
    pub fn fits(&self, gfx: &Gfx, card: &Card, k: f32) -> bool {
        (self.now.r, self.now.round, self.now.icon, self.now.pick, self.k, self.generation) == (card.r, card.round, card.icon, card.pick, k, gfx.generation())
    }
    /// From what it shows to that.
    pub fn show(&mut self, gfx: &Rc<Gfx>, card: &Card, play: Play) -> Result<Vec<Leaving>> {
        if self.now == *card {
            return Ok(vec![]);
        }
        let mut gone = vec![];
        if (self.now.air, self.now.day, self.now.ground) != (card.air, card.day, card.ground) {
            let time = if play.still { Duration::ZERO } else { Duration::from_millis(520) };
            let (a, b) = card.ground;
            for (s, to) in self.ground.iter().zip([a, b]) {
                if play.still {
                    s.SetColor(ui_color(to))?;
                    continue;
                }
                let x = gfx.compositor.CreateColorKeyFrameAnimation()?;
                x.InsertKeyFrame(1.0, ui_color(to))?;
                x.SetDuration(span(time))?;
                s.StartAnimation(h!("Color"), &x)?;
            }
            let kids = self.visual.Children()?;
            let (air, sign) = (Self::weather(gfx, card, self.k, play)?, Self::sign(gfx, card, self.k, play)?);
            kids.InsertAbove(&air, &self.air)?;
            kids.InsertAbove(&sign, &self.sign)?;
            fade(&air, Some(0.0), 1.0, time, Duration::ZERO)?;
            fade(&sign, Some(0.0), 1.0, time.mul_f32(0.35), time.mul_f32(0.12))?;
            scale(&sign, Some(0.45), 1.0, play.bounce, time.mul_f32(0.12))?;
            let (old, was) = (std::mem::replace(&mut self.air, air), std::mem::replace(&mut self.sign, sign));
            fade(&old, None, 0.0, time, Duration::ZERO)?;
            fade(&was, None, 0.0, time.mul_f32(0.3), Duration::ZERO)?;
            scale(&was, None, 0.6, play.bounce, Duration::ZERO)?;
            gone.push((self.visual.clone(), old.cast()?, time));
            gone.push((self.visual.clone(), was.cast()?, time));
        }
        gone.extend(self.say(gfx, card, play)?);
        self.choose(gfx, card, play.follow)?;
        self.now = card.clone();
        Ok(gone)
    }
    fn choose(&mut self, gfx: &Rc<Gfx>, card: &Card, on: Option<Spring>) -> Result<()> {
        let Some((r, q)) = card.tab else {
            return self.tab.take().map_or(Ok(()), |f| self.visual.Children()?.Remove(&f.visual));
        };
        if self.tab.is_none() {
            let area = (card.r.w * self.k, card.r.h * self.k);
            let f = Frame::new(gfx, area, 0.0, card.pick)?;
            self.visual.Children()?.InsertBelow(&f.visual, &self.text)?;
            self.tab = Some(f);
        }
        let k = self.k;
        let r = rect(((r.x - card.r.x) * k).round(), ((r.y - card.r.y) * k).round(), (r.w * k).round(), (r.h * k).round());
        self.tab.iter().try_for_each(|f| f.go(r, q * k, on, Duration::ZERO))
    }
    /// New words come up from below, the old ones go up.
    fn say(&mut self, gfx: &Rc<Gfx>, card: &Card, play: Play) -> Result<Vec<Leaving>> {
        let (k, kids, first) = (self.k, self.text.Children()?, self.words.is_empty());
        let time = if play.still || first { Duration::ZERO } else { Duration::from_millis(170) };
        let mut gone = vec![];
        let mut old = std::mem::take(&mut self.words);
        for w in &card.words {
            let was = old.iter().position(|o| o.0.key == w.key).map(|i| old.remove(i));
            let was = match was {
                Some(o) if o.0 == *w => {
                    self.words.push(o);
                    continue;
                }
                x => x,
            };
            let far = if w.each { 0.34 } else { 0.5 } * w.style.size * k;
            if let Some((_, v)) = was {
                if time.is_zero() {
                    kids.Remove(&v)?;
                } else {
                    fade(&v, None, 0.0, time.mul_f32(0.8), Duration::ZERO)?;
                    go(&v, h!("Offset.Y"), None, v.Offset()?.Y - far, play.follow, Duration::ZERO)?;
                    gone.push((self.text.clone(), v.cast()?, time));
                }
            }
            let host = gfx.compositor.CreateContainerVisual()?;
            host.SetOffset(v3(((w.at.x - card.r.x) * k).round(), ((w.at.y - card.r.y) * k).round()))?;
            let parts: Vec<(f32, String)> = if w.each {
                w.text.char_indices().map(|(i, s)| (gfx.shared.measure(&w.text[..i], w.style.size, w.style.weight, None).0, s.to_string())).collect()
            } else {
                vec![(0.0, w.text.clone())]
            };
            for (n, (x, s)) in parts.into_iter().enumerate() {
                let l = gfx.layer()?;
                let wide = if w.each { gfx.shared.measure(&s, w.style.size, w.style.weight, None).0 + 6.0 } else { w.at.w };
                l.paint(wide, w.at.h, k, |p| p.text(&s, p.area(), w.style))?;
                l.visual.SetOffset(v3((x * k).round(), 0.0))?;
                host.Children()?.InsertAtTop(&l.visual)?;
                if !time.is_zero() {
                    let after = Duration::from_millis(60 + if w.each { 38 * n as u64 } else { 0 });
                    fade(&l.visual, Some(0.0), 1.0, time, after)?;
                    go(&l.visual, h!("Offset.Y"), Some(far), 0.0, if w.each { play.bounce } else { play.follow }, after)?;
                }
            }
            kids.InsertAtTop(&host)?;
            self.words.push((w.clone(), host));
        }
        for (_, v) in old {
            kids.Remove(&v)?;
        }
        Ok(gone)
    }
    /// The sign, each piece of it moving on its own.
    fn sign(gfx: &Rc<Gfx>, card: &Card, k: f32, play: Play) -> Result<ContainerVisual> {
        let c = &gfx.compositor;
        let host = c.CreateContainerVisual()?;
        let r = card.icon.offset(-card.r.x, -card.r.y);
        host.SetCenterPoint(v3(r.cx() * k, r.cy() * k))?;
        for x in pieces(card.air, card.day) {
            let q = within(r, x.at);
            // Round line ends reach a little over it.
            let more = 2.0;
            let l = gfx.layer()?;
            l.paint(q.w + 2.0 * more, q.h + 2.0 * more, k, |p| (x.paint)(p, p.area().inset(more, more)))?;
            let v = &l.visual;
            let at = (((q.x - more) * k).round(), ((q.y - more) * k).round());
            v.SetOffset(v3(at.0, at.1))?;
            v.SetOpacity(x.alpha)?;
            v.SetCenterPoint(v3((q.w / 2.0 + more) * k, (q.h / 2.0 + more) * k))?;
            host.Children()?.InsertAtTop(v)?;
            if play.still {
                continue;
            }
            match x.moves {
                Moves::Not => {}
                Moves::Turns(s) => forever(v, h!("RotationAngleInDegrees"), &[(0.0, 0.0), (1.0, 360.0)], secs(s), false)?,
                Moves::Rocks => forever(v, h!("RotationAngleInDegrees"), &[(0.0, -7.0), (0.5, 7.0), (1.0, -7.0)], secs(7.0), true)?,
                Moves::Sways(by, s) => forever(v, h!("Offset.X"), &[(0.0, at.0), (0.25, at.0 + by * r.w * k), (0.75, at.0 - by * r.w * k), (1.0, at.0)], secs(s), true)?,
                Moves::Breathes(s) => {
                    for n in [h!("Scale.X"), h!("Scale.Y")] {
                        forever(v, n, &[(0.0, 1.0), (0.5, 1.12), (1.0, 1.0)], secs(s), true)?;
                    }
                }
                Moves::Falls(phase) => {
                    let (top, end, time) = (at.1 - 0.10 * r.h * k, at.1 + 0.26 * r.h * k, secs(1.25));
                    travel(v, (at.0, top), (at.0 + SLANT * (end - top), end), phase, time)?;
                    let turn = (1.0 - phase).clamp(0.03, 0.97);
                    // It comes out of the cloud and is gone before it starts again.
                    let seen = |t: f32| (t / 0.2).min((1.0 - t) / 0.35).clamp(0.0, 1.0);
                    let mut keys: Vec<(f32, f32)> = [0.0, 0.2, 0.65, 1.0].iter().map(|t| (((t - phase) + 1.0) % 1.0, seen(*t))).collect();
                    keys.extend([(0.0, seen(phase)), (1.0, seen(phase)), (turn - 0.0005, 0.0)]);
                    keys.sort_by(|a, b| a.0.total_cmp(&b.0));
                    keys.dedup_by(|a, b| (a.0 - b.0).abs() < 0.0002);
                    forever(v, h!("Opacity"), &keys, time, false)?;
                }
                Moves::Flashes => forever(v, h!("Opacity"), &FLASH.map(|(t, x)| (t, 0.55 + 0.45 * x)), secs(BOLT), false)?,
            }
        }
        Ok(host)
    }
    /// What is in the air: light, clouds, stars, rain, snow.
    fn weather(gfx: &Rc<Gfx>, card: &Card, k: f32, play: Play) -> Result<ContainerVisual> {
        let c = &gfx.compositor;
        let host = c.CreateContainerVisual()?;
        let kids = host.Children()?;
        let (w, h) = (card.r.w * k, card.r.h * k);
        let mut d = Dice(7);
        let glow = |at: P, size: P, col: Color| -> Result<SpriteVisual> {
            let v = c.CreateSpriteVisual()?;
            v.SetSize(v2(size.0, size.1))?;
            v.SetCenterPoint(v3(size.0 / 2.0, size.1 / 2.0))?;
            v.SetOffset(v3(at.0 - size.0 / 2.0, at.1 - size.1 / 2.0))?;
            v.SetBrush(&light(c, col)?)?;
            kids.InsertAtTop(&v)?;
            Ok(v)
        };
        let icon = card.icon.offset(-card.r.x, -card.r.y);
        if matches!(card.air, Air::Clear | Air::Partly) {
            let col = if card.day { rgb(0xffdf8c).alpha(0.42) } else { rgb(0xbfd0ff).alpha(0.22) };
            let s = icon.w * 2.6 * k;
            let sun = glow((icon.cx() * k, icon.cy() * k), (s, s), col)?;
            let low = glow((w * 0.96, h * 1.02), (w * 0.9, h * 0.9), col.alpha(col.a * 0.7))?;
            if !play.still {
                for (v, t) in [(&sun, 6.0), (&low, 9.0)] {
                    for n in [h!("Scale.X"), h!("Scale.Y")] {
                        forever(v, n, &[(0.0, 1.0), (0.5, 1.14), (1.0, 1.0)], secs(t), true)?;
                    }
                }
            }
        }
        if !matches!(card.air, Air::Clear) {
            let strong = if card.air == Air::Fog { 0.22 } else { 0.12 };
            for i in 0..4 {
                let (cw, ch) = (w * d.between(0.6, 0.95), h * d.between(0.34, 0.6));
                let y = h * d.between(0.05, 0.75);
                let v = glow((0.0, y), (cw, ch), WHITE.alpha(strong))?;
                let (from, to, phase) = ((-cw, y - ch / 2.0), (w, y - ch / 2.0), (i as f32 + 0.35) / 4.0);
                v.SetOffset(v3(from.0 + (to.0 - from.0) * phase, from.1))?;
                if !play.still {
                    travel(&v, from, to, phase, secs(d.between(34.0, 60.0)))?;
                }
            }
        }
        match card.air {
            Air::Rain | Air::Storm => {
                let brush = c.CreateLinearGradientBrush()?;
                brush.SetStartPoint(v2(0.0, 0.0))?;
                brush.SetEndPoint(v2(0.0, 1.0))?;
                for (t, a) in [(0.0, 0.0), (1.0, 0.75)] {
                    brush.ColorStops()?.Append(&c.CreateColorGradientStopWithOffsetAndColor(t, ui_color(WHITE.alpha(a)))?)?;
                }
                for _ in 0..if card.air == Air::Storm { 34 } else { 26 } {
                    // Nearer ones are longer, brighter and faster.
                    let near = d.next();
                    let long = (11.0 + 13.0 * near) * k;
                    let v = c.CreateSpriteVisual()?;
                    v.SetSize(v2((1.0 + 0.6 * near) * k, long))?;
                    v.SetBrush(&brush)?;
                    v.SetOpacity(0.25 + 0.45 * near)?;
                    v.SetRotationAngle(-SLANT.atan())?;
                    kids.InsertAtTop(&v)?;
                    let (x, down) = (d.between(0.0, w - SLANT * h), h + 2.0 * long);
                    let (from, to, phase) = ((x, -long), (x + SLANT * down, h + long), d.next());
                    v.SetOffset(v3(from.0 + (to.0 - from.0) * phase, from.1 + (to.1 - from.1) * phase))?;
                    if !play.still {
                        travel(&v, from, to, phase, secs(1.15 - 0.45 * near))?;
                    }
                }
            }
            Air::Snow => {
                let brush = light(c, WHITE)?;
                for _ in 0..26 {
                    let near = d.next();
                    let s = (4.0 + 5.0 * near) * k;
                    let v = c.CreateSpriteVisual()?;
                    v.SetSize(v2(s, s))?;
                    v.SetBrush(&brush)?;
                    v.SetOpacity(0.45 + 0.5 * near)?;
                    kids.InsertAtTop(&v)?;
                    let (x, phase) = (d.next() * w, d.next());
                    v.SetOffset(v3(x, -s + (h + 2.0 * s) * phase))?;
                    if !play.still {
                        travel(&v, (x, -s), (x, h + s), phase, secs(9.0 - 4.0 * near))?;
                        let by = d.between(4.0, 11.0) * k;
                        forever(&v, h!("Offset.X"), &[(0.0, x), (0.25, x + by), (0.75, x - by), (1.0, x)], secs(d.between(3.0, 5.0)), true)?;
                    }
                }
            }
            Air::Clear if !card.day => {
                let brush = light(c, WHITE)?;
                for _ in 0..20 {
                    let s = d.between(2.4, 5.0) * k;
                    let v = c.CreateSpriteVisual()?;
                    v.SetSize(v2(s, s))?;
                    v.SetBrush(&brush)?;
                    v.SetOffset(v3(d.next() * w, d.next() * h * 0.7))?;
                    kids.InsertAtTop(&v)?;
                    if !play.still {
                        let low = d.between(0.15, 0.5);
                        forever(&v, h!("Opacity"), &[(0.0, 1.0), (0.5, low), (1.0, 1.0)], secs(d.between(2.2, 5.0)), true)?;
                    }
                }
            }
            _ => {}
        }
        if card.air == Air::Storm && !play.still {
            let v = c.CreateSpriteVisual()?;
            v.SetSize(v2(w, h))?;
            v.SetBrush(&c.CreateColorBrushWithColor(ui_color(rgb(0xdfe6ff)))?)?;
            v.SetOpacity(0.0)?;
            kids.InsertAtTop(&v)?;
            forever(&v, h!("Opacity"), &FLASH.map(|(t, x)| (t, x * 0.26)), secs(BOLT), false)?;
        }
        Ok(host)
    }
}
/// Lightning: how bright at which part of the time.
const FLASH: [(f32, f32); 8] = [(0.0, 0.0), (0.60, 0.0), (0.612, 1.0), (0.64, 0.1), (0.655, 0.8), (0.72, 0.0), (0.99, 0.0), (1.0, 0.0)];
const BOLT: f32 = 5.5;

#[cfg(test)]
mod tests {
    use super::*;
    const ALL: [Air; 7] = [Air::Clear, Air::Partly, Air::Cloudy, Air::Fog, Air::Rain, Air::Snow, Air::Storm];
    #[test]
    fn white_can_be_read_on_every_sky() {
        let part = |v: f32| if v <= 0.03928 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
        for a in ALL {
            for day in [true, false] {
                let (top, _) = colors(a, day);
                let light = 0.2126 * part(top.r) + 0.7152 * part(top.g) + 0.0722 * part(top.b);
                assert!(1.05 / (light + 0.05) >= 4.2, "{a:?} {day}: {}", 1.05 / (light + 0.05));
            }
        }
    }
    #[test]
    fn a_cloud_is_one_shape_in_its_box() {
        let v = cloud();
        assert!(v.iter().all(|p| (0.0..=1.0).contains(&p.0) && (0.0..=1.0).contains(&p.1)));
        // No jump from one arc to the next, apart from the flat ground.
        assert!(v.windows(2).all(|w| (w[0].0 - w[1].0).hypot(w[0].1 - w[1].1) < 0.09), "{v:?}");
        assert!((v[0].1 - v[v.len() - 1].1).abs() < 0.002);
    }
}
