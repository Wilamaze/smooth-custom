//! Where the look of every panel is chosen, in the settings. What it shows is the real panel, only smaller.
use crate::render;
use crate::state::*;
use crate::ui::*;
use smooth_compose::Bitmap;
use smooth_core::color::Color;
use smooth_core::config::{Burst, Design, Island, Moment, MotionStyle, Part, Pointer, Tones};
use smooth_core::color::rgb;
use smooth_core::pointer::{draw as picture, Form, Kind as Shape, Paint};
use smooth_core::{rect, Rect};
use std::rc::Rc;

const TILE: f32 = 70.0;
const GAP: f32 = 8.0;
const STAGE: f32 = 4.0 * TILE + 3.0 * GAP;
pub const HEIGHT: f32 = STAGE + 10.0 + 22.0;

/// `None` is all of them together.
pub fn part(p: Option<Part>) -> (char, &'static str) {
    let Some(p) = p else { return (g::BRUSH, "All panels") };
    match p {
        Part::Bar => (g::SCREEN, "Bar"),
        Part::Quick => (g::VOLUME[2], "Quick Settings"),
        Part::Home => (g::HOME, "Home"),
        Part::Start => (g::APPS, "Start Menu"),
        Part::Weather => (g::SUN, "Weather"),
        Part::Switcher => (g::WINDOW, "App Switcher"),
        Part::Tools => (g::EDIT, "Notes and Tools"),
        Part::Widgets => (g::CPU, "Bar Widgets"),
        Part::Settings => (g::SETTINGS, "Settings and Menus"),
    }
}
/// Something that has this look, to be shown.
fn sample(st: &State, p: Option<Part>) -> Vec<What> {
    match p.unwrap_or(Part::Quick) {
        Part::Bar => vec![What::Island(Island::Status), What::Island(Island::Pill), What::Island(Island::Memory)],
        Part::Quick => vec![What::Quick(Quick::Main)],
        Part::Home => vec![What::Home],
        Part::Start => vec![What::Start],
        Part::Weather if st.weather.is_some() => vec![What::Weather],
        Part::Weather | Part::Tools => vec![What::Calc],
        Part::Switcher | Part::Widgets => vec![What::Widget(Island::Memory)],
        Part::Settings => vec![What::Settings(Page::General)],
    }
}

/// Draw it in that design, as large as it fits into `a`.
fn preview(ui: &mut Ui, a: Rect, p: Option<Part>, d: Design) {
    let (st, ctx) = (ui.st, ui.ctx);
    let old = st.trying.replace(Some((d, p)));
    let all = sample(st, p);
    let sizes: Vec<_> = all.iter().map(|w| super::size(st, ui.p.shared(), ctx, w)).collect();
    let (w, h) = (sizes.iter().map(|s| s.0).fold(1.0, f32::max), sizes.iter().map(|s| s.1 + 16.0).sum::<f32>() - 16.0);
    let k = (a.w / w).min(a.h / h).min(1.0);
    let mut y = a.cy() - h * k / 2.0;
    for (what, s) in all.iter().zip(sizes) {
        ui.p.scaled(a.cx() - s.0 * k / 2.0, y, k, s, |p| {
            let r = rect(0.0, 0.0, s.0, s.1);
            render::glass(p, st, r, super::radius(st, what, s), &st.paint(what));
            render::view(p, st, ctx, what, r);
        });
        y += (s.1 + 16.0) * k;
    }
    st.trying.set(old);
}

/// What a style is like at a glance: a drawing of how it lays things out.
fn glance(ui: &Ui, r: Rect, d: Design) {
    let (p, c) = (&*ui.p, ui.c);
    p.fill_gradient(r, 9.0, &[(0.0, c.tint.0.alpha(1.0)), (1.0, c.tint.1.alpha(1.0))], false);
    p.stroke(r.inset(0.5, 0.5), 9.0, 1.0, c.rim);
    let mut a = r.inset(7.0, 7.0);
    let soft = c.text.alpha(0.2);
    let bar = |r: Rect, q: f32, v: f32, col| {
        p.fill(r, q, soft);
        p.fill(rect(r.x, r.y, r.w * v, r.h), q, col);
    };
    match d {
        Design::Classic => {
            let mut low = a.cut_bottom(20.0);
            for (i, q) in a.cut_top(14.0).columns(2, 4.0).into_iter().enumerate() {
                p.fill(q, 4.5, if i == 0 { c.accent } else { soft });
            }
            bar(low.cut_top(8.0), 3.0, 0.7, c.text);
            low.cut_top(4.0);
            bar(low, 3.0, 0.5, c.text);
        }
        Design::Bubble => {
            for (i, q) in a.cut_top(17.0).columns(3, 3.0).into_iter().enumerate() {
                p.circle(q.cx(), q.cy(), 8.0, if i < 2 { c.accent } else { soft });
            }
            a.cut_top(5.0);
            bar(a.center(a.w, 12.0), 6.0, 0.66, c.accent);
        }
        Design::Equalizer => {
            let mut right = a.cut_right(a.w * 0.5);
            right.cut_left(5.0);
            for (i, q) in right.columns(2, 4.0).into_iter().enumerate() {
                for k in 0..6 {
                    let y = q.bottom() - (k as f32 + 1.0) * q.h / 6.0;
                    p.fill(rect(q.x, y + 1.0, q.w, q.h / 6.0 - 2.0), 1.0, if k < 5 - 2 * i { c.accent } else { soft });
                }
            }
            for i in 0..3 {
                p.fill(a.cut_top(a.h / (3 - i) as f32).inset(0.0, 1.5), 2.5, if i == 0 { c.accent } else { soft });
            }
        }
        Design::Gauges => {
            for (q, v) in a.columns(2, 4.0).into_iter().zip([0.8, 0.45]) {
                let (x, y, k) = (q.cx(), q.cy() + 2.0, q.w.min(q.h) / 2.0 - 1.5);
                p.arc(x, y, k, 3.6, 0.625, 1.375, soft);
                p.arc(x, y, k, 3.6, 0.625, 0.625 + 0.75 * v, c.accent);
            }
        }
        Design::Poster => {
            p.fill(a, 6.0, c.accent.mix(c.solid.alpha(1.0), 0.45));
            p.fill(rect(a.x, a.y, a.w * 0.72, a.h), 6.0, c.accent);
            ui.text("72", rect(a.x + 6.0, a.y, a.w, a.h), 25.0, 700, c.on_accent);
        }
        Design::List => {
            for i in 0..3 {
                let q = a.cut_top(a.h / (3 - i) as f32);
                p.fill(rect(q.x, q.cy() - 1.5, q.w * [0.5, 0.36, 0.44][i], 3.0), 1.5, c.text.alpha(0.6));
                p.circle(q.right() - 4.0, q.cy(), 3.4, if i < 2 { c.accent } else { soft });
                if i < 2 {
                    p.fill(rect(q.x, q.bottom() - 0.5, q.w, 1.0), 0.0, soft);
                }
            }
        }
        Design::Mosaic => {
            let k = (a.h - 2.0) / 2.0;
            let w = (a.w - 4.0) / 3.0;
            for (x, y, n, on) in [(0.0, 0.0, 2.0, true), (2.0, 0.0, 1.0, false), (0.0, 1.0, 1.0, false), (1.0, 1.0, 2.0, false)] {
                p.fill(rect(a.x + x * (w + 2.0), a.y + y * (k + 2.0), n * w + (n - 1.0) * 2.0, k), 0.0, if on { c.accent } else { soft });
            }
        }
        Design::Compact => {
            let a = a.center(a.w, 28.0);
            let mut a = a;
            for (i, q) in a.cut_top(12.0).columns(4, 3.0).into_iter().enumerate() {
                p.fill(q, 3.5, if i < 2 { c.accent } else { soft });
            }
            a.cut_top(6.0);
            bar(a.cut_top(3.0), 1.5, 0.6, c.accent);
            for q in a.cut_bottom(3.0).columns(6, 2.0) {
                p.circle(q.cx(), q.cy(), 1.6, c.text.alpha(0.6));
            }
        }
    }
}

/// The pointers in the colors somebody has chosen.
pub fn paint(st: &State, p: Pointer) -> Option<Paint> {
    let (ink, accent) = (Color::parse("#17181C")?, st.accent_now);
    let form = st.cfg.look.pointer_form;
    Some(match p {
        Pointer::Windows => return None,
        Pointer::White => Paint { fill: Color::WHITE, edge: ink, mark: accent, form },
        Pointer::Black => Paint { fill: ink, edge: Color::WHITE, mark: accent, form },
        Pointer::Accent => Paint { fill: accent, edge: Color::WHITE, mark: Color::WHITE, form },
        Pointer::Custom => {
            let fill = Color::parse(&st.cfg.look.pointer_color).unwrap_or(FILLS[0]);
            // Bright ones need a dark line around them.
            let edge = if fill.luminance() > 0.45 { ink } else { Color::WHITE };
            Paint { fill, edge, mark: edge, form }
        }
    })
}
/// Colours to start with. Any other can be had with the wheel for the accent.
const FILLS: [Color; 8] = [rgb(0xFF5C8A), rgb(0xFF7A45), rgb(0xFFC53D), rgb(0x5BD173), rgb(0x2EC4B6), rgb(0x4C9BFF), rgb(0x8B6CFF), rgb(0xE36BF2)];
pub fn pointer(st: &State) -> Option<smooth_platform::cursors::Set> {
    let l = &st.cfg.look;
    let calm = !st.look.animations || l.style == MotionStyle::Calm;
    paint(st, l.pointer).map(|paint| smooth_platform::cursors::Set { paint, size: l.pointer_size, sway: l.pointer_sway && !calm })
}
/// The colours of the effects around the pointer.
pub fn tones(st: &State) -> Vec<Color> {
    let a = st.accent_now;
    match st.cfg.look.effects.tones {
        Tones::Accent => vec![a, a.mix(Color::WHITE, 0.45), a, a.mix(Color::WHITE, 0.22)],
        Tones::Colorful => vec![FILLS[0], FILLS[2], FILLS[5], FILLS[3], FILLS[6], FILLS[1]],
        Tones::Pointer => vec![paint(st, st.cfg.look.pointer).map_or(Color::WHITE, |p| p.fill)],
    }
}
/// A pointer to look at. Working one out takes a moment, so each is only drawn once.
fn small(k: Shape, paint: Paint) -> Rc<Bitmap> {
    type Known = Vec<((Shape, Paint), Rc<Bitmap>)>;
    thread_local!(static KNOWN: std::cell::RefCell<Known> = const { std::cell::RefCell::new(vec![]) });
    KNOWN.with_borrow_mut(|all| {
        if let Some(b) = all.iter().find(|x| x.0 == (k, paint)) {
            return b.1.clone();
        }
        let mut d = picture(k, 96, &paint, 0.0, 1.0);
        d.bgra.as_chunks_mut::<4>().0.iter_mut().for_each(|v| (0..3).for_each(|i| v[i] = (v[i] as u32 * v[3] as u32 / 255) as u8));
        let b = Bitmap::new(96, 96, d.bgra);
        if all.len() > 120 {
            all.clear();
        }
        all.push(((k, paint), b.clone()));
        b
    })
}
/// Five sets to choose from, each with what it looks like.
pub const POINTERS: f32 = 92.0;
pub fn pointers(ui: &mut Ui, r: Rect) {
    if !ui.p.sees(r) {
        return;
    }
    let (st, c) = (ui.st, ui.c);
    let all = [("Windows", Pointer::Windows), ("White", Pointer::White), ("Black", Pointer::Black), ("Accent", Pointer::Accent), ("Custom", Pointer::Custom)];
    for ((name, p), cell) in all.into_iter().zip(r.columns(all.len(), 8.0)) {
        let mut a = cell;
        let q = ui.round() * 0.88;
        let foot = a.cut_bottom(24.0);
        let on = st.cfg.look.pointer == p;
        ui.plate(a, q, c.card);
        if on {
            ui.p.stroke(a.inset(1.0, 1.0), q - 1.0, 2.0, c.accent);
        }
        match paint(st, p) {
            Some(paint) => {
                for (k, x) in [(Shape::Arrow, -16.0), (Shape::Hand, 16.0)] {
                    ui.p.image(&small(k, paint), rect(a.cx() + x - 20.0, a.cy() - 20.0, 40.0, 40.0), 0.0, 1.0);
                }
            }
            None => ui.p.icon(g::MOUSE, a, 22.0, c.dim),
        }
        ui.center(name, foot.inset(0.0, 2.0), 12.5, if on { 600 } else { 400 }, if on { c.text } else { c.dim });
        let act = Act::Set(Rc::new(move |c| {
            c.look.pointer = p;
            if p == Pointer::Custom && c.look.pointer_color.is_empty() {
                c.look.pointer_color = FILLS[0].hex();
            }
        }));
        let s = ui.spot(cell, &format!("{name} pointer"), q, act);
        (s.role, s.glow) = (Role::Radio(on), None);
    }
}

/// One cell of a grid to choose from: a card with its name below what `draw` puts there.
fn tile(ui: &mut Ui, r: Rect, name: &str, on: bool, act: Act, draw: impl FnOnce(&mut Ui, Rect)) {
    let c = ui.c;
    let q = ui.small_round(r.h).min(14.0);
    ui.p.fill(r, q, if on { c.raised } else { c.well });
    if on {
        ui.p.stroke(r.inset(1.0, 1.0), q - 1.0, 2.0, c.accent);
    }
    let mut a = r;
    let foot = a.cut_bottom(24.0);
    draw(ui, a);
    ui.center(name, rect(foot.x, foot.y - 1.0, foot.w, 20.0), 11.5, if on { 600 } else { 400 }, if on { c.text } else { c.dim });
    let s = ui.spot(r, name, q, act);
    (s.role, s.glow) = (Role::Radio(on), Some(q));
}
fn grid(r: Rect, across: usize, n: usize, high: f32) -> Vec<Rect> {
    let mut a = r;
    (0..n.div_ceil(across)).flat_map(|_| { let row = a.cut_top(high); a.cut_top(GAP); row.columns(across, GAP) }).take(n).collect()
}
const CELL: f32 = 72.0;
/// The shapes, and the colours of a custom pointer.
pub const SHAPES: f32 = 2.0 * CELL + GAP + 2.0 * 14.0 + 22.0;
pub fn shapes(ui: &mut Ui, r: Rect) {
    if !ui.p.sees(r) {
        return;
    }
    let (st, c) = (ui.st, ui.c);
    ui.plate(r, ui.round() * 0.88, c.card);
    let mut a = r.inset(14.0, 12.0);
    ui.text("Shape", a.cut_top(22.0), 13.0, 600, c.text);
    a.cut_top(2.0);
    let look = &st.cfg.look;
    let paint = paint(st, look.pointer).or_else(|| paint(st, Pointer::White));
    for ((form, name), q) in Form::ALL.into_iter().zip(grid(a, 6, 12, CELL)) {
        let on = look.pointer != Pointer::Windows && look.pointer_form == form;
        // Choosing one says that it is not that of Windows any more.
        let act = Act::Set(Rc::new(move |c| {
            c.look.pointer_form = form;
            if c.look.pointer == Pointer::Windows {
                c.look.pointer = Pointer::White;
            }
        }));
        tile(ui, q, name, on, act, |ui, a| {
            let Some(p) = paint else { return };
            // Those with a tip have most of them below and to the right of it.
            let by = if (form as u8) < Form::Crosshair as u8 { 2.0 } else { 0.0 };
            ui.p.image(&small(Shape::Arrow, Paint { form, ..p }), rect(a.cx() - 23.0 + by, a.cy() - 20.0 + by, 46.0, 46.0), 0.0, 1.0);
        });
    }
}
pub fn fills(ui: &mut Ui, r: Rect) {
    let (st, c) = (ui.st, ui.c);
    let now = Color::parse(&st.cfg.look.pointer_color).unwrap_or(FILLS[0]).hex();
    for (col, q) in FILLS.into_iter().zip(r.columns(FILLS.len(), 6.0)) {
        let hex = col.hex();
        let b = q.center(24.0, 24.0);
        let on = hex == now;
        ui.p.circle(b.cx(), b.cy(), if on { 8.5 } else { 11.0 }, col);
        if on {
            ui.p.stroke(b.inset(0.8, 0.8), 11.2, 1.6, c.text);
        }
        let s = ui.spot(b, &hex.clone(), 12.0, Act::Set(Rc::new(move |c| (c.look.pointer, c.look.pointer_color) = (Pointer::Custom, hex.clone()))));
        s.role = Role::Radio(on);
    }
}
/// Which effect belongs to which moment.
pub const EFFECTS: f32 = 22.0 + 34.0 + 10.0 + 2.0 * CELL + GAP + 26.0;
pub fn effects(ui: &mut Ui, r: Rect) {
    if !ui.p.sees(r) {
        return;
    }
    let (st, c) = (ui.st, ui.c);
    ui.plate(r, ui.round() * 0.88, c.card);
    let mut a = r.inset(14.0, 12.0);
    ui.text("Click effects", a.cut_top(22.0), 13.0, 600, c.text);
    let mut fx = st.cfg.look.effects;
    let names = [("Click", Moment::Click), ("Double-click", Moment::Double), ("Right-click", Moment::Right), ("Scroll", Moment::Scroll), ("Hold", Moment::Hold)];
    ui.segments(a.cut_top(34.0), &names.map(|(n, m)| (n.to_string(), st.moment == m, Act::Moment(m))));
    // Which of them do something can be seen without going through them all.
    for ((_, m), q) in names.iter().zip(rect(r.x + 14.0, r.y + 34.0, r.w - 28.0, 34.0).inset(3.0, 3.0).columns(5, 3.0)) {
        if *fx.at(*m) != Burst::None {
            ui.p.circle(q.right() - 8.0, q.y + 7.0, 2.0, c.accent);
        }
    }
    a.cut_top(8.0);
    let now = *fx.at(st.moment);
    let colors = tones(st);
    let all = [("None", Burst::None), ("Ripple", Burst::Ripple), ("Sparkle", Burst::Sparkle), ("Burst", Burst::Burst), ("Confetti", Burst::Confetti), ("Bubbles", Burst::Pop), ("Hearts", Burst::Hearts), ("Puff", Burst::Puff)];
    for ((name, b), q) in all.into_iter().zip(grid(a, 4, 8, CELL)) {
        tile(ui, q, name, now == b, Act::Effect(b), |ui, a| {
            if b == Burst::None {
                ui.p.fill(rect(a.cx() - 7.0, a.cy() + 1.0, 14.0, 2.0), 1.0, c.faint);
            } else {
                let down = if b == Burst::Hearts { 24.0 } else if matches!(b, Burst::Pop | Burst::Confetti) { 14.0 } else { 3.0 };
                smooth_compose::fx::still(ui.p, rect(a.x, a.y + down, a.w, a.h), smooth_compose::fx::Burst::ALL[b as usize], &colors);
            }
        });
    }
}

pub fn page(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let look = &st.cfg.look;
    let at = st.part;
    let now = at.map_or(look.design, |p| look.of(p));
    let mut all = a.cut_top(STAGE);
    a.cut_top(10.0);
    let round = ui.round().min(16.0);
    // In a narrow window there is only room for the choice itself.
    if all.w > 520.0 {
        let stage = all.cut_left((all.w * 0.46).round());
        all.cut_left(10.0);
        ui.p.fill(stage, round, c.track);
        ui.p.clip(stage);
        if ui.p.sees(stage) {
            preview(ui, stage.inset(16.0, 16.0), at, now);
        }
        ui.p.unclip();
    }
    let mut designs = Design::ALL.iter();
    for _ in 0..4 {
        for r in all.cut_top(TILE).columns(2, GAP) {
            let Some(&d) = designs.next() else { break };
            let on = d == now;
            ui.p.fill(r, round, if on { c.raised } else { c.well });
            if on {
                ui.p.stroke(r.inset(1.0, 1.0), round, 2.0, c.accent);
            }
            let mut q = r.inset(8.0, 8.0);
            glance(ui, q.cut_left((q.w * 0.5).min(78.0).round()), d);
            q.cut_left(11.0);
            ui.text(d.name(), q, 13.0, if on { 600 } else { 400 }, c.text);
            let act = Act::Set(Rc::new(move |c| match at {
                Some(p) => c.look.give(p, d),
                None => c.look.everywhere(d),
            }));
            let s = ui.spot(r, d.name(), round, act);
            (s.role, s.detail) = (Role::Radio(on), d.about().into());
        }
        all.cut_top(GAP);
    }
    ui.text(now.about(), a.cut_top(22.0).inset(4.0, 0.0), 12.5, 400, c.dim);
}
