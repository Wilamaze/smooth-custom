//! Where the islands of one screen go.
use crate::state::State;
use crate::ui::Ctx;
use crate::views::bar;
use smooth_compose::painter::Shared;
use smooth_core::config::{Arrange, Bar, Edge, Island, Side};
use smooth_core::layout::{best_place, fit_apps, grow, grow_apart, place_of, row, spread, Item, Placed, Seat};
use smooth_core::{rect, Rect};

pub const MARGIN: f32 = 8.0;
/// The strip kept free for the bar.
pub const STRIP: f32 = bar::PILL_H + MARGIN * 2.0 - 4.0;

/// Places in units of the interface, on a screen of `w`×`h` such units. Fills in `ctx.apps`.
/// `grown`: an island that has turned into a panel of that size; the others make room for it.
pub fn islands(st: &State, sh: &Shared, ctx: &mut Ctx, grown: Option<(Island, (f32, f32))>) -> Vec<(Island, Rect)> {
    let b = &st.cfg.bar;
    let edges = b.edges();
    if let [edge] = edges[..] {
        return along(st, sh, ctx, grown, edge, (0.0, 0.0));
    }
    // Where a lying row and an upright one would meet, the lying one has the corner.
    let kept = |e: Edge| if edges.contains(&e) { STRIP - MARGIN / 2.0 } else { 0.0 };
    let ends = (kept(Edge::Top), kept(Edge::Bottom));
    edges.iter().flat_map(|e| along(st, sh, ctx, grown.filter(|g| b.edge_of(g.0) == *e), *e, if e.upright() { ends } else { (0.0, 0.0) })).collect()
}
/// The row at one edge. `ends`: what is taken at its beginning and its end.
fn along(st: &State, sh: &Shared, ctx: &mut Ctx, grown: Option<(Island, (f32, f32))>, edge: Edge, ends: (f32, f32)) -> Vec<(Island, Rect)> {
    // Without an account it is as if nobody had ever heard of mail.
    let order: Vec<Island> = st.cfg.bar.order.iter().copied().filter(|i| there(st, *i) && st.cfg.bar.edge_of(*i) == edge).collect();
    let bubbles = st.cfg.bar.bubbles();
    let bubble = |i: Island| bubbles.iter().position(|b| b.contains(&i)).unwrap_or(usize::MAX);
    let gap = st.cfg.bar.gap;
    // Up to the end all of this is about places along the bar, whichever way that runs.
    let screen = (ctx.w, ctx.h);
    let width = edge.turn(screen).0 - ends.0 - ends.1;
    let long = |ctx: Ctx, i: Island| if i == Island::Pill && edge.upright() { bar::pill_slot(st, sh) } else { edge.turn(bar::size(st, sh, ctx, i)).0 };
    let mid = order.iter().position(|i| *i == Island::Pill).unwrap_or(0);
    let mut items: Vec<_> = order.iter().map(|i| Item { kind: *i, w: if *i == Island::Apps { 0.0 } else { long(*ctx, *i) } }).collect();
    // Keep the user's position in the order even when all favourite apps are closed.
    items.retain(|i| !(i.kind == Island::Tray || i.kind.comes_and_goes()) || i.w > 0.0);
    // The apps take what the others leave.
    let n = st.tasks_on(ctx.monitor).len();
    // At another edge than the apps nobody has to make room for them.
    let apps = order.contains(&Island::Apps);
    while !apps && items.iter().map(|i| i.w + gap).sum::<f32>() - gap > width - MARGIN * 2.0 {
        let Some(k) = items.iter().rposition(|i| !i.kind.fixed()) else { break };
        items.remove(k);
    }
    while apps {
        let others: f32 = items.iter().filter(|i| i.kind != Island::Apps).map(|i| i.w + gap).sum();
        let (least, room) = (10.0 + bar::SLOT * (1 + bar::beside_start(&st.cfg.bar)) as f32, width - MARGIN * 2.0 - others);
        // Dividers need less room than apps. If everybody fits, nobody has to go behind the button for more.
        let all: f32 = st.tasks_on(ctx.monitor).iter().map(|t| bar::slot(&t.id)).sum();
        ctx.apps = if least + all <= room { n } else { fit_apps(n, bar::SLOT, least, room) };
        if ctx.apps >= n.min(4) && room >= least {
            break;
        }
        // Too tight: apps matter more than the widgets, and those furthest from the pill go first.
        let far = |i: &Item<Island>| order.iter().position(|o| *o == i.kind).unwrap_or(mid).abs_diff(mid);
        let Some(out) = items.iter().filter(|i| !i.kind.fixed()).max_by_key(|i| far(i)).map(|i| i.kind) else { break };
        items.retain(|i| i.kind != out);
    }
    for i in items.iter_mut().filter(|i| i.kind == Island::Apps) {
        i.w = long(*ctx, Island::Apps);
    }
    // Those that share a bubble stand close together and are one for the others. One bar for everything can still have
    // its parts at both ends.
    let wide = st.cfg.bar.whole && st.cfg.bar.arrange == Arrange::Sides;
    let mut within: Vec<Vec<Item<Island>>> = vec![];
    for i in std::mem::take(&mut items) {
        match within.last_mut() {
            Some(b) if !wide && bubble(b[0].kind) == bubble(i.kind) => b.push(i),
            _ => within.push(vec![i]),
        }
    }
    items.extend(within.iter().map(|b| Item { kind: b[0].kind, w: b.iter().map(|i| i.w).sum() }));
    let together = st.cfg.bar.arrange == Arrange::Together;
    // At the end of the row, the button for the desktop goes to the corner, where Windows has its own. The rest stays in the middle.
    let corner = items.pop_if(|i| together && !st.cfg.bar.whole && i.kind == Island::ShowDesktop).map(|i| Placed { kind: i.kind, x: (width - MARGIN - i.w).floor(), w: i.w });
    let mut placed = match st.cfg.bar.arrange {
        Arrange::Together => row(&items, width, gap),
        Arrange::Sides => to_sides(&st.cfg.bar, &items, width, if wide { 0.0 } else { gap }, MARGIN + if wide { 6.0 } else { 0.0 }),
        Arrange::Free => anywhere(&st.cfg.bar, &items, width),
    };
    let corner = corner.filter(|c| {
        let room = placed.last().is_none_or(|p| p.x + p.w + gap <= c.x);
        if !room {
            items.push(Item { kind: c.kind, w: c.w });
            placed = row(&items, width, gap);
        }
        room
    });
    // One that shares its glass comes out of that; see below.
    let shared = grown.filter(|g| placed.iter().any(|p| p.kind != g.0 && bubble(p.kind) == bubble(g.0)) || within.iter().any(|b| b.len() > 1 && b.iter().any(|i| i.kind == g.0)));
    if let Some((i, s)) = grown.filter(|_| shared.is_none()) {
        let s = edge.turn(s);
        let old = placed.iter().find(|p| p.kind == i).copied().unwrap_or(Placed { kind: i, x: 0.0, w: s.0 });
        let hold = |x: f32| if (old.w - s.0).abs() < 0.5 { 0.5 } else { ((x - old.x) / (old.w - s.0)).clamp(0.0, 1.0) };
        // Together they stay together, as long as nobody has to leave for that. Otherwise only those give way that are in the way.
        let all = grow(&placed, i, s.0, hold((old.x + (old.w - s.0) / 2.0).clamp(MARGIN, (width - MARGIN - s.0).max(MARGIN))), width, gap, MARGIN);
        placed = if together && all.len() == placed.len() { all } else { grow_apart(&placed, i, s.0, hold(best_place(&placed, i, s.0, width, gap, MARGIN)), width, gap, MARGIN) };
    }
    // Like everything next to a panel, it leaves when there is no room for both.
    placed.extend(corner.filter(|c| placed.last().is_none_or(|p| p.x + p.w + gap <= c.x)));
    let placed: Vec<Placed<Island>> = placed
        .into_iter()
        .flat_map(|p| {
            let mut x = p.x;
            let all: &[Item<Island>] = within.iter().find(|b| b[0].kind == p.kind).filter(|b| b.len() > 1).map_or(&[], |b| b);
            let alone = all.is_empty().then_some(p);
            all.iter()
                .map(move |i| {
                    x += i.w;
                    Placed { kind: i.kind, x: x - i.w, w: i.w }
                })
                .chain(alone)
        })
        .collect();
    let placed = match shared {
        // It lies over its neighbours on the same glass, and those that it covers are away for as long.
        Some((i, s)) => {
            let wide = edge.turn(s).0;
            let own = placed.iter().find(|p| p.kind == i).copied().unwrap_or(Placed { kind: i, x: 0.0, w: wide });
            let x = (own.x + (own.w - wide) / 2.0).round().clamp(MARGIN, (width - MARGIN - wide).max(MARGIN));
            let free = |p: &Placed<Island>| p.kind == i || p.x + p.w <= x + 1.0 || p.x >= x + wide - 1.0;
            placed.into_iter().filter(free).map(|p| if p.kind == i { Placed { x, w: wide, ..p } } else { p }).collect()
        }
        None => placed,
    };
    let place = |p: Placed<Island>| {
        let rest = if p.kind == Island::Pill { bar::PILL_H } else { bar::H };
        let deep = match grown {
            Some((i, s)) if i == p.kind => edge.turn(s).1,
            _ if edge.upright() => rest,
            _ if p.kind == Island::Pill => bar::pill_height(st),
            _ => bar::H,
        };
        // Panels grow away from the edge.
        (p.kind, edge.place(screen, Seat { at: p.x + ends.0, len: p.w, off: MARGIN + (bar::PILL_H - rest) / 2.0, deep }))
    };
    let mut out: Vec<_> = placed.into_iter().map(place).collect();
    // The pill of an upright bar lies down over the windows for what takes words, around its place in the column. So
    // nothing that it tells moves the others.
    if let Some((_, r)) = out.iter_mut().find(|p| p.0 == Island::Pill && st.pill_lies() && grown.is_none_or(|g| g.0 != Island::Pill)) {
        let (len, deep) = edge.turn(bar::size(st, sh, *ctx, Island::Pill));
        let at = (edge.seat(screen, *r).middle() - len / 2.0).round().clamp(MARGIN, (edge.turn(screen).0 - MARGIN - len).max(MARGIN));
        *r = edge.place(screen, Seat { at, len, off: MARGIN, deep });
    }
    out
}

/// Whether there is anything to see of it at all. Without an account it is as if nobody had ever heard of mail.
pub fn there(st: &State, i: Island) -> bool {
    match i {
        Island::Mail => crate::views::mail::there(st),
        Island::Phone => crate::views::phone::there(st),
        Island::Weather => st.weather.is_some(),
        Island::Tray => !st.cfg.bar.tray_pins.is_empty(),
        _ => true,
    }
}
/// The glass that several islands share: who is the first on it, and where it is. `out`: one that is being dragged has its own.
pub fn plates(st: &State, ctx: Ctx, places: &[(Island, Rect)], out: Option<Island>) -> Vec<(Island, Rect)> {
    let b = &st.cfg.bar;
    let screen = (ctx.w, ctx.h);
    let mut v = vec![];
    for all in b.bubbles().iter().filter(|b| b.len() > 1) {
        let on: Vec<_> = places.iter().filter(|p| all.contains(&p.0) && Some(p.0) != out).collect();
        if on.len() < 2 && !b.whole {
            continue;
        }
        let edge = b.edge_of(all[0]);
        let Some(first) = on.iter().min_by(|x, y| edge.seat(screen, x.1).at.total_cmp(&edge.seat(screen, y.1).at)) else { continue };
        let seats = || on.iter().map(|p| edge.seat(screen, p.1));
        let (mut at, mut end) = (seats().map(|s| s.at).fold(f32::MAX, f32::min), seats().map(|s| s.end()).fold(0.0, f32::max));
        if b.whole && b.arrange == Arrange::Sides {
            (at, end) = (MARGIN, edge.turn(screen).0 - MARGIN);
        }
        let (off, far) = (seats().map(|s| s.off).fold(f32::MAX, f32::min), seats().map(|s| s.far()).fold(0.0, f32::max));
        v.push((first.0, edge.place(screen, Seat { at, len: end - at, off, deep: far - off })));
    }
    v
}

/// Five rows: at both ends, in the middle, and halfway between. In each they have the order they always have.
fn to_sides(b: &Bar, items: &[Item<Island>], width: f32, gap: f32, margin: f32) -> Vec<Placed<Island>> {
    let rows = Side::ROW.map(|side| {
        let mut v: Vec<Item<Island>> = items.iter().copied().filter(|i| b.side(b.host(i.kind)) == side).collect();
        // Its place is the corner.
        v.sort_by_key(|i| side == Side::Right && i.kind == Island::ShowDesktop);
        let w = v.iter().map(|i| i.w + gap).sum::<f32>() - gap;
        (v, w, side.at())
    });
    let blocks: Vec<_> = rows.iter().enumerate().filter(|(_, r)| !r.0.is_empty()).map(|(n, r)| (n, r.1, place_of(r.2, r.1, width, margin))).collect();
    let mut out = vec![];
    for p in spread(&blocks, width, gap, margin) {
        let mut x = p.x;
        for i in &rows[p.kind].0 {
            out.push(Placed { kind: i.kind, x, w: i.w });
            x += i.w + gap;
        }
    }
    out
}
/// Each where somebody has put it. Who has no place yet, such as a call, stands next to the one before it.
fn anywhere(b: &Bar, items: &[Item<Island>], width: f32) -> Vec<Placed<Island>> {
    let usual = row(items, width, b.gap);
    let mut before = None::<f32>;
    let wanted: Vec<_> = items
        .iter()
        .zip(usual)
        .map(|(i, u)| {
            let x = b.spots.get(&b.host(i.kind)).map_or(before.unwrap_or(u.x), |t| place_of(*t, i.w, width, MARGIN));
            before = Some(x + i.w + b.gap);
            (i.kind, i.w, x)
        })
        .collect();
    spread(&wanted, width, b.gap, MARGIN)
}

/// How far from the edge a floating panel starts. Keeps the whole row clear, even when a notification makes the pill taller.
fn inset(st: &State, edge: Edge) -> f32 {
    let pill = if edge.upright() || st.cfg.bar.edge_of(Island::Pill) != edge { bar::PILL_H } else { bar::pill_height(st) };
    MARGIN + pill + if st.cfg.bar.magnify { 16.0 } else { 10.0 }
}
/// As close to that place as the edges of the screen allow.
fn within(ctx: Ctx, r: Rect) -> Rect {
    on_screen(ctx, r.x, r.y, (r.w, r.h))
}
/// The edge that something next to `r` belongs to: the one it is at, if there is a part of the bar at that.
pub fn edge_near(st: &State, ctx: Ctx, r: Rect) -> Edge {
    let off = |e: &Edge| e.seat((ctx.w, ctx.h), r).off;
    // The usual one comes first, so it wins a tie.
    st.cfg.bar.edges().into_iter().filter(|e| off(e) < STRIP + 24.0).min_by(|a, b| off(a).total_cmp(&off(b))).unwrap_or(st.cfg.bar.edge)
}
pub fn popover(st: &State, ctx: Ctx, edge: Edge, from: Rect, size: (f32, f32)) -> Rect {
    let inset = inset(st, edge);
    let ((width, height), (len, deep)) = (edge.turn((ctx.w, ctx.h)), edge.turn(size));
    let len = len.min((width - 2.0 * MARGIN).max(1.0));
    let deep = deep.min((height - inset - MARGIN).max(1.0));
    let at = (edge.turn((from.cx(), from.cy())).0 - len / 2.0).clamp(MARGIN, (width - len - MARGIN).max(MARGIN));
    edge.place((ctx.w, ctx.h), Seat { at, len, off: inset, deep })
}

/// A panel of size `s` that floats next to `from`, away from the edge.
pub fn above(st: &State, ctx: Ctx, from: Rect, s: (f32, f32), gap: f32) -> Rect {
    let (edge, screen) = (edge_near(st, ctx, from), (ctx.w, ctx.h));
    let (from, (len, deep)) = (edge.seat(screen, from), edge.turn(s));
    let off = from.far().max(MARGIN + bar::PILL_H - 3.0) + gap;
    within(ctx, edge.place(screen, Seat { at: from.middle() - len / 2.0, len, off, deep }))
}
/// The corner by the clock: clear of the bar, or in its place while that is hidden. What is open there comes first.
pub fn corner(st: &State, ctx: Ctx, s: (f32, f32), bar: bool, open: impl Iterator<Item = Rect>) -> Rect {
    let edge = st.cfg.bar.edge;
    let at = st.cfg.bar.edges();
    let far = |e: Edge| if bar && at.contains(&e) { STRIP + 4.0 } else { MARGIN + 4.0 };
    let bottom = edge != Edge::Top;
    let x = (ctx.w - far(Edge::Right) - s.0).max(MARGIN);
    let mut r = rect(x, if bottom { ctx.h - far(Edge::Bottom) - s.1 } else { far(Edge::Top) }, s.0, s.1);
    for o in open.filter(|o| o.right() > x) {
        // Beside an upright bar a panel can end long before the corner.
        if edge.upright() && (o.bottom() + MARGIN <= r.y || o.x >= r.right()) {
            continue;
        }
        let y = if bottom { o.y - MARGIN - s.1 } else { o.bottom() + MARGIN };
        if y >= MARGIN && y + s.1 <= ctx.h - MARGIN {
            r.y = if bottom { r.y.min(y) } else { r.y.max(y) };
        }
    }
    r
}
/// A menu at a point: beside the pointer, or next to the bar, never off the screen.
pub fn at(st: &State, ctx: Ctx, x: f32, y: f32, s: (f32, f32)) -> Rect {
    let (edge, screen) = (edge_near(st, ctx, rect(x, y, 0.0, 0.0)), (ctx.w, ctx.h));
    let point = edge.seat(screen, rect(x, y, 0.0, 0.0));
    if point.off < STRIP {
        return above(st, ctx, edge.place(screen, Seat { off: STRIP, ..point }), s, 4.0);
    }
    within(ctx, rect(x, if y + s.1 > ctx.h - MARGIN { y - s.1 } else { y }, s.0, s.1))
}
/// Where somebody has put it, but all of it on the screen.
pub fn on_screen(ctx: Ctx, x: f32, y: f32, s: (f32, f32)) -> Rect {
    rect(x.clamp(MARGIN, (ctx.w - s.0 - MARGIN).max(MARGIN)), y.clamp(MARGIN, (ctx.h - s.1 - MARGIN).max(MARGIN)), s.0, s.1)
}
/// In the middle, and with its upper edge always in the same place, however long it gets.
pub fn upper(ctx: Ctx, s: (f32, f32)) -> Rect {
    rect(((ctx.w - s.0) / 2.0).round(), (ctx.h * 0.24).min(ctx.h - s.1 - 90.0).max(MARGIN).round(), s.0, s.1)
}
pub fn middle(ctx: Ctx, s: (f32, f32)) -> Rect {
    rect(((ctx.w - s.0) / 2.0).round(), ((ctx.h - s.1) / 2.0 - 12.0).max(MARGIN).round(), s.0, s.1)
}

#[cfg(test)]
mod tests {
    use super::*;
    const GAP: f32 = Bar::GAP;
    use smooth_compose::Gfx;
    fn screen(w: f32, h: f32) -> (Ctx, State) {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        (Ctx { apps: 0, monitor: 0, w, h }, State::new(Default::default(), look))
    }
    fn shared() -> Shared {
        Gfx::fonts().unwrap()
    }
    #[test]
    fn tray_only_takes_space_for_visible_pins() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        let original = islands(&st, &sh, &mut ctx, None);
        st.cfg.bar.toggle_tray_pin("app:chat:1");
        assert_eq!(islands(&st, &sh, &mut ctx, None), original);
        let mut icon = smooth_platform::tray::Icon::default();
        icon.pin_key = "app:chat:1".into();
        icon.image = Some(smooth_platform::image::Pixels { w: 1, h: 1, bgra: vec![255; 4] }.into());
        st.tray.push(icon);
        let shown = islands(&st, &sh, &mut ctx, None);
        assert!(shown.iter().any(|(i, r)| *i == Island::Tray && r.w > 0.0));
        st.tray[0].hidden = true;
        assert_eq!(islands(&st, &sh, &mut ctx, None), original);
        st.tray[0].hidden = false;
        assert_eq!(islands(&st, &sh, &mut ctx, None), shown);
        for i in 2..=30 {
            let mut other = st.tray[0].clone();
            other.pin_key = format!("app:chat:{i}");
            st.cfg.bar.toggle_tray_pin(&other.pin_key);
            st.tray.push(other);
        }
        let width = bar::size(&st, &sh, ctx, Island::Tray).0;
        assert!(width > 42.0 && width <= ctx.w * 0.2);
    }

    #[test]
    fn no_icon_comes_out_of_its_background() {
        let (_, mut st) = screen(1920.0, 1080.0);
        for size in 16..=32 {
            st.cfg.bar.icon_size = size as f32;
            for with_bar in [true, false] {
                (st.cfg.bar.magnify, st.cfg.bar.magnify_bar) = (true, with_bar);
                // It stands on its foot and grows away from the edge of the screen.
                let (size, foot) = (size as f32, bar::H / 2.0 - 1.0 + size as f32 / 2.0);
                let top = foot - size * bar::growth(&st.cfg.bar);
                assert!(top + bar::swell(&st) >= 1.9, "{size} {with_bar} {top}");
                assert!(bar::swell(&st) <= 14.0 && (with_bar || bar::swell(&st) == 0.0));
                // Two neighbours do not touch with the pointer between them.
                assert!(size * bar::growth(&st.cfg.bar) < bar::SLOT + 6.0);
            }
        }
        st.cfg.bar.magnify = false;
        st.cfg.bar.magnify_bar = true;
        assert_eq!(bar::swell(&st), 0.0);
    }
    #[test]
    fn a_call_and_downloads_only_take_space_while_there_are_any() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        let has = |v: &[(Island, Rect)], i| v.iter().any(|x| x.0 == i);
        let v = islands(&st, &sh, &mut ctx, None);
        assert!(!has(&v, Island::Call) && !has(&v, Island::Downloads));
        st.call = Some(crate::state::Call { exe: "discord.exe".into(), since: std::time::Instant::now(), quiet: false, voice: None, deaf: false, muted: false, leaving: false });
        st.downloads = vec![smooth_core::downloads::Download { name: "a".into(), have: 1, total: Some(2), speed: 1.0, done: false, place: String::new(), file: None }];
        let v = islands(&st, &sh, &mut ctx, None);
        assert!(has(&v, Island::Call) && has(&v, Island::Downloads));
        for w in v.windows(2) {
            assert!(w[0].1.right() <= w[1].1.x, "{v:?}");
        }
    }
    #[test]
    fn a_divider_is_no_app() {
        let sh = shared();
        for w in [700.0, 820.0, 940.0, 1100.0, 1280.0, 1920.0] {
            for grouped in [false, true] {
                let (mut ctx, mut st) = screen(w, 1080.0);
                st.cfg.bar.grouped = grouped;
                st.tasks = (0..22).map(|i| smooth_core::tasks::Task { id: if i % 4 == 3 { format!("smooth:line:{i}") } else if i % 9 == 1 { format!("smooth:space:{i}") } else { i.to_string() }, windows: vec![], pinned: true }).collect();
                islands(&st, &sh, &mut ctx, None);
                let [on, rest, _] = st.split(ctx);
                let line = |t: &smooth_core::tasks::Task| t.id.starts_with("smooth:");
                assert!(!rest.iter().any(line), "{w}: {rest:?}");
                assert!(rest.is_empty() || !on.last().is_some_and(line), "{w}: {on:?}");
                // Every app is somewhere.
                let apps = st.tasks_on(ctx.monitor).iter().filter(|t| !line(t)).count();
                assert_eq!(st.split(ctx).iter().flatten().filter(|t| !line(t)).count(), apps, "{w}");
            }
        }
    }
    #[test]
    fn a_notification_keeps_to_its_corner() {
        let (ctx, mut st) = screen(1920.0, 1080.0);
        let size = (372.0, 96.0);
        let r = corner(&st, ctx, size, true, std::iter::empty());
        assert!(r.right() <= ctx.w - MARGIN && r.bottom() <= ctx.h - STRIP && r.bottom() > ctx.h - STRIP - 12.0);
        assert!(corner(&st, ctx, size, false, std::iter::empty()).y > r.y, "it takes the place of a hidden bar");
        let panel = rect(1500.0, 500.0, 400.0, 500.0);
        assert!(corner(&st, ctx, size, true, [panel].into_iter()).bottom() <= panel.y);
        assert_eq!(corner(&st, ctx, size, true, [rect(200.0, 500.0, 400.0, 500.0)].into_iter()), r);
        // Without any room it stays where it is.
        assert_eq!(corner(&st, ctx, size, true, [rect(1500.0, 60.0, 400.0, 900.0)].into_iter()), r);
        st.cfg.bar.edge = Edge::Top;
        assert!(corner(&st, ctx, size, true, std::iter::empty()).y >= STRIP);
    }
    #[test]
    fn a_clock_of_its_own_and_notifications() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        let at = |v: &[(Island, Rect)], i| v.iter().find(|x| x.0 == i).map(|x| x.1);
        let before = at(&islands(&st, &sh, &mut ctx, None), Island::Status).unwrap();
        (st.cfg.bar.own_clock, st.cfg.bar.alerts) = (true, true);
        st.cfg.bar.settle();
        let v = islands(&st, &sh, &mut ctx, None);
        let (quick, clock) = (at(&v, Island::Status).unwrap(), at(&v, Island::Clock).unwrap());
        assert!(quick.w < before.w && clock.x >= quick.right() && at(&v, Island::Alerts).is_some());
        st.notes = vec![smooth_platform::notify::Note { id: 1, app: "Mail".into(), aumid: String::new(), title: String::new(), body: String::new(), at: 0, face: None, ..Default::default() }];
        let v = islands(&st, &sh, &mut ctx, None);
        assert!(at(&v, Island::Alerts).unwrap().x >= at(&v, Island::Clock).unwrap().right());
        // Two more buttons take their room from the apps.
        (st.cfg.bar.search, st.cfg.bar.task_view) = (true, true);
        let wide = at(&islands(&st, &sh, &mut ctx, None), Island::Apps).unwrap().w;
        st.cfg.bar.search = false;
        assert_eq!(wide - at(&islands(&st, &sh, &mut ctx, None), Island::Apps).unwrap().w, bar::SLOT);
    }
    #[test]
    fn parts_go_to_a_side_or_anywhere() {
        let sh = shared();
        let at = |v: &[(Island, Rect)], i| v.iter().find(|x| x.0 == i).unwrap().1;
        for w in [2560.0, 1920.0, 1536.0] {
            let (mut ctx, mut st) = screen(w, 900.0);
            (st.cfg.bar.alerts, st.cfg.bar.own_clock) = (false, false);
            st.cfg.bar.settle();
            let before = islands(&st, &sh, &mut ctx, None);
            // Nothing moves by choosing one or the other.
            for a in [Arrange::Sides, Arrange::Free] {
                st.cfg.bar.arrange = a;
                let v = islands(&st, &sh, &mut ctx, None);
                assert!(v.iter().zip(&before).all(|(a, b)| a.0 == b.0 && (a.1.x - b.1.x).abs() <= 1.0), "{v:?} was {before:?}");
            }
            st.cfg.bar.arrange = Arrange::Sides;
            st.cfg.bar.sides.insert(Island::Status, Side::Right);
            st.cfg.bar.sides.insert(Island::Pill, Side::Left);
            st.cfg.bar.order.push(Island::ShowDesktop);
            let v = islands(&st, &sh, &mut ctx, None);
            assert_eq!(at(&v, Island::Pill).x, MARGIN);
            assert!((at(&v, Island::ShowDesktop).right() - (w - MARGIN)).abs() <= 1.0);
            assert!(at(&v, Island::Status).right() < at(&v, Island::ShowDesktop).x && at(&v, Island::Status).x > at(&v, Island::Apps).right());
            // More apps make the middle wider and leave the sides alone.
            st.tasks = (0..6).map(|i| smooth_core::tasks::Task { id: i.to_string(), windows: vec![], pinned: true }).collect();
            let more = islands(&st, &sh, &mut ctx, None);
            assert_eq!((at(&v, Island::Pill), at(&v, Island::ShowDesktop)), (at(&more, Island::Pill), at(&more, Island::ShowDesktop)));
            st.cfg.bar.arrange = Arrange::Free;
            for (i, t) in [(Island::Apps, 0.5), (Island::Pill, 0.0), (Island::Status, 1.0), (Island::ShowDesktop, 0.2)] {
                st.cfg.bar.spots.insert(i, t);
            }
            for grown in [None, Some((Island::Pill, (456.0, 700.0))), Some((Island::Status, (384.0, 500.0))), Some((Island::Apps, (640.0, 700.0)))] {
                let v = islands(&st, &sh, &mut ctx, grown);
                if grown.is_none() {
                    assert_eq!((at(&v, Island::Pill).x, at(&v, Island::Status).right()), (MARGIN, w - MARGIN));
                }
                for p in v.windows(2) {
                    assert!(p[0].1.right() < p[1].1.x + 0.5, "{p:?} on {w}");
                }
                assert!(v.iter().all(|(_, r)| r.x >= MARGIN - 0.5 && r.right() <= w - MARGIN + 0.5), "{v:?} on {w}");
            }
        }
    }
    #[test]
    fn neighbours_make_room_for_an_open_panel() {
        let sh = shared();
        for (w, h) in [(1920.0, 1080.0), (2560.0, 1440.0), (1366.0, 768.0), (1080.0, 1920.0)] {
            for grown in [None, Some((Island::Pill, (456.0, 700.0))), Some((Island::Status, (384.0, 500.0)))] {
                let (mut ctx, st) = screen(w, h);
                let v = islands(&st, &sh, &mut ctx, grown);
                assert!(v.iter().any(|i| i.0 == Island::Pill));
                if let Some((i, s)) = grown {
                    let r = v.iter().find(|x| x.0 == i).unwrap().1;
                    assert_eq!((r.w, r.h), s);
                }
                for (i, r) in &v {
                    assert!(r.x >= 0.0 && r.right() <= w && r.y >= 0.0 && r.bottom() <= h, "{i:?} {r:?} on {w}x{h}");
                }
            }
        }
    }
    #[test]
    fn a_panel_opens_over_what_was_pressed() {
        let sh = shared();
        for (w, h) in [(1920.0, 1080.0), (2560.0, 1440.0), (1536.0, 864.0)] {
            // The order somebody may drag the bar into, and the other way around.
            for (order, right) in [([Island::Pill, Island::Status, Island::Apps], true), ([Island::Apps, Island::Status, Island::Pill], false)] {
                let (mut ctx, mut st) = screen(w, h);
                st.cfg.bar.order = order.to_vec();
                st.tasks = (0..8).map(|i| smooth_core::tasks::Task { id: i.to_string(), windows: vec![], pinned: true }).collect();
                let of = |v: Vec<(Island, Rect)>| v.into_iter().find(|i| i.0 == Island::Apps).unwrap().1;
                let rest = of(islands(&st, &sh, &mut ctx, None));
                let open = of(islands(&st, &sh, &mut ctx, Some((Island::Apps, (640.0, 700.0)))));
                assert!(open.x <= rest.cx() && open.right() >= rest.cx(), "{open:?} is not over {rest:?}");
                assert_eq!(open.cx() > w / 2.0, right, "{open:?} on {w}");
            }
        }
    }
    #[test]
    fn popovers_clear_the_bar_on_every_edge() {
        let sh = shared();
        for (w, h) in [(1920.0, 1080.0), (1366.0, 768.0), (800.0, 600.0), (540.0, 960.0)] {
            let (mut ctx, mut st) = screen(w, h);
            for edge in [Edge::Bottom, Edge::Top, Edge::Left, Edge::Right] {
                st.cfg.bar.edge = edge;
                let row = islands(&st, &sh, &mut ctx, None);
                for (_, from) in &row {
                    for size in [(640.0, 740.0), (800.0, 478.0), (384.0, 500.0)] {
                        // Next to a bar there is no room for a wide panel on a narrow screen.
                        if edge.upright() && size.0 + 2.0 * MARGIN + bar::PILL_H + 10.0 > w {
                            continue;
                        }
                        let r = popover(&st, ctx, edge, *from, size);
                        assert!(r.x >= MARGIN && r.right() <= w - MARGIN && r.y >= MARGIN && r.bottom() <= h - MARGIN, "{r:?} on {w}x{h}");
                        for (_, island) in &row {
                            match edge {
                                Edge::Bottom => assert!(r.bottom() + 10.0 <= island.y),
                                Edge::Top => assert!(r.y >= island.bottom() + 10.0),
                                Edge::Left => assert!(r.x >= island.right() + 10.0, "{r:?} {island:?}"),
                                Edge::Right => assert!(r.right() + 10.0 <= island.x, "{r:?} {island:?}"),
                            }
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn a_bar_that_stands_stays_on_the_screen() {
        let sh = shared();
        for (w, h) in [(1920.0, 1080.0), (2560.0, 1440.0), (1366.0, 768.0), (800.0, 600.0)] {
            for (edge, n, sides) in [(Edge::Left, 4, false), (Edge::Right, 4, true), (Edge::Left, 40, true), (Edge::Right, 40, false)] {
                let (mut ctx, mut st) = screen(w, h);
                st.cfg.bar.edge = edge;
                if sides {
                    st.cfg.bar.arrange = smooth_core::config::Arrange::Sides;
                }
                st.tasks = (0..n).map(|i| smooth_core::tasks::Task { id: i.to_string(), windows: vec![], pinned: true }).collect();
                let v = islands(&st, &sh, &mut ctx, None);
                for must in [Island::Pill, Island::Status, Island::Apps] {
                    assert!(v.iter().any(|i| i.0 == must), "{must:?} on {w}x{h}");
                }
                for (k, (i, r)) in v.iter().enumerate() {
                    assert!(r.y >= 0.0 && r.bottom() <= h && r.w <= bar::PILL_H, "{i:?} {r:?} on {w}x{h}");
                    match edge {
                        Edge::Left => assert!(r.x >= 0.0 && r.right() <= MARGIN + bar::PILL_H, "{i:?} {r:?}"),
                        _ => assert!(r.x >= w - MARGIN - bar::PILL_H && r.right() <= w, "{i:?} {r:?}"),
                    }
                    for (j, q) in &v[k + 1..] {
                        assert!(r.bottom() <= q.y || q.bottom() <= r.y, "{i:?} {r:?} lies on {j:?} {q:?} on {w}x{h}");
                    }
                }
            }
        }
    }
    #[test]
    fn bubbles_at_every_edge_never_meet() {
        let sh = shared();
        for (w, h) in [(1920.0, 1080.0), (1366.0, 768.0), (800.0, 600.0)] {
            for arrange in [Arrange::Together, Arrange::Sides, Arrange::Free] {
                let (mut ctx, mut st) = screen(w, h);
                st.tasks = (0..30).map(|i| smooth_core::tasks::Task { id: i.to_string(), windows: vec![], pinned: true }).collect();
                st.cfg.bar.arrange = arrange;
                (st.cfg.bar.power, st.cfg.bar.cog) = (true, true);
                st.cfg.bar.take_apart();
                for (i, e) in [(Island::Pill, Edge::Top), (Island::Status, Edge::Right)] {
                    st.cfg.bar.send(i, e);
                }
                st.cfg.bar.step(Island::Power, true, |_| true);
                st.cfg.bar.send(Island::Power, Edge::Left);
                for (i, s) in [(Island::Status, Side::Right), (Island::Clock, Side::Left), (Island::Power, Side::Left), (Island::Apps, Side::Left)] {
                    st.cfg.bar.sides.insert(i, s);
                    st.cfg.bar.spots.insert(i, if s == Side::Right { 1.0 } else { 0.0 });
                }
                let grown = [None, Some((Island::Pill, (456.0, 400.0)))];
                for g in grown {
                    let v = islands(&st, &sh, &mut ctx, g);
                    for (i, r) in &v {
                        let off = st.cfg.bar.edge_of(*i).seat((w, h), *r).off;
                        assert!(off <= MARGIN + 6.0 && r.x >= 0.0 && r.y >= 0.0 && r.right() <= w && r.bottom() <= h, "{i:?} {r:?} on {w}x{h}");
                    }
                    for (n, (i, a)) in v.iter().enumerate() {
                        for (j, b) in v[n + 1..].iter().filter(|_| g.is_none()) {
                            assert!(a.right() <= b.x + 0.5 || b.right() <= a.x + 0.5 || a.bottom() <= b.y + 0.5 || b.bottom() <= a.y + 0.5, "{i:?} {a:?} lies on {j:?} {b:?} on {w}x{h} {arrange:?}");
                        }
                    }
                    for (of, r) in plates(&st, ctx, &v, None) {
                        assert!(r.x >= 0.0 && r.right() <= w && r.y >= 0.0 && r.bottom() <= h, "{of:?} {r:?}");
                    }
                }
                // A word next to a part goes away from the edge that it is at.
                let v = islands(&st, &sh, &mut ctx, None);
                let at = |i| v.iter().find(|x| x.0 == i).unwrap().1;
                assert!(above(&st, ctx, at(Island::Pill), (80.0, 26.0), 9.0).y >= at(Island::Pill).bottom());
                assert!(above(&st, ctx, at(Island::Status), (80.0, 26.0), 9.0).right() <= at(Island::Status).x);
            }
        }
    }
    #[test]
    fn start_and_search_share_an_anchor() {
        let (ctx, mut st) = screen(1920.0, 1080.0);
        st.cfg.bar.magnify = false;
        let button = rect(902.0, 1033.0, 36.0, 32.0);
        for size in [(640.0, 615.0), (800.0, 478.0)] {
            let r = popover(&st, ctx, Edge::Bottom, button, size);
            assert_eq!((r.w, r.h), size);
            assert_eq!(r.cx(), button.cx());
            assert_eq!(r.bottom(), ctx.h - MARGIN - bar::PILL_H - 10.0);
        }
    }
    #[test]
    fn the_button_for_the_desktop_goes_to_the_corner() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1536.4, 864.0);
        let before = islands(&st, &sh, &mut ctx, None);
        st.cfg.bar.order.push(Island::ShowDesktop);
        let mut after = islands(&st, &sh, &mut ctx, None);
        let (i, r) = after.pop().unwrap();
        assert_eq!((i, r.w, r.h), (Island::ShowDesktop, bar::H, bar::H));
        assert!((ctx.w - MARGIN - 1.0..=ctx.w - MARGIN).contains(&r.right()));
        assert_eq!(after, before, "the others do not make room for it");
        // It gives way to a panel that needs its place.
        for (w, stays) in [(300.0, true), (1500.0, false)] {
            let v = islands(&st, &sh, &mut ctx, Some((Island::Pill, (w, 500.0))));
            assert_eq!(v.iter().any(|(i, _)| *i == Island::ShowDesktop), stays);
        }
        // Anywhere else, and without room to stand apart, it is one of the row.
        st.cfg.bar.order.rotate_right(1);
        let v = islands(&st, &sh, &mut ctx, None);
        assert_eq!((v[0].0, v[0].1.right() + GAP), (Island::ShowDesktop, v[1].1.x));
        st.cfg.bar.order.rotate_left(1);
        let w = before.last().unwrap().1.right() - before[0].1.x + 2.0 * MARGIN + GAP + bar::H;
        let v = islands(&st, &sh, &mut screen(w, 864.0).0, None);
        assert_eq!(v[v.len() - 2].1.right() + GAP, v[v.len() - 1].1.x);
    }
    #[test]
    fn a_full_bar_gives_up_widgets_before_apps() {
        let sh = shared();
        let mut st = screen(0.0, 0.0).1;
        // One that may stand apart from the row has a test of its own.
        st.cfg.bar.order = Island::ALL.iter().copied().filter(|i| *i != Island::ShowDesktop).collect();
        for w in [1920.0, 1366.0, 1080.0, 800.0] {
            let mut ctx = screen(w, 900.0).0;
            let v = islands(&st, &sh, &mut ctx, None);
            for must in [Island::Pill, Island::Status, Island::Apps] {
                assert!(v.iter().any(|i| i.0 == must), "{must:?} on {w}");
            }
            let (first, last) = (v[0].1, v[v.len() - 1].1);
            assert!(first.x >= MARGIN && (first.x - (w - last.right())).abs() <= 1.0, "{first:?} {last:?} on {w}");
        }
    }
    #[test]
    fn panels_and_menus_stay_on_the_screen() {
        let (ctx, st) = screen(1366.0, 768.0);
        for x in [0.0, 700.0, 1366.0] {
            let r = above(&st, ctx, rect(x, 720.0, 40.0, 40.0), (400.0, 600.0), 10.0);
            assert!(r.x >= MARGIN && r.right() <= ctx.w - MARGIN && r.y >= MARGIN && r.bottom() < 720.0);
            let r = at(&st, ctx, x, 767.0, (200.0, 300.0));
            assert!(r.x >= MARGIN && r.right() <= ctx.w - MARGIN && r.bottom() <= ctx.h);
        }
    }
}
