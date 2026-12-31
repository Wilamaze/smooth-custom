//! Alt+Tab: live pictures of every window, numbered, filtered by typing.
use crate::state::*;
use crate::ui::*;
use smooth_core::config::Switching;
use smooth_core::i18n::tr;
use smooth_core::{rect, Rect};

const PAD: f32 = 16.0;
const HEAD: f32 = 32.0;

/// Columns and tile size for `n` windows on this screen.
fn grid(n: usize, ctx: Ctx) -> (usize, f32, f32) {
    let n = n.max(1);
    let room = (ctx.w * 0.86 - 2.0 * PAD, ctx.h * 0.74 - 2.0 * PAD);
    let tile = |cols: usize| (room.0 / cols as f32).min(330.0).min((room.1 / n.div_ceil(cols) as f32 - HEAD) * 1.6);
    // As big as possible while everything fits. Several ways to do that: rather wide than tall, and full rows.
    let most = (1..=n.min(9)).map(tile).fold(0.0, f32::max);
    let shape = |cols: usize| {
        let rows = n.div_ceil(cols);
        let wide = cols as f32 * most / (rows as f32 * (most / 1.6 + HEAD));
        (wide / 2.2).ln().abs() + 0.3 * (cols * rows - n) as f32
    };
    let cols = (1..=n.min(9)).filter(|c| tile(*c) > most - 0.5).min_by(|a, b| shape(*a).total_cmp(&shape(*b))).unwrap_or(1);
    (cols, most, most / 1.6 + HEAD)
}

/// Column and row of the `i`th of `n` windows. A last row that is not full stands in the middle.
fn cell(i: usize, n: usize, cols: usize) -> (f32, f32) {
    let row = i / cols;
    let free = cols - (n - row * cols).min(cols);
    ((i % cols) as f32 + free as f32 / 2.0, row as f32)
}

pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    let n = st.switch.len();
    let filter = if st.draft(Field::Filter).is_empty() { 0.0 } else { 40.0 };
    if n == 0 {
        return (380.0, 130.0 + filter);
    }
    let (w, h) = match st.cfg.tools.switching {
        Switching::Grid => {
            let (cols, w, h) = grid(n, ctx);
            ((cols as f32 * w).max(260.0 - 2.0 * PAD), n.div_ceil(cols) as f32 * h)
        }
        Switching::Strip => (n as f32 * strip(n, ctx), strip(n, ctx) / 1.6 + HEAD),
        Switching::Carousel => {
            let k = turn(ctx);
            (k * TURN.0, k * TURN.1 + 44.0)
        }
        Switching::List => (LIST + 12.0 + look(ctx), (look(ctx) / 1.6).max(5.0 * LINE)),
        Switching::Icons => {
            let cols = icons(n, ctx);
            ((cols as f32 * ICON).max(220.0), n.div_ceil(cols) as f32 * ICON + 28.0)
        }
    };
    (w + 2.0 * PAD, h + 2.0 * PAD + filter)
}

/// One row: how wide each window is.
fn strip(n: usize, ctx: Ctx) -> f32 {
    ((ctx.w * 0.92 - 2.0 * PAD) / n as f32).clamp(24.0, 300.0)
}
/// The carousel at its full size, and how much smaller it has to be here.
const TURN: (f32, f32) = (1130.0, 330.0);
fn turn(ctx: Ctx) -> f32 {
    ((ctx.w * 0.9 - 2.0 * PAD) / TURN.0).min((ctx.h * 0.6) / TURN.1).min(1.0)
}
/// Places in the carousel by how far a window is from the chosen one.
fn on_wheel(by: isize) -> Rect {
    let (w, x) = match by.abs() {
        0 => (500.0, 0.0),
        1 => (208.0, 364.0),
        _ => (88.0, 520.0),
    };
    let h = w / 1.6;
    rect(TURN.0 / 2.0 + x * by.signum() as f32 - w / 2.0, TURN.1 / 2.0 - h / 2.0, w, h)
}
/// Which windows are on it, and how far away. No window is there twice.
fn wheel(n: usize, at: usize) -> Vec<(usize, isize)> {
    let mut out: Vec<(usize, isize)> = vec![];
    for by in [0isize, 1, -1, 2, -2] {
        let i = (at as isize + by).rem_euclid(n as isize) as usize;
        if !out.iter().any(|o| o.0 == i) {
            out.push((i, by));
        }
    }
    out
}
const LIST: f32 = 330.0;
const LINE: f32 = 42.0;
fn look(ctx: Ctx) -> f32 {
    (ctx.w * 0.86 - 2.0 * PAD - LIST - 12.0).clamp(200.0, 620.0)
}
const ICON: f32 = 84.0;
fn icons(n: usize, ctx: Ctx) -> usize {
    n.min(((ctx.w * 0.86 - 2.0 * PAD) / ICON) as usize).max(1)
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(PAD, PAD);
    if !st.draft(Field::Filter).is_empty() {
        let mut f = a.cut_top(34.0);
        a.cut_top(6.0);
        ui.p.icon(g::SEARCH, f.cut_left(28.0), 14.0, c.dim);
        ui.edit(f, Field::Filter, "", 14.0);
    }
    if st.switch.is_empty() {
        return ui.empty(a, g::WINDOW, tr("No windows"), if st.draft(Field::Filter).is_empty() { "" } else { tr("Nothing matches") });
    }
    match st.cfg.tools.switching {
        Switching::Grid | Switching::Strip => {}
        s => return other(ui, a, s),
    }
    let n = st.switch.len();
    let (cols, w, h) = if st.cfg.tools.switching == Switching::Strip { (n, strip(n, ui.ctx), a.h) } else { grid(n, ui.ctx) };
    let left = a.cx() - cols as f32 * w / 2.0;
    for (i, hwnd) in st.switch.iter().enumerate() {
        let Some(win) = st.wins.iter().find(|x| x.hwnd == *hwnd) else { continue };
        let id = st.owner.get(hwnd).cloned().unwrap_or_default();
        let (x, y) = cell(i, st.switch.len(), cols);
        let r = rect(left + x * w, a.y + y * h, w, h).inset(4.0, 4.0);
        let on = i == st.selected;
        if on {
            ui.out.ring = Some((r, ui.lit_round(16.0)));
        }
        let s = ui.spot(r, &win.title, 16.0, Act::Window(*hwnd));
        s.role = Role::Radio(on);
        s.glow = None;
        let mut t = rect(r.x + 10.0, r.y + 5.0, r.w - 14.0, 22.0);
        ui.picture(&IconRef::App(id.clone()), t.cut_left(18.0).center(17.0, 17.0));
        t.cut_left(7.0);
        if i < 9 {
            ui.center(&(i + 1).to_string(), t.cut_right(18.0), 11.0, 600, c.faint);
        }
        ui.text(&win.title, t, 12.0, if on { 600 } else { 400 }, if on { c.text } else { c.dim });
        let shot = rect(r.x + 7.0, r.y + 30.0, r.w - 14.0, r.h - 37.0);
        ui.p.fill(shot, 11.0, c.card);
        if win.minimized {
            // The window manager keeps the last picture of it, which covers this. One that was never open has none.
            ui.picture(&IconRef::App(id), shot.center(48.0, 48.0));
        }
        // The chosen one comes a little closer.
        let by = if on { (shot.w * 0.016).min(4.5) } else { 0.0 };
        ui.out.thumbs.push((*hwnd, shot.inset(-by, -by / 1.6)));
    }
}

/// A window as a picture, with its icon until there is one.
fn shot(ui: &mut Ui, r: Rect, i: usize) {
    let st = ui.st;
    let hwnd = st.switch[i];
    let id = st.owner.get(&hwnd).cloned().unwrap_or_default();
    ui.p.fill(r, 11.0, ui.c.card);
    if st.wins.iter().any(|w| w.hwnd == hwnd && w.minimized) {
        let k = (r.h * 0.4).min(48.0);
        ui.picture(&IconRef::App(id), r.center(k, k));
    }
    ui.out.thumbs.push((hwnd, r));
}
fn other(ui: &mut Ui, mut a: Rect, style: Switching) {
    let (st, c) = (ui.st, ui.c);
    let n = st.switch.len();
    let at = st.selected.min(n - 1);
    let title = |i: usize| st.wins.iter().find(|w| w.hwnd == st.switch[i]).map_or("", |w| w.title.as_str());
    let icon = |i: usize| IconRef::App(st.owner.get(&st.switch[i]).cloned().unwrap_or_default());
    let spot = |ui: &mut Ui, r: Rect, i: usize, q: f32| {
        let s = ui.spot(r, title(i), q, Act::Window(st.switch[i]));
        s.role = Role::Radio(i == at);
        s.glow = None;
    };
    match style {
        Switching::Carousel => {
            let k = turn(ui.ctx);
            let mut foot = a.cut_bottom(44.0);
            for (i, by) in wheel(n, at) {
                let r = on_wheel(by);
                let r = rect(a.x + r.x * k, a.y + r.y * k, r.w * k, r.h * k);
                if by == 0 {
                    ui.out.ring = Some((r.inset(-5.0, -5.0), ui.lit_round(16.0)));
                }
                shot(ui, r, i);
                spot(ui, r, i, 11.0);
            }
            foot.cut_top(8.0);
            let w = (ui.p.measure(title(at), 14.0, 600) + 28.0).min(foot.w);
            let mut t = foot.center(w, 24.0);
            ui.picture(&icon(at), t.cut_left(20.0).center(18.0, 18.0));
            t.cut_left(8.0);
            ui.text(title(at), t, 14.0, 600, c.text);
        }
        Switching::List => {
            let mut list = a.cut_left(LIST);
            a.cut_left(12.0);
            // The chosen one is always among those that are seen.
            let room = ((list.h / LINE) as usize).max(1);
            let from = at.saturating_sub(room - 1).max(at.saturating_sub(room / 2)).min(n.saturating_sub(room));
            for i in from..n.min(from + room) {
                let r = list.cut_top(LINE).inset(0.0, 2.0);
                if i == at {
                    ui.p.fill(r, 11.0, c.raised);
                    ui.out.ring = Some((r, ui.lit_round(11.0)));
                }
                spot(ui, r, i, 11.0);
                let mut q = r.inset(11.0, 0.0);
                ui.picture(&icon(i), q.cut_left(22.0).center(20.0, 20.0));
                q.cut_left(10.0);
                if i < 9 {
                    ui.center(&(i + 1).to_string(), q.cut_right(16.0), 11.0, 600, c.faint);
                }
                ui.text(title(i), q, 13.0, if i == at { 600 } else { 400 }, if i == at { c.text } else { c.dim });
            }
            shot(ui, a, at);
            spot(ui, a, at, 11.0);
        }
        _ => {
            let cols = icons(n, ui.ctx);
            let foot = a.cut_bottom(24.0);
            let left = a.cx() - cols as f32 * ICON / 2.0;
            for i in 0..n {
                let (x, y) = cell(i, n, cols);
                let r = rect(left + x * ICON, a.y + y * ICON, ICON, ICON).inset(5.0, 5.0);
                if i == at {
                    ui.p.fill(r, 18.0, c.raised);
                    ui.out.ring = Some((r, ui.lit_round(18.0)));
                }
                spot(ui, r, i, 18.0);
                let app = st.owner.get(&st.switch[i]).cloned().unwrap_or_default();
                let drawn = match st.icon(&app) {
                    Some(b) => Drawn::Icon(b, 1.0),
                    None => Drawn::Letter(st.app_name(&app)),
                };
                let key = format!("switch {}", st.switch[i]);
                ui.out.chosen = if i == at { Some(key.clone()) } else { ui.out.chosen.take() };
                ui.out.sprites.push(Sprite { key, r: r.center(48.0, 48.0), draw: drawn, badge: None, magnify: false });
            }
            ui.center(title(at), foot, 13.5, 600, c.text);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_style_fits_every_screen() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        for n in 1..40 {
            st.switch.push(n);
            for (w, h) in [(1920.0, 1080.0), (1280.0, 720.0), (1080.0, 1920.0), (3440.0, 1440.0)] {
                for &s in Switching::ALL {
                    st.cfg.tools.switching = s;
                    let r = size(&st, Ctx { apps: 0, monitor: 0, w, h });
                    assert!(r.0 <= w && r.1 <= h * 0.95, "{s:?} {n} on {w}x{h}: {r:?}");
                }
            }
        }
    }
    #[test]
    fn nobody_sits_twice_in_the_carousel() {
        for n in 1..9 {
            for at in 0..n {
                let v = wheel(n, at);
                assert_eq!((v[0], v.len()), ((at, 0), n.min(5)));
            }
        }
        // And nobody in front of another.
        for a in -2..=2isize {
            for b in -2..a {
                assert!(on_wheel(b).right() < on_wheel(a).x);
            }
        }
    }
    #[test]
    fn minimized_windows_have_a_picture_too() {
        use windows::Win32::System::WinRT::*;
        // The compositor wants one on its thread.
        let queue = DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA };
        let _queue = unsafe { CreateDispatcherQueueController(queue) }.unwrap();
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        for (hwnd, minimized) in [(1, false), (2, true)] {
            st.wins.push(smooth_platform::wins::Win { hwnd, title: "Files".into(), aumid: String::new(), exe: String::new(), pid: 1, minimized, monitor: 0 });
            st.switch.push(hwnd);
        }
        let ctx = Ctx { apps: 0, monitor: 0, w: 1920.0, h: 1080.0 };
        let (w, h) = size(&st, ctx);
        let mut shown = vec![];
        let gfx = smooth_compose::Gfx::new().unwrap();
        gfx.offscreen(w.ceil() as u32, h.ceil() as u32, 1.0, |p| {
            p.inner(rect(0.0, 0.0, w, h), |p| {
                let mut ui = Ui::new(p, &st, ctx);
                draw(&mut ui);
                shown = ui.out.thumbs.iter().map(|t| t.0).collect();
            })
        })
        .unwrap();
        assert_eq!(shown, [1, 2]);
    }

    #[test]
    fn any_number_of_windows_fits_the_screen() {
        for (w, h) in [(1920.0, 1080.0), (1366.0, 768.0), (1080.0, 1920.0), (2560.0, 1440.0)] {
            let ctx = Ctx { apps: 0, monitor: 0, w, h };
            for n in 1..60 {
                let (cols, tw, th) = grid(n, ctx);
                assert!(cols as f32 * tw + 2.0 * PAD <= w && n.div_ceil(cols) as f32 * th + 2.0 * PAD <= h * 0.8, "{n} on {w}x{h}");
                assert!(tw > 40.0, "{n} on {w}x{h}: {tw}");
            }
        }
    }

    #[test]
    fn a_short_last_row_stands_in_the_middle() {
        let cells = |n, cols| (0..n).map(|i| cell(i, n, cols)).collect::<Vec<_>>();
        assert_eq!(cells(5, 3), [(0.0, 0.0), (1.0, 0.0), (2.0, 0.0), (0.5, 1.0), (1.5, 1.0)]);
        assert_eq!(cells(4, 2), [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)]);
        assert_eq!(cells(1, 1), [(0.0, 0.0)]);
    }

    #[test]
    fn wide_rather_than_tall() {
        let ctx = Ctx { apps: 10, monitor: 1, w: 1920.0, h: 1080.0 };
        let cols = |n| grid(n, ctx).0;
        assert_eq!((cols(1), cols(2), cols(3), cols(4)), (1, 2, 3, 2));
        assert_eq!((cols(5), cols(6), cols(7), cols(8), cols(9)), (3, 3, 4, 4, 3));
    }
}
