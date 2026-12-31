//! The mail panel: what is in the inbox, one message, and an answer to it.
use crate::post::{Line, Sending};
use crate::state::*;
use crate::ui::*;
use smooth_core::config::{Island, MailButton};
use smooth_core::mail::Brief;
use smooth_core::mime::{host, Block};
use smooth_core::{rect, Rect};

const PAD: f32 = 16.0;
const ROW: f32 = 78.0;
const LOW: f32 = 56.0;
fn row(st: &State) -> f32 {
    if st.cfg.mail.compact { LOW } else { ROW }
}
const WIDE: f32 = 440.0;
/// Room for an answer.
const PAPER: f32 = 128.0;

pub fn size(ctx: Ctx) -> (f32, f32) {
    (WIDE, 620.0f32.min(ctx.h - 90.0))
}
/// Which page of it is shown.
pub fn page(st: &State) -> String {
    format!("{:?}", st.mail.open)
}

/// What a message is called.
pub fn subject(b: &Brief) -> &str {
    if b.subject.is_empty() { "No subject" } else { &b.subject }
}
fn when(st: &State, b: &Brief) -> String {
    super::home::ago(st, b.date)
}

pub fn draw(ui: &mut Ui) {
    let a = ui.p.area().inset(PAD, PAD);
    match ui.st.mail.open.and_then(|u| ui.st.mail.get(u)) {
        Some(b) => letter(ui, a, b),
        None => list(ui, a),
    }
}

fn list(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let m = &st.mail;
    let on = matches!(m.line, Line::Fine | Line::Down(_) | Line::Connecting);
    let mut h = a.cut_top(30.0);
    ui.icon_button(h.cut_right(30.0).center(30.0, 30.0), g::SETTINGS, "Mail settings", Act::Open(What::Settings(Page::Mail)));
    ui.icon_button(h.cut_right(32.0).center(30.0, 30.0), g::GLOBE, "Open Gmail in the browser", Act::MailBrowse(None)).tip = Some("Open Gmail in the browser".into());
    if on {
        ui.icon_button(h.cut_right(32.0).center(30.0, 30.0), g::REFRESH, "Refresh", if m.looking { Act::None } else { Act::MailLook }).tip = Some("Refresh".into());
    }
    if on && m.found.is_none() && m.list.iter().any(|b| !b.seen) {
        ui.icon_button(h.cut_right(32.0).center(30.0, 30.0), g::OPENED, "Mark all as read", Act::MailAll).tip = Some("Mark all as read".into());
    }
    let w = ui.p.measure("Mail", 15.0, 600) + 10.0;
    ui.text("Mail", h.cut_left(w), 15.0, 600, c.text);
    // How new all this is.
    let when = match (m.looking, m.looked) {
        (true, _) => "Checking\u{2026}".to_string(),
        (_, Some(t)) => format!("Updated {}", st.clock(smooth_core::date::minutes(smooth_platform::util::to_local(t)))),
        _ => String::new(),
    };
    let words = [if m.unread > 0 { format!("{} unread", count(m.unread, 9999)) } else { String::new() }, when].into_iter().filter(|w| !w.is_empty()).collect::<Vec<_>>().join("  \u{b7}  ");
    ui.text(&words, h, 12.0, 400, c.dim);
    a.cut_top(8.0);
    if on {
        let mut r = a.cut_top(36.0);
        a.cut_top(8.0);
        if m.found.is_none() {
            let set = |p: bool| Act::Set(std::rc::Rc::new(move |c| c.mail.primary = p));
            let p = st.cfg.mail.primary;
            ui.segments(r.cut_right(150.0), &[("Primary".into(), p, set(true)), ("All".into(), !p, set(false))]);
            r.cut_right(8.0);
            let only = st.cfg.mail.unread;
            ui.button(r.cut_right(76.0), None, "Unread", if only { Kind::Primary } else { Kind::Normal }, Act::Set(std::rc::Rc::new(|c| c.mail.unread ^= true))).role = Role::Toggle(only);
            r.cut_right(8.0);
        } else {
            ui.button(r.cut_right(74.0), None, "Clear", Kind::Normal, Act::MailUnfind);
            r.cut_right(8.0);
        }
        ui.field(r, Field::MailFind, "Search mail", Some(g::SEARCH), 13.0);
    }
    let again = |ui: &mut Ui, a: Rect, title: &str, sub: &str, label: &str| {
        let mut a = a.center(a.w, 150.0);
        ui.empty(a.cut_top(100.0), g::MAIL, title, sub);
        ui.button(a.cut_top(36.0).center(150.0, 36.0), None, label, Kind::Primary, Act::Open(What::Settings(Page::Mail)));
    };
    match &st.mail.line {
        Line::Off => return again(ui, a, "No mail account", "Add your Gmail account in the settings.", "Add account"),
        Line::Refused(_) => return again(ui, a, "Sign in again", "Google did not accept the saved app password.", "Open settings"),
        Line::Down(why) => {
            let r = a.cut_top(34.0);
            ui.card(r);
            let mut q = r.inset(12.0, 0.0);
            ui.p.icon(g::GLOBE, q.cut_left(16.0), 13.0, c.warn);
            q.cut_left(10.0);
            ui.text(&format!("Offline. {why}."), q, 12.5, 400, c.dim);
            a.cut_top(8.0);
        }
        Line::Connecting if st.mail.list.is_empty() => return ui.empty(a, g::MAIL, "Loading your inbox\u{2026}", ""),
        _ => {}
    }
    if let Some(f) = &m.found {
        match &f.done {
            None => return ui.empty(a, g::SEARCH, "Searching\u{2026}", ""),
            Some(Err(why)) => return ui.empty(a, g::SEARCH, "The search did not work", &format!("{why}.")),
            _ if f.list.is_empty() => return ui.empty(a, g::SEARCH, "No results", "Try other words. You can also type from:name or subject:word."),
            _ => {}
        }
        ui.out.body = Some((a, f.list.len() as f32 * row(st)));
        return;
    }
    if st.mail.list.is_empty() {
        if st.mail.line == Line::Fine {
            ui.empty(a, g::MAIL, "Your inbox is empty", "New mail appears here.");
        }
        return;
    }
    let n = m.shown(st.cfg.mail.unread).count();
    if n == 0 && !older(st) {
        return ui.empty(a, g::CHECK, "You\u{2019}re all caught up", "There is no unread mail.");
    }
    ui.out.body = Some((a, n as f32 * row(st) + if older(st) { MORE } else { 0.0 }));
}
/// The button for older ones, below all of them.
const MORE: f32 = 50.0;
fn older(st: &State) -> bool {
    st.mail.more && st.mail.list.len() < smooth_core::mail::UTMOST
}
/// Not more digits than there is room for.
pub fn count(n: usize, most: usize) -> String {
    if n > most { format!("{most}+") } else { n.to_string() }
}

pub fn body(ui: &mut Ui) {
    if let Some(b) = ui.st.mail.open.and_then(|u| ui.st.mail.get(u)) {
        return pages(ui, b);
    }
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area();
    let low = st.cfg.mail.compact;
    for b in st.mail.shown(st.cfg.mail.unread) {
        let r = a.cut_top(row(st)).inset(0.0, 3.0);
        ui.card(r);
        let s = ui.spot(r, &format!("{}{}. {}", if b.seen { "" } else { "Unread. " }, b.from.shown(), subject(b)), ui.round(), Act::MailOpen(Some(b.uid)));
        s.alt = Act::Open(What::Menu(Menu::Mail(b.uid)));
        let mut q = r.inset(0.0, 0.0);
        let side = ui.side(r.h, 12.0);
        q.cut_left(side - 12.0);
        let dot = q.cut_left(24.0);
        if !b.seen {
            ui.p.circle(dot.cx() + 1.0, r.y + if low { 16.0 } else { 19.0 }, 3.6, c.accent);
        }
        q.cut_right(side);
        let bold = if b.seen { 400 } else { 600 };
        let time = when(st, b);
        let w = ui.p.measure(&time, 11.5, 400) + 10.0;
        ui.right(&time, rect(q.right() - w, r.y + if low { 6.0 } else { 9.0 }, w, 20.0), 11.5, 400, c.faint);
        let star = if b.star { 20.0 } else { 0.0 };
        if b.star {
            ui.p.icon(g::STARRED, rect(q.right() - w - 14.0, r.y + if low { 6.0 } else { 9.0 }, 14.0, 20.0), 11.0, c.warn);
        }
        ui.text(b.from.shown(), rect(q.x, r.y + if low { 6.0 } else { 9.0 }, q.w - w - star - 4.0, 20.0), 13.5, bold, c.text);
        let buttons = &st.cfg.mail.buttons;
        let words = q.w - 30.0 * buttons.len() as f32 - if buttons.is_empty() { 0.0 } else { 4.0 };
        ui.text(subject(b), rect(q.x, r.y + if low { 25.0 } else { 28.0 }, words, 18.0), 12.5, bold, if low && b.seen { c.dim } else { c.text });
        if !low {
            ui.text(&b.preview, rect(q.x, r.y + 46.0, words, 18.0), 12.0, 400, c.dim);
        }
        let mut k = rect(q.x, r.y + if low { 21.0 } else { 34.0 }, q.w, 28.0);
        for x in buttons.iter().rev() {
            let r = k.cut_right(30.0).center(28.0, 28.0);
            let (glyph, name, act) = quick(b, *x);
            ui.p.icon(glyph, r, 13.0, if *x == MailButton::Star && b.star { c.warn } else { c.faint });
            ui.spot(r, name, 14.0, act).tip = Some(name.into());
        }
    }
    if st.mail.found.is_none() && older(st) {
        let r = a.cut_top(MORE);
        ui.button(rect(r.x, r.y + 6.0, r.w, 36.0), None, if st.mail.looking { "Loading\u{2026}" } else { "Load more" }, Kind::Normal, if st.mail.looking { Act::None } else { Act::MailMore });
    }
}

/// What a button on a message looks like and does.
pub fn quick(b: &Brief, x: MailButton) -> (char, &'static str, Act) {
    match x {
        MailButton::Archive => (g::ARCHIVE, "Archive", Act::MailAway(b.uid, false)),
        MailButton::Delete => (g::DELETE, "Delete", Act::MailAway(b.uid, true)),
        MailButton::Read if b.seen => (g::MAIL, "Mark as unread", Act::MailSeen(b.uid, false)),
        MailButton::Read => (g::OPENED, "Mark as read", Act::MailSeen(b.uid, true)),
        MailButton::Star if b.star => (g::STARRED, "Remove star", Act::MailStar(b.uid, false)),
        MailButton::Star => (g::STAR, "Add star", Act::MailStar(b.uid, true)),
    }
}

fn letter(ui: &mut Ui, mut a: Rect, b: &Brief) {
    let (st, c) = (ui.st, ui.c);
    let mut h = a.cut_top(30.0);
    ui.icon_button(h.cut_left(32.0).center(30.0, 30.0), g::BACK, "Back to the inbox", Act::MailOpen(None));
    let all = [MailButton::Delete, MailButton::Archive, MailButton::Star, MailButton::Read].map(|x| quick(b, x));
    for (glyph, name, act) in std::iter::once((g::GLOBE, "Open in the browser", Act::MailBrowse(Some(b.uid)))).chain(all) {
        ui.icon_button(h.cut_right(34.0).center(30.0, 30.0), glyph, name, act).tip = Some(name.into());
    }
    a.cut_top(8.0);
    let sending = st.mail.sending.as_ref().filter(|s| s.0 == b.uid).map(|s| &s.1);
    if st.mail.replying {
        let mut f = a.cut_bottom(PAPER + 54.0);
        a.cut_bottom(8.0);
        let going = sending == Some(&Sending::Going);
        let words = match sending {
            Some(Sending::Failed(why)) => why.clone(),
            _ => format!("To {}", b.answer.address),
        };
        let bad = matches!(sending, Some(Sending::Failed(_)));
        ui.paper(f.cut_top(PAPER), Field::Reply, "Write a reply", 13.5);
        f.cut_top(10.0);
        let mut f = f.cut_top(36.0);
        ui.button(f.cut_right(86.0), None, if going { "Sending\u{2026}" } else { "Send" }, if going || st.draft(Field::Reply).trim().is_empty() { Kind::Normal } else { Kind::Primary }, if going { Act::None } else { Act::MailOut });
        f.cut_right(8.0);
        ui.button(f.cut_right(80.0), None, "Cancel", Kind::Quiet, if going { Act::None } else { Act::MailReply(false) });
        f.cut_right(10.0);
        if bad {
            ui.para(&words, rect(f.x + 2.0, f.y, f.w - 2.0, f.h), 12.0, c.bad);
        } else {
            ui.text(&words, rect(f.x + 2.0, f.y, f.w - 2.0, f.h), 12.0, 400, c.dim);
        }
    } else {
        let mut f = a.cut_bottom(36.0);
        a.cut_bottom(8.0);
        ui.button(f.cut_left(110.0), Some(g::REPLY), "Reply", Kind::Normal, Act::MailReply(true));
        if sending == Some(&Sending::Sent) {
            f.cut_left(12.0);
            ui.p.icon(g::CHECK, f.cut_left(16.0), 13.0, c.good);
            f.cut_left(6.0);
            ui.text("Reply sent", f, 12.5, 400, c.dim);
        }
    }
    // How much there is: laid out without painting.
    let tall = lay(ui, b, rect(0.0, 0.0, a.w, 1e6), true);
    ui.out.body = Some((a, tall.max(a.h)));
}
fn pages(ui: &mut Ui, b: &Brief) {
    let a = ui.p.area();
    lay(ui, b, rect(a.x, a.y, a.w, 1e6), false);
}

/// The message from top to bottom. `dry`: only how high it is.
fn lay(ui: &mut Ui, b: &Brief, all: Rect, dry: bool) -> f32 {
    let (st, c) = (ui.st, ui.c);
    let mut a = all;
    let sh = ui.p.shared();
    let w = a.w - 8.0;
    let title = sh.measure(subject(b), 17.0, 600, Some(w)).1.ceil();
    let r = a.cut_top(title + 10.0);
    if !dry {
        ui.p.text(subject(b), rect(r.x + 2.0, r.y, w, title + 1.0), smooth_compose::TextStyle { size: 17.0, weight: 600, align: smooth_compose::Align::Left, color: c.text, wrap: true });
    }
    let r = a.cut_top(44.0);
    if !dry {
        let time = when(st, b);
        let k = ui.p.measure(&time, 12.0, 400) + 8.0;
        ui.right(&time, rect(r.right() - k - 6.0, r.y, k, 20.0), 12.0, 400, c.faint);
        ui.text(b.from.shown(), rect(r.x + 2.0, r.y, r.w - k - 16.0, 20.0), 13.5, 600, c.text);
        // Always with the address: the name can be anything.
        ui.text(&b.from.address, rect(r.x + 2.0, r.y + 19.0, r.w - 8.0, 18.0), 12.0, 400, c.dim);
        ui.p.fill(rect(r.x, r.bottom() - 1.0, r.w, 1.0), 0.0, c.line);
    }
    a.cut_top(12.0);
    match st.mail.content(b.uid) {
        None => {
            let r = a.cut_top(40.0);
            if !dry {
                ui.text("Loading\u{2026}", rect(r.x + 2.0, r.y, r.w, 20.0), 13.0, 400, c.dim);
            }
        }
        Some(Err(why)) => {
            let r = a.cut_top(90.0);
            if !dry {
                ui.para(&format!("The message could not be loaded. {why}."), rect(r.x + 2.0, r.y, w, 40.0), 13.0, c.dim);
                ui.button(rect(r.x + 2.0, r.y + 48.0, 100.0, 32.0), None, "Try again", Kind::Normal, Act::MailOpen(Some(b.uid)));
            }
        }
        Some(Ok(m)) => {
            if m.pictures {
                let r = a.cut_top(44.0);
                if !dry {
                    let r = rect(r.x, r.y, r.w - 2.0, 34.0);
                    ui.card(r);
                    let mut q = r.inset(ui.side(r.h, 12.0), 0.0);
                    ui.p.icon(g::PICTURE, q.cut_left(16.0), 13.0, c.dim);
                    q.cut_left(10.0);
                    ui.text("Pictures are blocked. Open in the browser to see them.", q, 12.0, 400, c.dim);
                    ui.spot(r, "Pictures are blocked. Open in the browser to see them.", ui.round(), Act::MailBrowse(Some(b.uid)));
                }
            }
            for x in &m.blocks {
                block(ui, &mut a, x, w, dry);
            }
            if m.blocks.is_empty() {
                let r = a.cut_top(30.0);
                if !dry {
                    ui.text("This message has no text.", rect(r.x + 2.0, r.y, w, 20.0), 13.0, 400, c.dim);
                }
            }
            if !m.files.is_empty() {
                a.cut_top(8.0);
                for f in &m.files {
                    let r = a.cut_top(42.0);
                    if !dry {
                        let r = rect(r.x, r.y, r.w - 2.0, 36.0);
                        ui.card(r);
                        let mut q = r.inset(ui.side(r.h, 12.0), 0.0);
                        ui.p.icon(g::FILE, q.cut_left(16.0), 13.0, c.dim);
                        q.cut_left(10.0);
                        ui.text(f, q, 12.5, 400, c.text);
                        let s = ui.spot(r, f, ui.round(), Act::MailBrowse(Some(b.uid)));
                        s.tip = Some("Open in the browser to download it".into());
                    }
                }
            }
        }
    }
    a.cut_top(12.0);
    all.h - a.h
}
fn block(ui: &mut Ui, a: &mut Rect, x: &Block, w: f32, dry: bool) {
    let c = ui.c;
    // A link on its own is a button in most messages.
    let alone = matches!(&x.links[..], [(name, _)] if *name == x.text);
    let h = ui.p.shared().measure(&x.text, 13.5, 400, Some(w)).1.ceil();
    let r = a.cut_top(h + 10.0);
    if !dry && ui.p.sees(r) {
        ui.para(&x.text, rect(r.x + 2.0, r.y, w, h), 13.5, if alone { c.accent } else { c.text });
    }
    let link = |ui: &mut Ui, r: Rect, name: &str, to: &str| {
        let s = ui.spot(r, name, 6.0, Act::Url(to.into()));
        // The name can say anything. This is where it goes.
        s.tip = Some(host(to).chars().take(60).collect());
    };
    if alone {
        if !dry {
            let k = ui.p.measure(&x.text, 13.5, 400).min(w);
            link(ui, rect(r.x - 2.0, r.y - 2.0, k + 8.0, h + 4.0), &x.text, &x.links[0].1);
        }
        return;
    }
    for (name, to) in x.links.iter().take(6) {
        let r = a.cut_top(24.0);
        if !dry {
            ui.p.icon(g::LINK, rect(r.x + 4.0, r.y, 14.0, 20.0), 11.0, c.dim);
            let there = host(to);
            let words = if name.contains(there) { there.to_string() } else { format!("{name}  \u{b7}  {there}") };
            let k = ui.p.measure(&words, 12.5, 400).min(w - 26.0);
            ui.text(&words, rect(r.x + 24.0, r.y, w - 24.0, 20.0), 12.5, 400, c.accent);
            link(ui, rect(r.x, r.y - 1.0, k + 32.0, 22.0), name, to);
        }
    }
    if !x.links.is_empty() {
        a.cut_top(6.0);
    }
}

/// Whether there is a panel for it, and its button on the bar.
pub fn there(st: &State) -> bool {
    st.mail.line != Line::Off && !st.cfg.mail.address.is_empty()
}
pub const PANEL: What = What::Widget(Island::Mail);
