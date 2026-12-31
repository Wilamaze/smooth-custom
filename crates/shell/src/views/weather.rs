//! The forecast: a sky with the chosen day on it, and what is known of that day. What moves on it is in `compose::sky`.
use super::bar::degrees;
use super::widgets::{sky_name, weather_foot};
use crate::state::*;
use crate::ui::*;
use smooth_compose::sky::{icon, Air, Card, Word};
use smooth_compose::Align;
use smooth_core::color::Color;
use smooth_core::feeds::Sky;
use smooth_core::i18n::{capital, percent, tr, weekday, weekday_short};
use smooth_core::{rect, Rect};

const PAD: f32 = 14.0;
const SKY: f32 = 258.0;
const DAYS: f32 = 60.0;
pub const SIZE: (f32, f32) = (404.0, 2.0 * PAD + SKY + 10.0 + 52.0 + 8.0 + 92.0 + 10.0 + 34.0);
/// The strip above the map.
pub const HEAD: f32 = 76.0;
const INK: Color = Color::WHITE;

fn air(s: Sky) -> Air {
    match s {
        Sky::Clear => Air::Clear,
        Sky::Partly => Air::Partly,
        Sky::Cloudy => Air::Cloudy,
        Sky::Fog => Air::Fog,
        Sky::Rain => Air::Rain,
        Sky::Snow => Air::Snow,
        Sky::Storm => Air::Storm,
    }
}
fn by_day(hour: u8, sun: Option<(i64, i64)>) -> bool {
    let (up, down) = sun.unwrap_or((6 * 60, 21 * 60));
    (up..down).contains(&(hour as i64 * 60 + 30))
}

/// The sky in the colours of the panel it is on: its own, only calmer, so it goes with all the rest. A light panel has
/// room for the full ones.
fn ground(ui: &Ui, a: Air, day: bool) -> (Color, Color) {
    let (top, low) = smooth_compose::sky::colors(a, day);
    if !ui.c.dark {
        return (top, low);
    }
    let calm = |c: Color, t: f32| c.mix(ui.c.solid.alpha(1.0), t);
    (calm(top, 0.62), calm(low, 0.44))
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(PAD, PAD);
    weather_foot(ui, a.cut_bottom(34.0), false);
    a.cut_bottom(10.0);
    let Some(w) = &st.weather else { return };
    let town = st.cfg.weather.town.as_ref().map_or("", |t| t.name.as_str());
    let shown = w.days.len().min(st.cfg.weather.days);
    let n = st.sky_day.min(shown.saturating_sub(1));
    let more = w.more.get(n).cloned().unwrap_or_default();
    let day = w.days.get(n);
    // Today it is what is outside right now.
    let (sky, light, temp) = match day {
        Some(d) if n > 0 => (d.3, true, d.2),
        _ => (w.sky, w.day, w.temp),
    };
    let card = a.cut_top(SKY.min(a.h));
    let q = ui.round();
    let mut strip = rect(card.x + 12.0, card.bottom() - 12.0 - DAYS, card.w - 24.0, DAYS);
    let left = rect(card.x + 22.0, card.y + 16.0, card.w * 0.62, card.h);
    let word = |key, text: String, y: f32, h: f32, size: f32, weight, alpha: f32, each| Word { key, text, at: rect(left.x, left.y + y, left.w, h), style: Ui::style(size, weight, INK.alpha(alpha), Align::Left), each };
    let name = day.filter(|_| n > 0).map_or(tr("Today").to_string(), |d| capital(weekday(d.0.weekday())));
    let limits = day.map_or(String::new(), |d| format!("H: {}   L: {}", degrees(st, d.2), degrees(st, d.1)));
    let round = (q * 0.8).clamp(4.0, 20.0);
    ui.p.fill(strip, round, Color::BLACK.alpha(0.16));
    strip = strip.inset(4.0, 4.0);
    let cells = strip.columns(shown.max(1), 2.0);
    ui.out.sky = Some(Card {
        r: card,
        round: q,
        air: air(sky),
        day: light,
        ground: ground(ui, air(sky), light),
        pick: if ui.c.dark { ui.c.accent } else { INK.alpha(0.3) },
        icon: rect(card.right() - 112.0, card.y + 40.0, 86.0, 86.0),
        words: vec![
            word("town", town.into(), 0.0, 24.0, 17.0, 600, 1.0, false),
            word("day", name, 23.0, 20.0, 13.5, 400, 0.85, false),
            word("temp", degrees(st, temp), 40.0, 84.0, 66.0, 600, 1.0, true),
            word("sky", sky_name(sky).into(), 124.0, 22.0, 15.0, 600, 1.0, false),
            word("limits", limits, 145.0, 20.0, 13.0, 400, 0.85, false),
        ],
        tab: cells.get(n).map(|r| (*r, (round - 3.0).max(0.0))),
    });
    // The page itself has no words for these; what reads it out gets them here.
    for (i, (r, d)) in cells.into_iter().zip(&w.days).enumerate() {
        let short = weekday_short(d.0.weekday());
        icon(ui.p, rect(r.cx() - 11.0, r.y + 6.0, 22.0, 22.0), air(if i == 0 { w.sky } else { d.3 }), i > 0 || w.day);
        ui.center(&capital(short), rect(r.x, r.y + 30.0, r.w, 18.0), 12.5, 600, if i == n && c.dark { c.on_accent } else { INK.alpha(if i == n { 1.0 } else { 0.86 }) });
        let s = ui.spot(r, &capital(weekday(d.0.weekday())), (round - 3.0).max(0.0), Act::SkyDay(i));
        s.detail = format!("{}, {}, {}", sky_name(d.3), degrees(st, d.2), degrees(st, d.1));
        s.role = Role::Radio(i == n);
    }
    a.cut_top(10.0);

    let clock = |m: Option<i64>| m.map_or("\u{2013}".into(), |m| st.clock(m));
    let facts = if n == 0 {
        [(tr("Feels like"), degrees(st, w.feels)), (tr("Wind"), st.cfg.weather.speed(w.wind)), (tr("Humidity"), percent(w.humidity.round())), ("Sunset", clock(more.sun.map(|s| s.1)))]
    } else {
        [(tr("Rain"), percent(more.rain.round())), (tr("Wind"), st.cfg.weather.speed(more.wind)), ("Sunrise", clock(more.sun.map(|s| s.0))), ("Sunset", clock(more.sun.map(|s| s.1)))]
    };
    let row = a.cut_top(52.0);
    ui.card(row);
    for (r, (l, v)) in row.inset(ui.side(row.h, 12.0) - 8.0, 8.0).columns(4, 0.0).into_iter().zip(facts) {
        ui.center(l, rect(r.x, r.y, r.w, 16.0), 11.0, 400, c.dim);
        ui.center(&v, rect(r.x, r.y + 17.0, r.w, 19.0), 13.5, 600, c.text);
    }
    a.cut_top(8.0);
    let hours = a.cut_top(92.0);
    ui.card(hours);
    // The rest of today, or from morning to night.
    let list: Vec<_> = if n == 0 { w.hours.iter().step_by(st.cfg.weather.step).take(7).copied().collect() } else { more.hours.iter().filter(|h| h.0 % 3 == 0 && h.0 >= 3).take(7).copied().collect() };
    for (r, (h, t, s, rain)) in hours.inset(ui.side(hours.h, 14.0) - 6.0, 8.0).columns(7, 0.0).into_iter().zip(list) {
        ui.center(&st.clock(h as i64 * 60), rect(r.x, r.y, r.w, 16.0), 10.8, 400, c.faint);
        icon_on(ui, rect(r.cx() - 12.0, r.y + 17.0, 24.0, 24.0), s, by_day(h, more.sun));
        ui.center(&degrees(st, t), rect(r.x, r.y + 43.0, r.w, 18.0), 13.0, 600, c.text);
        ui.center(&if rain >= 10.0 { percent(rain.round()) } else { String::new() }, rect(r.x, r.y + 61.0, r.w, 14.0), 10.5, 400, c.accent);
    }
}
/// White clouds cannot be seen on a light panel.
pub fn icon_on(ui: &mut Ui, r: Rect, s: Sky, day: bool) {
    if ui.c.dark {
        icon(ui.p, r, air(s), day);
    } else {
        let k = r.inset(-1.0, -1.0);
        ui.p.fill(k, 8.0, smooth_compose::sky::colors(air(s), day).1);
        icon(ui.p, r.inset(2.5, 2.5), air(s), day);
    }
}

/// A small sky for above the map. It goes along with the hour that is shown there.
pub fn head(ui: &mut Ui, r: Rect, when: &str, hour: usize) {
    let st = ui.st;
    let town = st.cfg.weather.town.as_ref().map_or("", |t| t.name.as_str());
    let Some(w) = &st.weather else { return ui.text(town, r, 15.0, 600, ui.c.text) };
    let sun = w.more.first().and_then(|m| m.sun);
    let (sky, light, temp) = match w.hours.get(hour).filter(|_| hour > 0) {
        Some(h) => (h.2, by_day(h.0, sun), h.1),
        None => (w.sky, w.day, w.temp),
    };
    let q = ui.round().min(r.h / 2.0);
    let x = r.x + ui.side(r.h, 18.0).max(18.0);
    let word = |key, text: String, at: Rect, size, weight, alpha: f32, align, each| Word { key, text, at, style: Ui::style(size, weight, INK.alpha(alpha), align), each };
    let number = degrees(st, temp);
    let wide = ui.p.measure(&number, 36.0, 600);
    let right = r.right() - 92.0;
    ui.out.sky = Some(Card {
        r,
        round: q,
        air: air(sky),
        day: light,
        ground: ground(ui, air(sky), light),
        pick: if ui.c.dark { ui.c.accent } else { INK.alpha(0.3) },
        icon: rect(r.right() - 78.0, r.y + 10.0, 56.0, 56.0),
        words: vec![
            word("town", town.into(), rect(x, r.y + 15.0, right - wide - 16.0 - x, 24.0), 17.0, 600, 1.0, Align::Left, false),
            word("day", format!("{when}  \u{b7}  {}", sky_name(sky)), rect(x, r.y + 39.0, right - wide - 16.0 - x, 20.0), 13.0, 400, 0.88, Align::Left, false),
            word("temp", number, rect(right - wide, r.y, wide + 8.0, r.h), 36.0, 600, 1.0, Align::Left, true),
        ],
        tab: None,
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn night_and_day() {
        assert!(by_day(12, None) && !by_day(23, None) && !by_day(5, Some((400, 1000))) && by_day(7, Some((400, 1000))));
    }
}
