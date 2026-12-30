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
const GROUPS: [&str; 3] = ["Your screen", "Features", "Smooth"];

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

fn page(p: Page) -> (char, &'static str) {
    match p {
        Page::General => (g::SETTINGS, tr("General")),
        Page::Look => (g::BRUSH, tr("Appearance")),
        Page::Bar => (g::SCREEN, tr("Bar")),
        Page::Items => (g::APPS, "Apps and widgets"),
        Page::Home => (g::HOME, "Start and home"),
        Page::Alerts => (g::BELL, tr("Notifications")),
        Page::Keys => (g::KEYBOARD, tr("Shortcuts")),
        Page::Ai => (g::BOLT, tr("AI limits")),
        Page::Feeds => (g::GLOBE, "Weather and calendar"),
        Page::Privacy => (g::SHIELD, tr("Privacy")),
        Page::Story => (g::STORY, "Patch notes"),
        Page::About => (g::INFO, tr("About")),
    }
}

/// What there is on a page, in a few words.
fn about(p: Page) -> &'static str {
    match p {
        Page::General => "Your name, sizes, Windows and volume",
        Page::Look => "Style, colours and panels",
        Page::Bar => "Where it is, how it is arranged and when it hides",
        Page::Items => "What is on the bar, and how it behaves",
        Page::Home => "Start, search and what the pill opens",
        Page::Alerts => "What you are told, and for how long",
        Page::Keys => "Keys, Alt+Tab and windows",
        Page::Feeds => "Your town, its units and shared calendars",
        Page::Ai => "How much is left of your plans",
        Page::Privacy => "What stays here and what goes online",
        Page::Story => "What each version brought",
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
    let (name, words) = if find.is_empty() { (page(p).1, about(p)) } else { ("Search results", "From all pages") };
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
        return ui.empty(a, g::SEARCH, tr("Nothing found"), "Try another word, like \u{201c}theme\u{201d} or \u{201c}clock\u{201d}");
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
}

type Pick<'x> = (&'x str, bool, Change);

impl<'u, 'a, 'p> List<'u, 'a, 'p> {
    fn new(ui: &'u mut Ui<'a, 'p>, a: Rect, dry: bool) -> Self {
        let find = query(ui.st);
        List { ui, a, dry, find, page: "", part: String::new(), told: false, card: None, cards: vec![] }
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
        if let Some(r) = self.card.take() {
            self.cards.push(r);
            self.a.cut_top(by);
        }
    }
    fn heading(&mut self, s: &str) {
        // Further from what is above it than from its own rows, and in line with the title of the page.
        self.apart(0.0);
        let r = self.a.cut_top(44.0);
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
        self.place(title, sub, ctl, false, "").map(|r| r.inset(ROW_PAD, 0.0))
    }
    fn whole(&mut self, title: &str, sub: &str, ctl: f32) -> Option<Rect> {
        self.place(title, sub, ctl, false, "")
    }
    /// The card of a row, or the part of it for the control: below the words when there is no room beside them.
    fn place(&mut self, title: &str, sub: &str, ctl: f32, below: bool, more: &str) -> Option<Rect> {
        if !self.wanted(title, sub, more) {
            return None;
        }
        let inner = self.a.w - 2.0 * ROW_PAD;
        let below = below || ctl > 60.0 && inner - ctl - 14.0 < self.ui.p.measure(title, 13.5, 400).max(if sub.is_empty() { 0.0 } else { 120.0 });
        // Words that do not fit go on in a second line. Before there is a third one, the control goes below them.
        let more = |w: f32| if sub.is_empty() || self.ui.p.measure(sub, 12.0, 400) <= w { 0.0 } else { (self.ui.p.shared().measure(sub, 12.0, 400, Some(w)).1 - 16.0).clamp(0.0, 64.0).ceil() };
        let beside = inner - ctl - 14.0;
        let below = below || ctl > 60.0 && more(beside) > 20.0;
        let w = if below { inner } else { beside };
        let more = more(w);
        let words = if sub.is_empty() { 48.0 } else { 60.0 + more };
        let first = self.card.is_none();
        let r = self.a.cut_top(words + if below { 42.0 } else { 0.0 });
        let all = self.card.get_or_insert(rect(r.x, r.y, r.w, 0.0));
        all.h = r.bottom() - all.y;
        if self.dry {
            return None;
        }
        let c = self.ui.c;
        let q = r.inset(ROW_PAD, 0.0);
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
            self.ui.toggle(r, ROW_PAD, round, on, title, act);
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
        let (n, inner) = (items.len() as f32, self.a.w - 2.0 * ROW_PAD);
        // Closer together at first, then with less room for the words; when even that is too tight, below them.
        let least = (w - 14.0) * n;
        let room = inner - 14.0 - self.ui.p.measure(title, 13.5, 400).max(if sub.is_empty() { 0.0 } else { 150.0 });
        let cap = if least <= inner * 0.62 { inner * 0.62 } else { room };
        let below = least > cap;
        let w = (w * n).min(if below { inner } else { cap });
        let labels = items.iter().map(|i| i.0.as_str()).collect::<Vec<_>>().join(" ");
        let Some(q) = self.place(title, sub, w, below, &labels).map(|r| r.inset(ROW_PAD, 0.0)) else { return };
        let r = rect(q.right() - w, q.cy() - 17.0, w, 34.0);
        let from = self.ui.out.spots.len();
        self.ui.segments(r, items);
        // Whoever cannot see the row hears which one it is.
        self.ui.out.spots[from..].iter_mut().for_each(|s| s.detail = title.into());
    }
    /// A version and what it brought. Closed it is only a line.
    fn version(&mut self, i: usize, v: &crate::story::Version) {
        let name = if v.number == "?" { String::new() } else { v.number.to_string() };
        const LINE: f32 = 50.0;
        // Between the line that opens it and what it opens.
        const GAP: f32 = 12.0;
        let open = self.ui.st.unfolded.contains(&i);
        let w = self.a.w - 2.0 * ROW_PAD;
        let high: Vec<f32> = v.lines.iter().map(|t| self.ui.p.shared().measure(t, 13.0, 400, Some(w - 16.0)).1.ceil() + 7.0).collect();
        let pw = w.min(620.0);
        let picture = v.picture.map_or(0.0, |_| pw * crate::story::SHAPE + 14.0);
        self.apart(8.0);
        let h = LINE + if open { GAP + picture + high.iter().sum::<f32>() + 11.0 } else { 0.0 };
        let r = self.a.cut_top(h + 6.0).inset(0.0, 3.0);
        if self.dry {
            return;
        }
        let c = self.ui.c;
        let round = self.ui.round() * 0.88;
        self.ui.plate(r, round, c.card);
        let mut a = r.inset(ROW_PAD, 0.0);
        let mut q = a.cut_top(LINE);
        a.cut_top(GAP);
        self.ui.p.icon(if open { g::UP } else { g::DOWN }, q.cut_right(16.0), 11.0, c.dim);
        q.cut_right(8.0);
        if !name.is_empty() {
            self.ui.text(&name, q.cut_left(54.0), 14.0, 600, if i == 1 { c.accent } else { c.text });
        }
        self.ui.text(v.title, q, 13.5, if name.is_empty() { 600 } else { 400 }, c.text);
        let s = self.ui.spot(rect(r.x, r.y, r.w, LINE), &format!("{name} {}", v.title), round, Act::Unfold(i));
        s.role = Role::Toggle(open);
        if !open {
            return;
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
        for (t, h) in v.lines.iter().zip(high) {
            let mut l = a.cut_top(h);
            let dot = l.cut_left(16.0);
            self.ui.p.circle(dot.x + 4.0, dot.y + 9.0, 2.2, c.dim);
            self.ui.para(t, l, 13.0, c.dim);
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
            let mut a = r.inset(ROW_PAD, 14.0);
            l.ui.text(title, a.cut_top(20.0), 14.0, 600, c.text);
            l.ui.text(sub, a.cut_top(18.0), 12.0, 400, c.dim);
            a.cut_top(10.0);
            a
        };
        if let Some(r) = self.block("Share your look, copy code", 112.0) {
            let mut a = words(self, r, "Your look", "Send this code to a friend. Only your style and colours are in it");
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
        if let Some(r) = self.block("Use a friend\u{2019}s look, paste code, apply", 112.0 + more) {
            let mut a = words(self, r, "A friend\u{2019}s look", "Paste the code they sent you, then press Apply");
            let mut line = a.cut_top(LINE);
            let b = line.cut_right(BUTTON);
            line.cut_right(8.0);
            self.ui.field(line, Field::Look, "SMOOTH-\u{2026}", None, 13.0);
            let ready = !st.draft(Field::Look).trim().is_empty();
            self.ui.button(b, None, "Apply", if ready { Kind::Primary } else { Kind::Normal }, Act::Submit(Field::Look));
            if more > 0.0 {
                a.cut_top(12.0);
                let mut a = a.cut_top(32.0);
                if st.look_before.is_some() {
                    self.ui.button(a.cut_right(124.0), None, "Back to mine", Kind::Normal, Act::LookBack);
                    a.cut_right(8.0);
                }
                let c = self.ui.c;
                let (sign, words, col) = match st.look_said {
                    Some(Err(e)) => (g::INFO, e, c.bad),
                    Some(Ok(())) => (g::CHECK, "It worked. You are wearing your friend\u{2019}s look", c.good),
                    None => (g::INFO, "Your own look is kept until Smooth closes", c.dim),
                };
                self.ui.p.icon(sign, a.cut_left(18.0), 13.0, col);
                a.cut_left(6.0);
                self.ui.text(words, a, 13.0, 500, if col == c.dim { c.dim } else { c.text });
            }
        }
    }
    /// A choice among many, which opens as a menu under the pointer.
    fn select(&mut self, title: &str, sub: &str, label: &str, widest: f32, menu: Menu) {
        let w = (widest + 52.0).min((self.a.w - 2.0 * ROW_PAD) * 0.5);
        let Some(q) = self.row(title, sub, w) else { return };
        let r = rect(q.right() - w, q.cy() - 16.0, w, 32.0);
        self.ui.p.icon(g::DOWN, rect(r.right() - 30.0, r.y, 20.0, r.h), 12.0, self.ui.c.dim);
        self.ui.button(r.inset(0.0, 0.0), None, label, Kind::Normal, Act::Open(What::Menu(menu))).detail = title.into();
    }
    fn button(&mut self, title: &str, sub: &str, label: &str, act: Act) {
        let w = self.ui.p.measure(label, 13.0, 600) + 32.0;
        if let Some(q) = self.row(title, sub, w) {
            self.ui.button(rect(q.right() - w, q.cy() - 16.0, w, 32.0), None, label, Kind::Normal, act).detail =
                [title, sub].iter().filter(|s| !s.is_empty()).map(|s| s.to_string()).collect::<Vec<_>>().join(", ");
        }
    }
    fn field(&mut self, title: &str, sub: &str, f: Field, hint: &str) {
        let w = (self.a.w - 2.0 * ROW_PAD) * 0.36;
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
        Island::ShowDesktop => tr("Show desktop"),
    }
}

/// The same for where somebody chooses its side.
fn part_name(i: Island) -> &'static str {
    match i {
        Island::Pill => "Music and home",
        i => island_name(i),
    }
}

fn rows(l: &mut List, p: Page) {
    let st = l.ui.st;
    let cfg = &st.cfg;
    match p {
        Page::General => {
            let all = smooth_core::i18n::locales();
            let label = smooth_core::i18n::find(&cfg.general.language).map_or(tr("Auto"), |l| l.name());
            let widest = all.iter().map(|l| l.name()).chain([tr("Auto")]).map(|n| l.ui.p.measure(n, 13.0, 600)).fold(0.0, f32::max);
            l.section(tr("Basics"));
            l.field(tr("What to call you"), "", Field::Name, st.user.split(' ').next().unwrap_or(""));
            l.select(tr("Language"), "", label, widest, Menu::Language);
            l.pick(tr("Size"), "", picks!(cfg.general.size, general.size; tr("Small") => Size::Small, tr("Normal") => Size::Normal, tr("Large") => Size::Large, tr("Larger") => Size::Larger));
            l.pick(tr("Clock"), "", picks!(cfg.general.clock, general.clock; tr("Automatic") => Clock::Auto, tr("24 h") => Clock::H24, tr("12 h") => Clock::H12));
            l.toggle(tr("Week starts on Monday"), "", cfg.general.week_starts_monday, |c| c.general.week_starts_monday ^= true);
            l.section("Windows");
            l.switch(tr("Start with Windows"), "", st.autostart, Act::Autostart(!st.autostart));
            l.toggle(tr("Replace the taskbar"), tr("The Windows taskbar hides while this runs"), cfg.general.replace_taskbar, |c| c.general.replace_taskbar ^= true);
            l.toggle(tr("Step aside for games"), tr("Hides the bar in full-screen games. Win and Alt+Tab follow your shortcut settings"), cfg.games.step_aside, |c| c.games.step_aside ^= true);
            l.switch("Keep the PC awake", "Until you switch it off or Smooth closes", st.awake, Act::Awake);
            l.section("Volume");
            l.pick("One step changes it by", "The volume keys and the wheel", picks!(cfg.general.step, general.step; "1%" => 1, "2%" => 2, "5%" => 5, "10%" => 10));
            l.toggle("Wheel over the bar", "Over the clock for the whole PC, over the pill for the music", cfg.general.wheel, |c| c.general.wheel ^= true);
            l.toggle("Wheel over an app", "Changes how loud only that app is", cfg.tools.wheel, |c| c.tools.wheel ^= true);
            l.section("Your settings");
            l.button("Save a copy", "A file in your Downloads. It holds your calendar links too, so keep it to yourself", "Save", Act::Export);
            l.button("Use a saved copy", "Replaces what is set now", "Choose", Act::Import);
            l.button("Back to the usual settings", if st.sure { "Your apps, folders, calendars and themes stay. Press again to do it" } else { "Your apps, folders, calendars and themes stay" }, if st.sure { "Really?" } else { "Reset" }, Act::Usual);
            l.button("Quit Smooth", tr("The Windows taskbar comes back at once"), tr("Quit"), Act::Quit);
        }
        Page::Look => {
            let (look, at) = (&cfg.look, st.part);
            let now = look.colors_of(at);
            let widest = Part::ALL.iter().map(|p| l.ui.p.measure(super::look::part(Some(*p)).1, 13.0, 600)).fold(0.0, f32::max);
            let own = Part::ALL.iter().filter(|p| look.own(**p)).count();
            let sub = if own > 0 && at.is_none() { format!("{own} of the panels {} a look of {} own", if own == 1 { "has" } else { "have" }, if own == 1 { "its" } else { "their" }) } else { String::new() };
            l.select("Change the look of", &sub, super::look::part(at).1, widest, Menu::Part);
            if at.map_or(own > 0, |p| look.own(p)) {
                l.button(if at.is_some() { "This panel has a look of its own" } else { "Same look for everything" }, "", "Reset", Act::Set(Rc::new(move |c| c.look.like_the_rest(at))));
            }
            l.section("Style");
            if let Some(r) = l.block("Style shape layout look design of the panels", super::look::HEIGHT) {
                super::look::page(l.ui, r);
            }
            l.section("Colour");
            let high = super::colors::height(st);
            if let Some(r) = l.block("Colour theme dark light background add your own", high) {
                super::colors::page(l.ui, r);
            }
            l.a.cut_top(4.0);
            if let Some(m) = st.mix.filter(|m| matches!(m, Mix::Theme(i) if look.theme(at) == Some(*i))) {
                if let Some(r) = l.block("Colour wheel", super::colors::mixer_height(m)) {
                    super::colors::mixer(l.ui, r, m);
                }
            }
            // While somebody makes a colour, its accent is chosen there.
            if !matches!(st.mix, Some(Mix::Theme(_))) {
                let (own, with) = (look.accent_of(at), look.accent_with(at, st.dark));
                let sub = match own.as_str() {
                    "windows" => "The one that Windows has",
                    o if o != with => "Your own choice, for switches and sliders",
                    "" => "Taken from your wallpaper",
                    _ => "Goes with the colour",
                };
                if let Some(q) = l.row(tr("Accent"), sub, super::colors::accents_width()) {
                    super::colors::accents(l.ui, q);
                }
            }
            if st.mix == Some(Mix::Accent) {
                if let Some(r) = l.block("Accent colour wheel", super::colors::mixer_height(Mix::Accent)) {
                    super::colors::mixer(l.ui, r, Mix::Accent);
                }
            }
            l.section("Panels");
            let kind = match (now.clear, now.liquid) {
                (false, _) => "Nothing shows through",
                (_, false) => "Soft, like milk glass",
                _ => "Clear, you see what is behind it",
            };
            l.choose("Background", kind, &[
                ("Solid".into(), !now.clear, Act::Dress(|c| c.clear = false)),
                ("Frosted".into(), now.clear && !now.liquid, Act::Dress(|c| (c.clear, c.liquid) = (true, false))),
                ("Liquid".into(), now.clear && now.liquid, Act::Dress(|c| (c.clear, c.liquid) = (true, true))),
            ]);
            if now.clear {
                if !st.look.transparency {
                    l.button("Windows shows no transparency", "It is switched off there, so all panels stay solid", "Open", Act::Url("ms-settings:colors".into()));
                }
                l.slide("How solid", "Further left, more shows through", (look.tint - 0.3) / 0.65, Slide::Tint);
            }
            l.switch("Outlines", "A line around panels and cards", now.outline(), Act::Dress(|c| c.edges = if c.outline() { 1.0 } else { 2.0 }));
            l.switch("Glow", "A breath of the accent at the top", now.glow, Act::Dress(|c| c.glow ^= true));
            if let Some(q) = l.row("Picture behind panels", "One of your own, softened", 250.0) {
                if look.picture.is_empty() {
                    let w = l.ui.p.measure(tr("Choose"), 13.0, 600) + 32.0;
                    l.ui.button(rect(q.right() - w, q.cy() - 16.0, w, 32.0), None, tr("Choose"), Kind::Normal, Act::Picture).detail = "Picture behind panels".into();
                } else {
                    l.ui.slider(rect(q.right() - 250.0, q.cy() - 14.0, 204.0, 28.0), look.picture_strength, None, "How much of the picture shows", Slide::Picture);
                    l.ui.icon_button(rect(q.right() - 36.0, q.cy() - 17.0, 34.0, 34.0), g::CLOSE, tr("Remove"), Act::Set(Rc::new(|c| c.look.picture.clear())));
                }
            }
            // The search finds them in any case.
            if l.find.is_empty() {
                l.button("Fine-tuning", "Corners, cards, font and motion", if st.finer { "Hide" } else { "Show" }, Act::Finer);
            }
            if st.finer || !l.find.is_empty() {
                l.slide("Corners", "From square to round", now.round / Colors::MOST, Slide::Round);
                l.slide("Cards", "How much they stand out", now.cards / Colors::MOST, Slide::Cards);
                if now.clear {
                    l.pick("Behind the panels", tr("Live blurs what is behind; wallpaper costs less"), picks!(look.glass, look.glass; tr("Live") => Glass::Live, tr("Wallpaper") => Glass::Wallpaper));
                }
                l.field(tr("Typeface"), tr("Name of an installed font; empty for the system one"), Field::Font, "Segoe UI");
                l.pick(tr("Motion"), "", picks!(look.style, look.style; tr("Springy") => MotionStyle::Springy, tr("Calm") => MotionStyle::Calm));
                l.pick(tr("Speed"), "", picks!(look.speed, look.speed; tr("Relaxed") => MotionSpeed::Relaxed, tr("Normal") => MotionSpeed::Normal, tr("Snappy") => MotionSpeed::Snappy));
                l.toggle("Panels fill in a wave", "What is on them comes in from the edge of the screen", look.unfold, |c| c.look.unfold ^= true);
                l.toggle(tr("Scroll long titles"), "", look.marquee, |c| c.look.marquee ^= true);
                l.toggle(tr("Colour from the album cover"), "", look.album_colour, |c| c.look.album_colour ^= true);
                if !st.look.animations {
                    l.note(tr("Animation effects are switched off in Windows, so everything appears at once here too."));
                }
            }
            l.section("Share");
            l.share();
        }
        Page::Bar => {
            let bar = &cfg.bar;
            l.section(tr("Position"));
            l.pick(tr("Place on the screen"), "", picks!(bar.edge, bar.edge; tr("Bottom") => Edge::Bottom, tr("Top") => Edge::Top));
            l.toggle(tr("On every screen"), "", bar.all_screens, |c| c.bar.all_screens ^= true);
            if bar.all_screens {
                l.pick(
                    tr("Open apps"),
                    tr("On the bar of each screen"),
                    picks!(bar.apps_on, bar.apps_on; tr("All") => AppsOn::Everywhere, tr("All on main") => AppsOn::MainAndOwn, tr("Only its own") => AppsOn::Own),
                );
            }
            l.toggle(tr("Floating panels"), tr("Open panels without moving the icons on the bar"), bar.floating_panels, |c| c.bar.floating_panels ^= true);
            l.section("Arrangement");
            let how = match bar.arrange {
                Arrange::Together => "Side by side in the middle",
                Arrange::Sides => "Each part keeps to its side",
                Arrange::Free => "Parts stay where you put them",
            };
            l.pick("Parts of the bar", how, picks!(bar.arrange, bar.arrange; "Together" => Arrange::Together, "Left, middle, right" => Arrange::Sides, "Anywhere" => Arrange::Free));
            l.pick("Space between parts", "", picks!(bar.gap, bar.gap; "Small" => 4.0, "Normal" => Bar::GAP, "Large" => 16.0, "Larger" => 28.0));
            l.toggle("Lines between parts", "", bar.dividers, |c| c.bar.dividers ^= true);
            match bar.arrange {
                Arrange::Together => {}
                Arrange::Sides => {
                    l.section("Where each part goes");
                    for i in bar.order.iter().copied().filter(|i| *i != Island::Tray || !bar.tray_pins.is_empty()) {
                        let now = bar.side(i);
                        let to = |s: Side| -> Change {
                            Rc::new(move |c: &mut Config| {
                                c.bar.sides.insert(i, s);
                            })
                        };
                        l.pick(part_name(i), "", &[("Left", Side::Left), ("Middle", Side::Middle), ("Right", Side::Right)].map(|(n, s)| (n, now == s, to(s))));
                    }
                }
                Arrange::Free if !bar.spots.is_empty() => l.button("Start over", "Puts all parts side by side again", "Reset", Act::Set(Rc::new(|c| c.bar.spots.clear()))),
                Arrange::Free => {}
            }
            l.note(match bar.arrange {
                Arrange::Together => "Drag a part along the bar to change the order.",
                _ => "Drag a part along the bar to move it, the apps by the Start button. The music can be dragged too while this page is open.",
            });
            l.section("Hiding");
            l.pick(
                tr("Hide by itself"),
                if bar.hide == Hide::Never { "" } else { tr("Touch the screen edge to bring it back") },
                picks!(bar.hide, bar.hide; tr("Never") => Hide::Never, tr("When in the way") => Hide::Covered, tr("Always") => Hide::Always),
            );
            if bar.hide == Hide::Never {
                l.toggle(tr("Keep space for the bar"), tr("Maximised windows end above it"), bar.reserve_space, |c| c.bar.reserve_space ^= true);
            } else {
                l.pick("Wait before it hides", "", picks!(bar.hide_after, bar.hide_after; "No" => 0, "\u{bd} s" => 500, "1 s" => 1000, "2 s" => 2000));
                l.pick("Wait before it comes back", "So that it does not come when you only pass by", picks!(bar.show_after, bar.show_after; "No" => 0, "\u{bc} s" => 250, "\u{bd} s" => 500, "1 s" => 1000));
            }
            l.toggle("Win+Alt+H hides the bar", "Notifications too, until you press it again", cfg.tools.hide_key, |c| c.tools.hide_key ^= true);
            if bar.hide != Hide::Never {
                l.note(tr("The pill still comes out for notifications, codes and the volume."));
            }
        }
        Page::Items => {
            let bar = &cfg.bar;
            l.section(tr("Apps"));
            if let Some(q) = l.row(tr("App icon size"), "", 250.0) {
                let size = bar.icon_size;
                let slider = rect(q.right() - 198.0, q.cy() - 14.0, 132.0, 28.0);
                let range = Bar::ICON_SIZE_MAX - Bar::ICON_SIZE_MIN;
                l.ui.slider(slider, (size - Bar::ICON_SIZE_MIN) / range, None, tr("App icon size"), Slide::IconSize);
                let color = l.ui.c.text;
                l.ui.right(&format!("{} px", size as u32), rect(q.right() - 58.0, q.y, 58.0, q.h), 12.5, 400, color);
            }
            l.toggle(tr("Magnify icons"), "They grow under the pointer", bar.magnify, |c| c.bar.magnify ^= true);
            if bar.magnify {
                l.pick("Icons next to it", "How much they grow along", picks!(bar.wave, bar.wave; "Less" => Wave::Narrow, "Normal" => Wave::Normal, "More" => Wave::Wide, "Flat top" => Wave::Flat));
                l.toggle("Grow the bar with the icons", if bar.magnify_bar { "The background gets higher under the pointer" } else { "The bar stays as it is, and icons grow only as far as it reaches" }, bar.magnify_bar, |c| c.bar.magnify_bar ^= true);
            }
            l.toggle(tr("Show names while pointing"), "", bar.labels, |c| c.bar.labels ^= true);
            l.toggle("Show windows while pointing", "Small pictures of what an app has open", bar.previews, |c| c.bar.previews ^= true);
            l.toggle("Badges and progress", "Icons show how much is unread, and how far a copy or a download is", bar.badges, |c| c.bar.badges ^= true);
            l.toggle("What an app offers in its menu", "A right-click shows a private window, folders or its last files, if there are any", bar.jumps, |c| c.bar.jumps ^= true);
            l.toggle(tr("Middle-click to close an app"), tr("Closes all its windows instead of opening a new one"), bar.middle_click_closes, |c| c.bar.middle_click_closes ^= true);
            l.toggle("Drop files on apps", "To open them there. On a folder they are copied", bar.drop_files, |c| c.bar.drop_files ^= true);
            l.toggle("Drag an app off the bar to remove it", "Far enough away, it goes in a puff", bar.drag_off, |c| c.bar.drag_off ^= true);
            for id in &bar.hidden_apps {
                let k = id.clone();
                l.button(&st.app_name(id), tr("Hidden from the bar"), tr("Show again"), Act::Set(Rc::new(move |c| c.bar.hidden_apps.retain(|x| *x != k))));
            }
            l.section("Next to the apps");
            l.toggle("Search button", "Next to Start", bar.search, |c| c.bar.search ^= true);
            l.toggle("Task View button", "All windows and desktops of Windows", bar.task_view, |c| c.bar.task_view ^= true);
            let bin = smooth_core::tasks::BIN.to_string();
            let on = st.pins().contains(&bin);
            l.switch("Recycle Bin", "Drop files on it to throw them away. A click opens it", on, if on { Act::Unpin(bin) } else { Act::Pin(bin) });
            l.button("Folder", "One click shows the newest files in it", "Add", Act::FolderPin);
            l.button("Divider", "A thin line, to keep groups of apps apart", "Add", Act::LinePin);
            l.note("Drag them where you want them. A right-click takes them off again.");
            l.section("Clock and music");
            l.toggle("Date next to the clock", "", cfg.general.date, |c| c.general.date ^= true);
            l.toggle("Weather next to the clock", "Once you have chosen a town", bar.sky, |c| c.bar.sky ^= true);
            l.toggle("Settings button", "The cog next to the clock", bar.cog, |c| c.bar.cog ^= true);
            l.toggle("Power button", "Next to the clock: lock, sleep, restart, shut down", bar.power, |c| c.bar.power ^= true);
            l.toggle("Clock as its own part", "Apart from the quick settings, so each can go where you like", bar.own_clock, |c| {
                c.bar.own_clock ^= true;
                c.bar.settle();
            });
            l.toggle("Player while pointing at the song", "With buttons to pause and skip, and all else that plays", bar.player, |c| c.bar.player ^= true);
            l.section("Quick settings");
            l.button("Small buttons", "Choose which ones there are", "Choose", Act::Choosing);
            l.toggle("Upright sliders", "Volume and brightness stand tall next to the switches", bar.upright, |c| c.bar.upright ^= true);
            l.section("Widgets");
            for i in Island::ALL.iter().copied().filter(|i| !i.fixed() && !i.comes_and_goes() && !matches!(i, Island::Tray | Island::Github)) {
                let on = bar.order.contains(&i);
                l.switch(island_name(i), "", on, Act::Set(Rc::new(move |c| if on { c.bar.order.retain(|x| *x != i) } else { c.bar.order.push(i) })));
                if i == Island::Disk && on {
                    l.pick(tr("On the disk island"), "", picks!(bar.disk, bar.disk; tr("Free space") => DiskShows::Free, tr("Activity") => DiskShows::Activity));
                }
            }
            l.section("Only when there is something");
            l.toggle("Discord calls", "Mute, deafen and volume while you are in a call", bar.calls, |c| {
                c.bar.calls ^= true;
                c.bar.settle();
            });
            if bar.calls {
                l.toggle("Sound bars in a call", "They move while you or the others speak", bar.call_bars, |c| c.bar.call_bars ^= true);
                l.field("Mute with Discord's own keys", "Only needed when the buttons cannot reach Discord. The same as under Keybinds there", Field::CallKeys, "Ctrl+Shift+M");
            }
            l.toggle("Downloads", "A ring for your Downloads folder and Steam", bar.downloads, |c| {
                c.bar.downloads ^= true;
                c.bar.settle();
            });
            l.toggle(tr("Notifications"), "Who has sent something, and how many there are", bar.alerts, |c| {
                c.bar.alerts ^= true;
                c.bar.settle();
            });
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
            l.section(tr("Start"));
            l.toggle(tr("Show all apps"), "By letter, under your folders; search still finds everything", cfg.search.all_apps, |c| c.search.all_apps ^= true);
            l.toggle(tr("Show recent files"), "", cfg.search.recent, |c| c.search.recent ^= true);
            l.section(tr("Search"));
            l.pick(
                tr("Search the web with"),
                "",
                picks!(cfg.search.engine, search.engine; "Google" => Engine::Google, "DuckDuckGo" => Engine::DuckDuckGo, "Bing" => Engine::Bing, "Brave" => Engine::Brave),
            );
            l.toggle(tr("Find files"), tr("Uses the index Windows already keeps"), cfg.search.files, |c| c.search.files ^= true);
            l.note(tr("Type a sum to calculate it, “timer 10” to start a timer, “yt”, “gh”, “wiki” or “maps” and a few words to search there."));
            l.section(tr("Home panel"));
            l.pick("Layout", if cfg.home.tiles { "Timer, to-dos, how the PC is doing and your week, side by side" } else { "One below the other" }, picks!(cfg.home.tiles, home.tiles; "List" => false, "Tiles" => true));
            l.pick("A click on the song opens", if cfg.home.apart { "Music with a large cover and every volume; the home panel is only for your day" } else { "The home panel, with the music in it" }, picks!(cfg.home.apart, home.apart; "Home" => false, "Music" => true));
            l.toggle(tr("Music"), "", cfg.home.media, |c| c.home.media ^= true);
            if cfg.home.media {
                l.toggle("Large player in the colour of the cover", "All of it, not only the line", cfg.home.tinted, |c| c.home.tinted ^= true);
            }
            l.toggle(tr("Timer and focus"), "", cfg.home.timer, |c| c.home.timer ^= true);
            if cfg.home.timer {
                l.pick("Minutes of focus", "", picks!(cfg.home.focus_minutes, home.focus_minutes; "15" => 15, "25" => 25, "45" => 45, "60" => 60, "90" => 90));
            }
            l.toggle(tr("Stash"), tr("Remembers what you copied"), cfg.home.stash, |c| c.home.stash ^= true);
            l.toggle(tr("To do"), "", cfg.home.todo, |c| c.home.todo ^= true);
            l.toggle(tr("Notifications"), "", cfg.home.notifications, |c| c.home.notifications ^= true);
            l.toggle(tr("Calendar"), "", cfg.home.calendar, |c| c.home.calendar ^= true);
        }
        Page::Alerts => {
            l.section("What you see");
            l.toggle(tr("Do not disturb"), tr("New ones wait quietly in the home panel"), cfg.alerts.do_not_disturb, |c| c.alerts.do_not_disturb ^= true);
            l.toggle("Show new ones", "For a moment, when they arrive", cfg.alerts.in_pill, |c| c.alerts.in_pill ^= true);
            if cfg.alerts.in_pill {
                l.pick("Where", if cfg.alerts.corner { "They slide in, with a ring that shows how long they stay" } else { "The pill on the bar turns into them" }, picks!(cfg.alerts.corner, alerts.corner; "In the pill" => false, "In the corner" => true));
                l.toggle("Hide the banners of Windows", "So that nothing shows twice. Calls, alarms and reminders keep theirs", cfg.alerts.only_ours, |c| c.alerts.only_ours ^= true);
            }
            l.toggle("Quiet while your screen is shared", "Or recorded, or on a projector. They still wait in the list", cfg.alerts.quiet_shared, |c| c.alerts.quiet_shared ^= true);
            l.pick(tr("For how long"), "", picks!(cfg.alerts.seconds, alerts.seconds; tr("4 s") => 4, tr("6 s") => 6, tr("10 s") => 10, tr("20 s") => 20));
            l.toggle(tr("Offer login codes"), tr("A code from a message is one click from the clipboard"), cfg.alerts.codes, |c| c.alerts.codes ^= true);
            l.toggle(tr("Screenshots"), tr("They wait in the pill for a moment, to be dragged where you need them"), cfg.alerts.shots, |c| c.alerts.shots ^= true);
            l.toggle("Finished downloads", "They wait for a moment as well. A click opens them, or drag them where you need them", cfg.alerts.finished, |c| c.alerts.finished ^= true);
            l.section("T3 Code");
            l.pick(
                tr("Agents"),
                if st.found.t3.is_some() { tr("The pill tells, a click opens the thread") } else { tr("T3 Code is not on this computer") },
                picks!(cfg.alerts.agents, alerts.agents; tr("Off") => Agents::Off, tr("When needed") => Agents::Needed, tr("Also when done") => Agents::All),
            );
            l.section(tr("From other programs"));
            for id in &cfg.alerts.muted {
                let k = id.clone();
                l.button(&st.app_name(id), tr("Muted"), tr("Unmute"), Act::Set(Rc::new(move |c| c.alerts.muted.retain(|x| *x != k))));
            }
            if st.notes_denied {
                l.button(tr("Windows is not sharing notifications"), tr("Allow access in Windows settings"), tr("Open settings"), Act::Url("ms-settings:privacy-notifications".into()));
            }
            l.button(tr("Windows shows its own banners too"), tr("You can switch them off there"), tr("Open settings"), Act::Url("ms-settings:notifications".into()));
        }
        Page::Keys => {
            l.section(tr("Taken over from Windows"));
            l.toggle(tr("Windows key"), tr("Start, Win+1–9, Win+A, Win+N, Win+B, Win+S"), cfg.general.win_key, |c| c.general.win_key ^= true);
            l.toggle("Alt+Tab", tr("Live window switcher; type to filter, Del closes"), cfg.general.alt_tab, |c| c.general.alt_tab ^= true);
            l.toggle(tr("Volume keys"), tr("The pill shows the volume instead of the Windows bubble"), cfg.general.media_keys, |c| c.general.media_keys ^= true);
            l.toggle(
                "Win+V",
                if cfg.feeds.clipboard { tr("What you copied, with pictures and a search") } else { tr("Needs “Remember what I copy”, under Privacy") },
                cfg.general.clips_key,
                |c| c.general.clips_key ^= true,
            );
            l.toggle("Win+Alt", "With a letter or a number: notes, calculator, look, spaces", cfg.tools.keys, |c| c.tools.keys ^= true);
            l.pick("Style of Alt+Tab", "", picks!(cfg.tools.switching, tools.switching; "Grid" => Switching::Grid, "Strip" => Switching::Strip, "Carousel" => Switching::Carousel, "List" => Switching::List, "Icons" => Switching::Icons));
            l.section("Windows and spaces");
            l.toggle("Remember open windows", "Win+Alt+0 brings back what was open last time", cfg.tools.remember, |c| c.tools.remember ^= true);
            if cfg.tools.remember {
                l.toggle("Offer them after a restart", "Nothing opens by itself", cfg.tools.ask, |c| c.tools.ask ^= true);
            }
            l.pick("Gap between tiled windows", "", picks!(cfg.tools.gap, tools.gap; "None" => 0.0, "Small" => 6.0, "Normal" => 10.0, "Large" => 18.0));
            l.section(tr("All shortcuts"));
            for (k, t) in [
                ("Win", tr("Start and search")),
                ("Win + 1…9", tr("Open or switch to an app on the bar")),
                ("Win + Shift + 1…9", tr("New window of that app")),
                ("Win + A", tr("Quick settings")),
                ("Win + N", tr("Notifications")),
                ("Win + B", tr("Apps in the background")),
                ("Win + V", tr("What you copied")),
                ("Win + Ctrl + V", tr("Sound")),
                ("Win + Alt + N", "Notes"),
                ("Win + Alt + C", "Calculator"),
                ("Win + Alt + L", "Look"),
                ("Win + Alt + S", "Spaces"),
                ("Win + Alt + T", "Tile the windows, again for another layout"),
                ("Win + Alt + 0", "What was open last time"),
                ("Win + Alt + 1\u{2026}9", "Open a space"),
                ("Win + Alt + H", "Hide the bar, when that is switched on"),
                ("Alt + Tab", tr("Switch windows")),
                ("Ctrl + ↵", tr("Open a result as administrator")),
                ("Esc", tr("Close")),
            ] {
                let w = l.ui.p.measure(k, 12.5, 600) + 20.0;
                if let Some(q) = l.place(t, "", w, false, k).map(|r| r.inset(ROW_PAD, 0.0)) {
                    let r = rect(q.right() - w, q.cy() - 13.0, w, 26.0);
                    l.ui.p.fill(r, 8.0, l.ui.c.track);
                    l.ui.center(k, r, 12.5, 600, l.ui.c.dim);
                }
            }
            l.note(tr("While a window that runs as administrator is in front, Windows keeps these keys to itself."));
        }
        Page::Ai => {
            l.section(tr("Where the numbers come from"));
            match st.found.t3 {
                Some(n) => {
                    let sub = format!("{} {}", tr("Found:"), plural(n as u64, "account with limits", "accounts with limits"));
                    l.toggle("T3 Code", &sub, cfg.ai.t3, |c| c.ai.t3 ^= true)
                }
                None => {
                    l.row("T3 Code", tr("Not on this PC. It knows the limits of all accounts you use in it"), 0.0);
                }
            }
            let (now, sub) = match (cfg.ai.claude, st.claude_ready, st.found.claude) {
                (true, true, _) => (Claude::Code, tr("Connected: limits update while you use it")),
                (true, _, true) => (Claude::App, tr("Claude Code also tells when limits start over")),
                (false, _, true) => (Claude::Off, tr("Nothing is read")),
                _ => (Claude::Off, tr("Reads your limits from Claude Code, never your account")),
            };
            let mut ways = vec![(tr("Off"), Claude::Off), (tr("App"), Claude::App), ("Claude Code", Claude::Code)];
            ways.retain(|w| w.1 != Claude::App || st.found.claude);
            l.choose("Claude", sub, &ways.into_iter().map(|(n, c)| (n.to_string(), now == c, Act::Claude(c))).collect::<Vec<_>>());
            l.toggle("Codex", tr("Reads what it writes down on this PC"), cfg.ai.codex, |c| c.ai.codex ^= true);
            for (i, s) in cfg.ai.sources.iter().enumerate() {
                let name = if s.starts_with("https://") { short_url(s) } else { smooth_platform::util::file_stem(s) };
                let sub = match st.found.own.get(i) {
                    Some(0) => tr("No limits in there").to_string(),
                    Some(n) => plural(*n as u64, "account with limits", "accounts with limits"),
                    None => String::new(),
                };
                let gone = s.clone();
                l.button(&name, &sub, tr("Remove"), Act::Set(Rc::new(move |c| c.ai.sources.retain(|x| *x != gone))));
            }
            l.field(tr("Something else"), "A JSON file on this PC", Field::Limits, "C:\\…\\limits.json");
            l.button(tr("Example of such a file"), tr("Any program or script can write one"), tr("Copy"), Act::Copy(EXAMPLE.into()));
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
                    l.pick(&p.name, &sub, &[(tr("On the bar"), Seat::Bar), (tr("In the panel"), Seat::Panel), (tr("Hidden"), Seat::Hidden)].map(|(n, s)| (n, seat == s, to(s))));
                }
            }
            l.section(tr("On the bar"));
            l.pick(
                tr("How much to show"),
                tr("A click always shows everything"),
                picks!(cfg.ai.detail, ai.detail; tr("Only rings") => Detail::Rings, tr("Numbers") => Detail::Numbers, tr("Names too") => Detail::Names),
            );
            l.pick(tr("Numbers and rings show"), "", picks!(cfg.ai.count, ai.count; tr("What is left") => Count::Left, tr("What is used") => Count::Used));
            l.pick(tr("Which limit"), "", picks!(cfg.ai.number, ai.number; tr("The most used") => Number::Fullest, tr("Session") => Number::Session, tr("Week") => Number::Week));
            l.section(tr("Notifications"));
            l.toggle(tr("Tell me about my limits"), tr("When one is nearly used up, and when it is back"), cfg.ai.warn, |c| c.ai.warn ^= true);
        }
        Page::Feeds => {
            l.section(tr("Weather"));
            match &cfg.weather.town {
                Some(t) => l.button(&t.name, &t.region, tr("Remove"), Act::Set(Rc::new(|c| c.weather.town = None))),
                None => {
                    l.field(tr("Town"), tr("Weather comes from Open-Meteo once you choose one"), Field::Town, tr("Search for a town"));
                    for t in st.towns.iter().take(6) {
                        l.button(&t.name, &t.region, tr("Choose"), Act::Town(t.clone()));
                    }
                }
            }
            let w = &cfg.weather;
            l.pick("Temperature", "", picks!(w.units, weather.units; "°C" => Units::Celsius, "°F" => Units::Fahrenheit));
            let wind = Some(w.wind());
            l.pick(tr("Wind"), "", picks!(wind, weather.wind; "mph" => Some(Speed::Mph), tr("km/h") => Some(Speed::Kmh), "m/s" => Some(Speed::Ms), "knots" => Some(Speed::Knots)));
            let rain = Some(w.rain());
            l.pick("Rain on the map", "", picks!(rain, weather.rain; "inches" => Some(Depth::Inch), "mm" => Some(Depth::Mm)));
            l.pick("Hourly forecast", "", picks!(w.step, weather.step; "Every hour" => 1, "2 hours" => 2, "3 hours" => 3));
            l.pick("Days ahead", "", picks!(w.days, weather.days; "3" => 3, "5" => 5, "7" => 7));
            l.section(tr("Calendars"));
            for (i, u) in cfg.feeds.calendars.iter().enumerate() {
                let f = st.calendars.get(u);
                let name = f.and_then(|f| f.name.clone()).unwrap_or(short_url(u));
                let sub = match f {
                    None => "Loading\u{2026}".to_string(),
                    Some(f) if f.ok => format!("{} coming up. Refreshes every half hour", if f.events == 1 { "1 event".into() } else { format!("{} events", f.events) }),
                    Some(_) => "Could not be loaded. Check that Public Calendar is still on, then remove it and add the link again".to_string(),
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
            l.field(tr("Add a calendar"), "Paste the shared link and press Enter", Field::Calendar, "webcal://\u{2026}");
            l.note("For Apple: open Calendar on your iPhone, tap Calendars, then the info button next to the calendar. Turn on Public Calendar, tap Share Link and send the link to yourself. Anyone who has that link can see the calendar.");
        }
        Page::Privacy => {
            l.section(tr("What stays here"));
            l.note(tr("There is no account and no tracking. Notes, clipboard and screen time live in one folder on this PC and are never sent anywhere."));
            l.note(tr("Login codes are forgotten when Smooth closes, unless you pin one. Notifications are only read while the home panel, the pill or login codes need them."));
            l.note("During a Discord call the buttons on the bar press Discord\u{2019}s own Mute and Deafen, the way a screen reader does. Smooth reads whether those are on and whether the call goes on, and nothing else there.");
            l.note("A click on a song or video from a browser goes to its tab. For that Smooth looks for its title among the names of the open tabs, only then and while the home panel shows other tabs that play. It never looks at the pages.");
            l.toggle(tr("Remember what I copy"), tr("Passwords from password managers are always skipped"), cfg.feeds.clipboard, |c| c.feeds.clipboard ^= true);
            l.section(tr("What goes online"));
            l.note("Weather, once you choose a town: the name you type and the place\u{2019}s coordinates go to Open-Meteo, and when you open the map also those of points on it, wherever you move it. The map itself is part of Smooth. Calendars, once you add a link: it is read from that address every half hour, and nothing is sent. GitHub is asked for a new version only when you click Check for updates. Nothing else goes online by itself. Web searches and links open in your browser.");
            l.button(tr("Your data"), "", tr("Open folder"), Act::Url(smooth_platform::util::data_dir().to_string_lossy().into_owned()));
        }
        // The search is for things to change, not for what was once new.
        Page::Story if !l.find.is_empty() => l.button("Patch notes", "What each version brought", "Open", Act::Open(What::Settings(Page::Story))),
        Page::Story => {
            for (i, v) in crate::story::all().iter().enumerate() {
                l.version(i, v);
            }
        }
        Page::About => {
            l.section(smooth_core::APP);
            let u = &st.update;
            let title = format!("{} {}", tr("Version"), crate::update::BUILD);
            let last = || u.looked.map_or(String::new(), |t| tr("looked at {}").replace("{}", &st.clock(minutes(t))));
            match (&u.stage, u.newer()) {
                _ if !crate::update::possible() => drop(l.row(&title, "This copy has nowhere to look for updates", 0.0)),
                (Stage::Fetching(_) | Stage::Ready, _) => drop(l.row(&title, tr("Fetching the new version"), 0.0)),
                (_, Some(r)) => l.button(&title, &tr("Smooth {} is here").replace("{}", &r.version.to_string()), "Update", Act::Open(What::Update)),
                (Stage::Looking, _) => drop(l.row(&title, tr("Looking for a new version…"), 0.0)),
                (Stage::Failed(e), _) => l.button(&title, e, "Try again", Act::LookForUpdate),
                (Stage::Rest, None) if u.looked.is_some() => l.button(&title, &format!("{} \u{b7} {}", tr("This is the newest version"), last()), "Check for updates", Act::LookForUpdate),
                (Stage::Rest, None) => l.button(&title, "Asks GitHub only when you click", "Check for updates", Act::LookForUpdate),
            }
            l.note(&format!("A modified copy of Smooth {} by fursonek and contributors, changed by somebody else. Please do not report its problems to them.", smooth_core::release::BASE));
            l.note(tr("Free software under the GPL 3.0 licence. An independent project, not connected with Microsoft."));
        }
    }
}

/// Limits from anywhere, in the format of `usage::own`.
const EXAMPLE: &str = r#"{"name": "Budget", "windows": [{"label": "Tokens", "used": 40, "of": 200, "resets_at": "2027-02-01", "minutes": 43200}]}"#;

fn short_url(u: &str) -> String {
    let host = u.split("//").nth(1).unwrap_or(u).split('/').next().unwrap_or(u);
    format!("{host}/…")
}
