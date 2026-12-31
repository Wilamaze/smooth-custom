//! The pill's main panel: music, timer, things kept, the day.
use super::bar::{greeting, music_color};
use crate::state::*;
use crate::ui::*;
use smooth_compose::Align;
use smooth_core::color::{Color, Palette};
use smooth_core::config::Design;
use smooth_core::date::{clock, countdown, minutes};
use smooth_core::i18n::{capital, long_date, tr, weekday_short};
use smooth_core::stash::StashKind;
use smooth_core::{rect, Rect};

const W: f32 = 456.0;
const PAD: f32 = 18.0;
const LIST: f32 = 186.0;
/// So many of the things kept and of the notifications; the rest comes with a button.
const SHOWN: usize = 4;
/// Its buttons, and a list with nothing on it.
const FOOT: f32 = 34.0;
const NOTHING: f32 = 132.0;

fn tabs(st: &State) -> Vec<Tab> {
    let h = &st.cfg.home;
    [(h.stash, Tab::Stash), (h.todo, Tab::Todo), (h.notifications, Tab::Notes)].into_iter().filter(|t| t.0).map(|t| t.1).collect()
}
/// The tab on show; the chosen one may have been switched off.
fn tab(st: &State) -> Option<Tab> {
    let t = tabs(st);
    t.iter().copied().find(|x| *x == st.tab).or(t.first().copied())
}
/// How many weeks the month has on a calendar.
fn weeks(st: &State) -> usize {
    let first = smooth_core::date::Date::new(st.day.y, st.day.m, 1);
    let start = first.week_start(st.cfg.general.week_starts_monday);
    ((first.days() - start.days()) as usize + first.month_len() as usize).div_ceil(7)
}
/// The calendar has room for so many things of a day, always, so that it stays as it is from day to day.
const PLANS: usize = 3;
/// What comes next, today and in the week after it: day, start, end, title.
fn upcoming(st: &State) -> Vec<(smooth_core::date::Date, i64, i64, String)> {
    let today = st.today();
    let all = (0..7).flat_map(|n| {
        let d = today.add(n);
        st.agenda(d).into_iter().filter(move |e| n > 0 || e.1.max(e.0) >= st.now).map(move |e| (d, e.0, e.1, e.2.to_string())).collect::<Vec<_>>()
    });
    all.take(3).collect()
}
const NEXT: f32 = 38.0;
fn next_height(st: &State) -> f32 {
    34.0 + upcoming(st).len().max(1) as f32 * NEXT
}

/// Does it belong to this panel?
fn with_music(st: &State) -> bool {
    st.cfg.home.media && !st.cfg.home.apart
}
/// How high the music is, and whether everything on it is below the cover.
fn music(st: &State, ctx: Ctx) -> (f32, bool) {
    if !st.big_music {
        return (small_music(st), false);
    }
    // All the rest stays; the cover takes what is left, as long as that is worth it.
    let left = ctx.h - 24.0 - rest(st, ctx) - 10.0;
    if left >= UNDER + 190.0 { (left.min(UNDER + 264.0).floor(), true) } else { (244.0, false) }
}
/// What there is under a large cover.
const UNDER: f32 = 14.0 + 12.0 + 24.0 + 19.0 + 8.0 + 16.0 + 16.0 + 36.0 + 10.0 + 34.0 + 12.0;

/// What else plays, below the music.
const OTHER: f32 = 42.0;
fn others(st: &State) -> usize {
    st.track.as_ref().map_or(0, |t| t.others.len().min(4))
}
pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    let y = rest(st, ctx) + if with_music(st) && st.track.is_some() { music(st, ctx).0 + 10.0 } else { 0.0 };
    (W, y.min(ctx.h - 24.0))
}
fn small_music(st: &State) -> f32 {
    if st.design(&What::Home) == Design::Compact { 74.0 } else { 116.0 }
}
/// How much of the screen the tiles can have.
fn for_tiles(st: &State, ctx: Ctx) -> f32 {
    let music = if with_music(st) && st.track.is_some() { 10.0 + if st.big_music { 244.0 } else { small_music(st) } } else { 0.0 };
    let others = if with_music(st) && others(st) > 0 { others(st) as f32 * OTHER + 8.0 } else { 0.0 };
    ctx.h - 24.0 - (PAD + 62.0) - music - others - PAD
}
/// The height of all but the music.
fn rest(st: &State, ctx: Ctx) -> f32 {
    if st.cfg.home.tiles {
        let others = if with_music(st) && others(st) > 0 { others(st) as f32 * OTHER + 8.0 } else { 0.0 };
        return PAD + 62.0 + others + super::tiles::height(st, for_tiles(st, ctx)) + PAD - 8.0;
    }
    without_list(st) + list(st, ctx).0
}
fn without_list(st: &State) -> f32 {
    let h = &st.cfg.home;
    let mut y = PAD + 50.0 + 12.0;
    if with_music(st) && others(st) > 0 {
        y += others(st) as f32 * OTHER + 8.0;
    }
    if h.timer {
        y += 52.0 + 10.0;
    }
    if tab(st).is_some() {
        y += 36.0 + 10.0;
    }
    if h.calendar {
        y += next_height(st) + PAD;
    }
    y
}
/// How high the list is with the gap below it, and how many rows of it can be seen.
fn list(st: &State, ctx: Ctx) -> (f32, usize) {
    let Some(on) = tab(st).filter(|_| st.cfg.home.lists) else { return (0.0, 0) };
    let n = rows(st, on);
    if on == Tab::Todo {
        return (LIST + 10.0, n);
    }
    if n == 0 {
        return (NOTHING + 10.0, 0);
    }
    // On a low screen there are fewer, so that the day below them is still there.
    let music = if with_music(st) && st.track.is_some() { small_music(st) + 10.0 } else { 0.0 };
    let room = ctx.h - 24.0 - without_list(st) - music - FOOT - 10.0;
    let fit = ((room / row_height(on)).floor().max(2.0) as usize).min(SHOWN);
    let n = n.min(fit);
    (n as f32 * row_height(on) + FOOT + 10.0, n)
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let h = &st.cfg.home;
    let mut a = ui.p.area().inset(PAD, PAD);
    let mut head = a.cut_top(50.0);
    a.cut_top(12.0);
    let set = head.cut_right(36.0);
    ui.icon_button(set.center(34.0, 34.0), g::SETTINGS, tr("Settings"), Act::Open(What::Settings(Page::General)));
    if let Some(r) = st.update.newer() {
        let b = head.cut_right(36.0).center(30.0, 30.0);
        ui.p.fill(b, 15.0, c.accent.alpha(0.18));
        ui.p.icon(g::DOWNLOAD, b, 14.0, c.accent);
        ui.spot(b, &tr("Update to {}").replace("{}", &r.version.to_string()), 15.0, Act::Open(What::Update));
        head.cut_right(8.0);
    }
    title(ui, head);

    if with_music(st) && st.track.is_some() {
        let (high, below) = music(st, ui.ctx);
        let r = a.cut_top(high);
        if st.big_music {
            large(ui, r, below);
        } else {
            let open = st.track.as_ref().and_then(|t| player_target(st, &t.app)).map(|_| Act::GoTo(0));
            media(ui, r, open);
        }
        a.cut_top(10.0);
        for i in 0..others(st) {
            other(ui, a.cut_top(OTHER).inset(0.0, 1.5), i);
        }
        if others(st) > 0 {
            a.cut_top(8.0);
        }
    }
    if h.tiles {
        return super::tiles::draw(ui, a, for_tiles(st, ui.ctx));
    }
    if h.timer {
        timer(ui, a.cut_top(52.0));
        a.cut_top(10.0);
    }
    if let Some(on) = tab(st) {
        let items: Vec<_> = tabs(st)
            .into_iter()
            .map(|t| {
                let (name, n) = match t {
                    Tab::Stash => (tr("Stash"), 0),
                    Tab::Todo => (tr("To do"), st.todos.iter().filter(|t| !t.done).count()),
                    Tab::Notes => (tr("Notifications"), st.unread()),
                };
                (if n > 0 { format!("{name}  {n}") } else { name.to_string() }, t == on && h.lists, Act::Tab(t))
            })
            .collect();
        let mut row = a.cut_top(36.0);
        let (glyph, label) = if h.lists { (g::UP, "Minimize") } else { (g::DOWN, "Show") };
        let b = row.cut_right(34.0).center(34.0, 34.0);
        ui.p.icon(glyph, b, 11.0, c.dim);
        let s = ui.spot(b, label, 11.0, Act::Lists);
        s.role = Role::Toggle(h.lists);
        s.tip = Some(label.into());
        row.cut_right(6.0);
        ui.segments(row, &items);
        a.cut_top(10.0);
    }
    if let Some(on) = tab(st).filter(|_| h.lists) {
        let (high, shown) = list(st, ui.ctx);
        let mut list = a.cut_top(high - 10.0);
        a.cut_top(10.0);
        if on == Tab::Todo {
            ui.field(list.cut_bottom(36.0), Field::Todo, tr("Add a to-do"), Some(g::ADD), 13.0);
            list.cut_bottom(6.0);
        }
        let rows = rows(st, on);
        if rows == 0 {
            match on {
                Tab::Stash => ui.empty(list, g::STASH, tr("Nothing here yet"), tr("Items you copy appear here.")),
                Tab::Todo => ui.empty(list, g::TODO, tr("All done"), tr("Add your first to-do.")),
                Tab::Notes if st.notes_denied => {
                    ui.empty(rect(list.x, list.y, list.w, list.h - 40.0), g::BELL, tr("Windows is not sharing notifications"), tr("Allow access in Windows settings"));
                    let b = rect(list.cx() - 80.0, list.bottom() - 44.0, 160.0, 32.0);
                    ui.button(b, None, tr("Open settings"), Kind::Normal, Act::Url("ms-settings:privacy-notifications".into()));
                }
                Tab::Notes => ui.empty(list, g::BELL, tr("No notifications"), tr("You're all caught up")),
            }
        } else {
            let all = on == Tab::Notes && st.all_notes;
            match on {
                Tab::Todo => {}
                Tab::Stash => {
                    let label = if rows > shown { format!("Show all {rows}") } else { tr("Show everything").into() };
                    foot(ui, list.cut_bottom(FOOT), Some((label, Act::Open(What::Clips))), Act::StashClear);
                }
                Tab::Notes => {
                    let label = if all { "Show fewer".into() } else { format!("Show all {rows}") };
                    foot(ui, list.cut_bottom(FOOT), (all || rows > shown).then_some((label, Act::AllNotes)), Act::NotesClear);
                }
            }
            ui.out.body = Some((list, if on == Tab::Todo || all { rows } else { shown } as f32 * row_height(on)));
        }
    }
    if h.calendar {
        next(ui, a);
    }
}

/// Below a list: the way to the rest of it, and an end to all of it.
fn foot(ui: &mut Ui, r: Rect, more: Option<(String, Act)>, clear: Act) {
    let r = rect(r.x, r.bottom() - 28.0, r.w, 28.0);
    let mut cells = r.center(r.w.min(340.0), 28.0).columns(1 + more.is_some() as usize, 8.0).into_iter();
    if let (Some((label, act)), Some(q)) = (more, cells.next()) {
        ui.button(q, None, &label, Kind::Quiet, act);
    }
    if let Some(q) = cells.next() {
        ui.button(q, None, tr("Clear everything"), Kind::Quiet, clear);
    }
}

/// Who, when and what day it is.
fn title(ui: &mut Ui, mut head: Rect) {
    let (st, c) = (ui.st, ui.c);
    let time = st.clock(minutes(st.now));
    let (hello, date) = (greeting(st), capital(&long_date(st.today())));
    match ui.d {
        Design::Bubble => {
            let w = ui.p.measure(&time, 21.0, 700) + 34.0;
            let b = head.cut_left(w).center(w, 46.0);
            ui.p.fill(b, 23.0, c.accent);
            ui.center(&time, b, 21.0, 700, c.on_accent);
            head.cut_left(14.0);
            ui.text(&hello, rect(head.x, head.y + 6.0, head.w, 20.0), 14.0, 600, c.text);
            ui.text(&date, rect(head.x, head.y + 25.0, head.w, 18.0), 12.5, 400, c.dim);
        }
        Design::List => {
            let w = ui.p.measure(&time, 34.0, 300) + 6.0;
            ui.right(&time, head.cut_right(w), 34.0, 300, c.text);
            head.cut_right(10.0);
            ui.text(&hello, rect(head.x, head.y + 3.0, head.w, 24.0), 17.0, 600, c.text);
            ui.text(&date, rect(head.x, head.y + 27.0, head.w, 18.0), 12.5, 400, c.dim);
        }
        Design::Mosaic => {
            let day = head.cut_left(50.0);
            ui.p.fill(day, ui.round(), c.accent);
            ui.center(&st.today().d.to_string(), day, 25.0, 300, c.on_accent);
            head.cut_left(4.0);
            ui.p.fill(head, ui.round(), c.track);
            ui.right(&time, head.inset(12.0, 0.0), 27.0, 300, c.text);
            ui.text(&hello, rect(head.x + 12.0, head.y + 6.0, head.w - 110.0, 20.0), 13.5, 600, c.text);
            ui.text(&date, rect(head.x + 12.0, head.y + 25.0, head.w - 110.0, 18.0), 12.0, 400, c.dim);
        }
        Design::Compact => {
            let w = ui.p.measure(&time, 19.0, 600) + 12.0;
            ui.text(&time, head.cut_left(w), 19.0, 600, c.text);
            ui.text(&date, head, 13.0, 400, c.dim);
        }
        Design::Poster => {
            let day = st.today().d.to_string();
            let b = head.cut_left(50.0);
            ui.p.fill(b, 15.0, c.accent);
            ui.center(&day, b, 25.0, 700, c.on_accent);
            head.cut_left(12.0);
            ui.text(&time, rect(head.x, head.y - 1.0, head.w, 32.0), 27.0, 700, c.text);
            ui.text(&date, rect(head.x, head.y + 31.0, head.w, 18.0), 12.5, 400, c.dim);
        }
        Design::Gauges => {
            // The day as a ring: how much of it is over.
            let b = head.cut_left(48.0);
            let over = minutes(st.now) as f32 / 1440.0;
            ui.p.ring(b.cx(), b.cy(), 20.0, 5.0, over, c.accent, c.track);
            ui.center(&st.today().d.to_string(), b, 14.0, 600, c.text);
            head.cut_left(12.0);
            ui.text(&time, rect(head.x, head.y + 1.0, head.w, 28.0), 23.0, 600, c.text);
            ui.text(&date, rect(head.x, head.y + 29.0, head.w, 18.0), 12.5, 400, c.dim);
        }
        _ => {
            // The time comes first.
            let w = ui.p.measure(&time, 38.0, 600) + 14.0;
            ui.text(&time, head.cut_left(w), 38.0, 600, c.text);
            ui.text(&hello, rect(head.x, head.y + 7.0, head.w, 20.0), 13.5, 600, c.text);
            ui.text(&date, rect(head.x, head.y + 26.0, head.w, 18.0), 12.5, 400, c.dim);
        }
    }
}

pub fn player_target(st: &State, source: &str) -> Option<Act> {
    if source.is_empty() {
        return None;
    }
    let windows = st.wins.iter().filter_map(|w| Some((st.owner.get(&w.hwnd)?.as_str(), w.aumid.as_str(), w.exe.as_str())));
    if let Some(id) = smooth_core::tasks::media_owner(source, windows) {
        return Some(Act::App(id.to_owned()));
    }
    let apps: Vec<(&str, &str)> = st.apps.iter().map(|a| (a.id.as_str(), a.target.as_str())).collect();
    let idx = smooth_core::tasks::match_app(source, source, &apps)?;
    Some(Act::Launch(st.apps[idx].id.clone()))
}

/// Something else that plays: a click goes to where it does, the button starts and stops it.
fn other(ui: &mut Ui, r: Rect, i: usize) {
    use smooth_platform::media::{Button, Cmd};
    let (st, c) = (ui.st, ui.c);
    let Some(o) = st.track.as_ref().and_then(|t| t.others.get(i)) else { return };
    ui.plate(r, ui.round() * 0.8, c.card);
    let mut a = r.inset(11.0, 0.0);
    // The last button is right below the one for the settings.
    a.w += 8.0;
    if o.can {
        let (glyph, label, b) = if o.playing { (g::PAUSE, tr("Pause"), Button::Pause) } else { (g::PLAY, tr("Play"), Button::Play) };
        if o.can_next {
            ui.icon_button(a.cut_right(30.0).center(28.0, 28.0), g::NEXT, tr("Next"), Act::Media(Cmd::Preview(o.key, Button::Next)));
        }
        ui.icon_button(a.cut_right(30.0).center(30.0, 30.0), glyph, label, Act::Media(Cmd::Preview(o.key, b)));
        if o.can_prev {
            ui.icon_button(a.cut_right(30.0).center(28.0, 28.0), g::PREV, tr("Previous"), Act::Media(Cmd::Preview(o.key, Button::Previous)));
        }
    } else {
        ui.p.icon(g::RIGHT, a.cut_right(30.0), 10.0, c.faint);
    }
    a.cut_right(6.0);
    let hit = rect(r.x, r.y, a.right() - r.x, r.h);
    ui.spot(hit, &format!("{}: {}", tr("Open"), o.title), ui.round() * 0.8, Act::GoTo(i + 1)).tip = Some("Show where it is playing".into());
    ui.picture(&IconRef::App(o.app.clone()), a.cut_left(24.0).center(22.0, 22.0));
    a.cut_left(11.0);
    let w = ui.p.measure(&o.title, 13.0, 600).min(a.w);
    ui.text(&o.title, a, 13.0, 600, if o.playing || !o.can { c.text } else { c.dim });
    if !o.artist.is_empty() && a.w - w > 50.0 {
        ui.text(&o.artist, rect(a.x + w + 9.0, a.y, a.w - w - 9.0, a.h), 12.0, 400, c.dim);
    }
}

/// What the pill opens into when somebody points at the song: its buttons, and all else that plays. As wide as the home
/// panel, because a click makes it that.
pub fn player_size(st: &State) -> (f32, f32) {
    let n = others(st) as f32;
    (W, 2.0 * PAD + small_music(st) + if n > 0.0 { 8.0 + n * OTHER } else { 0.0 })
}
pub fn player(ui: &mut Ui) {
    let st = ui.st;
    let all = ui.p.area();
    // Below all the buttons: a click anywhere else shows the rest.
    let more = Act::Open(song_opens(st));
    ui.spot(all, "Show everything", 0.0, more.clone()).glow = None;
    let mut a = all.inset(PAD, PAD);
    media(ui, a.cut_top(small_music(st)), Some(more));
    a.cut_top(8.0);
    for i in 0..others(st) {
        other(ui, a.cut_top(OTHER).inset(0.0, 1.5), i);
    }
}

/// What a click on the song leads to.
pub fn song_opens(st: &State) -> What {
    if st.cfg.home.apart { What::Music } else { What::Home }
}
/// All that can be heard: the song with a large cover, what else plays, and how loud each app is.
const APP: f32 = 50.0;
fn sound_height(st: &State) -> f32 {
    28.0 + super::quick::beside_player(st).len().clamp(1, 4) as f32 * APP
}
fn song_height(st: &State, ctx: Ctx) -> (f32, bool) {
    if st.track.is_none() {
        return (NOTHING, false);
    }
    let left = ctx.h - 24.0 - 2.0 * PAD - 10.0 - others(st) as f32 * OTHER - 8.0 - sound_height(st);
    if left >= UNDER + 150.0 { (left.min(UNDER + 264.0).floor(), true) } else { (244.0, false) }
}
pub fn music_size(st: &State, ctx: Ctx) -> (f32, f32) {
    let others = if others(st) > 0 { others(st) as f32 * OTHER + 8.0 } else { 0.0 };
    (W, (2.0 * PAD + song_height(st, ctx).0 + 10.0 + others + sound_height(st)).min(ctx.h - 24.0))
}
pub fn music_panel(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(PAD, PAD);
    let (high, below) = song_height(st, ui.ctx);
    let r = a.cut_top(high);
    if st.track.is_some() {
        large(ui, r, below);
    } else {
        ui.empty(r, g::SPEAKER, tr("Nothing is playing"), "Music and videos appear here while they play.");
    }
    a.cut_top(10.0);
    for i in 0..others(st) {
        other(ui, a.cut_top(OTHER).inset(0.0, 1.5), i);
    }
    if others(st) > 0 {
        a.cut_top(8.0);
    }
    ui.text(tr("Volume"), a.cut_top(28.0).inset(4.0, 0.0), 12.5, 600, c.dim);
    ui.out.body = Some((a, super::quick::beside_player(st).len().max(1) as f32 * APP));
}

/// `open`: what a click on the song does.
fn media(ui: &mut Ui, r: Rect, open: Option<Act>) {
    let (st, c) = (ui.st, ui.c);
    let Some(t) = &st.track else { return };
    let tint = music_color(st);
    let full = ui.d == Design::Poster;
    let c = if full { on_color(&c, tint) } else { c };
    let ink = if full { c.text } else { tint };
    under(ui, r, if ui.d == Design::Bubble { r.h / 2.0 } else { ui.round() }, tint, true);
    if ui.d == Design::Compact {
        return strip(ui, r, tint, open);
    }
    let (mut a, cover) = match ui.d {
        // The picture is a tile like all the others.
        Design::Mosaic => (rect(r.x + r.h, r.y + 12.0, r.w - r.h - 12.0, r.h - 24.0), rect(r.x, r.y, r.h, r.h)),
        Design::List => (rect(r.x + 92.0, r.y + 6.0, r.w - 92.0, r.h - 20.0), rect(r.x, r.y + 6.0, 92.0, 92.0)),
        _ => {
            let mut a = r.inset(12.0, 12.0);
            let cover = a.cut_left(92.0);
            // Out of the round end.
            a.cut_right(if ui.d == Design::Bubble { 20.0 } else { 0.0 });
            (a, cover)
        }
    };
    let q = match ui.d {
        Design::Gauges => 41.0,
        Design::Bubble => 46.0,
        _ => (ui.round() - 4.0).max(0.0),
    };
    let picture = if ui.d == Design::Gauges { cover.inset(8.0, 8.0) } else { cover };
    match &st.cover {
        Some(k) => ui.p.image(&k.1, picture, q, 1.0),
        None => {
            ui.p.fill(picture, q, c.track);
            ui.picture(&IconRef::App(t.app.clone()), picture.center(40.0, 40.0));
        }
    }
    if ui.d == Design::Gauges && t.duration > 0.0 {
        ui.p.ring(cover.cx(), cover.cy(), 43.0, 4.0, (st.song_time(t) / t.duration) as f32, tint, c.track);
    }
    if let Some(act) = &open {
        let s = ui.spot(cover, tr("Open"), 13.0, act.clone());
        s.detail = t.title.clone();
    }
    a.cut_left(14.0);
    let mut top = a.cut_top(40.0);
    // The icons end where the line and the time below them do.
    let b = top.cut_right(22.0);
    if st.cfg.home.media || st.cfg.home.apart {
        ui.icon_button(rect(b.x, b.y, 28.0, 28.0), g::GROW, "Larger", Act::BigMusic);
    }
    if t.sources > 1 {
        let b = top.cut_right(30.0);
        ui.icon_button(rect(b.x, b.y, 28.0, 28.0), g::CAST, tr("Another player"), Act::Media(smooth_platform::media::Cmd::Other));
    }
    let artist = if t.artist.is_empty() { tr("Unknown artist") } else { &t.artist };
    ui.text(&t.title, rect(top.x, top.y, top.w, 21.0), 14.5, 600, c.text);
    ui.text(artist, rect(top.x, top.y + 20.0, top.w, 18.0), 12.5, 400, c.dim);
    if let Some(act) = open {
        let tw = ui.p.measure(&t.title, 14.5, 600).max(ui.p.measure(artist, 12.5, 400));
        let hit = rect(top.x - 4.0, top.y, (tw + 8.0).min(top.w + 4.0), top.h);
        let s = ui.spot(hit, tr("Open"), 8.0, act);
        s.detail = t.title.clone();
    }
    let mut keys = a.cut_bottom(32.0);
    let now = st.song_time(t);
    if t.duration > 0.0 {
        let line = rect(a.x, a.y + 3.0, a.w, 14.0);
        let bar = rect(line.x, line.cy() - 2.0, line.w, 4.0);
        let v = (now / t.duration) as f32;
        if ui.d == Design::Equalizer {
            let n = (line.w / 6.0).floor();
            for i in 0..n as usize {
                let on = (i as f32 + 0.5) / n < v;
                ui.p.fill(rect(line.x + line.w * i as f32 / n, line.cy() - 5.0, 3.0, 10.0), 1.5, if on { ink } else { c.track });
            }
        } else {
            ui.p.fill(bar, 2.0, c.track);
            ui.p.fill(rect(bar.x, bar.y, (bar.w * v).max(4.0), 4.0), 2.0, ink);
        }
        // Only where it does something. Elsewhere it just shows how far the song is.
        if st.can_seek(t) {
            if ui.d != Design::Equalizer {
                ui.p.circle(bar.x + bar.w * v, bar.cy(), 5.0, ink.mix(c.text, 0.3));
            }
            // Easier to hit than it is high.
            let s = ui.spot(line.inset(0.0, (line.h - 26.0) / 2.0), tr("Position"), 0.0, Act::Slide(Slide::Seek));
            s.role = Role::Slider;
            s.glow = None;
            s.value = v;
        }
        let w = 56.0;
        ui.text(&countdown(now as i64), keys.cut_left(w), 11.5, 400, c.dim);
        ui.right(&countdown(t.duration as i64), keys.cut_right(w), 11.5, 400, c.dim);
    }
    use smooth_platform::media::Cmd;
    let old = std::mem::replace(&mut ui.c, c);
    transport_keys(ui, keys, t.playing, t.can_prev.then_some(Cmd::Prev), Some(Cmd::Toggle), t.can_next.then_some(Cmd::Next));
    ui.c = old;
}
/// What the music lies on: a card, the colour of the cover, or a breath of it.
fn under(ui: &Ui, r: Rect, q: f32, tint: Color, across: bool) {
    if ui.d == Design::Poster {
        ui.p.fill(r, q, tint);
    } else if ui.st.colors(&What::Home).glow {
        ui.p.fill_gradient(r, q, &[(0.0, tint.alpha(0.26)), (1.0, tint.alpha(0.07))], across);
    } else if ui.d == Design::Mosaic {
        ui.p.fill(r, q, ui.c.track);
    } else {
        ui.plate(r, q, ui.c.card);
    }
}
/// The music in a single row.
fn strip(ui: &mut Ui, r: Rect, tint: Color, open: Option<Act>) {
    use smooth_platform::media::Cmd;
    let (st, c) = (ui.st, ui.c);
    let Some(t) = &st.track else { return };
    let mut a = r.inset(9.0, 9.0);
    a.h -= 6.0;
    let cover = a.cut_left(50.0);
    match &st.cover {
        Some(k) => ui.p.image(&k.1, cover, ui.small_round(24.0), 1.0),
        None => ui.picture(&IconRef::App(t.app.clone()), cover.center(32.0, 32.0)),
    }
    if let Some(act) = open {
        ui.spot(cover, tr("Open"), 9.0, act).detail = t.title.clone();
    }
    a.cut_left(12.0);
    if st.cfg.home.media || st.cfg.home.apart {
        ui.icon_button(a.cut_right(28.0).center(28.0, 28.0), g::GROW, "Larger", Act::BigMusic);
    }
    let keys = a.cut_right(132.0);
    let artist = if t.artist.is_empty() { tr("Unknown artist") } else { &t.artist };
    ui.text(&t.title, rect(a.x, a.y + 5.0, a.w, 20.0), 13.5, 600, c.text);
    ui.text(artist, rect(a.x, a.y + 24.0, a.w, 18.0), 12.0, 400, c.dim);
    transport_keys(ui, keys, t.playing, t.can_prev.then_some(Cmd::Prev), Some(Cmd::Toggle), t.can_next.then_some(Cmd::Next));
    if t.duration > 0.0 {
        let v = (st.song_time(t) / t.duration) as f32;
        let bar = rect(r.x + 12.0, r.bottom() - 7.0, r.w - 24.0, 3.0);
        ui.p.fill(bar, 1.5, c.track);
        ui.p.fill(rect(bar.x, bar.y, (bar.w * v).max(3.0), 3.0), 1.5, tint);
        if st.can_seek(t) {
            let s = ui.spot(rect(bar.x, bar.y - 6.0, bar.w, 13.0), tr("Position"), 0.0, Act::Slide(Slide::Seek));
            (s.role, s.glow, s.value) = (Role::Slider, None, v);
        }
    }
}
/// Colours that can be read on a full one.
fn on_color(c: &Palette, bg: Color) -> Palette {
    let dark = bg.contrast(Color::BLACK) >= bg.contrast(Color::WHITE);
    let ink = if dark { smooth_core::color::rgb(0x101014) } else { Color::WHITE };
    Palette { dark: !dark, text: ink, dim: ink.alpha(0.72), faint: ink.alpha(0.5), track: ink.alpha(0.2), solid: bg, ..*c }
}

/// The music with a large cover and the volume of the player. `below`: everything else is under the cover, not beside it.
fn large(ui: &mut Ui, r: Rect, below: bool) {
    use smooth_platform::media::Cmd;
    let (st, tint) = (ui.st, music_color(ui.st));
    let Some(t) = &st.track else { return };
    let old = ui.c;
    let full = ui.d == Design::Poster || st.cfg.home.tinted;
    if full {
        ui.c = on_color(&ui.c, tint);
        (ui.c.accent, ui.c.on_accent) = (ui.c.text, tint);
    }
    let c = ui.c;
    let ink = if full { c.text } else { tint };
    if full && ui.d != Design::Poster {
        // The colour of the cover, a little deeper at the foot.
        let deep = if c.dark { Color::BLACK } else { Color::WHITE };
        ui.p.fill_gradient(r, ui.round().min(r.h / 2.0), &[(0.0, tint), (1.0, tint.mix(deep, 0.28))], false);
    } else {
        under(ui, r, ui.round(), tint, false);
    }
    let mut a = r.inset(14.0, 14.0);
    let v = if t.duration > 0.0 { (st.song_time(t) / t.duration) as f32 } else { 0.0 };
    let place = if below { a.cut_top(r.h - UNDER) } else { a.cut_left(r.h - 28.0) };
    let side = place.h.min(place.w);
    let round = matches!(ui.d, Design::Gauges | Design::Bubble);
    let (pic, q) = if round { (place.center(side - 26.0, side - 26.0), (side - 26.0) / 2.0) } else { (place.center(side, side), ui.round()) };
    if ui.d == Design::Gauges {
        ui.p.ring(place.cx(), place.cy(), side / 2.0 - 4.0, 6.0, v, ink, c.track);
    }
    match &st.cover {
        Some(k) => ui.p.image(&k.1, pic, q, 1.0),
        None => {
            ui.p.fill(pic, q, c.track);
            ui.picture(&IconRef::App(t.app.clone()), pic.center(72.0, 72.0));
        }
    }
    if let Some(act) = player_target(st, &t.app).map(|_| Act::GoTo(0)) {
        ui.spot(pic, tr("Open"), q, act).detail = t.title.clone();
    }
    // Out of the way of the words: in the corner, beside the cover when that leaves room for it.
    let corner = rect(r.right() - 40.0, r.y + 10.0, 30.0, 30.0);
    if !st.cfg.home.apart {
        ui.icon_button(corner, g::SHRINK, "Smaller", Act::BigMusic);
    }
    if t.sources > 1 {
        let b = if below { rect(r.x + 10.0, r.y + 10.0, 30.0, 30.0) } else { corner.offset(-32.0, 0.0) };
        ui.icon_button(b, g::CAST, tr("Another player"), Act::Media(Cmd::Other));
    }
    let artist = if t.artist.is_empty() { tr("Unknown artist") } else { &t.artist };
    if below {
        a.cut_top(12.0);
        ui.center(&t.title, a.cut_top(24.0), 16.5, 600, c.text);
        ui.center(artist, a.cut_top(19.0), 12.5, 400, c.dim);
        a.cut_top(8.0);
    } else {
        a.cut_left(16.0);
        a.cut_top(30.0);
        ui.text(&t.title, a.cut_top(24.0), 15.5, 600, c.text);
        ui.text(artist, a.cut_top(19.0), 12.5, 400, c.dim);
        a.cut_top((a.h - 112.0).max(0.0));
    }
    let line = a.cut_top(16.0);
    let times = a.cut_top(16.0);
    if t.duration > 0.0 {
        if ui.d == Design::Equalizer {
            let n = (line.w / 8.0).floor();
            for i in 0..n as usize {
                let x = line.x + line.w * i as f32 / n;
                ui.p.fill(rect(x, line.y + 2.0, 3.6, 12.0), 1.8, if (i as f32 + 0.5) / n < v { ink } else { c.track });
            }
        } else {
            let bar = rect(line.x, line.cy() - 2.5, line.w, 5.0);
            ui.p.fill(bar, 2.5, c.track);
            ui.p.fill(rect(bar.x, bar.y, (bar.w * v).max(5.0), 5.0), 2.5, ink);
            if st.can_seek(t) {
                ui.p.circle(bar.x + bar.w * v, bar.cy(), 6.0, ink.mix(c.text, 0.3));
            }
        }
        if st.can_seek(t) {
            // Easier to hit than it is high.
            let s = ui.spot(line.inset(0.0, (line.h - 26.0) / 2.0), tr("Position"), 0.0, Act::Slide(Slide::Seek));
            (s.role, s.glow, s.value) = (Role::Slider, None, v);
        }
        ui.text(&countdown(st.song_time(t) as i64), times, 11.0, 400, c.dim);
        ui.right(&countdown(t.duration as i64), times, 11.0, 400, c.dim);
    }
    transport_keys(ui, a.cut_top(36.0), t.playing, t.can_prev.then_some(Cmd::Prev), Some(Cmd::Toggle), t.can_next.then_some(Cmd::Next));
    a.cut_top(10.0);
    // Only this player, never the whole PC. While it is not known yet, or plays where Windows cannot turn it, there is nothing to pull.
    let r = a.cut_top(34.0);
    match st.player_sound() {
        Some(s) => {
            let (name, _) = st.sound_name(&s.exe);
            let glyph = if s.muted || s.volume <= 0.0 { g::MUTE } else { g::VOLUME[((s.volume * 3.0).ceil() as usize).clamp(1, 3)] };
            ui.slider(r, if s.muted { 0.0 } else { s.volume }, Some(glyph), &format!("Volume of {name}"), Slide::App(s.exe.clone()));
        }
        None => ui.center("Adjust the volume in the player.", r, 12.0, 400, ui.c.faint),
    }
    ui.c = old;
}

pub(super) fn transport_keys(
    ui: &mut Ui,
    keys: Rect,
    playing: bool,
    prev: Option<smooth_platform::media::Cmd>,
    toggle: Option<smooth_platform::media::Cmd>,
    next: Option<smooth_platform::media::Cmd>,
) {
    let c = ui.c;
    let m = keys.center(128.0, 32.0);
    let [p, k, n] = [0.0, 48.0, 96.0].map(|x| rect(m.x + x, m.y, 32.0, 32.0));
    if let Some(cmd) = prev {
        ui.icon_button(p, g::PREV, tr("Previous"), Act::Media(cmd));
    }
    if let Some(cmd) = toggle {
        ui.p.circle(k.cx(), k.cy(), 16.0, c.text);
        let ink = if c.dark { smooth_core::color::rgb(0x111114) } else { smooth_core::color::Color::WHITE };
        ui.p.icon(if playing { g::PAUSE } else { g::PLAY }, k, 14.0, ink);
        ui.spot(k, if playing { tr("Pause") } else { tr("Play") }, 16.0, Act::Media(cmd));
    }
    if let Some(cmd) = next {
        ui.icon_button(n, g::NEXT, tr("Next"), Act::Media(cmd));
    }
}

fn timer(ui: &mut Ui, r: Rect) {
    let (st, c) = (ui.st, ui.c);
    ui.card(r);
    let mut a = r.inset(10.0, 9.0);
    a.cut_left(ui.side(r.h, 10.0).min(16.0) - 10.0);
    if let Some(t) = &st.timer {
        let left = t.left().as_secs_f32();
        let ring = a.cut_left(34.0);
        ui.p.ring(ring.cx(), ring.cy(), 13.0, 3.2, left / t.total.max(1) as f32, c.accent, c.track);
        a.cut_left(10.0);
        ui.text(&countdown(left.ceil() as i64), a.cut_left(86.0), 20.0, 600, c.text);
        ui.icon_button(a.cut_right(34.0), g::CLOSE, tr("End"), Act::TimerStop);
        a.cut_right(4.0);
        let (gl, l) = if t.paused.is_some() { (g::PLAY, tr("Resume")) } else { (g::PAUSE, tr("Pause")) };
        ui.icon_button(a.cut_right(34.0), gl, l, Act::TimerPause);
        ui.text(if t.focus { tr("Notifications are silenced") } else { tr("Timer") }, a, 12.5, 400, c.dim);
        return;
    }
    let focus = a.cut_right(118.0);
    let m = st.cfg.home.focus_minutes;
    ui.button(focus, Some(g::FOCUS), &format!("{} {m}", tr("Focus")), Kind::Primary, Act::Focus);
    a.cut_right(8.0);
    for n in [15, 5] {
        ui.button(a.cut_right(if n > 9 { 62.0 } else { 55.0 }), None, &format!("{n} {}", tr("min")), Kind::Normal, Act::Timer(n * 60)).label = format!("{} {n} {}", tr("Timer"), tr("min"));
        a.cut_right(6.0);
    }
    ui.spot(a, tr("Set a timer"), 10.0, Act::Field(Field::Timer)).role = Role::Field;
    ui.p.icon(g::TIMER, a.cut_left(20.0), 15.0, c.dim);
    a.cut_left(6.0);
    ui.edit(a, Field::Timer, tr("Timer: 1h 30…"), 13.0);
}

fn rows(st: &State, t: Tab) -> usize {
    match t {
        Tab::Stash => st.stash.items.len(),
        Tab::Todo => st.todos.len(),
        Tab::Notes => st.notes.len(),
    }
}
fn row_height(t: Tab) -> f32 {
    match t {
        Tab::Stash => 46.0,
        Tab::Todo => 36.0,
        Tab::Notes => 52.0,
    }
}
pub fn ago(st: &State, utc: i64) -> String {
    let s = (super::bar::utc(st) - utc).max(0);
    match s {
        0..=59 => tr("now").into(),
        60..=3599 => format!("{} {}", s / 60, tr("min")),
        3600..=86399 => format!("{} {}", s / 3600, tr("h")),
        _ => smooth_core::i18n::plural((s / 86400) as u64, "day", "days"),
    }
}

pub fn body(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    if st.cfg.home.tiles {
        return super::tiles::body(ui);
    }
    let Some(t) = tab(st) else { return };
    let mut a = ui.p.area();
    let h = row_height(t);
    match t {
        Tab::Stash => {
            for i in st.stash.items.iter().take(list(st, ui.ctx).1) {
                let mut r = a.cut_top(h);
                let hit = rect(r.x, r.y + 1.0, r.w, h - 2.0);
                let title = super::clips::title(i);
                let sub = if matches!(i.kind, StashKind::Code { .. }) { super::clips::about(i) } else { String::new() };
                let s = ui.spot(hit, &format!("{}: {title}", tr("Copy")), 12.0, Act::StashCopy(i.id));
                s.alt = Act::Open(What::Menu(Menu::Stash(i.id)));
                s.take = Some(i.id);
                r.cut_left(6.0);
                super::clips::tile(ui, i, r.cut_left(34.0).center(34.0, 34.0), 9.0);
                r.cut_left(10.0);
                ui.icon_button(r.cut_right(30.0).center(28.0, 28.0), g::CLOSE, tr("Delete"), Act::StashDelete(i.id));
                if i.pinned {
                    ui.p.icon(g::PIN, r.cut_right(20.0), 12.0, c.accent);
                }
                ui.right(&ago(st, i.at), r.cut_right(58.0), 11.5, 400, c.faint);
                r.cut_right(8.0);
                if sub.is_empty() {
                    ui.text(&title, r, 13.0, 400, c.text);
                } else {
                    ui.text(&title, rect(r.x, r.y + 5.0, r.w, 20.0), 14.0, 600, c.text);
                    ui.text(&sub, rect(r.x, r.y + 24.0, r.w, 16.0), 11.5, 400, c.dim);
                }
            }
        }
        Tab::Todo => {
            for (i, t) in st.todos.iter().enumerate() {
                let mut r = a.cut_top(h);
                let hit = rect(r.x, r.y + 1.0, r.w, h - 2.0);
                let s = ui.spot(hit, &t.text, 10.0, Act::TodoDone(i));
                s.role = Role::Toggle(t.done);
                r.cut_left(8.0);
                let b = r.cut_left(20.0).center(18.0, 18.0);
                if t.done {
                    ui.p.fill(b, 6.0, c.accent);
                    ui.p.icon(g::CHECK, b, 11.0, c.on_accent);
                } else {
                    ui.p.stroke(b, 6.0, 1.6, c.faint);
                }
                r.cut_left(10.0);
                ui.icon_button(r.cut_right(30.0).center(26.0, 26.0), g::CLOSE, tr("Delete"), Act::TodoDelete(i));
                ui.text(&t.text, r, 13.0, 400, if t.done { c.faint } else { c.text });
            }
        }
        Tab::Notes => {
            for n in st.notes.iter().take(if st.all_notes { usize::MAX } else { list(st, ui.ctx).1 }) {
                note(ui, a.cut_top(h), n);
            }
        }
    }
}

/// A notification: a click goes to who has sent it.
pub fn note(ui: &mut Ui, mut r: Rect, n: &smooth_platform::notify::Note) {
    let (st, c) = (ui.st, ui.c);
    let hit = rect(r.x, r.y + 1.0, r.w, r.h - 2.0);
    ui.spot(hit, &format!("{}: {}. {}", n.app, n.title, n.body), 12.0, Act::NoteOpen(n.id));
    r.cut_left(8.0);
    ui.sender(n, r.cut_left(34.0).center(32.0, 32.0));
    r.cut_left(10.0);
    ui.icon_button(r.cut_right(30.0).center(28.0, 28.0), g::CLOSE, tr("Dismiss"), Act::NoteDismiss(n.id));
    ui.right(&ago(st, n.at), rect(r.right() - 60.0, r.y + 8.0, 56.0, 16.0), 11.5, 400, c.faint);
    ui.text(&n.title, rect(r.x, r.y + 6.0, r.w - 64.0, 20.0), 13.0, 600, c.text);
    let body = if n.body.is_empty() { n.app.clone() } else { n.body.replace('\n', " ") };
    ui.p.text(&body, rect(r.x, r.y + 25.0, r.w, 18.0), smooth_compose::TextStyle { size: 12.0, weight: 400, align: Align::Left, color: c.dim, wrap: false });
}

/// What is next, and the way to the calendar.
fn next(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let mut head = a.cut_top(34.0);
    let w = ui.p.measure(tr("Calendar"), 12.5, 600) + 26.0;
    ui.button(head.cut_right(w).inset(0.0, 3.0), None, tr("Calendar"), Kind::Quiet, Act::Open(What::Calendar));
    ui.text("Up next", head, 14.0, 600, c.text);
    let all = upcoming(st);
    if all.is_empty() {
        ui.text(tr("Nothing planned"), a.cut_top(NEXT).inset(4.0, 0.0), 13.0, 400, c.dim);
    }
    for (d, start, end, title) in all {
        let r = a.cut_top(NEXT).inset(0.0, 2.0);
        ui.plate(r, ui.round() * 0.7, c.card);
        ui.spot(r, &title, ui.round() * 0.7, Act::PlanOf(d));
        let mut q = r;
        ui.p.fill(rect(q.x + 7.0, q.y + 8.0, 3.0, q.h - 16.0), 1.5, c.accent);
        q.cut_left(18.0);
        let whole = end - start >= 86400 || minutes(start) == 0 && minutes(end) == 0;
        let day = if d == st.today() { tr("Today").to_string() } else { capital(weekday_short(d.weekday())) };
        let when = if whole { day } else { format!("{day} {}", clock(minutes(start), st.h24())) };
        ui.text(&when, q.cut_left(104.0), 12.5, 600, c.dim);
        q.cut_right(10.0);
        ui.text(&title, q, 13.0, 400, c.text);
    }
}

/// The panel of the clock.
pub fn calendar_size(st: &State) -> (f32, f32) {
    (392.0, PAD + 58.0 + 34.0 + 22.0 + weeks(st) as f32 * 40.0 + 8.0 + PLANS as f32 * 40.0 + 8.0 + 40.0 + PAD)
}
pub fn calendar_panel(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(PAD, PAD);
    let mut head = a.cut_top(46.0);
    a.cut_top(12.0);
    // The day that is chosen, and the weather it is going to have.
    let sky = st.weather.as_ref().and_then(|w| w.days.iter().position(|d| d.0 == st.day).map(|i| (i, w)));
    if let Some((i, w)) = sky {
        let (sky, day, t) = if i == 0 { (w.sky, w.day, w.temp) } else { (w.days[i].3, true, w.days[i].2) };
        let t = super::bar::degrees(st, t);
        let wide = ui.p.measure(&t, 15.0, 600) + 50.0;
        let r = head.cut_right(wide).center(wide, 36.0);
        ui.plate(r, ui.small_round(36.0), c.card);
        super::weather::icon_on(ui, rect(r.x + 9.0, r.cy() - 11.0, 22.0, 22.0), sky, day);
        ui.text(&t, rect(r.x + 37.0, r.y, r.w - 37.0, r.h), 15.0, 600, c.text);
        ui.spot(r, tr("Weather"), ui.small_round(36.0), Act::SkyOf(i)).detail = t;
        head.cut_right(10.0);
    }
    let long = capital(&long_date(st.day));
    let (first, rest) = long.split_once(", ").unwrap_or((&long, ""));
    ui.text(first, rect(head.x, head.y, head.w, 20.0), 13.0, 600, c.accent);
    ui.text(if rest.is_empty() { first } else { rest }, rect(head.x, head.y + 18.0, head.w, 28.0), 21.0, 600, c.text);
    calendar(ui, a);
}
fn calendar(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let monday = st.cfg.general.week_starts_monday;
    let today = st.today();
    let mut head = a.cut_top(34.0);
    let step = |n: i64| Act::Day(st.day.add_months(n as i32));
    ui.icon_button(head.cut_right(30.0).center(28.0, 28.0), g::RIGHT, tr("Later"), step(1));
    ui.icon_button(head.cut_right(30.0).center(28.0, 28.0), g::LEFT, tr("Earlier"), step(-1));
    if st.day != today {
        ui.button(head.cut_right(68.0).inset(2.0, 3.0), None, tr("Today"), Kind::Normal, Act::Day(today));
    }
    let title = smooth_core::i18n::month_year(st.day);
    ui.text(&title, head, 14.0, 600, c.text);

    let first = smooth_core::date::Date::new(st.day.y, st.day.m, 1).week_start(monday);
    let names = a.cut_top(22.0).columns(7, 4.0);
    for (i, r) in names.into_iter().enumerate() {
        ui.center(weekday_short(first.add(i as i64).weekday()).trim_end_matches('.'), r, 11.5, 400, c.faint);
    }
    for week in 0..weeks(st) {
        for (i, r) in a.cut_top(40.0).inset(0.0, 1.0).columns(7, 4.0).into_iter().enumerate() {
            let d = first.add((week * 7 + i) as i64);
            let on = d == st.day;
            let q = r.center(36.0, 36.0);
            let round = ui.small_round(q.h).min(if ui.d == Design::Bubble { 18.0 } else { 12.0 });
            if on {
                ui.p.fill(q, round, c.accent);
            } else if d == today {
                ui.p.stroke(q, round, 1.5, c.accent);
            }
            let col = if on {
                c.on_accent
            } else if d.m != st.day.m {
                c.faint
            } else {
                c.text
            };
            ui.center(&d.d.to_string(), rect(q.x, q.y - 1.0, q.w, q.h - 4.0), 13.5, 600, col);
            for k in 0..st.agenda(d).len().min(3) {
                let n = st.agenda(d).len().min(3) as f32;
                ui.p.circle(q.cx() + (k as f32 - (n - 1.0) / 2.0) * 5.0, q.bottom() - 6.5, 1.7, if on { c.on_accent } else { c.accent });
            }
            // Like the one that is chosen.
            let s = ui.spot(q, &long_date(d), round, Act::Day(d));
            (s.role, s.glow) = (Role::Radio(on), Some(round));
        }
    }
    a.cut_top(8.0);
    let list = st.agenda(st.day);
    let mut plans = a.cut_top(PLANS as f32 * 40.0);
    if list.is_empty() {
        ui.text(tr("Nothing planned"), plans.inset(4.0, 0.0), 13.0, 400, c.dim);
    }
    for (i, (start, end, title, place, own)) in list.iter().take(PLANS).enumerate() {
        let mut r = plans.cut_top(40.0).inset(0.0, 2.0);
        ui.plate(r, ui.round() * 0.7, c.card);
        let all_day = end - start >= 86400 || minutes(*start) == 0 && (own.is_some() || end > start && minutes(*end) == 0);
        let past = if all_day { st.day < today } else { *end.max(start) < st.now };
        ui.p.fill(rect(r.x + 7.0, r.y + 8.0, 3.0, r.h - 16.0), 1.5, if past { c.faint } else { c.accent });
        r.cut_left(18.0);
        let when = if all_day { tr("All day").to_string() } else { clock(minutes(*start), st.h24()) };
        ui.text(&when, r.cut_left(62.0), 12.5, 600, c.dim);
        if let Some(k) = own {
            ui.icon_button(r.cut_right(32.0).center(26.0, 26.0), g::CLOSE, tr("Delete"), Act::EventDelete(*k));
        }
        if i + 1 == PLANS && list.len() > PLANS {
            ui.right(&format!("+{}", list.len() - PLANS), r.cut_right(34.0).inset(6.0, 0.0), 12.0, 600, c.dim);
        }
        let w = ui.p.measure(title, 13.0, 400).min(r.w);
        ui.text(title, r, 13.0, 400, if past { c.dim } else { c.text });
        if !place.is_empty() && r.w - w > 60.0 {
            ui.text(place, rect(r.x + w + 10.0, r.y, r.w - w - 18.0, r.h), 12.0, 400, c.faint);
        }
    }
    a.cut_top(8.0);
    let hint = if st.day == today { tr("Add to today: lunch 13:00") } else { tr("Add to this day: lunch 13:00") };
    ui.field(a.cut_top(40.0), Field::Agenda, hint, Some(g::ADD), 13.0);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn four_at_most_and_the_day_stays_on_the_screen() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        st.tab = Tab::Notes;
        let note = |i| smooth_platform::notify::Note { id: i, app: String::new(), aumid: String::new(), title: String::new(), body: String::new(), at: 0, face: None, ..Default::default() };
        for d in Design::ALL {
            st.cfg.look.everywhere(*d);
            for h in [1440.0, 1080.0, 864.0, 768.0] {
                let ctx = Ctx { apps: 0, monitor: 0, w: 1920.0, h };
                for n in [0, 1, 3, 4, 5, 40] {
                    st.notes = (0..n).map(note).collect();
                    let (_, shown) = list(&st, ctx);
                    assert!(shown <= 4 && shown <= n as usize && shown >= (n as usize).min(2), "{n} {shown}");
                    assert!(rest(&st, ctx) <= h - 24.0 || shown <= 2, "{h} {n}: {}", rest(&st, ctx));
                }
                if h >= 1080.0 {
                    assert_eq!(list(&st, ctx).1, 4);
                }
            }
        }
    }
}
