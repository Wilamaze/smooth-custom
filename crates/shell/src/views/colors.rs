//! Where somebody chooses the colours of a style: some to begin with, a wheel for each, and how cards and edges stand out.
use crate::state::*;
use crate::ui::*;
use smooth_compose::Bitmap;
use smooth_core::color::Color;
use smooth_core::config::{Colors, Config, Part, SavedTheme, THEMES_KEPT};
use smooth_core::design::THEMES;
use smooth_core::{rect, Rect};
use std::rc::Rc;

const CHIP: f32 = 62.0;
const WHEEL: f32 = 204.0;
const SLIDERS: f32 = 66.0;

fn columns(w: f32) -> usize {
    if w > 560.0 { 6 } else { 4 }
}
/// How high it all is, next to the preview of the panel.
pub fn height(st: &State, w: f32) -> f32 {
    let n = THEMES.len() + st.cfg.look.themes.len();
    n.div_ceil(columns(w)) as f32 * CHIP + 6.0 + 34.0 + 10.0 + WHEEL + 10.0 + SLIDERS
}

/// All hues around, from white in the middle to full at the edge.
fn wheel() -> Rc<Bitmap> {
    const N: u32 = 384;
    let mid = (N as f32 - 1.0) / 2.0;
    let mut px = Vec::with_capacity((N * N * 4) as usize);
    for y in 0..N {
        for x in 0..N {
            let (dx, dy) = (x as f32 - mid, y as f32 - mid);
            let c = Color::from_hsv(dy.atan2(dx).to_degrees(), (dx.hypot(dy) / mid).min(1.0), 1.0);
            px.extend([c.b, c.g, c.r, 1.0].map(|v| (v * 255.0).round() as u8));
        }
    }
    Bitmap::new(N, N, px)
}

type Edit = Rc<dyn Fn(&mut Config)>;
/// Put a theme on what is being looked at.
fn wear(at: Option<Part>, t: Colors, all: bool) -> Edit {
    Rc::new(move |c| {
        if at.is_none() && !t.accent.is_empty() {
            c.look.accent = t.accent.clone();
        }
        let m = c.look.colors_mut(at);
        let old = std::mem::replace(m, t.clone());
        if !all {
            // The ones to begin with are only about colours.
            (m.cards, m.edges, m.round, m.accent) = (old.cards, old.edges, old.round, old.accent);
        }
    })
}

pub fn page(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let (look, at) = (&st.cfg.look, st.part);
    let now = look.colors_of(at);
    let own = if at.is_some() { &now.accent } else { &look.accent };
    let same = |t: &Colors| (&t.back, &t.fade, &t.text) == (&now.back, &now.fade, &now.text);
    let kept = |t: &SavedTheme| same(&t.colors) && (t.colors.cards, t.colors.edges, t.colors.round) == (now.cards, now.edges, now.round) && (t.colors.accent.is_empty() || t.colors.accent == *own);
    let worn = look.themes.iter().position(kept);

    let first = THEMES.iter().map(|t| (t.0.to_string(), Colors { back: t.1.into(), fade: t.2.into(), text: t.3.into(), ..Default::default() }, false));
    let mut all = first.chain(look.themes.iter().map(|t| (t.name.clone(), t.colors.clone(), true))).enumerate().peekable();
    let design = at.map_or(look.design, |p| look.of(p));
    while all.peek().is_some() {
        for r in a.cut_top(CHIP).columns(columns(a.w), 6.0) {
            let Some((i, (name, t, saved))) = all.next() else { break };
            let on = if saved { worn == Some(i - THEMES.len()) } else { worn.is_none() && same(&t) };
            let r = rect(r.x, r.y, r.w, CHIP - 6.0);
            let p = st.palette(design, &t);
            let q = rect(r.x + 3.0, r.y + 3.0, r.w - 6.0, 32.0);
            ui.p.fill_gradient(q, 9.0, &[(0.0, p.tint.0.alpha(1.0)), (1.0, p.tint.1.alpha(1.0))], false);
            ui.p.stroke(q, 9.0, 1.0, c.rim);
            ui.p.circle(q.x + 13.0, q.cy(), 5.0, p.accent);
            ui.p.fill(rect(q.x + 24.0, q.cy() - 2.0, (q.w - 34.0).max(4.0), 4.0), 2.0, p.text);
            if on {
                ui.p.stroke(r.inset(0.5, 0.5), 12.0, 2.0, c.accent);
            }
            ui.center(&name, rect(r.x + 2.0, q.bottom() + 2.0, r.w - 4.0, 16.0), 11.0, if on { 600 } else { 400 }, if on { c.text } else { c.dim });
            ui.spot(r, &name, 12.0, Act::Set(wear(at, t, saved))).role = Role::Radio(on);
        }
    }
    a.cut_top(6.0);
    let mut r = a.cut_top(34.0);
    a.cut_top(10.0);
    if let Some(i) = worn {
        let label = format!("Delete \u{201c}{}\u{201d}", look.themes[i].name);
        let w = ui.p.measure(&label, 13.0, 600) + 32.0;
        ui.button(r.cut_right(w), None, &label, Kind::Normal, Act::Set(Rc::new(move |c| drop((i < c.look.themes.len()).then(|| c.look.themes.remove(i))))));
    } else if look.themes.len() < THEMES_KEPT {
        let label = "Keep these colours";
        let w = ui.p.measure(label, 13.0, 600) + 58.0;
        let t = Colors { accent: if Color::parse(own).is_some() { own.clone() } else { String::new() }, ..now.clone() };
        let keep = move |c: &mut Config| {
            let name = (1..).map(|n| format!("My theme {n}")).find(|n| !c.look.themes.iter().any(|t| t.name == *n)).unwrap_or_default();
            c.look.themes.push(SavedTheme { name, colors: t.clone() });
        };
        ui.button(r.cut_right(w), Some(g::ADD), label, Kind::Normal, Act::Set(Rc::new(keep)));
    }
    r.cut_right(10.0);
    ui.text("Begin with one of these, then change any colour below", r.inset(4.0, 0.0), 12.5, 400, c.dim);

    let card = a.cut_top(WHEEL);
    a.cut_top(10.0);
    ui.p.fill(card, 16.0, c.card);
    let mut b = card.inset(14.0, 14.0);
    let round = b.cut_left(WHEEL - 28.0);
    b.cut_left(18.0);
    let (color, set) = st.ink_color(st.ink);
    let (h, s, v) = st.hsv;
    let q = round.w / 2.0;
    ui.p.image(st.wheel.get_or_init(wheel), round, q, 1.0);
    ui.p.circle(round.cx(), round.cy(), q, Color::BLACK.alpha((1.0 - v) * 0.6));
    ui.p.ring(round.cx(), round.cy(), q - 0.5, 1.0, 1.0, c.rim, c.rim);
    let (dy, dx) = h.to_radians().sin_cos();
    let (x, y) = (round.cx() + dx * s * (q - 4.0), round.cy() + dy * s * (q - 4.0));
    ui.p.circle(x, y, 10.0, Color::BLACK.alpha(0.35));
    ui.p.circle(x, y, 9.0, Color::WHITE);
    ui.p.circle(x, y, 7.0, color);
    let spot = ui.spot(round, "Colour wheel", q, Act::Wheel);
    spot.glow = None;

    let kinds = [("Background", Ink::Back), ("Lower", Ink::Fade), ("Accent", Ink::Accent), ("Text", Ink::Text)];
    ui.segments(b.cut_top(34.0), &kinds.map(|(n, k)| (n.into(), k == st.ink, Act::Ink(k))));
    b.cut_top(12.0);
    ui.text("Brightness", b.cut_top(17.0).inset(2.0, 0.0), 12.0, 400, c.dim);
    b.cut_top(3.0);
    ui.slider(b.cut_top(28.0), v, None, "Brightness", Slide::Bright);
    b.cut_top(14.0);
    let mut line = b.cut_top(34.0);
    ui.p.fill(line.cut_left(34.0), 10.0, color);
    line.cut_left(8.0);
    let take = line.cut_right(34.0);
    ui.icon_button(take, g::PICKER, "Take a colour from the screen", Act::InkPick).tip = Some("Take a colour from the screen".into());
    line.cut_right(8.0);
    ui.field(line, Field::Hex, "#rrggbb", None, 13.0);
    b.cut_top(8.0);
    let mut last = b.cut_top(26.0);
    if set {
        let label = "Automatic";
        let w = ui.p.measure(label, 12.5, 600) + 24.0;
        ui.button(last.cut_right(w), None, label, Kind::Quiet, Act::InkClear);
    }
    let words = match (set, st.ink) {
        (true, _) => "",
        (_, Ink::Accent) if at.is_none() => "Follows the wallpaper",
        (_, Ink::Accent) => "The same as everywhere",
        (_, Ink::Fade) => "Follows the background",
        (_, Ink::Text) => "Fits the background",
        _ => "That of the style",
    };
    ui.text(words, last.inset(2.0, 0.0), 12.0, 400, c.faint);

    for (r, (name, v, slide)) in a.cut_top(SLIDERS).columns(3, 8.0).into_iter().zip([("Cards", now.cards, Slide::Cards), ("Edges", now.edges, Slide::Edges), ("Corners", now.round, Slide::Round)]) {
        ui.p.fill(r, 14.0, c.card);
        let mut q = r.inset(12.0, 9.0);
        ui.text(name, q.cut_top(17.0), 12.0, 400, c.dim);
        q.cut_top(3.0);
        ui.slider(q, v / Colors::MOST, None, name, slide);
    }
}
