//! The iPhone panel: how it is connected, its notifications, recent chats and a keypad.
use crate::phone::{from, PhoneTab, Told};
use crate::state::*;
use crate::ui::*;
use smooth_compose::painter::Shared;
use smooth_core::config::Island;
use smooth_core::{rect, Rect};
use smooth_platform::notify::Note;

const PAD: f32 = 16.0;
const WIDE: f32 = 400.0;
const ROW: f32 = 62.0;
const FIELD: f32 = 36.0;
pub const PANEL: What = What::Widget(Island::Phone);
pub const STORE: &str = "ms-windows-store://pdp/?ProductId=9NMPJ99VJBWV";

pub fn size(ctx: Ctx) -> (f32, f32) {
    (WIDE, 580.0f32.min(ctx.h - 90.0))
}
/// Whether there is a panel for it, and its button on the bar.
pub fn there(st: &State) -> bool {
    st.cfg.phone.on
}
/// Which page of it is shown.
pub fn page(st: &State) -> String {
    let p = &st.phone;
    format!("{:?}{:?}", p.tab, p.chat.as_ref().map(|c| &c.0))
}

/// How it is with the phone, in words, and whether that is well.
pub fn status(st: &State) -> (String, bool) {
    if st.net.bluetooth == Some(false) {
        return ("Bluetooth is off".into(), false);
    }
    if !st.phone.state.running {
        return ("Phone Link is not running".into(), false);
    }
    match st.iphone() {
        None => ("iPhone not found".into(), false),
        Some(d) if !d.connected => ("Not connected".into(), false),
        Some(d) => (d.battery.map_or("Connected".into(), |b| format!("Connected  \u{b7}  {b}%")), true),
    }
}
fn tabs(st: &State) -> Vec<(PhoneTab, &'static str)> {
    let c = &st.cfg.phone;
    [(PhoneTab::Notes, "Notifications", true), (PhoneTab::Chats, "Messages", c.chats), (PhoneTab::Dial, "Call", c.dial)].into_iter().filter(|t| t.2).map(|t| (t.0, t.1)).collect()
}
/// The page that is shown. One that was switched off is not.
fn tab(st: &State) -> PhoneTab {
    tabs(st).into_iter().map(|t| t.0).find(|t| *t == st.phone.tab).unwrap_or_default()
}

/// Where one writes when nothing else is chosen.
pub fn home_field(st: &State) -> Option<Field> {
    match tab(st) {
        PhoneTab::Dial => Some(Field::PhoneNumber),
        PhoneTab::Chats if st.phone.chat.is_some() => Some(Field::PhoneReply),
        PhoneTab::Notes if st.phone.answer.is_some() => Some(Field::PhoneReply),
        _ => None,
    }
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(PAD, PAD);
    let mut h = a.cut_top(36.0);
    ui.icon_button(h.cut_right(30.0).center(30.0, 30.0), g::SETTINGS, "iPhone settings", Act::Open(What::Settings(Page::Phone)));
    ui.icon_button(h.cut_right(32.0).center(30.0, 30.0), g::WINDOW, "Open Phone Link", Act::PhoneShow).tip = Some("Open Phone Link".into());
    if let Some(p) = st.phone.photos.as_ref().filter(|_| st.cfg.phone.photos) {
        ui.icon_button(h.cut_right(32.0).center(30.0, 30.0), g::PICTURE, "Recent photos", Act::Open(What::Files(p.clone()))).tip = Some("Recent photos".into());
    }
    let (how, well) = status(st);
    let sign = h.cut_left(36.0);
    ui.p.fill(sign, ui.lit_round(11.0), c.track);
    ui.p.icon(g::PHONE, sign, 17.0, if well { c.text } else { c.dim });
    h.cut_left(12.0);
    let name = st.iphone().map_or("iPhone", |d| d.name.as_str());
    ui.text(name, rect(h.x, h.y - 1.0, h.w, 20.0), 15.0, 600, c.text);
    ui.p.circle(h.x + 4.0, h.y + 28.0, 3.4, if well { c.good } else { c.warn });
    ui.text(&how, rect(h.x + 14.0, h.y + 18.0, h.w - 14.0, 18.0), 12.0, 400, c.dim);
    a.cut_top(12.0);
    let all = tabs(st);
    if all.len() > 1 {
        let now = tab(st);
        let items: Vec<_> = all.iter().map(|t| (t.1.to_string(), t.0 == now, Act::PhoneTab(t.0))).collect();
        ui.segments(a.cut_top(FIELD), &items);
        a.cut_top(10.0);
    }
    match tab(st) {
        PhoneTab::Notes => notes(ui, a),
        PhoneTab::Chats => match &st.phone.chat {
            Some((who, said)) => chat(ui, a, who, said),
            None => chats(ui, a),
        },
        PhoneTab::Dial => dial(ui, a),
    }
}

// Notifications.

/// The apps on the phone with what they said, the newest first.
fn groups(st: &State) -> Vec<(&str, Vec<&Note>)> {
    let mut out: Vec<(&str, Vec<&Note>)> = vec![];
    for n in st.phone_notes() {
        match out.iter_mut().find(|g| g.0 == from(n)) {
            Some(g) => g.1.push(n),
            None => out.push((from(n), vec![n])),
        }
    }
    out
}
fn notes(ui: &mut Ui, a: Rect) {
    let st = ui.st;
    if st.notes_denied {
        return ui.empty(a, g::BELL, "Notifications can\u{2019}t be read", "Windows does not allow it on this PC.");
    }
    if st.phone_notes().next().is_none() {
        let sub = if status(st).1 { "New notifications from your iPhone appear here." } else { "Check the connection in Phone Link." };
        return ui.empty(a, g::BELL, "No notifications", sub);
    }
    let sh = ui.p.shared();
    let tall: f32 = groups(st).iter().map(|x| HEAD + x.1.iter().map(|n| height(st, sh, n, a.w)).sum::<f32>()).sum();
    ui.out.body = Some((a, tall));
}
const HEAD: f32 = 32.0;
const LINES: f32 = 4.0;
/// Whether something below its words can be pressed.
fn deeds(st: &State, n: &Note) -> bool {
    st.cfg.phone.answer && !n.offer.buttons.is_empty() || told(st, n).is_some()
}
fn told<'a>(st: &'a State, n: &Note) -> Option<&'a Told> {
    st.phone.told.as_ref().filter(|t| t.0 == n.id).map(|t| &t.1)
}
/// How far from the side of its card a notification begins.
fn inside(st: &State) -> f32 {
    (st.cfg.look.colors_of(None).round * st.design(&PANEL).round() * 0.62).clamp(14.0, 24.0).round()
}
fn text_height(sh: &Shared, body: &str, w: f32, side: f32) -> f32 {
    if body.is_empty() { 0.0 } else { sh.measure(body, 12.5, 400, Some(w - 2.0 * side)).1.min(17.0 * LINES).ceil() }
}
/// What is above the text: the name of whoever wrote, when that is not what the group is called.
fn titled(n: &Note) -> bool {
    !n.title.is_empty() && n.title != from(n)
}
fn height(st: &State, sh: &Shared, n: &Note, w: f32) -> f32 {
    let open = st.phone.answer == Some(n.id);
    28.0 + if titled(n) { 19.0 } else { 0.0 } + text_height(sh, &n.body, w, inside(st)).max(17.0) + if open { FIELD + 10.0 } else { 0.0 } + if deeds(st, n) || open { 40.0 } else { 0.0 }
}
pub fn body(ui: &mut Ui) {
    let st = ui.st;
    match tab(st) {
        PhoneTab::Notes => note_list(ui),
        PhoneTab::Chats if st.phone.chat.is_none() => chat_list(ui),
        _ => {}
    }
}
fn note_list(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area();
    for (app, list) in groups(st) {
        let mut h = a.cut_top(HEAD);
        let off = st.cfg.phone.muted.iter().any(|m| m == app);
        let b = h.cut_right(28.0).center(26.0, 26.0);
        super::bar::crossed(ui, b, g::BELL, 12.5, off);
        let label = if off { "Unmute" } else { "Mute" };
        ui.spot(b, &format!("{label} {app}"), 13.0, Act::PhoneMute(app.into())).tip = Some(label.into());
        ui.text(app, rect(h.x + 3.0, h.y, h.w - 6.0, h.h), 12.0, 600, c.dim);
        for n in list {
            let tall = height(st, ui.p.shared(), n, a.w);
            let r = a.cut_top(tall).inset(0.0, 3.0);
            ui.card(r);
            let side = inside(st);
            let mut q = r.inset(side, 0.0);
            q.cut_top(10.0);
            let time = super::home::ago(st, n.at);
            let w = ui.p.measure(&time, 11.5, 400) + 6.0;
            let words = text_height(ui.p.shared(), &n.body, r.w, side).max(17.0);
            let close = rect(r.right() - side - 18.0, r.y + 5.0, 26.0, 26.0);
            ui.p.icon(g::CLOSE, close, 10.0, c.faint);
            ui.right(&time, rect(close.x - w - 2.0, r.y + 9.0, w, 18.0), 11.5, 400, c.faint);
            let room = q.w - w - 26.0;
            if titled(n) {
                ui.text(&n.title, rect(q.x, q.y - 1.0, room, 19.0), 13.0, 600, c.text);
                q.cut_top(19.0);
            }
            let t = q.cut_top(words);
            // The first line leaves room for the time when there is no name above it.
            let t = if titled(n) { t } else { rect(t.x, t.y, room.max(80.0), t.h) };
            ui.p.clip(rect(t.x, t.y, t.w, t.h + 2.0));
            ui.para(&n.body, t, 12.5, c.text);
            ui.p.unclip();
            ui.spot(close, "Dismiss", 13.0, Act::NoteDismiss(n.id));
            if !deeds(st, n) && st.phone.answer != Some(n.id) {
                continue;
            }
            q.cut_top(8.0);
            answer(ui, q, n);
        }
    }
}
/// The field for an answer, or the buttons that the notification has.
fn answer(ui: &mut Ui, mut q: Rect, n: &Note) {
    let (st, c) = (ui.st, ui.c);
    let how = told(st, n);
    let going = how == Some(&Told::Going);
    if st.phone.answer == Some(n.id) {
        let hint = n.offer.input.as_ref().map_or("", |i| i.hint.as_str());
        ui.field(q.cut_top(FIELD), Field::PhoneReply, if hint.is_empty() { "Write a reply" } else { hint }, None, 13.0);
        q.cut_top(10.0);
        let mut f = q.cut_top(30.0);
        let ready = !going && !st.draft(Field::PhoneReply).trim().is_empty();
        ui.button(f.cut_right(78.0), None, if going { "Sending\u{2026}" } else { "Send" }, if ready { Kind::Primary } else { Kind::Normal }, if ready { Act::PhoneSend } else { Act::None });
        f.cut_right(8.0);
        ui.button(f.cut_right(74.0), None, "Cancel", Kind::Quiet, Act::PhoneAnswer(None));
        if let Some(Told::Failed(why)) = how {
            f.cut_right(6.0);
            ui.text(why, f, 12.0, 400, c.bad);
        }
        return;
    }
    let mut f = q.cut_top(30.0);
    if how == Some(&Told::Handed) {
        ui.p.icon(g::CHECK, f.cut_left(16.0), 12.0, c.good);
        f.cut_left(6.0);
        return ui.text("Passed to Phone Link", f, 12.5, 400, c.dim);
    }
    if !st.cfg.phone.answer {
        return;
    }
    if n.offer.send().is_some() {
        ui.button(f.cut_left(84.0), Some(g::REPLY), "Reply", Kind::Normal, Act::PhoneAnswer(Some(n.id)));
        f.cut_left(8.0);
    }
    let send = n.offer.send();
    for (i, b) in n.offer.buttons.iter().enumerate().filter(|(_, b)| Some(*b) != send && !b.label.is_empty()) {
        let w = (ui.p.measure(&b.label, 13.0, 600) + 28.0).ceil();
        if w > f.w {
            break;
        }
        ui.button(f.cut_left(w), None, &b.label, if b.good == Some(true) { Kind::Primary } else { Kind::Normal }, Act::PhonePress(n.id, i));
        f.cut_left(8.0);
    }
}

// Chats.

/// Why something can't be shown, and what one can do.
fn trouble(ui: &mut Ui, a: Rect, title: &str, why: &str) {
    let mut a = a.center(a.w, 170.0);
    ui.empty(a.cut_top(96.0), g::CHAT, title, &format!("{why}."));
    let mut b = a.cut_top(34.0).center(266.0, 34.0);
    ui.button(b.cut_left(129.0), None, "Try again", Kind::Normal, Act::PhoneLook);
    b.cut_left(8.0);
    ui.button(b, None, "Open Phone Link", Kind::Normal, Act::PhoneShow);
}
fn chats(ui: &mut Ui, a: Rect) {
    match &ui.st.phone.threads {
        None => ui.empty(a, g::CHAT, "Loading your messages\u{2026}", "This can take a few seconds."),
        Some(Err(why)) => trouble(ui, a, "Messages can\u{2019}t be shown", why),
        Some(Ok(v)) => ui.out.body = Some((a, v.len() as f32 * ROW)),
    }
}
fn chat_list(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area();
    let Some(Ok(v)) = &st.phone.threads else { return };
    for t in v {
        let r = a.cut_top(ROW).inset(0.0, 3.0);
        ui.card(r);
        ui.spot(r, &format!("{}{}", if t.unread { "Unread. " } else { "" }, t.who), ui.round(), Act::PhoneChat(Some(t.who.clone())));
        let side = ui.side(r.h, 13.0);
        if t.unread {
            ui.p.circle(r.x + side, r.y + 19.0, 3.6, c.accent);
        }
        let q = rect(r.x + side + 13.0, r.y + 9.0, r.w - 2.0 * side - 14.0, 20.0);
        ui.text(&t.who, q, 13.5, if t.unread { 600 } else { 500 }, c.text);
        ui.text(&t.preview.replace('\n', " "), rect(q.x, q.y + 20.0, q.w, 18.0), 12.0, 400, c.dim);
    }
}
fn chat(ui: &mut Ui, mut a: Rect, who: &str, said: &Option<Result<Vec<smooth_core::phone::Said>, String>>) {
    let (st, c) = (ui.st, ui.c);
    let mut h = a.cut_top(30.0);
    ui.icon_button(h.cut_left(32.0).center(30.0, 30.0), g::BACK, "Back to all messages", Act::PhoneChat(None));
    ui.icon_button(h.cut_right(30.0).center(30.0, 30.0), g::REFRESH, "Refresh", Act::PhoneLook).tip = Some("Refresh".into());
    ui.text(who, h, 14.0, 600, c.text);
    a.cut_top(8.0);
    let said = match said {
        None => return ui.empty(a, g::CHAT, "Loading\u{2026}", ""),
        Some(Err(why)) => return trouble(ui, a, "This chat can\u{2019}t be shown", why),
        Some(Ok(v)) => v,
    };
    let going = st.phone.sending == Some(Told::Going);
    let mut f = a.cut_bottom(FIELD);
    let ready = !going && !st.draft(Field::PhoneReply).trim().is_empty();
    ui.button(f.cut_right(82.0), None, if going { "Sending\u{2026}" } else { "Send" }, if ready { Kind::Primary } else { Kind::Normal }, if ready { Act::PhoneSend } else { Act::None });
    f.cut_right(8.0);
    ui.field(f, Field::PhoneReply, "Message", None, 13.0);
    let how = match &st.phone.sending {
        Some(Told::Sent) => Some(("Sent".to_string(), c.dim)),
        Some(Told::Unsure) => Some(("Not confirmed. Check your iPhone before you send it again.".into(), c.warn)),
        Some(Told::Failed(why)) => Some((format!("Not sent. {why}."), c.bad)),
        _ => None,
    };
    if let Some((words, col)) = how {
        let tall = ui.p.shared().measure(&words, 12.0, 400, Some(a.w - 4.0)).1.ceil();
        a.cut_bottom(8.0);
        let r = a.cut_bottom(tall);
        ui.para(&words, rect(r.x + 2.0, r.y, r.w - 4.0, r.h), 12.0, col);
    }
    a.cut_bottom(10.0);
    // From the last one up, as far as there is room.
    let most = a.w * 0.76;
    for m in said.iter().rev() {
        let (w, tall) = ui.p.shared().measure(&m.text, 13.0, 400, Some(most - 24.0));
        let (w, tall) = ((w.ceil() + 26.0).min(most), tall.ceil() + 16.0);
        if tall + 6.0 > a.h {
            break;
        }
        let r = a.cut_bottom(tall);
        a.cut_bottom(6.0);
        let r = if m.mine { rect(r.right() - w, r.y, w, tall) } else { rect(r.x, r.y, w, tall) };
        ui.p.fill(r, ui.lit_round(14.0), if m.mine { c.accent } else { c.track });
        ui.para(&m.text, rect(r.x + 12.0, r.y + 7.0, w - 23.0, tall - 14.0), 13.0, if m.mine { c.on_accent } else { c.text });
    }
}

// Calls.

fn dial(ui: &mut Ui, a: Rect) {
    let c = ui.c;
    let mut a = a.center(252.0, 392.0f32.min(a.h));
    ui.field(a.cut_top(40.0), Field::PhoneNumber, "Phone number", None, 15.0);
    a.cut_top(12.0);
    let foot = a.cut_bottom(36.0);
    ui.p.text("Calls open in Phone Link, where you can mute and hang up.", foot, smooth_compose::TextStyle { size: 12.0, weight: 400, align: smooth_compose::Align::Center, color: c.dim, wrap: true });
    a.cut_bottom(10.0);
    let ready = smooth_core::phone::number(ui.st.draft(Field::PhoneNumber)).is_some();
    ui.button(a.cut_bottom(40.0), Some(g::CALL), "Call", if ready { Kind::Primary } else { Kind::Normal }, Act::PhoneCall);
    a.cut_bottom(12.0);
    let (w, h) = (a.w / 3.0, (a.h / 4.0).min(58.0));
    for (i, k) in "123456789+0".chars().enumerate() {
        let r = rect(a.x + (i % 3) as f32 * w, a.y + (i / 3) as f32 * h, w, h).inset(4.0, 4.0);
        ui.p.fill(r, ui.lit_round(12.0), c.track);
        ui.center(&k.to_string(), r, 17.0, 600, c.text);
        ui.spot(r, &k.to_string(), ui.lit_round(12.0), Act::PhoneKey(k));
    }
    let r = rect(a.x + 2.0 * w, a.y + 3.0 * h, w, h).inset(4.0, 4.0);
    ui.p.icon(g::ERASE, r, 17.0, c.dim);
    ui.spot(r, "Delete the last digit", ui.lit_round(12.0), Act::PhoneKey('\u{8}'));
}
