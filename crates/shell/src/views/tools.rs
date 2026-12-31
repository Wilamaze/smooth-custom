//! The calculator, the notes and the spaces.
use crate::state::*;
use crate::ui::*;
use smooth_core::config::Design;
use smooth_core::i18n::tr;
use smooth_core::notes::{Kind as Sort, Line, Note};
use smooth_core::spaces::MOST;
use smooth_core::{rect, Rect};

const PAD: f32 = 16.0;
const KEY: f32 = 50.0;
const TAPE: usize = 3;
/// A note in the list, and a space.
const ROW: f32 = 56.0;

pub fn size(st: &State, ctx: Ctx, w: &What) -> (f32, f32) {
    let max = ctx.h - 24.0;
    match w {
        What::Calc => (320.0, 2.0 * PAD + 34.0 + TAPE as f32 * 22.0 + 6.0 + 62.0 + 10.0 + 5.0 * KEY + 4.0 * 7.0),
        What::Notes => (440.0, 560.0f32.min(max)),
        _ => {
            let n = st.spaces.len();
            (440.0, (2.0 * PAD + 34.0 + 8.0 + if st.last.is_some() { ROW + 8.0 } else { 0.0 } + if n == 0 { 130.0 } else { n as f32 * ROW } + 10.0 + 40.0 + 10.0 + 36.0).min(max))
        }
    }
}

fn title(ui: &mut Ui, a: &mut Rect, name: &str) -> Rect {
    let mut h = a.cut_top(34.0);
    ui.icon_button(h.cut_right(32.0).center(30.0, 30.0), g::CLOSE, tr("Close"), Act::Close);
    let w = ui.p.measure(name, 17.0, 600) + 8.0;
    ui.text(name, h.cut_left(w.min(h.w)), 17.0, 600, ui.c.text);
    h
}

pub fn draw(ui: &mut Ui, w: &What) {
    let a = ui.p.area().inset(PAD, PAD);
    match w {
        What::Calc => calc(ui, a),
        What::Notes => match ui.st.open_note() {
            Some(n) => note(ui, a, n),
            None => notes(ui, a),
        },
        _ => spaces(ui, a),
    }
}

/// What the text in the calculator comes to, once it is more than a number.
pub fn result(st: &State) -> Option<String> {
    let t = st.draft(Field::Calc);
    let v = smooth_core::calc::eval(t, smooth_platform::util::decimal_comma())?;
    let s = smooth_core::calc::show(v);
    (s != t.trim()).then_some(s)
}
fn calc(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    title(ui, &mut a, "Calculator");
    let tape = a.cut_top(TAPE as f32 * 22.0);
    let from = st.tape.len().saturating_sub(TAPE);
    for (i, (sum, is)) in st.tape[from..].iter().enumerate() {
        let r = rect(tape.x, tape.bottom() - (st.tape.len() - from - i) as f32 * 22.0, tape.w, 22.0);
        let w = ui.p.measure(is, 13.0, 600) + 8.0;
        ui.spot(r, &format!("{sum} = {is}"), 7.0, Act::CalcUse(from + i));
        let mut q = r.inset(4.0, 0.0);
        ui.right(is, q.cut_right(w), 13.0, 600, c.dim);
        ui.text(sum, q, 12.0, 400, c.faint);
    }
    a.cut_top(6.0);
    let mut r = a.cut_top(62.0);
    a.cut_top(10.0);
    ui.plate(r, ui.round(), c.well);
    let is = result(st);
    ui.right(is.as_deref().unwrap_or(""), rect(r.x + 14.0, r.y + 38.0, r.w - 28.0, 18.0), 13.0, 400, c.accent);
    let s = ui.spot(r, "Calculator", 14.0, Act::Field(Field::Calc));
    s.role = Role::Field;
    s.glow = None;
    r = rect(r.x + 14.0, r.y + 4.0, r.w - 28.0, 34.0);
    // The end of it is at the right, where the next key goes.
    let w = ui.p.measure(st.draft(Field::Calc), 24.0, 400).min(r.w - 4.0);
    ui.edit(if w > 1.0 { rect(r.right() - w - 4.0, r.y, w + 4.0, r.h) } else { rect(r.right() - 16.0, r.y, 16.0, r.h) }, Field::Calc, "0", 24.0);
    for row in [["C", "(", ")", "÷"], ["7", "8", "9", "×"], ["4", "5", "6", "−"], ["1", "2", "3", "+"], ["0", ".", "%", "="]] {
        for (r, k) in a.cut_top(KEY).columns(4, 7.0).into_iter().zip(row) {
            let op = "÷×−+".contains(k);
            let q = if matches!(ui.d, Design::Gauges | Design::Bubble) { KEY / 2.0 } else { ui.round().min(16.0) };
            let (bg, ink) = match k {
                "=" => (c.accent, c.on_accent),
                _ if op => (c.track, c.accent),
                "C" | "(" | ")" | "%" => (c.track, c.text),
                _ => (c.card, c.text),
            };
            ui.plate(r, q, bg);
            ui.center(k, r, if op || k == "=" { 20.0 } else { 17.0 }, 600, ink);
            ui.spot(r, k, q, Act::Calc(k.chars().next().unwrap_or(' ')));
        }
        a.cut_top(7.0);
    }
}

/// The notes to list: those of the notebook, with all the words that are looked for.
fn listed(st: &State) -> Vec<&Note> {
    let words: Vec<String> = st.draft(Field::NoteFind).to_lowercase().split_whitespace().map(str::to_string).collect();
    st.notes_kept.iter().filter(|n| (st.book.is_none() || !words.is_empty() || st.book.as_deref() == Some(&n.book)) && n.has(&words)).collect()
}
fn notes(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let mut h = title(ui, &mut a, "Notes");
    ui.button(h.cut_right(92.0).center(88.0, 30.0), Some(g::ADD), "New", Kind::Primary, Act::NoteNew);
    a.cut_top(8.0);
    ui.field(a.cut_top(36.0), Field::NoteFind, "Search every note", Some(g::SEARCH), 13.0);
    a.cut_top(8.0);
    // Notebooks, as many as there is room for.
    let mut r = a.cut_top(30.0);
    a.cut_top(8.0);
    let add = r.cut_right(118.0);
    r.cut_right(6.0);
    let books = st.books();
    for (name, book) in [("All".to_string(), None)].into_iter().chain(books.iter().map(|b| (b.clone(), Some(b.clone())))) {
        let w = (ui.p.measure(&name, 12.5, 600) + 24.0).min(120.0);
        if w > r.w {
            break;
        }
        let b = r.cut_left(w);
        r.cut_left(6.0);
        let on = st.book == book;
        ui.plate(b, ui.small_round(b.h).min(11.0), if on { c.raised } else { c.card });
        ui.center(&name, b.inset(8.0, 0.0), 12.5, if on { 600 } else { 400 }, if on { c.text } else { c.dim });
        ui.spot(b, &name, 11.0, Act::Book(book)).role = Role::Radio(on);
    }
    ui.field(add, Field::Book, "New notebook", None, 12.0);
    let mut foot = a.cut_bottom(32.0);
    a.cut_bottom(8.0);
    ui.button(foot.cut_right(120.0), Some(g::FOLDER), "Open folder", Kind::Quiet, Act::NotesFolder);
    ui.text("Plain text files on this PC", foot, 12.0, 400, c.faint);
    let n = listed(st).len();
    if n == 0 {
        let find = !st.draft(Field::NoteFind).trim().is_empty();
        return ui.empty(a, g::EDIT, if find { tr("Nothing found") } else { "No notes yet" }, if find { "" } else { "Create your first note" });
    }
    ui.out.body = Some((a, n as f32 * ROW));
}
fn when(st: &State, utc: i64) -> String {
    super::home::ago(st, utc)
}

/// A note that is open: where it can be moved to, and its lines.
fn note(ui: &mut Ui, mut a: Rect, n: &Note) {
    let c = ui.c;
    let mut h = a.cut_top(34.0);
    ui.icon_button(h.cut_left(32.0).center(30.0, 30.0), g::BACK, tr("Back"), Act::NoteShow(None));
    ui.icon_button(h.cut_right(32.0).center(30.0, 30.0), g::CLOSE, tr("Close"), Act::Close);
    ui.icon_button(h.cut_right(32.0).center(30.0, 30.0), g::DELETE, tr("Delete"), Act::NoteDelete);
    ui.icon_button(h.cut_right(32.0).center(30.0, 30.0), g::COPY, tr("Copy"), Act::Copy(n.text()));
    let book = if n.book.is_empty() { "No notebook" } else { &n.book };
    let w = (ui.p.measure(book, 12.5, 400) + 40.0).min(h.w - 70.0);
    let b = h.cut_left(w).center(w, 28.0);
    ui.p.icon(g::FOLDER, rect(b.x + 6.0, b.y, 16.0, b.h), 12.0, c.dim);
    ui.text(book, rect(b.x + 28.0, b.y, b.w - 32.0, b.h), 12.5, 400, c.dim);
    let s = ui.spot(b, book, 9.0, Act::NoteShift);
    s.tip = Some("Move to the next notebook".into());
    ui.right("Saved", h.inset(6.0, 0.0), 11.5, 400, c.faint);
    a.cut_top(8.0);
    let foot = a.cut_bottom(36.0);
    a.cut_bottom(8.0);
    for (r, (glyph, name, kind)) in foot.columns(4, 8.0).into_iter().zip([(g::TODO, "Checklist", Sort::Todo(false)), (g::MORE, "Points", Sort::Point), (g::TEXT, "Heading", Sort::Head), (g::EDIT, "Text", Sort::Text)]) {
        let on = ui.st.note_line > 0 && n.lines.get(ui.st.note_line - 1).is_some_and(|l| std::mem::discriminant(&l.kind) == std::mem::discriminant(&kind));
        ui.button(r, Some(glyph), name, if on { Kind::Normal } else { Kind::Quiet }, Act::NoteKind(kind));
    }
    let w = a.w;
    let tall: f32 = TITLE + n.lines.iter().map(|l| line_height(ui, l, w)).sum::<f32>() + 60.0;
    ui.out.body = Some((a, tall.max(a.h)));
}
const TITLE: f32 = 42.0;
fn style(k: Sort) -> (f32, u16, f32) {
    match k {
        Sort::Head => (16.0, 600, 0.0),
        Sort::Todo(_) => (14.0, 400, 28.0),
        Sort::Point => (14.0, 400, 18.0),
        Sort::Text => (14.0, 400, 0.0),
    }
}
fn line_height(ui: &Ui, l: &Line, w: f32) -> f32 {
    let (size, _, left) = style(l.kind);
    ui.p.height(if l.text.is_empty() { "x" } else { &l.text }, size, 400, w - left - 8.0).max(18.0) + if l.kind == Sort::Head { 14.0 } else { 9.0 }
}
fn lines(ui: &mut Ui, n: &Note) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area();
    let on = |i: usize| st.field == Some(Field::Line) && st.note_line == i;
    let r = a.cut_top(TITLE);
    if on(0) {
        ui.edit(rect(r.x + 4.0, r.y, r.w - 8.0, 36.0), Field::Line, "Title", 21.0);
    } else {
        let empty = n.title.is_empty();
        ui.text(if empty { "Title" } else { &n.title }, rect(r.x + 4.0, r.y, r.w - 8.0, 36.0), 21.0, 600, if empty { c.faint } else { c.text });
        let s = ui.spot(r, "Title", 0.0, Act::NoteLine(0));
        (s.role, s.glow) = (Role::Field, None);
    }
    for (i, l) in n.lines.iter().enumerate() {
        let r = a.cut_top(line_height(ui, l, a.w));
        let (size, weight, left) = style(l.kind);
        let mut q = rect(r.x + 4.0, r.y, r.w - 8.0, r.h);
        let done = l.kind == Sort::Todo(true);
        match l.kind {
            Sort::Todo(_) => {
                let (x, y) = (q.x + 9.0, r.y + 13.0);
                if done {
                    ui.p.circle(x, y, 9.0, c.good);
                    ui.p.icon(g::CHECK, rect(x - 8.0, y - 8.0, 16.0, 16.0), 10.0, ui.on_text());
                } else {
                    ui.p.ring(x, y, 8.2, 1.6, 1.0, c.dim, c.dim);
                }
            }
            Sort::Point => ui.p.circle(q.x + 6.0, r.y + 14.0, 2.4, c.dim),
            _ => {}
        }
        q.cut_left(left);
        if on(i + 1) {
            let hint = if n.lines.len() == 1 { "Write here. Begin with [] for a checklist, - for points, # for a heading" } else { "" };
            ui.edit(rect(q.x, r.y, q.w, 27.0), Field::Line, hint, size);
        } else {
            let y = if l.kind == Sort::Head { 8.0 } else { 4.0 };
            let color = if done { c.faint } else { c.text };
            ui.p.text(&l.text, rect(q.x, r.y + y, q.w, r.h), smooth_compose::TextStyle { size, weight, align: smooth_compose::Align::Left, color, wrap: true });
            let s = ui.spot(r, if l.text.is_empty() { "Empty line" } else { &l.text }, 0.0, Act::NoteLine(i + 1));
            (s.role, s.glow) = (Role::Field, None);
        }
        // Above the line, so that a click there ticks it off and does not begin to write.
        if matches!(l.kind, Sort::Todo(_)) {
            ui.spot(rect(r.x, r.y, 28.0, 27.0), &l.text, 13.0, Act::NoteTick(i)).role = Role::Toggle(done);
        }
    }
    if a.h > 0.0 {
        let s = ui.spot(a, "Continue writing", 0.0, Act::NoteLine(usize::MAX));
        s.glow = None;
    }
}

fn spaces(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    title(ui, &mut a, "Spaces");
    a.cut_top(8.0);
    let row = |ui: &mut Ui, r: Rect, name: &str, sub: &str, apps: &[&str], keys: &str, at: usize| {
        let r = r.inset(0.0, 3.0);
        ui.card(r);
        ui.spot(r, &format!("{name}. {sub}"), ui.round(), Act::SpaceOpen(at));
        let mut q = r.inset(ui.side(r.h, 12.0), 0.0);
        if at != usize::MAX {
            ui.icon_button(q.cut_right(28.0).center(28.0, 28.0), g::DELETE, tr("Delete"), Act::SpaceDelete(at));
            let some = !ui.st.spaces[at].sites.is_empty();
            let b = q.cut_right(30.0).center(28.0, 28.0);
            ui.p.icon(g::LINK, b, 14.0, if some { ui.c.accent } else { ui.c.faint });
            ui.spot(b, "Websites", 14.0, Act::Sites(Some(at))).tip = Some("Websites that open with it".into());
            let on = ui.st.spaces[at].quiet;
            let b = q.cut_right(30.0).center(28.0, 28.0);
            ui.p.icon(g::MOON, b, 14.0, if on { ui.c.accent } else { ui.c.faint });
            let s = ui.spot(b, "Do not disturb", 14.0, Act::SpaceQuiet(at));
            (s.role, s.tip) = (Role::Toggle(on), Some("Silences notifications in this space".into()));
        }
        let w = ui.p.measure(keys, 11.0, 600) + 14.0;
        let k = q.cut_right(w).center(w, 22.0);
        ui.p.fill(k, 7.0, ui.c.track);
        ui.center(keys, k, 11.0, 600, ui.c.dim);
        q.cut_right(8.0);
        for id in apps.iter().take(5).rev() {
            ui.picture(&IconRef::App(id.to_string()), q.cut_right(24.0).center(20.0, 20.0));
        }
        q.cut_right(6.0);
        ui.text(name, rect(q.x, r.y + 6.0, q.w, 20.0), 13.5, 600, ui.c.text);
        ui.text(sub, rect(q.x, r.y + 25.0, q.w, 16.0), 11.5, 400, ui.c.dim);
    };
    let windows = |n: usize| if n == 1 { "1 window".to_string() } else { format!("{n} windows") };
    if let Some((i, s)) = st.sites.and_then(|i| Some((i, st.spaces.get(i)?))) {
        row(ui, a.cut_top(ROW), &s.name, &windows(s.seats.len()), &s.apps(), &format!("Win Alt {}", i + 1), i);
        a.cut_top(10.0);
        let mut head = a.cut_top(30.0);
        ui.icon_button(head.cut_left(30.0).center(28.0, 28.0), g::BACK, tr("Back"), Act::Sites(None));
        head.cut_left(6.0);
        ui.text("Websites that open with it", head, 13.5, 600, c.text);
        a.cut_top(6.0);
        let mut add = a.cut_bottom(40.0);
        a.cut_bottom(8.0);
        ui.button(add.cut_right(80.0).center(80.0, 36.0), None, "Add", Kind::Primary, Act::Submit(Field::Site));
        add.cut_right(8.0);
        ui.field(add.center(add.w, 36.0), Field::Site, "Add a website, like youtube.com", Some(g::LINK), 13.0);
        if s.sites.is_empty() {
            return ui.empty(a, g::GLOBE, "No websites yet", "Websites open in your browser along with this space.");
        }
        let line = (a.h / s.sites.len() as f32).min(40.0);
        for (k, url) in s.sites.iter().enumerate() {
            let r = a.cut_top(line).inset(0.0, 1.5);
            ui.card(r);
            let mut q = r.inset(12.0, 0.0);
            ui.icon_button(q.cut_right(26.0).center(26.0, 26.0f32.min(line)), g::CLOSE, tr("Remove"), Act::SiteDelete(k));
            ui.p.icon(g::GLOBE, q.cut_left(16.0), 13.0, c.dim);
            q.cut_left(10.0);
            ui.text(smooth_core::spaces::site_name(url), q, 13.0, 400, c.text);
        }
        return;
    }
    if let Some(s) = &st.last {
        row(ui, a.cut_top(ROW), "Last time", &windows(s.seats.len()), &s.apps(), "Win Alt 0", usize::MAX);
        a.cut_top(8.0);
    }
    let foot = a.cut_bottom(36.0);
    a.cut_bottom(10.0);
    let mut save = a.cut_bottom(40.0);
    a.cut_bottom(10.0);
    let [t1, t2] = foot.columns(2, 8.0)[..] else { return };
    ui.button(t1, Some(g::WINDOW), "Tile windows", Kind::Normal, Act::Tile).tip = Some("Select again to change the layout".into());
    ui.text("Win Alt T, press again to change the layout", t2.inset(4.0, 0.0), 11.5, 400, c.faint);
    if st.spaces.len() < MOST {
        ui.button(save.cut_right(96.0).center(96.0, 36.0), None, "Save", Kind::Primary, Act::Submit(Field::Space));
        save.cut_right(8.0);
        ui.field(save.center(save.w, 36.0), Field::Space, "Save what is open now as\u{2026}", Some(g::ADD), 13.0);
    }
    if st.spaces.is_empty() {
        return ui.empty(a, g::WINDOW, "No spaces yet", "Arrange your windows, then save them as a space.");
    }
    for (i, s) in st.spaces.iter().enumerate() {
        if a.h < ROW - 4.0 {
            break;
        }
        let sub = match s.sites.len() {
            0 => windows(s.seats.len()),
            1 => format!("{}, 1 website", windows(s.seats.len())),
            n => format!("{}, {n} websites", windows(s.seats.len())),
        };
        row(ui, a.cut_top(ROW), &s.name, &sub, &s.apps(), &format!("Win Alt {}", i + 1), i);
    }
}

pub fn body(ui: &mut Ui, w: &What) {
    let (st, c) = (ui.st, ui.c);
    if *w != What::Notes {
        return;
    }
    if let Some(n) = st.open_note() {
        return lines(ui, n);
    }
    let mut a = ui.p.area();
    for n in listed(st) {
        let r = a.cut_top(ROW).inset(0.0, 3.0);
        ui.card(r);
        let name = if n.title.trim().is_empty() { "Untitled" } else { &n.title };
        ui.spot(r, name, ui.round(), Act::NoteShow(Some(n.id.clone())));
        let mut q = r.inset(ui.side(r.h, 14.0), 0.0);
        let side = q.cut_right(74.0);
        ui.right(&when(st, n.changed), rect(side.x, r.y + 6.0, side.w, 18.0), 11.5, 400, c.faint);
        let (done, all) = n.done();
        if all > 0 {
            let x = side.right() - 7.0;
            ui.p.ring(x, r.y + 34.0, 5.5, 2.4, done as f32 / all as f32, c.good, c.track);
            ui.right(&format!("{done}/{all}"), rect(side.x, r.y + 25.0, side.w - 19.0, 18.0), 11.5, 400, c.dim);
        }
        ui.text(name, rect(q.x, r.y + 6.0, q.w, 20.0), 13.5, 600, c.text);
        let glance = if n.book.is_empty() || st.book.is_some() { n.glance().to_string() } else { format!("{} \u{b7} {}", n.book, n.glance()) };
        ui.text(&glance, rect(q.x, r.y + 25.0, q.w, 17.0), 12.0, 400, c.dim);
    }
}
