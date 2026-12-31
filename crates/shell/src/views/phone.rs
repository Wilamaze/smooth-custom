//! The iPhone panel: how it is connected, whom one can call, recent chats, and its notifications.
use crate::phone::{from, trouble as in_the_way, OnCall, PhoneTab, Told};
use crate::state::*;
use crate::ui::*;
use smooth_compose::painter::Shared;
use smooth_core::book::{initials, pretty, whole, Way};
use smooth_core::config::Island;
use smooth_core::phone::{Part, Problem};
use smooth_core::{rect, Rect};
use smooth_platform::notify::Note;
use smooth_platform::phone::Stage;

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
    format!("{:?}{:?}{}{}", p.tab, p.chat.as_ref().map(|c| &c.0), p.writing, p.call.is_some())
}

/// How it is with the phone, in words, and whether that is well.
pub fn status(st: &State) -> (String, bool) {
    if st.net.bluetooth == Some(false) {
        return ("Bluetooth is off".into(), false);
    }
    let battery = st.iphone().and_then(|d| d.battery);
    let fine = || (battery.map_or("Connected".into(), |b| format!("Connected  \u{b7}  {b}%")), true);
    match (st.phone.health.connected, st.iphone()) {
        (Some(true), _) => fine(),
        (Some(false), Some(d)) if d.connected => ("Reconnecting\u{2026}".into(), false),
        (Some(false), _) => ("Disconnected".into(), false),
        _ if !st.phone.state.running => ("Phone Link is not running".into(), false),
        (_, None) => ("iPhone not found".into(), false),
        (_, Some(d)) if !d.connected => ("Disconnected".into(), false),
        _ => fine(),
    }
}
fn tabs(st: &State) -> Vec<(PhoneTab, &'static str)> {
    let c = &st.cfg.phone;
    [(PhoneTab::Calls, "Calls", c.dial), (PhoneTab::Chats, "Messages", c.chats), (PhoneTab::Notes, "Notifications", true)].into_iter().filter(|t| t.2).map(|t| (t.0, t.1)).collect()
}
/// The page that is shown. One that was switched off is not.
fn tab(st: &State) -> PhoneTab {
    tabs(st).into_iter().map(|t| t.0).find(|t| *t == st.phone.tab).unwrap_or(PhoneTab::Notes)
}

/// Where one writes when nothing else is chosen.
pub fn home_field(st: &State) -> Option<Field> {
    match tab(st) {
        PhoneTab::Calls if st.phone.call.is_none() => Some(Field::PhoneFind),
        PhoneTab::Chats if st.phone.writing => Some(Field::PhoneFind),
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
    ui.icon_button(h.cut_right(32.0).center(30.0, 30.0), g::REFRESH, "Refresh", Act::PhoneLook).tip = Some("Refresh".into());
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
    if let Some(x) = in_the_way(st).filter(|_| st.phone.call.is_none()) {
        hint(ui, &mut a, x);
    }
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
            None if st.phone.writing => whom(ui, a),
            None => chats(ui, a),
        },
        PhoneTab::Calls => match &st.phone.call {
            Some(c) => on_call(ui, a, c),
            None => people(ui, a),
        },
    }
}

/// What is in the way, and the button that helps.
fn hint(ui: &mut Ui, a: &mut Rect, x: Problem) {
    let c = ui.c;
    let side = 14.0;
    let words = ui.p.shared().measure(x.help(), 12.0, 400, Some(a.w - 2.0 * side - 26.0)).1.ceil();
    let r = a.cut_top(12.0 + 19.0 + words + 10.0 + 30.0 + 12.0);
    a.cut_top(10.0);
    ui.card(r);
    let mut q = r.inset(side, 0.0);
    q.cut_top(12.0);
    ui.p.icon(g::INFO, rect(q.x, q.y + 1.0, 16.0, 17.0), 15.0, c.warn);
    q.cut_left(26.0);
    ui.text(x.title(), q.cut_top(19.0), 13.0, 600, c.text);
    ui.para(x.help(), q.cut_top(words + 1.0), 12.0, c.dim);
    q.cut_top(9.0);
    let (label, act) = match x.fix() {
        Some((label, to)) => (label, Act::Url(to.into())),
        // Only for what nobody else can do.
        None => ("Show Phone Link", Act::PhoneShow),
    };
    let w = ui.p.measure(label, 13.0, 600) + 28.0;
    ui.button(q.cut_top(30.0).cut_left(w), None, label, Kind::Normal, act);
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
        let sub = if status(st).1 { "New notifications from your iPhone appear here." } else { "They appear here once your iPhone is connected." };
        return ui.empty(a, g::BELL, "No notifications", sub);
    }
    let mut a = a;
    ui.button(a.cut_bottom(34.0), None, "Clear all", Kind::Normal, Act::PhoneClear);
    a.cut_bottom(8.0);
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
        PhoneTab::Calls if st.phone.call.is_none() => person_list(ui),
        PhoneTab::Chats if st.phone.writing && st.phone.chat.is_none() => person_list(ui),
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
        return ui.text("Sent to your iPhone", f, 12.5, 400, c.dim);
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
    ui.button(b, None, "Show Phone Link", Kind::Quiet, Act::PhoneShow);
}
fn chats(ui: &mut Ui, mut a: Rect) {
    ui.button(a.cut_bottom(34.0), Some(g::EDIT), "New message", Kind::Normal, Act::PhoneNew);
    a.cut_bottom(8.0);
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
    if let Some(n) = st.phone.to.as_ref().filter(|_| matches!(said, Some(Ok(v)) if v.is_empty())) {
        let mut b = a;
        b.cut_bottom(FIELD);
        ui.empty(b, g::CHAT, "New message", &if n == who { String::new() } else { pretty(n) });
    }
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

const LINE: f32 = 58.0;
const MORE: f32 = 36.0;
const STAR_H: f32 = 86.0;
/// A round picture with the first letters: the phone does not hand out others.
fn face(ui: &mut Ui, r: Rect, name: &str) {
    let c = ui.c;
    ui.p.fill(r, r.h / 2.0, c.accent.mix(c.track, 0.72));
    if name.is_empty() {
        ui.p.icon(g::PERSON, r, r.h * 0.42, c.text);
    } else {
        ui.center(&initials(name), r, r.h * 0.36, 600, c.text);
    }
}
fn finder(ui: &mut Ui, a: &mut Rect) -> bool {
    ui.field(a.cut_top(38.0), Field::PhoneFind, "Name or number", Some(g::SEARCH), 14.0);
    a.cut_top(10.0);
    !ui.st.draft(Field::PhoneFind).trim().is_empty()
}
/// How far down the lines of what was found reach. The chosen one can have several numbers.
fn found_height(st: &State) -> f32 {
    let p = &st.phone;
    let more = p.hits.get(p.pick).and_then(|m| p.book.people.get(m.at)).is_some_and(|x| x.lines.len() > 1);
    p.hits.len() as f32 * LINE + if more { MORE } else { 0.0 } + if st.phone_unknown().is_some() { LINE } else { 0.0 }
}
fn people(ui: &mut Ui, mut a: Rect) {
    let st = ui.st;
    let p = &st.phone;
    let typed = finder(ui, &mut a);
    if let Some(why) = &p.failed {
        let c = ui.c;
        let words = format!("The call was not placed. {why}.");
        let h = ui.p.shared().measure(&words, 12.5, 400, Some(a.w - 6.0)).1.ceil();
        ui.para(&words, rect(a.x + 3.0, a.y, a.w - 6.0, h), 12.5, c.bad);
        a.cut_top(h + 8.0);
    }
    if typed {
        return found(ui, a);
    }
    let stars = p.book.stars(smooth_platform::util::now()).len().min(8);
    if stars == 0 && p.book.calls.is_empty() {
        return ui.empty(a, g::CALL, "Call from your PC", "Type a name or a number and press Enter.");
    }
    let tall = if stars > 0 { HEAD + (stars as f32 / 4.0).ceil() * STAR_H } else { 0.0 } + if p.book.calls.is_empty() { 0.0 } else { HEAD + p.book.calls.len() as f32 * LINE };
    ui.out.body = Some((a, tall));
}
fn found(ui: &mut Ui, mut a: Rect) {
    let st = ui.st;
    let p = &st.phone;
    if !p.hits.is_empty() {
        ui.out.body = Some((a, found_height(st)));
        return;
    }
    match whole(st.draft(Field::PhoneFind)) {
        Some(n) => {
            let r = a.cut_top(LINE).inset(0.0, 3.0);
            person(ui, r, &Row { name: "", title: &pretty(&n), sub: "Not in your contacts", number: &n, warn: false, on: true });
        }
        None if st.phone_unknown().is_some() => {
            ask(ui, a.cut_top(LINE).inset(0.0, 3.0));
            if p.looked.is_some() && p.looking.is_none() {
                ui.empty(a, g::PERSON, "No one found", "Check the spelling, or enter a full number.");
            }
        }
        None => ui.empty(a, g::PERSON, "No one found", "Type at least two letters, or a full number."),
    }
}
/// Phone Link is only asked for a name when somebody presses this.
fn ask(ui: &mut Ui, r: Rect) {
    let (st, c) = (ui.st, ui.c);
    let Some(q) = st.phone_unknown() else { return };
    ui.card(r);
    let mut a = r.inset(ui.side(r.h, 10.0), 0.0);
    let sign = a.cut_left(36.0).center(36.0, 36.0);
    ui.p.fill(sign, 18.0, c.track);
    ui.p.icon(g::SEARCH, sign, 14.0, c.text);
    a.cut_left(11.0);
    let (title, sub) = if st.phone.looking.is_some() {
        (format!("Looking for \u{201c}{q}\u{201d}\u{2026}"), "This takes a moment.")
    } else {
        (format!("Look for \u{201c}{q}\u{201d}"), "Searches your iPhone contacts in Phone Link")
    };
    ui.text(&title, rect(a.x, r.cy() - 19.0, a.w, 20.0), 13.5, 600, c.text);
    ui.text(sub, rect(a.x, r.cy() + 1.0, a.w, 18.0), 12.0, 400, c.dim);
    ui.spot(r, &title, ui.round(), if st.phone.looking.is_some() { Act::None } else { Act::PhoneAsk });
}
/// To whom a new message goes.
fn whom(ui: &mut Ui, mut a: Rect) {
    let c = ui.c;
    let mut h = a.cut_top(30.0);
    ui.icon_button(h.cut_left(32.0).center(30.0, 30.0), g::BACK, "Back to all messages", Act::PhoneChat(None));
    ui.text("New message", h, 14.0, 600, c.text);
    a.cut_top(8.0);
    if finder(ui, &mut a) {
        found(ui, a);
    } else {
        ui.empty(a, g::CHAT, "To whom?", "Type a name or a number.");
    }
}
/// One line: who it is, and what one can do.
struct Row<'a> {
    name: &'a str,
    title: &'a str,
    sub: &'a str,
    number: &'a str,
    /// A call that was missed.
    warn: bool,
    /// It is the chosen one.
    on: bool,
}
fn person(ui: &mut Ui, r: Rect, x: &Row) {
    let (st, c) = (ui.st, ui.c);
    if x.on {
        ui.p.fill(r, ui.round(), c.raised);
    } else {
        ui.card(r);
    }
    let side = ui.side(r.h, 10.0);
    let mut q = r.inset(side, 0.0);
    face(ui, q.cut_left(36.0).center(36.0, 36.0), x.name);
    q.cut_left(11.0);
    let new = st.phone.writing;
    let who = if x.name.is_empty() { pretty(x.number) } else { x.name.to_string() };
    let mut all = vec![];
    if !x.number.is_empty() && st.cfg.phone.dial && !new {
        all.push((g::CALL, format!("Call {who}"), Act::PhoneCall(x.name.into(), x.number.into()), x.on));
    }
    if !x.number.is_empty() && st.cfg.phone.chats {
        all.push((g::CHAT, format!("Message {who}"), Act::PhoneSay(x.name.into(), x.number.into()), x.on && new));
    }
    for (glyph, label, act, main) in all {
        let b = q.cut_right(36.0).center(34.0, 34.0);
        q.cut_right(4.0);
        ui.p.fill(b, 17.0, if main { c.accent } else { c.track });
        ui.p.icon(glyph, b, 14.0, if main { c.on_accent } else { c.text });
        ui.spot(b, &label, 17.0, act).tip = Some(label.clone());
    }
    q.cut_right(4.0);
    ui.text(x.title, rect(q.x, r.y + r.h / 2.0 - 19.0, q.w, 20.0), 13.5, 600, if x.warn { c.bad } else { c.text });
    ui.text(x.sub, rect(q.x, r.y + r.h / 2.0 + 1.0, q.w, 18.0), 12.0, 400, c.dim);
}
fn person_list(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let p = &st.phone;
    let mut a = ui.p.area();
    if !st.draft(Field::PhoneFind).trim().is_empty() {
        for (i, m) in p.hits.iter().enumerate() {
            let Some(x) = p.book.people.get(m.at) else { continue };
            let on = i == p.pick;
            let r = a.cut_top(LINE).inset(0.0, 3.0);
            let l = x.best();
            let sub = match (l, x.company.as_str()) {
                (Some(l), "") if l.label.is_empty() => pretty(&l.number),
                (Some(l), "") => format!("{}  \u{b7}  {}", capital(&l.label), pretty(&l.number)),
                (Some(l), firm) => format!("{firm}  \u{b7}  {}", pretty(&l.number)),
                _ => String::new(),
            };
            person(ui, r, &Row { name: &x.name, title: &x.name, sub: &sub, number: l.map_or("", |l| &l.number), warn: false, on });
            // Behind the name.
            let side = ui.side(r.h, 10.0) + 47.0;
            let room = r.w - side - ui.side(r.h, 10.0) - 88.0 - 24.0;
            let w = ui.p.measure(&x.name, 13.5, 600).min(room);
            starred(ui, rect(r.x + side + w + 3.0, r.cy() - 20.0, 22.0, 22.0), x.star, &x.name);
            if on && x.lines.len() > 1 {
                let now = l.map(|l| l.number.clone());
                let name = |l: &smooth_core::book::Line| if l.label.is_empty() { pretty(&l.number) } else { capital(&l.label) };
                let items: Vec<(String, bool, Act)> = x.lines.iter().take(4).map(|l| (name(l), now.as_ref() == Some(&l.number), Act::PhoneLine(x.name.clone(), l.number.clone()))).collect();
                ui.segments(a.cut_top(MORE).inset(0.0, 2.0), &items);
            }
        }
        if st.phone_unknown().is_some() {
            ask(ui, a.cut_top(LINE).inset(0.0, 3.0));
        }
        return;
    }
    let stars = p.book.stars(smooth_platform::util::now());
    if !stars.is_empty() {
        ui.text("Favorites", a.cut_top(HEAD).inset(3.0, 0.0), 12.0, 600, c.dim);
        for row in stars[..stars.len().min(8)].chunks(4) {
            let r = a.cut_top(STAR_H);
            for (x, cell) in row.iter().zip(r.columns(4, 4.0)) {
                let Some(l) = x.best() else { continue };
                face(ui, rect(cell.cx() - 25.0, cell.y + 4.0, 50.0, 50.0), &x.name);
                ui.center(x.name.split_whitespace().next().unwrap_or(&x.name), rect(cell.x, cell.y + 58.0, cell.w, 18.0), 12.0, 400, c.text);
                ui.spot(cell, &format!("Call {}", x.name), 14.0, Act::PhoneCall(x.name.clone(), l.number.clone())).tip = Some(format!("Call {}", x.name));
            }
        }
    }
    if p.book.calls.is_empty() {
        return;
    }
    ui.text("Recent", a.cut_top(HEAD).inset(3.0, 0.0), 12.0, 600, c.dim);
    for x in &p.book.calls {
        let r = a.cut_top(LINE).inset(0.0, 3.0);
        let title = if x.name.is_empty() { pretty(&x.number) } else { x.name.clone() };
        let how = match x.way {
            Way::Out => "Outgoing",
            Way::In => "Incoming",
            Way::Missed => "Missed",
        };
        // Without a number, that of the contact is meant.
        let own = p.book.person(&x.name).and_then(|p| p.best()).map_or("", |l| &l.number);
        person(ui, r, &Row { name: &x.name, title: &title, sub: &format!("{how}  \u{b7}  {}", super::home::ago(st, x.at)), number: if x.number.is_empty() { own } else { &x.number }, warn: x.way == Way::Missed, on: false });
    }
}
fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
}
fn starred(ui: &mut Ui, r: Rect, on: bool, name: &str) {
    let c = ui.c;
    ui.p.icon(if on { g::STARRED } else { g::STAR }, r, 11.5, if on { c.warn } else { c.faint });
    let label = if on { "Remove from favorites" } else { "Add to favorites" };
    ui.spot(r, &format!("{label}: {name}"), 10.0, Act::PhoneStar(name.into())).tip = Some(label.into());
}

/// How a call is going, in a word or as a time.
pub fn going(c: &OnCall) -> String {
    match c.live.stage {
        Stage::Asked | Stage::Rings => "Calling\u{2026}".into(),
        Stage::On(s) => smooth_core::date::countdown(s as i64),
        Stage::Unsure => "Not confirmed".into(),
        Stage::Over => "Call ended".into(),
    }
}
fn on_call(ui: &mut Ui, a: Rect, o: &OnCall) {
    let c = ui.c;
    let mut a = a.inset(0.0, 4.0);
    let who = if !o.name.is_empty() { o.name.clone() } else if !o.number.is_empty() { pretty(&o.number) } else { "On a call".into() };
    if !o.keys {
        a.cut_top(14.0);
        face(ui, a.cut_top(84.0).center(84.0, 84.0), &o.name);
        a.cut_top(14.0);
    }
    ui.center(&who, a.cut_top(28.0), 19.0, 600, c.text);
    let label = ui.st.phone.book.person(&o.name).and_then(|p| p.lines.iter().find(|l| l.number == o.number)).map_or(String::new(), |l| capital(&l.label));
    let sub = [label, if o.name.is_empty() { String::new() } else { pretty(&o.number) }].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("  \u{b7}  ");
    if !sub.is_empty() {
        ui.center(&sub, a.cut_top(20.0), 12.5, 400, c.dim);
    }
    a.cut_top(6.0);
    let on = matches!(o.live.stage, Stage::On(_));
    let words = if o.keys && !o.typed.is_empty() { o.typed.clone() } else { going(o) };
    ui.center(&words, a.cut_top(24.0), 15.0, 600, if on { c.good } else if o.live.stage == Stage::Unsure { c.warn } else { c.dim });
    let more = match (&o.note, o.live.stage) {
        (Some(n), _) => Some(format!("{n}.")),
        (_, Stage::Unsure) => Some("No call can be seen. Check your iPhone before you call again.".to_string()),
        _ => None,
    };
    if let Some(m) = more {
        a.cut_top(4.0);
        ui.p.text(&m, a.cut_top(34.0), smooth_compose::TextStyle { size: 12.0, weight: 400, align: smooth_compose::Align::Center, color: c.dim, wrap: true });
    }
    let has = |p: Part| o.live.can.contains(&p);
    let mut all: Vec<(char, &str, Act, bool)> = vec![];
    if has(Part::Unmute) {
        all.push((g::MIC, "Unmute", Act::PhoneHold(Part::Unmute), true));
    } else if has(Part::Mute) {
        all.push((g::MIC, "Mute", Act::PhoneHold(Part::Mute), false));
    }
    if on {
        all.push((g::KEYBOARD, "Keypad", Act::PhoneKeys, o.keys));
    }
    if has(Part::Move) {
        all.push((g::PHONE, "To iPhone", Act::PhoneHold(Part::Move), false));
    }
    let lost = o.live.stage == Stage::Unsure;
    a.cut_bottom(8.0);
    let foot = a.cut_bottom(80.0);
    let n = all.len() + 1;
    for (i, cell) in foot.center((n as f32 * 82.0).min(foot.w), 80.0).columns(n, 0.0).into_iter().enumerate() {
        let b = rect(cell.cx() - 27.0, cell.y, 54.0, 54.0);
        let (glyph, name, act, lit, bad) = match all.get(i) {
            Some((glyph, name, act, lit)) => (*glyph, *name, act.clone(), *lit, false),
            None => (if lost { g::CLOSE } else { g::HANG_UP }, if lost { "Close" } else if on { "End" } else { "Cancel" }, Act::PhoneHold(Part::End), false, !lost),
        };
        ui.p.fill(b, 27.0, if bad { c.bad } else if lit { c.accent } else { c.track });
        ui.p.icon(glyph, b, 20.0, if bad { smooth_core::color::Color::WHITE } else if lit { c.on_accent } else { c.text });
        ui.center(name, rect(cell.x, cell.y + 59.0, cell.w, 18.0), 12.0, 400, c.dim);
        ui.spot(b, name, 27.0, act);
    }
    if !o.keys {
        return;
    }
    a.cut_top(10.0);
    a.cut_bottom(12.0);
    let pad = a.center(216.0, a.h.min(216.0));
    let (w, h) = (pad.w / 3.0, pad.h / 4.0);
    for (i, k) in "123456789*0#".chars().enumerate() {
        let r = rect(pad.x + (i % 3) as f32 * w, pad.y + (i / 3) as f32 * h, w, h).inset(4.0, 4.0);
        let q = ui.small_round(r.h);
        ui.p.fill(r, q, c.track);
        ui.center(&k.to_string(), r, 17.0, 600, c.text);
        ui.spot(r, &k.to_string(), q, Act::PhoneKey(k));
    }
}
