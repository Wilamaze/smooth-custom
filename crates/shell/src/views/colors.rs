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

const TILE: f32 = 84.0;
const GAP: f32 = 8.0;
const WHEEL: f32 = 176.0;
const PAD: f32 = 16.0;

fn columns(w: f32) -> usize {
    if w > 520.0 { 7 } else { 5 }
}
/// How high the themes are.
pub fn height(st: &State, w: f32) -> f32 {
    let n = PRESETS.len() + st.cfg.look.themes.len() + (st.cfg.look.themes.len() < THEMES_KEPT) as usize;
    n.div_ceil(columns(w - 6.0)) as f32 * (TILE + GAP) - GAP + 3.0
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

/// A theme as a picture: its background, a line of text and its accent.
fn tile(ui: &mut Ui, r: Rect, name: &str, t: &Colors, dark: bool, on: bool, own: bool, act: Act) {
    let (st, c) = (ui.st, ui.c);
    let q = rect(r.x, r.y, r.w, TILE - 24.0);
    let round = ui.round().clamp(0.0, 16.0);
    let accent = Color::parse(&t.accent).or(Color::parse(&st.cfg.look.accent_of(st.part))).unwrap_or(st.accent_now);
    let p = Colors { accent: String::new(), clear: false, ..t.clone() }.on(dark, accent, 0.62);
    ui.p.fill_gradient(q, round, &[(0.0, p.tint.0.alpha(1.0)), (1.0, p.tint.1.alpha(1.0))], false);
    ui.p.stroke(q.inset(0.5, 0.5), round, 1.0, c.rim);
    ui.p.circle(q.x + 17.0, q.bottom() - 17.0, 7.0, p.accent);
    ui.p.fill(rect(q.x + 30.0, q.bottom() - 19.0, (q.w - 44.0).max(6.0), 4.0), 2.0, p.text.alpha(0.85));
    if on {
        ui.p.stroke(rect(q.x - 1.5, q.y - 1.5, q.w + 3.0, q.h + 3.0), round + 1.5, 2.2, c.accent);
        // In the corner of one's own there is the button to delete it.
        if !own {
            let b = rect(q.right() - 26.0, q.y + 7.0, 19.0, 19.0);
            ui.p.circle(b.cx(), b.cy(), 9.5, c.accent);
            ui.p.icon(g::CHECK, b, 9.5, c.on_accent);
        }
    }
    ui.center(name, rect(r.x, q.bottom() + 5.0, r.w, 17.0), 12.0, if on { 600 } else { 400 }, if on { c.text } else { c.dim });
    let s = ui.spot(rect(r.x, r.y, r.w, TILE), name, round, act);
    s.role = Role::Radio(on);
    s.lit = Some(q);
}

/// The themes. The last place is for a new one.
pub fn page(ui: &mut Ui, a: Rect) {
    let (st, c) = (ui.st, ui.c);
    // Room for the frame around the chosen one, which would be cut off at the edge.
    let mut a = rect(a.x + 3.0, a.y + 3.0, a.w - 6.0, a.h - 3.0);
    let (look, at) = (&st.cfg.look, st.part);
    let worn = look.theme(at);
    let now = look.preset(at, st.dark).filter(|_| worn.is_none());
    let mut cells = vec![];
    while a.h > TILE / 2.0 {
        cells.extend(a.cut_top(TILE).columns(columns(a.w), GAP));
        a.cut_top(GAP);
    }
    let mut cells = cells.into_iter();
    for (i, p) in PRESETS.iter().enumerate() {
        let Some(r) = cells.next() else { return };
        let t = Colors { back: p.back.into(), fade: p.fade.into(), accent: p.accent.into(), ..Default::default() };
        tile(ui, r, p.name, &t, i != 1, now == Some(i), false, Act::Preset(i));
    }
    for (i, t) in look.themes.iter().enumerate() {
        let Some(r) = cells.next() else { return };
        let on = worn == Some(i);
        tile(ui, r, &t.name, &t.colors, st.dark, on, true, Act::Theme(i));
        let b = rect(r.right() - 27.0, r.y + 6.0, 21.0, 21.0);
        ui.p.circle(b.cx(), b.cy(), 10.5, c.solid.alpha(0.75));
        ui.p.icon(g::CLOSE, b, 8.5, c.text);
        ui.spot(b, &format!("Delete {}", t.name), 10.5, Act::ThemeDelete(i)).tip = Some("Delete".into());
        if on {
            let b = rect(r.x + 6.0, r.y + 6.0, 21.0, 21.0);
            ui.p.circle(b.cx(), b.cy(), 10.5, c.solid.alpha(0.75));
            ui.p.icon(g::EDIT, b, 10.5, c.text);
            let open = st.mix == Some(Mix::Theme(i));
            let s = ui.spot(b, "Change this theme", 11.0, Act::Mix((!open).then_some(Mix::Theme(i))));
            (s.role, s.tip) = (Role::Toggle(open), Some("Change this theme".into()));
        }
    }
    if look.themes.len() < THEMES_KEPT {
        let Some(r) = cells.next() else { return };
        let q = rect(r.x, r.y, r.w, TILE - 24.0);
        let round = ui.round().clamp(0.0, 16.0);
        ui.p.fill(q, round, c.well);
        ui.p.stroke(q.inset(0.5, 0.5), round, 1.0, c.faint);
        ui.p.icon(g::ADD, q, 18.0, c.text);
        ui.center("Add your own", rect(r.x, q.bottom() + 5.0, r.w, 17.0), 12.0, 400, c.dim);
        ui.spot(rect(r.x, r.y, r.w, TILE), "Add your own", round, Act::MixNew).lit = Some(q);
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

/// Automatic, as in Windows, and eight colours. The last place is for any other.
pub const ACCENTS: [&str; 10] = ["", "windows", "#7aa2f7", "#a78bfa", "#f472b6", "#fb7185", "#fb923c", "#facc15", "#4ade80", "#2dd4bf"];
const DOT: f32 = 31.0;
pub fn accents_width(st: &State) -> f32 {
    (ACCENTS.len() + 1) as f32 * DOT - if st.part.is_some() { DOT } else { 0.0 }
}
pub fn swatch(ui: &mut Ui, r: Rect, hex: &'static str) {
    use smooth_core::i18n::tr;
    let (st, c) = (ui.st, ui.c);
    let now = st.cfg.look.accent_of(st.part);
    let on = now == hex;
    let letter = match hex {
        "" => "A",
        "windows" => "W",
        _ => "",
    };
    let own = st.look.accent.filter(|_| hex == "windows").map(|c| smooth_core::color::readable(smooth_core::color::rgb(c)));
    let col = own.or(Color::parse(hex)).unwrap_or(st.accent);
    ui.p.circle(r.cx(), r.cy(), 10.0, col);
    if !letter.is_empty() {
        ui.center(letter, r, 11.0, 600, smooth_core::color::rgb(0x101014));
    }
    if on {
        ui.p.ring(r.cx(), r.cy(), 12.6, 1.8, 1.0, c.text, c.text);
    }
    let name = match hex {
        "" => tr("Automatic"),
        "windows" => tr("As in Windows"),
        _ => hex,
    };
    let s = ui.spot(r, name, 13.0, Act::Accent(hex));
    s.role = Role::Radio(on);
    s.tip = (!letter.is_empty()).then(|| name.into());
}
pub fn accents(ui: &mut Ui, q: Rect) {
    let st = ui.st;
    let now = st.cfg.look.accent_of(st.part);
    let mut x = q.right();
    // Any other colour: the wheel, or the one that was taken from it.
    let r = rect(x - 28.0, q.cy() - 13.0, 26.0, 26.0);
    let own = !ACCENTS.contains(&now.as_str());
    let open = st.mix == Some(Mix::Accent);
    ui.p.image(st.wheel.get_or_init(wheel), r.center(20.0, 20.0), 10.0, 1.0);
    if own {
        ui.p.circle(r.cx(), r.cy(), 6.5, Color::parse(&now).unwrap_or(st.accent));
        ui.p.ring(r.cx(), r.cy(), 12.6, 1.8, 1.0, ui.c.text, ui.c.text);
    } else {
        ui.p.icon(g::ADD, r, 9.0, smooth_core::color::rgb(0x101014));
    }
    let s = ui.spot(r, "Any colour", 13.0, Act::Mix((!open).then_some(Mix::Accent)));
    (s.role, s.tip) = (Role::Toggle(open), Some("Any colour".into()));
    x -= DOT;
    for hex in ACCENTS.iter().rev().filter(|h| st.part.is_none() || **h != "windows") {
        swatch(ui, rect(x - 28.0, q.cy() - 13.0, 26.0, 26.0), hex);
        x -= DOT;
    }
}
