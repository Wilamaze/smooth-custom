//! The weather map: rain, temperature or wind around the town, hour by hour.
use super::bar::degrees;
use super::widgets::weather_foot;
use crate::state::*;
use crate::ui::*;
use smooth_compose::Bitmap;
use smooth_core::color::{rgb, Color};
use smooth_core::config::Layer;
use smooth_core::date::{minutes, Date};
use smooth_core::feeds::Town;
use smooth_core::i18n::{tr, weekday_short};
use smooth_core::map::{self, Spot, View};
use smooth_core::{rect, Rect};
use std::rc::Rc;

const PAD: f32 = 18.0;
const W: f32 = 524.0;
/// Everything but the map itself.
const REST: f32 = 2.0 * PAD + 30.0 + 34.0 + 10.0 + 12.0 + 28.0 + 20.0 + 10.0 + 34.0;
/// Corners of the map.
pub const ROUND: f32 = 16.0;

fn height(ctx: Ctx) -> f32 {
    (ctx.h - 90.0 - REST).clamp(180.0, 320.0)
}
pub fn size(ctx: Ctx) -> (f32, f32) {
    (W + 2.0 * PAD, height(ctx) + REST)
}
pub fn view(t: &Town, zoom: usize, ctx: Ctx) -> View {
    View::new(t, zoom, W, height(ctx))
}

/// A day and an hour.
fn moment(st: &State, at: i64) -> String {
    format!("{} {}", weekday_short(Date::of(at).weekday()), st.clock(minutes(at)))
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(PAD, PAD);
    weather_foot(ui, a.cut_bottom(34.0), true);
    a.cut_bottom(10.0);
    let time = a.cut_bottom(48.0);
    a.cut_bottom(12.0);
    let (Some(town), Some(v)) = (&st.cfg.weather.town, st.map.view) else { return };
    let layer = st.cfg.weather.layer;
    let f = st.map.forecast();
    let hour = f.map_or(0.0, |f| st.map.hour.min(f.last()));

    let mut head = a.cut_top(24.0);
    a.cut_top(6.0);
    let when = f.map_or(String::new(), |f| if hour < 0.5 { "Now".into() } else { moment(st, f.start + (hour.round() * 3600.0) as i64) });
    ui.right(&when, head.cut_right(130.0), 13.0, 600, c.text);
    ui.text(&town.name, head, 15.0, 600, c.text);
    let pick = |l: Layer| Act::Set(Rc::new(move |c| c.weather.layer = l));
    let kinds = [(tr("Rain"), Layer::Rain), ("Temperature", Layer::Temperature), (tr("Wind"), Layer::Wind)];
    ui.segments(a.cut_top(34.0), &kinds.map(|(n, l)| (n.into(), l == layer, pick(l))));
    a.cut_top(10.0);

    let now = f.map(|f| f.when(hour));
    // How far the map has been moved since that forecast came.
    let off = st.map.known.get(&v.zoom).map_or((0.0, 0.0), |k| v.from(&k.view));
    let s = ui.spot(a.center(v.w, v.h), "Map. Hold it to move it", ROUND, Act::MapGrab);
    s.glow = None;
    let (ctx, look) = (ui.ctx, (ui.c, ui.d, ui.k));
    ui.p.inner(a.center(v.w, v.h), |p| {
        let mut ui = Ui::new(p, st, ctx);
        (ui.c, ui.d, ui.k) = look;
        world(&ui, town, layer, now.as_deref(), off);
    });
    if st.map.failed {
        chip(ui, a, "The forecast for the map did not come");
        ui.button(rect(a.cx() - 55.0, a.y + 50.0, 110.0, 30.0), None, tr("Try again"), Kind::Primary, Act::MapAgain);
    } else if !st.map.fits() {
        chip(ui, a, "Loading the forecast\u{2026}");
    }
    if now.is_some() {
        legend(ui, rect(a.x + 10.0, a.bottom() - 42.0, 136.0, 32.0), layer);
        if layer == Layer::Rain && st.map.fits() && f.is_some_and(|f| f.wettest() < 0.1) {
            chip(ui, a, "No rain on this map in the next 24 hours");
        }
    }
    let mut z = rect(a.right() - 42.0, a.y + 10.0, 32.0, 64.0);
    ui.p.fill(z, 11.0, plate(ui));
    for (glyph, name, by, last) in [(g::ADD, "Zoom in", 1, v.zoom == 0), ('\u{E738}', "Zoom out", -1, v.zoom + 1 == map::ZOOMS.len())] {
        let r = z.cut_top(32.0);
        ui.p.icon(glyph, r, 12.0, if last { c.faint } else { c.text });
        if !last {
            ui.spot(r.inset(2.0, 2.0), name, 9.0, Act::MapZoom(by));
        }
    }
    if st.map.middle.is_some() {
        let r = rect(a.right() - 42.0, a.y + 82.0, 32.0, 32.0);
        ui.p.fill(r, 11.0, plate(ui));
        ui.p.icon(g::PLACE, r, 14.0, c.accent);
        ui.spot(r.inset(2.0, 2.0), &format!("Back to {}", town.name), 9.0, Act::MapHome).tip = Some(format!("Back to {}", town.name));
    }
    hours(ui, time, f.map(|f| (f.start, f.last())), hour);
}

/// What words on the map stand on.
fn plate(ui: &Ui) -> Color {
    if ui.c.dark { rgb(0x10151d) } else { rgb(0xffffff) }.alpha(0.78)
}
fn chip(ui: &Ui, a: Rect, s: &str) {
    let w = ui.p.measure(s, 12.5, 600) + 28.0;
    let r = rect(a.cx() - w / 2.0, a.y + 12.0, w, 30.0);
    ui.p.fill(r, 15.0, plate(ui));
    ui.center(s, r.inset(12.0, 0.0), 12.5, 600, ui.c.text);
}

/// Play, and the time to look at.
fn hours(ui: &mut Ui, mut a: Rect, span: Option<(i64, f32)>, hour: f32) {
    let (st, c) = (ui.st, ui.c);
    let play = a.cut_left(34.0);
    a.cut_left(10.0);
    let (glyph, name) = if st.map.playing { (g::PAUSE, tr("Pause")) } else { (g::PLAY, tr("Play")) };
    let round = rect(play.x, play.y - 3.0, 34.0, 34.0);
    ui.p.fill(round, 17.0, c.track);
    ui.p.icon(glyph, round, 14.0, if span.is_some() { c.text } else { c.faint });
    let Some((start, last)) = span else {
        return ui.p.fill(rect(a.x, a.y, a.w, 28.0), 14.0, c.track);
    };
    ui.spot(round, name, 17.0, Act::MapPlay);
    let r = rect(a.x, a.y, a.w, 28.0);
    ui.slider(r, hour / last, None, "Time", Slide::Hour);
    for i in 0..=4 {
        let part = i as f32 / 4.0;
        // Under the middle of the knob when it is there.
        let x = r.x + r.h / 2.0 + (r.w - r.h) * part;
        let s = if i == 0 { "Now".to_string() } else { st.clock(minutes(start + (last * part) as i64 * 3600)) };
        let w = 76.0;
        let q = rect((x - w / 2.0).clamp(r.x, r.right() - w), r.bottom() + 4.0, w, 16.0);
        match i {
            0 => ui.text(&s, rect(r.x + 4.0, q.y, w, q.h), 11.0, 400, c.faint),
            4 => ui.right(&s, rect(r.right() - w - 4.0, q.y, w, q.h), 11.0, 400, c.faint),
            _ => ui.center(&s, q, 11.0, 400, c.faint),
        }
    }
}

fn legend(ui: &Ui, r: Rect, l: Layer) {
    let (st, c) = (ui.st, ui.c);
    ui.p.fill(r, 11.0, plate(ui));
    let stops = map::ramp(l);
    let n = (stops.len() - 1) as f32;
    let colors: Vec<_> = stops.iter().enumerate().map(|(i, s)| (i as f32 / n, s.1.alpha(1.0))).collect();
    let q = r.inset(10.0, 0.0);
    ui.p.fill_gradient(rect(q.x, r.y + 7.0, q.w, 5.0), 2.5, &colors, true);
    let (low, high) = (stops[0].0, stops[stops.len() - 1].0);
    let (low, high) = match l {
        Layer::Rain => ("Light".into(), "Heavy".into()),
        Layer::Temperature => (degrees(st, low), degrees(st, high)),
        Layer::Wind => ("Calm".into(), st.cfg.weather.speed(high)),
    };
    let t = rect(q.x, r.y + 14.0, q.w, 15.0);
    ui.text(&low, t, 10.5, 400, c.dim);
    ui.right(&high, t, 10.5, 400, c.dim);
}

/// The map itself, in the units of its view.
fn world(ui: &Ui, town: &Town, layer: Layer, now: Option<&[Spot]>, off: (f32, f32)) {
    let (st, dark) = (ui.st, ui.c.dark);
    let (Some(v), b, all) = (st.map.view, &st.map.base, ui.p.area()) else { return };
    let (water, land, ink) = if dark { (rgb(0x141d2a), rgb(0x2a3341), Color::WHITE) } else { (rgb(0xb9d6ea), rgb(0xf4f2ec), rgb(0x1c2430)) };
    ui.p.fill(all, ROUND, water);
    ui.p.areas(&b.land, land);
    ui.p.areas(&b.lakes, water);
    if let Some(now) = now {
        // Small, and made soft by enlarging it: the numbers are far apart anyway.
        let (w, h) = (132, (132.0 * v.h / v.w) as usize);
        ui.p.image(&Bitmap::new(w as u32, h as u32, map::paint(now, layer, w, h, off)), all, ROUND, 1.0);
    }
    ui.p.lines(&b.coast, 1.0, ink.alpha(0.3));
    ui.p.lines(&b.states, 0.8, ink.alpha(0.24));
    ui.p.lines(&b.countries, 1.3, ink.alpha(0.5));
    if let Some(now) = now.filter(|_| layer == Layer::Wind) {
        ui.p.lines(&arrows(now, &v, off), 1.4, ink.alpha(0.6));
    }

    // Names, the most important ones first, where there is room.
    let mut taken = vec![rect(all.right() - 50.0, 0.0, 50.0, if st.map.middle.is_some() { 124.0 } else { 84.0 }), rect(0.0, all.bottom() - 50.0, 156.0, 50.0), rect(all.right() - 150.0, all.bottom() - 18.0, 150.0, 18.0)];
    if st.map.failed || !st.map.fits() {
        taken.push(rect(all.cx() - 150.0, 8.0, 300.0, 38.0));
    }
    let number = |x: f32, y: f32| {
        let (u, w) = (x / v.w + off.0, y / v.h + off.1);
        if off != (0.0, 0.0) && !(0.0..=1.0).contains(&u.min(w)) || u.max(w) > 1.0 && off != (0.0, 0.0) {
            return None;
        }
        let n = map::value(now?, layer, u, w);
        match layer {
            Layer::Rain => (n >= 0.1).then(|| st.cfg.weather.depth(n)),
            Layer::Temperature => Some(degrees(st, n)),
            Layer::Wind => Some(st.cfg.weather.speed(n)),
        }
    };
    let (x, y) = v.at(v.home.0, v.home.1);
    // The town may be somewhere beside the map by now.
    let near = x > 10.0 && y > 36.0 && x < v.w - 10.0 && y < v.h - 10.0;
    let here = [Some(town.name.clone()), number(x, y)].into_iter().flatten().collect::<Vec<_>>().join("  ");
    let w = ui.p.measure(&here, 12.0, 600) + 18.0;
    let tag = rect((x - w / 2.0).clamp(6.0, (v.w - w - 6.0).max(6.0)), y - 33.0, w, 22.0);
    if near {
        taken.extend([tag, rect(x - 8.0, y - 10.0, 16.0, 18.0)]);
    }
    let shade = if dark { Color::BLACK } else { Color::WHITE }.alpha(0.55);
    for (name, x, y) in b.places.iter().filter(|p| p.0 != town.name) {
        let n = number(*x, *y).filter(|_| layer != Layer::Rain);
        let w = ui.p.measure(name, 11.0, 600).max(n.as_ref().map_or(0.0, |n| ui.p.measure(n, 11.0, 400))) + 4.0;
        let r = rect(x - w / 2.0, y + 3.0, w, if n.is_some() { 28.0 } else { 15.0 });
        let room = rect(r.x - 5.0, y - 5.0, r.w + 10.0, r.h + 11.0);
        if r.x < 6.0 || r.right() > v.w - 6.0 || r.bottom() > v.h - 4.0 || taken.iter().any(|t| t.x < room.right() && t.right() > room.x && t.y < room.bottom() && t.bottom() > room.y) {
            continue;
        }
        taken.push(room);
        ui.p.circle(*x, *y, 2.8, shade);
        ui.p.circle(*x, *y, 2.0, ink);
        for (s, y, weight) in [(Some(name.to_string()), r.y, 600), (n, r.y + 13.0, 400)] {
            let Some(s) = s else { continue };
            for (dx, dy) in [(-0.8, 0.0), (0.8, 0.0), (0.0, 0.9)] {
                ui.center(&s, rect(r.x + dx, y + dy, w, 15.0), 11.0, weight, shade);
            }
            ui.center(&s, rect(r.x, y, w, 15.0), 11.0, weight, ink);
        }
    }
    if near {
        ui.p.circle(x, y, 6.5, Color::WHITE);
        ui.p.circle(x, y, 4.5, ui.c.accent);
        ui.p.fill(tag, 11.0, plate(ui).alpha(0.9));
        ui.center(&here, tag, 12.0, 600, ui.c.text);
    }
    ui.right("Open-Meteo \u{b7} Natural Earth", rect(all.right() - 160.0, all.bottom() - 17.0, 151.0, 13.0), 9.0, 400, ink.alpha(0.55));
}

/// Where the wind blows to, longer where it is stronger.
fn arrows(now: &[Spot], v: &View, off: (f32, f32)) -> Vec<map::Line> {
    let mut out = vec![];
    for j in 0..map::ROWS {
        for i in (j % 2..map::COLS).step_by(2) {
            let (x, y) = (v.w * (i as f32 / (map::COLS - 1) as f32 - off.0), v.h * (j as f32 / (map::ROWS - 1) as f32 - off.1));
            if x < 14.0 || y < 14.0 || x > v.w - 14.0 || y > v.h - 14.0 {
                continue;
            }
            let s = now[1 + j * map::COLS + i];
            let long = (s.wind * 0.35).clamp(3.0, 11.0);
            let (dy, dx) = (s.from + 90.0).to_radians().sin_cos();
            let at = |along: f32, across: f32| (x + dx * along - dy * across, y + dy * along + dx * across);
            out.push(vec![at(-long, 0.0), at(long, 0.0)]);
            out.push(vec![at(long - 4.0, 3.2), at(long, 0.0), at(long - 4.0, -3.2)]);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wind_from_the_west_points_east() {
        let v = View { lat: 0.0, lon: 0.0, home: (0.0, 0.0), zoom: 1, w: W, h: 320.0 };
        let now = vec![Spot { wind: 20.0, from: 270.0, ..Default::default() }; 1 + map::COLS * map::ROWS];
        let a = &arrows(&now, &v, (0.0, 0.0))[0];
        assert!(a[1].0 > a[0].0 + 5.0 && (a[1].1 - a[0].1).abs() < 0.01, "{a:?}");
    }
    #[test]
    fn fits_on_small_screens() {
        for h in [500.0, 640.0, 720.0, 1080.0] {
            let s = size(Ctx { apps: 0, monitor: 0, w: 1000.0, h });
            assert!(s.1 <= h - 90.0 || h < 540.0, "{h} {s:?}");
        }
    }
}
