//! The bar: the islands and the pill at rest.
use crate::state::*;
use crate::ui::*;
use smooth_compose::painter::Shared;
use smooth_compose::Align;
use smooth_core::agents::Phase;
use smooth_core::color::{Color, Palette};
use smooth_core::config::{Ai, Bar, Count, Detail, DiskShows, Edge, Island};
use smooth_core::date::{countdown, minutes, Date};
use smooth_core::feeds::Sky;
use smooth_core::i18n::{plural, span, tr, weekday_short};
use smooth_core::tasks::{extra, Extra, AFTER_PINS, BEFORE_FOLDERS};
use smooth_core::{rect, Rect};

pub const H: f32 = 40.0;
pub const PILL_H: f32 = 46.0;
/// The room for each app.
pub const SLOT: f32 = 42.0;
/// The room for a line between two of them.
const LINE_SLOT: f32 = 16.0;
const SPACE_SLOT: f32 = 26.0;
/// How much room something among the apps has.
pub fn slot(id: &str) -> f32 {
    match smooth_core::tasks::extra(id) {
        Some(smooth_core::tasks::Extra::Line) => LINE_SLOT,
        Some(smooth_core::tasks::Extra::Space) => SPACE_SLOT,
        _ => SLOT,
    }
}
/// Where an icon ends that stands in the bar, seen from the side away from the screen's edge.
fn foot(icon: f32) -> f32 {
    H / 2.0 - 1.0 + icon / 2.0
}
/// How much higher the background gets under the pointer, so that no icon ever comes out of it.
pub fn swell(st: &State) -> f32 {
    let b = &st.cfg.bar;
    if b.magnify && b.magnify_bar && st.look.animations { (b.icon_size * Bar::GROWTH - foot(b.icon_size) + 4.0).max(0.0).ceil() } else { 0.0 }
}
/// How large an icon gets under the pointer: as large as it is meant to be, or as the bar has room for.
pub fn growth(b: &Bar) -> f32 {
    if b.magnify_bar { Bar::GROWTH } else { Bar::GROWTH.min((foot(b.icon_size) - 2.0) / b.icon_size).max(1.0) }
}
/// The sprite of the mark, among those of the apps.
const START: &str = "start:";
/// How many buttons stand next to it.
pub fn beside_start(b: &Bar) -> usize {
    b.search as usize + b.task_view as usize
}
/// The dot under an app that is open, how wide it is under the pointer, and how its sprite is called.
const DOT: f32 = 4.0;
pub const DASH: f32 = 18.0;
pub const DOTS: &str = "dot:";
/// The picture of a screenshot in the pill.
const SHOT_H: f32 = 34.0;
const SHOT_GAP: f32 = 6.0;
pub const SHOT_ROUND: f32 = 10.0;
pub const CODE_SIZE: (f32, f32) = (400.0, 196.0);

/// Lays things out along the bar: from left to right, or `down`. Without a painter it only measures.
struct Flow<'u, 'a, 'p> {
    ui: Option<&'u mut Ui<'a, 'p>>,
    sh: &'u Shared,
    c: Palette,
    /// How far it has got, and how thick the island is.
    x: f32,
    h: f32,
    down: bool,
}
impl<'a, 'p> Flow<'_, 'a, 'p> {
    /// An island that stands is as wide as others are high, so texts have a line each.
    fn new<'u>(ui: Option<&'u mut Ui<'a, 'p>>, sh: &'u Shared, st: &State, i: Island) -> Flow<'u, 'a, 'p> {
        let down = st.cfg.bar.edge_of(i).upright() && (i != Island::Pill || !st.pill_lies());
        let h = match i {
            Island::Pill if down => PILL_H,
            Island::Pill => pill_height(st),
            _ => H,
        };
        Flow { ui, sh, c: st.paint(&What::Island(i)), x: 0.0, h, down }
    }
    fn size(&self) -> (f32, f32) {
        if self.down { (self.h, self.x.ceil()) } else { (self.x.ceil(), self.h) }
    }
    /// All from there to here, but not the outermost `side` of it.
    fn since(&self, from: f32, side: f32) -> Rect {
        if self.down { rect(side, from, self.h - 2.0 * side, self.x - from) } else { rect(from, side, self.x - from, self.h - 2.0 * side) }
    }
    fn add(&mut self, w: f32, f: impl FnOnce(&mut Ui<'a, 'p>, Rect)) {
        let r = if self.down { rect(0.0, self.x, self.h, w) } else { rect(self.x, 0.0, w, self.h) };
        if let Some(ui) = &mut self.ui {
            f(ui, r);
        }
        self.x += w;
    }
    fn gap(&mut self, w: f32) {
        self.x += w;
    }
    /// Between a sign and its number. They are closer below each other.
    fn step(&mut self, w: f32) {
        self.x += if self.down { 2.0 } else { w };
    }
    fn wide(&self, s: &str, size: f32, weight: u16) -> f32 {
        self.sh.measure(s, size, weight, None).0
    }
    fn text(&mut self, s: &str, size: f32, weight: u16, col: Color) {
        self.sized(s, s, size, weight, col);
    }
    /// Text in the space `like` would take, so that the island does not twitch with every digit.
    fn sized(&mut self, s: &str, like: &str, size: f32, weight: u16, col: Color) {
        let w = self.wide(s, size, weight).max(self.wide(like, size, weight));
        if self.down {
            // Smaller, if it has to be, but with the same height.
            let fit = ((self.h - 7.0) / w.max(1.0)).min(1.0);
            return self.add((size * 1.2).ceil(), |ui, r| ui.center(s, r, (size * fit * 4.0).floor().max(32.0) / 4.0, weight, col));
        }
        let w = w.ceil() + 1.0;
        self.add(w, |ui, r| ui.text(s, r, size, weight, col));
    }
    fn icon(&mut self, glyph: char, size: f32, col: Color) {
        self.add(size + 2.0, |ui, r| ui.p.icon(glyph, r, size, col));
    }
}

pub fn size(st: &State, sh: &Shared, ctx: Ctx, i: Island) -> (f32, f32) {
    let mut f = Flow::new(None, sh, st, i);
    island(&mut f, st, ctx, i);
    f.size()
}
/// How much of an upright bar the pill keeps, whatever it says and however large it is for that.
pub fn pill_slot(st: &State, sh: &Shared) -> f32 {
    let mut f = Flow { ui: None, sh, c: st.pal, x: 0.0, h: PILL_H, down: true };
    brief(&mut f, st, st.pill_rest());
    f.x.ceil()
}
pub fn pill_height(st: &State) -> f32 {
    match st.pill() {
        Pill::Toast => 62.0,
        _ => PILL_H,
    }
}
pub fn draw(ui: &mut Ui, i: Island) {
    let (st, ctx) = (ui.st, ui.ctx);
    let (sh, upright, tall) = (ui.p.shared(), st.cfg.bar.edge_of(i).upright(), ui.p.area().h);
    if st.marked == Some(i) {
        let a = ui.p.area().inset(1.0, 1.0);
        ui.out.ring = Some((a, super::radius(st, &What::Island(i), (ui.p.area().w, tall)) - 1.0));
    }
    if let Some(whole) = whole(st, i) {
        let a = ui.p.area();
        let s = ui.spot(a, &whole.0, a.h.min(a.w) / 2.0, whole.1);
        s.alt = Act::Open(What::Menu(Menu::Bar));
        s.detail = detail(st, i);
        s.take = match st.pill() {
            _ if i != Island::Pill => None,
            Pill::Shot => st.shot.map(|s| s.id),
            Pill::Toast => st.toast.as_ref().filter(|t| matches!(t.to, To::File(_))).map(|_| super::widgets::FROM_TOAST),
            _ => None,
        };
        // Without words on it, it says them when pointed at.
        s.tip = match i {
            Island::Ai if st.cfg.ai.detail == Detail::Rings => Some(s.detail.clone()),
            Island::ShowDesktop | Island::Phone => Some(s.label.clone()),
            // What there is no room for.
            Island::Pill => None,
            _ if upright && !s.detail.is_empty() => Some(format!("{} · {}", s.label, s.detail)),
            _ if upright => Some(s.label.clone()),
            _ => None,
        };
    }
    let mut f = Flow::new(None, sh, st, i);
    island(&mut f, st, ctx, i);
    let long = f.x;
    let mut f = Flow::new(Some(ui), sh, st, i);
    if f.down && i == Island::Pill {
        // It keeps its place on the bar, also with less to say than before.
        f.gap(((tall - long) / 2.0).max(0.0));
    }
    island(&mut f, st, ctx, i);
}

/// What an island says, in words.
fn detail(st: &State, i: Island) -> String {
    let s = &st.stats;
    match i {
        Island::Memory if s.mem_total > 0 => format!("{}, {}", percent(s.mem_used as f32 / s.mem_total as f32), bytes(s.mem_used)),
        Island::Cpu => percent(s.cpu),
        Island::Disk => s.disks.first().map_or(String::new(), |d| match st.cfg.bar.disk {
            DiskShows::Free => format!("{}: {}", d.letter, tr("{} free").replace("{}", &bytes(d.free))),
            DiskShows::Activity => format!("{}: {}", d.letter, tr("{} active").replace("{}", &percent(d.busy))),
        }),
        Island::Network => format!("{} {}, {} {}", tr("Download"), speed(s.down), tr("Upload"), speed(s.up)),
        Island::Ai => {
            let all: Vec<_> = on_bar(st).map(|(p, w)| format!("{} {}", p.name, percent(st.cfg.ai.shown(w.used / 100.0)))).collect();
            let what = if st.cfg.ai.count == Count::Left && !all.is_empty() { format!("{} ", tr("Left:")) } else { String::new() };
            what + &all.join(", ")
        }
        Island::ScreenTime => span(st.screen.total(Date::of(st.now))),
        Island::Downloads => st.downloads.first().map_or(String::new(), |d| format!("{}, {}", d.name, so_far(d))),
        _ => String::new(),
    }
}

/// Islands that are one big button: what they are called and what they open.
fn whole(st: &State, i: Island) -> Option<(String, Act)> {
    let w = |s: &'static str| Some((tr(s).to_string(), Act::Toggle(What::Widget(i))));
    match i {
        Island::Pill => Some(match st.pill() {
            Pill::Toast => said(st.toast.as_ref()?),
            Pill::Agents => match st.busy_agents()[..] {
                [a] => (format!("{}: {}", a.title, doing(a.phase)), Act::Agent(a.id.clone())),
                _ => ("T3 Code".into(), st.t3().map_or(Act::Toggle(What::Home), |a| Act::App(a.id.clone()))),
            },
            Pill::Shot => (tr("Screenshot").into(), Act::Open(What::Shot)),
            Pill::Code => (format!("{}: {}", tr("Copy"), st.code.as_ref()?.digits), Act::CopyCode),
            Pill::Media => (st.track.as_ref().map(|t| format!("{} – {}", t.title, t.artist))?, Act::Toggle(super::home::song_opens(st))),
            _ => (tr("Home").to_string(), Act::Toggle(What::Home)),
        }),
        Island::Memory => w("Memory"),
        Island::Cpu => w("Processor"),
        Island::Disk => w("Disks"),
        Island::Network => w("Network"),
        Island::Ai => w("AI limits"),
        Island::Github => w("GitHub"),
        Island::ScreenTime => w("Screen time"),
        Island::Wallpaper => w("Wallpaper"),
        Island::ShowDesktop => Some((super::settings::island_name(i).into(), Act::ShowDesktop)),
        Island::Downloads => Some(("Downloads".into(), Act::Toggle(What::Widget(i)))),
        Island::Alerts => Some((plural(st.unread() as u64, "notification", "notifications"), Act::Toggle(What::Widget(i)))),
        Island::Mail => Some((if st.mail.unread > 0 { format!("Mail, {} unread", st.mail.unread) } else { "Mail".into() }, Act::Toggle(What::Widget(i)))),
        Island::Phone => {
            let (how, n) = (super::phone::status(st).0.replace("  \u{b7}  ", ", "), st.phone_notes().count());
            Some((format!("iPhone. {how}{}", if n > 0 { format!(". {}", plural(n as u64, "notification", "notifications")) } else { String::new() }), Act::Toggle(What::Widget(i))))
        }
        Island::Status | Island::Clock | Island::Weather | Island::Cog | Island::Power | Island::Apps | Island::Tray | Island::Call => None,
    }
}

/// Open it, or show where a program is that has come from the internet.
pub fn file(f: &str) -> Act {
    if smooth_core::downloads::is_program(f) { Act::Reveal(f.into()) } else { Act::Url(f.into()) }
}
/// A notification in words, and where a click on it leads.
fn said(t: &Toast) -> (String, Act) {
    let act = match &t.to {
        To::Sender => Act::NoteOpen(t.note.id),
        To::Thread(id) => Act::Agent(id.clone()),
        To::Update => Act::Open(What::Update),
        To::Spaces => Act::SpaceOpen(usize::MAX),
        To::File(f) => file(f),
        To::Mail(u) => Act::MailOpen(*u),
        To::Phone => Act::PhoneAnswer(Some(t.note.id)),
    };
    (format!("{}: {}. {}", t.note.app, t.note.title, t.note.body), act)
}
/// Who it is from: a face, an app, a colour that was picked, or we.
fn from(ui: &Ui, n: &smooth_platform::notify::Note, r: Rect) {
    match Color::parse(&n.body) {
        _ if !n.aumid.is_empty() || n.face.is_some() => ui.sender(n, r),
        Some(picked) => ui.p.fill(r.inset(2.0, 2.0), ui.lit_round(9.0), picked),
        None if n.app == smooth_core::APP => super::welcome::mark(ui, r.center(26.0, 26.0)),
        None => ui.p.icon(match n.app.as_str() { "Downloads" => g::DOWNLOAD, "Mail" => g::MAIL, _ => g::BELL }, r, 20.0, ui.c.dim),
    }
}

/// The same at the corner of the screen, with more room for what is said.
const NOTE_W: f32 = 372.0;
const NOTE_TEXT: Rect = Rect { x: 70.0, y: 13.0, w: NOTE_W - 70.0 - 54.0, h: 0.0 };
const NOTE_LINES: f32 = 3.0;
fn note_text(sh: &Shared, body: &str) -> f32 {
    if body.is_empty() { 0.0 } else { sh.measure(body, 12.5, 400, Some(NOTE_TEXT.w)).1.min(17.0 * NOTE_LINES) }
}
pub fn note_size(st: &State, sh: &Shared) -> (f32, f32) {
    let body = st.toast.as_ref().map_or(0.0, |t| note_text(sh, &t.note.body));
    (NOTE_W, (NOTE_TEXT.y * 2.0 + 17.0 + 20.0 + 2.0 + body).ceil().max(72.0) + note_foot(st))
}
/// Room for buttons below the words.
fn note_foot(st: &State) -> f32 {
    if st.toast.as_ref().is_some_and(|t| answers(st, t) || !ringing(st, t).is_empty()) { 42.0 } else { 0.0 }
}
pub fn note(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let Some(t) = &st.toast else { return };
    let (n, all) = (&t.note, ui.p.area());
    let (label, act) = said(t);
    ui.spot(all, &label, 0.0, act);
    from(ui, n, rect(16.0, 16.0, 38.0, 38.0));
    let a = NOTE_TEXT;
    ui.text(&n.app, rect(a.x, a.y, a.w, 17.0), 11.5, 400, c.dim);
    ui.text(if n.title.is_empty() { &n.app } else { &n.title }, rect(a.x, a.y + 17.0, a.w, 20.0), 14.0, 600, c.text);
    if !n.body.is_empty() {
        let q = rect(a.x, a.y + 39.0, a.w, all.h - note_foot(st) - a.y * 2.0 - 39.0 + 1.0);
        ui.p.clip(rect(q.x, q.y, q.w, q.h + 2.0));
        ui.para(&n.body, q, 12.5, c.dim);
        ui.p.unclip();
    }
    let mut foot = rect(a.x, all.h - 46.0, all.w - a.x - 16.0, 32.0);
    for (i, l, good) in ringing(st, t) {
        let w = (ui.p.measure(l, 13.0, 600) + 32.0).ceil().min(foot.w);
        ui.button(foot.cut_left(w), None, l, if good { Kind::Primary } else { Kind::Normal }, Act::PhonePress(n.id, i));
        foot.cut_left(8.0);
    }
    if answers(st, t) {
        ui.button(foot.cut_left(84.0), Some(g::REPLY), "Reply", Kind::Normal, Act::PhoneAnswer(Some(n.id)));
    }
    // How long it is still there runs around the way to close it.
    let b = rect(all.w - 46.0, 14.0, 32.0, 32.0);
    ui.out.sprites.push(Sprite { key: "fuse".into(), r: b.center(30.0, 30.0), draw: Drawn::Fuse(t.left(), c.accent, c.track), badge: None, magnify: false });
    ui.icon_button(b.center(24.0, 24.0), g::CLOSE, tr("Dismiss"), Act::NoteDismiss(n.id)).glow = Some(12.0);
}

/// The AI accounts on the bar, each with the limit that stands for it.
fn on_bar(st: &State) -> impl Iterator<Item = (&smooth_core::usage::Plan, smooth_core::usage::Window)> {
    let seats = smooth_core::usage::seats(&st.cfg.ai, &st.accounts);
    st.accounts.iter().zip(seats).filter(|x| x.1 == smooth_core::config::Seat::Bar).filter_map(|(p, _)| Some((p, p.main(st.cfg.ai.number, utc(st))?)))
}

pub fn percent(v: f32) -> String {
    smooth_core::i18n::percent((v.clamp(0.0, 1.0) * 100.0).round() as u32)
}
pub fn load_color(c: &Palette, v: f32) -> Color {
    if v > 0.92 {
        c.bad
    } else if v > 0.8 {
        c.warn
    } else {
        c.accent
    }
}
/// The empty part next to it. That is all there is to see of a limit with nothing left, so it has to say so.
pub fn load_track(c: &Palette, v: f32) -> Color {
    if v > 0.8 {
        load_color(c, v).alpha(0.3)
    } else {
        c.track
    }
}
/// How far a limit is used, in words.
pub fn limit(ai: &Ai, used: f32) -> String {
    let p = percent(ai.shown(used / 100.0));
    match ai.count {
        Count::Left => tr("{} left").replace("{}", &p),
        Count::Used => p,
    }
}
pub fn speed(v: f64) -> String {
    format!("{}{}", bytes(v as u64), tr("/s"))
}

fn gauge(f: &mut Flow, v: f32, glyph: char) {
    let c = f.c;
    f.add(24.0, |ui, r| {
        ui.p.ring(r.cx(), r.cy(), 11.0, 2.4, v, load_color(&c, v), c.track);
        ui.p.icon(glyph, r, 10.0, c.dim);
    });
}

pub fn sky_glyph(s: Sky, day: bool) -> &'static str {
    match s {
        Sky::Clear if day => "☀️",
        Sky::Clear => "🌙",
        Sky::Partly if day => "⛅",
        Sky::Partly | Sky::Cloudy => "☁️",
        Sky::Fog => "🌫️",
        Sky::Rain => "🌧️",
        Sky::Snow => "🌨️",
        Sky::Storm => "⛈️",
    }
}
pub fn degrees(st: &State, t: f32) -> String {
    let t = if st.cfg.weather.units == smooth_core::config::Units::Fahrenheit { t * 1.8 + 32.0 } else { t };
    format!("{}°", t.round() as i32)
}
pub fn net_glyph(st: &State) -> char {
    let n = &st.net;
    if n.name.is_empty() {
        g::OFFLINE
    } else if n.wireless {
        g::WIFI[n.bars.min(4) as usize]
    } else {
        g::ETHERNET
    }
}
pub fn volume_glyph(st: &State) -> char {
    let s = &st.sound;
    match (s.volume * 100.0) as u32 {
        _ if s.muted => g::MUTE,
        0 => g::VOLUME[0],
        1..=33 => g::VOLUME[1],
        34..=66 => g::VOLUME[2],
        _ => g::VOLUME[3],
    }
}
pub fn battery_glyph(b: &smooth_platform::power::Battery) -> char {
    let i = (b.percent as usize + 5) / 10;
    if b.plugged {
        g::CHARGING[i.min(10)]
    } else {
        g::BATTERY[i.min(10)]
    }
}

fn pinned_tray(st: &State) -> impl Iterator<Item = usize> + '_ {
    st.cfg.bar.tray_pins.iter().filter_map(|key| st.tray.iter().position(|t| t.available() && t.pin_key == *key))
}

fn tray(f: &mut Flow, st: &State, ctx: Ctx) {
    let pins: Vec<_> = pinned_tray(st).collect();
    if pins.is_empty() {
        return;
    }
    let slots = ((st.cfg.bar.edge_of(Island::Tray).turn((ctx.w, ctx.h)).0 * 0.18 / 32.0) as usize).max(2);
    let visible = if pins.len() > slots { slots - 1 } else { pins.len() };
    f.gap(5.0);
    for &i in &pins[..visible] {
        f.add(32.0, |ui, r| super::quick::tray_icon(ui, i, r.center(32.0, 32.0)));
    }
    if visible < pins.len() {
        f.add(36.0, |ui, r| {
            let q = r.center(36.0, 32.0);
            ui.center(&format!("+{}", pins.len() - visible), q, 12.0, 600, ui.c.dim);
            ui.spot(q, tr("In the background"), 11.0, Act::Open(What::Quick(Quick::Main)));
        });
    }
    f.gap(5.0);
}

fn island(f: &mut Flow, st: &State, ctx: Ctx, i: Island) {
    let c = f.c;
    let day = Date::of(st.now);
    match i {
        Island::Pill if f.down => return brief(f, st, st.pill()),
        Island::Pill => return pill(f, st),
        Island::Apps => return apps(f, st, ctx),
        Island::Tray => return tray(f, st, ctx),
        Island::Call => return call(f, st),
        Island::Downloads => return downloads(f, st),
        Island::Alerts => return alerts(f, st),
        Island::Mail => return post(f, st),
        Island::Phone => return phone(f, st),
        Island::ShowDesktop => return f.add(H, |ui, r| ui.p.icon(g::SCREEN, r, 18.0, c.text)),
        Island::Status | Island::Clock | Island::Weather | Island::Cog | Island::Power => {
            // Together, or the quick settings here and the rest there.
            // In a bar that was taken apart each of them is only what it is called.
            let apart = st.cfg.bar.apart;
            let (quick, clock) = (i == Island::Status, i == Island::Clock || i == Island::Status && !st.cfg.bar.own_clock);
            let (sky, cog, power) = if apart { (i == Island::Weather, i == Island::Cog, i == Island::Power) } else { (clock && st.cfg.bar.sky, clock && st.cfg.bar.cog, clock && st.cfg.bar.power) };
            // Next to others on the same glass there is no need for so much room.
            let (before, after) = if apart { near(st, i) } else { (false, false) };
            f.gap(if before { 1.0 } else { 6.0 });
            let chunk = |f: &mut Flow, label: &str, detail: String, act: Act, draw: &mut dyn FnMut(&mut Flow)| {
                let from = f.x;
                // The clickable area goes under what is drawn, so reserve it first.
                let side = if f.down { 7.0 } else { 9.0 };
                f.gap(side);
                draw(f);
                f.gap(side);
                let r = f.since(from, 4.0);
                if let Some(ui) = &mut f.ui {
                    let s = ui.spot(r, label, 16.0, act);
                    s.alt = Act::Open(What::Menu(Menu::Bar));
                    s.detail = detail;
                }
            };
            if let Some(w) = st.weather.as_ref().filter(|_| sky) {
                chunk(f, tr("Weather"), degrees(st, w.temp), Act::Toggle(What::Weather), &mut |f| {
                    f.text(sky_glyph(w.sky, w.day), 14.0, 400, c.text);
                    f.step(5.0);
                    f.text(&degrees(st, w.temp), 13.0, 600, c.text);
                });
            }
            if quick {
                let now = format!("{}, {}", if st.net.name.is_empty() { tr("Not connected") } else { &st.net.name }, percent(st.sound.volume));
                chunk(f, tr("Quick settings"), now, Act::Toggle(What::Quick(Quick::Main)), &mut |f| {
                    if !st.in_use.microphone.is_empty() {
                        f.icon(g::MIC, 13.0, c.warn);
                        f.gap(7.0);
                    }
                    if !st.in_use.camera.is_empty() {
                        f.icon(g::CAMERA, 13.0, c.good);
                        f.gap(7.0);
                    }
                    f.icon(net_glyph(st), 15.0, if st.net.online { c.text } else { c.dim });
                    f.gap(8.0);
                    f.icon(volume_glyph(st), 15.0, if st.sound.muted { c.dim } else { c.text });
                    if let Some(b) = &st.battery {
                        f.gap(8.0);
                        f.icon(battery_glyph(b), 17.0, if b.percent <= 10 && !b.plugged { c.bad } else { c.text });
                        f.step(3.0);
                        f.sized(&smooth_core::i18n::percent(b.percent), "88%", if f.down { 11.0 } else { 12.5 }, 400, c.dim);
                    }
                    // Two switches: there is more behind this than sound and network.
                    f.gap(9.0);
                    f.add(17.0, |ui, r| controls(ui, r, c.text));
                });
            }
            if clock {
            let now = smooth_core::i18n::long_date(day) + ", " + &st.clock(minutes(st.now));
            chunk(f, tr("Calendar"), now, Act::Toggle(What::Calendar), &mut |f| {
                if f.down {
                    let date = if st.cfg.general.date { format!("{} {}", weekday_short(day.weekday()), day.d) } else { String::new() };
                    return lines(f, &st.clock(minutes(st.now)), &date);
                }
                if st.cfg.general.date {
                    f.text(&format!("{} {}", weekday_short(day.weekday()), day.d), 13.0, 400, c.dim);
                    f.gap(7.0);
                }
                f.sized(&st.clock(minutes(st.now)), &st.clock(20 * 60), 13.5, 600, c.text);
            });
            }
            if cog {
                chunk(f, tr("Settings"), String::new(), Act::Toggle(What::Settings(Page::General)), &mut |f| f.icon(g::SETTINGS, 15.0, c.dim));
            }
            if power {
                chunk(f, tr("Power"), String::new(), Act::Open(What::Menu(Menu::Power)), &mut |f| f.icon(g::POWER, 15.0, c.dim));
            }
            f.gap(if after { 1.0 } else { 6.0 });
            return;
        }
        _ => {}
    }
    if f.down {
        f.gap(8.0);
        short(f, st, i);
        f.gap(9.0);
        return;
    }
    f.gap(10.0);
    match i {
        Island::Memory => {
            let s = &st.stats;
            let v = if s.mem_total > 0 { s.mem_used as f32 / s.mem_total as f32 } else { 0.0 };
            gauge(f, v, g::MEMORY);
            f.gap(8.0);
            f.sized(&percent(v), "88%", 13.0, 600, c.text);
            f.gap(6.0);
            f.sized(&bytes(s.mem_used), &bytes(s.mem_total), 12.5, 400, c.dim);
        }
        Island::Cpu => {
            let v = st.stats.cpu;
            f.icon(g::CPU, 15.0, c.dim);
            f.gap(7.0);
            f.sized(&percent(v), "88%", 13.0, 600, c.text);
            f.gap(8.0);
            f.add(52.0, |ui, r| {
                let mut h: Vec<f32> = st.cpu.iter().copied().collect();
                while h.len() < 30 {
                    h.insert(0, 0.0);
                }
                ui.p.chart(rect(r.x, 11.0, r.w, r.h - 22.0), &h[h.len() - 30..], 1.6, load_color(&c, v), true);
            });
        }
        Island::Disk => {
            let d = st.stats.disks.first().cloned().unwrap_or_default();
            match st.cfg.bar.disk {
                DiskShows::Free => {
                    let v = if d.total > 0 { 1.0 - d.free as f32 / d.total as f32 } else { 0.0 };
                    gauge(f, v, g::DISK);
                    f.gap(8.0);
                    f.text(&bytes(d.free), 13.0, 600, c.text);
                    f.gap(5.0);
                    f.text(tr("free"), 12.5, 400, c.dim);
                }
                DiskShows::Activity => {
                    gauge(f, d.busy, g::DISK);
                    f.gap(8.0);
                    f.sized(&percent(d.busy), "88%", 13.0, 600, c.text);
                }
            }
        }
        Island::Network => {
            for (glyph, v) in [('↓', st.stats.down), ('↑', st.stats.up)] {
                f.text(&glyph.to_string(), 13.0, 600, c.accent);
                f.gap(4.0);
                f.sized(&speed(v), "88.8 MB/s", 12.5, 400, c.text);
                f.gap(if glyph == '↓' { 8.0 } else { 0.0 });
            }
        }
        Island::Ai => {
            let mut any = false;
            let cfg = &st.cfg.ai;
            if cfg.detail == Detail::Rings && on_bar(st).next().is_some() {
                // One small thing, quiet until a limit is nearly used up. The rest is a click away.
                f.x = (f.h - 24.0) / 2.0;
                f.add(24.0, |ui, r| {
                    for (i, (_, w)) in on_bar(st).take(3).enumerate() {
                        let v = w.used / 100.0;
                        ui.p.ring(r.cx(), r.cy(), 10.6 - 3.7 * i as f32, 2.3, cfg.shown(v), if v > 0.8 { load_color(&c, v) } else { c.dim }, load_track(&c, v));
                    }
                });
                f.x += (f.h - 24.0) / 2.0;
                return;
            }
            for (p, w) in on_bar(st) {
                let v = w.used / 100.0;
                let shown = cfg.shown(v);
                f.gap(if any { 12.0 } else { 0.0 });
                any = true;
                f.add(20.0, |ui, r| ui.p.ring(r.cx(), r.cy(), 8.5, 3.0, shown, load_color(&c, v), load_track(&c, v)));
                f.gap(7.0);
                if cfg.detail == Detail::Names {
                    f.text(&p.name, 12.5, 400, c.dim);
                    f.gap(5.0);
                }
                f.sized(&percent(shown), "88%", 13.0, 600, c.text);
            }
            if !any {
                f.icon(g::BOLT, 14.0, c.dim);
                f.gap(7.0);
                f.text(tr("AI limits"), 12.5, 400, c.dim);
            }
        }
        Island::Github => {
            let today = st.github.iter().find(|d| d.0 == day).map_or(0, |d| d.2);
            f.icon(g::CODE, 14.0, c.dim);
            f.gap(8.0);
            f.text(&today.to_string(), 13.0, 600, c.text);
            f.gap(5.0);
            f.text(tr("today"), 12.5, 400, c.dim);
            f.gap(9.0);
            for i in (0..7).rev() {
                let level = st.github.iter().find(|d| d.0 == day.add(-i)).map_or(0, |d| d.1);
                f.add(10.0, |ui, r| ui.p.fill(r.center(10.0, 10.0), 3.0, level_color(&c, level)));
                f.gap(if i > 0 { 3.0 } else { 0.0 });
            }
        }
        Island::ScreenTime => {
            for (id, _) in st.screen.top(day, 3) {
                f.add(20.0, |ui, r| ui.picture(&IconRef::App(id), r.center(20.0, 20.0)));
                f.gap(3.0);
            }
            f.gap(5.0);
            f.text(&span(st.screen.total(day)), 13.0, 600, c.text);
        }
        Island::Wallpaper => {
            f.x = 5.0;
            f.add(74.0, |ui, r| {
                let r = r.inset(0.0, 5.0);
                match &st.wallpaper {
                    Some(b) => ui.p.image(b, r, ui.lit_round(r.h / 2.0), 1.0),
                    None => ui.p.fill(r, ui.lit_round(r.h / 2.0), c.track),
                }
            });
            f.gap(5.0);
            return;
        }
        _ => {}
    }
    f.gap(14.0);
}

/// Seconds since 1970 in UTC; the state keeps local time.
pub fn utc(_: &State) -> i64 {
    smooth_platform::util::now()
}
pub fn level_color(c: &Palette, level: u8) -> Color {
    match level {
        0 => c.track,
        n => c.accent.alpha([0.35, 0.55, 0.78, 1.0][(n as usize - 1).min(3)]),
    }
}

/// Something in the middle of `r` that is so long along the bar, and so deep across it.
fn cell(r: Rect, edge: Edge, len: f32, deep: f32) -> Rect {
    let (w, h) = edge.turn((len, deep));
    r.center(w, h)
}
/// The place of a mark in the middle of `r` along the bar. Icons grow away from the edge of the screen, so it is on the
/// side of the edge, wherever that is upright.
fn mark(r: Rect, edge: Edge, len: f32, thick: f32) -> Rect {
    match edge {
        Edge::Left => rect(r.x + 6.4 - thick, r.cy() - len / 2.0, thick, len),
        Edge::Right => rect(r.right() - 6.4, r.cy() - len / 2.0, thick, len),
        _ => rect(r.cx() - len / 2.0, r.bottom() - 6.4, len, thick),
    }
}

fn apps(f: &mut Flow, st: &State, ctx: Ctx) {
    let c = f.c;
    let (icon, edge) = (st.cfg.bar.icon_size, st.cfg.bar.edge_of(Island::Apps));
    f.gap(5.0);
    f.add(SLOT, |ui, r| {
        let a = r.center(36.0, 32.0);
        ui.out.sprites.push(Sprite { key: START.into(), r: a.center(icon, icon), draw: Drawn::Mark, badge: None, magnify: true });
        let s = ui.spot(a, tr("Start"), 11.0, Act::Toggle(What::Start));
        // Growing says enough. There is nothing behind an icon.
        s.glow = None;
        s.alt = Act::Open(What::Menu(Menu::Power));
        s.pic = Some(START.into());
    });
    for (on, key, glyph, name, act) in [(st.cfg.bar.search, "search:", g::SEARCH, tr("Search"), Act::Toggle(What::Search)), (st.cfg.bar.task_view, "tasks:", g::TASKS, "Task View", Act::TaskView)] {
        if on {
            f.add(SLOT, |ui, r| {
                let a = r.center(36.0, 32.0);
                ui.out.sprites.push(Sprite { key: key.into(), r: a.center(icon, icon), draw: Drawn::Sign(glyph, c.text), badge: None, magnify: true });
                let s = ui.spot(a, name, 11.0, act);
                s.glow = None;
                s.alt = Act::Open(What::Menu(Menu::Bar));
                (s.pic, s.tip) = (Some(key.into()), Some(name.into()));
            });
        }
    }
    let [first, rest, last] = st.split(ctx);
    let more = |f: &mut Flow| {
        if rest.is_empty() {
            return;
        }
        f.add(SLOT, |ui, r| {
            let alert = rest.iter().any(|t| st.alert(t));
            ui.p.icon(g::MORE, r, 16.0, if alert { c.warn } else { c.dim });
            ui.spot(r.center(36.0, 32.0), tr("More apps"), 11.0, Act::Toggle(What::Widget(Island::Apps)));
        });
    };
    let n = first.len();
    for (i, t) in first.iter().chain(&last).enumerate() {
        if i == n {
            more(f);
        }
        let own = [AFTER_PINS, BEFORE_FOLDERS].contains(&t.id.as_str());
        if own {
            f.add(LINE_SLOT, |ui, r| {
                ui.out.sprites.push(Sprite { key: t.id.clone(), r: cell(r, edge, 4.0, 22.0), draw: Drawn::Rule(c.text.alpha(0.3)), badge: None, magnify: false });
                let s = ui.spot(cell(r, edge, LINE_SLOT, 36.0), "Divider", 5.0, Act::None);
                s.glow = None;
                s.alt = Act::Open(What::Menu(Menu::Bar));
                s.pic = Some(t.id.clone());
            });
            continue;
        }
        if extra(&t.id) == Some(Extra::Space) {
            f.add(SPACE_SLOT, |ui, r| {
                let s = ui.spot(cell(r, edge, SPACE_SLOT, 36.0), "Spacer", 5.0, Act::None);
                s.glow = None;
                s.alt = Act::Open(What::Menu(Menu::App(t.id.clone())));
                s.drag = Some(t.id.clone());
                s.pic = s.drag.clone();
                // Only while it is being moved there is something to see.
                let held = if st.over_space { 0.25 } else { 0.0 };
                ui.out.sprites.push(Sprite { key: t.id.clone(), r: cell(r, edge, 4.0, 4.0), draw: Drawn::Dot(c.text.alpha(held)), badge: None, magnify: false });
            });
            continue;
        }
        if extra(&t.id) == Some(Extra::Line) {
            f.add(LINE_SLOT, |ui, r| {
                let s = ui.spot(cell(r, edge, LINE_SLOT, 36.0), "Divider", 5.0, Act::None);
                s.glow = None;
                s.alt = Act::Open(What::Menu(Menu::App(t.id.clone())));
                s.drag = Some(t.id.clone());
                s.pic = s.drag.clone();
                ui.out.sprites.push(Sprite { key: t.id.clone(), r: cell(r, edge, 4.0, 22.0), draw: Drawn::Rule(c.text.alpha(0.3)), badge: None, magnify: false });
            });
            continue;
        }
        f.add(SLOT, |ui, r| {
            // Where a file would go that is let go now.
            if st.aim.as_ref() == Some(&t.id) {
                let q = ui.lit_round(11.0);
                ui.p.fill(cell(r, edge, SLOT - 2.0, 36.0), q, c.accent.alpha(0.3));
                ui.p.stroke(cell(r, edge, SLOT - 3.0, 35.0), q, 1.5, c.accent);
            }
            let name = st.app_name(&t.id);
            let on = t.windows.contains(&st.active);
            let alert = st.alert(t);
            let open = if t.windows.is_empty() { String::new() } else { format!(", {}", plural(t.windows.len() as u64, "window", "windows")) };
            // A little away from the mark next to it.
            let (dx, dy) = if edge.upright() { edge.inward(1.0) } else { (0.0, -1.0) };
            let pic = r.center(icon, icon).offset(dx, dy);
            let s = ui.spot(cell(r, edge, SLOT, 36.0), &format!("{name}{open}"), 11.0, Act::App(t.id.clone()));
            s.glow = None;
            s.alt = Act::Open(What::Menu(Menu::App(t.id.clone())));
            s.tip = Some(name.clone());
            s.drag = Some(t.id.clone());
            s.pic = s.drag.clone();
            let full = format!("{}{}", t.id, crate::icons::FULL);
            let own = if t.id == smooth_core::tasks::BIN && st.bin.is_some_and(|b| b.items > 0) { &full } else { &t.id };
            let key = st.cfg.bar.icons.get(&t.id).unwrap_or(own);
            let badge = st.badge(t);
            let progress = st.progress(t);
            if let Some(p) = progress {
                s.tip = Some(format!("{name} · {}", smooth_core::i18n::percent(p.percent)));
            }
            let draw = match ui.st.icon(key) {
                Some(b) => Drawn::Icon(b, 1.0),
                None => Drawn::Letter(name),
            };
            ui.out.sprites.push(Sprite { key: t.id.clone(), r: pic, draw, badge, magnify: true });
            if let Some(p) = progress {
                // A line below it that fills up.
                use smooth_platform::tray::Pace;
                let col = match p.pace {
                    Pace::Going => c.accent,
                    Pace::Paused => c.warn,
                    Pace::Failed => c.bad,
                };
                let line = |w: f32| rect(pic.x, if edge.upright() { pic.bottom() + 2.0 } else { r.bottom() - 6.0 }, w, 3.2);
                let mut add = |key: String, w, col| ui.out.sprites.push(Sprite { key, r: line(w), draw: Drawn::Dot(col), badge: None, magnify: false });
                // Each goes beneath the ones before.
                add(format!("far:{}", t.id), (pic.w * p.percent as f32 / 100.0).max(4.0), col);
                add(format!("all:{}", t.id), pic.w, c.text.alpha(0.18));
            } else if !t.windows.is_empty() {
                // A dot says that it is open. Under the pointer the page stretches it into a bar.
                let col = if alert {
                    c.warn
                } else if on {
                    c.accent
                } else {
                    c.faint
                };
                ui.out.sprites.push(Sprite { key: format!("{DOTS}{}", t.id), r: mark(r, edge, DOT, DOT), draw: Drawn::Dot(col), badge: None, magnify: false });
            }
        });
    }
    if last.is_empty() {
        more(f);
    }
    f.gap(5.0);
}

/// How much of it there is: a part of all where that is known.
pub fn so_far(d: &smooth_core::downloads::Download) -> String {
    match (d.done, d.total) {
        (true, _) => "Finished".into(),
        (_, Some(t)) => format!("{} / {}", bytes(d.have), bytes(t)),
        _ => bytes(d.have),
    }
}
/// A ring that fills. Without an end to go by, a piece of it wanders on with every few megabytes.
pub fn progress(ui: &Ui, r: Rect, q: f32, w: f32, d: &smooth_core::downloads::Download) {
    let c = ui.c;
    let col = if d.done { c.good } else { c.accent };
    match d.part() {
        Some(v) => ui.p.ring(r.cx(), r.cy(), q, w, v.max(0.02), col, c.track),
        None => {
            ui.p.ring(r.cx(), r.cy(), q, w, 0.0, c.track, c.track);
            let from = (d.have as f64 / 24e6).fract() as f32;
            ui.p.arc(r.cx(), r.cy(), q, w, from, from + 0.3, col);
        }
    }
}
fn downloads(f: &mut Flow, st: &State) {
    let c = f.c;
    let Some(d) = st.downloads.iter().find(|d| !d.done).or(st.downloads.first()) else { return };
    f.gap(if f.down { 8.0 } else { 9.0 });
    f.add(24.0, |ui, r| {
        progress(ui, r, 11.0, 2.4, d);
        ui.p.icon(if d.done { g::CHECK } else { g::DOWNLOAD }, r, 10.5, if d.done { c.good } else { c.text });
    });
    f.step(8.0);
    match d.part() {
        _ if d.done => f.text("Done", 13.0, 600, c.text),
        Some(v) => f.sized(&percent(v), "88%", 13.0, 600, c.text),
        None => f.sized(&bytes(d.have), "888 MB", 13.0, 600, c.text),
    }
    let more = st.downloads.len() - 1;
    if more > 0 {
        f.step(6.0);
        f.text(&format!("+{more}"), 12.5, 400, c.dim);
    }
    f.gap(if f.down { 9.0 } else { 13.0 });
}
/// Who has sent something, the newest first, and how much there is.
fn alerts(f: &mut Flow, st: &State) {
    let c = f.c;
    let n = st.unread();
    // The bell is always there, so nothing on the bar moves aside when the first one comes.
    if n == 0 {
        f.gap(if f.down { 10.0 } else { 13.0 });
        f.icon(if st.quiet() { g::MOON } else { g::BELL }, 15.0, c.dim);
        f.gap(if f.down { 9.0 } else { 13.0 });
        return;
    }
    let mut who: Vec<&smooth_platform::notify::Note> = vec![];
    for n in &st.notes {
        if who.len() < 3 && !who.iter().any(|w| st.sender(w) == st.sender(n)) {
            who.push(n);
        }
    }
    f.gap(11.0);
    if st.quiet() {
        f.icon(g::MOON, 13.0, c.dim);
        f.gap(7.0);
    }
    for n in who {
        f.add(20.0, |ui, r| ui.picture(&if n.aumid.is_empty() { IconRef::Glyph(g::BELL) } else { IconRef::App(st.sender(n)) }, r.center(19.0, 19.0)));
        f.gap(5.0);
    }
    f.gap(if f.down { 0.0 } else { 3.0 });
    f.text(&n.to_string(), 13.0, 600, c.text);
    f.gap(if f.down { 9.0 } else { 14.0 });
}
/// Two switches, one on and one off.
fn controls(ui: &Ui, r: Rect, col: Color) {
    let a = r.center(15.0, 14.0);
    for (y, on) in [(a.y, true), (a.y + 8.0, false)] {
        let q = rect(a.x, y, a.w, 6.0);
        if on {
            ui.p.fill(q, 3.0, col.alpha(col.a * 0.42));
        } else {
            ui.p.stroke(q.inset(0.6, 0.6), 2.4, 1.2, col.alpha(col.a * 0.62));
        }
        ui.p.circle(if on { q.right() - 3.0 } else { q.x + 3.0 }, q.cy(), 3.0, col);
    }
}
/// How much mail nobody has read yet.
fn post(f: &mut Flow, st: &State) {
    if !super::mail::there(st) {
        return;
    }
    let c = f.c;
    let bad = matches!(st.mail.line, crate::post::Line::Refused(_));
    f.gap(if f.down { 10.0 } else { 13.0 });
    f.icon(g::MAIL, 16.0, if bad { c.warn } else { c.text });
    if st.mail.unread > 0 && !bad {
        f.step(7.0);
        f.text(&super::mail::count(st.mail.unread, 99), 13.0, 600, c.text);
    }
    f.gap(if f.down { 9.0 } else { 13.0 });
}
/// The iPhone: whether it is connected, its battery, and whether it has something to say.
fn phone(f: &mut Flow, st: &State) {
    if !super::phone::there(st) {
        return;
    }
    let c = f.c;
    let (well, news) = (super::phone::status(st).1, st.phone_notes().next().is_some());
    f.gap(if f.down { 9.0 } else { 12.0 });
    if let Some(o) = &st.phone.call {
        // How long it has been going on, or that it has not begun yet.
        let on = matches!(o.live.stage, smooth_platform::phone::Stage::On(_));
        f.icon(g::CALL, 15.0, if on { c.good } else { c.text });
        f.step(6.0);
        if on {
            f.sized(&super::phone::going(o), "88:88", if f.down { 11.0 } else { 13.0 }, 600, c.good);
        } else if !f.down {
            f.text("Calling", 13.0, 600, c.text);
        }
        return f.gap(if f.down { 8.0 } else { 12.0 });
    }
    f.add(18.0, |ui, r| {
        ui.p.icon(g::PHONE, r, 17.0, if well { c.text } else { c.faint });
        if news {
            ui.p.circle(r.cx() + 5.5, r.cy() - 7.0, 3.4, c.accent);
        }
    });
    if let Some(b) = st.iphone().filter(|_| well).and_then(|d| d.battery) {
        f.step(6.0);
        f.text(&format!("{b}%"), if f.down { 11.0 } else { 12.5 }, 600, if b <= 20 { c.warn } else { c.text });
    }
    f.gap(if f.down { 8.0 } else { 12.0 });
}
/// The buttons for somebody who is calling: which one it is, its sign, and whether it is the good one.
fn ringing<'a>(st: &State, t: &'a Toast) -> Vec<(usize, &'a str, bool)> {
    if t.to != To::Phone || !st.cfg.phone.answer || !t.note.offer.call {
        return vec![];
    }
    let good = |i: usize, b: &smooth_core::phone::Button| b.good.unwrap_or(i == 0);
    t.note.offer.buttons.iter().enumerate().filter(|(_, b)| !b.label.is_empty() && b.input.is_none()).take(3).map(|(i, b)| (i, b.label.as_str(), good(i, b))).collect()
}
/// Can this one be answered in the panel?
fn answers(st: &State, t: &Toast) -> bool {
    t.to == To::Phone && st.cfg.phone.answer && t.note.offer.send().is_some()
}
/// A round button of a call, green or red.
fn ring_button(ui: &mut Ui, r: Rect, id: u32, (i, label, good): (usize, &str, bool)) {
    ui.p.fill(r, ui.lit_round(r.h / 2.0), if good { ui.c.good } else { ui.c.bad });
    ui.p.icon(if good { g::CALL } else { g::HANG_UP }, r, r.h * 0.46, Color::WHITE);
    ui.spot(r, label, r.h / 2.0, Act::PhonePress(id, i)).tip = Some(label.into());
}
/// Whether something stands before and after it on the same glass.
fn near(st: &State, i: Island) -> (bool, bool) {
    let all = st.cfg.bar.bubbles();
    let b: Vec<Island> = all.into_iter().find(|b| b.contains(&i)).unwrap_or_default().into_iter().filter(|i| crate::layout::there(st, *i)).collect();
    (b.first() != Some(&i), b.last() != Some(&i))
}
/// Something that is crossed out while it is off.
pub fn crossed(ui: &mut Ui, r: Rect, glyph: char, size: f32, off: bool) {
    let c = ui.c;
    ui.p.icon(glyph, r, size, if off { c.bad } else { c.text });
    if off {
        let k = size * 0.52;
        ui.p.lines(&[vec![(r.cx() - k, r.cy() - k), (r.cx() + k, r.cy() + k)]], 1.7, c.bad);
    }
}
fn call(f: &mut Flow, st: &State) {
    let c = f.c;
    let Some(call) = &st.call else { return };
    let from = f.x;
    f.gap(11.0);
    let app = st.call_app().unwrap_or_else(|| call.exe.clone());
    f.add(20.0, |ui, r| ui.picture(&IconRef::App(app), r.center(19.0, 19.0)));
    f.step(8.0);
    f.sized(&smooth_core::date::countdown(call.since.elapsed().as_secs() as i64), "88:88", 13.0, 600, c.text);
    f.gap(7.0);
    let r = f.since(from + 4.0, 4.0);
    if let Some(ui) = &mut f.ui {
        let s = ui.spot(r, "Open Discord", 16.0, Act::CallOpen);
        s.alt = Act::Open(What::Menu(Menu::Bar));
    }
    let deaf = st.call_deaf();
    let muted = st.call_muted();
    for (i, (glyph, off, name, act)) in [
        (g::MIC, muted, if muted { "Unmute your microphone" } else { "Mute your microphone" }, Act::CallMic),
        (g::HEADPHONES, deaf, if deaf { "Undeafen" } else { "Deafen" }, Act::CallSound),
    ]
    .into_iter()
    .enumerate()
    {
        f.add(32.0, move |ui, r| {
            let b = r.center(30.0, 30.0);
            crossed(ui, b, glyph, 15.0, off);
            let s = ui.spot(b, name, 15.0, act);
            (s.role, s.tip) = (Role::Toggle(off), Some(name.into()));
        });
        if st.cfg.bar.call_bars && !f.down {
            f.add(24.0, |ui, r| ui.out.talk[i] = Some((rect(r.x, r.cy() - 8.0, 18.0, 16.0), if off { c.faint } else { c.accent })));
        }
    }
    if st.can_leave() {
        f.add(32.0, |ui, r| {
            let b = r.center(30.0, 30.0);
            ui.p.icon(g::HANG_UP, b, 15.0, c.bad);
            ui.spot(b, "Leave call", 15.0, Act::CallLeave).tip = Some("Leave call".into());
        });
    }
    f.add(26.0, |ui, r| {
        let b = cell(r, st.cfg.bar.edge_of(Island::Call), 24.0, 30.0);
        let out = match st.cfg.bar.edge_of(Island::Call) {
            Edge::Bottom => g::UP,
            Edge::Top => g::DOWN,
            Edge::Left => g::RIGHT,
            Edge::Right => g::LEFT,
        };
        ui.p.icon(out, b, 10.0, c.dim);
        ui.spot(b, "Discord volume", 12.0, Act::Toggle(What::Widget(Island::Call)));
    });
    f.gap(7.0);
}

/// What an agent is up to.
pub fn doing(p: Phase) -> &'static str {
    match p {
        Phase::Question => tr("Waiting for your answer"),
        Phase::Approval => tr("Waiting for your permission"),
        Phase::Failed => tr("Stopped by an error"),
        Phase::Done => tr("Finished"),
        Phase::Working | Phase::Idle => tr("At work"),
    }
}
pub fn greeting(st: &State) -> String {
    let hello = match minutes(st.now) / 60 {
        5..=11 => tr("Good morning"),
        12..=17 => tr("Good afternoon"),
        18..=22 => tr("Good evening"),
        _ => tr("Good night"),
    };
    let name = if st.cfg.general.name.is_empty() { st.user.split(' ').next().unwrap_or("") } else { &st.cfg.general.name };
    if name.is_empty() {
        hello.into()
    } else {
        format!("{hello}, {name}")
    }
}
/// The colour of the album cover, if that is wanted and there is one.
pub fn music_color(st: &State) -> Color {
    st.cover.as_ref().and_then(|c| c.2).filter(|_| st.cfg.look.album_colour).unwrap_or(st.accent_now)
}

/// Where the picture of a screenshot sits in the pill.
pub fn shot_place(st: &State) -> Option<Rect> {
    let p = st.stash.get(st.shot?.id)?.picture?;
    let w = (SHOT_H * p.w as f32 / p.h.max(1) as f32).clamp(SHOT_H, 64.0).round();
    Some(rect(SHOT_GAP, (PILL_H - SHOT_H) / 2.0, w, SHOT_H))
}

fn pill(f: &mut Flow, st: &State) {
    let c = f.c;
    match st.pill() {
        Pill::Idle => {
            f.gap(18.0);
            f.add(8.0, |ui, r| ui.p.circle(r.cx(), r.cy(), 3.5, c.accent));
            f.gap(9.0);
            f.text(&greeting(st), 13.5, 600, c.text);
            f.gap(20.0);
        }
        Pill::Agents => {
            let list = st.busy_agents();
            let Some(a) = list.first() else { return };
            let waits = a.phase.waits();
            f.gap(11.0);
            f.add(26.0, |ui, r| match st.t3() {
                Some(a) => ui.picture(&IconRef::App(a.id.clone()), r.center(26.0, 26.0)),
                None => ui.p.icon(g::CODE, r, 16.0, c.dim),
            });
            f.gap(10.0);
            let n = list.len() as u64;
            let title = match n {
                1 => a.title.clone(),
                _ if waits => plural(n, "agent waits for you", "agents wait for you"),
                _ => plural(n, "agent at work", "agents at work"),
            };
            let w = f.sh.measure(&title, 13.0, 600, None).0.ceil() + 2.0;
            f.add(w.clamp(60.0, 230.0), |ui, r| {
                if n > 1 {
                    return ui.text(&title, r, 13.0, 600, if waits { c.warn } else { c.text });
                }
                ui.text(&title, rect(r.x, 6.0, r.w, 18.0), 13.0, 600, c.text);
                ui.text(doing(a.phase), rect(r.x, 23.0, r.w, 16.0), 11.5, 400, if waits { c.warn } else { c.dim });
            });
            f.gap(18.0);
        }
        Pill::Media => {
            let Some(t) = &st.track else { return };
            f.gap(8.0);
            f.add(30.0, |ui, r| {
                let r = r.center(30.0, 30.0);
                match &st.cover {
                    Some(k) => ui.p.image(&k.1, r, ui.lit_round(9.0), 1.0),
                    None => ui.picture(&IconRef::App(t.app.clone()), r),
                }
            });
            f.gap(10.0);
            let w = f.sh.measure(&t.title, 13.0, 600, None).0.max(f.sh.measure(&t.artist, 11.5, 400, None).0).ceil() + 2.0;
            let shown = w.clamp(60.0, 210.0);
            f.add(shown, |ui, r| {
                let full = ui.p.measure(&t.title, 13.0, 600);
                let (title, artist) = if t.artist.is_empty() { (r, None) } else { (rect(r.x, 6.0, r.w, 18.0), Some(rect(r.x, 23.0, r.w, 16.0))) };
                let style = Ui::style(13.0, 600, c.text, Align::Left);
                if full > r.w && st.cfg.look.marquee && st.look.animations {
                    ui.out.marquee = Some((title, t.title.clone(), style));
                } else {
                    ui.p.text(&t.title, title, style);
                }
                if let Some(a) = artist {
                    ui.text(&t.artist, a, 11.5, 400, c.dim);
                }
            });
            f.gap(14.0);
            f.add(26.0, |ui, r| ui.out.wave = Some((r.center(26.0, 20.0), music_color(st))));
            f.gap(16.0);
        }
        Pill::Timer => {
            let Some(t) = &st.timer else { return };
            let left = t.left().as_secs_f32();
            f.gap(10.0);
            f.add(28.0, |ui, r| {
                ui.p.ring(r.cx(), r.cy(), 12.0, 3.0, left / t.total.max(1) as f32, c.accent, c.track);
                ui.p.icon(if t.focus { g::FOCUS } else { g::TIMER }, r, 11.0, c.dim);
            });
            f.gap(10.0);
            f.sized(&countdown(left.ceil() as i64), &countdown(t.total), 15.0, 600, c.text);
            f.gap(8.0);
            f.text(
                if t.paused.is_some() {
                    tr("Paused")
                } else if t.focus {
                    tr("Focus")
                } else {
                    tr("Timer")
                },
                12.5,
                400,
                c.dim,
            );
            f.gap(10.0);
            f.add(30.0, |ui, r| {
                let r = r.center(30.0, 30.0);
                let (gl, l) = if t.paused.is_some() { (g::PLAY, tr("Resume")) } else { (g::PAUSE, tr("Pause")) };
                ui.icon_button(r, gl, l, Act::TimerPause);
            });
            f.gap(8.0);
        }
        Pill::Toast => {
            let Some(Toast { note: n, .. }) = &st.toast else { return };
            f.gap(16.0);
            f.add(32.0, |ui, r| from(ui, n, r.center(34.0, 34.0)));
            f.gap(13.0);
            let body = n.body.replace('\n', " · ");
            let w = f.sh.measure(&n.title, 13.5, 600, None).0.max(f.sh.measure(&body, 12.5, 400, None).0).clamp(150.0, 330.0).ceil() + 2.0;
            f.add(w, |ui, r| {
                ui.text(if n.title.is_empty() { &n.app } else { &n.title }, rect(r.x, 11.0, r.w, 20.0), 13.5, 600, c.text);
                ui.text(if body.is_empty() { &n.app } else { &body }, rect(r.x, 31.0, r.w, 18.0), 12.5, 400, c.dim);
            });
            f.gap(8.0);
            let t = st.toast.as_ref().unwrap();
            for b in ringing(st, t) {
                f.add(36.0, |ui, r| ring_button(ui, r.center(34.0, 34.0), n.id, b));
                f.gap(8.0);
            }
            if answers(st, t) {
                f.add(30.0, |ui, r| {
                    ui.icon_button(r.center(28.0, 28.0), g::REPLY, "Reply", Act::PhoneAnswer(Some(n.id)));
                });
                f.gap(2.0);
            }
            f.add(30.0, |ui, r| {
                ui.icon_button(r.center(28.0, 28.0), g::CLOSE, tr("Dismiss"), Act::NoteDismiss(n.id));
            });
            f.gap(12.0);
        }
        Pill::Shot => {
            let Some((shot, item, place)) = st.shot.and_then(|s| Some((s, st.stash.get(s.id)?, shot_place(st)?))) else { return };
            f.gap(SHOT_GAP);
            f.add(place.w, |ui, r| {
                let r = r.center(place.w, place.h);
                match item.face().and_then(|p| st.icon(&format!("{}{p}", crate::icons::BIG))) {
                    Some(b) if !shot.away => {
                        ui.p.image(&b, r, ui.lit_round(SHOT_ROUND), 1.0);
                        ui.p.stroke(r, ui.lit_round(SHOT_ROUND), 1.0, c.line);
                    }
                    // Its place, until it is there.
                    _ => ui.p.fill(r, ui.lit_round(SHOT_ROUND), c.track),
                }
            });
            f.gap(11.0);
            let (title, sub) = (tr("Screenshot"), tr("Drag into any app"));
            let w = f.sh.measure(title, 13.0, 600, None).0.max(f.sh.measure(sub, 11.5, 400, None).0).ceil() + 2.0;
            f.add(w, |ui, r| {
                ui.text(title, rect(r.x, 6.0, r.w, 18.0), 13.0, 600, c.text);
                ui.text(sub, rect(r.x, 23.0, r.w, 16.0), 11.5, 400, c.dim);
            });
            f.gap(20.0);
        }
        Pill::Code => {
            let Some(k) = &st.code else { return };
            f.gap(18.0);
            f.icon(g::KEY, 14.0, c.dim);
            f.gap(9.0);
            f.text(&spaced(&k.digits), 16.0, 600, c.text);
            f.gap(10.0);
            f.icon(if k.copied { g::CHECK } else { g::COPY }, 14.0, if k.copied { c.good } else { c.dim });
            f.gap(18.0);
        }
        Pill::Volume => {
            f.gap(14.0);
            // An app goes by its own picture and name, the whole PC by the speaker.
            let v = match &st.turned {
                Some((exe, v)) => {
                    let (name, icon) = st.sound_name(exe);
                    if icon.is_empty() {
                        f.icon(g::SPEAKER, 17.0, c.text);
                    } else {
                        f.add(28.0, move |ui, r| ui.picture(&IconRef::App(icon), r.center(26.0, 26.0)));
                    }
                    f.gap(10.0);
                    let w = f.sh.measure(&name, 13.0, 600, None).0.min(110.0).ceil() + 1.0;
                    f.add(w, |ui, r| ui.text(&name, r, 13.0, 600, c.text));
                    *v
                }
                None => {
                    f.icon(volume_glyph(st), 17.0, c.text);
                    if st.sound.muted { 0.0 } else { st.sound.volume }
                }
            };
            f.gap(12.0);
            f.add(120.0, |ui, r| {
                let b = rect(r.x, r.cy() - 4.0, r.w, 8.0);
                let q = ui.lit_round(4.0);
                ui.p.fill(b, q, c.track);
                ui.p.fill(rect(b.x, b.y, (b.w * v).max(if v > 0.0 { 8.0 } else { 0.0 }), b.h), q, c.accent);
            });
            f.gap(12.0);
            f.sized(&percent(v), "100%", 13.0, 600, c.text);
            f.gap(16.0);
        }
        Pill::Next(start, title) => {
            let min = (start - st.now + 59) / 60;
            f.gap(16.0);
            f.icon(g::CALENDAR, 15.0, c.accent);
            f.gap(10.0);
            let w = f.sh.measure(&title, 13.0, 600, None).0.min(210.0).ceil() + 1.0;
            f.add(w, |ui, r| ui.text(&title, r, 13.0, 600, c.text));
            f.gap(8.0);
            f.text(&if min > 0 { tr("in {}").replace("{}", &format!("{min} {}", tr("min"))) } else { tr("now").to_string() }, 12.5, 400, c.dim);
            f.gap(18.0);
        }
    }
}

/// A widget of an upright bar, where there is room for a sign and a number below it.
fn short(f: &mut Flow, st: &State, i: Island) {
    let (c, day) = (f.c, Date::of(st.now));
    let one = |f: &mut Flow, v: f32, glyph: char, says: &str, like: &str| {
        gauge(f, v, glyph);
        f.gap(2.0);
        f.sized(says, like, 12.0, 600, c.text);
    };
    match i {
        Island::Memory => {
            let s = &st.stats;
            let v = if s.mem_total > 0 { s.mem_used as f32 / s.mem_total as f32 } else { 0.0 };
            one(f, v, g::MEMORY, &percent(v), "100%");
        }
        Island::Cpu => one(f, st.stats.cpu, g::CPU, &percent(st.stats.cpu), "100%"),
        Island::Disk => {
            let d = st.stats.disks.first().cloned().unwrap_or_default();
            match st.cfg.bar.disk {
                DiskShows::Free => one(f, if d.total > 0 { 1.0 - d.free as f32 / d.total as f32 } else { 0.0 }, g::DISK, &bytes(d.free), ""),
                DiskShows::Activity => one(f, d.busy, g::DISK, &percent(d.busy), "100%"),
            }
        }
        Island::Network => {
            for (glyph, v) in [('↓', st.stats.down), ('↑', st.stats.up)] {
                // The unit has a line of its own.
                let says = speed(v);
                let (n, unit) = says.rsplit_once(' ').unwrap_or((&says, ""));
                f.gap(if glyph == '↑' { 4.0 } else { 0.0 });
                f.text(&format!("{glyph}{n}"), 12.0, 600, c.text);
                f.text(unit, 10.0, 400, c.dim);
            }
        }
        Island::Ai => {
            let cfg = &st.cfg.ai;
            let mut any = false;
            for (_, w) in on_bar(st).take(3) {
                let v = w.used / 100.0;
                f.gap(if any { 7.0 } else { 0.0 });
                any = true;
                f.add(22.0, |ui, r| ui.p.ring(r.cx(), r.cy(), 9.0, 3.0, cfg.shown(v), load_color(&c, v), load_track(&c, v)));
                if cfg.detail != Detail::Rings {
                    f.gap(2.0);
                    f.sized(&percent(cfg.shown(v)), "100%", 12.0, 600, c.text);
                }
            }
            if !any {
                f.icon(g::BOLT, 15.0, c.dim);
            }
        }
        Island::Github => {
            let today = st.github.iter().find(|d| d.0 == day).map_or(0, |d| d.2);
            f.icon(g::CODE, 14.0, c.dim);
            f.gap(2.0);
            f.text(&today.to_string(), 13.0, 600, c.text);
        }
        Island::ScreenTime => {
            for (id, _) in st.screen.top(day, 1) {
                f.add(20.0, |ui, r| ui.picture(&IconRef::App(id), r.center(20.0, 20.0)));
                f.gap(3.0);
            }
            // Hours and minutes have a line each.
            for part in span(st.screen.total(day)).split(' ') {
                f.text(part, 12.0, 600, c.text);
            }
        }
        Island::Wallpaper => f.add(30.0, |ui, r| {
            let r = r.center(30.0, 30.0);
            match &st.wallpaper {
                Some(b) => ui.p.image(b, r, ui.lit_round(9.0), 1.0),
                None => ui.p.fill(r, ui.lit_round(9.0), c.track),
            }
        }),
        _ => {}
    }
}
/// The pill on an upright bar. What only comes for a moment is as round as it gets: the pill lies down for it, unless
/// something is open there.
fn brief(f: &mut Flow, st: &State, what: Pill) {
    let c = f.c;
    let sign = |f: &mut Flow, glyph: char| f.add(PILL_H, |ui, r| ui.p.icon(glyph, r, 17.0, c.dim));
    match what {
        Pill::Idle => f.add(PILL_H, |ui, r| ui.p.circle(r.cx(), r.cy(), 4.0, c.accent)),
        Pill::Agents => {
            let list = st.busy_agents();
            let waits = list.first().is_some_and(|a| a.phase.waits());
            f.gap(10.0);
            f.add(26.0, |ui, r| match st.t3() {
                Some(a) => ui.picture(&IconRef::App(a.id.clone()), r.center(26.0, 26.0)),
                None => ui.p.icon(g::CODE, r, 16.0, c.dim),
            });
            f.gap(3.0);
            f.text(&list.len().to_string(), 13.0, 600, if waits { c.warn } else { c.text });
            f.gap(8.0);
        }
        Pill::Media => {
            let Some(t) = &st.track else { return };
            f.gap(8.0);
            f.add(30.0, |ui, r| {
                let r = r.center(30.0, 30.0);
                match &st.cover {
                    Some(k) => ui.p.image(&k.1, r, ui.lit_round(9.0), 1.0),
                    None => ui.picture(&IconRef::App(t.app.clone()), r),
                }
            });
            f.gap(6.0);
            f.add(18.0, |ui, r| ui.out.wave = Some((r.center(26.0, 18.0), music_color(st))));
            f.gap(9.0);
        }
        Pill::Timer => {
            let Some(t) = &st.timer else { return };
            let left = t.left().as_secs_f32();
            f.gap(9.0);
            f.add(28.0, |ui, r| {
                ui.p.ring(r.cx(), r.cy(), 12.0, 3.0, left / t.total.max(1) as f32, c.accent, c.track);
                let glyph = match t.paused {
                    Some(_) => g::PAUSE,
                    None if t.focus => g::FOCUS,
                    None => g::TIMER,
                };
                ui.p.icon(glyph, r, 11.0, c.dim);
            });
            f.gap(2.0);
            f.sized(&countdown(left.ceil() as i64), &countdown(t.total), 12.5, 600, c.text);
            f.gap(9.0);
        }
        Pill::Next(start, _) => {
            let min = (start - st.now + 59) / 60;
            f.gap(10.0);
            f.icon(g::CALENDAR, 15.0, c.accent);
            f.gap(2.0);
            f.text(&if min > 0 { min.to_string() } else { tr("now").to_string() }, 13.0, 600, c.text);
            if min > 0 {
                f.text(tr("min"), 10.5, 400, c.dim);
            }
            f.gap(8.0);
        }
        Pill::Toast => {
            let Some(t) = &st.toast else { return };
            f.add(PILL_H, |ui, r| from(ui, &t.note, r.center(30.0, 30.0)));
        }
        Pill::Volume => {
            let v = st.turned.as_ref().map_or(if st.sound.muted { 0.0 } else { st.sound.volume }, |t| t.1);
            f.add(PILL_H, |ui, r| {
                ui.p.ring(r.cx(), r.cy(), 16.0, 2.6, v, c.accent, c.track);
                ui.p.icon(volume_glyph(st), r, 15.0, c.text);
            })
        }
        Pill::Shot => sign(f, g::CAMERA),
        Pill::Code => sign(f, g::KEY),
    }
}
/// The clock of an upright bar: a line each for the hours, the minutes and whatever else belongs to the time.
fn lines(f: &mut Flow, time: &str, date: &str) {
    let c = f.c;
    for n in time.split(|c: char| !c.is_ascii_digit()).filter(|n| !n.is_empty()) {
        f.text(n, 16.0, 600, c.text);
    }
    let half: String = time.chars().filter(|c| c.is_alphabetic()).collect();
    for part in [half.as_str(), date].into_iter().filter(|p| !p.is_empty()) {
        f.gap(1.0);
        f.text(part, 10.5, 400, c.dim);
    }
}

/// `482913` → `482 913`.
pub fn spaced(d: &str) -> String {
    let n = d.chars().count();
    if n < 5 || d.contains(['-', ' ']) {
        return d.into();
    }
    d.chars().take(n / 2).chain([' ']).chain(d.chars().skip(n / 2)).collect()
}

/// A one-time code from a notification.
pub fn code(ui: &mut Ui) {
    let Some(k) = &ui.st.code else { return };
    let c = ui.c;
    let mut a = ui.p.area().inset(22.0, 20.0);
    let mut head = a.cut_top(22.0);
    ui.icon_button(head.cut_right(24.0), g::CLOSE, tr("Close"), Act::Close);
    ui.p.icon(g::KEY, head.cut_left(18.0), 14.0, c.dim);
    head.cut_left(8.0);
    ui.text(&tr("Code from {}").replace("{}", &k.from), head, 13.0, 400, c.dim);
    a.cut_top(16.0);
    let row = a.cut_top(60.0);
    let n = k.digits.chars().count();
    let half = if n >= 5 { n / 2 } else { n };
    let (w, gap, mid) = (((row.w - 16.0) / n as f32 - 6.0).min(48.0), 6.0, 14.0);
    let total = n as f32 * w + (n as f32 - 1.0) * gap + if half < n { mid - gap } else { 0.0 };
    let mut x = row.cx() - total / 2.0;
    for (i, ch) in k.digits.chars().enumerate() {
        let r = rect(x, row.y, w, row.h);
        ui.p.fill(r, ui.lit_round(13.0), if k.copied { c.good.alpha(0.22) } else { c.card });
        ui.center(&ch.to_string(), r, 28.0, 600, if k.copied { c.good } else { c.text });
        x += w + if i + 1 == half { mid } else { gap };
    }
    let b = a.cut_bottom(38.0);
    let (gl, l) = if k.copied { (g::CHECK, tr("Copied")) } else { (g::COPY, tr("Copy")) };
    ui.button(b, Some(gl), l, if k.copied { Kind::Normal } else { Kind::Primary }, Act::CopyCode);
}

#[cfg(test)]
mod tests {
    #[test]
    fn show_desktop_is_a_button_without_a_panel() {
        use super::*;
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let st = State::new(Default::default(), look);
        assert!(matches!(whole(&st, Island::ShowDesktop), Some((_, Act::ShowDesktop))));
    }

    #[test]
    fn codes_are_split_in_half() {
        assert_eq!(super::spaced("482913"), "482 913");
        assert_eq!(super::spaced("1234"), "1234");
        assert_eq!(super::spaced("AB-12-CD"), "AB-12-CD");
    }
}
