//! The home panel laid out in tiles: the timer as a ring, what is to be done, how the PC is doing, the week.
use super::bar::{load_color, percent};
use crate::state::*;
use crate::ui::*;
use smooth_core::config::{Design, Island};
use smooth_core::date::{clock, countdown, minutes};
use smooth_core::i18n::{long_date, month_year, tr, weekday_short};
use smooth_core::{Rect, rect};

const GAP: f32 = 8.0;
const TOP: f32 = 158.0;
const PC: f32 = 100.0;
const LINKS: f32 = 44.0;
const TODO: f32 = 27.0;
/// The week without what is planned: its name, the days, and the field to add something.
const WEEK: f32 = 10.0 + 28.0 + 4.0 + 52.0 + 6.0 + 6.0 + 34.0 + 12.0;
const EVENT: f32 = 28.0;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Row {
    Top,
    Pc,
    /// So many of the things planned for the day.
    Week(usize),
    Links,
}
fn high(r: Row) -> f32 {
    match r {
        Row::Top => TOP,
        Row::Pc => PC,
        Row::Week(n) => WEEK + n.max(1) as f32 * EVENT,
        Row::Links => LINKS,
    }
}
fn all(rows: &[Row]) -> f32 {
    rows.iter().map(|r| high(*r) + GAP).sum()
}
/// What there is room for, from the top. A low screen first goes without what can be seen elsewhere.
fn rows(st: &State, room: f32) -> Vec<Row> {
    let h = &st.cfg.home;
    let mut v = vec![];
    if h.timer || h.todo {
        v.push(Row::Top);
    }
    v.push(Row::Pc);
    if h.calendar {
        v.push(Row::Week(st.agenda(st.day).len().min(3)));
    }
    if h.stash || h.notifications {
        v.push(Row::Links);
    }
    while all(&v) > room {
        if let Some(Row::Week(n)) = v.iter_mut().find(|r| matches!(r, Row::Week(n) if *n > 1)) {
            *n -= 1;
        } else if let Some(i) = [Row::Pc, Row::Links].iter().find_map(|x| v.iter().position(|r| r == x)) {
            v.remove(i);
        } else {
            break;
        }
    }
    v
}
/// The height of all of it, with a gap below each.
pub fn height(st: &State, room: f32) -> f32 {
    all(&rows(st, room))
}

pub fn draw(ui: &mut Ui, mut a: Rect, room: f32) {
    let st = ui.st;
    let h = &st.cfg.home;
    for row in rows(st, room) {
        let r = a.cut_top(high(row));
        a.cut_top(GAP);
        match row {
            Row::Top => {
                let mut cells = r.columns(h.timer as usize + h.todo as usize, GAP).into_iter();
                if let Some(q) = cells.next().filter(|_| h.timer) {
                    timer(ui, q);
                }
                if let Some(q) = if h.timer { cells.next() } else { Some(r) }.filter(|_| h.todo) {
                    todo(ui, q);
                }
            }
            Row::Pc => pc(ui, r),
            Row::Week(n) => week(ui, r, n),
            Row::Links => links(ui, r),
        }
    }
}

fn timer(ui: &mut Ui, r: Rect) {
    let (st, c) = (ui.st, ui.c);
    ui.card(r);
    let mut a = r.inset(14.0, 12.0);
    let ring = a.cut_left(100.0);
    a.cut_left(12.0);
    let (x, y) = (ring.cx(), ring.cy());
    let inner = ring.center(76.0, 28.0).offset(0.0, -7.0);
    let below = rect(ring.x, inner.bottom() - 1.0, ring.w, 16.0);
    let col = a.center(a.w.min(120.0), 3.0 * 32.0 + 2.0 * 6.0);
    match &st.timer {
        Some(t) => {
            let left = t.left().as_secs_f32();
            ui.p.ring(x, y, 46.0, 7.0, left / t.total.max(1) as f32, c.accent, c.track);
            let words = countdown(left.ceil() as i64);
            ui.center(&words, inner, if words.len() > 5 { 17.0 } else { 21.0 }, 600, c.text);
            ui.center(
                if t.paused.is_some() {
                    tr("Paused")
                } else if t.focus {
                    tr("Focus")
                } else {
                    tr("Timer")
                },
                below,
                11.5,
                400,
                c.dim,
            );
            let mut b = col.center(col.w, 2.0 * 32.0 + 6.0);
            let (gl, l) = if t.paused.is_some() { (g::PLAY, tr("Resume")) } else { (g::PAUSE, tr("Pause")) };
            for (gl, l, kind, act) in [(gl, l, Kind::Primary, Act::TimerPause), (g::STOP, tr("End"), Kind::Normal, Act::TimerStop)] {
                side(ui, b.cut_top(32.0), gl, l, kind, act);
                b.cut_top(6.0);
            }
        }
        None => {
            let m = st.cfg.home.focus_minutes;
            ui.p.ring(x, y, 46.0, 7.0, 0.0, c.track, c.track);
            ui.center(&countdown(m * 60), inner, 21.0, 600, c.text);
            ui.center(tr("Focus"), below, 11.5, 400, c.dim);
            let mut b = col;
            side(ui, b.cut_top(32.0), g::FOCUS, tr("Focus"), Kind::Primary, Act::Focus);
            for n in [5, 15] {
                b.cut_top(6.0);
                let words = format!("{n} {}", tr("min"));
                ui.button(b.cut_top(32.0), None, &words, Kind::Normal, Act::Timer(n * 60)).label = format!("{} {words}", tr("Timer"));
            }
        }
    }
}
/// With its symbol, as long as the words fit next to it.
fn side(ui: &mut Ui, r: Rect, glyph: char, label: &str, kind: Kind, act: Act) {
    let fits = ui.p.measure(label, 13.0, 600) + 34.0 < r.w;
    ui.button(r, fits.then_some(glyph), label, kind, act);
}

fn todo(ui: &mut Ui, r: Rect) {
    let (st, c) = (ui.st, ui.c);
    ui.card(r);
    let s = ui.side(r.h, 12.0);
    let mut a = r.inset(s, (s * 0.6).clamp(10.0, 12.0).floor());
    let mut head = a.cut_top(20.0);
    let open = st.todos.iter().filter(|t| !t.done).count();
    if open > 0 {
        ui.right(&open.to_string(), head.cut_right(30.0), 12.5, 600, c.accent);
    }
    ui.text(tr("To do"), head, 13.0, 600, c.text);
    a.cut_top(2.0);
    ui.field(a.cut_bottom(30.0), Field::Todo, tr("Add a to-do"), None, 12.5);
    a.cut_bottom(5.0);
    if st.todos.is_empty() {
        ui.center(tr("All done"), a, 12.5, 400, c.faint);
    } else {
        ui.out.body = Some((a, st.todos.len() as f32 * TODO));
    }
}
/// All of them, in a list that can be scrolled.
pub fn body(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area();
    for (i, t) in st.todos.iter().enumerate() {
        let mut r = a.cut_top(TODO);
        let s = ui.spot(rect(r.x, r.y + 1.0, r.w, r.h - 2.0), &t.text, 8.0, Act::TodoDone(i));
        s.role = Role::Toggle(t.done);
        r.cut_left(4.0);
        let b = r.cut_left(17.0).center(16.0, 16.0);
        let q = ui.lit_round(5.0);
        if t.done {
            ui.p.fill(b, q, c.accent);
            ui.p.icon(g::CHECK, b, 10.0, c.on_accent);
        } else {
            ui.p.stroke(b, q, 1.5, c.faint);
        }
        r.cut_left(8.0);
        if t.done {
            ui.icon_button(r.cut_right(24.0).center(22.0, 22.0), g::CLOSE, tr("Delete"), Act::TodoDelete(i));
        }
        ui.text(&t.text, r, 12.5, 400, if t.done { c.faint } else { c.text });
    }
}

fn pc(ui: &mut Ui, r: Rect) {
    let (st, c) = (ui.st, ui.c);
    let s = &st.stats;
    ui.card(r);
    let mut v = [
        (tr("Memory"), if s.mem_total > 0 { s.mem_used as f32 / s.mem_total as f32 } else { 0.0 }, Island::Memory),
        (tr("Processor"), s.cpu, Island::Cpu),
        (tr("Disk"), s.disks.first().filter(|d| d.total > 0).map_or(0.0, |d| 1.0 - d.free as f32 / d.total as f32), Island::Disk),
    ]
    .map(|(name, v, i)| (name, v, v, i))
    .to_vec();
    // The one that is closest to its end.
    let ai = smooth_core::usage::seats(&st.cfg.ai, &st.accounts);
    let ai = st.accounts.iter().zip(ai).filter(|x| x.1 != smooth_core::config::Seat::Hidden).filter_map(|(p, _)| Some((p.name.as_str(), p.main(st.cfg.ai.number, super::bar::utc(st))?.used / 100.0)));
    if let Some((name, used)) = ai.max_by(|a, b| a.1.total_cmp(&b.1)) {
        v.push((name, st.cfg.ai.shown(used), used, Island::Ai));
    }
    for (q, (name, shown, load, i)) in r.inset(6.0, 0.0).columns(v.len(), 0.0).into_iter().zip(v) {
        let ring = rect(q.x, q.y + 11.0, q.w, 54.0);
        ui.p.ring(ring.cx(), ring.cy(), 24.0, 5.0, shown, load_color(&c, load), c.track);
        ui.center(&percent(shown), ring, 12.5, 600, c.text);
        ui.center(name, rect(q.x + 2.0, ring.bottom() + 6.0, q.w - 4.0, 18.0), 12.0, 400, c.dim);
        let round = ui.lit_round((ui.round() - 4.0).max(0.0));
        ui.spot(q.inset(2.0, 6.0), &format!("{name}, {}", percent(shown)), round, Act::Open(What::Widget(i)));
    }
}

fn week(ui: &mut Ui, r: Rect, events: usize) {
    let (st, c) = (ui.st, ui.c);
    let today = st.today();
    ui.card(r);
    let mut a = r.inset(ui.side(r.h, 12.0), 0.0);
    a.cut_top(10.0);
    let mut head = a.cut_top(28.0);
    a.cut_top(4.0);
    ui.icon_button(head.cut_right(28.0).center(26.0, 26.0), g::RIGHT, tr("Later"), Act::Day(st.day.add(7)));
    ui.icon_button(head.cut_right(28.0).center(26.0, 26.0), g::LEFT, tr("Earlier"), Act::Day(st.day.add(-7)));
    if st.day != today {
        ui.button(head.cut_right(68.0).inset(2.0, 1.0), None, tr("Today"), Kind::Normal, Act::Day(today));
    }
    ui.text(&month_year(st.day), head, 13.5, 600, c.text);
    let first = st.day.week_start(st.cfg.general.week_starts_monday);
    for (i, q) in a.cut_top(52.0).columns(7, 4.0).into_iter().enumerate() {
        let d = first.add(i as i64);
        let (on, n) = (d == st.day, st.agenda(d).len().min(3));
        let round = ui.small_round(q.h).min(if ui.d == Design::Bubble { 20.0 } else { 12.0 });
        if on {
            ui.p.fill(q, round, c.accent);
        } else if d == today {
            ui.p.stroke(q.inset(0.7, 0.7), round, 1.4, c.accent);
        }
        let (ink, dim) = if on { (c.on_accent, c.on_accent.alpha(0.75)) } else { (c.text, c.dim) };
        ui.center(weekday_short(d.weekday()).trim_end_matches('.'), rect(q.x, q.y + 6.0, q.w, 15.0), 11.0, 400, dim);
        ui.center(&d.d.to_string(), rect(q.x, q.y + 20.0, q.w, 20.0), 14.5, 600, ink);
        for k in 0..n {
            ui.p.circle(q.cx() + (k as f32 - (n as f32 - 1.0) / 2.0) * 5.0, q.bottom() - 7.5, 1.7, if on { c.on_accent } else { c.accent });
        }
        let s = ui.spot(q, &long_date(d), round, Act::Day(d));
        s.role = Role::Radio(on);
    }
    a.cut_top(6.0);
    let list = st.agenda(st.day);
    if list.is_empty() {
        ui.text(tr("Nothing planned"), a.cut_top(EVENT).inset(4.0, 0.0), 12.5, 400, c.dim);
    }
    for (i, (start, end, title, _, own)) in list.iter().take(events).enumerate() {
        let mut q = a.cut_top(EVENT);
        let whole = end - start >= 86400 || minutes(*start) == 0 && (own.is_some() || end > start && minutes(*end) == 0);
        let past = if whole { st.day < today } else { *end.max(start) < st.now };
        ui.p.fill(rect(q.x + 3.0, q.y + 6.0, 3.0, q.h - 12.0), 1.5, if past { c.faint } else { c.accent });
        q.cut_left(14.0);
        ui.text(&if whole { tr("All day").to_string() } else { clock(minutes(*start), st.h24()) }, q.cut_left(60.0), 12.0, 600, c.dim);
        if let Some(k) = own {
            ui.icon_button(q.cut_right(26.0).center(24.0, 24.0), g::CLOSE, tr("Delete"), Act::EventDelete(*k));
        }
        if i + 1 == events && list.len() > events {
            ui.right(&format!("+{}", list.len() - events), q.cut_right(34.0).inset(6.0, 0.0), 12.0, 600, c.dim);
        }
        ui.text(title, q, 12.5, 400, if past { c.dim } else { c.text });
    }
    let hint = if st.day == today { tr("Add to today: lunch 13:00") } else { tr("Add to this day: lunch 13:00") };
    ui.field(rect(a.x, r.bottom() - 12.0 - 34.0, a.w, 34.0), Field::Agenda, hint, Some(g::ADD), 12.5);
}

/// Where the rest of the usual panel is.
fn links(ui: &mut Ui, r: Rect) {
    let (st, c) = (ui.st, ui.c);
    let h = &st.cfg.home;
    let all = [(h.stash, g::STASH, tr("Stash"), st.stash.items.len(), What::Clips), (h.notifications, g::BELL, tr("Notifications"), st.unread(), What::Widget(Island::Alerts))];
    let all: Vec<_> = all.into_iter().filter(|x| x.0).collect();
    for (q, (_, glyph, name, n, what)) in r.columns(all.len(), GAP).into_iter().zip(all) {
        ui.card(q);
        let mut a = q.inset(ui.side(q.h, 14.0), 0.0);
        ui.p.icon(glyph, a.cut_left(18.0), 14.0, c.dim);
        a.cut_left(8.0);
        ui.p.icon(g::RIGHT, a.cut_right(10.0), 9.0, c.faint);
        a.cut_right(8.0);
        if n > 0 {
            ui.right(&n.to_string(), a.cut_right(30.0), 12.5, 600, c.dim);
        }
        ui.text(name, a, 13.0, 600, c.text);
        ui.spot(q, &format!("{name}, {n}"), ui.round().min(q.h / 2.0), Act::Open(what));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tiles_fit_on_every_screen() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let st = State::new(Default::default(), look);
        for room in [900.0, 700.0, 560.0, 470.0] {
            assert!(height(&st, room) <= room, "{room}: {:?}", rows(&st, room));
        }
        assert_eq!(rows(&st, 900.0), [Row::Top, Row::Pc, Row::Week(0), Row::Links]);
        assert_eq!(rows(&st, 1.0), [Row::Top, Row::Week(0)]);
    }
}
