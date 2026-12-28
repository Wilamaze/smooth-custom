//! Emoji, kaomoji and GIFs to choose from, for where the user was writing.
use crate::icons::GIF;
use crate::state::*;
use crate::ui::*;
use smooth_core::i18n::tr;
use smooth_core::{rect, Rect};

const PAD: f32 = 16.0;
const FIELD: f32 = 42.0;
const FOOT: f32 = 34.0;
const HEAD: f32 = 26.0;
/// How high a row of emoji is, and one of kaomoji.
const ROW: [f32; 2] = [42.0, 44.0];
const GAP: f32 = 8.0;

pub fn size(ctx: Ctx) -> (f32, f32) {
    (426.0f32.min(ctx.w - 24.0), 520.0f32.min(ctx.h - 24.0))
}

/// The signs of the groups: what was used last, and then theirs.
const SIGNS: [(char, &str); 9] = [
    (g::HISTORY, "Recent"),
    (g::SMILE, "Smileys"),
    (g::PERSON, "People"),
    (g::LEAF, "Animals and nature"),
    (g::FOOD, "Food and drink"),
    (g::PLANE, "Travel"),
    (g::GAME, "Activities"),
    (g::BOOK, "Objects"),
    (g::HEART, "Symbols"),
];

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let p = &st.picker;
    let mut a = ui.p.area().inset(PAD, PAD);
    let mut top = a.cut_top(FIELD);
    let b = top.cut_right(FIELD);
    top.cut_right(8.0);
    ui.p.fill(b, ui.small_round(b.h), c.well);
    ui.p.icon(g::STASH, b, 16.0, c.dim);
    let name = tr("Clipboard");
    ui.spot(b, name, 14.0, Act::Open(What::Clips)).tip = Some(name.into());
    // Nothing can be looked for before there is a key.
    let locked = p.tab == Shelf::Gifs && !st.has_gif_key();
    if locked {
        ui.field(top, Field::GifKey, "Paste your KLIPY key here", Some(g::KEY), 14.0);
    } else {
        // KLIPY asks for just these words.
        let words = ["Search emoji", "Search kaomoji", "Search KLIPY"][p.tab as usize];
        ui.field(top, Field::Emoji, words, Some(g::SEARCH), 15.0);
    }
    a.cut_top(10.0);
    let tabs: Vec<_> = [(Shelf::Emoji, "Emoji"), (Shelf::Faces, "Kaomoji"), (Shelf::Gifs, "GIFs")].iter().map(|(k, n)| (n.to_string(), *k == p.tab, Act::PickTab(*k))).collect();
    ui.segments(a.cut_top(34.0), &tabs);
    a.cut_top(GAP);
    if p.tab == Shelf::Emoji && st.draft(Field::Emoji).trim().is_empty() {
        groups(ui, a.cut_top(34.0));
        a.cut_top(6.0);
    }
    let mut foot = a.cut_bottom(FOOT);
    a.cut_bottom(GAP);
    foot.cut_top(4.0);
    if locked {
        return ask_for_key(ui, a);
    }
    footer(ui, foot);
    if p.found.is_empty() {
        let q = st.draft(Field::Emoji).trim();
        match (&p.failed, p.tab) {
            (Some(why), Shelf::Gifs) => {
                ui.empty(rect(a.x, a.y, a.w, a.h - 40.0), g::OFFLINE, "No GIFs right now", why);
                ui.button(rect(a.cx() - 70.0, a.cy() + 26.0, 140.0, 32.0), None, "Try again", Kind::Normal, Act::GifsAgain);
            }
            (None, Shelf::Gifs) if p.waiting => ui.center("Looking\u{2026}", a, 13.0, 400, c.faint),
            _ => ui.empty(a, g::SEARCH, tr("Nothing found"), q),
        }
        return;
    }
    ui.out.body = Some((a, height(st, a.w)));
}

fn groups(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let tone = a.cut_right(34.0);
    a.cut_right(6.0);
    let cells = a.columns(SIGNS.len(), 2.0);
    for (i, (r, (sign, name))) in cells.into_iter().zip(SIGNS).enumerate() {
        let r = r.center(r.w.min(38.0), 34.0);
        let on = st.picker.group == i;
        let q = ui.small_round(r.h);
        if on {
            ui.p.fill(r, q, c.track);
        }
        ui.p.icon(sign, r, 16.0, if on { c.accent } else { c.dim });
        let s = ui.spot(r, name, q, Act::PickGroup(i));
        s.role = Role::Radio(on);
        s.tip = Some(name.into());
    }
    let hand = smooth_core::emoji::all().iter().find(|e| e.name == "raised hand").map_or(String::new(), |e| e.toned(st.cfg.emoji.tone));
    ui.p.emoji(&hand, tone, 17.0, c.text);
    let q = ui.small_round(34.0);
    ui.spot(tone, "Skin tone", q, Act::PickTone).tip = Some("Skin tone".into());
}

fn footer(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let p = &st.picker;
    if p.tab == Shelf::Gifs {
        ui.text(if p.fetching { "Getting it\u{2026}" } else { "Powered by KLIPY" }, a.cut_left(a.w * 0.4), 12.0, 600, if p.fetching { c.accent } else { c.dim });
        return ui.right("Right-click copies the link", a, 11.5, 400, c.faint);
    }
    if !p.gathered.is_empty() {
        ui.button(a.cut_right(84.0), None, "Insert", Kind::Primary, Act::PickDone);
        a.cut_right(4.0);
        ui.icon_button(a.cut_right(30.0).center(30.0, 30.0), g::CLOSE, "Clear", Act::PickClear);
        a.cut_right(6.0);
        // The last ones matter most.
        let w = ui.p.measure(&p.gathered, 18.0, 400);
        ui.p.clip(a);
        ui.text(&p.gathered, rect(a.x - (w - a.w).max(0.0), a.y, w.max(a.w) + 4.0, a.h), 18.0, 400, c.text);
        return ui.p.unclip();
    }
    let hint = "Right-click for several";
    let w = ui.p.measure(hint, 11.5, 400) + 6.0;
    ui.right(hint, a.cut_right(w), 11.5, 400, c.faint);
    let Some(e) = p.found.get(p.selected).filter(|_| p.tab == Shelf::Emoji) else { return ui.text("Click one to insert it", a, 11.5, 400, c.faint) };
    ui.p.emoji(e, a.cut_left(30.0), 21.0, c.text);
    a.cut_left(6.0);
    let name = smooth_core::emoji::name(e);
    let name: String = name.chars().take(1).flat_map(char::to_uppercase).chain(name.chars().skip(1)).collect();
    ui.text(&name, a, 12.5, 400, c.dim);
}

/// GIFs come from a service that wants to know who asks.
fn ask_for_key(ui: &mut Ui, a: Rect) {
    let c = ui.c;
    let mut a = a.center(a.w - 24.0, 216.0);
    ui.p.icon(g::PICTURE, a.cut_top(30.0), 24.0, c.faint);
    a.cut_top(8.0);
    ui.center("GIFs come from KLIPY", a.cut_top(24.0), 15.0, 600, c.text);
    a.cut_top(4.0);
    let words = "KLIPY gives everybody a free key for that. Make one on its page, copy it, and paste it at the top. You need it only once.";
    let h = ui.p.height(words, 12.5, 400, a.w);
    ui.p.text(words, a.cut_top(h + 4.0), smooth_compose::TextStyle { size: 12.5, weight: 400, align: smooth_compose::Align::Center, color: c.dim, wrap: true });
    a.cut_top(14.0);
    let r = a.cut_top(34.0).center(252.0, 34.0).columns(2, 8.0);
    ui.button(r[0], Some(g::GLOBE), "Get a key", Kind::Primary, Act::Url("https://partner.klipy.com".into()));
    ui.button(r[1], None, "Save", Kind::Normal, Act::Submit(Field::GifKey));
}

/// Where each of the found ones is in the list, which is this wide.
fn places(st: &State, w: f32) -> Vec<Rect> {
    let p = &st.picker;
    let cols = p.cols();
    match p.tab {
        Shelf::Gifs => {
            // Room for the frame around the chosen one.
            let cell = (w - GAP - 4.0) / 2.0;
            let mut y = [2.0f32; 2];
            // In turns, so that they stay in the order they came in.
            p.gifs
                .iter()
                .enumerate()
                .map(|(i, f)| {
                    let h = (cell * f.ratio).round();
                    let r = rect(2.0 + (i % 2) as f32 * (cell + GAP), y[i % 2], cell, h);
                    y[i % 2] += h + GAP;
                    r
                })
                .collect()
        }
        t => {
            let row = ROW[t as usize];
            let head = if p.split > 0 { HEAD } else { 0.0 };
            let before = head + p.split.div_ceil(cols) as f32 * row;
            (0..p.found.len())
                .map(|i| {
                    let (i, y) = if i < p.split { (i, head) } else { (i - p.split, before + head) };
                    rect((i % cols) as f32 * w / cols as f32, y + (i / cols) as f32 * row, w / cols as f32, row)
                })
                .collect()
        }
    }
}
fn height(st: &State, w: f32) -> f32 {
    places(st, w).iter().map(|r| r.bottom()).fold(0.0, f32::max)
}

pub fn body(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let p = &st.picker;
    let a = ui.p.area();
    if p.split > 0 {
        ui.text("Recent", rect(a.x + 4.0, a.y, a.w, HEAD), 12.0, 600, c.faint);
        let y = p.split.div_ceil(p.cols()) as f32 * ROW[0] + HEAD;
        ui.text(SIGNS[1].1, rect(a.x + 4.0, a.y + y, a.w, HEAD), 12.0, 600, c.faint);
    }
    for (i, r) in places(st, a.w).into_iter().enumerate() {
        let r = rect(a.x + r.x, a.y + r.y, r.w, r.h);
        let (on, seen) = (i == p.selected, ui.p.sees(r));
        match p.tab {
            Shelf::Gifs => {
                let f = &p.gifs[i];
                let q = ui.lit_round(12.0);
                if seen {
                    ui.p.fill(r, q, c.track);
                    // The one that is pointed at moves.
                    match p.film.as_ref().filter(|m| m.url == f.small).map(Film::now).or_else(|| st.icon(&format!("{GIF}{}", f.small))) {
                        Some(b) => ui.p.image(&b, r, q, 1.0),
                        None => ui.p.icon(g::PICTURE, r, 18.0, c.faint),
                    }
                }
                if on {
                    ui.p.stroke(r.inset(-1.5, -1.5), q + 1.5, 2.0, c.accent);
                }
                let s = ui.spot(r, &f.name, q, Act::Pick(i));
                (s.alt, s.role, s.glow) = (Act::PickMore(i), Role::Radio(on), None);
            }
            t => {
                let (e, faces) = (&p.found[i], t == Shelf::Faces);
                let r = if faces { r.inset(3.0, 3.0) } else { r.center(r.w.min(40.0), 40.0) };
                let q = ui.small_round(r.h).min(14.0);
                if faces && seen {
                    ui.p.fill(r, q, c.card);
                }
                if on {
                    ui.out.ring = Some((r, q));
                }
                if seen && !faces {
                    ui.p.emoji(e, r, 23.0, c.text);
                } else if seen {
                    let size = 14.5;
                    let w = ui.p.measure(e, size, 400);
                    ui.center(e, r, if w > r.w - 10.0 { size * (r.w - 10.0) / w } else { size }, 400, c.text);
                }
                let label = if faces { e.as_str() } else { smooth_core::emoji::name(e) };
                let s = ui.spot(r, label, q, Act::Pick(i));
                (s.alt, s.role) = (Act::PickMore(i), Role::Radio(on));
            }
        }
    }
}
