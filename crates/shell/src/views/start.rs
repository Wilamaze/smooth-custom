//! Start and search are one panel: typing turns the first into the second.
use crate::state::*;
use crate::ui::*;
use smooth_core::color::Color;
use smooth_core::config::Design;
use smooth_core::i18n::tr;
use smooth_core::{rect, Rect};

const PAD: f32 = 18.0;
/// How many apps stand next to each other, and how high each of them is.
fn grid(st: &State) -> (usize, f32) {
    match st.design(&What::Start) {
        Design::List => (3, 44.0),
        Design::Compact => (8, 74.0),
        Design::Mosaic => (6, 88.0),
        _ => (6, 92.0),
    }
}
pub const ROWS: usize = 7;
const ROW: f32 = 50.0;
/// The card next to the results: its picture, names and button, and a line for everything else that can be done.
const CARD: f32 = 198.0;
const LINE: f32 = 34.0;
/// How much of the list is seen at once, and the strip with the letters beside it.
const VIEW: f32 = 470.0;
const RAIL: f32 = 24.0;
pub const NEW_FOLDER: &str = "New folder";

/// One line of the list, from the top down.
enum Line<'a> {
    Title(&'static str),
    Letter(char),
    /// Folders by number; the last place makes a new one.
    Folders(Vec<Option<usize>>),
    Recent(Vec<usize>),
    Apps(Vec<&'a str>),
    /// How many there are.
    Hidden(usize),
    Note(&'static str),
}
impl Line<'_> {
    fn height(&self, st: &State) -> f32 {
        match self {
            Line::Title(_) => 32.0,
            Line::Letter(_) => 30.0,
            Line::Folders(_) | Line::Apps(_) => grid(st).1,
            Line::Recent(_) => 48.0,
            Line::Hidden(_) => 46.0,
            Line::Note(_) => 56.0,
        }
    }
}

/// The heading an app is found under. Everything without a letter shares one, before all others.
fn letter_of(name: &str) -> char {
    let c = name.chars().find(|c| c.is_alphanumeric()).map_or('#', smooth_core::search::fold);
    if c.is_alphabetic() {
        c.to_uppercase().next().unwrap_or(c)
    } else {
        '#'
    }
}
/// Apps under their letters.
fn by_letter<'a>(st: &'a State, out: &mut Vec<Line<'a>>) {
    let mut v: Vec<(char, String, &str)> = st.apps.iter().filter(|a| !st.cfg.search.hidden.contains(&a.id)).map(|a| (letter_of(&a.name), a.name.to_lowercase(), a.id.as_str())).collect();
    v.sort_by(|a, b| (a.0 != '#', a.0, &a.1).cmp(&(b.0 != '#', b.0, &b.1)));
    for same in v.chunk_by(|a, b| a.0 == b.0) {
        out.push(Line::Letter(same[0].0));
        out.extend(same.chunks(grid(st).0).map(|r| Line::Apps(r.iter().map(|a| a.2).collect())));
    }
}
/// What is in a folder and still on this PC. The list of apps takes a moment after the start.
pub fn inside(st: &State, i: usize) -> Vec<&str> {
    let there = |id: &&str| st.apps.is_empty() || st.app(id).is_some();
    st.cfg.search.folders.get(i).map(|f| f.apps.iter().map(|a| a.as_str()).filter(there).collect()).unwrap_or_default()
}
fn lines(st: &State) -> Vec<Line<'_>> {
    let mut v = vec![];
    if let Some(i) = st.folder {
        if st.picking {
            by_letter(st, &mut v);
            return v;
        }
        let apps = inside(st, i);
        if apps.is_empty() {
            v.push(Line::Note("Nothing in here yet. Choose \u{201c}Add apps\u{201d} above."));
        }
        v.extend(apps.chunks(grid(st).0).map(|r| Line::Apps(r.to_vec())));
        return v;
    }
    v.push(Line::Title("Folders"));
    let all: Vec<Option<usize>> = (0..st.cfg.search.folders.len()).map(Some).chain([None]).collect();
    v.extend(all.chunks(grid(st).0).map(|r| Line::Folders(r.to_vec())));
    if recent(st) > 0 {
        v.push(Line::Title(tr("Recent")));
        v.extend((0..recent(st)).collect::<Vec<_>>().chunks(2).map(|r| Line::Recent(r.to_vec())));
    }
    if st.cfg.search.all_apps && !st.apps.is_empty() {
        v.push(Line::Title(tr("All apps")));
        by_letter(st, &mut v);
    }
    let hidden: Vec<&str> = st.cfg.search.hidden.iter().map(|a| a.as_str()).filter(|id| st.app(id).is_some()).collect();
    if !hidden.is_empty() {
        v.push(Line::Hidden(hidden.len()));
        if st.hidden_open {
            v.extend(hidden.chunks(grid(st).0).map(|r| Line::Apps(r.to_vec())));
        }
    }
    v
}
/// The letters in the list and where each begins.
pub fn letters(st: &State) -> Vec<(char, f32)> {
    let mut y = 0.0;
    let mut v = vec![];
    for l in lines(st) {
        if let Line::Letter(c) = l {
            v.push((c, y));
        }
        y += l.height(st);
    }
    v
}
fn searching(st: &State) -> bool {
    !st.draft(Field::Search).trim().is_empty()
}

pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    if searching(st) {
        let list = (st.results.len().min(ROWS) as f32 * ROW).max(CARD + 3.0 * LINE);
        // Enough for any of them, so that it stays as it is while going through the list.
        let list = st.results.iter().take(ROWS).map(|h| CARD + h.more.len() as f32 * LINE).fold(list, f32::max);
        return (800.0f32.min(ctx.w - 24.0), PAD + 48.0 + 12.0 + list + 12.0 + 20.0 + PAD);
    }
    // Always the same, so that going into a folder and back does not move anything.
    (660.0f32.min(ctx.w - 24.0), (PAD + 48.0 + 12.0 + VIEW + 10.0 + 40.0 + PAD).min(ctx.h - 24.0))
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(PAD, PAD);
    let top = a.cut_top(48.0);
    ui.field(top, Field::Search, tr("Search apps, files and the web"), Some(g::SEARCH), 15.0);
    a.cut_top(12.0);
    if searching(st) {
        return results(ui, a);
    }
    let mut foot = a.cut_bottom(40.0);
    a.cut_bottom(10.0);
    if let Some(i) = st.folder {
        folder_head(ui, a.cut_top(40.0), i);
        a.cut_top(6.0);
    }
    let all = letters(st);
    if all.len() > 1 {
        rail(ui, a.cut_right(RAIL), &all);
    }
    ui.out.body = Some((a, lines(st).iter().map(|l| l.height(st)).sum()));

    let me = foot.cut_left(260.0);
    let pic = rect(me.x, me.cy() - 15.0, 30.0, 30.0);
    let name = if st.user.is_empty() { &st.cfg.general.name } else { &st.user };
    match &st.face {
        Some(b) => ui.p.image(b, pic, 15.0, 1.0),
        None => {
            let initial: String = name.chars().next().unwrap_or('S').to_uppercase().collect();
            ui.p.fill(pic, 15.0, c.accent);
            ui.center(&initial, pic, 13.5, 600, c.on_accent);
        }
    }
    ui.text(name, rect(pic.right() + 10.0, me.y, me.w - 40.0, me.h), 13.0, 600, c.text);
    ui.spot(me.inset(-4.0, 1.0), tr("Account settings"), 16.0, Act::Url("ms-settings:yourinfo".into()));
    for (gl, l, act) in [
        // Behind a menu, so that no single click turns the computer off.
        (g::POWER, tr("Power"), Act::Open(What::Menu(Menu::Power))),
        (g::LOCK, tr("Lock"), Act::Session(Session::Lock)),
        (g::SETTINGS, tr("Windows settings"), Act::Url("ms-settings:".into())),
    ] {
        let b = foot.cut_right(40.0);
        ui.icon_button(b.center(36.0, 36.0), gl, l, act).tip = Some(l.into());
    }
    // An app on its way into a folder hangs on the pointer, and so does a folder on its way to another place.
    if let Some((id, x, y)) = &st.lift {
        let icon = |id: &str| st.icon(st.cfg.bar.icons.get(id).map_or(id, |s| s.as_str()));
        let draw = match folder_of(id) {
            Some(i) => Drawn::Folder(inside(st, i).into_iter().take(4).filter_map(icon).collect(), ui.small_round(44.0).min(13.0)),
            None => icon(id).map_or_else(|| Drawn::Letter(st.app_name(id)), |b| Drawn::Icon(b, 0.9)),
        };
        ui.out.sprites.push(Sprite { key: LIFT.into(), r: rect(x - 22.0, y - 22.0, 44.0, 44.0), draw, badge: None, magnify: false });
    }
}
pub const LIFT: &str = "lift";
/// What a folder is called while it is being dragged. No app is called like that.
const FOLDER: &str = "folder\u{1}";
pub fn folder_key(i: usize) -> String {
    format!("{FOLDER}{i}")
}
pub fn folder_of(key: &str) -> Option<usize> {
    key.strip_prefix(FOLDER)?.parse().ok()
}

/// The letters beside the list. The frame shows which one the list has got to, and glides along with it.
fn rail(ui: &mut Ui, r: Rect, all: &[(char, f32)]) {
    let c = ui.c;
    let line = (r.h / all.len() as f32).min(19.0);
    let mut a = r.center(r.w, line * all.len() as f32);
    for (i, (l, _)) in all.iter().enumerate() {
        let on = i == ui.st.letter.min(all.len() - 1);
        let q = a.cut_top(line);
        let mark = q.center(20.0, line.min(18.0));
        if on && ui.st.sliding {
            // Beside the finger, large enough to read while it moves.
            let b = rect(r.x - 66.0, (q.cy() - 26.0).clamp(r.y, (r.bottom() - 52.0).max(r.y)), 52.0, 52.0);
            ui.out.sprites.push(Sprite { key: "bubble".into(), r: b, draw: Drawn::Bubble(*l), badge: None, magnify: false });
        }
        if on {
            ui.out.ring = Some((mark, ui.lit_round(mark.h / 2.0)));
        }
        ui.center(&l.to_string(), q, (line * 0.62).min(11.0), 600, if on { c.accent } else { c.faint });
        ui.spot(q, &format!("Go to {l}"), mark.h / 2.0, Act::Letter(i)).role = Role::Radio(on);
    }
}
fn folder_head(ui: &mut Ui, mut r: Rect, i: usize) {
    let (st, c) = (ui.st, ui.c);
    ui.icon_button(r.cut_left(36.0).center(34.0, 34.0), g::BACK, "Back to all apps", Act::Folder(None));
    r.cut_left(8.0);
    ui.icon_button(r.cut_right(36.0).center(34.0, 34.0), g::MORE, "More", Act::Open(What::Menu(Menu::Folder(i))));
    r.cut_right(6.0);
    let (glyph, label, kind) = if st.picking { (g::CHECK, "Done", Kind::Primary) } else { (g::ADD, "Add apps", Kind::Normal) };
    ui.button(r.cut_right(116.0).center(116.0, 34.0), Some(glyph), label, kind, Act::FolderPick);
    r.cut_right(10.0);
    let q = r.center(r.w, 34.0);
    if st.field == Some(Field::Folder) {
        ui.p.fill(q, 12.0, c.raised);
    }
    let s = ui.spot(q, "Folder name", 12.0, Act::Field(Field::Folder));
    s.role = Role::Field;
    ui.edit(q.inset(10.0, 0.0), Field::Folder, "Folder name", 16.0);
}
fn recent(st: &State) -> usize {
    if st.cfg.search.recent {
        st.recent.len().min(6)
    } else {
        0
    }
}

fn picture(ui: &Ui, id: &str, r: Rect) {
    let key = ui.st.cfg.bar.icons.get(id).map_or(id, |s| s.as_str());
    ui.picture(&IconRef::App(key.into()), r);
}
/// Where an app has its picture and its name, and what is behind them.
struct Seat {
    q: Rect,
    pic: Rect,
    name: Rect,
    round: f32,
    beside: bool,
}
fn seat(ui: &Ui, r: Rect) -> Seat {
    let c = ui.c;
    let round = ui.round().min(16.0);
    match ui.d {
        Design::List => {
            let q = r.inset(2.0, 1.0);
            Seat { q, pic: rect(q.x + 8.0, q.cy() - 13.0, 26.0, 26.0), name: rect(q.x + 44.0, q.y, q.w - 50.0, q.h), round, beside: true }
        }
        Design::Mosaic => {
            let q = r.inset(2.0, 2.0);
            ui.p.fill(q, round, c.track);
            Seat { q, pic: rect(q.x + 10.0, q.y + 10.0, 32.0, 32.0), name: rect(q.x + 10.0, q.bottom() - 26.0, q.w - 14.0, 20.0), round, beside: true }
        }
        Design::Compact => {
            let q = r.inset(2.0, 2.0);
            Seat { q, pic: rect(q.cx() - 15.0, q.y + 9.0, 30.0, 30.0), name: rect(q.x + 2.0, q.bottom() - 24.0, q.w - 4.0, 18.0), round, beside: false }
        }
        Design::Bubble => {
            let q = r.inset(4.0, 3.0);
            ui.p.circle(q.cx(), q.y + 31.0, 28.0, c.card);
            Seat { q, pic: rect(q.cx() - 15.0, q.y + 16.0, 30.0, 30.0), name: rect(q.x + 5.0, q.bottom() - 25.0, q.w - 10.0, 20.0), round, beside: false }
        }
        d => {
            let q = r.inset(4.0, 3.0);
            if d == Design::Equalizer {
                ui.plate(q, round, c.card);
            }
            Seat { q, pic: rect(q.cx() - 20.0, q.y + 12.0, 40.0, 40.0), name: rect(q.x + 5.0, q.bottom() - 28.0, q.w - 10.0, 20.0), round, beside: false }
        }
    }
}
impl Seat {
    fn call(&self, ui: &Ui, name: &str, col: Color) {
        let size = if ui.d == Design::List { 13.0 } else if ui.d == Design::Compact { 11.0 } else { 12.0 };
        if self.beside { ui.text(name, self.name, size, 400, col) } else { ui.center(name, self.name, size, 400, col) }
    }
}
fn tile(ui: &mut Ui, r: Rect, id: &str) {
    let (st, c) = (ui.st, ui.c);
    let name = st.app_name(id);
    let s = seat(ui, r);
    let (q, round) = (s.q, s.round);
    if let (true, Some(i)) = (st.picking, st.folder) {
        let on = st.cfg.search.folders.get(i).is_some_and(|f| f.apps.iter().any(|a| a == id));
        if on {
            ui.p.fill(q, round, c.accent.alpha(0.16));
        }
        ui.spot(q, &name, round, Act::FolderPut(i, id.into(), !on)).role = Role::Toggle(on);
        picture(ui, id, s.pic);
        let b = rect(q.right() - 25.0, q.y + if ui.d == Design::List { 12.0 } else { 7.0 }, 18.0, 18.0);
        if on {
            ui.p.fill(b, 9.0, c.accent);
            ui.p.icon(g::CHECK, b, 10.0, c.on_accent);
        } else {
            ui.p.stroke(b, 9.0, 1.4, c.faint);
        }
    } else {
        let t = ui.spot(q, &name, round, Act::Launch(id.into()));
        t.alt = Act::Open(What::Menu(Menu::StartApp(id.into())));
        t.tile = Some(id.into());
        picture(ui, id, s.pic);
    }
    s.call(ui, &name, c.text);
}
/// A folder shows the first of what is in it.
fn folder(ui: &mut Ui, r: Rect, i: Option<usize>) {
    let (st, c) = (ui.st, ui.c);
    let s = seat(ui, r);
    let (q, round) = (s.q, s.round);
    let side = s.pic.w + if s.pic.w > 35.0 { 4.0 } else { 0.0 };
    let pic = rect(s.pic.cx() - side / 2.0, s.pic.cy() - side / 2.0, side, side);
    let corner = ui.small_round(side).min(13.0);
    let Some(f) = i.and_then(|i| st.cfg.search.folders.get(i)) else {
        ui.spot(q, NEW_FOLDER, round, Act::FolderNew(None));
        ui.p.stroke(pic, corner, 1.4, c.faint);
        ui.p.icon(g::ADD, pic, 15.0, c.dim);
        return s.call(ui, NEW_FOLDER, c.dim);
    };
    let t = ui.spot(q, &f.name, round, Act::Folder(i));
    let i = i.unwrap();
    t.alt = Act::Open(What::Menu(Menu::Folder(i)));
    t.tile = Some(folder_key(i));
    if st.lift.as_ref().is_some_and(|l| folder_of(&l.0) == Some(i)) {
        // It hangs on the pointer. Its place is kept.
        ui.p.stroke(pic, corner, 1.4, c.faint);
        return s.call(ui, &f.name, c.faint);
    }
    ui.p.fill(pic, corner, c.track);
    for (id, a) in inside(st, i).into_iter().zip(folder_places(pic)) {
        picture(ui, id, a);
    }
    s.call(ui, &f.name, c.text);
}

pub fn body(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area();
    // Room for the mark that shows how far it has been scrolled.
    a.cut_right(6.0);
    for l in lines(st) {
        let mut r = a.cut_top(l.height(st));
        match l {
            Line::Title(t) => ui.text(t, r.inset(6.0, 0.0), 13.0, 600, c.dim),
            Line::Letter(x) => {
                let x = x.to_string();
                let w = ui.p.measure(&x, 13.0, 600);
                match ui.d {
                    Design::Poster => ui.text(&x, r.inset(8.0, 0.0), 24.0, 700, c.accent),
                    Design::Bubble | Design::Gauges => {
                        let b = rect(r.x + 6.0, r.cy() - 11.0, 22.0, 22.0);
                        if ui.d == Design::Bubble {
                            ui.p.circle(b.cx(), b.cy(), 11.0, c.accent);
                        } else {
                            ui.p.arc(b.cx(), b.cy(), 10.0, 2.4, 0.625, 1.375, c.accent);
                        }
                        ui.center(&x, b, 11.5, 600, if ui.d == Design::Bubble { c.on_accent } else { c.text });
                    }
                    Design::Mosaic => {
                        let b = rect(r.x + 2.0, r.y + 3.0, r.w - 4.0, r.h - 6.0);
                        ui.p.fill(b, 0.0, c.well);
                        ui.text(&x, b.inset(10.0, 0.0), 13.0, 600, c.accent);
                    }
                    _ => {
                        ui.text(&x, r.inset(8.0, 0.0), 13.0, 600, c.text);
                        ui.p.fill(rect(r.x + 8.0 + w + 10.0, r.cy(), r.w - w - 26.0, 1.0), 0.0, c.line);
                    }
                }
            }
            Line::Folders(v) => {
                for (i, r) in v.into_iter().zip(r.columns(grid(st).0, 0.0)) {
                    folder(ui, r, i);
                }
            }
            Line::Apps(v) => {
                for (id, r) in v.into_iter().zip(r.columns(grid(st).0, 0.0)) {
                    tile(ui, r, id);
                }
            }
            Line::Recent(v) => {
                for (i, r) in v.into_iter().zip(r.columns(2, 6.0)) {
                    let Some((name, path)) = st.recent.get(i) else { continue };
                    let mut r = r.inset(2.0, 2.0);
                    ui.spot(r, name, 12.0, Act::Url(path.clone())).alt = Act::Open(What::Menu(Menu::File(path.clone())));
                    r.cut_left(8.0);
                    ui.picture(&IconRef::File(path.clone()), r.cut_left(28.0).center(26.0, 26.0));
                    r.cut_left(10.0);
                    ui.text(name, r, 12.5, 400, c.text);
                }
            }
            Line::Hidden(n) => {
                r = r.inset(2.0, 5.0);
                ui.p.fill(r, 12.0, c.card);
                ui.spot(r, "Hidden apps", 12.0, Act::HiddenOpen).role = Role::Toggle(st.hidden_open);
                let mut q = r.inset(12.0, 0.0);
                ui.p.icon(g::HIDE, q.cut_left(16.0), 14.0, c.dim);
                q.cut_left(10.0);
                ui.p.icon(if st.hidden_open { g::UP } else { g::DOWN }, q.cut_right(16.0), 11.0, c.dim);
                ui.right(&n.to_string(), q.cut_right(40.0).inset(8.0, 0.0), 12.0, 600, c.faint);
                ui.text("Hidden apps", q, 13.0, 600, c.dim);
            }
            Line::Note(t) => ui.center(t, r, 13.0, 400, c.faint),
        }
    }
}

/// The search on its own: a field like a line in the air, and below it what is found.
const FIELD: f32 = 60.0;
const HITS: usize = 7;
pub fn search_size(st: &State, ctx: Ctx) -> (f32, f32) {
    let n = st.results.len().min(HITS);
    let h = if !searching(st) { FIELD } else { FIELD + 6.0 + n.max(1) as f32 * ROW + 12.0 };
    (640.0f32.min(ctx.w - 24.0), h)
}
pub fn search(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area();
    let mut top = a.cut_top(FIELD).inset(12.0, 8.0);
    if !searching(st) {
        // What else is wanted in a hurry.
        let quick = [(g::CALC, "Calculator", What::Calc), (g::STASH, tr("Clipboard"), What::Clips), (g::EDIT, "Notes", What::Notes)];
        for (glyph, name, what) in quick.into_iter().rev() {
            let r = top.cut_right(42.0).center(36.0, 36.0);
            ui.p.fill(r, ui.small_round(36.0), c.track);
            ui.p.icon(glyph, r, 15.0, c.text);
            ui.spot(r, name, ui.small_round(36.0), Act::Open(what)).tip = Some(name.into());
        }
        top.cut_right(6.0);
    }
    ui.field(top, Field::Search, tr("Search apps, files and the web"), Some(g::SEARCH), 17.0);
    if !searching(st) {
        return;
    }
    a.cut_top(6.0);
    let a = a.inset(12.0, 0.0);
    if st.results.is_empty() {
        return ui.center(tr("Nothing found"), rect(a.x, a.y, a.w, ROW), 13.5, 400, c.dim);
    }
    hits(ui, a, HITS);
}
fn results(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let mut foot = a.cut_bottom(20.0);
    for (key, what) in [("Enter", tr("Open")), ("Ctrl + Enter", tr("As administrator")), ("↑ ↓", tr("Choose")), ("Esc", tr("Close"))] {
        let w = ui.p.measure(key, 11.0, 600) + 12.0;
        let k = foot.cut_left(w);
        ui.p.fill(k, 6.0, c.track);
        ui.center(key, k, 11.0, 600, c.dim);
        foot.cut_left(7.0);
        let w = ui.p.measure(what, 11.5, 400) + 18.0;
        ui.text(what, foot.cut_left(w), 11.5, 400, c.faint);
    }
    a.cut_bottom(12.0);
    let side = a.cut_right(a.w * 0.4);
    a.cut_right(14.0);
    if st.results.is_empty() {
        ui.empty(a, g::SEARCH, tr("Nothing found"), st.draft(Field::Search));
        return;
    }
    hits(ui, a, ROWS);
    let Some(h) = st.results.get(st.selected) else { return };
    details(ui, side, h);
}
/// The list, with the chosen one marked.
fn hits(ui: &mut Ui, mut a: Rect, most: usize) {
    let (st, c) = (ui.st, ui.c);
    for (i, h) in st.results.iter().take(most).enumerate() {
        let r = a.cut_top(ROW);
        let q = r.inset(0.0, 1.5);
        if i == st.selected {
            ui.out.ring = Some((q, ui.lit_round(13.0)));
        }
        let s = ui.spot(q, &format!("{}. {}", h.title, h.kind), 13.0, Act::Result(i));
        s.role = Role::Radio(i == st.selected);
        s.alt = match (&h.act, &h.icon) {
            (Act::Launch(id), _) => Act::Open(What::Menu(Menu::StartApp(id.clone()))),
            (_, IconRef::File(p)) => Act::Open(What::Menu(Menu::File(p.clone()))),
            _ => Act::None,
        };
        let mut r = q.inset(10.0, 0.0);
        ui.picture(&h.icon, r.cut_left(30.0).center(28.0, 28.0));
        r.cut_left(12.0);
        let w = ui.p.measure(h.kind, 11.5, 400) + 4.0;
        ui.right(h.kind, r.cut_right(w), 11.5, 400, c.faint);
        r.cut_right(8.0);
        if h.sub.is_empty() {
            ui.text(&h.title, r, 13.5, 600, c.text);
        } else {
            ui.text(&h.title, rect(r.x, r.y + 5.0, r.w, 20.0), 13.5, 600, c.text);
            ui.text(&h.sub, rect(r.x, r.y + 24.0, r.w, 17.0), 11.5, 400, c.dim);
        }
    }
}
/// More about the chosen one, and what can be done with it.
fn details(ui: &mut Ui, mut side: Rect, h: &Hit) {
    let (st, c) = (ui.st, ui.c);
    ui.card(side);
    side = side.inset(14.0, 16.0);
    let file = matches!(h.icon, IconRef::File(_));
    let pic = side.cut_top(if file { 76.0 } else { 62.0 });
    match &h.icon {
        IconRef::File(p) => ui.picture(&IconRef::File(format!("preview:{p}")), pic.center(110.0, 72.0)),
        i => ui.picture(i, pic.center(58.0, 58.0)),
    }
    side.cut_top(10.0);
    ui.center(&h.title, side.cut_top(24.0), 16.0, 600, c.text);
    ui.center(if h.sub.is_empty() { h.kind } else { &h.sub }, side.cut_top(20.0), 12.0, 400, c.dim);
    side.cut_top(12.0);
    ui.button(side.cut_top(36.0), None, tr("Open"), Kind::Primary, Act::Result(st.selected));
    for (gl, l, act) in &h.more {
        if side.h < LINE {
            break;
        }
        side.cut_top(2.0);
        let mut r = side.cut_top(32.0);
        let bad = *gl == g::DELETE;
        ui.spot(r, l, 10.0, act.clone());
        r.cut_left(10.0);
        ui.p.icon(*gl, r.cut_left(18.0), 14.0, if bad { c.bad } else { c.dim });
        r.cut_left(10.0);
        ui.text(l, r, 13.0, 400, if bad { c.bad } else { c.text });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn state() -> State {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        let names = ["7-Zip", "aimlabs", "Apple Music", "Bodycam", "\u{c9}clair", "Epic Games", "Zoom", "\u{417}\u{43c}\u{456}\u{44f}"];
        st.apps = names.iter().map(|n| smooth_platform::apps::App { id: n.to_lowercase(), name: n.to_string(), ..Default::default() }).collect();
        st
    }
    fn heads(st: &State) -> String {
        letters(st).iter().map(|l| l.0).collect()
    }
    #[test]
    fn apps_stand_under_their_letters() {
        let mut st = state();
        assert_eq!(heads(&st), "#ABEZ\u{417}");
        let v = letters(&st);
        assert!(v.windows(2).all(|w| w[1].1 - w[0].1 == 30.0 + 92.0));
        st.cfg.search.hide("zoom", true);
        assert_eq!(heads(&st), "#ABE\u{417}");
        // Hidden ones are under a heading of their own, and only once it is opened.
        let shown = |st: &State| lines(st).iter().filter(|l| matches!(l, Line::Apps(v) if v.contains(&"zoom"))).count();
        assert_eq!(shown(&st), 0);
        st.hidden_open = true;
        assert_eq!(shown(&st), 1);
        st.cfg.search.all_apps = false;
        assert_eq!(heads(&st), "");
    }
    #[test]
    fn a_folder_forgets_what_is_gone_only_once_the_apps_are_known() {
        let mut st = state();
        let i = st.cfg.search.new_folder("Games", vec!["bodycam".into(), "steam:9".into()]);
        assert_eq!(inside(&st, i), ["bodycam"]);
        st.apps.clear();
        assert_eq!(inside(&st, i).len(), 2);
        assert!(inside(&st, 7).is_empty());
    }
}
