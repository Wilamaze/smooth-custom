//! Where the islands go: side by side, the whole row in the middle of the screen.

use crate::config::Edge;
use crate::{rect, Rect};

/// A place as the bar sees it: where along the bar it begins and how long it is, how far from the edge of the screen it
/// begins and how deep it reaches into it. For a bar that lies those are a width and a height, for an upright one the
/// other way round.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Seat {
    pub at: f32,
    pub len: f32,
    pub off: f32,
    pub deep: f32,
}
impl Seat {
    pub fn end(self) -> f32 {
        self.at + self.len
    }
    pub fn middle(self) -> f32 {
        self.at + self.len / 2.0
    }
    /// How far from the edge it ends.
    pub fn far(self) -> f32 {
        self.off + self.deep
    }
}
impl Edge {
    pub fn upright(self) -> bool {
        matches!(self, Edge::Left | Edge::Right)
    }
    /// Is the edge at the end of the way across, where the numbers are large?
    fn last(self) -> bool {
        matches!(self, Edge::Bottom | Edge::Right)
    }
    /// A point or a size as `(along, across)`, and such a pair as a point or a size again.
    pub fn turn(self, (x, y): (f32, f32)) -> (f32, f32) {
        if self.upright() {
            (y, x)
        } else {
            (x, y)
        }
    }
    /// So far away from the edge, into the screen.
    pub fn inward(self, by: f32) -> (f32, f32) {
        self.turn((0.0, if self.last() { -by } else { by }))
    }
    /// The same place, but it begins there along the bar.
    pub fn slide(self, r: Rect, at: f32) -> Rect {
        let (x, y) = self.turn((at, self.turn((r.x, r.y)).1));
        rect(x, y, r.w, r.h)
    }
    /// The middle of the side towards the edge, as a part of a width and a height.
    pub fn anchor(self) -> (f32, f32) {
        self.turn((0.5, if self.last() { 1.0 } else { 0.0 }))
    }
    pub fn seat(self, screen: (f32, f32), r: Rect) -> Seat {
        let ((at, y), (len, deep)) = (self.turn((r.x, r.y)), self.turn((r.w, r.h)));
        Seat { at, len, off: if self.last() { self.turn(screen).1 - y - deep } else { y }, deep }
    }
    pub fn place(self, screen: (f32, f32), s: Seat) -> Rect {
        let y = if self.last() { self.turn(screen).1 - s.off - s.deep } else { s.off };
        let ((x, y), (w, h)) = (self.turn((s.at, y)), self.turn((s.len, s.deep)));
        rect(x, y, w, h)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Item<K> {
    pub kind: K,
    pub w: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed<K> {
    pub kind: K,
    pub x: f32,
    pub w: f32,
}

/// A row of islands, centred as a whole.
pub fn row<K: Copy>(items: &[Item<K>], width: f32, gap: f32) -> Vec<Placed<K>> {
    let total = items.iter().map(|i| i.w + gap).sum::<f32>() - gap;
    let mut x = ((width - total) / 2.0).round();
    let mut out = Vec::with_capacity(items.len());
    for i in items {
        out.push(Placed { kind: i.kind, x, w: i.w });
        x += i.w + gap;
    }
    out
}

/// One island of a row takes a different width and the others make room for it. `hold` says which
/// point of it stays where it was: 0 is the left edge, 1 the right one. Who no longer fits is left out.
pub fn grow<K: Copy + PartialEq>(row: &[Placed<K>], who: K, w: f32, hold: f32, width: f32, gap: f32, margin: f32) -> Vec<Placed<K>> {
    let Some(at) = row.iter().position(|p| p.kind == who) else { return row.to_vec() };
    let (old, last) = (row[at], (width - margin - w).max(margin));
    let new = Placed { x: (old.x + (old.w - w) * hold).round().clamp(margin, last), w, ..old };
    let mut out = vec![new];
    let mut x = new.x;
    for p in row[..at].iter().rev() {
        x -= gap + p.w;
        if x < margin {
            break;
        }
        out.insert(0, Placed { x, ..*p });
    }
    let mut x = new.x + new.w + gap;
    for p in &row[at + 1..] {
        if x + p.w > width - margin {
            break;
        }
        out.push(Placed { x, ..*p });
        x += p.w + gap;
    }
    out
}

/// Everything as close to where it is wanted as it gets without lying on something else. `items` are what it is, how wide
/// it is and where its left edge would like to be. The sum of the squares of the ways they have to give is as small as can be.
pub fn spread<K: Copy>(items: &[(K, f32, f32)], width: f32, gap: f32, margin: f32) -> Vec<Placed<K>> {
    let mut v = items.to_vec();
    // What wants to be right at an edge gets there before what is only near it, however wide it is.
    let along = |i: &(K, f32, f32)| (i.2 - margin) / (width - 2.0 * margin - i.1).max(1.0);
    v.sort_by(|a, b| along(a).total_cmp(&along(b)));
    // Without the widths of those before them, everybody only has to be no further left than the one before.
    let mut before = 0.0;
    let mut offs = vec![];
    let mut runs: Vec<(f32, usize)> = vec![];
    for (_, w, x) in &v {
        offs.push(before);
        runs.push((x - before, 1));
        before += w + gap;
        while let [.., a, b] = runs[..] {
            if a.0 <= b.0 {
                break;
            }
            runs.truncate(runs.len() - 2);
            runs.push(((a.0 * a.1 as f32 + b.0 * b.1 as f32) / (a.1 + b.1) as f32, a.1 + b.1));
        }
    }
    let last = (width - margin - (before - gap)).max(margin);
    let all = runs.iter().flat_map(|r| std::iter::repeat_n(r.0, r.1));
    v.iter().zip(offs).zip(all).map(|((i, off), x)| Placed { kind: i.0, x: (x.clamp(margin, last) + off).round(), w: i.1 }).collect()
}
/// Like `grow`, but the others stay where they are as long as there is room.
pub fn grow_apart<K: Copy + PartialEq>(row: &[Placed<K>], who: K, w: f32, hold: f32, width: f32, gap: f32, margin: f32) -> Vec<Placed<K>> {
    let Some(at) = row.iter().position(|p| p.kind == who) else { return row.to_vec() };
    let (old, last) = (row[at], (width - margin - w).max(margin));
    let new = Placed { x: (old.x + (old.w - w) * hold).round().clamp(margin, last), w, ..old };
    let mut out = vec![new];
    let mut end = new.x;
    for p in row[..at].iter().rev() {
        let x = p.x.min(end - gap - p.w);
        if x < margin {
            break;
        }
        out.insert(0, Placed { x, ..*p });
        end = x;
    }
    let mut end = new.x + new.w;
    for p in &row[at + 1..] {
        let x = p.x.max(end + gap);
        if x + p.w > width - margin {
            break;
        }
        out.push(Placed { x, ..*p });
        end = x + p.w;
    }
    out
}
/// Where something that gets `w` wide should begin, so that as few as possible of the others have to leave, and those that
/// stay are pushed as little as possible. With room all around it grows to both sides.
pub fn best_place<K: Copy + PartialEq>(row: &[Placed<K>], who: K, w: f32, width: f32, gap: f32, margin: f32) -> f32 {
    let Some(old) = row.iter().find(|p| p.kind == who) else { return margin };
    let last = (width - margin - w).max(margin);
    let middle = (old.x + (old.w - w) / 2.0).clamp(margin, last);
    let hold = |x: f32| if (old.w - w).abs() < 0.5 { 0.5 } else { ((x - old.x) / (old.w - w)).clamp(0.0, 1.0) };
    let cost = |x: f32| {
        let new = grow_apart(row, who, w, hold(x), width, gap, margin);
        let pushed: f32 = new.iter().filter(|p| p.kind != who).filter_map(|p| Some((p.x - row.iter().find(|q| q.kind == p.kind)?.x).abs())).sum();
        // Somebody who has to go is worse than any push, and a wide one more so than a small one.
        let lost: f32 = row.iter().filter(|q| !new.iter().any(|p| p.kind == q.kind)).map(|q| 4000.0 + 10.0 * q.w).sum();
        lost + pushed + (x - middle).abs() * 0.02
    };
    // It always keeps the place that it grows out of: from all to the left to all to the right.
    let (from, to) = ((old.x + old.w - w).max(margin).min(last), old.x.min(last).max(margin));
    let mut best = (cost(middle), middle);
    for i in 0..=48 {
        let x = from + (to - from) * i as f32 / 48.0;
        let c = cost(x);
        if c < best.0 - 0.01 {
            best = (c, x);
        }
    }
    best.1
}
/// Where between the edges something is, 0–1, and the other way around.
pub fn share_of(x: f32, w: f32, width: f32, margin: f32) -> f32 {
    ((x - margin) / (width - 2.0 * margin - w).max(1.0)).clamp(0.0, 1.0)
}
pub fn place_of(t: f32, w: f32, width: f32, margin: f32) -> f32 {
    margin + (width - 2.0 * margin - w).max(0.0) * t
}
/// Where something lands that is let go with its left edge at `x`: at an edge, in the middle or next to `others` (left edge
/// and width) when that is close.
pub fn snap(x: f32, w: f32, others: &[(f32, f32)], width: f32, gap: f32, margin: f32) -> f32 {
    const NEAR: f32 = 14.0;
    let to = [margin, width - margin - w, (width - w) / 2.0].into_iter().chain(others.iter().flat_map(|o| [o.0 + o.1 + gap, o.0 - gap - w]));
    to.filter(|t| (t - x).abs() <= NEAR && *t >= margin - 0.5 && *t <= width - margin - w + 0.5).min_by(|a, b| (a - x).abs().total_cmp(&(b - x).abs())).unwrap_or(x)
}

/// How many apps fit. With overflow one slot goes to the "more" button.
pub fn fit_apps(count: usize, slot: f32, pad: f32, room: f32) -> usize {
    let slots = ((room - pad) / slot).floor().max(1.0) as usize;
    if count <= slots {
        count
    } else {
        slots.saturating_sub(1)
    }
}

/// Where a dragged thing belongs, given the centres of all things in order (its own included).
/// A neighbour gives way only once the pointer passes its centre.
pub fn drop_index(centres: &[f32], from: usize, x: f32) -> usize {
    let mut i = from;
    while i + 1 < centres.len() && x > centres[i + 1] {
        i += 1;
    }
    while i > 0 && x < centres[i - 1] {
        i -= 1;
    }
    i
}

pub fn move_item<T>(v: &mut Vec<T>, from: usize, to: usize) {
    if from != to && from < v.len() && to < v.len() {
        let x = v.remove(from);
        v.insert(to, x);
    }
}

/// Where a window of that size goes when it is dropped at a point: around it, but never over the
/// edges of `work`, and no larger than that.
pub fn land(size: (f32, f32), at: (f32, f32), work: Rect) -> Rect {
    let (w, h) = (size.0.min(work.w), size.1.min(work.h));
    let within = |v: f32, a: f32, b: f32| v.clamp(a, b.max(a)).round();
    rect(within(at.0 - w / 2.0, work.x, work.right() - w), within(at.1 - h / 2.0, work.y, work.bottom() - h), w, h)
}

/// Which edges of `r` a point is about to pull: -1 for left or top, 1 for right or bottom. Near a corner it is both.
pub fn edges(r: Rect, x: f32, y: f32, band: f32, corner: f32) -> Option<(i8, i8)> {
    if !r.contains(x, y) {
        return None;
    }
    let side = |a: f32, b: f32, near: f32| if a < near { -1 } else if b < near { 1 } else { 0 };
    let at = |near: f32| (side(x - r.x, r.right() - x, near), side(y - r.y, r.bottom() - y, near));
    let (c, e) = (at(corner), at(band));
    match (c.0 != 0 && c.1 != 0, e) {
        (true, _) => Some(c),
        (_, (0, 0)) => None,
        _ => Some(e),
    }
}
/// `r` with some of its edges pulled by `(dx, dy)`. The other edges stay where they are, all of it stays inside `room`,
/// and it gets no smaller than `least` unless there is no room for that.
pub fn pulled(r: Rect, edge: (i8, i8), by: (f32, f32), least: (f32, f32), room: Rect) -> Rect {
    let axis = |a: f32, b: f32, e: i8, d: f32, least: f32, lo: f32, hi: f32| match e {
        -1 => ((a + d).round().min(b - least).max(lo), b),
        1 => (a, (b + d).round().max(a + least).min(hi)),
        _ => (a, b),
    };
    let (l, rr) = axis(r.x, r.right(), edge.0, by.0, least.0, room.x, room.right());
    let (t, b) = axis(r.y, r.bottom(), edge.1, by.1, least.1, room.y, room.bottom());
    rect(l, t, rr - l, b - t)
}

/// Which of the parts of a list, that begin at `tops`, is the one being looked at. Close to the end the last ones
/// cannot get to the top any more, so they take their turn on the way down the view.
pub fn part_at(tops: &[f32], scroll: f32, limit: f32, view: f32) -> usize {
    let end = if view > 0.0 { ((scroll - (limit - view).max(0.0)) / view.min(limit.max(1.0))).clamp(0.0, 1.0) } else { 0.0 };
    let line = scroll + 40.0 + end * (view - 40.0).max(0.0);
    tops.iter().rposition(|t| *t <= line).unwrap_or(0)
}
/// Tight bounding box `(x, y, w, h)` covering `boxes`, clamped to `0..w` and `0..h`.
/// Empty input yields `(0, 0, 1, 1)` so an input window stays tiny and never spans the screen.
pub fn input_bounds(boxes: &[(i32, i32, i32, i32, i32)], w: i32, h: i32) -> (i32, i32, i32, i32) {
    let (mw, mh) = (w.max(0), h.max(0));
    let (mut min_x, mut min_y, mut max_x, mut max_y) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
    for &(l, t, r, b, _) in boxes {
        let (l, t, r, b) = (l.clamp(0, mw), t.clamp(0, mh), r.clamp(0, mw), b.clamp(0, mh));
        if r > l && b > t {
            min_x = min_x.min(l);
            min_y = min_y.min(t);
            max_x = max_x.max(r);
            max_y = max_y.max(b);
        }
    }
    if min_x < max_x && min_y < max_y {
        (min_x, min_y, max_x - min_x, max_y - min_y)
    } else {
        (0, 0, 1, 1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_panel_grows_to_where_there_is_room() {
        let p = |kind, x, w| Placed { kind, x, w };
        // The apps at the left, the pill next to them, nothing up to the clock far away.
        let row = [p(0, 8.0, 400.0), p(1, 416.0, 200.0), p(2, 2400.0, 70.0)];
        let x = best_place(&row, 1, 456.0, 2560.0, 8.0, 8.0);
        assert!((416.0..=417.0).contains(&x), "{x}");
        let new = grow_apart(&row, 1, 456.0, (x - 416.0) / (200.0 - 456.0), 2560.0, 8.0, 8.0);
        assert!(new.len() == 3 && new[0] == row[0] && new[2] == row[2], "{new:?}");
        // With room on both sides it opens to both.
        let row = [p(0, 8.0, 100.0), p(1, 1200.0, 200.0), p(2, 2400.0, 70.0)];
        assert!((best_place(&row, 1, 456.0, 2560.0, 8.0, 8.0) - 1072.0).abs() < 1.0);
        // In a tight row somebody leaves, and rather the small one.
        let row = [p(0, 8.0, 300.0), p(1, 316.0, 100.0), p(2, 424.0, 60.0)];
        let x = best_place(&row, 1, 400.0, 760.0, 8.0, 8.0);
        assert!(x >= 316.0 - 1.0, "{x}");
        // At the edge it stays on the screen.
        let row = [p(0, 8.0, 40.0), p(1, 700.0, 52.0)];
        let x = best_place(&row, 1, 400.0, 760.0, 8.0, 8.0);
        assert!((351.0..=353.0).contains(&x), "{x}");
    }
    #[test]
    fn a_place_is_the_same_seen_from_every_edge() {
        let screen = (1920.0, 1080.0);
        let seat = Seat { at: 100.0, len: 42.0, off: 8.0, deep: 46.0 };
        for (edge, r, anchor, inward) in [
            (Edge::Bottom, rect(100.0, 1026.0, 42.0, 46.0), (0.5, 1.0), (0.0, -3.0)),
            (Edge::Top, rect(100.0, 8.0, 42.0, 46.0), (0.5, 0.0), (0.0, 3.0)),
            (Edge::Left, rect(8.0, 100.0, 46.0, 42.0), (0.0, 0.5), (3.0, 0.0)),
            (Edge::Right, rect(1866.0, 100.0, 46.0, 42.0), (1.0, 0.5), (-3.0, 0.0)),
        ] {
            assert_eq!((edge.place(screen, seat), edge.seat(screen, r)), (r, seat), "{edge:?}");
            assert_eq!((edge.anchor(), edge.inward(3.0)), (anchor, inward), "{edge:?}");
            assert_eq!(edge.turn(edge.turn((3.0, 4.0))), (3.0, 4.0));
            assert_eq!(edge.slide(r, 7.0), edge.place(screen, Seat { at: 7.0, ..seat }));
        }
        assert_eq!((seat.end(), seat.middle(), seat.far()), (142.0, 121.0, 54.0));
    }
    #[test]
    fn things_that_were_put_somewhere_stay_there() {
        let at = |v: Vec<Placed<char>>| v.iter().map(|p| (p.kind, p.x)).collect::<Vec<_>>();
        // With room for all of them everybody is where it wants to be, whatever the order.
        assert_eq!(at(spread(&[('b', 100.0, 700.0), ('a', 50.0, 8.0)], 1000.0, 8.0, 8.0)), [('a', 8.0), ('b', 700.0)]);
        // Two on top of each other give way by the same.
        assert_eq!(at(spread(&[('a', 100.0, 400.0), ('b', 100.0, 410.0)], 1000.0, 10.0, 8.0)), [('a', 350.0), ('b', 460.0)]);
        // At an edge there is nowhere to go but in.
        assert_eq!(at(spread(&[('a', 100.0, 8.0), ('b', 100.0, 20.0)], 1000.0, 10.0, 8.0)), [('a', 8.0), ('b', 118.0)]);
        assert_eq!(at(spread(&[('a', 100.0, 892.0), ('b', 100.0, 899.0)], 1000.0, 10.0, 8.0)), [('a', 782.0), ('b', 892.0)]);
        for n in 1..9 {
            let items: Vec<_> = (0..n).map(|i| (i, 60.0 + i as f32 * 7.0, (i * i * 137 % 900) as f32)).collect();
            let v = spread(&items, 1000.0, 8.0, 8.0);
            assert!(v.len() == n && v.windows(2).all(|p| p[0].x + p[0].w + 7.0 <= p[1].x) && v[0].x >= 8.0 && v[n - 1].x + v[n - 1].w <= 992.0, "{v:?}");
        }
        // Something wide at the very edge comes before something narrow close to it.
        assert_eq!(at(spread(&[('a', 60.0, 38.0), ('b', 300.0, 8.0), ('c', 60.0, 900.0), ('d', 300.0, 692.0)], 1000.0, 8.0, 8.0)), [('b', 8.0), ('a', 316.0), ('c', 624.0), ('d', 692.0)]);
        assert!(spread::<char>(&[], 1000.0, 8.0, 8.0).is_empty());
    }
    #[test]
    fn a_panel_only_pushes_what_is_in_its_way() {
        let row = [('a', 8.0, 100.0), ('b', 400.0, 100.0), ('c', 520.0, 80.0), ('d', 900.0, 92.0)].map(|p| Placed { kind: p.0, x: p.1, w: p.2 });
        let v = grow_apart(&row, 'b', 300.0, 0.5, 1000.0, 8.0, 8.0);
        assert_eq!(v.iter().map(|p| (p.kind, p.x)).collect::<Vec<_>>(), [('a', 8.0), ('b', 300.0), ('c', 608.0), ('d', 900.0)]);
        // Who has no room left leaves.
        let v = grow_apart(&row, 'b', 700.0, 0.0, 1000.0, 8.0, 8.0);
        assert_eq!(v.iter().map(|p| (p.kind, p.x)).collect::<Vec<_>>(), [('a', 8.0), ('b', 292.0)]);
    }
    #[test]
    fn letting_go_near_something_goes_next_to_it() {
        let to = |x| snap(x, 100.0, &[(300.0, 50.0)], 1000.0, 8.0, 8.0);
        assert_eq!((to(12.0), to(885.0), to(455.0), to(365.0), to(185.0), to(620.0)), (8.0, 892.0, 450.0, 358.0, 192.0, 620.0));
        for t in [0.0, 0.3, 0.5, 1.0] {
            assert!((share_of(place_of(t, 120.0, 1900.0, 8.0), 120.0, 1900.0, 8.0) - t).abs() < 1e-4);
        }
    }
    #[test]
    fn every_letter_gets_its_turn() {
        for (n, h, view) in [(26, 118.0, 420.0), (26, 26.0, 420.0), (4, 300.0, 400.0), (2, 210.0, 400.0)] {
            let tops: Vec<f32> = (0..n).map(|i| 150.0 + i as f32 * h).collect();
            let limit = (150.0 + n as f32 * h - view).max(0.0);
            let seen: Vec<usize> = (0..=(limit as i32)).map(|s| part_at(&tops, s as f32, limit, view)).collect();
            assert!(seen.windows(2).all(|w| w[0] <= w[1] && w[1] - w[0] <= 1), "{n} {h}: in order, none left out");
            assert_eq!((seen[0], *seen.last().unwrap()), (0, n - 1));
        }
        assert_eq!(part_at(&[], 0.0, 0.0, 0.0), 0);
    }
    #[test]
    fn a_window_is_pulled_by_the_nearest_edge() {
        let r = rect(100.0, 100.0, 800.0, 600.0);
        let at = |x, y| edges(r, x, y, 8.0, 26.0);
        assert_eq!(at(103.0, 400.0), Some((-1, 0)));
        assert_eq!(at(897.0, 400.0), Some((1, 0)));
        assert_eq!(at(500.0, 697.0), Some((0, 1)));
        assert_eq!(at(880.0, 680.0), Some((1, 1)));
        assert_eq!(at(110.0, 110.0), Some((-1, -1)));
        assert_eq!((at(500.0, 400.0), at(880.0, 400.0), at(99.0, 400.0)), (None, None, None));
    }
    #[test]
    fn pulling_keeps_the_far_edge_and_the_limits() {
        let (r, least, room) = (rect(100.0, 100.0, 800.0, 600.0), (680.0, 460.0), rect(8.0, 8.0, 1904.0, 1000.0));
        let edge = [-1i8, 0, 1];
        for (ex, ey) in edge.iter().flat_map(|x| edge.iter().map(move |y| (*x, *y))) {
            for dx in [-5000.0, -300.0, -7.4, 0.0, 12.6, 300.0, 5000.0] {
                for dy in [-5000.0, -50.0, 0.0, 50.0, 5000.0] {
                    let n = pulled(r, (ex, ey), (dx, dy), least, room);
                    assert!(n.w >= least.0 && n.h >= least.1, "{n:?}");
                    assert!(n.x >= room.x && n.y >= room.y && n.right() <= room.right() && n.bottom() <= room.bottom(), "{n:?}");
                    if ex != -1 { assert_eq!(n.x, r.x); }
                    if ex != 1 { assert_eq!(n.right(), r.right()); }
                    if ey != -1 { assert_eq!(n.y, r.y); }
                    if ey != 1 { assert_eq!(n.bottom(), r.bottom()); }
                }
            }
        }
    }
    #[test]
    fn a_dropped_window_stays_on_its_screen() {
        let work = rect(-1920.0, 360.0, 1920.0, 1040.0);
        assert_eq!(land((800.0, 600.0), (-960.0, 880.0), work), rect(-1360.0, 580.0, 800.0, 600.0));
        assert_eq!(land((800.0, 600.0), (-1919.0, 361.0), work), rect(-1920.0, 360.0, 800.0, 600.0));
        assert_eq!(land((800.0, 600.0), (-1.0, 1399.0), work), rect(-800.0, 800.0, 800.0, 600.0));
        assert_eq!(land((2560.0, 1400.0), (-5.0, 900.0), work), work);
    }
    fn it(k: char, w: f32) -> Item<char> {
        Item { kind: k, w }
    }
    fn even(p: &[Placed<char>]) -> bool {
        p.windows(2).all(|w| (w[1].x - w[0].x - w[0].w - 8.0).abs() < 1e-3)
    }
    #[test]
    fn the_row_is_centred_whatever_is_in_it() {
        for items in [vec![it('p', 230.0)], vec![it('s', 232.0), it('p', 230.0), it('a', 346.0), it('i', 96.0)], vec![it('p', 200.0), it('a', 300.0)]] {
            let p = row(&items, 1920.0, 8.0);
            let last = p.last().unwrap();
            assert!(even(&p) && p.len() == items.len(), "{p:?}");
            assert!((p[0].x - (1920.0 - last.x - last.w)).abs() <= 1.0, "{p:?}");
        }
    }
    #[test]
    fn neighbours_step_back_from_the_one_that_grows() {
        let r = row(&[it('s', 200.0), it('p', 200.0), it('a', 300.0)], 1200.0, 8.0);
        let p = grow(&r, 'p', 400.0, 0.5, 1200.0, 8.0, 8.0);
        assert!(even(&p) && p.len() == 3);
        assert_eq!(p[1].x + 200.0, r[1].x + 100.0, "it stays over the same place");
        // The one at the end grows outwards and nobody has to move.
        let p = grow(&r, 's', 300.0, 1.0, 1200.0, 8.0, 8.0);
        assert_eq!((p[0].x + p[0].w, p[1], p[2]), (r[0].x + r[0].w, r[1], r[2]));
    }
    #[test]
    fn what_grows_stays_on_the_screen() {
        let r = row(&[it('w', 100.0), it('s', 200.0), it('p', 200.0), it('a', 300.0)], 1000.0, 8.0);
        let p = grow(&r, 's', 400.0, 1.0, 1000.0, 8.0, 8.0);
        assert_eq!(p[0], Placed { kind: 's', x: 8.0, w: 400.0 });
        assert!(even(&p) && p.last().unwrap().x + p.last().unwrap().w <= 992.0);
        assert_eq!(p.iter().map(|p| p.kind).collect::<String>(), "spa", "the outermost gives way");
    }
    #[test]
    fn overflow_keeps_room_for_more() {
        assert_eq!(fit_apps(5, 40.0, 10.0, 210.0), 5);
        assert_eq!(fit_apps(6, 40.0, 10.0, 210.0), 4);
        assert_eq!(fit_apps(3, 40.0, 10.0, 0.0), 0);
    }
    #[test]
    fn neighbours_wait_for_the_pointer() {
        let c = [20.0, 60.0, 100.0, 140.0];
        assert_eq!(drop_index(&c, 1, 95.0), 1);
        assert_eq!(drop_index(&c, 1, 101.0), 2);
        assert_eq!(drop_index(&c, 1, 500.0), 3);
        assert_eq!(drop_index(&c, 3, 19.0), 0);
        let mut v = vec![1, 2, 3, 4];
        move_item(&mut v, 0, 2);
        assert_eq!(v, [2, 3, 1, 4]);
    }
    #[test]
    fn input_bounds_tightly_wraps_active_regions() {
        assert_eq!(input_bounds(&[], 1920, 1080), (0, 0, 1, 1));
        assert_eq!(input_bounds(&[(500, 500, 500, 520, 0), (-50, -50, -10, -10, 0)], 1920, 1080), (0, 0, 1, 1));
        let bar_and_panel = [(400, 1020, 1520, 1080, 20), (760, 420, 1160, 1020, 24)];
        let b = input_bounds(&bar_and_panel, 1920, 1080);
        assert_eq!(b, (400, 420, 1120, 660));
        assert!(b.2 < 1920 && b.3 < 1080);
        assert_eq!(input_bounds(&[(-40, 1030, 2000, 1120, 18)], 1920, 1080), (0, 1030, 1920, 50));
    }
}
