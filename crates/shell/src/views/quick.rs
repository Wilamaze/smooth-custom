//! Quick settings: what the status island grows into.
use super::bar::{battery_glyph, net_glyph, percent, volume_glyph};
use crate::state::*;
use crate::ui::*;
use smooth_core::color::Color;
use smooth_core::config::{Design, Tile};
use smooth_core::i18n::tr;
use smooth_core::{rect, Rect};
use smooth_platform::power::Mode;
use std::rc::Rc;

const W: f32 = 384.0;
const PAD: f32 = 16.0;
const TRAY_COLS: usize = 8;
/// The tall sliders, the gauges and the big numbers.
const TALL: f32 = 224.0;
const DIALS: f32 = 128.0;
const BIG: f32 = 104.0;
/// A row of the list, a tile of the mosaic, a circle with its words, and a button of the small one.
const LINE: f32 = 46.0;
const TILE: f32 = 85.0;
const ROUND: f32 = 104.0;
const BUTTON: f32 = 50.0;
/// How the small buttons lie: next to each other, how high, and the gaps between them.
fn grid(d: Design) -> (usize, f32, f32, f32) {
    match d {
        Design::Bubble => (4, 68.0, 8.0, 6.0),
        Design::List => (2, 36.0, 12.0, 0.0),
        Design::Mosaic => (4, 72.0, 4.0, 4.0),
        Design::Compact => (8, 34.0, 1.0, 0.0),
        _ => (4, 66.0, 8.0, 8.0),
    }
}
const PAGE: usize = 8;
/// The line below them, with the way to the other pages.
const PAGER: f32 = 22.0;
/// While somebody chooses, all of them can be seen.
const CELL: f32 = 60.0;
fn pages(st: &State) -> usize {
    st.cfg.bar.tiles.len().div_ceil(PAGE).max(1)
}
/// The room of the shortcuts.
fn tiles_height(st: &State) -> f32 {
    let n = st.cfg.bar.tiles.len();
    if st.choosing {
        let rows = |n: usize| n.div_ceil(4) as f32 * CELL;
        return 44.0 + rows(n).max(CELL) + if n < Tile::ALL.len() { 28.0 + rows(Tile::ALL.len() - n) } else { 0.0 };
    }
    let (cols, high, _, between) = grid(st.design(&What::Quick(Quick::Main)));
    // Other pages may have less on them, but the panel does not jump from one to the next.
    let rows = n.min(PAGE).div_ceil(cols) as f32;
    (rows * (high + between) - between).max(0.0) + PAGER
}
/// The switches and the sliders above them.
fn top_height(d: Design, upright: bool, sliders: f32) -> f32 {
    match d {
        _ if upright => TALL + 12.0,
        Design::Classic => 2.0 * 62.0 + 8.0 + 12.0 + sliders * 48.0,
        Design::Bubble => ROUND + 10.0 + sliders * 56.0 + 4.0,
        Design::Equalizer => TALL + 12.0,
        Design::Gauges => DIALS + 10.0 + 2.0 * 62.0 + 8.0 + 12.0,
        Design::Poster => BIG + 8.0 + 2.0 * 62.0 + 8.0 + 12.0,
        Design::List => 4.0 * LINE + 8.0 + sliders * 42.0 + 8.0,
        Design::Mosaic => 2.0 * (TILE + 4.0) + (sliders - 1.0) * (52.0 + 4.0) + 4.0,
        Design::Compact => BUTTON + 10.0 + sliders * 32.0 + 6.0,
    }
}
fn width(d: Design) -> f32 {
    if d == Design::Compact { 312.0 } else { W }
}

pub(super) fn tray(st: &State) -> Vec<usize> {
    st.tray.iter().enumerate().filter(|(_, i)| i.available()).map(|(i, _)| i).collect()
}

pub(super) fn tray_label(st: &State, i: usize) -> String {
    let tip = &st.tray[i].tip;
    if tip.is_empty() {
        tr("App in the background").to_string()
    } else {
        tip.replace(['\r', '\n'], " ")
    }
}

pub(super) fn toggle_pin(key: String) -> Act {
    Act::Set(Rc::new(move |cfg| cfg.bar.toggle_tray_pin(&key)))
}

pub(super) fn tray_icon(ui: &mut Ui, i: usize, q: Rect) {
    let tip = tray_label(ui.st, i);
    let s = ui.spot(q, &tip, 11.0, Act::Tray(i));
    s.alt = Act::TrayMenu(i);
    s.tip = Some(tip);
    ui.picture(&IconRef::File(format!("tray:{i}")), q.center(16.0, 16.0));
}
fn brightness(st: &State, ctx: Ctx) -> Option<&smooth_platform::power::Screen> {
    st.screens.iter().find(|s| s.monitor == ctx.monitor)
}

#[test]
fn brightness_never_controls_a_different_screen() {
    let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
    let mut st = State::new(Default::default(), look);
    let ctx = Ctx { apps: 10, monitor: 1, w: 1920.0, h: 1080.0 };
    st.screens.push(smooth_platform::power::Screen { monitor: 2, level: 0.5 });
    assert!(brightness(&st, ctx).is_none());
    st.screens.push(smooth_platform::power::Screen { monitor: 1, level: 0.3 });
    assert_eq!(brightness(&st, ctx).unwrap().level, 0.3);
}

pub fn size(st: &State, ctx: Ctx, q: Quick) -> (f32, f32) {
    let d = st.design(&What::Quick(q));
    let h = match q {
        Quick::Main if st.choosing => PAD * 2.0 + tiles_height(st),
        Quick::Main => {
            let sliders = 1.0 + brightness(st, ctx).is_some() as u8 as f32;
            let n = tray(st).len().div_ceil(TRAY_COLS) as f32;
            let tiles = if st.mixer { mixer_height(st) } else { tiles_height(st) };
            PAD * 2.0 + top_height(d, st.cfg.bar.upright, sliders) + tiles + if n > 0.0 { 28.0 + n * 42.0 + 8.0 } else { 0.0 } + 36.0
        }
        Quick::Wifi | Quick::Bluetooth => 440.0,
        Quick::Tray => (PAD * 2.0 + 48.0 + tray(st).len().max(1) as f32 * 46.0).min(500.0),
        Quick::Sound => (PAD * 2.0 + 48.0 + 28.0 + st.sound.devices.len() as f32 * 44.0 + 44.0 + session_height(st)).min(ctx.h * 0.86),
        Quick::Power => PAD * 2.0 + 48.0 + if st.battery.is_some() { 76.0 } else { 0.0 } + if st.mode.is_some() { 28.0 + 40.0 + 12.0 } else { 0.0 } + 28.0 + st.plans.len() as f32 * 42.0 + 44.0,
    };
    (if q == Quick::Main { width(d) } else { W }, h.min(ctx.h - 24.0))
}

pub fn draw(ui: &mut Ui, q: Quick) {
    let a = ui.p.area().inset(PAD, PAD);
    match q {
        Quick::Main => main(ui, a),
        Quick::Tray => {
            let mut a = a;
            head(ui, &mut a, tr("Show on the bar"), None);
            let n = tray(ui.st).len();
            if n == 0 {
                ui.center(tr("No tray icons"), a, 13.0, 400, ui.c.dim);
            } else {
                ui.out.body = Some((a, n as f32 * 46.0));
            }
        }
        Quick::Wifi => wifi(ui, a),
        Quick::Bluetooth => bluetooth(ui, a),
        Quick::Sound => {
            let mut a = a;
            head(ui, &mut a, tr("Sound"), None);
            let st = ui.st;
            ui.out.body = Some((a, 28.0 + st.sound.devices.len() as f32 * 44.0 + 44.0 + session_height(st)));
        }
        Quick::Power => power(ui, a),
    }
}

fn head(ui: &mut Ui, a: &mut Rect, title: &str, switch: Option<(bool, Act)>) {
    let mut h = a.cut_top(36.0);
    a.cut_top(12.0);
    ui.icon_button(h.cut_left(34.0).center(32.0, 32.0), g::BACK, tr("Back"), Act::Open(What::Quick(Quick::Main)));
    h.cut_left(8.0);
    if let Some((on, act)) = switch {
        ui.toggle(h.cut_right(46.0), 0.0, 12.0, on, title, act);
    }
    ui.text(title, h, 15.0, 600, ui.c.text);
}

/// Something that can be switched, and where it leads.
struct Link {
    glyph: char,
    title: &'static str,
    sub: String,
    on: bool,
    act: Act,
    more: Option<Act>,
}
/// The arrow of a switch.
fn arrow(ui: &mut Ui, r: Rect, l: &Link, q: f32, ink: Color, glyph: char) {
    if let Some(m) = &l.more {
        ui.p.icon(glyph, r, 11.0, ink);
        ui.spot(r, &format!("{}: {}", l.title, tr("more")), q, m.clone());
    }
}
/// A wide tile: the left part switches, the arrow leads further.
fn wide(ui: &mut Ui, r: Rect, l: &Link) {
    let c = ui.c;
    // Where the whole tile takes the colour, everything on it has to be readable there.
    let full = l.on && matches!(ui.d, Design::Equalizer | Design::Poster);
    let q = ui.round() + if ui.round() > 0.0 { 1.0 } else { 0.0 };
    ui.plate(r, q, if full { c.accent } else { c.card });
    let (text, dim) = if full { (c.on_accent, c.on_accent.alpha(0.75)) } else { (c.text, c.dim) };
    switch(ui, r, l, q);
    let mut a = r.inset(11.0, 0.0);
    let i = a.cut_left(if full { 26.0 } else { 36.0 }).center(36.0, 36.0);
    if full {
        ui.p.icon(l.glyph, i, 18.0, text);
    } else {
        ui.p.circle(i.cx(), i.cy(), 18.0, if l.on { c.accent } else { c.track });
        ui.p.icon(l.glyph, i, 16.0, if l.on { c.on_accent } else { c.text });
    }
    a.cut_left(10.0);
    if l.more.is_some() {
        let b = a.cut_right(22.0);
        arrow(ui, rect(b.x - 6.0, r.y, r.right() - b.x + 6.0, r.h), l, q, dim, g::RIGHT);
    }
    ui.text(l.title, rect(a.x, a.cy() - 18.0, a.w, 18.0), 13.0, 600, text);
    ui.text(&l.sub, rect(a.x, a.cy() + 1.0, a.w, 16.0), 11.5, 400, dim);
}
fn switch<'s>(ui: &'s mut Ui, r: Rect, l: &Link, q: f32) -> &'s mut Spot {
    let s = ui.spot(r, &format!("{}: {}", l.title, l.sub), q, l.act.clone());
    s.role = Role::Toggle(l.on);
    if let Some(m) = &l.more {
        s.alt = m.clone();
    }
    s
}
/// A circle to switch, with words below that lead further.
fn circle(ui: &mut Ui, r: Rect, l: &Link) {
    let c = ui.c;
    let b = rect(r.cx() - 32.0, r.y, 64.0, 64.0);
    ui.plate(b, 32.0, if l.on { c.accent } else { c.track });
    ui.p.icon(l.glyph, b, 22.0, if l.on { c.on_accent } else { c.text });
    switch(ui, b, l, 32.0);
    let w = rect(r.x, b.bottom() + 5.0, r.w, 34.0);
    ui.center(l.title, rect(w.x, w.y, w.w, 17.0), 12.0, 600, c.text);
    ui.center(&l.sub, rect(w.x + 2.0, w.y + 16.0, w.w - 4.0, 15.0), 10.8, 400, c.dim);
    if let Some(m) = &l.more {
        ui.spot(w, &format!("{}: {}", l.title, tr("more")), 12.0, m.clone());
    }
}
/// A line of a list: its name, how it is, and a switch.
fn line(ui: &mut Ui, r: Rect, l: &Link) {
    let c = ui.c;
    ui.plate(r, 0.0, c.card);
    let mut a = r;
    let b = rect(r.right() - 48.0, r.y, 48.0, r.h - 1.0);
    ui.toggle(b, 2.0, 10.0, l.on, l.title, l.act.clone());
    a.cut_right(56.0);
    let s = ui.spot(a.inset(0.0, 2.0), &format!("{}: {}", l.title, l.sub), 8.0, l.more.clone().unwrap_or(l.act.clone()));
    s.role = Role::Button;
    ui.p.icon(l.glyph, a.cut_left(34.0), 17.0, if l.on { c.accent } else { c.dim });
    let w = ui.p.measure(l.title, 13.5, 600) + 10.0;
    ui.text(l.title, a.cut_left(w), 13.5, 600, c.text);
    if l.more.is_some() {
        ui.p.icon(g::RIGHT, a.cut_right(16.0), 9.0, c.faint);
    }
    ui.right(&l.sub, a.inset(4.0, 0.0), 12.5, 400, c.dim);
}
/// A square, or two of them: the icon above, the words at the bottom.
fn block(ui: &mut Ui, r: Rect, l: &Link) {
    let c = ui.c;
    ui.plate(r, ui.round(), if l.on { c.accent } else { c.track });
    let (ink, dim) = if l.on { (c.on_accent, c.on_accent.alpha(0.75)) } else { (c.text, c.dim) };
    switch(ui, r, l, 0.0);
    ui.p.icon(l.glyph, rect(r.x + 9.0, r.y + 9.0, 24.0, 24.0), 20.0, ink);
    if l.more.is_some() {
        arrow(ui, rect(r.right() - 30.0, r.y, 30.0, 30.0), l, 0.0, dim, g::MORE);
    }
    ui.text(l.title, rect(r.x + 10.0, r.bottom() - 40.0, r.w - 14.0, 18.0), 12.5, 600, ink);
    ui.text(&l.sub, rect(r.x + 10.0, r.bottom() - 24.0, r.w - 14.0, 16.0), 11.0, 400, dim);
}
/// Only an icon. Its name comes when one points at it.
fn button(ui: &mut Ui, r: Rect, l: &Link) {
    let c = ui.c;
    ui.plate(r, ui.round(), if l.on { c.accent } else { c.card });
    let ink = if l.on { c.on_accent } else { c.text };
    ui.p.icon(l.glyph, if l.more.is_some() { rect(r.x, r.y, r.w, r.h - 11.0) } else { r }, 17.0, ink);
    let tip = format!("{}: {}", l.title, l.sub);
    switch(ui, r, l, ui.round()).tip = Some(tip);
    if l.more.is_some() {
        arrow(ui, rect(r.x, r.bottom() - 17.0, r.w, 17.0), l, 6.0, ink.alpha(0.7), g::DOWN);
    }
}

fn small(ui: &mut Ui, r: Rect, glyph: char, label: &str, on: Option<bool>, act: Act) {
    let c = ui.c;
    let lit = on == Some(true);
    // Black and white; the colour is for what is connected.
    let (bg, ink) = if !lit { (c.card, c.text) } else if ui.d == Design::Classic { (c.text, ui.on_text()) } else { (c.accent, c.on_accent) };
    let mut q = (ui.round() - 1.0).clamp(0.0, r.h / 2.0);
    match ui.d {
        Design::Bubble => {
            let b = rect(r.cx() - 24.0, r.y, 48.0, 48.0);
            ui.plate(b, 24.0, bg);
            ui.p.icon(glyph, b, 17.0, ink);
            ui.center(label, rect(r.x - 2.0, b.bottom() + 4.0, r.w + 4.0, 16.0), 10.8, 400, c.dim);
        }
        Design::List => {
            q = 8.0;
            ui.p.icon(glyph, rect(r.x, r.y, 34.0, r.h), 16.0, if lit { c.accent } else { c.dim });
            ui.text(label, rect(r.x + 34.0, r.y, r.w - 36.0, r.h), 13.0, if lit { 600 } else { 400 }, c.text);
        }
        Design::Mosaic => {
            ui.plate(r, q, if lit { bg } else { c.track });
            ui.p.icon(glyph, rect(r.x + 8.0, r.y + 8.0, 22.0, 22.0), 18.0, ink);
            ui.text(label, rect(r.x + 9.0, r.bottom() - 23.0, r.w - 10.0, 16.0), 10.8, 400, if lit { ink } else { c.dim });
        }
        Design::Compact => {
            q = 9.0;
            if lit {
                ui.p.fill(r, q, bg);
            }
            ui.p.icon(glyph, r, 16.0, if lit { ink } else { c.dim });
        }
        _ => {
            ui.plate(r, q, bg);
            ui.p.icon(glyph, rect(r.x, r.y + 9.0, r.w, 24.0), 17.0, ink);
            ui.center(label, rect(r.x + 3.0, r.bottom() - 25.0, r.w - 6.0, 16.0), 10.8, 400, if lit { ink } else { c.dim });
        }
    }
    let tip = (ui.d == Design::Compact).then(|| label.to_string());
    let circle = (ui.d == Design::Bubble).then(|| rect(r.cx() - 24.0, r.y, 48.0, 48.0));
    let s = ui.spot(r, label, q, act);
    (s.tip, s.lit) = (tip, circle);
    if let Some(v) = on {
        s.role = Role::Toggle(v);
    }
}

pub fn mode_name(m: Mode) -> &'static str {
    match m {
        Mode::Efficiency => tr("Efficiency"),
        Mode::Balanced => tr("Balanced"),
        Mode::Performance => tr("Performance"),
    }
}

/// What can be switched, in the order of importance: network, Bluetooth, sound, power.
fn links(st: &State) -> [Link; 4] {
    let n = &st.net;
    let name = if n.name.is_empty() { tr("Not connected").to_string() } else { n.name.clone() };
    let page = |q: Quick| Some(Act::Open(What::Quick(q)));
    let net = match n.wifi {
        Some(on) if n.wireless || n.name.is_empty() => {
            Link { glyph: if on { net_glyph(st) } else { g::WIFI[0] }, title: "Wi-Fi", sub: if on { name } else { tr("Off").into() }, on, act: Act::Wifi(!on), more: page(Quick::Wifi) }
        }
        w => Link {
            glyph: net_glyph(st),
            title: tr("Network"),
            sub: name,
            on: n.online,
            act: if w.is_some() { Act::Open(What::Quick(Quick::Wifi)) } else { Act::Url("ms-settings:network".into()) },
            more: w.and_then(|_| page(Quick::Wifi)),
        },
    };
    let bt = n.bluetooth.unwrap_or(false);
    let sub = match n.devices.iter().find(|d| d.connected) {
        _ if n.bluetooth.is_none() => tr("Not available"),
        _ if !bt => tr("Off"),
        Some(d) => &d.name,
        None => tr("On"),
    };
    let blue = Link { glyph: g::BLUETOOTH, title: "Bluetooth", sub: sub.into(), on: bt, act: Act::Bluetooth(!bt), more: n.bluetooth.and_then(|_| page(Quick::Bluetooth)) };
    let out = st.sound.devices.iter().find(|d| d.id == st.sound.device);
    let sound = Link {
        glyph: if out.is_some_and(|d| d.headphones) { g::HEADPHONES } else { g::SPEAKER },
        title: tr("Sound"),
        sub: out.map_or(tr("No output"), |d| &d.name).into(),
        on: !st.sound.muted && out.is_some(),
        act: Act::Mute,
        more: page(Quick::Sound),
    };
    let plan = st.mode.map(mode_name).or(st.plans.iter().find(|p| p.active).map(|p| p.name.as_str())).unwrap_or("");
    let saver = st.battery.is_some_and(|b| b.saver) || st.mode == Some(Mode::Efficiency);
    let power = Link { glyph: if saver { g::LEAF } else { g::SPEED }, title: tr("Power"), sub: plan.into(), on: saver, act: Act::Open(What::Quick(Quick::Power)), more: page(Quick::Power) };
    [net, blue, sound, power]
}
/// The button that opens the volume of every app.
fn mixer(ui: &mut Ui, r: Rect) {
    let on = ui.st.mixer;
    let label = tr("Volume mixer");
    let s = ui.icon_button(r, if on { g::UP } else { g::DOWN }, label, Act::Mixer);
    s.role = Role::Toggle(on);
    s.tip = Some(label.into());
}
/// A number so large that nobody can miss it. The part that is not there yet is darker.
fn large(ui: &mut Ui, q: Rect, v: f32, glyph: char, name: &str, slide: Slide) {
    let c = ui.c;
    let (bg, ink) = if matches!(slide, Slide::Volume) { (c.accent, c.on_accent) } else { (c.text, ui.on_text()) };
    let round = ui.round();
    ui.p.fill(q, round, bg.mix(if c.dark { Color::BLACK } else { Color::WHITE }, 0.42));
    ui.p.clip(rect(q.x, q.y, (q.w * v).max(1.0), q.h));
    ui.p.fill(q, round, bg);
    ui.p.unclip();
    let big = if ui.d == Design::Poster { 50.0 } else { 34.0 };
    ui.text(&format!("{:.0}", v * 100.0), rect(q.x + 13.0, q.bottom() - big * 1.32, q.w - 30.0, big * 1.3), big, 700, ink);
    ui.text(name, rect(q.x + 14.0, q.y + 11.0, q.w - 50.0, 20.0), 12.5, 600, ink);
    ui.p.icon(glyph, rect(q.right() - 38.0, q.y + 10.0, 24.0, 22.0), 16.0, ink);
    let s = ui.spot(q, name, round, Act::Slide(slide));
    s.role = Role::Slider;
    s.glow = None;
    s.value = v;
}
/// Two rows of two.
fn four(a: Rect) -> Vec<Rect> {
    let mut a = a;
    let mut v = a.cut_top(62.0).columns(2, 8.0);
    a.cut_top(8.0);
    v.extend(a.cut_top(62.0).columns(2, 8.0));
    v
}

fn main(ui: &mut Ui, mut a: Rect) {
    if ui.st.choosing {
        return choose(ui, a);
    }
    let (st, c) = (ui.st, ui.c);
    let light = brightness(st, ui.ctx).map(|s| (s.level, Slide::Brightness(s.monitor)));
    let volume = if st.sound.muted { 0.0 } else { st.sound.volume };
    let all = links(st);
    let full = a;
    // The sliders one below the other, the button for the others next to the volume.
    let rows = |ui: &mut Ui, a: &mut Rect, h: f32, gap: f32| {
        let side = h.min(38.0);
        if let Some((v, s)) = light.clone() {
            let mut r = a.cut_top(h);
            // As long as the one below.
            r.cut_right(side + if ui.d == Design::Classic { 6.0 } else { 4.0 });
            ui.slider(r, v, Some(g::SUN), tr("Brightness"), s);
            a.cut_top(gap);
        }
        let mut r = a.cut_top(h);
        mixer(ui, r.cut_right(side));
        r.cut_right(if ui.d == Design::Classic { 6.0 } else { 4.0 });
        ui.slider(r, volume, Some(volume_glyph(st)), tr("Volume"), Slide::Volume);
        a.cut_top(gap);
    };
    let upright = st.cfg.bar.upright;
    let d = ui.d;
    match if upright { Design::Equalizer } else { d } {
        Design::Equalizer => {
            let mut r = a.cut_top(TALL);
            let n = 1 + light.is_some() as usize;
            let one = if d == Design::Compact { 50.0 } else { 76.0 };
            let mut tall = r.cut_right(one * n as f32 + 8.0 * (n - 1) as f32).columns(n, 8.0).into_iter();
            r.cut_right(8.0);
            if let (Some((v, s)), Some(q)) = (light, (n > 1).then(|| tall.next()).flatten()) {
                ui.tall_slider(q, v, g::SUN, tr("Brightness"), s);
            }
            if let Some(q) = tall.next() {
                ui.tall_slider(q, volume, volume_glyph(st), tr("Volume"), Slide::Volume);
            }
            for l in &all {
                let q = r.cut_top(50.0);
                wide(ui, q, l);
                r.cut_top(8.0);
            }
            a.cut_top(12.0);
        }
        Design::Gauges => {
            let r = a.cut_top(DIALS);
            ui.card(r);
            let n = 2 + light.is_some() as usize;
            let mut cells = r.inset(6.0, 4.0).columns(n, 0.0).into_iter();
            if let Some(q) = cells.next() {
                ui.dial(q, volume, volume_glyph(st), tr("Volume"), c.accent, Some(Slide::Volume));
            }
            if let Some((v, s)) = light {
                if let Some(q) = cells.next() {
                    ui.dial(q, v, g::SUN, tr("Brightness"), c.accent, Some(s));
                }
            }
            if let Some(q) = cells.next() {
                match &st.battery {
                    Some(b) => ui.dial(q, b.percent as f32 / 100.0, battery_glyph(b), "Battery", if b.percent <= 15 && !b.plugged { c.bad } else { c.good }, None),
                    None => ui.dial(q, st.stats.cpu, g::CPU, tr("Processor"), super::bar::load_color(&c, st.stats.cpu), None),
                }
            }
            mixer(ui, rect(r.right() - 33.0, r.bottom() - 33.0, 28.0, 28.0));
            a.cut_top(10.0);
            four(a.cut_top(132.0)).into_iter().zip(&all).for_each(|(r, l)| wide(ui, r, l));
            a.cut_top(12.0);
        }
        Design::Poster => {
            let r = a.cut_top(BIG);
            let cells = r.columns(1 + light.is_some() as usize, 8.0);
            let mut sliders = vec![(volume, volume_glyph(st), tr("Volume"), Slide::Volume)];
            sliders.extend(light.map(|(v, s)| (v, g::SUN, tr("Brightness"), s)));
            for (q, (v, glyph, name, slide)) in cells.into_iter().zip(sliders) {
                large(ui, q, v, glyph, name, slide);
            }
            a.cut_top(8.0);
            four(a.cut_top(132.0)).into_iter().zip(&all).for_each(|(r, l)| wide(ui, r, l));
            a.cut_top(12.0);
        }
        Design::Classic => {
            four(a.cut_top(132.0)).into_iter().zip(&all).for_each(|(r, l)| wide(ui, r, l));
            a.cut_top(12.0);
            rows(ui, &mut a, 38.0, 10.0);
        }
        Design::Bubble => {
            a.cut_top(ROUND).columns(4, 4.0).into_iter().zip(&all).for_each(|(r, l)| circle(ui, r, l));
            a.cut_top(10.0);
            rows(ui, &mut a, 46.0, 10.0);
        }
        Design::List => {
            for l in &all {
                line(ui, a.cut_top(LINE), l);
            }
            a.cut_top(8.0);
            rows(ui, &mut a, 38.0, 4.0);
        }
        Design::Mosaic => {
            let cell = (a.w - 3.0 * 4.0) / 4.0;
            let mut r = a.cut_top(TILE);
            a.cut_top(4.0);
            block(ui, r.cut_left(2.0 * cell + 4.0), &all[0]);
            r.cut_left(4.0);
            block(ui, r, &all[1]);
            let mut r = a.cut_top(TILE);
            a.cut_top(4.0);
            block(ui, r.cut_left(cell), &all[2]);
            r.cut_left(4.0);
            block(ui, r.cut_left(cell), &all[3]);
            r.cut_left(4.0);
            large(ui, r, volume, volume_glyph(st), tr("Volume"), Slide::Volume);
            mixer(ui, rect(r.right() - 32.0, r.bottom() - 32.0, 30.0, 30.0));
            if let Some((v, s)) = light {
                ui.slider(a.cut_top(52.0), v, Some(g::SUN), tr("Brightness"), s);
                a.cut_top(4.0);
            }
        }
        Design::Compact => {
            a.cut_top(BUTTON).columns(4, 6.0).into_iter().zip(&all).for_each(|(r, l)| button(ui, r, l));
            a.cut_top(10.0);
            rows(ui, &mut a, 26.0, 6.0);
        }
    }
    // Whatever was drawn above, the rest begins where the size of the panel says so.
    a = rect(full.x, full.y + top_height(ui.d, st.cfg.bar.upright, 1.0 + brightness(st, ui.ctx).is_some() as u8 as f32), full.w, 0.0);
    a.h = full.bottom() - a.y;

    let label = tr("Volume mixer");
    // All of them can be seen at once, as long as the screen is high enough.
    let icons = tray(st);
    let below = 36.0 + if icons.is_empty() { 0.0 } else { 28.0 + icons.len().div_ceil(TRAY_COLS) as f32 * 42.0 + 8.0 };
    let mut tiles = a.cut_top(if st.mixer { mixer_height(st).min(a.h - below) } else { tiles_height(st) });
    if st.mixer {
        ui.text(label, tiles.cut_top(28.0).inset(4.0, 0.0), 12.5, 600, c.dim);
        tiles.cut_bottom(12.0);
        ui.out.body = Some((tiles, session_height(st)));
    } else {
        shortcuts(ui, tiles);
    }
    if !icons.is_empty() {
        let mut heading = a.cut_top(28.0).inset(4.0, 0.0);
        let label = tr("Pin icons");
        let width = ui.p.measure(label, 13.0, 600) + 40.0;
        ui.button(heading.cut_right(width), Some(g::PIN), label, Kind::Normal, Act::Open(What::Quick(Quick::Tray)));
        ui.text(tr("In the background"), heading, 12.5, 600, c.dim);
        for row in icons.chunks(TRAY_COLS) {
            for (i, r) in row.iter().zip(a.cut_top(42.0).columns(TRAY_COLS, 0.0)) {
                tray_icon(ui, *i, r.center(r.w.min(38.0), 38.0));
            }
        }
        a.cut_top(8.0);
    }
    let mut foot = a.cut_top(36.0);
    ui.icon_button(foot.cut_right(36.0), g::POWER, tr("Power"), Act::Open(What::Menu(Menu::Power)));
    ui.icon_button(foot.cut_right(36.0), g::SETTINGS, tr("Settings"), Act::Open(What::Settings(Page::General)));
    ui.icon_button(foot.cut_right(36.0), g::LOCK, tr("Lock"), Act::Session(Session::Lock));
    if upright || matches!(ui.d, Design::Equalizer | Design::Poster) {
        mixer(ui, foot.cut_right(36.0));
    }
    if let Some(b) = &st.battery {
        ui.p.icon(battery_glyph(b), foot.cut_left(24.0), 18.0, c.text);
        foot.cut_left(6.0);
        let left = b.minutes.map(|m| format!(" · {}", smooth_core::i18n::span(m as i64 * 60))).unwrap_or_default();
        ui.text(&(smooth_core::i18n::percent(b.percent) + &left), foot, 12.5, 400, c.dim);
    } else if let Some(m) = st.in_use.microphone.first() {
        ui.p.icon(g::MIC, foot.cut_left(20.0), 14.0, c.warn);
        foot.cut_left(6.0);
        ui.text(&tr("{} is listening").replace("{}", &st.app_name(m)), foot, 12.5, 400, c.dim);
    }
}

const HOTSPOT: &str = smooth_platform::hotspot::PAGE;
const VPN: &str = smooth_platform::vpn::PAGE;
const AIRPLANE: &str = "ms-settings:network-airplanemode";
/// Lets go of the VPN that is connected, or connects the only one there is. Of several, Windows has the list.
fn dial(n: &smooth_platform::net::Net) -> (char, &'static str, Option<bool>, Act) {
    if let Some((_, on)) = &n.dialing {
        return (g::VPN, "VPN …", Some(*on), Act::None);
    }
    let on = n.vpns.iter().find(|v| v.connected);
    let act = match (on, &n.vpns[..]) {
        (Some(v), _) => Act::Vpn(v.name.clone(), false),
        (None, [v]) => Act::Vpn(v.name.clone(), true),
        _ => Act::Url(VPN.into()),
    };
    (g::VPN, "VPN", (!n.vpns.is_empty()).then_some(on.is_some()), act)
}
/// The page of Windows about it, on a right click.
fn behind(t: Tile) -> Option<&'static str> {
    Some(match t {
        // How warm it is and when it comes by itself.
        Tile::NightLight => "ms-settings:nightlight",
        Tile::Vpn => VPN,
        Tile::Hotspot => HOTSPOT,
        Tile::Airplane => AIRPLANE,
        _ => return None,
    })
}
/// A small button: its picture, its name, whether it is on, and what it does.
fn shortcut(ui: &Ui, t: Tile) -> (char, &'static str, Option<bool>, Act) {
    let (st, c) = (ui.st, ui.c);
    let focus = st.timer.as_ref().is_some_and(|t| t.focus);
    let url = |u: &str| Act::Url(u.into());
    match t {
        Tile::Quiet => (g::BELL, tr("Quiet"), Some(st.cfg.alerts.do_not_disturb), Act::Set(Rc::new(|c| c.alerts.do_not_disturb ^= true))),
        Tile::Focus => (g::FOCUS, tr("Focus"), Some(focus), if focus { Act::TimerStop } else { Act::Focus }),
        Tile::Dark => (g::BRUSH, if c.dark { tr("Dark") } else { tr("Light") }, Some(c.dark), {
            let dark = c.dark;
            Act::Set(Rc::new(move |c| c.look.flip(dark)))
        }),
        Tile::Screenshot => (g::PICTURE, tr("Screenshot"), None, url("ms-screenclip:")),
        Tile::Picker => (g::PICKER, tr("Colour picker"), None, Act::ColorPicker),
        Tile::NightLight => (g::NIGHT, tr("Night light"), st.night, Act::NightLight),
        Tile::Cast => (g::CAST, tr("Cast"), None, url("ms-settings-connectabledevices:devicediscovery")),
        Tile::Access => (g::ACCESS, tr("Accessibility"), None, url("ms-settings:easeofaccess")),
        Tile::Look => (g::BRUSH, "Look", None, Act::Open(What::Settings(Page::Look))),
        Tile::Notes => (g::EDIT, "Notes", None, Act::Open(What::Notes)),
        Tile::Calculator => (g::CALC, "Calculator", None, Act::Open(What::Calc)),
        Tile::Spaces => (g::WINDOW, "Spaces", None, Act::Open(What::Spaces)),
        Tile::TileWindows => (g::APPS, "Tile windows", None, Act::Tile),
        Tile::Clipboard => (g::STASH, tr("Clipboard"), None, Act::Open(What::Clips)),
        Tile::TaskManager => (g::SPEED, tr("Task Manager"), None, url("taskmgr.exe")),
        Tile::Lock => (g::LOCK, tr("Lock"), None, Act::Session(Session::Lock)),
        Tile::Awake => (g::BOLT, "Stay awake", Some(st.awake), Act::Awake),
        Tile::Record => (g::CAMERA, "Record", None, url("ms-screenclip:?type=recording")),
        Tile::Downloads => (g::DOWNLOAD, "Downloads", None, url(&smooth_platform::util::downloads_dir().to_string_lossy())),
        Tile::Explorer => (g::FOLDER, "Files", None, url("explorer.exe")),
        Tile::Weather => (g::SUN, tr("Weather"), None, if st.weather.is_some() { Act::Open(What::Weather) } else { Act::Open(What::Settings(Page::Feeds)) }),
        Tile::Sleep => (g::MOON, tr("Sleep"), None, Act::Session(Session::Sleep)),
        // Where there is nothing to switch, these lead to the page Windows has for it.
        Tile::Vpn => dial(&st.net),
        Tile::Hotspot => (g::HOTSPOT, "Hotspot", st.net.hotspot, st.net.hotspot.map_or(url(HOTSPOT), |on| Act::Hotspot(!on))),
        Tile::Airplane => (g::PLANE, "Airplane mode", st.net.airplane, st.net.airplane.map_or(url(AIRPLANE), |on| Act::Airplane(!on))),
        Tile::Displays => (g::SCREEN, "Displays", None, url("ms-settings:display")),
    }
}

fn shortcuts(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let all = &st.cfg.bar.tiles;
    let n = pages(st);
    let page = st.tiles.min(n - 1);
    let foot = a.cut_bottom(PAGER - 4.0);
    // To the left what changes them, to the right the way on. With a single page there is no way on.
    let pen = rect(foot.x, foot.y - 2.0, 24.0, 22.0);
    ui.p.icon(g::EDIT, pen, 10.5, c.faint);
    ui.spot(pen, "Choose these buttons", 8.0, Act::Choosing).tip = Some("Choose these buttons".into());
    if all.is_empty() {
        ui.text("Add small buttons", rect(foot.x + 30.0, foot.y, 200.0, foot.h), 12.0, 400, c.dim);
        ui.spot(rect(foot.x + 26.0, foot.y - 2.0, 130.0, 22.0), "Add small buttons", 8.0, Act::Choosing);
    }
    if n > 1 {
        let wide = 18.0 + (n - 1) as f32 * 11.0;
        let mut x = (foot.cx() - wide / 2.0).round();
        for i in 0..n {
            let w = if i == page { 18.0 } else { 6.0 };
            ui.p.fill(rect(x, foot.cy().round() - 3.0, w, 6.0), ui.lit_round(3.0), if i == page { c.text } else { c.faint });
            ui.spot(rect(x - 2.5, foot.y - 2.0, w + 5.0, 22.0), &format!("Page {}", i + 1), 6.0, Act::TilePage(i)).glow = None;
            x += w + 5.0;
        }
        for (k, (glyph, label, to)) in [(g::LEFT, "Back", (page + n - 1) % n), (g::RIGHT, "More", (page + 1) % n)].into_iter().enumerate() {
            let b = rect(foot.right() - 48.0 + 24.0 * k as f32, foot.y - 2.0, 24.0, 22.0);
            ui.p.icon(glyph, b, 9.5, c.dim);
            ui.spot(b, label, 8.0, Act::TilePage(to));
        }
    }
    let (cols, high, gap, between) = grid(ui.d);
    let mut it = all.iter().skip(page * PAGE).take(PAGE);
    'all: loop {
        for r in a.cut_top(high).columns(cols, gap) {
            let Some(t) = it.next() else { break 'all };
            let (gl, l, on, act) = shortcut(ui, *t);
            small(ui, r, gl, l, on, act);
            if let (Some(page), Some(s)) = (behind(*t), ui.out.spots.last_mut()) {
                s.alt = Act::Url(page.into());
            }
        }
        a.cut_top(between);
    }
}
/// All of them, those that are there and those that could be. A press moves one from here to there.
fn choose(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let mine = &st.cfg.bar.tiles;
    let mut head = a.cut_top(44.0);
    head.cut_bottom(8.0);
    ui.button(head.cut_right(76.0), None, "Done", Kind::Primary, Act::Choosing);
    ui.text("Small buttons", head.inset(4.0, 0.0), 15.0, 600, c.text);
    let gap = if ui.d == Design::Compact { 4.0 } else { 8.0 };
    let rest: Vec<Tile> = Tile::ALL.iter().copied().filter(|t| !mine.contains(t)).collect();
    for (list, there) in [(mine, true), (&rest, false)] {
        if !there && !list.is_empty() {
            ui.text("Add more", a.cut_top(28.0).inset(4.0, 0.0), 12.5, 600, c.dim);
        }
        if there && list.is_empty() {
            ui.text("None. Add some below", a.cut_top(CELL).inset(4.0, 0.0), 12.5, 400, c.dim);
        }
        for row in list.chunks(4) {
            for (t, r) in row.iter().zip(a.cut_top(CELL).columns(4, gap)) {
                let r = rect(r.x, r.y, r.w, CELL - gap);
                let (glyph, label, ..) = shortcut(ui, *t);
                let round = ui.round().min(14.0);
                ui.plate(r, round, if there { c.track } else { c.well });
                ui.p.icon(glyph, rect(r.x, r.y + 7.0, r.w, 20.0), 15.0, if there { c.text } else { c.dim });
                ui.center(label, rect(r.x + 1.0, r.bottom() - 22.0, r.w - 2.0, 16.0), 10.5, 400, c.dim);
                let b = rect(r.right() - 19.0, r.y + 4.0, 15.0, 15.0);
                ui.p.circle(b.cx(), b.cy(), 7.5, if there { c.text.alpha(0.16) } else { c.accent });
                ui.p.icon(if there { g::CLOSE } else { g::ADD }, b, 7.0, if there { c.text } else { c.on_accent });
                let what = if there { "Remove" } else { "Add" };
                ui.spot(r, &format!("{what}: {label}"), round, Act::TilePin(*t));
            }
        }
    }
}

fn wifi(ui: &mut Ui, mut a: Rect) {
    let st = ui.st;
    let on = st.net.wifi.unwrap_or(false);
    head(ui, &mut a, "Wi-Fi", st.net.wifi.map(|on| (on, Act::Wifi(!on))));
    let mut foot = a.cut_bottom(36.0);
    if on {
        let refresh = foot.cut_left(132.0);
        foot.cut_left(8.0);
        if st.net.scanning {
            ui.button(refresh, None, tr("Refreshing…"), Kind::Quiet, Act::None).glow = None;
        } else {
            ui.button(refresh, Some(g::REFRESH), tr("Refresh"), Kind::Normal, Act::RefreshWifi);
        }
    }
    ui.button(foot, None, tr("Network settings"), Kind::Normal, Act::Url("ms-settings:network-wifi".into()));
    a.cut_bottom(10.0);
    if !on {
        ui.empty(a, g::WIFI[0], tr("Wi-Fi is off"), "");
    } else if st.net.blocked {
        ui.empty(rect(a.x, a.y, a.w, a.h - 40.0), g::PLACE, tr("Windows hides the network list"), tr("Allow location access for desktop apps"));
        ui.button(rect(a.cx() - 90.0, a.bottom() - 110.0, 180.0, 34.0), None, tr("Open settings"), Kind::Normal, Act::Url("ms-settings:privacy-location".into()));
    } else if st.net.networks.is_empty() {
        ui.empty(a, g::WIFI[4], tr("Looking for networks…"), "");
    } else {
        let ask = st.wifi_ask.is_some() as u8 as f32 * 46.0;
        ui.out.body = Some((a, st.net.networks.len() as f32 * 48.0 + ask));
    }
}

fn bluetooth(ui: &mut Ui, mut a: Rect) {
    let st = ui.st;
    let on = st.net.bluetooth.unwrap_or(false);
    head(ui, &mut a, "Bluetooth", st.net.bluetooth.map(|on| (on, Act::Bluetooth(!on))));
    let foot = a.cut_bottom(36.0);
    ui.button(foot, Some(g::ADD), tr("Devices"), Kind::Normal, Act::Url("ms-settings:bluetooth".into()));
    a.cut_bottom(10.0);
    if !on {
        ui.empty(a, g::BLUETOOTH, tr("Bluetooth is off"), "");
    } else if st.net.devices.is_empty() {
        ui.empty(a, g::BLUETOOTH, tr("No paired devices"), "");
    } else {
        ui.out.body = Some((a, st.net.devices.len() as f32 * 48.0));
    }
}

fn power(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    head(ui, &mut a, tr("Power"), None);
    if let Some(b) = &st.battery {
        let mut r = a.cut_top(64.0);
        a.cut_top(12.0);
        ui.card(r);
        r = r.inset(16.0, 0.0);
        let ring = r.cut_left(44.0);
        let col = if b.percent <= 15 && !b.plugged { c.bad } else { c.good };
        ui.p.ring(ring.cx(), ring.cy(), 18.0, 4.5, b.percent as f32 / 100.0, col, c.track);
        r.cut_left(12.0);
        ui.text(&smooth_core::i18n::percent(b.percent), rect(r.x, r.cy() - 21.0, r.w, 22.0), 17.0, 600, c.text);
        let sub = if b.charging {
            tr("Charging").to_string()
        } else if b.plugged {
            tr("Plugged in").to_string()
        } else {
            b.minutes.map_or(tr("On battery").to_string(), |m| tr("{} left").replace("{}", &smooth_core::i18n::span(m as i64 * 60)))
        };
        ui.text(&sub, rect(r.x, r.cy() + 2.0, r.w, 18.0), 12.5, 400, c.dim);
    }
    if let Some(m) = st.mode {
        ui.text(tr("Mode"), a.cut_top(28.0).inset(4.0, 0.0), 12.5, 600, c.dim);
        let items: Vec<_> = [Mode::Efficiency, Mode::Balanced, Mode::Performance].into_iter().map(|x| (mode_name(x).to_string(), x == m, Act::Mode(x))).collect();
        ui.segments(a.cut_top(40.0), &items);
        a.cut_top(12.0);
    }
    ui.text(tr("Plan"), a.cut_top(28.0).inset(4.0, 0.0), 12.5, 600, c.dim);
    for p in &st.plans {
        let r = a.cut_top(42.0).inset(0.0, 2.0);
        choice(ui, r, &p.name, p.active, Act::Plan(p.id));
    }
    a.cut_top(8.0);
    ui.button(a.cut_top(36.0), None, tr("Power settings"), Kind::Normal, Act::Url("ms-settings:powersleep".into()));
}

pub(super) fn choice(ui: &mut Ui, r: Rect, label: &str, on: bool, act: Act) {
    let c = ui.c;
    let q = ui.small_round(r.h);
    ui.plate(r, q, if on { c.accent.alpha(0.22) } else { c.card });
    let mut a = r.inset(14.0, 0.0);
    if on {
        ui.p.icon(g::CHECK, a.cut_right(20.0), 13.0, c.accent);
    }
    ui.text(label, a, 13.0, if on { 600 } else { 400 }, c.text);
    ui.spot(r, label, q, act).role = Role::Radio(on);
}

pub fn body(ui: &mut Ui, q: Quick) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area();
    match q {
        Quick::Tray => {
            for i in tray(st) {
                let r = a.cut_top(46.0).inset(0.0, 2.0);
                let key = st.tray[i].pin_key.clone();
                let label = tray_label(st, i);
                let on = st.cfg.bar.tray_pins.contains(&key);
                ui.card(r);
                ui.toggle(r, 12.0, 13.0, on, &label, toggle_pin(key));
                let mut row = r.inset(12.0, 0.0);
                ui.picture(&IconRef::File(format!("tray:{i}")), row.cut_left(22.0).center(16.0, 16.0));
                row.cut_left(10.0);
                row.cut_right(54.0);
                ui.text(&label, row, 13.0, 500, c.text);
            }
        }
        Quick::Wifi => {
            for w in &st.net.networks {
                let r = a.cut_top(48.0).inset(0.0, 2.0);
                let ask = w.secure && !w.known;
                ui.spot(r, &w.ssid, 12.0, if w.connected { Act::Disconnect } else { Act::Connect(w.ssid.clone(), ask) }).role = Role::Radio(w.connected);
                let mut r = r.inset(12.0, 0.0);
                ui.p.icon(g::WIFI[(w.signal as usize / 25).clamp(1, 4)], r.cut_left(20.0), 16.0, if w.connected { c.accent } else { c.text });
                r.cut_left(12.0);
                if w.secure {
                    ui.p.icon(g::LOCK, r.cut_right(18.0), 11.0, c.faint);
                }
                if w.connected {
                    ui.text(&w.ssid, rect(r.x, r.y + 4.0, r.w, 20.0), 13.0, 600, c.text);
                    ui.text(tr("Connected"), rect(r.x, r.y + 22.0, r.w, 16.0), 11.5, 400, c.dim);
                } else if st.net.failed.as_deref() == Some(&w.ssid) {
                    ui.text(&w.ssid, rect(r.x, r.y + 4.0, r.w, 20.0), 13.0, 400, c.text);
                    ui.text(tr("Could not connect"), rect(r.x, r.y + 22.0, r.w, 16.0), 11.5, 400, c.warn);
                } else {
                    ui.text(&w.ssid, r, 13.0, 400, c.text);
                }
                if st.wifi_ask.as_deref() == Some(&w.ssid) {
                    let mut f = a.cut_top(46.0).inset(0.0, 4.0);
                    ui.button(f.cut_right(90.0), None, tr("Connect"), Kind::Primary, Act::Submit(Field::WifiPassword));
                    f.cut_right(8.0);
                    ui.field(f, Field::WifiPassword, tr("Password"), Some(g::KEY), 13.0);
                }
            }
        }
        Quick::Bluetooth => {
            for d in &st.net.devices {
                let mut r = a.cut_top(48.0).inset(12.0, 2.0);
                ui.p.icon(g::BLUETOOTH, r.cut_left(20.0), 15.0, if d.connected { c.accent } else { c.dim });
                r.cut_left(12.0);
                if let Some(b) = d.battery {
                    ui.right(&smooth_core::i18n::percent(b), r.cut_right(44.0), 12.5, 600, c.dim);
                }
                ui.text(&d.name, rect(r.x, r.y + 4.0, r.w, 20.0), 13.0, 600, c.text);
                ui.text(if d.connected { tr("Connected") } else { tr("Paired") }, rect(r.x, r.y + 22.0, r.w, 16.0), 11.5, 400, c.dim);
            }
        }
        Quick::Sound => {
            ui.text(tr("Play through"), a.cut_top(28.0).inset(4.0, 0.0), 12.5, 600, c.dim);
            for d in &st.sound.devices {
                let r = a.cut_top(44.0).inset(0.0, 2.0);
                choice(ui, r, &d.name, d.id == st.sound.device, Act::Output(d.id.clone()));
            }
            a.cut_top(12.0);
            ui.text(tr("Apps"), a.cut_top(28.0).inset(4.0, 0.0), 12.5, 600, c.dim);
            a.cut_top(4.0);
            sessions(ui, a);
        }
        Quick::Main if st.mixer => sessions(ui, a),
        _ => {}
    }
}

fn session_height(st: &State) -> f32 {
    st.mixer().len().max(1) as f32 * 50.0
}
fn mixer_height(st: &State) -> f32 {
    28.0 + session_height(st) + 12.0
}

type Heard = (smooth_platform::audio::Session, String, String);
/// All but the player whose volume is above them already.
pub(super) fn beside_player(st: &State) -> Vec<Heard> {
    let own = st.track.as_ref().and_then(|_| st.player_sound()).map(|s| st.family(&s.exe)).unwrap_or_default();
    st.mixer().into_iter().filter(|m| !own.contains(&m.0.exe)).collect()
}
fn sessions(ui: &mut Ui, a: Rect) {
    volumes(ui, a, ui.st.mixer())
}
pub(super) fn volumes(ui: &mut Ui, mut a: Rect, all: Vec<Heard>) {
    let c = ui.c;
    if all.is_empty() {
        ui.text(tr("Nothing is playing"), a.cut_top(40.0).inset(4.0, 0.0), 13.0, 400, c.faint);
    }
    for (s, name, icon) in all {
        let mut r = a.cut_top(50.0).inset(4.0, 2.0);
        let i = r.cut_left(32.0).center(28.0, 28.0);
        if icon.is_empty() {
            ui.p.icon(g::SPEAKER, i, 18.0, c.dim);
        } else {
            ui.picture(&IconRef::App(icon), i);
        }
        ui.spot(i, &format!("{} {name}", if s.muted { tr("Unmute") } else { tr("Mute") }), 9.0, Act::MuteApp(s.exe.clone(), !s.muted)).role = Role::Toggle(s.muted);
        r.cut_left(12.0);
        let mut top = r.cut_top(23.0);
        ui.right(&if s.muted { tr("Muted").to_string() } else { percent(s.volume) }, top.cut_right(64.0), 11.5, 400, c.dim);
        ui.text(&name, top, 12.5, 600, if s.playing { c.text } else { c.dim });
        ui.slider(r.cut_top(18.0), if s.muted { 0.0 } else { s.volume }, None, &name, Slide::App(s.exe.clone()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mixer_shows_every_app_at_once() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        let ctx = Ctx { apps: 10, monitor: 1, w: 1920.0, h: 1080.0 };
        for d in Design::ALL {
            st.cfg.look.everywhere(*d);
            st.mixer = false;
            let closed = size(&st, ctx, Quick::Main).1;
            st.mixer = true;
            st.sound.sessions = vec![smooth_platform::audio::Session { exe: String::new(), volume: 0.5, muted: false, playing: true }; 7];
            assert_eq!(st.mixer().len(), 7);
            assert_eq!(size(&st, ctx, Quick::Main).1 - closed, mixer_height(&st) - tiles_height(&st), "{d:?}");
            // Never higher than the screen.
            assert!(size(&st, Ctx { h: 500.0, ..ctx }, Quick::Main).1 <= 476.0);
        }
    }
    #[test]
    fn fewer_buttons_take_less_room() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        for d in Design::ALL {
            st.cfg.look.everywhere(*d);
            st.cfg.bar.tiles = Tile::ALL[..Tile::FIRST].to_vec();
            let full = tiles_height(&st);
            assert_eq!(pages(&st), 2);
            st.cfg.bar.tiles.truncate(8);
            assert_eq!((pages(&st), tiles_height(&st)), (1, full));
            st.cfg.bar.tiles.truncate(1);
            assert!(tiles_height(&st) <= full);
            st.cfg.bar.tiles.clear();
            assert_eq!((pages(&st), tiles_height(&st)), (1, PAGER));
        }
    }
}
