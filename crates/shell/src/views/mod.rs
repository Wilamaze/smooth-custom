//! What each piece of glass shows. Views only read the state; clicking returns an `Act`.
pub mod bar;
pub mod clips;
pub mod colors;
pub mod home;
pub mod look;
pub mod mail;
pub mod map;
pub mod phone;
pub mod menu;
pub mod quick;
pub mod settings;
pub mod start;
pub mod tiles;
pub mod switcher;
pub mod tools;
pub mod update;
pub mod weather;
pub mod welcome;
pub mod widgets;

use crate::state::*;
use crate::ui::{Ctx, Out, Ui};
use smooth_compose::painter::Shared;

/// Parts of the state. A view is painted again only when one of its parts changed.
pub mod topic {
    pub const CLOCK: u32 = 1;
    pub const MEDIA: u32 = 1 << 1;
    pub const SOUND: u32 = 1 << 2;
    pub const NET: u32 = 1 << 3;
    pub const POWER: u32 = 1 << 4;
    pub const STATS: u32 = 1 << 5;
    pub const APPS: u32 = 1 << 6;
    pub const ICONS: u32 = 1 << 7;
    pub const NOTES: u32 = 1 << 8;
    pub const TRAY: u32 = 1 << 9;
    pub const WEATHER: u32 = 1 << 10;
    pub const AGENDA: u32 = 1 << 11;
    pub const LISTS: u32 = 1 << 12;
    pub const TIMER: u32 = 1 << 13;
    pub const SEARCH: u32 = 1 << 14;
    pub const LIMITS: u32 = 1 << 15;
    pub const GITHUB: u32 = 1 << 16;
    pub const SCREEN: u32 = 1 << 17;
    pub const WALL: u32 = 1 << 18;
    pub const EDIT: u32 = 1 << 19;
    pub const PRIVACY: u32 = 1 << 20;
    pub const PILL: u32 = 1 << 21;
    pub const VIEW: u32 = 1 << 22;
    pub const UPDATE: u32 = 1 << 23;
    pub const PLAYERS: u32 = 1 << 24;
    /// Something has another size. Nobody paints for this alone, only what is larger or smaller than before.
    pub const SIZE: u32 = 1 << 25;
    pub const CALL: u32 = 1 << 26;
    pub const DOWNLOADS: u32 = 1 << 27;
    pub const MAIL: u32 = 1 << 28;
    pub const PHONE: u32 = 1 << 29;
    pub const ALL: u32 = u32::MAX;
}

/// What a surface is called, for those who cannot see it.
pub fn title(st: &State, w: &What) -> String {
    use smooth_core::i18n::tr;
    match w {
        What::Home => tr("Home").into(),
        What::Calendar => tr("Calendar").into(),
        What::Search => tr("Search").into(),
        What::Player | What::Music => tr("Music").into(),
        What::Start => tr("Start").into(),
        What::Code => tr("Login code").into(),
        What::Clips => tr("Clipboard").into(),
        What::Shot => tr("Screenshot").into(),
        What::Update => tr("New version").into(),
        What::Quick(_) => tr("Quick settings").into(),
        What::Weather | What::Map => tr("Weather").into(),
        What::Calc => "Calculator".into(),
        What::Notes => "Notes".into(),
        What::Spaces => "Spaces".into(),
        What::Windows(id) => st.app_name(id),
        What::Files(p) => st.app_name(&smooth_core::tasks::folder_id(p)),
        What::Carried(w) => st.wins.iter().find(|x| x.hwnd == *w).map_or(String::new(), |x| x.title.clone()),
        What::Settings(_) => tr("Settings").into(),
        What::Welcome(_) => smooth_core::APP.into(),
        What::Switcher => tr("Switch windows").into(),
        What::Menu(Menu::Uninstall(id)) => menu::question(st, id),
        What::Menu(_) => tr("Menu").into(),
        What::Tip(t) => t.clone(),
        What::Note => "Notification".into(),
        What::Island(i) | What::Widget(i) => settings::island_name(*i).into(),
    }
}

pub fn topics(w: &What) -> u32 {
    use smooth_core::config::Island as I;
    use topic::*;
    match w {
        What::Island(I::Pill) => PILL | MEDIA | TIMER | NOTES | ICONS | AGENDA | CLOCK | SOUND | LISTS,
        What::Island(I::Status) => CLOCK | NET | SOUND | POWER | WEATHER | PRIVACY,
        What::Island(I::Clock | I::Weather | I::Cog | I::Power) => CLOCK | WEATHER,
        What::Island(I::Alerts) => NOTES | ICONS | TIMER,
        What::Widget(I::Alerts) => NOTES | ICONS | CLOCK | TIMER,
        What::Island(I::Mail) => MAIL,
        What::Island(I::Phone) => PHONE | NET | NOTES,
        What::Widget(I::Phone) => PHONE | NET | NOTES | EDIT | CLOCK,
        What::Widget(I::Mail) => MAIL | EDIT | CLOCK,
        What::Island(I::Tray) => TRAY | ICONS,
        What::Island(I::ShowDesktop) => 0,
        What::Island(I::Apps) | What::Widget(I::Apps) => APPS | ICONS,
        What::Island(I::Memory | I::Cpu | I::Disk | I::Network) => STATS,
        What::Widget(I::Memory | I::Cpu | I::Disk | I::Network) => STATS | ICONS,
        What::Island(I::Ai) | What::Widget(I::Ai) => LIMITS | CLOCK,
        What::Island(I::Github) | What::Widget(I::Github) => GITHUB,
        What::Island(I::ScreenTime) | What::Widget(I::ScreenTime) => SCREEN | ICONS | VIEW,
        What::Island(I::Wallpaper) | What::Widget(I::Wallpaper) => WALL | ICONS,
        What::Island(I::Call) | What::Widget(I::Call) => CALL | SOUND | TIMER | ICONS,
        What::Island(I::Downloads) | What::Widget(I::Downloads) => DOWNLOADS,
        What::Widget(_) => VIEW,
        What::Player => MEDIA | ICONS | VIEW,
        What::Music => MEDIA | SOUND | ICONS | VIEW,
        What::Home => SOUND | MEDIA | TIMER | NOTES | ICONS | AGENDA | CLOCK | LISTS | EDIT | VIEW | UPDATE | LIMITS,
        What::Start | What::Search => SEARCH | ICONS | APPS | EDIT | VIEW,
        What::Calendar => AGENDA | CLOCK | EDIT | VIEW | WEATHER,
        What::Code => PILL | VIEW,
        What::Clips => LISTS | ICONS | EDIT | VIEW | CLOCK,
        What::Shot => PILL | LISTS | ICONS | VIEW,
        What::Update => UPDATE | VIEW,
        What::Switcher => VIEW | ICONS | EDIT,
        What::Quick(_) => SOUND | NET | POWER | TRAY | ICONS | VIEW | EDIT | TIMER,
        What::Weather | What::Map => WEATHER | VIEW,
        What::Calc => EDIT | VIEW,
        What::Notes | What::Spaces => LISTS | EDIT | VIEW | ICONS,
        What::Windows(_) => APPS | ICONS | PLAYERS | MEDIA,
        What::Files(_) => LISTS | ICONS,
        What::Carried(_) => APPS | ICONS,
        What::Menu(_) => VIEW,
        What::Tip(_) => 0,
        What::Note => NOTES | ICONS | PILL,
        What::Settings(_) | What::Welcome(_) => VIEW | EDIT | ICONS | UPDATE | MAIL | PHONE,
    }
}

/// What a surface is, in two parts: the panel around the list, and the list in it. The month
/// in Home is in neither: opening it only makes the panel taller, painted in place.
pub struct Key {
    shell: String,
    content: String,
}

/// How much of a surface a change replaces.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    /// The same list: paint in place.
    InPlace,
    /// The same panel, another list in it: the chrome stays, only the list cross-fades.
    Content,
    /// Another panel: the whole page cross-fades.
    Page,
}

pub fn change(old: &Key, new: &Key) -> Change {
    if old.shell != new.shell {
        Change::Page
    } else if old.content != new.content {
        Change::Content
    } else {
        Change::InPlace
    }
}

pub fn key(st: &State, w: &What) -> Key {
    use smooth_core::config::Island as I;
    let (shell, content) = match w {
        What::Island(I::Pill) => (
            match st.pill() {
                Pill::Media => format!("m{}", st.track.as_ref().map_or("", |t| t.title.as_str())),
                Pill::Shot => format!("s{}", st.shot.map_or(0, |s| s.id)),
                Pill::Toast => st.toast.as_ref().map_or(String::new(), |t| format!("t{}{}", t.note.id, t.note.title)),
                p => format!("{p:?}"),
            },
            String::new(),
        ),
        What::Island(i) => (format!("{i:?}"), String::new()),
        What::Player => ("player".into(), String::new()),
        What::Widget(I::Mail) => (format!("mail{}", mail::page(st)), String::new()),
        What::Widget(I::Phone) => (format!("phone{}", phone::page(st)), String::new()),
        What::Music => ("music".into(), String::new()),
        What::Home => ("home".into(), if st.cfg.home.tiles { "tiles".into() } else { format!("{:?}{}", st.tab, st.cfg.home.lists) }),
        What::Clips => ("clips".into(), format!("{:?}", st.sort)),
        // The results are chrome, not a list, and the panel changes size: a page change.
        What::Start => (format!("start{}", st.draft(Field::Search).is_empty()), format!("{:?}{}", st.folder, st.picking)),
        What::Update => (format!("update{:?}", std::mem::discriminant(&st.update.stage)), String::new()),
        What::Notes => (format!("notes{:?}", st.note), String::new()),
        What::Spaces => (format!("spaces{:?}", st.sites), String::new()),
        What::Note => (st.toast.as_ref().map_or(String::new(), |t| format!("n{}{}{}", t.note.id, t.note.title, t.note.body)), String::new()),
        What::Settings(p) => ("settings".into(), format!("{p:?} {}", settings::query(st).join(" "))),
        w => (format!("{w:?}"), String::new()),
    };
    Key { shell, content }
}

/// How much further from the edge everything on a panel is, the rounder its corners are: what stands in a corner would
/// otherwise seem to touch it.
fn room(st: &State, w: &What) -> f32 {
    if matches!(w, What::Island(_) | What::Tip(_) | What::Note | What::Menu(_) | What::Carried(_) | What::Player | What::Search | What::Map | What::Switcher | What::Welcome(_) | What::Settings(_)) {
        return 0.0;
    }
    ((radius(st, w, (400.0, 400.0)) - 29.0) * 0.6).max(0.0).round()
}
/// Size in units of the interface, before scaling.
pub fn size(st: &State, sh: &Shared, ctx: Ctx, w: &What) -> (f32, f32) {
    let e = 2.0 * room(st, w);
    let (wide, high) = inner_size(st, sh, Ctx { w: ctx.w - e, h: ctx.h - e, ..ctx }, w);
    (wide + e, high + e)
}
fn inner_size(st: &State, sh: &Shared, ctx: Ctx, w: &What) -> (f32, f32) {
    match w {
        What::Island(i) => bar::size(st, sh, ctx, *i),
        What::Home => home::size(st, ctx),
        What::Player => home::player_size(st),
        What::Music => home::music_size(st, ctx),
        What::Start => start::size(st, ctx),
        What::Search => start::search_size(st, ctx),
        What::Calendar => home::calendar_size(st),
        What::Code => bar::CODE_SIZE,
        What::Clips => clips::size(ctx),
        What::Shot => clips::shot_size(st),
        What::Update => update::size(st, sh, ctx),
        What::Switcher => switcher::size(st, ctx),
        What::Quick(q) => quick::size(st, ctx, *q),
        What::Map => map::size(ctx),
        What::Calc | What::Notes | What::Spaces => tools::size(st, ctx, w),
        What::Widget(smooth_core::config::Island::Mail) => mail::size(ctx),
        What::Widget(smooth_core::config::Island::Phone) => phone::size(ctx),
        What::Widget(_) | What::Weather | What::Windows(_) | What::Files(_) => widgets::size(st, ctx, w),
        What::Carried(_) => widgets::PREVIEW,
        What::Note => bar::note_size(st, sh),
        What::Menu(m) => menu::size(st, sh, ctx, m),
        What::Tip(t) => (sh.measure(t, 12.5, 400, None).0.min(420.0).ceil() + 22.0 + if swatch(t).is_some() { 22.0 } else { 0.0 }, 30.0),
        What::Settings(_) => settings::size(st, ctx),
        What::Welcome(_) => welcome::SIZE,
    }
}

/// Whether one simply takes the place of the other, as colours under a moving pointer do.
pub fn flows(a: &What, b: &What) -> bool {
    matches!((a, b), (What::Tip(a), What::Tip(b)) if swatch(a).is_some() && swatch(b).is_some())
}
/// A tip that names a colour shows it too.
fn swatch(t: &str) -> Option<smooth_core::color::Color> {
    t.starts_with('#').then(|| smooth_core::color::Color::parse(t)).flatten()
}

/// Panels that can come in as a wave. What is only there for a moment, or has to be there at once, does not.
pub fn unfolds(w: &What) -> bool {
    !matches!(w, What::Island(_) | What::Tip(_) | What::Menu(_) | What::Carried(_) | What::Note | What::Switcher | What::Windows(_) | What::Player)
}

/// Corner radius of the glass.
pub fn radius(st: &State, w: &What, (wide, h): (f32, f32)) -> f32 {
    // An island that stands is as round as one that lies.
    let h = if matches!(w, What::Island(_)) { h.min(wide) } else { h };
    let k = st.colors(w).round * st.design(w).panel();
    let r = match w {
        What::Island(_) => (h / 2.0).min(24.0),
        What::Menu(_) => 18.0,
        What::Note => 20.0,
        What::Carried(_) => 15.0,
        What::Tip(_) => 11.0,
        What::Widget(_) | What::Weather | What::Map | What::Windows(_) | What::Files(_) => 24.0,
        _ => 28.0,
    };
    (r * k).min(h / 2.0).min(44.0)
}

pub fn draw(ui: &mut Ui, w: &What) {
    if let Some(b) = ui.st.picture.as_ref().filter(|_| !matches!(w, What::Island(_) | What::Tip(_) | What::Note | What::Menu(_) | What::Carried(_))) {
        let a = ui.p.area();
        ui.p.image(b, a, radius(ui.st, w, (a.w, a.h)), ui.st.cfg.look.picture_strength);
    }
    let e = room(ui.st, w);
    if e > 0.0 {
        let (r, st, ctx) = (ui.p.area().inset(e, e), ui.st, ui.ctx);
        let mut out = Out::default();
        ui.p.inner(r, |p| {
            let mut ui = Ui::of(p, st, ctx, w);
            paint(&mut ui, w);
            out = ui.out;
        });
        out.shift(e, e);
        ui.out = out;
    } else {
        paint(ui, w);
    }
    if let Some((_, edge)) = ui.st.grown.as_ref().filter(|g| g.0 == *w) {
        way_back(ui, *edge);
    }
    fit(ui);
    // What fills all of a panel or of an island has its corners. Nobody draws that one: it is the glass itself.
    let a = ui.p.area();
    let own = radius(ui.st, w, (a.w, a.h));
    for s in &mut ui.out.spots {
        let r = s.lit.unwrap_or(s.r);
        if s.glow.is_some() && r.x < a.x + 2.0 && r.y < a.y + 2.0 && r.right() > a.right() - 2.0 && r.bottom() > a.bottom() - 2.0 {
            s.glow = Some(own);
        }
    }
}
fn paint(ui: &mut Ui, w: &What) {
    match w {
        What::Island(i) => bar::draw(ui, *i),
        What::Home => home::draw(ui),
        What::Player => home::player(ui),
        What::Music => home::music_panel(ui),
        What::Start => start::draw(ui),
        What::Search => start::search(ui),
        What::Calendar => home::calendar_panel(ui),
        What::Code => bar::code(ui),
        What::Clips => clips::draw(ui),
        What::Shot => clips::shot(ui),
        What::Update => update::draw(ui),
        What::Switcher => switcher::draw(ui),
        What::Quick(q) => quick::draw(ui, *q),
        What::Map => map::draw(ui),
        What::Calc | What::Notes | What::Spaces => tools::draw(ui, w),
        What::Widget(smooth_core::config::Island::Mail) => mail::draw(ui),
        What::Widget(smooth_core::config::Island::Phone) => phone::draw(ui),
        What::Widget(_) | What::Weather | What::Windows(_) | What::Files(_) | What::Carried(_) => widgets::draw(ui, w),
        What::Menu(m) => menu::draw(ui, m),
        What::Note => bar::note(ui),
        What::Tip(t) => {
            let mut a = ui.p.area();
            if let Some(c) = swatch(t) {
                a.cut_left(9.0);
                ui.p.fill(a.cut_left(16.0).center(16.0, 16.0), 5.0, c);
            }
            ui.center(t, a.inset(6.0, 0.0), 12.5, 400, ui.c.text)
        }
        What::Settings(p) => settings::draw(ui, *p),
        What::Welcome(n) => welcome::draw(ui, *n),
    }
}
/// A panel that has taken the place of its bubble covers that. A small grip at the edge brings the bar back.
fn way_back(ui: &mut Ui, edge: smooth_core::config::Edge) {
    use smooth_core::{config::Edge, rect};
    let (a, col) = (ui.p.area(), ui.c.text.alpha(0.34));
    let (bar, place) = match edge {
        Edge::Bottom => (rect(a.cx() - 21.0, a.bottom() - 8.0, 42.0, 4.0), rect(a.cx() - 60.0, a.bottom() - 14.0, 120.0, 14.0)),
        Edge::Top => (rect(a.cx() - 21.0, 4.0, 42.0, 4.0), rect(a.cx() - 60.0, 0.0, 120.0, 14.0)),
        Edge::Left => (rect(4.0, a.cy() - 21.0, 4.0, 42.0), rect(0.0, a.cy() - 60.0, 14.0, 120.0)),
        Edge::Right => (rect(a.right() - 8.0, a.cy() - 21.0, 4.0, 42.0), rect(a.right() - 14.0, a.cy() - 60.0, 14.0, 120.0)),
    };
    ui.p.fill(bar, 2.0, col);
    let s = ui.spot(place, "Back to the bar", 7.0, Act::Close);
    s.tip = Some("Back to the bar".into());
}
/// What lights up under the pointer has the shape of what lies there: a circle on a circle, square on a square.
fn fit(ui: &mut Ui) {
    for s in &mut ui.out.spots {
        if let Some(q) = s.glow.and_then(|_| ui.p.corners(s.lit.unwrap_or(s.r))) {
            s.glow = Some(q);
        }
    }
}

/// The scrolled part, if `draw` declared one. The area is as wide as the window onto it.
pub fn body(ui: &mut Ui, w: &What) {
    match w {
        What::Home => home::body(ui),
        What::Calc | What::Notes | What::Spaces => tools::body(ui, w),
        What::Music => {
            let (all, a) = (quick::beside_player(ui.st), ui.p.area());
            quick::volumes(ui, a, all)
        }
        What::Start => start::body(ui),
        What::Clips => clips::body(ui),
        What::Quick(q) => quick::body(ui, *q),
        What::Settings(p) => settings::body(ui, *p),
        What::Update => update::body(ui),
        What::Widget(smooth_core::config::Island::Mail) => mail::body(ui),
        What::Widget(smooth_core::config::Island::Phone) => phone::body(ui),
        What::Widget(_) | What::Weather | What::Windows(_) => widgets::body(ui, w),
        _ => {}
    }
    fit(ui);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_the_list_changes_under_the_same_chrome() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        let home = key(&st, &What::Home);
        st.tab = Tab::Todo;
        let todo = key(&st, &What::Home);
        assert_eq!(change(&home, &todo), Change::Content);
        assert_eq!(change(&key(&st, &What::Settings(Page::General)), &key(&st, &What::Settings(Page::Look))), Change::Content);
        let clips = key(&st, &What::Clips);
        st.sort = smooth_core::stash::Sort::Pictures;
        assert_eq!(change(&clips, &key(&st, &What::Clips)), Change::Content);
        assert_eq!(change(&key(&st, &What::Quick(Quick::Main)), &key(&st, &What::Quick(Quick::Wifi))), Change::Page);
        assert_eq!(change(&key(&st, &What::Welcome(0)), &key(&st, &What::Welcome(1))), Change::Page);
        assert_eq!(change(&home, &key(&st, &What::Settings(Page::General))), Change::Page);
    }
}
