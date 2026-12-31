//! Settings. Each page is a list of rows; every change applies at once.
use super::bar::{limit, utc};
use super::welcome::mark;
use crate::state::*;
use crate::ui::*;
use smooth_core::color::Color;
use smooth_core::config::*;
use smooth_core::date::minutes;
use smooth_core::i18n::{plural, tr};
use smooth_core::usage::seats;
use smooth_core::{rect, Rect};
use std::rc::Rc;

pub const W: f32 = 880.0;
pub const H: f32 = 680.0;
/// Smaller than this and the rows would not look right.
const LEAST: (f32, f32) = (700.0, 480.0);
const NAV: f32 = 216.0;
const WIDEST: f32 = 860.0;
const ROW_PAD: f32 = 16.0;
/// The names of the groups in the list of pages. The first pages need none.
const GROUPS: [&str; 3] = ["Desktop", "Features", "Gumdrop"];

/// How small and how large they can be on this screen.
fn limits(ctx: Ctx) -> ((f32, f32), (f32, f32)) {
    let most = ((ctx.w - 24.0).max(1.0), (ctx.h - 90.0).max(1.0));
    ((LEAST.0.min(most.0), LEAST.1.min(most.1)), most)
}
pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    let (least, most) = limits(ctx);
    let (w, h) = st.sheet_size.unwrap_or((W, H));
    (w.clamp(least.0, most.0), h.clamp(least.1, most.1))
}
/// Where they are after an edge was pulled that far.
pub fn pulled(ctx: Ctx, was: Rect, edge: (i8, i8), by: (f32, f32)) -> Rect {
    use crate::layout::MARGIN;
    let (least, most) = limits(ctx);
    let mut r = smooth_core::layout::pulled(was, edge, by, least, rect(MARGIN, MARGIN, ctx.w - 2.0 * MARGIN, ctx.h - 2.0 * MARGIN));
    // The edge that is not pulled stays, also when there is no more to have.
    if r.w > most.0 {
        r = rect(if edge.0 < 0 { r.right() - most.0 } else { r.x }, r.y, most.0, r.h);
    }
    if r.h > most.1 {
        r = rect(r.x, if edge.1 < 0 { r.bottom() - most.1 } else { r.y }, r.w, most.1);
    }
    r
}
/// The words somebody is looking for in the settings.
pub fn query(st: &State) -> Vec<String> {
    st.draft(Field::Settings).to_lowercase().split_whitespace().map(str::to_string).collect()
}

/// What the page is called, for whoever wants to go there.
pub fn named(p: Page) -> &'static str {
    page(p).1
}
fn page(p: Page) -> (char, &'static str) {
    match p {
        Page::General => (g::SETTINGS, tr("General")),
        Page::Look => (g::BRUSH, tr("Appearance")),
        Page::Bar => (g::SCREEN, tr("Bar")),
        Page::Items => (g::APPS, "Apps & Widgets"),
        Page::Home => (g::HOME, "Start & Home"),
        Page::Alerts => (g::BELL, tr("Notifications")),
        Page::Keys => (g::KEYBOARD, tr("Shortcuts")),
        Page::Ai => (g::BOLT, "AI Limits"),
        Page::Feeds => (g::GLOBE, "Weather & Calendar"),
        Page::Mail => (g::MAIL, "Mail"),
        Page::Phone => (g::PHONE, "iPhone"),
        Page::Privacy => (g::SHIELD, tr("Privacy")),
        Page::Story => (g::STORY, "Patch Notes"),
        Page::About => (g::INFO, tr("About")),
    }
}

/// What there is on a page, in a few words.
fn about(p: Page) -> &'static str {
    match p {
        Page::General => "Language, startup, volume, and backup",
        Page::Look => "Style, color, and panels",
        Page::Bar => "Position, layout, and visibility",
        Page::Items => "What the bar shows and how it behaves",
        Page::Home => "Start menu, search, and the home panel",
        Page::Alerts => "What appears, where, and for how long",
        Page::Keys => "Keyboard, Alt+Tab, and window tools",
        Page::Feeds => "Location, units, and shared calendars",
        Page::Mail => "Gmail account and notifications",
        Page::Phone => "Calls, messages, and notifications",
        Page::Ai => "Usage limits of your AI plans",
        Page::Privacy => "What stays on this PC and what goes online",
        Page::Story => "What changed in each version",
        Page::About => "Version and updates",
    }
}
/// The sign of a page: all of the same size and with lines of the same weight.
fn sign(ui: &Ui, p: Page, r: Rect, col: Color) {
    if p != Page::Bar {
        return ui.p.icon(page(p).0, r, 16.0, col);
    }
    // A screen with a bar at its lower edge.
    let b = r.center(15.0, 12.0);
    ui.p.stroke(b, if ui.lit_round(1.0) > 0.0 { 2.5 } else { 0.0 }, 1.1, col);
    ui.p.fill(rect(b.x + 3.5, b.bottom() - 4.0, b.w - 7.0, 1.6), 0.8, col);
}

pub fn draw(ui: &mut Ui, p: Page) {
    let c = ui.c;
    let mut a = ui.p.area();
    let mut nav = a.cut_left(NAV).inset(12.0, 14.0);
    let mut top = nav.cut_top(46.0);
    top.cut_left(10.0);
    mark(ui, top.cut_left(22.0).center(20.0, 20.0));
    top.cut_left(10.0);
    ui.text(smooth_core::APP, top, 15.0, 600, c.text);
    ui.field(nav.cut_top(36.0), Field::Settings, "Search settings", Some(g::SEARCH), 13.0);
    nav.cut_top(10.0);
    let find = query(ui.st);
    // A low window has lower lines, so that all pages can be seen.
    // With names for the groups where there is room, and otherwise only with some space between them.
    let (many, groups) = (Page::ALL.len() as f32, GROUPS.len() as f32);
    let names = nav.h >= many * 31.0 + groups * 32.0;
    let apart = if names { 32.0 } else { (nav.h * 0.02).min(10.0) };
    let line = ((nav.h - apart * groups) / many).min(37.0);
    for x in Page::ALL {
        if let Some(i) = Page::GROUPS.iter().position(|g| *g == x) {
            let r = nav.cut_top(apart);
            if names {
                ui.text(GROUPS[i], rect(r.x + 12.0, r.bottom() - 22.0, r.w - 24.0, 18.0), 12.0, 500, c.dim);
            }
        }
        let r = nav.cut_top(line).inset(0.0, 1.5);
        let on = x == p && find.is_empty();
        let name = page(x).1;
        if on {
            ui.p.fill(r, ui.lit_round(10.0), c.track);
        }
        ui.spot(r, name, 10.0, Act::Open(What::Settings(x))).role = Role::Radio(on);
        // Signs, names of groups and the search all begin on the same line.
        let mut q = r.inset(12.0, 0.0);
        sign(ui, x, q.cut_left(16.0), if on { c.accent } else { c.dim });
        q.cut_left(12.0);
        ui.text(name, q, 13.0, if on { 600 } else { 400 }, c.text);
        if x == Page::About && ui.st.update.newer().is_some() {
            ui.p.circle(r.right() - 14.0, r.cy(), 3.5, c.accent);
        }
    }
    ui.p.fill(rect(a.x, a.y + 16.0, 1.0, a.h - 32.0), 0.0, c.line);
    let mut a = a.inset(26.0, 16.0);
    let mut head = a.cut_top(48.0);
    ui.icon_button(head.cut_right(34.0).offset(0.0, -4.0).center(32.0, 32.0), g::CLOSE, tr("Close"), Act::Close);
    let (name, words) = if find.is_empty() { (page(p).1, about(p)) } else { ("Search Results", "Across all pages") };
    ui.text(name, head.cut_top(27.0), 20.0, 600, c.text);
    ui.text(words, head.cut_top(19.0), 12.5, 400, c.dim);
    // In a wide window the rows would be so long that one loses the line.
    let a = rect(a.x + ((a.w - WIDEST) / 2.0).max(0.0).floor(), a.y, a.w.min(WIDEST), a.h);
    // Measure the page by laying it out without painting.
    let h = {
        let mut l = List::new(ui, rect(0.0, 0.0, a.w, 1e5), true);
        l.all(p);
        1e5 - l.a.h
    };
    if !find.is_empty() && h <= 0.0 {
        return ui.empty(a, g::SEARCH, tr("Nothing found"), "Try another word, such as \u{201c}color\u{201d} or \u{201c}clock\u{201d}.");
    }
    ui.out.body = Some((a, h + 12.0));
}

pub fn body(ui: &mut Ui, p: Page) {
    let a = ui.p.area();
    // Rows that belong together lie on one card. How high it is only turns out once they have all been laid out.
    let cards = {
        let mut l = List::new(ui, a, true);
        l.all(p);
        l.apart(0.0);
        l.cards
    };
    let (q, col) = (ui.round() * 0.88, ui.c.card);
    for r in cards {
        ui.plate(r, q, col);
    }
    List::new(ui, a, false).all(p);
}

struct List<'u, 'a, 'p> {
    ui: &'u mut Ui<'a, 'p>,
    a: Rect,
    dry: bool,
    /// The words that are looked for. Without any, all rows are shown.
    find: Vec<String>,
    /// The page and the section the next row is in, and whether that has been written down.
    page: &'static str,
    part: String,
    told: bool,
    /// The card the next row goes on, if there is one already, and those that are complete.
    card: Option<Rect>,
    cards: Vec<Rect>,
    /// How far from the side of a card its words begin, and how far from its first and last edge: more, the rounder it is.
    pad: f32,
    lip: f32,
    /// How much more room the control of the next row takes.
    taller: f32,
}

type Pick<'x> = (&'x str, bool, Change);

impl<'u, 'a, 'p> List<'u, 'a, 'p> {
    fn new(ui: &'u mut Ui<'a, 'p>, a: Rect, dry: bool) -> Self {
        let find = query(ui.st);
        let q = ui.round() * 0.88;
        let (pad, lip) = (ROW_PAD.max(q * 0.72).round(), ((q - 16.0) * 0.3).max(0.0).round());
        List { ui, a, dry, find, page: "", part: String::new(), told: false, card: None, cards: vec![], pad, lip, taller: 0.0 }
    }
    /// The rows of a page, or of every page those that somebody is looking for.
    fn all(&mut self, p: Page) {
        if self.find.is_empty() {
            // These begin with a card, and not with the name of a section.
            if matches!(p, Page::Look | Page::Story) {
                self.a.cut_top(14.0);
            }
            return rows(self, p);
        }
        for p in Page::ALL {
            (self.page, self.part, self.told) = (page(p).1, String::new(), false);
            rows(self, p);
        }
    }
    fn section(&mut self, s: &str) {
        if self.find.is_empty() {
            self.heading(s);
        } else {
            // Written down once there is a row to go with it.
            (self.part, self.told) = (s.into(), false);
        }
    }
    /// The next row begins another card, that far below this one.
    fn apart(&mut self, by: f32) {
        if let Some(mut r) = self.card.take() {
            r.h += self.lip;
            self.cards.push(r);
            self.a.cut_top(by + self.lip);
        }
    }
    fn heading(&mut self, s: &str) {
        // Further from what is above it than from its own rows, and in line with the title of the page.
        self.apart(0.0);
        let r = self.a.cut_top(44.0);
        if !self.dry && self.ui.st.led_to == Some(s) {
            let w = self.ui.p.measure(s, 13.0, 600);
            self.ui.out.ring = Some((rect(r.x - 8.0, r.bottom() - 32.0, w + 16.0, 28.0), self.ui.lit_round(9.0)));
        }
        if !self.dry {
            self.ui.text(s, rect(r.x, r.bottom() - 28.0, r.w, 20.0), 13.0, 600, self.ui.c.text);
        }
    }
    /// Whether a row is to be shown: every word is somewhere in it, or in where it is.
    fn wanted(&mut self, title: &str, sub: &str, more: &str) -> bool {
        if self.find.is_empty() {
            return true;
        }
        let all = [self.page, &self.part, title, sub, more].join("\n").to_lowercase();
        if !self.find.iter().all(|w| all.contains(w.as_str())) {
            return false;
        }
        if !std::mem::replace(&mut self.told, true) {
            let s = if self.part.is_empty() || self.part == self.page { self.page.to_string() } else { format!("{}  \u{203a}  {}", self.page, self.part) };
            self.heading(&s);
        }
        true
    }
    /// Something larger than a row. `about`: the words it can be found by.
    fn block(&mut self, about: &str, h: f32) -> Option<Rect> {
        if !self.wanted(about, "", "") {
            return None;
        }
        self.apart(8.0);
        let r = self.a.cut_top(h + 8.0);
        (!self.dry).then(|| rect(r.x, r.y, r.w, h))
    }
    /// Inline controls use the padded content area. A switch uses the entire card.
    fn row(&mut self, title: &str, sub: &str, ctl: f32) -> Option<Rect> {
        self.place(title, sub, ctl, false, "").map(|r| r.inset(self.pad, 0.0))
    }
    fn whole(&mut self, title: &str, sub: &str, ctl: f32) -> Option<Rect> {
        self.place(title, sub, ctl, false, "")
    }
    /// The card of a row, or the part of it for the control: below the words when there is no room beside them.
    fn place(&mut self, title: &str, sub: &str, ctl: f32, below: bool, more: &str) -> Option<Rect> {
        if !self.wanted(title, sub, more) {
            return None;
        }
        let inner = self.a.w - 2.0 * self.pad;
        let below = below || ctl > 60.0 && inner - ctl - 14.0 < self.ui.p.measure(title, 13.5, 400).max(if sub.is_empty() { 0.0 } else { 120.0 });
        // Words that do not fit go on in a second line. Before there is a third one, the control goes below them.
        let more = |w: f32| if sub.is_empty() || self.ui.p.measure(sub, 12.0, 400) <= w { 0.0 } else { (self.ui.p.shared().measure(sub, 12.0, 400, Some(w)).1 - 16.0).clamp(0.0, 64.0).ceil() };
        let beside = inner - ctl - 14.0;
        let below = below || ctl > 60.0 && more(beside) > 20.0;
        let w = if below { inner } else { beside };
        let more = more(w);
        let words = if sub.is_empty() { 48.0 } else { 60.0 + more };
        let first = self.card.is_none();
        let lip = if first { self.lip } else { 0.0 };
        self.a.cut_top(lip);
        let r = self.a.cut_top(words + if below { 42.0 + self.taller } else { 0.0 });
        let all = self.card.get_or_insert(rect(r.x, r.y - lip, r.w, 0.0));
        all.h = r.bottom() - all.y;
        if self.dry {
            return None;
        }
        let c = self.ui.c;
        if self.ui.st.led_to == Some(title) {
            let (b, q) = (r.inset(3.0, 3.0), (self.ui.round() * 0.88 - 3.0).max(0.0));
            self.ui.p.fill(b, q, c.accent.alpha(0.16));
            self.ui.out.ring = Some((b, q));
        }
        let q = r.inset(self.pad, 0.0);
        if !first {
            self.ui.p.fill(rect(q.x, r.y - 0.5, r.right() - q.x, 1.0), 0.0, c.line);
        }
        if sub.is_empty() {
            self.ui.text(title, rect(q.x, q.y, w, words), 13.5, 400, c.text);
        } else {
            self.ui.text(title, rect(q.x, q.y + 11.0, w, 20.0), 13.5, 400, c.text);
            if more > 0.0 {
                self.ui.para(sub, rect(q.x, q.y + 32.0, w, 18.0 + more), 12.0, c.dim);
            } else {
                self.ui.text(sub, rect(q.x, q.y + 31.0, w, 18.0), 12.0, 400, c.dim);
            }
        }
        Some(if below { rect(r.x, r.y + words - 4.0, r.w, 36.0) } else { r })
    }
    fn toggle(&mut self, title: &str, sub: &str, on: bool, f: fn(&mut Config)) {
        self.switch(title, sub, on, Act::Set(Rc::new(f)));
    }
    fn switch(&mut self, title: &str, sub: &str, on: bool, act: Act) {
        if let Some(r) = self.whole(title, sub, 44.0) {
            let round = (self.ui.round() * 0.88 - 3.0).max(0.0);
            self.ui.toggle(r, self.pad, round, on, title, act);
            if let Some(s) = self.ui.out.spots.last_mut() {
                s.lit = Some(r.inset(3.0, 3.0));
            }
        }
    }
    fn slide(&mut self, title: &str, sub: &str, v: f32, slide: Slide) {
        if let Some(q) = self.row(title, sub, 230.0) {
            self.ui.slider(rect(q.right() - 220.0, q.cy() - 15.0, 220.0, 30.0), v, None, title, slide);
        }
    }
    fn pick(&mut self, title: &str, sub: &str, items: &[Pick]) {
        self.choose(title, sub, &items.iter().map(|(l, on, f)| (l.to_string(), *on, Act::Set(f.clone()))).collect::<Vec<_>>());
    }
    fn choose(&mut self, title: &str, sub: &str, items: &[(String, bool, Act)]) {
        let w = items.iter().map(|i| self.ui.p.measure(&i.0, 12.5, 600)).fold(0.0, f32::max) + 26.0;
        let (n, inner) = (items.len() as f32, self.a.w - 2.0 * self.pad);
        // Closer together at first, then with less room for the words; when even that is too tight, below them.
        let least = (w - 14.0) * n;
        let room = inner - 14.0 - self.ui.p.measure(title, 13.5, 400).max(if sub.is_empty() { 0.0 } else { 150.0 });
        let cap = if least <= inner * 0.62 { inner * 0.62 } else { room };
        let below = least > cap;
        let w = (w * n).min(if below { inner } else { cap });
        let labels = items.iter().map(|i| i.0.as_str()).collect::<Vec<_>>().join(" ");
        let Some(q) = self.place(title, sub, w, below, &labels).map(|r| r.inset(self.pad, 0.0)) else { return };
        let r = rect(q.right() - w, q.cy() - 17.0, w, 34.0);
        let from = self.ui.out.spots.len();
        self.ui.segments(r, items);
        // Whoever cannot see the row hears which one it is.
        self.ui.out.spots[from..].iter_mut().for_each(|s| s.detail = title.into());
    }
    /// Several things in one row, each on or off by itself. In more than one line when there are many.
    fn many(&mut self, title: &str, sub: &str, items: &[Pick]) {
        const LINE: f32 = 34.0;
        let w = items.iter().map(|i| self.ui.p.measure(i.0, 12.5, 600)).fold(0.0, f32::max) + 26.0;
        let inner = self.a.w - 2.0 * self.pad;
        let across = ((inner / w) as usize).clamp(1, items.len());
        if across == items.len() {
            let from = self.ui.out.spots.len();
            self.pick(title, sub, items);
            self.ui.out.spots[from..].iter_mut().zip(items).for_each(|(s, i)| s.role = Role::Toggle(i.1));
            return;
        }
        // As even as it gets: six are three and three, not five and one.
        let lines = items.len().div_ceil(across);
        let across = items.len().div_ceil(lines);
        let labels = items.iter().map(|i| i.0).collect::<Vec<_>>().join(" ");
        self.taller = (LINE + 6.0) * (lines - 1) as f32;
        let q = self.place(title, sub, inner, true, &labels);
        self.taller = 0.0;
        let Some(q) = q.map(|r| r.inset(self.pad, 0.0)) else { return };
        for (n, part) in items.chunks(across).enumerate() {
            let r = rect(q.x, q.y + 1.0 + (LINE + 6.0) * n as f32, q.w * part.len() as f32 / across as f32, LINE);
            let from = self.ui.out.spots.len();
            self.ui.segments(r, &part.iter().map(|(l, on, f)| (l.to_string(), *on, Act::Set(f.clone()))).collect::<Vec<_>>());
            for (s, i) in self.ui.out.spots[from..].iter_mut().zip(part) {
                (s.role, s.detail) = (Role::Toggle(i.1), title.into());
            }
        }
    }
    /// A few buttons next to each other.
    fn buttons(&mut self, title: &str, sub: &str, items: &[(&str, Act)]) {
        const GAP: f32 = 6.0;
        let w: Vec<f32> = items.iter().map(|i| self.ui.p.measure(i.0, 13.0, 600) + 28.0).collect();
        let all = w.iter().sum::<f32>() + GAP * (items.len() - 1) as f32;
        let labels = items.iter().map(|i| i.0).collect::<Vec<_>>().join(" ");
        let Some(q) = self.place(title, sub, all, false, &labels).map(|r| r.inset(self.pad, 0.0)) else { return };
        let mut x = q.right() - all;
        for ((label, act), w) in items.iter().zip(w) {
            self.ui.button(rect(x, q.cy() - 16.0, w, 32.0), None, label, Kind::Normal, act.clone()).detail = title.into();
            x += w + GAP;
        }
    }
    /// A version and what it brought. Closed it is only a line.
    fn version(&mut self, i: usize, v: &crate::story::Version) {
        use crate::story::Line;
        let name = if v.number == "?" { String::new() } else { v.number.to_string() };
        const LINE: f32 = 52.0;
        // Between the line that opens it and what it opens.
        const GAP: f32 = 6.0;
        const HEAD: f32 = 34.0;
        const TITLE: f32 = 21.0;
        const PLACE: f32 = 19.0;
        // The button that leads to it.
        const GO: f32 = 66.0;
        let open = self.ui.st.unfolded.contains(&i);
        let w = self.a.w - 2.0 * self.pad;
        let sh = self.ui.p.shared();
        let high_in = |t: &str, size: f32, w: f32| if t.is_empty() { 0.0 } else { sh.measure(t, size, 400, Some(w)).1.ceil() };
        let tall = |t: &str, size: f32| high_in(t, size, w);
        let words = |c: &crate::story::Change| high_in(c.text, 13.0, if c.place.is_empty() { w } else { w - GO - 18.0 });
        let about = if v.about.is_empty() { 0.0 } else { tall(v.about, 13.5) + 14.0 };
        let high = |l: &Line| match l {
            Line::Head(_) => HEAD,
            Line::Change(c) => TITLE + words(c) + if c.place.is_empty() { 0.0 } else { PLACE } + 13.0,
        };
        let pw = w.min(620.0);
        let picture = v.picture.map_or(0.0, |_| pw * crate::story::SHAPE + 16.0);
        self.apart(8.0);
        let h = LINE + if open { GAP + picture + about + v.lines.iter().map(high).sum::<f32>() + 4.0 } else { 0.0 };
        let r = self.a.cut_top(h + 6.0).inset(0.0, 3.0);
        if self.dry {
            return;
        }
        let c = self.ui.c;
        let round = self.ui.round() * 0.88;
        self.ui.plate(r, round, c.card);
        let mut a = r.inset(self.pad, 0.0);
        let mut q = a.cut_top(LINE);
        a.cut_top(GAP);
        self.ui.p.icon(if open { g::UP } else { g::DOWN }, q.cut_right(16.0), 11.0, c.dim);
        q.cut_right(12.0);
        if !v.date.is_empty() {
            let d = self.ui.p.measure(v.date, 12.0, 400).ceil() + 2.0;
            self.ui.text(v.date, q.cut_right(d), 12.0, 400, c.dim);
            q.cut_right(12.0);
        }
        if !name.is_empty() {
            self.ui.text(&name, q.cut_left(54.0), 14.0, 600, if i == 1 { c.accent } else { c.text });
        }
        self.ui.text(v.title, q, 13.5, 600, c.text);
        let s = self.ui.spot(rect(r.x, r.y, r.w, LINE), &format!("{name} {}", v.title), round, Act::Unfold(i));
        s.role = Role::Toggle(open);
        if !open {
            return;
        }
        if about > 0.0 {
            self.ui.para(v.about, a.cut_top(about), 13.5, c.text);
        }
        if let Some(p) = v.picture {
            let b = rect(a.x, a.y, pw, pw * crate::story::SHAPE);
            a.cut_top(picture);
            let q = round.min(14.0);
            if self.ui.p.sees(b) {
                match self.ui.st.icon(&format!("{}{p}", crate::story::PICTURE)) {
                    Some(m) => self.ui.p.image(&m, b, q, 1.0),
                    None => self.ui.p.fill(b, q, c.track),
                }
            }
        }
        for l in &v.lines {
            let mut b = a.cut_top(high(l));
            match l {
                Line::Head(t) => {
                    b.cut_top(4.0);
                    self.ui.text(t, b.cut_top(20.0), 12.5, 600, c.accent);
                }
                Line::Change(x) => {
                    if let Some(act) = crate::story::go(x.place) {
                        let q = b.cut_right(GO);
                        b.cut_right(18.0);
                        let s = self.ui.button(rect(q.x, q.y + 6.0, GO, 28.0), None, "Open", Kind::Normal, act);
                        s.detail = x.title.into();
                    }
                    self.ui.text(x.title, b.cut_top(TITLE), 13.5, 600, c.text);
                    self.ui.para(x.text, b.cut_top(words(x)), 13.0, c.dim);
                    if !x.place.is_empty() {
                        self.ui.text(x.place, b.cut_top(PLACE), 12.0, 400, c.faint);
                    }
                }
            }
        }
    }
    /// The code of one's own look, and a place for one from somebody else.
    fn share(&mut self) {
        const BUTTON: f32 = 92.0;
        const LINE: f32 = 36.0;
        let st = self.ui.st;
        let words = |l: &mut Self, r: Rect, title: &str, sub: &str| -> Rect {
            let c = l.ui.c;
            let round = l.ui.round() * 0.88;
            l.ui.plate(r, round, c.card);
            let mut a = r.inset(l.pad, 14.0 + l.lip);
            l.ui.text(title, a.cut_top(20.0), 14.0, 600, c.text);
            l.ui.text(sub, a.cut_top(18.0), 12.0, 400, c.dim);
            a.cut_top(10.0);
            a
        };
        if let Some(r) = self.block("Share your appearance, look, copy code", 112.0 + 2.0 * self.lip) {
            let mut a = words(self, r, "Share your appearance", "Send this code to a friend. It contains only your style and colors.");
            let mut line = a.cut_top(LINE);
            let b = line.cut_right(BUTTON);
            line.cut_right(8.0);
            let c = self.ui.c;
            let q = self.ui.small_round(LINE);
            self.ui.plate(line, q, c.well);
            let code = smooth_core::share::code(&st.cfg.look, st.dark, st.accent_now);
            self.ui.text(&code, line.inset(14.0, 0.0), 13.0, 500, c.text);
            self.ui.spot(line, "Copy code", q, Act::LookCopy).detail = code;
            let (label, kind) = if st.look_copied { ("Copied", Kind::Primary) } else { ("Copy", Kind::Normal) };
            self.ui.button(b, st.look_copied.then_some(g::CHECK), label, kind, Act::LookCopy);
        }
        let more = if st.look_said.is_some() || st.look_before.is_some() { 44.0 } else { 0.0 };
        if let Some(r) = self.block("Use a shared appearance, friend\u{2019}s look, paste code, apply", 112.0 + more + 2.0 * self.lip) {
            let mut a = words(self, r, "Use a shared appearance", "Paste a code you received, then select Apply.");
            let mut line = a.cut_top(LINE);
            let b = line.cut_right(BUTTON);
            line.cut_right(8.0);
            self.ui.field(line, Field::Look, "GUMDROP-\u{2026}", None, 13.0);
            let ready = !st.draft(Field::Look).trim().is_empty();
            self.ui.button(b, None, "Apply", if ready { Kind::Primary } else { Kind::Normal }, Act::Submit(Field::Look));
            if more > 0.0 {
                a.cut_top(12.0);
                let mut a = a.cut_top(32.0);
                if st.look_before.is_some() {
                    self.ui.button(a.cut_right(124.0), None, "Restore mine", Kind::Normal, Act::LookBack);
                    a.cut_right(8.0);
                }
                let c = self.ui.c;
                let (sign, words, col) = match st.look_said {
                    Some(Err(e)) => (g::INFO, e, c.bad),
                    Some(Ok(())) => (g::CHECK, "The shared appearance has been applied.", c.good),
                    None => (g::INFO, "Your own appearance can be restored until Gumdrop closes.", c.dim),
                };
                self.ui.p.icon(sign, a.cut_left(18.0), 13.0, col);
                a.cut_left(6.0);
                self.ui.text(words, a, 13.0, 500, if col == c.dim { c.dim } else { c.text });
            }
        }
    }
    /// The screen with all parts of the bar on it, to pick one and drag it to another place or onto another bubble.
    fn screen(&mut self) {
        /// How thick the bubbles are, and what there is between them.
        const THICK: f32 = 27.0;
        const GAP: f32 = 5.0;
        let st = self.ui.st;
        // Every part can be moved on its own from here. Until somebody does, nothing changes.
        let mut bar = st.cfg.bar.clone();
        bar.take_apart();
        let there = |i: Island| crate::layout::there(st, i);
        let picked = st.piece.filter(|i| there(*i) && bar.order.contains(i));
        let snaps = !bar.whole && bar.arrange == Arrange::Sides;
        let ctl = if picked.is_none() { 0.0 } else if snaps { 86.0 } else { 46.0 };
        // At the side of the screen there have to be as many of them on top of each other.
        let high = [Edge::Left, Edge::Right].into_iter().map(|e| {
            let on: Vec<_> = bar.bubbles().into_iter().map(|b| b.into_iter().filter(|i| there(*i) && bar.edge_of(*i) == e).count()).filter(|n| *n > 0).collect();
            on.iter().sum::<usize>() as f32 * 20.0 + on.len() as f32 * (6.0 + GAP) + 16.0
        }).fold(210.0, f32::max).min(430.0);
        let Some(r) = self.block("Layout, arrange bubbles, move settings, power, weather, clock, music, apps to the top, bottom, left, right", high + 74.0 + ctl) else { return };
        let (c, pad) = (self.ui.c, self.pad);
        self.ui.plate(r, self.ui.round() * 0.88, c.card);
        if st.led_to == Some("Arrange") {
            self.ui.out.ring = Some((r, self.ui.round() * 0.88));
        }
        let held = st.piece_at.filter(|h| there(h.0));
        let bubbles: Vec<Vec<Island>> = bar.bubbles().into_iter().map(|b| b.into_iter().filter(|i| there(*i) && held.is_none_or(|h| h.0 != *i)).collect::<Vec<_>>()).filter(|b| !b.is_empty()).collect();
        let mut a = r.inset(pad, 14.0);
        let mut head = a.cut_top(34.0);
        if st.cfg.bar.apart || !st.cfg.bar.elsewhere.is_empty() {
            self.ui.button(head.cut_right(70.0).center(70.0, 32.0), None, "Reset", Kind::Quiet, Act::Set(Rc::new(|c| c.bar.put_together())));
        }
        self.ui.text(picked.map_or("Arrange", part_name), head.cut_top(18.0), 13.5, if picked.is_some() { 600 } else { 400 }, c.text);
        let words = match (held, picked) {
            (Some(_), _) if bar.whole => "Drop it between two others.",
            (Some(_), _) => "Drop it on a bubble to combine them, or anywhere along an edge.",
            (_, None) => "Drag a part to another place, or onto a bubble to combine them.",
            (_, Some(_)) => "It is marked on your bar, too. Drag it, or use the buttons below.",
        };
        self.ui.text(words, head.cut_top(16.0), 12.0, 400, c.dim);
        a.cut_top(12.0);
        let screen = a.cut_top(high);
        let q = self.ui.small_round(40.0).max(8.0);
        self.ui.p.fill(screen, q, c.well);
        self.ui.p.stroke(screen, q, 1.0, c.line);
        let edges = bar.edges();
        let ends = |e: Edge, up: bool| if up && edges.contains(&e) { THICK + 14.0 } else { 8.0 };
        // Something along an edge of the picture: where it begins there, how long and how thick it is.
        let along = |edge: Edge, x: f32, w: f32, inset: f32| match edge {
            Edge::Bottom => rect(screen.x + x, screen.bottom() - 7.0 - THICK + inset, w, THICK - 2.0 * inset),
            Edge::Top => rect(screen.x + x, screen.y + 7.0 + inset, w, THICK - 2.0 * inset),
            Edge::Left => rect(screen.x + 7.0 + inset, screen.y + x, THICK - 2.0 * inset, w),
            Edge::Right => rect(screen.right() - 7.0 - THICK + inset, screen.y + x, THICK - 2.0 * inset, w),
        };
        let mut drawn: Vec<(Edge, Vec<(Island, Rect)>, Rect)> = vec![];
        for edge in &edges {
            let up = edge.upright();
            let (from, whole) = (ends(Edge::Top, up), if up { screen.h } else { screen.w });
            let room = whole - from - ends(Edge::Bottom, up);
            let mut mine: Vec<(f32, &Vec<Island>)> = bubbles.iter().filter(|b| bar.edge_of(b[0]) == *edge).map(|b| {
                let host = bar.host(b[0]);
                // The same places as on the real one.
                (match bar.arrange {
                    _ if bar.whole => 0.5,
                    Arrange::Sides => bar.side(host).at(),
                    Arrange::Free => bar.spots.get(&host).copied().unwrap_or(0.5),
                    Arrange::Together => 0.5,
                }, b)
            }).collect();
            mine.sort_by(|a, b| a.0.total_cmp(&b.0));
            let n: usize = mine.iter().map(|b| b.1.len()).sum();
            let gaps = mine.len() as f32 * (6.0 + GAP) - GAP;
            let cell = ((room - gaps) / n.max(1) as f32).min(27.0);
            let long = |b: &Vec<Island>| b.len() as f32 * cell + 6.0;
            // Those with the same place stand next to each other around it.
            let mut at: Vec<f32> = vec![];
            for (t, _) in &mine {
                let block: Vec<_> = mine.iter().filter(|o| (o.0 - t).abs() < 0.001).collect();
                let len = block.iter().map(|b| long(b.1) + GAP).sum::<f32>() - GAP;
                let before = at.iter().zip(&mine).filter(|(_, o)| (o.0 - t).abs() < 0.001).map(|(_, o)| long(o.1) + GAP).sum::<f32>();
                at.push(from + (room - len) * t + before);
            }
            // Nobody on top of anybody else, and nobody over the end.
            for i in 1..at.len() {
                at[i] = at[i].max(at[i - 1] + long(mine[i - 1].1) + GAP);
            }
            let mut end = from + room;
            for i in (0..at.len()).rev() {
                at[i] = at[i].min(end - long(mine[i].1));
                end = at[i] - GAP;
            }
            for (x, (_, b)) in at.into_iter().zip(mine) {
                let parts = b.iter().enumerate().map(|(k, i)| (*i, along(*edge, x + 3.0 + k as f32 * cell, cell, 2.0))).collect();
                drawn.push((*edge, parts, along(*edge, x, long(b), 0.0)));
            }
        }
        let round = self.ui.small_round(THICK);
        let target = held.and_then(|(_, p)| self.piece_goes(&bar, screen, &drawn, p));
        st.piece_to.set(target);
        // Where bubbles come to rest, for as long as one is on its way.
        if let Some(Place::Alone(edge, t, _)) = target {
            let up = edge.upright();
            let (from, whole) = (ends(Edge::Top, up), if up { screen.h } else { screen.w });
            let room = whole - from - ends(Edge::Bottom, up) - THICK;
            let to = if snaps { Side::near(t).at() } else if bar.arrange == Arrange::Free { t } else { 0.5 };
            if snaps {
                for s in Side::ROW {
                    let q = along(edge, from + room * s.at(), THICK, 0.0);
                    self.ui.p.circle(q.cx(), q.cy(), 3.0, c.faint);
                }
            }
            if bar.arrange != Arrange::Together {
                let q = along(edge, from + room * to, THICK, 0.0);
                self.ui.p.fill(q, round, c.accent.alpha(0.28));
                self.ui.p.stroke(q.inset(0.75, 0.75), round - 0.75, 1.5, c.accent);
            }
        }
        for (edge, parts, all) in &drawn {
            let joins = matches!(target, Some(Place::With(n, _)) if parts.iter().any(|p| p.0 == n));
            let mine = held.is_none() && picked.is_some_and(|i| parts.iter().any(|p| p.0 == i));
            self.ui.plate(*all, round, c.raised);
            if joins {
                self.ui.p.fill(*all, round, c.accent.alpha(0.22));
            }
            // What moves along with it.
            if mine || joins {
                self.ui.p.stroke(all.inset(0.75, 0.75), round - 0.75, 1.5, c.accent);
            }
            for (i, p) in parts {
                let on = held.is_none() && picked == Some(*i);
                self.part(*i, *p, (round - 2.0).max(0.0), on);
                let s = self.ui.spot(*p, part_name(*i), (round - 2.0).max(0.0), Act::Piece(*i));
                (s.role, s.tip) = (Role::Radio(on), held.is_none().then(|| part_name(*i).into()));
            }
            // Between which two it is going to be.
            let line = |at: f32, thick: f32| if edge.upright() { rect(all.x + 4.0, at - thick / 2.0, all.w - 8.0, thick) } else { rect(at - thick / 2.0, all.y + 4.0, thick, all.h - 8.0) };
            let ends = |p: &Rect| if edge.upright() { (p.y, p.bottom()) } else { (p.x, p.right()) };
            let mark = match target {
                Some(Place::With(n, after)) => parts.iter().find(|p| p.0 == n).map(|p| if after { ends(&p.1).1 } else { ends(&p.1).0 }),
                Some(Place::Alone(e, _, Some(n))) if e == *edge && bar.arrange == Arrange::Together && parts.iter().any(|p| p.0 == n) => Some(ends(all).0 - GAP / 2.0),
                Some(Place::Alone(e, _, None)) if e == *edge && bar.arrange == Arrange::Together && drawn.iter().rfind(|d| d.0 == e).is_some_and(|d| d.2 == *all) => Some(ends(all).1 + GAP / 2.0),
                _ => None,
            };
            if let Some(at) = mark {
                self.ui.p.fill(line(at, 3.0), 1.5, c.accent);
            }
        }
        // It hangs on the pointer.
        if let Some((i, (x, y))) = held {
            let q = rect(x - 16.0, y - 16.0, 32.0, 32.0);
            self.ui.p.fill(q.offset(0.0, 2.0).inset(-2.0, -2.0), 12.0, Color::BLACK.alpha(0.22));
            self.part(i, q, 10.0, true);
        }
        let Some(i) = picked else { return };
        a.cut_top(12.0);
        let up = bar.edge_of(i).upright();
        let mut line = a.cut_top(34.0);
        let (back, on) = if up { ((g::UP, "Move up"), (g::DOWN, "Move down")) } else { ((g::LEFT, "Move left"), (g::RIGHT, "Move right")) };
        for ((glyph, name), right) in [(on, true), (back, false)] {
            let b = line.cut_right(42.0);
            line.cut_right(6.0);
            let q = self.ui.small_round(34.0);
            self.ui.plate(b, q, c.track);
            self.ui.p.icon(glyph, b, 12.0, c.text);
            self.ui.spot(b, name, q, Act::PieceStep(right)).tip = Some(name.into());
        }
        line.cut_right(4.0);
        if bar.whole {
            self.ui.text("Order", line, 13.0, 400, c.dim);
            return;
        }
        let at = bar.edge_of(i);
        let to: Vec<(String, bool, Act)> = [("Bottom", Edge::Bottom), ("Top", Edge::Top), ("Left", Edge::Left), ("Right", Edge::Right)].into_iter().map(|(n, e)| (n.to_string(), at == e, Act::PieceEdge(e))).collect();
        self.ui.segments(line, &to);
        if snaps {
            a.cut_top(6.0);
            let names = if up { ["Upper end", "Upper", "Center", "Lower", "Lower end"] } else { ["Far left", "Left", "Center", "Right", "Far right"] };
            let now = bar.side(bar.host(i));
            let to: Vec<(String, bool, Act)> = names.into_iter().zip(Side::ROW).map(|(n, s)| (n.to_string(), now == s, Act::PieceSide(s))).collect();
            self.ui.segments(a.cut_top(34.0), &to);
        }
    }
    /// The sign of one part of the bar.
    fn part(&mut self, i: Island, p: Rect, round: f32, on: bool) {
        let c = self.ui.c;
        if on {
            self.ui.p.fill(p, round, c.accent);
        }
        if i == Island::Apps {
            crate::ui::gumdrop(self.ui.p, p.center(13.0, 13.0), if on { c.on_accent } else { c.accent });
        } else {
            self.ui.p.icon(part_sign(i), p, 13.0, if on { c.on_accent } else { c.text });
        }
    }
    /// Where a part goes that is let go at `p`. Far outside of the picture it goes back to where it was.
    fn piece_goes(&self, bar: &Bar, screen: Rect, drawn: &[(Edge, Vec<(Island, Rect)>, Rect)], p: (f32, f32)) -> Option<Place> {
        if !screen.inset(-28.0, -28.0).contains(p.0, p.1) {
            return None;
        }
        let nearest = |parts: &[(Island, Rect)], edge: Edge| {
            let along = |r: &Rect| if edge.upright() { r.cy() - p.1 } else { r.cx() - p.0 };
            parts.iter().min_by(|a, b| along(&a.1).abs().total_cmp(&along(&b.1).abs())).map(|x| Place::With(x.0, along(&x.1) < 0.0))
        };
        if bar.whole {
            return drawn.first().and_then(|d| nearest(&d.1, d.0));
        }
        if let Some(d) = drawn.iter().find(|d| d.2.inset(-3.0, -5.0).contains(p.0, p.1)) {
            return nearest(&d.1, d.0);
        }
        // Everything else is about the nearest edge.
        let far = [(Edge::Bottom, screen.bottom() - p.1), (Edge::Top, p.1 - screen.y), (Edge::Left, p.0 - screen.x), (Edge::Right, screen.right() - p.0)];
        let edge = far.into_iter().min_by(|a, b| a.1.total_cmp(&b.1))?.0;
        let t = if edge.upright() { (p.1 - screen.y) / screen.h } else { (p.0 - screen.x) / screen.w };
        let next = drawn.iter().filter(|d| d.0 == edge).find(|d| if edge.upright() { d.2.cy() > p.1 } else { d.2.cx() > p.0 }).map(|d| d.1[0].0);
        // From one end to the other a bubble has less way to go than the pointer.
        Some(Place::Alone(edge, ((t - 0.06) / 0.88).clamp(0.0, 1.0), next))
    }
    /// A choice among many, which opens as a menu under the pointer.
    fn select(&mut self, title: &str, sub: &str, label: &str, widest: f32, menu: Menu) {
        let w = (widest + 52.0).min((self.a.w - 2.0 * self.pad) * 0.5);
        let Some(q) = self.row(title, sub, w) else { return };
        let r = rect(q.right() - w, q.cy() - 16.0, w, 32.0);
        self.ui.button(r, None, "", Kind::Normal, Act::Open(What::Menu(menu)));
        if let Some(s) = self.ui.out.spots.last_mut() {
            (s.label, s.detail) = (label.into(), title.into());
        }
        // The word and the arrow stand next to each other, with the same room on both sides.
        let c = self.ui.c;
        self.ui.text(label, rect(r.x + 16.0, r.y, r.w - 46.0, r.h), 13.0, 600, c.text);
        self.ui.p.icon(g::DOWN, rect(r.right() - 30.0, r.y, 18.0, r.h), 11.0, c.dim);
    }
    fn button(&mut self, title: &str, sub: &str, label: &str, act: Act) {
        let w = self.ui.p.measure(label, 13.0, 600) + 32.0;
        if let Some(q) = self.row(title, sub, w) {
            self.ui.button(rect(q.right() - w, q.cy() - 16.0, w, 32.0), None, label, Kind::Normal, act).detail =
                [title, sub].iter().filter(|s| !s.is_empty()).map(|s| s.to_string()).collect::<Vec<_>>().join(", ");
        }
    }
    /// Only words, without anything to change.
    fn about(&mut self, title: &str, sub: &str) {
        self.row(title, sub, 0.0);
    }
    fn field(&mut self, title: &str, sub: &str, f: Field, hint: &str) {
        let w = (self.a.w - 2.0 * self.pad) * 0.36;
        if let Some(q) = self.row(title, sub, w) {
            self.ui.field(rect(q.right() - w, q.cy() - 17.0, w, 34.0), f, hint, None, 13.0);
            if let Some(s) = self.ui.out.spots.last_mut() {
                s.detail = title.into();
            }
        }
    }
    fn note(&mut self, s: &str) {
        if !self.find.is_empty() {
            return;
        }
        self.apart(0.0);
        let w = self.a.w;
        let h = self.ui.p.shared().measure(s, 12.0, 400, Some(w)).1;
        let r = self.a.cut_top(h + 16.0);
        if !self.dry {
            self.ui.para(s, rect(r.x, r.y + 8.0, w, h), 12.0, self.ui.c.dim);
        }
    }
}

macro_rules! picks {
    ($cur:expr, $a:ident . $b:ident; $($label:expr => $val:expr),+ $(,)?) => {
        &[$(($label, $cur == $val, Rc::new(|c: &mut Config| c.$a.$b = $val) as Change)),+]
    };
}

pub fn island_name(i: Island) -> &'static str {
    match i {
        Island::Status => tr("Clock and status"),
        Island::Tray => tr("Tray icons"),
        Island::Pill => tr("Pill"),
        Island::Apps => tr("Apps"),
        Island::Memory => tr("Memory"),
        Island::Cpu => tr("Processor"),
        Island::Disk => tr("Disks"),
        Island::Network => tr("Network"),
        Island::Ai => tr("AI limits"),
        Island::Github => "GitHub",
        Island::ScreenTime => tr("Screen time"),
        Island::Wallpaper => tr("Wallpaper"),
        Island::Call => "Discord call",
        Island::Downloads => "Downloads",
        Island::Clock => tr("Clock"),
        Island::Alerts => tr("Notifications"),
        Island::Mail => "Mail",
        Island::Phone => "iPhone",
        Island::Weather => tr("Weather"),
        Island::Cog => "Settings",
        Island::Power => "Power",
        Island::ShowDesktop => tr("Show desktop"),
    }
}

/// The same for where somebody chooses its side.
fn part_name(i: Island) -> &'static str {
    match i {
        Island::Pill => "Home and music",
        // Here the clock is always a part of its own.
        Island::Status => "Quick settings",
        i => island_name(i),
    }
}

fn part_sign(i: Island) -> char {
    match i {
        Island::Apps => g::APPS,
        Island::Pill => g::PLAY,
        Island::Status => g::SPEAKER,
        Island::Clock => g::CLOCK,
        Island::Weather => g::SUN,
        Island::Cog => g::SETTINGS,
        Island::Power => g::POWER,
        Island::Mail => g::MAIL,
        Island::Phone => g::PHONE,
        Island::Call => g::HEADPHONES,
        Island::Downloads => g::DOWNLOAD,
        Island::Alerts => g::BELL,
        Island::Tray => g::UP,
        Island::ShowDesktop => g::SCREEN,
        Island::Memory => g::MEMORY,
        Island::Cpu => g::CPU,
        Island::Disk => g::DISK,
        Island::Network => g::NETWORK,
        Island::Ai => g::SPEED,
        Island::Github => g::CODE,
        Island::ScreenTime => g::TIMER,
        Island::Wallpaper => g::PICTURE,
    }
}

fn rows(l: &mut List, p: Page) {
    let st = l.ui.st;
    let cfg = &st.cfg;
    match p {
        Page::General => {
            let all = smooth_core::i18n::locales();
            let label = smooth_core::i18n::find(&cfg.general.language).map_or(tr("Automatic"), |l| l.name());
            let widest = all.iter().map(|l| l.name()).chain([tr("Automatic")]).map(|n| l.ui.p.measure(n, 13.0, 600)).fold(0.0, f32::max);
            l.section("Personal");
            l.field("Name", "Used in the greeting.", Field::Name, st.user.split(' ').next().unwrap_or(""));
            l.select(tr("Language"), "", label, widest, Menu::Language);
            l.pick("Interface size", "", picks!(cfg.general.size, general.size; tr("Small") => Size::Small, "Default" => Size::Normal, tr("Large") => Size::Large, "Extra large" => Size::Larger));
            l.pick("Time format", "", picks!(cfg.general.clock, general.clock; tr("Automatic") => Clock::Auto, "24-hour" => Clock::H24, "12-hour" => Clock::H12));
            l.pick("First day of the week", "", picks!(cfg.general.week_starts_monday, general.week_starts_monday; "Sunday" => false, "Monday" => true));
            l.section("System");
            l.switch(tr("Start with Windows"), "Opens Gumdrop when you sign in.", st.autostart, Act::Autostart(!st.autostart));
            l.toggle("Desktop menu", "Right-click the desktop to open Gumdrop's own menu. Hold Shift for the Windows menu.", cfg.general.desk_menu, |c| c.general.desk_menu ^= true);
            l.toggle("Replace the Windows taskbar", "Hides the Windows taskbar while Gumdrop is running.", cfg.general.replace_taskbar, |c| c.general.replace_taskbar ^= true);
            l.toggle("Hide in full-screen games", "Hides the bar while you play.", cfg.games.step_aside, |c| c.games.step_aside ^= true);
            l.switch("Keep this PC awake", "Prevents sleep until you turn this off or quit Gumdrop.", st.awake, Act::Awake);
            l.section("Volume");
            l.pick("Volume step", "How much each key press or scroll changes the volume.", picks!(cfg.general.step, general.step; "1%" => 1, "2%" => 2, "5%" => 5, "10%" => 10));
            l.many("Scroll to change volume", "Over the clock for the PC, over the song for music, or over an app for that app only.", &[
                ("On the bar", cfg.general.wheel, Rc::new(|c| c.general.wheel ^= true)),
                ("On an app", cfg.tools.wheel, Rc::new(|c| c.tools.wheel ^= true)),
            ]);
            l.section("Backup and reset");
            l.button("Export settings", "Saves a file to Downloads. It includes your calendar links, so keep it private.", "Export", Act::Export);
            l.button("Import settings", "Replaces your current settings with a saved file.", "Import", Act::Import);
            l.button("Reset settings", if st.sure { "Select Confirm to restore the default settings." } else { "Restores the defaults. Apps, folders, calendars, and themes are kept." }, if st.sure { "Confirm" } else { "Reset" }, Act::Usual);
            l.button("Quit Gumdrop", "The Windows taskbar returns immediately.", tr("Quit"), Act::Quit);
        }
        Page::Look => {
            let (look, at) = (&cfg.look, st.part);
            let now = look.colors_of(at);
            let widest = Part::ALL.iter().map(|p| l.ui.p.measure(super::look::part(Some(*p)).1, 13.0, 600)).fold(0.0, f32::max);
            let own = Part::ALL.iter().filter(|p| look.own(**p)).count();
            let sub = if own > 0 && at.is_none() { format!("{} {} customized separately.", plural(own as u64, "panel", "panels"), if own == 1 { "is" } else { "are" }) } else { String::new() };
            l.select("Apply changes to", &sub, super::look::part(at).1, widest, Menu::Part);
            if at.map_or(own > 0, |p| look.own(p)) {
                l.button(if at.is_some() { "This panel has its own appearance" } else { "Use one appearance everywhere" }, "", "Reset", Act::Set(Rc::new(move |c| c.look.like_the_rest(at))));
            }
            l.section("Style");
            if let Some(r) = l.block("Style shape layout look design of the panels", super::look::HEIGHT) {
                super::look::page(l.ui, r);
            }
            l.section("Color");
            let high = super::colors::height(st);
            if let Some(r) = l.block("Color colour theme dark light background custom", high) {
                super::colors::page(l.ui, r);
            }
            l.a.cut_top(4.0);
            if let Some(m) = st.mix.filter(|m| matches!(m, Mix::Theme(i) if look.theme(at) == Some(*i))) {
                if let Some(r) = l.block("Color wheel", super::colors::mixer_height(m)) {
                    super::colors::mixer(l.ui, r, m);
                }
            }
            // While somebody makes a colour, its accent is chosen there.
            if !matches!(st.mix, Some(Mix::Theme(_))) {
                let (own, with) = (look.accent_of(at), look.accent_with(at, st.dark));
                let sub = match own.as_str() {
                    "windows" => "Matches the Windows accent color.",
                    o if o != with => "Custom color.",
                    "" => "Based on your wallpaper.",
                    _ => "Matches the selected color.",
                };
                if let Some(q) = l.row("Accent color", sub, super::colors::accents_width()) {
                    super::colors::accents(l.ui, q);
                }
            }
            if st.mix == Some(Mix::Accent) {
                if let Some(r) = l.block("Accent color wheel", super::colors::mixer_height(Mix::Accent)) {
                    super::colors::mixer(l.ui, r, Mix::Accent);
                }
            }
            l.section("Panels");
            let kind = match (now.clear, now.liquid) {
                (false, _) => "Panels are opaque.",
                (_, false) => "Blurs what is behind a panel.",
                _ => "Shows what is behind a panel through clear glass.",
            };
            l.choose("Material", kind, &[
                ("Solid".into(), !now.clear, Act::Dress(|c| c.clear = false)),
                ("Frosted".into(), now.clear && !now.liquid, Act::Dress(|c| (c.clear, c.liquid) = (true, false))),
                ("Liquid".into(), now.clear && now.liquid, Act::Dress(|c| (c.clear, c.liquid) = (true, true))),
            ]);
            if now.clear {
                if !st.look.transparency {
                    l.button("Transparency is off in Windows", "Panels stay solid until you turn on transparency effects.", "Open", Act::Url("ms-settings:colors".into()));
                }
                l.slide("Opacity", "Lower values show more of the background.", (look.tint - 0.3) / 0.65, Slide::Tint);
            }
            l.switch("Outlines", "Adds a thin border to panels and cards.", now.outline(), Act::Dress(|c| c.edges = if c.outline() { 1.0 } else { 2.0 }));
            l.switch("Glow", "Adds a soft accent color to the top of each panel.", now.glow, Act::Dress(|c| c.glow ^= true));
            if let Some(q) = l.row("Background picture", "Shows a softened picture behind panels.", 250.0) {
                if look.picture.is_empty() {
                    let w = l.ui.p.measure(tr("Choose"), 13.0, 600) + 32.0;
                    l.ui.button(rect(q.right() - w, q.cy() - 16.0, w, 32.0), None, tr("Choose"), Kind::Normal, Act::Picture).detail = "Background picture".into();
                } else {
                    l.ui.slider(rect(q.right() - 250.0, q.cy() - 14.0, 204.0, 28.0), look.picture_strength, None, "Picture strength", Slide::Picture);
                    l.ui.icon_button(rect(q.right() - 36.0, q.cy() - 17.0, 34.0, 34.0), g::CLOSE, tr("Remove"), Act::Set(Rc::new(|c| c.look.picture.clear())));
                }
            }
            if at.is_none() || !l.find.is_empty() {
                l.section("Pointer");
                if let Some(r) = l.block("Pointer cursor mouse color white black accent windows", super::look::POINTERS) {
                    super::look::pointers(l.ui, r);
                }
                if look.pointer != Pointer::Windows {
                    if let Some(q) = l.row("Pointer size", "", 270.0) {
                        let (least, most) = (Look::POINTER_MIN, Look::POINTER_MAX);
                        l.ui.slider(rect(q.right() - 262.0, q.cy() - 15.0, 204.0, 30.0), (look.pointer_size - least) / (most - least), None, "Pointer size", Slide::PointerSize);
                        let col = l.ui.c.text;
                        l.ui.right(&smooth_core::i18n::percent(look.pointer_size * 100.0), rect(q.right() - 52.0, q.y, 52.0, q.h), 12.5, 400, col);
                    }
                }
                if look.pointer == Pointer::Custom {
                    if let Some(q) = l.row("Pointer color", "", 250.0) {
                        super::look::fills(l.ui, rect(q.right() - 244.0, q.cy() - 15.0, 244.0, 30.0));
                    }
                }
                if l.find.is_empty() {
                    l.button("Pointer studio", "Shapes, click effects, and trails.", if st.pointer_more { "Hide" } else { "Show" }, Act::PointerMore);
                }
                if st.pointer_more || !l.find.is_empty() {
                    if let Some(r) = l.block("Pointer shape cursor arrow classic dart corner pixel pen crosshair target plus diamond ring dot", super::look::SHAPES) {
                        super::look::shapes(l.ui, r);
                    }
                    if let Some(r) = l.block("Pointer click effects cursor ripple sparkle burst confetti bubbles hearts puff double right scroll hold", super::look::EFFECTS) {
                        super::look::effects(l.ui, r);
                    }
                    let fx = look.effects;
                    let trails = [("None", Trail::None), ("Line", Trail::Line), ("Comet", Trail::Comet), ("Sparkles", Trail::Sparkles), ("Bubbles", Trail::Bubbles)];
                    l.pick("Trail", "", &trails.map(|(n, t)| -> Pick { (n, fx.trail == t, Rc::new(move |c: &mut Config| c.look.effects.trail = t)) }));
                    let tones = [("Accent", Tones::Accent), ("Colorful", Tones::Colorful), ("Pointer", Tones::Pointer)];
                    l.pick("Effect colors", "", &tones.map(|(n, t)| -> Pick { (n, fx.tones == t, Rc::new(move |c: &mut Config| c.look.effects.tones = t)) }));
                    if look.pointer != Pointer::Windows {
                        l.toggle("Springy pointer", "Leans as you move and dips when you click. It always points at the exact spot.", look.pointer_sway, |c| c.look.pointer_sway ^= true);
                    }
                    l.note("Click anywhere to try it. The pointer stays still and has no effects in games.");
                }
                l.section("More");
            }
            // The search finds them in any case.
            if l.find.is_empty() {
                l.button("Advanced", "Corners, cards, font, and animation.", if st.finer { "Hide" } else { "Show" }, Act::Finer);
            }
            if st.finer || !l.find.is_empty() {
                l.slide("Corner radius", "", now.round / Colors::MOST, Slide::Round);
                l.slide("Card contrast", "How much cards stand out from the panel.", now.cards / Colors::MOST, Slide::Cards);
                if now.clear {
                    l.pick("Blur source", if look.glass == Glass::Live { "Blurs the windows behind a panel." } else { "Blurs your wallpaper, which uses less power." }, picks!(look.glass, look.glass; "Windows" => Glass::Live, tr("Wallpaper") => Glass::Wallpaper));
                }
                l.field("Font", "The name of an installed font. Leave empty for the default.", Field::Font, "Segoe UI");
                l.pick("Animation style", "", picks!(look.style, look.style; tr("Springy") => MotionStyle::Springy, tr("Calm") => MotionStyle::Calm));
                l.pick("Animation speed", "", picks!(look.speed, look.speed; "Slow" => MotionSpeed::Relaxed, "Default" => MotionSpeed::Normal, "Fast" => MotionSpeed::Snappy));
                l.toggle("Animate panel content", "Content appears in sequence when a panel opens.", look.unfold, |c| c.look.unfold ^= true);
                l.toggle("Scroll long song titles", "", look.marquee, |c| c.look.marquee ^= true);
                l.toggle("Use album cover color", "Colors the player to match the current song.", look.album_colour, |c| c.look.album_colour ^= true);
                if !st.look.animations {
                    l.note("Animation effects are turned off in Windows, so Gumdrop does not animate either.");
                }
            }
            l.section("Share");
            l.share();
        }
        Page::Bar => {
            let bar = &cfg.bar;
            l.section("Layout");
            l.screen();
            l.pick(
                "Position on screen",
                if bar.elsewhere.is_empty() { "" } else { "Moves the whole bar. Bubbles you placed on another side come back." },
                &[(tr("Bottom"), Edge::Bottom), (tr("Top"), Edge::Top), ("Left", Edge::Left), ("Right", Edge::Right)].map(|(n, e)| -> Pick {
                    let to: Change = Rc::new(move |c: &mut Config| {
                        c.bar.edge = e;
                        c.bar.elsewhere.clear();
                    });
                    (n, bar.edge == e && bar.elsewhere.is_empty(), to)
                }),
            );
            l.pick("Style", if bar.whole { "Everything is on one connected bar." } else { "Parts are grouped in separate bubbles." }, picks!(bar.whole, bar.whole; "Bubbles" => false, "One bar" => true));
            l.pick(
                "Alignment",
                match bar.arrange {
                    Arrange::Together => "",
                    Arrange::Sides if bar.whole => "The bar spans the whole edge.",
                    Arrange::Sides => "Bubbles snap to the ends, the center, and halfway between.",
                    Arrange::Free => "Bubbles stay exactly where you put them.",
                },
                picks!(bar.arrange, bar.arrange; "Centered" => Arrange::Together, "Snap" => Arrange::Sides, "Free" => Arrange::Free),
            );
            if bar.arrange == Arrange::Free && !bar.spots.is_empty() {
                l.button("Reset placement", "Moves all bubbles back to the center.", "Reset", Act::Set(Rc::new(|c| c.bar.spots.clear())));
            }
            l.toggle("Drag bubbles on the bar", "Move a bubble right on the bar, even when Settings is closed.", bar.movable, |c| c.bar.movable ^= true);
            l.pick("Spacing", "", picks!(bar.gap, bar.gap; "Small" => 4.0, "Default" => Bar::GAP, "Large" => 16.0, "Extra large" => 28.0));
            l.toggle("Separators", "Shows a thin line between bubbles.", bar.dividers, |c| c.bar.dividers ^= true);
            l.toggle("Detached panels", "Panels open next to the bar. When off, a bubble grows into its panel.", bar.floating_panels, |c| c.bar.floating_panels ^= true);
            l.note("While this page is open, you can always drag bubbles on the bar, along it or to another side of the screen. Drag your apps by the Start button.");
            l.section("Displays");
            l.toggle("Show on all displays", "", bar.all_screens, |c| c.bar.all_screens ^= true);
            if bar.all_screens {
                l.pick(
                    "Open apps on each display",
                    match bar.apps_on {
                        AppsOn::Everywhere => "Every bar shows all open apps.",
                        AppsOn::MainAndOwn => "The main display shows all open apps. Others show only their own.",
                        AppsOn::Own => "Each bar shows only the apps open on its display.",
                    },
                    picks!(bar.apps_on, bar.apps_on; tr("All") => AppsOn::Everywhere, "Main shows all" => AppsOn::MainAndOwn, "Own only" => AppsOn::Own),
                );
            }
            l.section("Visibility");
            l.pick(
                "Automatically hide",
                match bar.hide {
                    Hide::Never => "",
                    Hide::Covered => "Hides when a window covers the bar. Move the pointer to the edge of the screen to show it.",
                    Hide::Always => "Move the pointer to the edge of the screen to show the bar.",
                },
                picks!(bar.hide, bar.hide; tr("Never") => Hide::Never, "When covered" => Hide::Covered, tr("Always") => Hide::Always),
            );
            if bar.hide == Hide::Never {
                l.toggle("Reserve space for the bar", "Keeps maximized windows from covering it.", bar.reserve_space, |c| c.bar.reserve_space ^= true);
            } else {
                l.pick("Hide delay", "", picks!(bar.hide_after, bar.hide_after; "None" => 0, "0.5 s" => 500, "1 s" => 1000, "2 s" => 2000));
                l.pick("Show delay", "Prevents the bar from appearing by accident.", picks!(bar.show_after, bar.show_after; "None" => 0, "0.25 s" => 250, "0.5 s" => 500, "1 s" => 1000));
            }
            l.toggle("Shortcut to hide the bar", "Press Win+Alt+H to hide or show the bar and its notifications.", cfg.tools.hide_key, |c| c.tools.hide_key ^= true);
            if bar.hide != Hide::Never {
                l.note("Notifications, sign-in codes, and volume changes still appear while the bar is hidden.");
            }
        }
        Page::Items => {
            let bar = &cfg.bar;
            l.section(tr("Apps"));
            if let Some(q) = l.row("Icon size", "", 250.0) {
                let size = bar.icon_size;
                let slider = rect(q.right() - 198.0, q.cy() - 14.0, 132.0, 28.0);
                let range = Bar::ICON_SIZE_MAX - Bar::ICON_SIZE_MIN;
                l.ui.slider(slider, (size - Bar::ICON_SIZE_MIN) / range, None, "Icon size", Slide::IconSize);
                let color = l.ui.c.text;
                l.ui.right(&format!("{} px", size as u32), rect(q.right() - 58.0, q.y, 58.0, q.h), 12.5, 400, color);
            }
            let wave = |w: Option<Wave>| -> Change {
                Rc::new(move |c| {
                    c.bar.magnify = w.is_some();
                    c.bar.wave = w.unwrap_or(c.bar.wave);
                })
            };
            let now = bar.magnify.then_some(bar.wave);
            let ways = [(tr("Off"), None), ("Narrow", Some(Wave::Narrow)), ("Default", Some(Wave::Normal)), ("Wide", Some(Wave::Wide)), ("Flat", Some(Wave::Flat))];
            l.pick("Magnification", "Icons grow under the pointer, together with those next to them.", &ways.map(|(n, w)| -> Pick { (n, now == w, wave(w)) }));
            if bar.magnify {
                l.toggle("Expand the bar", if bar.magnify_bar { "The bar grows to fit magnified icons." } else { "Magnified icons stay within the bar." }, bar.magnify_bar, |c| c.bar.magnify_bar ^= true);
            }
            l.many("When you point at an app", "", &[("Show its name", bar.labels, Rc::new(|c| c.bar.labels ^= true)), ("Preview windows", bar.previews, Rc::new(|c| c.bar.previews ^= true))]);
            l.toggle("Badges and progress", "Shows unread counts and the progress of downloads and file transfers.", bar.badges, |c| c.bar.badges ^= true);
            l.switch("Group apps", "Pinned apps first, then other open apps, then folders, with a line between them. Drag an app over the line to pin or unpin it.", bar.grouped, Act::Group);
            l.section("Mouse");
            l.toggle("Quick actions", "Right-click an app for options such as a private window or recent files.", bar.jumps, |c| c.bar.jumps ^= true);
            l.pick("Middle-click an app", "", picks!(bar.middle_click_closes, bar.middle_click_closes; "New window" => false, "Close its windows" => true));
            l.many("Drag and drop", "Drop a file on an app to open it, or drag an app away from the bar to unpin it.", &[
                ("Open files", bar.drop_files, Rc::new(|c| c.bar.drop_files ^= true)),
                ("Unpin apps", bar.drag_off, Rc::new(|c| c.bar.drag_off ^= true)),
            ]);
            for id in &bar.hidden_apps {
                let k = id.clone();
                l.button(&st.app_name(id), "Hidden from the bar.", "Show", Act::Set(Rc::new(move |c| c.bar.hidden_apps.retain(|x| *x != k))));
            }
            l.section("Buttons");
            l.many("Next to the apps", "", &[("Search", bar.search, Rc::new(|c| c.bar.search ^= true)), ("Task View", bar.task_view, Rc::new(|c| c.bar.task_view ^= true))]);
            let settled = |f: fn(&mut Config)| -> Change {
                Rc::new(move |c| {
                    f(c);
                    c.bar.settle();
                })
            };
            l.many("Next to the clock", if bar.sky && cfg.weather.town.is_none() { "Choose a location under Weather & Calendar to see the weather." } else { "" }, &[
                ("Date", cfg.general.date, Rc::new(|c| c.general.date ^= true)),
                (tr("Weather"), bar.sky, settled(|c| c.bar.sky ^= true)),
                ("Settings", bar.cog, settled(|c| c.bar.cog ^= true)),
                ("Power", bar.power, settled(|c| c.bar.power ^= true)),
            ]);
            if !bar.apart {
                l.toggle("Separate clock", "Shows the clock and the quick settings icons as two sections.", bar.own_clock, |c| {
                    c.bar.own_clock ^= true;
                    c.bar.settle();
                });
            }
            let bin = smooth_core::tasks::BIN.to_string();
            let on = st.pins().contains(&bin);
            l.switch("Recycle Bin", "Click to open it, or drop files on it to delete them.", on, if on { Act::Unpin(bin) } else { Act::Pin(bin) });
            l.buttons("Add to your apps", "Drag it to where you want it. Right-click it to remove it.", &[("Folder", Act::FolderPin), ("Divider", Act::LinePin), ("Spacer", Act::SpacePin)]);
            l.section("Quick settings");
            l.button("Buttons", "Choose which buttons appear in quick settings.", "Edit", Act::Choosing);
            l.pick("Sliders", "Volume and brightness.", picks!(bar.upright, bar.upright; "Horizontal" => false, "Vertical" => true));
            l.section("Widgets");
            let all = Island::ALL.iter().copied().filter(|i| !i.fixed() && !i.piece() && !i.comes_and_goes() && !matches!(i, Island::Tray | Island::Github));
            let each: Vec<Pick> = all
                .map(|i| {
                    let on = bar.order.contains(&i);
                    let turn: Change = Rc::new(move |c| if on { c.bar.order.retain(|x| *x != i) } else { c.bar.order.push(i) });
                    (island_name(i), on, turn)
                })
                .collect();
            l.many("Show on the bar", "", &each);
            if bar.order.contains(&Island::Disk) {
                l.pick("Disk information", "", picks!(bar.disk, bar.disk; tr("Free space") => DiskShows::Free, tr("Activity") => DiskShows::Activity));
            }
            l.many("Shown when active", "These appear on the bar only while there is something to show.", &[
                ("Discord calls", bar.calls, settled(|c| c.bar.calls ^= true)),
                ("Downloads", bar.downloads, settled(|c| c.bar.downloads ^= true)),
            ]);
            l.switch("Notification bell", "Shows which apps have notifications, or a bell when there are none.", bar.alerts, Act::Set(settled(|c| c.bar.alerts ^= true)));
            l.section("Music and calls");
            l.toggle("Mini player", "Shows playback controls when you point at the song.", bar.player, |c| c.bar.player ^= true);
            if bar.calls {
                l.toggle("Voice activity", "Shows when you or others are speaking in a Discord call.", bar.call_bars, |c| c.bar.call_bars ^= true);
                l.field("Discord mute shortcut", "Only needed if the mute button does not respond. Enter the shortcut set in Discord under Keybinds.", Field::CallKeys, "Ctrl+Shift+M");
            }
            let icons = super::quick::tray(st);
            if !icons.is_empty() {
                l.section(tr("Tray icons"));
            }
            for i in icons {
                let key = st.tray[i].pin_key.clone();
                l.switch(&super::quick::tray_label(st, i), "", bar.tray_pins.contains(&key), super::quick::toggle_pin(key));
            }
        }
        Page::Home => {
            l.section("Start menu");
            l.many("Show below your folders", "", &[(tr("All apps"), cfg.search.all_apps, Rc::new(|c| c.search.all_apps ^= true)), ("Recent files", cfg.search.recent, Rc::new(|c| c.search.recent ^= true))]);
            l.section(tr("Search"));
            l.pick(
                "Search engine",
                "",
                picks!(cfg.search.engine, search.engine; "Google" => Engine::Google, "DuckDuckGo" => Engine::DuckDuckGo, "Bing" => Engine::Bing, "Brave" => Engine::Brave),
            );
            l.toggle("Include files", "Finds files using the Windows search index.", cfg.search.files, |c| c.search.files ^= true);
            l.note("You can also type a calculation, \u{201c}timer 10\u{201d} to start a timer, or \u{201c}yt\u{201d}, \u{201c}gh\u{201d}, \u{201c}wiki\u{201d}, or \u{201c}maps\u{201d} followed by what to search for there.");
            l.section(tr("Home panel"));
            l.pick("Layout", if cfg.home.tiles { "Shows the timer, to-do list, system status, and week side by side." } else { "Shows sections one below another." }, picks!(cfg.home.tiles, home.tiles; "List" => false, "Tiles" => true));
            l.pick("Open music in", if cfg.home.apart { "Clicking the song opens a separate music panel with a large cover and app volumes." } else { "Clicking the song opens the home panel." }, picks!(cfg.home.apart, home.apart; "Home panel" => false, "Music panel" => true));
            l.many("Show", "", &[
                (tr("Music"), cfg.home.media, Rc::new(|c| c.home.media ^= true)),
                ("Timer", cfg.home.timer, Rc::new(|c| c.home.timer ^= true)),
                (tr("Stash"), cfg.home.stash, Rc::new(|c| c.home.stash ^= true)),
                ("To-do list", cfg.home.todo, Rc::new(|c| c.home.todo ^= true)),
                (tr("Notifications"), cfg.home.notifications, Rc::new(|c| c.home.notifications ^= true)),
                ("Up next", cfg.home.calendar, Rc::new(|c| c.home.calendar ^= true)),
            ]);
            if cfg.home.media {
                l.toggle("Tint the player", "Uses the color of the album cover as its background.", cfg.home.tinted, |c| c.home.tinted ^= true);
            }
            if cfg.home.timer {
                l.pick("Focus length", "In minutes.", picks!(cfg.home.focus_minutes, home.focus_minutes; "15" => 15, "25" => 25, "45" => 45, "60" => 60, "90" => 90));
            }
        }
        Page::Alerts => {
            l.section("Notifications");
            l.toggle(tr("Do not disturb"), "Notifications stay silent and are kept in the home panel.", cfg.alerts.do_not_disturb, |c| c.alerts.do_not_disturb ^= true);
            let at = cfg.alerts.in_pill.then_some(cfg.alerts.corner);
            let to = |w: Option<bool>| -> Change {
                Rc::new(move |c| {
                    c.alerts.in_pill = w.is_some();
                    c.alerts.corner = w.unwrap_or(c.alerts.corner);
                })
            };
            let how = match at {
                Some(true) => "They slide in with a ring that shows the time left.",
                Some(false) => "They appear on the bar.",
                None => "They are only kept in the home panel.",
            };
            l.pick("Show notifications", how, &[("On the bar", Some(false)), ("In a corner", Some(true)), (tr("Off"), None)].map(|(n, w)| -> Pick { (n, at == w, to(w)) }));
            if cfg.alerts.in_pill {
                l.pick("Duration", "", picks!(cfg.alerts.seconds, alerts.seconds; tr("4 s") => 4, tr("6 s") => 6, tr("10 s") => 10, tr("20 s") => 20));
                l.toggle("Hide Windows banners", "Prevents duplicates. Calls, alarms, and reminders still appear.", cfg.alerts.only_ours, |c| c.alerts.only_ours ^= true);
            }
            l.toggle("Silence while sharing your screen", "Also applies to screen recordings and projectors.", cfg.alerts.quiet_shared, |c| c.alerts.quiet_shared ^= true);
            l.many("Also show", "Copy a code with one click, or drag a new file from the bar into any app.", &[
                ("Sign-in codes", cfg.alerts.codes, Rc::new(|c| c.alerts.codes ^= true)),
                (tr("Screenshots"), cfg.alerts.shots, Rc::new(|c| c.alerts.shots ^= true)),
                ("Downloads", cfg.alerts.finished, Rc::new(|c| c.alerts.finished ^= true)),
            ]);
            l.section("App notifications");
            for id in &cfg.alerts.muted {
                let k = id.clone();
                l.button(&st.app_name(id), "Muted.", tr("Unmute"), Act::Set(Rc::new(move |c| c.alerts.muted.retain(|x| *x != k))));
            }
            if st.notes_denied {
                l.button("Notification access is off", "Allow Gumdrop to read notifications in Windows settings.", "Open", Act::Url("ms-settings:privacy-notifications".into()));
            }
            l.button("Windows notification settings", "Choose which apps can send notifications.", "Open", Act::Url("ms-settings:notifications".into()));
        }
        Page::Keys => {
            l.section("Replace Windows shortcuts");
            l.toggle(tr("Windows key"), "Opens Start. Also handles Win with 1\u{2013}9, A, B, N, and S.", cfg.general.win_key, |c| c.general.win_key ^= true);
            l.toggle("Alt+Tab", "Shows live previews of open windows. Type to filter, or press Delete to close one.", cfg.general.alt_tab, |c| c.general.alt_tab ^= true);
            l.pick("Alt+Tab style", "", picks!(cfg.tools.switching, tools.switching; "Grid" => Switching::Grid, "Strip" => Switching::Strip, "Carousel" => Switching::Carousel, "List" => Switching::List, "Icons" => Switching::Icons));
            l.toggle(tr("Volume keys"), "Shows volume changes on the bar instead of the Windows indicator.", cfg.general.media_keys, |c| c.general.media_keys ^= true);
            l.toggle("Win+V", if cfg.feeds.clipboard { "Opens clipboard history with pictures and search." } else { "Turn on Clipboard history under Privacy to use this." }, cfg.general.clips_key, |c| c.general.clips_key ^= true);
            l.toggle("Win+Alt shortcuts", "Opens notes, the calculator, spaces, and other tools.", cfg.tools.keys, |c| c.tools.keys ^= true);
            l.section("Windows and spaces");
            l.toggle("Remember open windows", "Press Win+Alt+0 to reopen the windows from your last session.", cfg.tools.remember, |c| c.tools.remember ^= true);
            if cfg.tools.remember {
                l.toggle("Offer to reopen after a restart", "Asks first. Nothing opens automatically.", cfg.tools.ask, |c| c.tools.ask ^= true);
            }
            l.pick("Spacing between tiled windows", "", picks!(cfg.tools.gap, tools.gap; "None" => 0.0, "Small" => 6.0, "Default" => 10.0, "Large" => 18.0));
            l.section(tr("All shortcuts"));
            for (k, t) in [
                ("Win", tr("Start and search")),
                ("Win + 1…9", "Open or switch to an app on the bar"),
                ("Win + Shift + 1…9", "Open a new window of an app"),
                ("Win + A", tr("Quick settings")),
                ("Win + N", tr("Notifications")),
                ("Win + B", "Background apps"),
                ("Win + V", "Clipboard history"),
                ("Win + Ctrl + V", tr("Sound")),
                ("Win + Alt + N", "Notes"),
                ("Win + Alt + C", "Calculator"),
                ("Win + Alt + L", "Appearance"),
                ("Win + Alt + M", "Mail"),
                ("Win + Alt + S", "Spaces"),
                ("Win + Alt + 1\u{2026}9", "Open a space"),
                ("Win + Alt + T", "Tile windows (press again to change the layout)"),
                ("Win + Alt + 0", "Reopen the last session"),
                ("Win + Alt + H", "Hide or show the bar, if turned on"),
                ("Alt + Tab", tr("Switch windows")),
                ("Ctrl + ↵", "Open a search result as administrator"),
                ("Esc", tr("Close")),
            ] {
                let w = l.ui.p.measure(k, 12.5, 600) + 20.0;
                if let Some(q) = l.place(t, "", w, false, k).map(|r| r.inset(l.pad, 0.0)) {
                    let r = rect(q.right() - w, q.cy() - 13.0, w, 26.0);
                    l.ui.p.fill(r, 8.0, l.ui.c.track);
                    l.ui.center(k, r, 12.5, 600, l.ui.c.dim);
                }
            }
            l.note("Windows blocks these shortcuts while an app that runs as administrator is in front.");
        }
        Page::Ai => {
            l.section("Sources");
            match st.found.t3 {
                Some(n) => {
                    let sub = format!("{}.", plural(n as u64, "account with limits", "accounts with limits"));
                    l.toggle("T3 Code", &sub, cfg.ai.t3, |c| c.ai.t3 ^= true);
                    l.pick(
                        "Agent status",
                        "Shows on the bar when an agent of T3 Code needs you.",
                        picks!(cfg.alerts.agents, alerts.agents; tr("Off") => Agents::Off, tr("When needed") => Agents::Needed, "Always" => Agents::All),
                    );
                }
                None => {
                    l.row("T3 Code", "Not installed on this PC.", 0.0);
                }
            }
            let (now, sub) = match (cfg.ai.claude, st.claude_ready, st.found.claude) {
                (true, true, _) => (Claude::Code, "Connected. Limits update while you use Claude Code."),
                (true, _, true) => (Claude::App, "Choose Claude Code to also see when limits reset."),
                (false, _, true) => (Claude::Off, "Not connected."),
                _ => (Claude::Off, "Reads limits from Claude Code on this PC. Your account is not accessed."),
            };
            let mut ways = vec![(tr("Off"), Claude::Off), (tr("App"), Claude::App), ("Claude Code", Claude::Code)];
            ways.retain(|w| w.1 != Claude::App || st.found.claude);
            l.choose("Claude", sub, &ways.into_iter().map(|(n, c)| (n.to_string(), now == c, Act::Claude(c))).collect::<Vec<_>>());
            l.toggle("Codex", "Reads usage that Codex stores on this PC.", cfg.ai.codex, |c| c.ai.codex ^= true);
            for (i, s) in cfg.ai.sources.iter().enumerate() {
                let name = if s.starts_with("https://") { short_url(s) } else { smooth_platform::util::file_stem(s) };
                let sub = match st.found.own.get(i) {
                    Some(0) => "No limits found in this file.".to_string(),
                    Some(n) => format!("{}.", plural(*n as u64, "account with limits", "accounts with limits")),
                    None => String::new(),
                };
                let gone = s.clone();
                l.button(&name, &sub, tr("Remove"), Act::Set(Rc::new(move |c| c.ai.sources.retain(|x| *x != gone))));
            }
            l.field("Custom source", "The path of a JSON file on this PC.", Field::Limits, "C:\\…\\limits.json");
            l.button("Example file", "Copies a sample to start from. Any app or script can write one.", tr("Copy"), Act::Copy(EXAMPLE.into()));
            if !st.accounts.is_empty() {
                l.section(tr("Accounts"));
                for (p, seat) in st.accounts.iter().zip(seats(&cfg.ai, &st.accounts)) {
                    let used = p.main(cfg.ai.number, utc(st)).map_or(String::new(), |w| limit(&cfg.ai, w.used));
                    let sub = if p.maker == p.name { used } else { format!("{}, {used}", p.maker) };
                    let to = |s: Seat| -> Change {
                        let id = p.id.clone();
                        Rc::new(move |c: &mut Config| {
                            c.ai.accounts.insert(id.clone(), s);
                        })
                    };
                    l.pick(&p.name, &sub, &[("On the bar", Seat::Bar), ("In the panel", Seat::Panel), ("Hidden", Seat::Hidden)].map(|(n, s)| (n, seat == s, to(s))));
                }
            }
            l.section("Display");
            l.pick("Show on the bar", "The panel always shows everything.", picks!(cfg.ai.detail, ai.detail; "Rings" => Detail::Rings, "Percentages" => Detail::Numbers, "Names" => Detail::Names));
            l.pick("Show usage as", "", picks!(cfg.ai.count, ai.count; "Remaining" => Count::Left, "Used" => Count::Used));
            l.pick("Limit to show", "", picks!(cfg.ai.number, ai.number; "Highest usage" => Number::Fullest, tr("Session") => Number::Session, tr("Week") => Number::Week));
            l.section(tr("Notifications"));
            l.toggle("Limit alerts", "Notifies you when a limit is almost used up and when it resets.", cfg.ai.warn, |c| c.ai.warn ^= true);
        }
        Page::Mail => {
            use crate::post::Line;
            l.section("Account");
            let m = &cfg.mail;
            let trying = st.mail.trying.is_some();
            let again = matches!(st.mail.line, Line::Refused(_));
            if !m.address.is_empty() {
                let how = match &st.mail.line {
                    Line::Fine => "Connected.".to_string(),
                    Line::Down(why) => format!("Offline. {why}."),
                    Line::Refused(_) => "Google did not accept the app password. Sign in again.".into(),
                    _ => "Connecting\u{2026}".into(),
                };
                l.button(&m.address, &how, "Sign out", Act::MailLeave);
            }
            if m.address.is_empty() || again {
                if m.address.is_empty() {
                    l.field("Gmail address", "", Field::MailAddress, "name@gmail.com");
                }
                let sub = match &st.mail.line {
                    Line::Refused(why) if !trying => format!("Not accepted. {}", why.split_once(':').map_or(why.as_str(), |w| w.0)),
                    _ => "A 16-letter password for apps, not your normal password.".to_string(),
                };
                l.field("App password", &sub, Field::MailPassword, "App password");
                l.button("Sign in", "The password is encrypted by Windows and stored only on this PC.", if trying { "Checking\u{2026}" } else { "Sign in" }, if trying { Act::None } else { Act::Submit(Field::MailPassword) });
                l.button("Get an app password", "Opens your Google Account. This requires 2-Step Verification.", "Open", Act::Url("https://myaccount.google.com/apppasswords".into()));
                l.note("An app password lets Gumdrop access your mailbox. You can revoke it in your Google Account at any time. Google does not offer app passwords for most work and school accounts, or for accounts with Advanced Protection.");
            }
            l.section("Inbox");
            l.pick("Show", if m.primary { "Leaves out promotions, social updates, and other sorted mail." } else { "Includes promotions, social updates, and other sorted mail." }, picks!(m.primary, mail.primary; "Primary" => true, "All mail" => false));
            l.pick("List", "", picks!(m.compact, mail.compact; "With preview" => false, "Compact" => true));
            let all = [("Archive", MailButton::Archive), ("Delete", MailButton::Delete), ("Read", MailButton::Read), ("Star", MailButton::Star)];
            l.pick("Quick buttons", "Choose up to three for each message.", &all.map(|(n, b)| -> Pick { (n, m.buttons.contains(&b), Rc::new(move |c: &mut Config| c.mail.button(b))) }));
            l.section("Reading");
            l.pick(
                "Mark as read",
                match m.read {
                    MarkRead::Opened => "As soon as you open a message.",
                    MarkRead::Later => "After a message has been open for 3 seconds.",
                    MarkRead::Never => "Only when you choose to.",
                },
                picks!(m.read, mail.read; "When opened" => MarkRead::Opened, "After 3 s" => MarkRead::Later, "Manually" => MarkRead::Never),
            );
            l.pick("After archiving or deleting", "", picks!(m.next, mail.next; "Back to inbox" => false, "Next message" => true));
            l.field("Signature", "Added to the end of your replies.", Field::MailSign, "None");
            l.section("Notifications");
            l.toggle("New mail notifications", "Shows the sender and subject when new mail arrives.", m.tell, |c| c.mail.tell ^= true);
            l.toggle("Codes from email", "Shows a code from a new message on the bar, so you can copy it with one click. Checks the whole inbox, on this PC only.", m.codes, |c| c.mail.codes ^= true);
            l.toggle("Mail button", "Shows the number of unread messages on the bar.", cfg.bar.mail, |c| {
                c.bar.mail ^= true;
                c.bar.settle();
            });
            l.note("Press Win+Alt+M to open your mail. Pictures in messages are never loaded, so senders can\u{2019}t tell that you opened a message.");
        }
        Page::Phone => {
            let p = &cfg.phone;
            let there = st.apps.iter().any(|a| smooth_core::phone::is(&a.id));
            l.section("Connection");
            if !there {
                l.button("Get Phone Link", "Windows connects to an iPhone through this free app. It works in the background, and you won\u{2019}t see it.", "Open Store", Act::Url(super::phone::STORE.into()));
            }
            l.toggle("Use iPhone", "Calls, messages, and notifications from your iPhone.", p.on, |c| c.phone.on ^= true);
            if p.on {
                let (how, well) = super::phone::status(st);
                let name = st.iphone().map_or("iPhone", |d| d.name.as_str()).to_string();
                l.button(&name, &format!("{}.", how.replace("  \u{b7}  ", ", ").trim_end_matches('\u{2026}')), "Refresh", Act::PhoneLook);
                if let Some(x) = crate::phone::trouble(st) {
                    let (label, act) = x.fix().map_or(("Show Phone Link", Act::PhoneShow), |f| (f.0, Act::Url(f.1.into())));
                    l.button(x.title(), x.help(), label, act);
                } else if !well && (st.phone.state.running || st.iphone().is_none()) {
                    l.button("Pair your iPhone", "Needed once. Follow the steps in Phone Link, then close it.", "Show Phone Link", Act::PhoneShow);
                }
                let own: Vec<_> = st.net.devices.iter().filter(|d| d.phone && !d.name.is_empty()).map(|d| d.name.clone()).collect();
                if own.len() > 1 {
                    let items: Vec<(String, bool, Act)> = own.into_iter().take(3).map(|d| (d.clone(), name == d, Act::Set(Rc::new(move |c| c.phone.device = d.clone())))).collect();
                    l.choose("Phone", "", &items);
                }
            }
            l.section("Features");
            l.toggle("Start Phone Link with Gumdrop", if p.start { "Runs in the background, so calls and messages always arrive." } else { "When off, it starts when you open the iPhone panel. Calls and messages only arrive while it runs." }, p.start, |c| c.phone.start ^= true);
            l.toggle("Calls", "Search your contacts and call them. Press Win+Alt+P, type a name, and press Enter.", p.dial, |c| c.phone.dial ^= true);
            l.toggle("Messages", "Shows recent chats and sends texts. Requires English as the Windows language.", p.chats, |c| c.phone.chats ^= true);
            if p.on && (p.chats || p.dial) {
                let n = st.phone.book.people.len();
                let how = if n == 0 { "Only people you look up are saved.".into() } else { format!("{n} saved, encrypted on this PC. Deleting them also clears favorites and recent calls.") };
                l.button("Saved contacts", &how, "Delete", if n == 0 { Act::None } else { Act::PhoneForget });
            }
            l.toggle("Recent photos", "Shows your newest photos if iCloud for Windows saves them on this PC.", p.photos, |c| c.phone.photos ^= true);
            l.toggle("iPhone button", "Shows the connection, battery, and calls on the bar.", cfg.bar.phone, |c| {
                c.bar.phone ^= true;
                c.bar.settle();
            });
            l.section("Notifications");
            l.toggle("Replies and actions", "Answer calls and reply to messages from a notification.", p.answer, |c| c.phone.answer ^= true);
            l.toggle("Hide previews", "Shows only the app name on the bar.", p.hide, |c| c.phone.hide ^= true);
            l.toggle("Silence Phone Link", "Turns off the app\u{2019}s own banners and sounds, so nothing appears twice.", p.quiet, |c| c.phone.quiet ^= true);
            for m in &p.muted {
                l.button(m, "Muted.", "Unmute", Act::PhoneMute(m.clone()));
            }
            l.note("To mute an app, select the bell next to its name in the iPhone panel. Win+Alt+A answers a call, and Win+Alt+X declines or ends it.");
            l.section("Support");
            let going = st.phone.checking;
            l.button("Test the connection", "Saves a report to Downloads that shows what works on this PC. It contains no names, numbers, or messages.", if going { "Testing\u{2026}" } else { "Test" }, if going || !p.on { Act::None } else { Act::PhoneCheck });
        }
        Page::Feeds => {
            l.section(tr("Weather"));
            match &cfg.weather.town {
                Some(t) => l.button(&t.name, &t.region, tr("Remove"), Act::Set(Rc::new(|c| c.weather.town = None))),
                None => {
                    l.field("Location", "Weather data is provided by Open-Meteo.", Field::Town, "Search for a city");
                    for t in st.towns.iter().take(6) {
                        l.button(&t.name, &t.region, tr("Choose"), Act::Town(t.clone()));
                    }
                }
            }
            let w = &cfg.weather;
            l.pick("Temperature", "", picks!(w.units, weather.units; "°C" => Units::Celsius, "°F" => Units::Fahrenheit));
            let wind = Some(w.wind());
            l.pick("Wind speed", "", picks!(wind, weather.wind; "mph" => Some(Speed::Mph), tr("km/h") => Some(Speed::Kmh), "m/s" => Some(Speed::Ms), "knots" => Some(Speed::Knots)));
            let rain = Some(w.rain());
            l.pick("Precipitation", "", picks!(rain, weather.rain; "in" => Some(Depth::Inch), "mm" => Some(Depth::Mm)));
            l.pick("Hourly forecast", "", picks!(w.step, weather.step; "Every hour" => 1, "Every 2 hours" => 2, "Every 3 hours" => 3));
            l.pick("Daily forecast", "", picks!(w.days, weather.days; "3 days" => 3, "5 days" => 5, "7 days" => 7));
            l.section(tr("Calendars"));
            for (i, u) in cfg.feeds.calendars.iter().enumerate() {
                let f = st.calendars.get(u);
                let name = f.and_then(|f| f.name.clone()).unwrap_or(short_url(u));
                let sub = match f {
                    None => "Loading\u{2026}".to_string(),
                    Some(f) if f.ok => format!("{}. Updates every 30 minutes.", if f.events == 1 { "1 upcoming event".into() } else { format!("{} upcoming events", f.events) }),
                    Some(_) => "Could not be loaded. Check that the calendar is still public, then remove it and add the link again.".to_string(),
                };
                l.button(
                    &name,
                    &sub,
                    tr("Remove"),
                    Act::Set(Rc::new(move |c| {
                        if i < c.feeds.calendars.len() {
                            c.feeds.calendars.remove(i);
                        }
                    })),
                );
            }
            l.field("Add calendar", "Paste a shared calendar link and press Enter.", Field::Calendar, "webcal://\u{2026}");
            l.note("To get a link from Apple Calendar, open Calendar on your iPhone and tap Calendars. Tap the info button next to a calendar, turn on Public Calendar, and tap Share Link. Anyone with the link can view the calendar.");
        }
        Page::Privacy => {
            l.section("On this PC");
            l.button(tr("Your data"), "Notes, clipboard history, and screen time are stored on this PC and never uploaded. There is no account and no tracking.", "Open folder", Act::Url(smooth_platform::util::data_dir().to_string_lossy().into_owned()));
            l.toggle("Clipboard history", "Saves what you copy. Passwords from password managers are always skipped.", cfg.feeds.clipboard, |c| c.feeds.clipboard ^= true);
            l.about(tr("Notifications"), "Read only while the home panel, the bar, or sign-in codes need them. Codes are deleted when Gumdrop closes, unless you pin them.");
            l.about("Discord calls", "During a call, Gumdrop reads whether you are muted or deafened and whether the call is active, and uses the buttons in Discord for you.");
            l.about("Browser tabs", "To open the tab that is playing, Gumdrop compares the title with the names of your open tabs. It never reads web pages.");
            l.about("iPhone", "Everything comes from Phone Link on this PC and stays here. People you looked up, recent calls, and the names in your chats are saved encrypted for your Windows account. Messages are never saved. Gumdrop only types or presses something in Phone Link when you ask for it.");
            l.about("Desktop menu", "Gumdrop notices right-clicks so it can open its menu on the desktop. All other clicks go straight through, and this is off while you play.");
            l.about("Pointer", "Shown only while Gumdrop is running. Your Windows pointer returns when it closes. With effects turned on, Gumdrop notices clicks and movement to show them there, and saves nothing.");
            l.about("Quick actions", "Right-click menus show the lists that apps and Windows keep on this PC. Gumdrop does not store them.");
            l.about("Text in pictures", "Recognized by Windows on this PC, and only when you ask for it.");
            l.section("Online");
            l.about(tr("Weather"), "Once you choose a location, Gumdrop sends its coordinates to Open-Meteo, as well as the city names you search for and the areas you view on the map.");
            l.about(tr("Calendars"), "Gumdrop downloads the links you add every 30 minutes and sends nothing else.");
            l.about("Mail", "After you add an account, Gumdrop connects directly to Gmail. Messages are kept in memory only, and pictures in them are never loaded.");
            l.about("GitHub", "Gumdrop looks for a new version only when you select Check for updates. If you set up the GitHub widget in the original Smooth, it also downloads the public activity of that profile.");
            l.about("Web search", "Searches and links open in your browser.");
            l.note("Gumdrop does not go online for anything else.");
        }
        // The search is for things to change, not for what was once new.
        Page::Story if !l.find.is_empty() => l.button("Patch notes", "What changed in each version.", "Open", Act::Open(What::Settings(Page::Story))),
        Page::Story => {
            for (i, v) in crate::story::all().iter().enumerate() {
                l.version(i, v);
            }
        }
        Page::About => {
            l.section(smooth_core::APP);
            let u = &st.update;
            let title = format!("{} {}", tr("Version"), crate::update::BUILD);
            let last = || u.looked.map_or(String::new(), |t| format!(" Last checked at {}.", st.clock(minutes(t))));
            match (&u.stage, u.newer()) {
                _ if !crate::update::possible() => drop(l.row(&title, "Updates are not available for this copy.", 0.0)),
                (Stage::Fetching(_) | Stage::Ready, _) => drop(l.row(&title, "Downloading the update\u{2026}", 0.0)),
                (_, Some(r)) => l.button(&title, &format!("Gumdrop {} is available.", r.version), "Update", Act::Open(What::Update)),
                (Stage::Looking, _) => drop(l.row(&title, "Checking for updates\u{2026}", 0.0)),
                (Stage::Failed(e), _) => l.button(&title, e, "Try again", Act::LookForUpdate),
                (Stage::Rest, None) if u.looked.is_some() => l.button(&title, &format!("Gumdrop is up to date.{}", last()), "Check for updates", Act::LookForUpdate),
                (Stage::Rest, None) => l.button(&title, "Gumdrop only checks when you ask.", "Check for updates", Act::LookForUpdate),
            }
            l.button("Patch notes", "What changed in each version.", "Open", Act::Open(What::Settings(Page::Story)));
            l.note(&format!("This is an unofficial, modified version of Smooth {} by fursonek and contributors. Please do not report issues with it to them.", smooth_core::release::BASE));
            l.note("Free software under the GPL 3.0 license. Not affiliated with Microsoft.");
        }
    }
}

/// Limits from anywhere, in the format of `usage::own`.
const EXAMPLE: &str = r#"{"name": "Budget", "windows": [{"label": "Tokens", "used": 40, "of": 200, "resets_at": "2027-02-01", "minutes": 43200}]}"#;

fn short_url(u: &str) -> String {
    let host = u.split("//").nth(1).unwrap_or(u).split('/').next().unwrap_or(u);
    format!("{host}/…")
}
