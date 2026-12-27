//! Where somebody chooses the colours: some to begin with, one's own next to them, and a wheel that comes only when it is
//! needed.
use crate::state::*;
use crate::ui::*;
use smooth_compose::Bitmap;
use smooth_core::color::Color;
use smooth_core::config::{Colors, THEMES_KEPT};
use smooth_core::design::PRESETS;
use smooth_core::{rect, Rect};
use std::rc::Rc;

const TILE: f32 = 76.0;
/// The name below it.
const NAME: f32 = 23.0;
const GAP: f32 = 8.0;
const WHEEL: f32 = 176.0;
const PAD: f32 = 16.0;

const COLUMNS: usize = 4;
/// How high the themes are.
pub fn height(st: &State) -> f32 {
    let themes = st.cfg.look.themes.len();
    // Only for everything together there is one that follows Windows.
    let n = PRESETS.len() + themes + (themes < THEMES_KEPT) as usize + st.part.is_none() as usize;
    n.div_ceil(COLUMNS) as f32 * (TILE + GAP) - GAP + 3.0
}
/// How high the wheel is with everything that goes with it.
pub fn mixer_height(m: Mix) -> f32 {
    WHEEL + 2.0 * PAD + if matches!(m, Mix::Theme(_)) { 46.0 } else { 0.0 }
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

/// The frame around one, its name, and what a click does.
fn cell(ui: &mut Ui, r: Rect, name: &str, on: bool, act: Act) {
    let c = ui.c;
    let q = rect(r.x, r.y, r.w, TILE - NAME);
    let round = ui.round().clamp(0.0, 14.0);
    if on {
        ui.p.stroke(rect(q.x - 2.0, q.y - 2.0, q.w + 4.0, q.h + 4.0), round + 2.0, 2.0, c.accent);
    }
    ui.center(name, rect(r.x, q.bottom() + 5.0, r.w, 17.0), 12.0, if on { 600 } else { 400 }, if on { c.text } else { c.dim });
    let s = ui.spot(rect(r.x, r.y, r.w, TILE), name, round, act);
    s.role = Role::Radio(on);
    s.lit = Some(q);
}
/// Some colours as a small panel: its background, a line of text, and a button in the accent.
fn picture(ui: &Ui, q: Rect, t: &Colors, dark: bool) {
    let (st, c) = (ui.st, ui.c);
    let round = ui.round().clamp(0.0, 14.0);
    let accent = Color::parse(&t.accent).or(Color::parse(&st.cfg.look.accent_of(st.part))).unwrap_or(st.accent_now);
    let p = Colors { accent: String::new(), clear: false, glow: false, ..t.clone() }.on(dark, accent, 0.62);
    ui.p.fill_gradient(q, round, &[(0.0, p.tint.0.alpha(1.0)), (1.0, p.tint.1.alpha(1.0))], false);
    ui.p.stroke(q.inset(0.5, 0.5), round, 1.0, c.rim);
    let a = q.inset(12.0, 12.0);
    ui.p.fill(rect(a.x, a.y + 1.0, a.w * 0.5, 4.0), 2.0, p.text.alpha(0.85));
    ui.p.fill(rect(a.x, a.y + 9.0, a.w * 0.32, 4.0), 2.0, p.text.alpha(0.35));
    let w = (a.w * 0.36).min(34.0);
    ui.p.fill(rect(a.right() - w, a.bottom() - 11.0, w, 11.0), ui.round().min(5.5), p.accent);
}

/// The themes. The last place is for a new one.
pub fn page(ui: &mut Ui, a: Rect) {
    let (st, c) = (ui.st, ui.c);
    // Room for the frame around the chosen one, which would be cut off at the edge.
    let mut a = rect(a.x + 3.0, a.y + 3.0, a.w - 6.0, a.h - 3.0);
    let (look, at) = (&st.cfg.look, st.part);
    let (follows, worn) = (at.is_none() && look.follows(), look.theme(at));
    let now = look.preset(at, st.dark).filter(|_| worn.is_none() && !follows);
    let mut cells = vec![];
    while a.h > TILE / 2.0 {
        cells.extend(a.cut_top(TILE).columns(COLUMNS, GAP + 4.0));
        a.cut_top(GAP);
    }
    let mut cells = cells.into_iter();
    let shown = |r: Rect| rect(r.x, r.y, r.w, TILE - NAME);
    let preset = |i: usize| Colors { back: PRESETS[i].back.into(), fade: PRESETS[i].fade.into(), accent: PRESETS[i].accent.into(), ..Default::default() };
    if at.is_none() {
        let Some(r) = cells.next() else { return };
        for (i, q) in shown(r).columns(2, 3.0).into_iter().enumerate() {
            picture(ui, q, &preset(i), i == 0);
        }
        cell(ui, r, "Same as Windows", follows, Act::Set(Rc::new(|c| c.look.follow(true, true))));
    }
    for (i, p) in PRESETS.iter().enumerate() {
        let Some(r) = cells.next() else { return };
        picture(ui, shown(r), &preset(i), i != 1);
        cell(ui, r, p.name, now == Some(i), Act::Preset(i));
    }
    for (i, t) in look.themes.iter().enumerate() {
        let Some(r) = cells.next() else { return };
        let on = worn == Some(i);
        picture(ui, shown(r), &t.colors, st.dark);
        cell(ui, r, &t.name, on, Act::Theme(i));
        let b = rect(r.right() - 26.0, r.y + 5.0, 21.0, 21.0);
        ui.p.circle(b.cx(), b.cy(), 10.5, c.solid.alpha(0.75));
        ui.p.icon(g::CLOSE, b, 8.5, c.text);
        ui.spot(b, &format!("Delete {}", t.name), 10.5, Act::ThemeDelete(i)).tip = Some("Delete".into());
        if on {
            let b = rect(r.right() - 50.0, r.y + 5.0, 21.0, 21.0);
            ui.p.circle(b.cx(), b.cy(), 10.5, c.solid.alpha(0.75));
            ui.p.icon(g::EDIT, b, 10.5, c.text);
            let open = st.mix == Some(Mix::Theme(i));
            let s = ui.spot(b, "Change this theme", 11.0, Act::Mix((!open).then_some(Mix::Theme(i))));
            (s.role, s.tip) = (Role::Toggle(open), Some("Change this theme".into()));
        }
    }
    if look.themes.len() < THEMES_KEPT {
        let Some(r) = cells.next() else { return };
        ui.p.fill(shown(r), ui.round().clamp(0.0, 14.0), c.track);
        ui.p.icon(g::ADD, shown(r), 16.0, c.text);
        cell(ui, r, "Make your own", false, Act::MixNew);
    }
}

/// The wheel, for a theme or only for the accent.
pub fn mixer(ui: &mut Ui, r: Rect, m: Mix) {
    let (st, c) = (ui.st, ui.c);
    ui.p.fill(r, ui.round().min(20.0), c.track);
    let mut a = r.inset(PAD, PAD);
    if let Mix::Theme(i) = m {
        let mut top = a.cut_top(34.0);
        a.cut_top(12.0);
        ui.button(top.cut_right(74.0), None, "Done", Kind::Primary, Act::Mix(None));
        top.cut_right(8.0);
        ui.button(top.cut_right(80.0), None, "Delete", Kind::Normal, Act::ThemeDelete(i));
        top.cut_right(12.0);
        ui.field(rect(top.x, top.y, top.w.min(300.0), top.h), Field::Theme, "Name of the theme", None, 13.5);
    }
    let round = a.cut_left(WHEEL);
    a.cut_left(20.0);
    let (color, set) = st.ink_color(st.ink);
    let (h, s, v) = st.hsv;
    let q = round.w / 2.0;
    ui.p.image(st.wheel.get_or_init(wheel), round, q, 1.0);
    ui.p.circle(round.cx(), round.cy(), q, Color::BLACK.alpha((1.0 - v) * 0.6));
    let (dy, dx) = h.to_radians().sin_cos();
    let (x, y) = (round.cx() + dx * s * (q - 4.0), round.cy() + dy * s * (q - 4.0));
    ui.p.circle(x, y, 10.0, Color::BLACK.alpha(0.35));
    ui.p.circle(x, y, 9.0, Color::WHITE);
    ui.p.circle(x, y, 7.0, color);
    ui.spot(round, "Colour wheel", q, Act::Wheel).glow = None;

    let mut b = a;
    if matches!(m, Mix::Theme(_)) {
        let kinds = [("Top", Ink::Back), ("Bottom", Ink::Fade), ("Accent", Ink::Accent), ("Text", Ink::Text)];
        ui.segments(b.cut_top(34.0), &kinds.map(|(n, k)| (n.into(), k == st.ink, Act::Ink(k))));
        b.cut_top(12.0);
    } else {
        let mut top = b.cut_top(34.0);
        ui.button(top.cut_right(74.0), None, "Done", Kind::Primary, Act::Mix(None));
        ui.text("Any colour as the accent", top, 13.5, 600, c.text);
        b.cut_top(12.0);
    }
    ui.text("Brightness", b.cut_top(17.0).inset(2.0, 0.0), 12.0, 400, c.dim);
    b.cut_top(3.0);
    ui.slider(b.cut_top(28.0), v, None, "Brightness", Slide::Bright);
    b.cut_top(14.0);
    let mut line = b.cut_top(34.0);
    ui.p.fill(line.cut_left(34.0), ui.small_round(34.0).min(10.0), color);
    line.cut_left(8.0);
    ui.icon_button(line.cut_right(34.0), g::PICKER, "Take a colour from the screen", Act::InkPick).tip = Some("Take a colour from the screen".into());
    line.cut_right(8.0);
    // Text finds its own colour, and the lower one goes along with the upper one.
    if set && matches!(st.ink, Ink::Fade | Ink::Text) {
        let label = "Automatic";
        let w = ui.p.measure(label, 12.5, 600) + 26.0;
        ui.button(line.cut_right(w), None, label, Kind::Quiet, Act::InkClear);
        line.cut_right(4.0);
    }
    ui.field(line, Field::Hex, "#rrggbb", None, 13.0);
}

const ACCENTS: [&str; 8] = ["#7aa2f7", "#a78bfa", "#f472b6", "#fb7185", "#fb923c", "#facc15", "#4ade80", "#2dd4bf"];
const DOT: f32 = 30.0;
const AUTO: f32 = 56.0;
pub fn accents_width() -> f32 {
    (ACCENTS.len() + 1) as f32 * DOT + AUTO
}
/// The accent that goes with the colours, some others, and the wheel for any.
pub fn accents(ui: &mut Ui, q: Rect) {
    let (st, c) = (ui.st, ui.c);
    let now = st.cfg.look.accent_of(st.part);
    let with = st.cfg.look.accent_with(st.part, st.dark);
    let mut a = rect(q.right() - accents_width(), q.cy() - 15.0, accents_width(), 30.0);
    let auto = a.cut_left(AUTO);
    let auto = rect(auto.x, auto.y + 1.0, auto.w - 8.0, 28.0);
    let on = now == with;
    let round = ui.small_round(28.0);
    if on {
        ui.p.fill(auto, round, c.raised);
    }
    ui.center("Auto", auto, 12.5, if on { 600 } else { 400 }, if on { c.text } else { c.dim });
    let s = ui.spot(auto, "The accent that goes with the colour", round, Act::AccentWith);
    (s.role, s.tip) = (Role::Radio(on), Some("The accent that goes with the colour".into()));
    let ring = |ui: &Ui, r: Rect| ui.p.ring(r.cx(), r.cy(), 12.4, 1.8, 1.0, c.text, c.text);
    for hex in ACCENTS {
        let r = a.cut_left(DOT);
        let on = !on && now == hex;
        ui.p.circle(r.cx(), r.cy(), 9.0, Color::parse(hex).unwrap_or(st.accent));
        if on {
            ring(ui, r);
        }
        ui.spot(r.center(28.0, 28.0), hex, 14.0, Act::Accent(hex)).role = Role::Radio(on);
    }
    // Any other colour: the wheel, or the one that was taken from it.
    let r = a.cut_left(DOT);
    let open = st.mix == Some(Mix::Accent);
    ui.p.image(st.wheel.get_or_init(wheel), r.center(18.0, 18.0), 9.0, 1.0);
    if !on && !ACCENTS.contains(&now.as_str()) {
        ui.p.circle(r.cx(), r.cy(), 6.0, st.palette(st.cfg.look.colors_of(st.part)).accent);
        ring(ui, r);
    }
    let s = ui.spot(r.center(28.0, 28.0), "Any colour", 14.0, Act::Mix((!open).then_some(Mix::Accent)));
    (s.role, s.tip) = (Role::Toggle(open), Some("Any colour".into()));
}
