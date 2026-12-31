//! Settings. One TOML file; anything missing or wrong falls back to its default.
use crate::color::Color;
use crate::feeds::Town;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

macro_rules! choice {
    ($(#[$m:meta])* $n:ident { $($v:ident),+ }) => {
        $(#[$m])*
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(rename_all = "kebab-case")]
        pub enum $n { #[default] $($v),+ }
        impl $n { pub const ALL: &'static [$n] = &[$($n::$v),+]; }
    };
}

choice!(Edge { Bottom, Top, Left, Right });
choice!(
    /// Which open apps the bar of a screen shows, when there is one on every screen. `MainAndOwn`: all of them on the
    /// main one, elsewhere those with a window there. `Own`: on each those with a window there; pins stay on the main one.
    AppsOn { Everywhere, MainAndOwn, Own }
);
choice!(
    /// When a message counts as read: at once, after some seconds, or when somebody says so.
    MarkRead { Opened, Later, Never }
);
choice!(
    /// The pointer of the mouse: that of Windows, or one of ours.
    Pointer { Windows, White, Black, Accent, Custom }
);
choice!(
    /// What happens around the pointer when a button is pressed.
    Burst { None, Ripple, Sparkle, Burst, Confetti, Pop, Hearts, Puff }
);
choice!(
    /// What it leaves behind when it moves.
    Trail { None, Line, Comet, Sparkles, Bubbles }
);
choice!(Tones { Accent, Colorful, Pointer });
choice!(
    /// What an effect can belong to.
    Moment { Click, Double, Right, Scroll, Hold }
);
/// Effects around the pointer. Nothing happens until somebody chooses something.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Effects {
    pub click: Burst,
    pub double: Burst,
    pub right: Burst,
    pub scroll: Burst,
    pub hold: Burst,
    pub trail: Trail,
    pub tones: Tones,
}
impl Effects {
    pub fn at(&mut self, m: Moment) -> &mut Burst {
        match m {
            Moment::Click => &mut self.click,
            Moment::Double => &mut self.double,
            Moment::Right => &mut self.right,
            Moment::Scroll => &mut self.scroll,
            Moment::Hold => &mut self.hold,
        }
    }
    pub fn any(&self) -> bool {
        self.trail != Trail::None || [self.click, self.double, self.right, self.scroll, self.hold].iter().any(|b| *b != Burst::None)
    }
}
choice!(MailButton { Archive, Delete, Read, Star });
choice!(
    /// When the bar leaves by itself.
    Hide { Never, Covered, Always }
);
choice!(
    /// Which limit of an account stands for all of them.
    Number { Fullest, Session, Week }
);
choice!(
    /// What the numbers and rings of the AI limits stand for.
    Count { Left, Used }
);
choice!(
    /// How much of the AI limits the bar shows: only rings, one inside the other, or also words.
    Detail { Rings, Numbers, Names }
);
choice!(
    /// Which news of the agents in T3 Code the pill tells: none, only when one cannot go on alone, or also when one is done.
    Agents { Off, Needed, All }
);
choice!(
    /// Where an AI account is shown.
    Seat { Bar, Panel, Hidden }
);
choice!(
    /// What the disk island tells: the space that is left, or how busy the drive is.
    DiskShows { Free, Activity }
);
choice!(
    /// Where the parts of the bar go: side by side in the middle, each to a side, or wherever somebody has put them.
    Arrange { Together, Sides, Free }
);
choice!(
    /// One of five points along an edge that a bubble holds on to.
    Side { Middle, Left, Right, InnerLeft, InnerRight }
);
impl Side {
    /// In the order they have on the screen.
    pub const ROW: [Side; 5] = [Side::Left, Side::InnerLeft, Side::Middle, Side::InnerRight, Side::Right];
    /// How far along the edge it is, from 0 to 1.
    pub fn at(self) -> f32 {
        Side::ROW.iter().position(|s| *s == self).unwrap_or(2) as f32 / 4.0
    }
    pub fn near(t: f32) -> Side {
        Side::ROW[(t.clamp(0.0, 1.0) * 4.0).round() as usize]
    }
}
/// Where a part of the bar can be put.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Place {
    /// On the glass of that one, right behind it or right before it.
    With(Island, bool),
    /// On glass of its own: at which edge, how far along it from 0 to 1, and before whom.
    Alone(Edge, f32, Option<Island>),
}
choice!(
    /// How far icons under the pointer take their neighbours along: as always, only a little, with a flat top, or far.
    Wave { Normal, Narrow, Flat, Wide }
);
choice!(Glass { Live, Wallpaper, Solid });
choice!(Theme { Dark, Light, Auto });
choice!(MotionStyle { Springy, Calm });
choice!(MotionSpeed { Normal, Relaxed, Snappy });
choice!(Clock { Auto, H24, H12 });
choice!(Units { Celsius, Fahrenheit });
choice!(
    /// The shapes of the panels. The first is what everybody starts with. Colours are something else.
    Design { Classic, Bubble, Equalizer, Gauges, Poster, List, Mosaic, Compact }
);
choice!(
    /// The kinds of panels that can look different.
    Part { Bar, Quick, Home, Start, Weather, Switcher, Tools, Widgets, Settings }
);
choice!(
    /// How Alt+Tab shows the windows.
    Switching { Grid, Strip, Carousel, List, Icons }
);
choice!(
    /// The small buttons in quick settings. Those up to `Lock` are there at first.
    Tile {
        Quiet, Focus, Dark, Screenshot, Picker, NightLight, Cast, Access, Look, Notes, Calculator, Spaces, TileWindows, Clipboard, TaskManager, Lock,
        Awake, Record, Downloads, Explorer, Weather, Sleep, Vpn, Hotspot, Airplane, Displays
    }
);
impl Tile {
    pub const FIRST: usize = 16;
}
choice!(Speed { Kmh, Mph, Ms, Knots });
choice!(Depth { Mm, Inch });
choice!(
    /// What the weather map shows.
    Layer { Rain, Temperature, Wind }
);
choice!(Size { Normal, Small, Large, Larger });
choice!(Engine { Google, DuckDuckGo, Bing, Brave });

impl Size {
    pub fn factor(self) -> f32 {
        match self {
            Size::Small => 0.88,
            Size::Normal => 1.0,
            Size::Large => 1.14,
            Size::Larger => 1.3,
        }
    }
}

impl Engine {
    pub fn url(self, q: &str) -> String {
        let base = match self {
            Engine::Google => "https://www.google.com/search?q=",
            Engine::DuckDuckGo => "https://duckduckgo.com/?q=",
            Engine::Bing => "https://www.bing.com/search?q=",
            Engine::Brave => "https://search.brave.com/search?q=",
        };
        format!("{base}{}", crate::search::encode(q))
    }
    pub fn name(self) -> &'static str {
        match self {
            Engine::Google => "Google",
            Engine::DuckDuckGo => "DuckDuckGo",
            Engine::Bing => "Bing",
            Engine::Brave => "Brave",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Island {
    Status,
    Pill,
    Apps,
    Memory,
    Cpu,
    Disk,
    Network,
    Ai,
    Github,
    ScreenTime,
    Wallpaper,
    Tray,
    ShowDesktop,
    /// Only there during a call.
    Call,
    /// Only there while something is being downloaded.
    Downloads,
    /// The clock with the date and the weather, when it does not stand with the quick settings.
    Clock,
    /// Who has sent something. Only there while there are notifications.
    Alerts,
    /// How many e-mails are unread. Only there with an account.
    Mail,
    /// The iPhone, while it is used here.
    Phone,
    /// What stands next to the clock, once somebody has moved a part of the bar: from then on each is a part of its own.
    Weather,
    Cog,
    Power,
}

impl Island {
    pub const ALL: &'static [Island] = &[
        Island::Status,
        Island::Pill,
        Island::Apps,
        Island::Memory,
        Island::Cpu,
        Island::Disk,
        Island::Network,
        Island::Ai,
        Island::Github,
        Island::ScreenTime,
        Island::Wallpaper,
        Island::Tray,
        Island::ShowDesktop,
        Island::Call,
        Island::Downloads,
        Island::Clock,
        Island::Alerts,
        Island::Mail,
        Island::Phone,
        Island::Weather,
        Island::Cog,
        Island::Power,
    ];
    /// The pill and the apps are the bar itself; the rest can be switched off.
    pub fn fixed(self) -> bool {
        matches!(self, Island::Pill | Island::Apps | Island::Status | Island::Clock)
    }
    /// Those that are only of their own in a bar that was taken apart.
    pub fn piece(self) -> bool {
        matches!(self, Island::Weather | Island::Cog | Island::Power)
    }
    /// Those that are only there while they have something to say.
    pub fn comes_and_goes(self) -> bool {
        matches!(self, Island::Call | Island::Downloads | Island::Mail | Island::Phone)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub general: General,
    pub look: Look,
    pub bar: Bar,
    pub home: Home,
    pub weather: WeatherCfg,
    pub search: SearchCfg,
    pub alerts: Alerts,
    pub mail: Mail,
    pub phone: Phone,
    pub games: Games,
    pub feeds: Feeds,
    pub ai: Ai,
    pub tools: Tools,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tools {
    /// Win+Alt with a letter or a number.
    pub keys: bool,
    /// Keep in mind which windows were open, for the next day.
    pub remember: bool,
    /// Offer them after Windows has started.
    pub ask: bool,
    pub switching: Switching,
    /// The wheel over an app on the bar changes how loud that app is.
    pub wheel: bool,
    /// Between windows that share the screen.
    pub gap: f32,
    /// Win+Alt+H takes the bar away and brings it back.
    pub hide_key: bool,
}
impl Default for Tools {
    fn default() -> Self {
        Self { keys: true, remember: true, ask: true, switching: Switching::Grid, wheel: true, gap: 10.0, hide_key: false }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct General {
    /// `auto`, or the code of one of the languages in `i18n`.
    pub language: String,
    pub name: String,
    pub size: Size,
    pub replace_taskbar: bool,
    pub win_key: bool,
    pub alt_tab: bool,
    pub media_keys: bool,
    /// Win+V opens our list of copied things.
    pub clips_key: bool,
    pub clock: Clock,
    pub week_starts_monday: bool,
    pub welcomed: bool,
    /// Ask GitHub for new versions.
    pub updates: bool,
    /// The day next to the clock on the bar.
    pub date: bool,
    /// How much one press of a volume key changes, and whether the wheel does it over the bar.
    pub step: i32,
    pub wheel: bool,
    /// Our own menu on an empty part of the desktop.
    pub desk_menu: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    pub theme: Theme,
    pub glass: Glass,
    /// 0.3 (clear) – 0.95 (nearly solid).
    pub tint: f32,
    /// `#rrggbb`; empty follows the wallpaper.
    pub accent: String,
    pub font: String,
    pub style: MotionStyle,
    pub speed: MotionSpeed,
    pub marquee: bool,
    pub album_colour: bool,
    pub design: Design,
    /// A picture behind the panels, and how much of it can be seen, 0–1.
    pub picture: String,
    pub picture_strength: f32,
    /// Panels that look different from the rest, by the name of the part.
    pub parts: BTreeMap<String, Design>,
    /// The colours of everything, and of the panels that have their own.
    pub colors: Colors,
    pub part_colors: BTreeMap<String, Colors>,
    /// Colours somebody has put together and kept.
    pub themes: Vec<SavedTheme>,
    /// The colours to go back to from the light ones.
    pub night: Option<Colors>,
    /// What is on a panel comes in a wave that starts at the edge of the screen.
    pub unfold: bool,
    pub pointer: Pointer,
    /// Compared with the size chosen in Windows.
    pub pointer_size: f32,
    pub pointer_sway: bool,
    pub pointer_form: crate::pointer::Form,
    /// The colour of a custom one.
    pub pointer_color: String,
    pub effects: Effects,
}
/// Colours on top of a style. A colour that is empty is that of the style.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Colors {
    /// The background, above and below.
    pub back: String,
    pub fade: String,
    pub text: String,
    /// Only for a single panel, and in a theme that was kept; that of everything is `Look::accent`.
    pub accent: String,
    /// How much cards and edges stand out and how round the corners are, as parts of what the style does.
    pub cards: f32,
    /// More than 1.4: with lines around everything.
    pub edges: f32,
    pub round: f32,
    /// What is behind the panels shows through.
    pub clear: bool,
    /// Clear glass with bright edges, instead of frosted glass.
    pub liquid: bool,
    /// A breath of the accent at the top.
    pub glow: bool,
}
impl Look {
    /// How small and how large a pointer can be, compared with that of Windows.
    pub const POINTER_MIN: f32 = 0.5;
    pub const POINTER_MAX: f32 = 4.0;
}
impl Default for Colors {
    fn default() -> Self {
        Colors { back: String::new(), fade: String::new(), text: String::new(), accent: String::new(), cards: 1.0, edges: 1.0, round: 1.0, clear: false, liquid: false, glow: false }
    }
}
impl Colors {
    pub const MOST: f32 = 2.0;
    fn repair(&mut self) {
        for c in [&mut self.back, &mut self.fade, &mut self.text, &mut self.accent] {
            if !c.is_empty() && Color::parse(c).is_none() {
                c.clear();
            }
        }
        for v in [&mut self.cards, &mut self.edges, &mut self.round] {
            *v = if v.is_finite() { v.clamp(0.0, Self::MOST) } else { 1.0 };
        }
    }
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SavedTheme {
    pub name: String,
    pub colors: Colors,
}
/// How many can be kept.
pub const THEMES_KEPT: usize = 12;
impl Look {
    pub fn of(&self, p: Part) -> Design {
        self.parts.get(p.key()).copied().unwrap_or(self.design)
    }
    /// Give one part a design of its own, or none if it is that of all the others.
    pub fn give(&mut self, p: Part, d: Design) {
        if d == self.design {
            self.parts.remove(p.key());
        } else {
            self.parts.insert(p.key().into(), d);
        }
    }
    pub fn everywhere(&mut self, d: Design) {
        self.design = d;
        self.parts.clear();
    }
    pub fn colors_of(&self, p: Option<Part>) -> &Colors {
        p.and_then(|p| self.part_colors.get(p.key())).unwrap_or(&self.colors)
    }
    /// To change them. A panel that gets colours of its own begins with those of the rest.
    pub fn colors_mut(&mut self, p: Option<Part>) -> &mut Colors {
        match p {
            Some(p) => self.part_colors.entry(p.key().into()).or_insert_with(|| self.colors.clone()),
            None => &mut self.colors,
        }
    }
    /// Whether a panel has anything of its own.
    pub fn own(&self, p: Part) -> bool {
        self.parts.contains_key(p.key()) || self.part_colors.contains_key(p.key())
    }
    /// A panel looks like the rest again, or all of them do.
    pub fn like_the_rest(&mut self, p: Option<Part>) {
        match p {
            Some(p) => {
                self.parts.remove(p.key());
                self.part_colors.remove(p.key());
            }
            None => {
                self.parts.clear();
                self.part_colors.clear();
            }
        }
    }
}
impl Part {
    pub fn key(self) -> &'static str {
        match self {
            Part::Bar => "bar",
            Part::Quick => "quick",
            Part::Home => "home",
            Part::Start => "start",
            Part::Weather => "weather",
            Part::Switcher => "switcher",
            Part::Tools => "tools",
            Part::Widgets => "widgets",
            Part::Settings => "settings",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bar {
    pub edge: Edge,
    pub order: Vec<Island>,
    pub all_screens: bool,
    /// Only with a bar on every screen.
    pub apps_on: AppsOn,
    /// Open panels beside the bar without moving its islands.
    pub floating_panels: bool,
    pub hide: Hide,
    /// Only while the bar never hides.
    pub reserve_space: bool,
    /// App icon size in device-independent pixels.
    pub icon_size: f32,
    pub magnify: bool,
    /// The bar grows with them. Without that they only get as large as the bar has room for.
    pub magnify_bar: bool,
    pub middle_click_closes: bool,
    pub labels: bool,
    /// Pictures of the windows of an app under the pointer.
    pub previews: bool,
    /// What plays, with its buttons, while pointing at the pill.
    pub player: bool,
    pub disk: DiskShows,
    /// App ids. `None` until the first change: then the taskbar's own pins are used.
    pub pins: Option<Vec<String>>,
    pub hidden_apps: Vec<String>,
    pub icons: BTreeMap<String, String>,
    pub start_pins: Option<Vec<String>>,
    /// Persistent notification icon identities, in the order they were pinned.
    pub tray_pins: Vec<String>,
    /// What an app offers itself is in its menu, such as a private window or its last files.
    pub jumps: bool,
    /// Icons wear the badges of their apps, and show how far a copy or a download is.
    pub badges: bool,
    /// The button for the settings next to the clock.
    pub cog: bool,
    /// Next to it, the one to lock the PC, let it sleep or shut it down.
    pub power: bool,
    /// The part that comes during a call in Discord.
    pub calls: bool,
    /// The keys that mute in Discord itself, like `Ctrl+Shift+M`. Empty: mute the microphone for every program.
    pub call_keys: String,
    /// The ring that comes while something is being downloaded.
    pub downloads: bool,
    /// The small buttons in quick settings, in their order.
    pub tiles: Vec<Tile>,
    /// Where its parts go. `sides` and `spots` only count in the arrangement they are for.
    pub arrange: Arrange,
    pub sides: BTreeMap<Island, Side>,
    /// Can its parts be dragged right on the bar, or only in the settings?
    pub movable: bool,
    /// From 0, at the left edge, to 1, at the right one.
    pub spots: BTreeMap<Island, f32>,
    /// Between one part and the next, and whether there is a line in between.
    pub gap: f32,
    pub dividers: bool,
    /// How long the pointer has to be away until the bar hides again, and at the edge until it comes, in milliseconds.
    pub hide_after: u32,
    pub show_after: u32,
    pub wave: Wave,
    /// Files can be dropped on the apps.
    pub drop_files: bool,
    /// An icon that is dragged away from the bar is taken off it.
    pub drag_off: bool,
    /// Pinned apps, open ones, and folders with the Recycle Bin stand in groups of their own.
    pub grouped: bool,
    /// The weather next to the clock.
    pub sky: bool,
    /// Buttons next to Start.
    pub search: bool,
    pub task_view: bool,
    /// The clock is a part of its own.
    pub own_clock: bool,
    /// So are the notifications.
    pub alerts: bool,
    /// The mail button, once there is an account.
    pub mail: bool,
    /// The iPhone button, once it is used here.
    pub phone: bool,
    /// One piece of glass for all of it.
    pub whole: bool,
    /// The weather, the settings and the power button are parts of their own.
    pub apart: bool,
    /// Those that share a bubble with the one before them.
    pub joined: Vec<Island>,
    /// Bubbles at another edge of the screen than `edge`. All of a bubble are at the same one.
    pub elsewhere: BTreeMap<Island, Edge>,
    /// Upright sliders in quick settings.
    pub upright: bool,
    /// Bars next to the buttons of a call that move while somebody speaks.
    pub call_bars: bool,
}

impl Bar {
    /// The gap there always was.
    pub const GAP: f32 = 8.0;
    pub const GAP_MOST: f32 = 40.0;
    /// The longest anybody would want to wait for the bar.
    pub const SLOWEST: u32 = 5000;
    /// The side a part is on. The button for the desktop has always been in the corner.
    pub fn side(&self, i: Island) -> Side {
        self.sides.get(&i).copied().unwrap_or(if i == Island::ShowDesktop { Side::Right } else { Side::Middle })
    }
    /// The edge of the screen a part is at. One bar for everything is at one.
    pub fn edge_of(&self, i: Island) -> Edge {
        self.elsewhere.get(&i).copied().filter(|_| !self.whole).unwrap_or(self.edge)
    }
    /// All edges with something at them, the usual one first.
    pub fn edges(&self) -> Vec<Edge> {
        let mut v = vec![];
        for e in std::iter::once(self.edge).chain(self.order.iter().map(|i| self.edge_of(*i))) {
            if !v.contains(&e) && self.order.iter().any(|i| self.edge_of(*i) == e) {
                v.push(e);
            }
        }
        if v.is_empty() { vec![self.edge] } else { v }
    }
    /// Take a bubble to another edge.
    pub fn send(&mut self, i: Island, to: Edge) {
        for x in self.bubbles().into_iter().find(|b| b.contains(&i)).unwrap_or_default() {
            self.elsewhere.insert(x, to);
        }
        self.settle();
    }
    /// The whole bubble that a part is in goes before the one with `next` in it, or behind all others.
    pub fn move_bubble(&mut self, i: Island, next: Option<Island>) {
        let mut v = self.bubbles();
        let Some(at) = v.iter().position(|b| b.contains(&i)) else { return };
        let own = v.remove(at);
        let to = next.and_then(|n| v.iter().position(|b| b.contains(&n))).unwrap_or(v.len());
        v.insert(to, own);
        self.set_bubbles(v);
    }
    /// A place along the edge for a whole bubble, for either way of arranging them.
    pub fn place_bubble(&mut self, i: Island, t: f32) {
        for x in self.bubbles().into_iter().find(|b| b.contains(&i)).unwrap_or_default() {
            self.sides.insert(x, Side::near(t));
            self.spots.insert(x, t.clamp(0.0, 1.0));
        }
    }
    /// The parts that come and go have their place in the row even when they are not there.
    pub fn settle(&mut self) {
        let parts = [(Island::Mail, self.mail, Island::Status), (Island::Phone, self.phone, Island::Status), (Island::Downloads, self.downloads, Island::Pill), (Island::Call, self.calls, Island::Pill), (Island::Alerts, self.alerts, Island::Status), (Island::Clock, self.own_clock, Island::Status)];
        for (i, on, before) in parts {
            if !on {
                self.leave(i);
            } else if !self.order.contains(&i) {
                // Behind the whole bubble, so nothing that belongs together is torn apart.
                let at = self.order.iter().position(|x| *x == before).map_or(self.order.len(), |p| p + 1 + self.order[p + 1..].iter().take_while(|x| self.joined.contains(x)).count());
                self.order.insert(at, i);
            }
        }
        // Its pieces stay where they were put, as long as they are shown.
        for (i, on) in [(Island::Weather, self.sky), (Island::Cog, self.cog), (Island::Power, self.power)] {
            if !(on && self.apart) {
                self.leave(i);
            } else if !self.order.contains(&i) {
                let at = self.order.iter().position(|x| *x == Island::Clock).map_or(self.order.len(), |p| p + 1);
                self.order.insert(at, i);
                if !self.joined.contains(&i) {
                    self.joined.push(i);
                }
            }
        }
        let order = &self.order;
        self.joined.retain(|i| order.contains(i));
        // A bubble is where most of it was: who joins one comes along.
        if !self.elsewhere.is_empty() && !self.whole {
            for b in self.bubbles() {
                let at = |i: &Island| self.elsewhere.get(i).copied().unwrap_or(self.edge);
                let of = |e: Edge| b.iter().filter(|i| at(i) == e).count();
                let to = b.iter().map(at).fold(at(&b[0]), |a, e| if of(e) > of(a) { e } else { a });
                for i in b {
                    self.elsewhere.insert(i, to);
                }
            }
            let edge = self.edge;
            self.elsewhere.retain(|_, e| *e != edge);
        }
    }
    /// Out of the row. Whoever came after it in the same bubble stays with those before it, or begins the bubble now.
    fn leave(&mut self, i: Island) {
        let Some(at) = self.order.iter().position(|x| *x == i) else { return };
        self.order.remove(at);
        if self.joined.contains(&i) {
            self.joined.retain(|x| *x != i);
        } else if let Some(next) = self.order.get(at) {
            self.joined.retain(|x| x != next);
        }
    }
    /// The bubbles, each with what is in it.
    pub fn bubbles(&self) -> Vec<Vec<Island>> {
        let mut out: Vec<Vec<Island>> = vec![];
        for i in &self.order {
            match out.last_mut() {
                Some(b) if self.whole || self.joined.contains(i) => b.push(*i),
                _ => out.push(vec![*i]),
            }
        }
        out
    }
    fn set_bubbles(&mut self, v: Vec<Vec<Island>>) {
        self.joined = v.iter().flat_map(|b| b.iter().skip(1)).copied().collect();
        self.order = v.into_iter().flatten().collect();
    }
    /// Is it on the same glass as others?
    pub fn shares(&self, i: Island) -> bool {
        self.whole || self.bubbles().iter().any(|b| b.len() > 1 && b.contains(&i))
    }
    /// Would a panel of this part open next to the bar?
    pub fn floats(&self) -> bool {
        self.floating_panels
    }
    /// Make every piece a part of its own. It looks the same as before.
    pub fn take_apart(&mut self) {
        if std::mem::replace(&mut self.apart, true) {
            return;
        }
        let host = if self.own_clock { Island::Clock } else { Island::Status };
        let at = self.order.iter().position(|x| *x == host).unwrap_or(self.order.len());
        let first = self.joined.contains(&host);
        self.order.retain(|x| *x != host && !x.piece());
        let mut run: Vec<Island> = self.sky.then_some(Island::Weather).into_iter().collect();
        run.extend((!self.own_clock).then_some(Island::Status));
        run.push(Island::Clock);
        run.extend(self.cog.then_some(Island::Cog).into_iter().chain(self.power.then_some(Island::Power)));
        // They go where it was.
        for x in &run {
            if let Some(s) = self.sides.get(&host).copied() {
                self.sides.insert(*x, s);
            }
            if let Some(e) = self.elsewhere.get(&host).copied() {
                self.elsewhere.insert(*x, e);
            }
        }
        self.joined.retain(|x| !run.contains(x));
        self.joined.extend(run.iter().skip(!first as usize));
        let at = at.min(self.order.len());
        self.order.splice(at..at, run);
        self.own_clock = true;
        self.settle();
    }
    /// As it was: the weather and the buttons are with the clock again.
    pub fn put_together(&mut self) {
        (self.apart, self.whole) = (false, false);
        self.joined.clear();
        self.elsewhere.clear();
        self.settle();
    }
    /// One step to the side: past its neighbour, out of its bubble, or into the next one. `seen` are those that are
    /// there at the moment; the others stay with those they share a bubble with. What is at another edge, or at another
    /// end of this one, is not touched.
    pub fn step(&mut self, i: Island, right: bool, seen: impl Fn(Island) -> bool) {
        let edge = self.edge_of(i);
        let seen = |x: Island| x == i || seen(x);
        let (mut mine, others): (Vec<_>, Vec<_>) = self.bubbles().into_iter().partition(|b| self.edge_of(b[0]) == edge);
        // As they stand on the screen.
        match self.arrange {
            _ if self.whole => {}
            Arrange::Sides => mine.sort_by(|a, b| self.side(self.host(a[0])).at().total_cmp(&self.side(self.host(b[0])).at())),
            Arrange::Free if mine.iter().all(|b| self.spots.contains_key(&self.host(b[0]))) => mine.sort_by(|a, b| self.spots[&self.host(a[0])].total_cmp(&self.spots[&self.host(b[0])])),
            _ => {}
        }
        // Whoever is not there is put next to the same one again. A bubble that is not there at all stays behind the one before it.
        let (mut near, mut gone): (Vec<(Island, Island, bool)>, Vec<(Option<Island>, Vec<Island>)>) = (vec![], vec![]);
        let mut before = None;
        for b in &mine {
            let Some(first) = b.iter().copied().find(|x| seen(*x)) else {
                gone.push((before, b.clone()));
                continue;
            };
            let mut last = None;
            for x in b {
                match last {
                    _ if seen(*x) => last = Some(*x),
                    Some(l) => near.push((*x, l, true)),
                    None => near.push((*x, first, false)),
                }
            }
            before = last;
        }
        let mut v: Vec<Vec<Island>> = mine.into_iter().map(|b| b.into_iter().filter(|x| seen(*x)).collect::<Vec<_>>()).filter(|b| !b.is_empty()).collect();
        if !right {
            v.reverse();
            v.iter_mut().for_each(|b| b.reverse());
        }
        let Some((n, k)) = v.iter().enumerate().find_map(|(n, b)| Some((n, b.iter().position(|x| *x == i)?))) else { return };
        // Whose place it shares from now on, or did until now.
        let mut host = None;
        if k + 1 < v[n].len() {
            v[n].swap(k, k + 1);
        } else if v[n].len() > 1 {
            if self.whole {
                return;
            }
            v[n].pop();
            host = v[n].first().copied();
            v.insert(n + 1, vec![i]);
        } else if n + 1 < v.len() {
            v.remove(n);
            host = Some(if right { v[n][0] } else { v[n][v[n].len() - 1] });
            v[n].insert(0, i);
        }
        if !right {
            v.reverse();
            v.iter_mut().for_each(|b| b.reverse());
        }
        let find = |v: &Vec<Vec<Island>>, y: Island| v.iter().enumerate().find_map(|(n, q)| Some((n, q.iter().position(|x| *x == y)?)));
        for (x, by, after) in near.iter().filter(|n| !n.2).chain(near.iter().rev().filter(|n| n.2)) {
            if let Some((n, k)) = find(&v, *by) {
                v[n].insert(k + *after as usize, *x);
            }
        }
        for (before, b) in gone.into_iter().rev() {
            let at = before.and_then(|x| find(&v, x)).map_or(0, |p| p.0 + 1);
            v.insert(at, b);
        }
        // The one that a bubble has its place from can be another one now.
        if let Some(h) = host.map(|h| self.host(h)) {
            v.iter().filter(|b| b.contains(&i) || b.contains(&h)).for_each(|b| self.gather(b, h));
        }
        v.extend(others);
        self.set_bubbles(v);
        self.settle();
    }
    /// All of them are where that one is.
    fn gather(&mut self, all: &[Island], host: Island) {
        let (side, spot) = (self.side(host), self.spots.get(&host).copied());
        for x in all {
            self.sides.insert(*x, side);
            if let Some(t) = spot {
                self.spots.insert(*x, t);
            }
        }
    }
    /// The one that a bubble has its place from. What comes and goes has none of its own to give: otherwise the others
    /// would jump whenever it does.
    pub fn host(&self, i: Island) -> Island {
        let b = self.bubbles().into_iter().find(|b| b.contains(&i)).filter(|_| !self.whole).unwrap_or(vec![i]);
        let known = |x: &&Island| !x.comes_and_goes() && (self.spots.contains_key(x) || self.sides.contains_key(x));
        *b.iter().find(known).or_else(|| b.iter().find(|x| !x.comes_and_goes())).unwrap_or(&b[0])
    }
    /// Put a part somewhere else, wherever it was before. Whom it leaves behind stays together.
    pub fn put(&mut self, i: Island, to: Place) {
        self.take_apart();
        if matches!(to, Place::With(n, _) if n == i || !self.order.contains(&n)) || !self.order.contains(&i) {
            return;
        }
        // Whoever got their place from it keeps that.
        let was = self.bubbles().into_iter().find(|b| b.contains(&i)).unwrap_or_default();
        self.gather(&was, self.host(i));
        self.leave(i);
        match to {
            Place::With(n, after) => {
                let at = self.order.iter().position(|x| *x == n).unwrap_or(0);
                let (host, edge) = (self.host(n), self.edge_of(n));
                self.order.insert(at + after as usize, i);
                // Before the first one of a bubble it is the first one now.
                self.joined.push(if after || self.joined.contains(&n) { i } else { n });
                self.gather(&[i], host);
                self.elsewhere.insert(i, edge);
            }
            Place::Alone(edge, t, next) => {
                let first = next.and_then(|n| self.bubbles().into_iter().find(|b| b.contains(&n))).map(|b| b[0]);
                let at = first.and_then(|n| self.order.iter().position(|x| *x == n)).unwrap_or(self.order.len());
                self.order.insert(at, i);
                self.elsewhere.insert(i, edge);
                self.sides.insert(i, Side::near(t));
                self.spots.insert(i, t.clamp(0.0, 1.0));
            }
        }
        self.settle();
    }
    /// Move it to that place in the row. Between two that share a bubble it shares it, too.
    pub fn move_to(&mut self, i: Island, order: Vec<Island>) {
        let was = self.order.clone();
        if let Some(at) = was.iter().position(|x| *x == i) {
            if self.joined.contains(&i) {
                self.joined.retain(|x| *x != i);
            } else if let Some(next) = was.get(at + 1) {
                self.joined.retain(|x| x != next);
            }
        }
        self.order = order;
        let next = self.order.iter().position(|x| *x == i).and_then(|at| self.order.get(at + 1));
        if next.is_some_and(|n| self.joined.contains(n)) {
            self.joined.push(i);
        }
    }
    pub fn toggle_tray_pin(&mut self, key: &str) {
        if self.tray_pins.iter().any(|k| k == key) {
            self.tray_pins.retain(|k| k != key);
        } else {
            self.tray_pins.push(key.to_owned());
            if !self.order.contains(&Island::Tray) {
                let at = self.order.iter().position(|i| *i == Island::Status).unwrap_or(0);
                self.order.insert(at, Island::Tray);
            }
        }
    }
}

impl Bar {
    pub const ICON_SIZE_MIN: f32 = 16.0;
    pub const ICON_SIZE_MAX: f32 = 32.0;
    /// How large the icon under the pointer gets.
    pub const GROWTH: f32 = 1.4;
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Home {
    pub media: bool,
    pub timer: bool,
    pub stash: bool,
    pub todo: bool,
    pub notifications: bool,
    pub calendar: bool,
    /// Whether the stash, the to-dos and the notifications are shown, or only their names.
    pub lists: bool,
    pub focus_minutes: i64,
    /// Laid out in tiles: timer, to-dos, how the PC is doing, the week.
    pub tiles: bool,
    /// The music has a panel of its own, which a click on the song opens, and is not in this one.
    pub apart: bool,
    /// The large player has the colour of the cover.
    pub tinted: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WeatherCfg {
    pub town: Option<Town>,
    pub units: Units,
    /// `None`: what goes with the unit of the temperature.
    pub wind: Option<Speed>,
    pub rain: Option<Depth>,
    /// Hours from one column of the forecast to the next.
    pub step: usize,
    pub days: usize,
    /// What the map shows, and how much of the world.
    pub layer: Layer,
    pub zoom: usize,
}
impl WeatherCfg {
    pub fn wind(&self) -> Speed {
        self.wind.unwrap_or(if self.units == Units::Fahrenheit { Speed::Mph } else { Speed::Kmh })
    }
    pub fn rain(&self) -> Depth {
        self.rain.unwrap_or(if self.units == Units::Fahrenheit { Depth::Inch } else { Depth::Mm })
    }
    /// From km/h, with the unit.
    pub fn speed(&self, kmh: f32) -> String {
        let (k, unit) = match self.wind() {
            Speed::Kmh => (1.0, crate::i18n::tr("km/h")),
            Speed::Mph => (0.621_371, "mph"),
            Speed::Ms => (1.0 / 3.6, "m/s"),
            Speed::Knots => (0.539_957, "kn"),
        };
        format!("{:.0} {unit}", kmh * k)
    }
    /// From millimetres in an hour, with the unit.
    pub fn depth(&self, mm: f32) -> String {
        let s = match self.rain() {
            Depth::Mm if mm >= 9.95 => format!("{mm:.0} mm/h"),
            Depth::Mm => format!("{mm:.1} mm/h"),
            Depth::Inch => format!("{:.2} in/h", mm / 25.4),
        };
        if crate::i18n::decimal_comma() {
            s.replace('.', ",")
        } else {
            s
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SearchCfg {
    pub engine: Engine,
    pub files: bool,
    pub recent: bool,
    /// Every app below the folders in Start; without it the search still finds them.
    pub all_apps: bool,
    /// Apps kept out of that list, under a heading of their own at its end.
    pub hidden: Vec<String>,
    pub folders: Vec<Folder>,
}

/// Apps kept together in Start.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Folder {
    pub name: String,
    pub apps: Vec<String>,
}

impl SearchCfg {
    /// A new folder, with these apps in it. Returns which one it is.
    pub fn new_folder(&mut self, name: &str, apps: Vec<String>) -> usize {
        let taken = |n: &str| self.folders.iter().any(|f| f.name == n);
        let name = (1..).map(|i| if i == 1 { name.to_string() } else { format!("{name} {i}") }).find(|n| !taken(n)).unwrap_or_default();
        self.folders.push(Folder { name, apps });
        self.folders.len() - 1
    }
    /// Put an app into a folder, or take it out.
    pub fn put(&mut self, folder: usize, id: &str, on: bool) {
        let Some(f) = self.folders.get_mut(folder) else { return };
        if !on {
            f.apps.retain(|a| a != id);
        } else if !f.apps.iter().any(|a| a == id) {
            f.apps.push(id.into());
        }
    }
    /// Move an app within its folder to where another one is.
    pub fn arrange(&mut self, folder: usize, id: &str, to: &str) {
        let Some(f) = self.folders.get_mut(folder) else { return };
        let at = |x: &str| f.apps.iter().position(|a| a == x);
        if let (Some(a), Some(b)) = (at(id), at(to)) {
            let x = f.apps.remove(a);
            f.apps.insert(b, x);
        }
    }
    /// Move a folder to where another one is.
    pub fn move_folder(&mut self, from: usize, to: usize) {
        if from.max(to) < self.folders.len() {
            let f = self.folders.remove(from);
            self.folders.insert(to, f);
        }
    }
    pub fn hide(&mut self, id: &str, on: bool) {
        self.hidden.retain(|a| a != id);
        if on {
            self.hidden.push(id.into());
        }
    }
    /// An app is gone for good.
    pub fn forget(&mut self, id: &str) {
        self.hidden.retain(|a| a != id);
        self.folders.iter_mut().for_each(|f| f.apps.retain(|a| a != id));
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Alerts {
    pub do_not_disturb: bool,
    pub in_pill: bool,
    pub codes: bool,
    pub seconds: u32,
    pub agents: Agents,
    /// Screenshots wait in the pill for a moment, to be dragged somewhere.
    pub shots: bool,
    pub muted: Vec<String>,
    /// They come in at the corner of the screen, not in the pill.
    pub corner: bool,
    /// Keep the banners of Windows off the screen meanwhile.
    pub only_ours: bool,
    /// Nothing comes up while others can see the screen.
    pub quiet_shared: bool,
    /// A finished download waits for a moment, to be opened or dragged away.
    pub finished: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Games {
    pub step_aside: bool,
    pub exes: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Feeds {
    pub github: String,
    pub calendars: Vec<String>,
    pub clipboard: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ai {
    /// Read what T3 Code knows.
    pub t3: bool,
    /// Read what the Claude app and Claude Code tell.
    pub claude: bool,
    pub codex: bool,
    /// Files and https addresses with numbers of one's own.
    pub sources: Vec<String>,
    pub number: Number,
    pub count: Count,
    pub detail: Detail,
    pub warn: bool,
    /// By account. For the others see `usage::seats`.
    pub accounts: BTreeMap<String, Seat>,
}

impl Default for General {
    fn default() -> Self {
        Self {
            language: crate::i18n::AUTO.into(),
            name: String::new(),
            size: Size::Normal,
            replace_taskbar: true,
            win_key: true,
            alt_tab: true,
            media_keys: true,
            clips_key: true,
            clock: Clock::Auto,
            week_starts_monday: true,
            welcomed: false,
            updates: true,
            date: true,
            step: 2,
            wheel: true,
            desk_menu: true,
        }
    }
}
impl Default for Look {
    fn default() -> Self {
        Self {
            theme: Theme::Auto,
            glass: Glass::Live,
            tint: 0.62,
            accent: String::new(),
            font: String::new(),
            style: MotionStyle::Springy,
            speed: MotionSpeed::Normal,
            marquee: true,
            album_colour: true,
            design: Design::Classic,
            picture: String::new(),
            picture_strength: 0.35,
            parts: BTreeMap::new(),
            colors: Colors::default(),
            part_colors: BTreeMap::new(),
            themes: vec![],
            night: None,
            unfold: false,
            pointer: Pointer::Windows,
            pointer_size: 1.0,
            pointer_sway: true,
            pointer_form: Default::default(),
            pointer_color: String::new(),
            effects: Effects::default(),
        }
    }
}
impl Default for Bar {
    fn default() -> Self {
        use Island::*;
        Self {
            edge: Edge::Bottom,
            order: vec![Disk, Memory, Cpu, Status, Alerts, Phone, Mail, Pill, Call, Downloads, Apps, Ai],
            all_screens: true,
            apps_on: AppsOn::Everywhere,
            floating_panels: false,
            hide: Hide::Never,
            reserve_space: true,
            icon_size: 26.0,
            magnify: true,
            magnify_bar: true,
            middle_click_closes: false,
            labels: true,
            previews: true,
            player: true,
            disk: DiskShows::Free,
            pins: None,
            hidden_apps: vec![],
            icons: BTreeMap::new(),
            start_pins: None,
            tray_pins: vec![],
            jumps: true,
            badges: false,
            cog: true,
            power: false,
            calls: true,
            call_keys: String::new(),
            downloads: true,
            tiles: Tile::ALL[..Tile::FIRST].to_vec(),
            arrange: Arrange::Together,
            sides: BTreeMap::new(),
            movable: false,
            spots: BTreeMap::new(),
            gap: Self::GAP,
            dividers: false,
            hide_after: 0,
            show_after: 0,
            wave: Wave::Normal,
            drop_files: false,
            drag_off: false,
            grouped: true,
            sky: true,
            search: false,
            task_view: false,
            own_clock: false,
            alerts: true,
            mail: true,
            phone: true,
            whole: false,
            apart: false,
            joined: vec![],
            elsewhere: BTreeMap::new(),
            upright: false,
            call_bars: false,
        }
    }
}
impl Default for Home {
    fn default() -> Self {
        Self { media: true, timer: true, stash: true, todo: true, notifications: true, calendar: true, lists: true, focus_minutes: 25, tiles: false, apart: false, tinted: false }
    }
}
impl Default for WeatherCfg {
    fn default() -> Self {
        Self { town: None, units: Units::Celsius, wind: None, rain: None, step: 2, days: 5, layer: Layer::Rain, zoom: 1 }
    }
}
impl Default for SearchCfg {
    fn default() -> Self {
        Self { engine: Engine::Google, files: true, recent: true, all_apps: true, hidden: vec![], folders: vec![] }
    }
}
/// The account whose mail is shown. The password is not in here: Windows keeps it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Mail {
    pub address: String,
    /// Without what Gmail sorts out, such as promotions.
    pub primary: bool,
    /// Say when there is something new.
    pub tell: bool,
    /// Show codes that arrive in the pill.
    pub codes: bool,
    pub read: MarkRead,
    /// Only what is unread.
    pub unread: bool,
    /// Two lines for each message instead of three.
    pub compact: bool,
    /// The buttons on every message in the list.
    pub buttons: Vec<MailButton>,
    /// From one that was archived or deleted go on to the next, and not back to the list.
    pub next: bool,
    /// Below every answer.
    pub signature: String,
}
impl Mail {
    pub const BUTTONS: usize = 3;
    /// One more button, or one less.
    pub fn button(&mut self, b: MailButton) {
        if self.buttons.contains(&b) {
            self.buttons.retain(|x| *x != b);
        } else if self.buttons.len() < Self::BUTTONS {
            self.buttons.push(b);
        }
    }
}
impl Default for Mail {
    fn default() -> Self {
        Self { address: String::new(), primary: true, tell: true, codes: true, read: MarkRead::Opened, unread: false, compact: false, buttons: vec![MailButton::Archive, MailButton::Delete], next: false, signature: String::new() }
    }
}
/// The iPhone, by way of Phone Link. Nothing of it happens until somebody wants it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Phone {
    pub on: bool,
    /// Which of the Bluetooth devices it is. Empty: the one that says so.
    pub device: String,
    /// Reply and press the buttons of a notification.
    pub answer: bool,
    /// Read and write chats in the window of Phone Link, which nobody has promised to keep as it is.
    pub chats: bool,
    /// Search contacts and call them.
    pub dial: bool,
    /// Phone Link shows no banners of its own and makes no sound.
    pub quiet: bool,
    /// Start Phone Link in the background together with this. Otherwise it is started by whoever opens the panel.
    pub start: bool,
    pub photos: bool,
    /// Only say which app it is.
    pub hide: bool,
    /// Apps on the phone that say nothing here.
    pub muted: Vec<String>,
}
impl Default for Phone {
    fn default() -> Self {
        Self { on: false, device: String::new(), answer: true, chats: true, dial: true, quiet: true, start: false, photos: true, hide: false, muted: vec![] }
    }
}
impl Default for Alerts {
    fn default() -> Self {
        Self { do_not_disturb: false, in_pill: true, codes: true, seconds: 6, agents: Agents::Off, shots: true, muted: vec![], corner: false, only_ours: false, quiet_shared: false, finished: false }
    }
}
impl Default for Games {
    fn default() -> Self {
        Self { step_aside: true, exes: vec![] }
    }
}
impl Default for Feeds {
    fn default() -> Self {
        Self { github: String::new(), calendars: vec![], clipboard: true }
    }
}

impl Default for Ai {
    fn default() -> Self {
        Self { t3: true, claude: true, codex: true, sources: vec![], number: Number::Fullest, count: Count::Left, detail: Detail::Rings, warn: true, accounts: BTreeMap::new() }
    }
}
impl Ai {
    /// What to show for a limit of which this share, 0–1, is used.
    pub fn shown(&self, used: f32) -> f32 {
        match self.count {
            Count::Left => 1.0 - used,
            Count::Used => used,
        }
    }
}
/// Before 2.3 a style brought its colours along, and the icons under the pointer came out of the bar. What somebody had is
/// taken over: the shapes by their new names, and the rest as colours and switches.
fn older(mut t: toml::Table) -> toml::Table {
    use toml::Value::{Boolean, Float, String as Text, Table};
    const NAMES: [(&str, &str); 8] = [("ink", "classic"), ("frost", "classic"), ("steps", "equalizer"), ("dials", "gauges"), ("blocks", "poster"), ("wire", "list"), ("paper", "classic"), ("aura", "classic")];
    let Some(Table(look)) = t.get_mut("look") else { return t };
    let old = |d: &str| NAMES.iter().find(|n| n.0 == d).copied();
    let now = look.get("design").and_then(|d| d.as_str()).unwrap_or("ink").to_string();
    // Everything that is written down has all of its values, so one of the new ones tells which version it is from.
    let was = look.get("colors").and_then(|c| c.as_table()).is_some_and(|c| c.contains_key("clear")) || NAMES.iter().all(|n| n.0 != now);
    if was {
        return t;
    }
    let thin = look.get("tint").and_then(|v| v.as_float()).is_some_and(|v| v < 0.58);
    let dress = |c: &mut toml::Table, d: &str| {
        c.insert("clear".into(), Boolean(d == "frost" || thin));
        match d {
            "wire" => drop(c.insert("edges".into(), Float(2.0))),
            "aura" => drop(c.insert("glow".into(), Boolean(true))),
            "paper" if c.get("back").and_then(|b| b.as_str()).is_none_or(str::is_empty) => {
                for (k, v) in [("back", "#2b251d"), ("fade", "#241f18"), ("text", "#f4ead9")] {
                    c.insert(k.into(), Text(v.into()));
                }
            }
            _ => {}
        }
    };
    let all = look.get("colors").and_then(|c| c.as_table()).cloned().unwrap_or_default();
    let parts = look.get("parts").and_then(|c| c.as_table()).cloned().unwrap_or_default();
    let mut own = look.get("part_colors").and_then(|c| c.as_table()).cloned().unwrap_or_default();
    // Panels with a style that was about its colours keep those, too.
    for (k, d) in &parts {
        if let Some(d) = d.as_str().filter(|d| ["frost", "wire", "paper", "aura"].contains(d) || ["frost", "wire", "paper", "aura"].contains(&now.as_str())) {
            let mut c = own.get(k).and_then(|c| c.as_table()).unwrap_or(&all).clone();
            dress(&mut c, d);
            own.insert(k.clone(), Table(c));
        }
    }
    for (k, c) in own.iter_mut() {
        if let (false, Table(c)) = (parts.contains_key(k), c) {
            dress(c, &now);
        }
    }
    let mut c = all;
    dress(&mut c, &now);
    // Colours that nobody kept would be hard to find again.
    let text = |k: &str| c.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
    if !text("back").is_empty() {
        let mut mine = c.clone();
        mine.insert("accent".into(), Text(look.get("accent").and_then(|a| a.as_str()).filter(|a| a.starts_with('#')).unwrap_or("").into()));
        let mut one = toml::Table::new();
        one.insert("name".into(), Text("My colours".into()));
        one.insert("colors".into(), Table(mine));
        let kept = look.entry("themes").or_insert(toml::Value::Array(vec![]));
        if let Some(kept) = kept.as_array_mut().filter(|k| k.len() < THEMES_KEPT) {
            let same = |t: &toml::Value| t.get("colors").is_some_and(|k| ["back", "fade", "text"].iter().all(|x| k.get(x).and_then(|v| v.as_str()).unwrap_or("") == text(x)));
            if !kept.iter().any(same) {
                kept.push(Table(one));
            }
        }
    }
    look.insert("colors".into(), Table(c));
    look.insert("part_colors".into(), Table(own));
    look.insert("design".into(), Text(old(&now).map_or("classic", |n| n.1).into()));
    let parts = parts.into_iter().filter_map(|(k, d)| Some((k, Text(old(d.as_str()?)?.1.into())))).collect();
    look.insert("parts".into(), Table(parts));
    t
}
/// From 2.1 to 2.4 there were several ways for the icons to grow, and none of them was good. Now there is the one from before.
fn one_way_to_grow(t: &mut toml::Table) {
    if let Some(toml::Value::Table(bar)) = t.get_mut("bar") {
        if bar.remove("magnify_by").is_some() {
            bar.insert("magnify".into(), true.into());
            bar.insert("magnify_bar".into(), true.into());
        }
    }
}
/// What is on for everybody new stays off for whoever has had this for longer than there is such a thing.
fn as_it_was(t: &mut toml::Table) {
    if let Some(toml::Value::Table(bar)) = t.get_mut("bar").filter(|b| b.get("order").is_some()) {
        bar.entry("grouped").or_insert(false.into());
        bar.entry("alerts").or_insert(false.into());
        bar.entry("movable").or_insert(true.into());
    }
}
impl Config {
    /// One bad value must not throw away the whole file, so each section is read on its own.
    pub fn parse(text: &str) -> Config {
        let Ok(t) = text.parse::<toml::Table>() else { return Config::default() };
        fn section<T: for<'a> Deserialize<'a> + Default + Serialize>(t: &toml::Table, k: &str) -> T {
            let Some(v) = t.get(k) else { return T::default() };
            if let Ok(x) = v.clone().try_into() {
                return x;
            }
            // Drop the keys that do not parse, keep the rest.
            let mut good = toml::Table::new();
            for (key, val) in v.as_table().into_iter().flatten() {
                let mut one = toml::Table::new();
                one.insert(key.clone(), val.clone());
                if toml::Value::Table(one).try_into::<T>().is_ok() {
                    good.insert(key.clone(), val.clone());
                }
            }
            toml::Value::Table(good).try_into().unwrap_or_default()
        }
        let mut t = older(t);
        one_way_to_grow(&mut t);
        as_it_was(&mut t);
        let t = &t;
        let mut c = Config {
            general: section(t, "general"),
            look: section(t, "look"),
            bar: section(t, "bar"),
            home: section(t, "home"),
            weather: section(t, "weather"),
            search: section(t, "search"),
            alerts: section(t, "alerts"),
            mail: section(t, "mail"),
            phone: section(t, "phone"),
            games: section(t, "games"),
            feeds: section(t, "feeds"),
            ai: section(t, "ai"),
            tools: section(t, "tools"),
        };
        c.repair();
        c
    }
    /// Without ours, those of Windows are all there is.
    pub fn hides_banners(&self) -> bool {
        self.alerts.in_pill && self.alerts.only_ours
    }
    /// Does anything need the notifications of other programs? If not, nobody reads them.
    pub fn reads_notifications(&self) -> bool {
        self.home.notifications || self.alerts.in_pill || self.alerts.codes || self.bar.alerts || self.phone.on
    }
    pub fn repair(&mut self) {
        // A language this version does not have, from a newer one or a typo, follows the system.
        if crate::i18n::find(&self.general.language).is_none() {
            self.general.language = crate::i18n::AUTO.into();
        }
        let mut seen = std::collections::HashSet::new();
        self.bar.order.retain(|i| seen.insert(*i));
        for (must, at) in [(Island::Pill, self.bar.order.len() / 2), (Island::Status, 0), (Island::Apps, usize::MAX)] {
            if !self.bar.order.contains(&must) {
                self.bar.order.insert(at.min(self.bar.order.len()), must);
            }
        }
        self.bar.settle();
        let mut seen = vec![];
        self.mail.buttons.retain(|b| !seen.contains(b) && { seen.push(*b); true });
        self.mail.buttons.truncate(Mail::BUTTONS);
        self.bar.gap = if self.bar.gap.is_finite() { self.bar.gap.clamp(0.0, Bar::GAP_MOST).round() } else { Bar::GAP };
        self.bar.spots.retain(|_, v| v.is_finite());
        self.bar.spots.values_mut().for_each(|v| *v = v.clamp(0.0, 1.0));
        (self.bar.hide_after, self.bar.show_after) = (self.bar.hide_after.min(Bar::SLOWEST), self.bar.show_after.min(Bar::SLOWEST));
        let mut seen = vec![];
        self.bar.tiles.retain(|t| !seen.contains(t) && { seen.push(*t); true });
        self.general.step = self.general.step.clamp(1, 20);
        self.look.tint = if self.look.tint.is_finite() { self.look.tint.clamp(0.3, 0.95) } else { 0.62 };
        self.look.pointer_size = if self.look.pointer_size.is_finite() { self.look.pointer_size.clamp(Look::POINTER_MIN, Look::POINTER_MAX) } else { 1.0 };
        self.look.picture_strength = if self.look.picture_strength.is_finite() { self.look.picture_strength.clamp(0.05, 1.0) } else { 0.35 };
        self.bar.icon_size = if self.bar.icon_size.is_finite() { self.bar.icon_size.clamp(Bar::ICON_SIZE_MIN, Bar::ICON_SIZE_MAX).round() } else { 26.0 };
        if !matches!(self.look.accent.as_str(), "" | "windows") && Color::parse(&self.look.accent).is_none() {
            self.look.accent.clear();
        }
        self.look.colors.repair();
        self.look.colors.accent.clear();
        self.look.part_colors.retain(|k, _| Part::ALL.iter().any(|p| p.key() == k));
        self.look.part_colors.values_mut().for_each(Colors::repair);
        self.look.themes.truncate(THEMES_KEPT);
        self.look.themes.iter_mut().for_each(|t| t.colors.repair());
        self.look.night.iter_mut().for_each(Colors::repair);
        self.tools.gap = if self.tools.gap.is_finite() { self.tools.gap.clamp(0.0, 40.0).round() } else { 10.0 };
        self.alerts.seconds = self.alerts.seconds.clamp(2, 60);
        self.weather.step = self.weather.step.clamp(1, 3);
        self.weather.days = self.weather.days.clamp(3, 7);
        self.weather.zoom = self.weather.zoom.min(crate::map::ZOOMS.len() - 1);
        self.home.focus_minutes = self.home.focus_minutes.clamp(1, 240);
    }
    /// Everything as it was at first, but for what somebody has put together: apps, folders, calendars, notes of the look.
    pub fn usual(&self) -> Config {
        let mut c = Config::default();
        let (g, b) = (&self.general, &self.bar);
        (c.general.name, c.general.language, c.general.welcomed) = (g.name.clone(), g.language.clone(), true);
        (c.bar.pins, c.bar.start_pins, c.bar.icons, c.bar.hidden_apps, c.bar.tray_pins) = (b.pins.clone(), b.start_pins.clone(), b.icons.clone(), b.hidden_apps.clone(), b.tray_pins.clone());
        c.bar.tiles = b.tiles.clone();
        if b.order.contains(&Island::Tray) {
            c.bar.order.insert(0, Island::Tray);
        }
        (c.search.folders, c.search.hidden) = (self.search.folders.clone(), self.search.hidden.clone());
        (c.weather, c.feeds, c.ai) = (self.weather.clone(), self.feeds.clone(), self.ai.clone());
        // Signing out is a matter of its own.
        c.mail.address.clone_from(&self.mail.address);
        (c.phone.device, c.phone.muted) = (self.phone.device.clone(), self.phone.muted.clone());
        (c.games.exes, c.alerts.muted, c.look.themes) = (self.games.exes.clone(), self.alerts.muted.clone(), self.look.themes.clone());
        c.repair();
        c
    }
    pub fn load(path: &Path) -> Config {
        let Some(t) = crate::store::read(path) else { return Config::default() };
        if t.parse::<toml::Table>().is_err() {
            // A slip made by hand would otherwise be lost for good with the next change.
            let _ = std::fs::copy(path, path.with_extension("broken.toml"));
        }
        Config::parse(&t)
    }
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let text = toml::to_string_pretty(self).map_err(std::io::Error::other)?;
        crate::store::write_atomic(path, text.as_bytes())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_bubble_moves_as_a_whole() {
        use Island::*;
        let mut b = Bar { order: vec![Pill, Apps, Tray, Status], joined: vec![Tray], ..Default::default() };
        b.move_bubble(Tray, Some(Pill));
        assert_eq!(b.bubbles(), [vec![Apps, Tray], vec![Pill], vec![Status]]);
        b.move_bubble(Apps, None);
        assert_eq!(b.bubbles(), [vec![Pill], vec![Status], vec![Apps, Tray]]);
        b.place_bubble(Tray, 0.27);
        assert_eq!((b.side(Apps), b.side(Tray), b.side(Pill)), (Side::InnerLeft, Side::InnerLeft, Side::Middle));
    }
    #[test]
    fn any_part_goes_to_any_other() {
        use super::*;
        let mut b = Config::default().bar;
        (b.sky, b.cog, b.power, b.calls, b.downloads) = (true, true, true, true, true);
        b.arrange = Arrange::Free;
        b.put(Island::Power, Place::With(Island::Apps, true));
        assert!(b.bubbles().contains(&vec![Island::Apps, Island::Power]), "{:?}", b.bubbles());
        b.put(Island::Weather, Place::With(Island::Apps, false));
        assert!(b.bubbles().contains(&vec![Island::Weather, Island::Apps, Island::Power]), "{:?}", b.bubbles());
        // On its own at the top, halfway between the end and the middle; back into the middle of a bubble.
        b.put(Island::Apps, Place::Alone(Edge::Top, 0.27, None));
        assert!(b.bubbles().contains(&vec![Island::Weather, Island::Power]) && b.edge_of(Island::Apps) == Edge::Top && b.side(Island::Apps) == Side::InnerLeft);
        assert_eq!(b.spots[&Island::Apps], 0.27);
        b.put(Island::Pill, Place::With(Island::Apps, false));
        assert!(b.edge_of(Island::Pill) == Edge::Top && b.spots[&Island::Pill] == 0.27 && b.shares(Island::Apps));
        // Everything with everything, and nobody gets lost or is there twice.
        let mut all = b.order.clone();
        all.sort();
        let mut n = 0usize;
        for i in all.clone() {
            for j in all.clone() {
                n += 1;
                match n % 3 {
                    0 => b.put(i, Place::Alone(Edge::ALL[n % 4], (n % 10) as f32 / 9.0, Some(j))),
                    k => b.put(i, Place::With(j, k == 1)),
                }
                let mut now = b.order.clone();
                now.sort();
                assert_eq!(now, all);
                for x in b.bubbles() {
                    assert!(x.iter().all(|y| b.edge_of(*y) == b.edge_of(x[0])), "{x:?}");
                }
                assert!(n % 3 == 0 || i == j || b.bubbles().iter().any(|x| x.contains(&i) && x.contains(&j)), "{i:?} {j:?}");
            }
        }
    }
    #[test]
    fn a_bubble_does_not_jump_when_something_comes() {
        use super::*;
        let mut b = Config::default().bar;
        b.arrange = Arrange::Free;
        b.spots.insert(Island::Status, 1.0);
        b.put(Island::Downloads, Place::With(Island::Status, false));
        b.spots.remove(&Island::Downloads);
        assert_eq!(b.host(Island::Downloads), Island::Status);
        for s in Side::ROW {
            assert_eq!(Side::near(s.at()), s);
        }
    }
    /// Top: power, settings, clock and weather, each alone. Bottom: the others.
    fn spread_out() -> super::Bar {
        use super::*;
        let mut b = Config::default().bar;
        (b.sky, b.cog, b.power, b.calls, b.downloads, b.alerts) = (true, true, true, true, true, true);
        b.take_apart();
        for i in [Island::Power, Island::Cog, Island::Clock, Island::Weather] {
            for _ in 0..30 {
                if !b.shares(i) {
                    break;
                }
                b.step(i, true, |_| true);
            }
            b.send(i, Edge::Top);
        }
        b
    }
    #[test]
    fn what_is_at_another_edge_stays_as_it_is() {
        use super::*;
        let top = |b: &Bar| b.bubbles().into_iter().filter(|x| b.edge_of(x[0]) == Edge::Top).collect::<Vec<_>>();
        let start = spread_out();
        let was = top(&start);
        assert!(was.len() == 4 && was.iter().all(|b| b.len() == 1), "{was:?}");
        let bottom: Vec<Island> = start.order.iter().copied().filter(|i| start.edge_of(*i) == Edge::Bottom).collect();
        for arrange in [Arrange::Together, Arrange::Sides, Arrange::Free] {
            for hidden in [vec![], vec![Island::Downloads, Island::Call], vec![Island::Pill]] {
                for i in bottom.iter().filter(|i| !hidden.contains(i)) {
                    for right in [true, false] {
                        let mut b = start.clone();
                        b.arrange = arrange;
                        for n in 0..14 {
                            b.step(*i, right, |x| !hidden.contains(&x));
                            assert_eq!(top(&b), was, "{i:?} {right} {n} {arrange:?}");
                            let (mut x, mut y) = (b.order.clone(), start.order.clone());
                            (x.sort(), y.sort());
                            assert_eq!(x, y, "somebody got lost");
                        }
                        assert_eq!(b.edge_of(*i), Edge::Bottom);
                    }
                }
            }
        }
        // Two at the top that share a bubble go on sharing it.
        let mut b = start.clone();
        b.step(was[0][0], true, |_| true);
        let pair = top(&b);
        assert_eq!(pair.len(), 3);
        for i in &bottom {
            b.step(*i, true, |x| x != Island::Downloads);
            b.step(*i, false, |x| x != Island::Call);
        }
        assert_eq!(top(&b), pair);
        // Something that is switched off does not join its neighbours.
        for off in [|b: &mut Bar| b.power = false, |b: &mut Bar| b.downloads = false, |b: &mut Bar| b.alerts = false] {
            let mut b = start.clone();
            off(&mut b);
            b.settle();
            assert!(top(&b).iter().all(|x| x.len() == 1), "{:?}", b.bubbles());
        }
    }
    #[test]
    fn a_step_goes_to_who_stands_next_to_it() {
        use super::*;
        let mut b = Config::default().bar;
        b.take_apart();
        b.arrange = Arrange::Sides;
        let first = b.bubbles();
        for (n, x) in first.iter().enumerate() {
            for i in x {
                // The other way round than in the row.
                b.sides.insert(*i, if n == 0 { Side::Right } else { Side::Left });
            }
        }
        let i = first[0][0];
        for _ in first[0].iter().skip(1) {
            b.step(i, false, |_| true);
        }
        let alone = first[0].len() == 1;
        b.step(i, false, |_| true);
        assert!(alone && b.side(i) == Side::Left && b.shares(i) || !alone, "{:?}", b.bubbles());
        assert!(b.bubbles().iter().all(|x| x.iter().all(|i| b.side(*i) == b.side(x[0]))));
    }
    #[test]
    fn nothing_new_for_those_who_had_it_before() {
        assert!(Config::default().bar.grouped && Config::parse("").bar.grouped);
        assert!(!Config::parse("[bar]\norder = [\"pill\", \"status\", \"apps\"]\n").bar.grouped);
        assert!(Config::parse("[bar]\norder = [\"pill\", \"status\", \"apps\"]\ngrouped = true\n").bar.grouped);
    }
    use super::*;
    #[test]
    fn parts_move_from_bubble_to_bubble() {
        use Island::*;
        let mut b = Bar { order: vec![Apps, Pill, Status, Mail], power: true, phone: false, calls: false, downloads: false, alerts: false, ..Default::default() };
        assert!(!b.shares(Status) && b.bubbles().len() == 4);
        b.take_apart();
        assert_eq!(b.bubbles(), [vec![Apps], vec![Pill], vec![Weather, Status, Clock, Cog, Power], vec![Mail]]);
        assert!(b.shares(Cog) && !b.shares(Mail) && b.own_clock);
        let all = |_| true;
        // Out to the right, then into the next one.
        b.step(Power, true, all);
        assert_eq!(b.bubbles()[2..], [vec![Weather, Status, Clock, Cog], vec![Power], vec![Mail]]);
        b.step(Power, true, all);
        assert_eq!(b.bubbles()[3], [Power, Mail]);
        // All the way to the first one.
        for _ in 0..20 {
            b.step(Cog, false, all);
        }
        assert_eq!(b.bubbles()[..2], [[Cog], [Apps]], "of its own, as far left as it gets");
        b.step(Cog, true, all);
        assert_eq!(b.bubbles()[0], [Cog, Apps]);
        // One that is not there right now is no step, and stays where it was.
        b.step(Pill, true, |i| i != Weather);
        assert_eq!(b.bubbles()[1], [Pill, Weather, Status, Clock]);
        assert_eq!(b.order.iter().filter(|i| **i == Weather).count(), 1);
        // Switched off it goes, and nobody else moves.
        b.cog = false;
        b.settle();
        assert_eq!(b.bubbles()[0], [Apps]);
        b.cog = true;
        b.settle();
        assert_eq!(b.order.iter().filter(|i| **i == Cog).count(), 1);
        b.whole = true;
        assert!(b.bubbles().len() == 1 && b.shares(Mail));
        b.put_together();
        assert!(!b.order.iter().any(|i| i.piece()) && b.bubbles().iter().all(|b| b.len() == 1));
        // Dragged between two of the same bubble it is a part of it. At the end it is not.
        let mut b = Bar { order: vec![Apps, Status, Clock, Pill], joined: vec![Clock], own_clock: true, ..Default::default() };
        b.move_to(Pill, vec![Apps, Status, Pill, Clock]);
        assert_eq!(b.bubbles(), [vec![Apps], vec![Status, Pill, Clock]]);
        b.move_to(Status, vec![Status, Apps, Pill, Clock]);
        assert_eq!(b.bubbles(), [vec![Status], vec![Apps], vec![Pill, Clock]]);
    }
    #[test]
    fn a_bubble_goes_to_another_edge_as_one() {
        use Island::*;
        let mut b = Bar { order: vec![Apps, Pill, Status, Clock, Mail], joined: vec![Clock], own_clock: true, phone: false, calls: false, downloads: false, ..Default::default() };
        assert_eq!(b.edges(), [Edge::Bottom]);
        b.send(Clock, Edge::Right);
        assert!(b.edge_of(Status) == Edge::Right && b.edge_of(Apps) == Edge::Bottom && b.shares(Clock) && !b.shares(Pill));
        b.send(Pill, Edge::Top);
        assert_eq!(b.edges(), [Edge::Bottom, Edge::Top, Edge::Right]);
        // Into the bubble with the clock, once it is there.
        b.send(Mail, Edge::Right);
        b.step(Mail, false, |_| true);
        assert_eq!((b.bubbles().iter().find(|x| x.contains(&Mail)).unwrap().len(), b.edge_of(Mail)), (3, Edge::Right));
        b.whole = true;
        assert!(b.edges() == [Edge::Bottom] && b.edge_of(Pill) == Edge::Bottom);
        b.whole = false;
        b.send(Status, Edge::Bottom);
        b.send(Pill, Edge::Bottom);
        assert!(b.elsewhere.is_empty());
        // The usual edge moves; those elsewhere stay, and one that is there anyway needs no note of it.
        b.send(Pill, Edge::Top);
        b.edge = Edge::Top;
        b.settle();
        assert!(b.elsewhere.is_empty() && b.edges() == [Edge::Top]);
    }
    #[test]
    fn folders_and_hidden_apps_are_kept() {
        let mut s = SearchCfg::default();
        assert_eq!(s.new_folder("New folder", vec!["steam:1".into()]), 0);
        assert_eq!(s.new_folder("New folder", vec![]), 1);
        assert_eq!(s.folders[1].name, "New folder 2");
        for id in ["steam:2", "a", "steam:2"] {
            s.put(0, id, true);
        }
        s.arrange(0, "a", "steam:1");
        assert_eq!(s.folders[0].apps, ["a", "steam:1", "steam:2"]);
        s.put(0, "steam:1", false);
        s.put(9, "x", true);
        s.arrange(0, "gone", "a");
        s.hide("a", true);
        s.hide("a", true);
        s.hide("b", true);
        let c = Config { search: s, ..Default::default() };
        let mut again = Config::parse(&toml::to_string_pretty(&c).unwrap());
        assert_eq!(again, c);
        again.search.forget("a");
        assert_eq!((again.search.hidden.len(), again.search.folders[0].apps.len()), (1, 1));
        // The settings of an older version know nothing of all this.
        let old = Config::parse("[search]\nrecent = false\n[home]\ntodo = false");
        assert!(old.search.folders.is_empty() && old.home.lists && !old.home.todo && !old.search.recent);
    }
    #[test]
    fn middle_click_keeps_the_old_default_and_remembers_the_choice() {
        let mut c = Config::parse("[bar]\nmagnify = false");
        assert!(!c.bar.middle_click_closes);
        c.bar.middle_click_closes = true;
        let saved = Config::parse(&toml::to_string_pretty(&c).unwrap());
        assert!(saved.bar.middle_click_closes);
        assert!(!saved.bar.magnify);
    }

    #[test]
    fn round_trip() {
        let mut c = Config::default();
        c.bar.icons.insert("app".into(), "C:\\x.png".into());
        c.weather.town = Some(Town { name: "Łódź".into(), region: "PL".into(), lat: 51.7, lon: 19.4 });
        c.bar.pins = Some(vec!["a".into()]);
        assert!(!Config::parse("[bar]\nall_screens = false").bar.floating_panels);
        c.bar.floating_panels = true;
        assert!(!c.bar.order.contains(&Island::ShowDesktop));
        c.bar.order.push(Island::ShowDesktop);
        c.look.give(Part::Home, Design::Gauges);
        c.look.give(Part::Bar, c.look.design);
        assert_eq!((c.look.of(Part::Home), c.look.of(Part::Bar), c.look.parts.len()), (Design::Gauges, Design::Classic, 1));
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
    }

    #[test]
    fn what_can_be_arranged_is_off_until_somebody_wants_it() {
        // The settings of the version before this one.
        let old = Config::parse("[bar]\norder = [\"pill\", \"status\", \"apps\"]\nhide = \"always\"");
        let (b, d) = (&old.bar, Bar::default());
        assert_eq!((b.arrange, b.gap, b.dividers, b.hide_after, b.show_after, b.wave), (Arrange::Together, 8.0, false, 0, 0, Wave::Normal));
        assert!(!b.drop_files && !b.drag_off && b.sky && !old.tools.hide_key && b.sides.is_empty() && b.spots.is_empty());
        assert_eq!((d.side(Island::Apps), d.side(Island::ShowDesktop)), (Side::Middle, Side::Right));
        let mut c = old.clone();
        c.bar.sides.insert(Island::ShowDesktop, Side::Middle);
        c.bar.sides.insert(Island::ScreenTime, Side::Left);
        c.bar.spots.insert(Island::Pill, 0.25);
        (c.bar.arrange, c.bar.wave, c.bar.gap) = (Arrange::Free, Wave::Flat, 20.0);
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
        c.bar.spots.insert(Island::Apps, 7.0);
        c.bar.spots.insert(Island::Cpu, f32::NAN);
        (c.bar.gap, c.bar.hide_after) = (-3.0, 99_999);
        c.repair();
        assert_eq!((c.bar.spots.len(), c.bar.spots[&Island::Apps], c.bar.gap, c.bar.hide_after), (2, 1.0, 0.0, 5000));
    }
    #[test]
    fn what_came_with_3_1_and_3_2_is_off_until_somebody_wants_it() {
        let old = Config::parse("[bar]\norder = [\"pill\", \"status\", \"apps\"]\n[home]\nlists = false\n[look]\ntint = 0.5");
        for c in [&old, &Config::default()] {
            let b = &c.bar;
            // The bell came for everybody new with 5.1.
            assert_eq!(old.bar.alerts || old.bar.order.contains(&Island::Alerts), false);
            assert!(!b.power && !b.search && !b.task_view && !b.own_clock && !b.upright && !b.call_bars);
            assert!(!c.look.unfold && !c.home.tiles && !c.home.tinted && !c.alerts.corner);
            assert!(!b.order.contains(&Island::Clock));
            assert!(!b.badges && !c.home.apart && !c.alerts.only_ours && !c.alerts.quiet_shared && !c.alerts.finished && !c.hides_banners());
            assert!(![Tile::Vpn, Tile::Hotspot, Tile::Airplane, Tile::Displays].iter().any(|t| b.tiles.contains(t)));
        }
        let mut c = old.clone();
        (c.bar.own_clock, c.bar.alerts) = (true, true);
        c.repair();
        let at = |c: &Config, i| c.bar.order.iter().position(|x| *x == i).unwrap();
        assert_eq!((at(&c, Island::Clock), at(&c, Island::Alerts)), (at(&c, Island::Status) + 1, at(&c, Island::Status) + 2));
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
        (c.bar.own_clock, c.bar.alerts) = (false, false);
        c.repair();
        assert_eq!(c, old);
    }
    #[test]
    fn tray_pins_keep_their_order_and_their_place_on_the_bar() {
        let mut c = Config::parse("[bar]\norder = [\"status\", \"pill\", \"apps\"]");
        assert!(c.bar.tray_pins.is_empty() && !c.bar.order.contains(&Island::Tray));
        c.bar.toggle_tray_pin("app:chat:1");
        c.bar.toggle_tray_pin("guid:2222");
        assert_eq!(c.bar.tray_pins, ["app:chat:1", "guid:2222"]);
        assert!(c.bar.order.windows(2).any(|pair| pair == [Island::Tray, Island::Status]));
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
        c.bar.toggle_tray_pin("app:chat:1");
        assert_eq!(c.bar.tray_pins, ["guid:2222"]);
        c.bar.order.rotate_left(1);
        c.bar.toggle_tray_pin("guid:2222");
        c.bar.toggle_tray_pin("app:chat:1");
        assert_eq!(c.bar.order.last(), Some(&Island::Tray));
        assert_eq!(c.bar.order.iter().filter(|i| **i == Island::Tray).count(), 1);
    }
    #[test]
    fn languages_round_trip() {
        for lang in ["auto", "en", "pl", "ru"] {
            let c = Config::parse(&format!("[general]\nlanguage = \"{lang}\"\n"));
            assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
            assert_eq!(c.general.language, lang);
        }
        assert_eq!(Config::parse("[general]\nlanguage = \"unknown\"\n").general.language, "auto");
    }
    #[test]
    fn one_bad_value_costs_one_value() {
        let c = Config::parse("[look]\ntint = \"lots\"\nglass = \"solid\"\n[general]\nname = \"Ola\"\nsize = \"gigantic\"\n[bar]\norder = [\"cpu\", \"cpu\"]\n");
        assert_eq!((c.look.glass, c.look.tint, c.general.name.as_str(), c.general.size), (Glass::Solid, 0.62, "Ola", Size::Normal));
        for must in [Island::Pill, Island::Apps, Island::Status] {
            assert_eq!(c.bar.order.iter().filter(|i| **i == must).count(), 1);
        }
        assert_eq!(Config::parse("not toml ["), Config::default());
    }
    #[test]
    fn limits_count_down_unless_told_otherwise() {
        let ai = |s: &str| Config::parse(s).ai;
        assert_eq!((ai("").shown(0.25), ai("[ai]\ncount = \"used\"\n").shown(0.25)), (0.75, 0.25));
    }
    #[test]
    fn a_broken_file_is_kept() {
        let p = std::env::temp_dir().join(format!("smooth-{}.toml", std::process::id()));
        std::fs::write(&p, "[look\ntint = 0.5").unwrap();
        assert_eq!(Config::load(&p), Config::default());
        let copy = p.with_extension("broken.toml");
        assert_eq!(std::fs::read_to_string(&copy).unwrap(), "[look\ntint = 0.5");
        let _ = (std::fs::remove_file(p), std::fs::remove_file(copy));
    }
    #[test]
    fn units_of_the_weather_go_together_until_one_is_chosen() {
        let mut w = Config::parse("[weather]\nunits = \"fahrenheit\"").weather;
        assert_eq!((w.speed(16.0), w.depth(2.54)), ("10 mph".into(), "0.10 in/h".into()));
        w.wind = Some(Speed::Knots);
        assert_eq!(w.speed(18.52), "10 kn");
        w.units = Units::Celsius;
        assert_eq!((w.speed(18.52), w.depth(2.5), w.depth(12.4)), ("10 kn".into(), "2.5 mm/h".into(), "12 mm/h".into()));
        assert_eq!(WeatherCfg::default().speed(9.6), "10 km/h");
        assert_eq!(Config::parse("[weather]\nzoom = 99\ndays = 0\nstep = 0").weather.zoom, crate::map::ZOOMS.len() - 1);
    }
    #[test]
    fn values_are_clamped() {
        let c = Config::parse("[look]\ntint = 9.0\naccent = \"red\"\n[alerts]\nseconds = 0\n");
        assert_eq!((c.look.tint, c.look.accent.as_str(), c.alerts.seconds), (0.95, "", 2));
        assert_eq!(Config::parse("[look]\naccent = \"windows\"\n").look.accent, "windows");
    }
    #[test]
    fn older_looks_are_taken_over() {
        let c = Config::parse("[look]\ndesign = \"frost\"\naccent = \"#afd033\"\n[look.parts]\nhome = \"wire\"\nbar = \"dials\"\n[bar]\nmagnify_by = 0.45\n");
        assert_eq!((c.look.design, c.look.colors.clear, c.look.of(Part::Home), c.look.of(Part::Bar)), (Design::Classic, true, Design::List, Design::Gauges));
        assert!(c.look.colors_of(Some(Part::Home)).outline() && !c.look.colors.outline() && !c.look.colors_of(Some(Part::Bar)).clear);
        assert_eq!((c.look.accent.as_str(), c.bar.magnify, c.look.themes.len()), ("#afd033", true, 0));
        // What somebody has put together is there as a theme.
        let c = Config::parse("[look]\ndesign = \"steps\"\ntint = 0.3\naccent = \"#afd033\"\n[look.colors]\nback = \"#281638\"\nfade = \"#160c20\"\nround = 1.5\n[bar]\nmagnify_bar = true\nmagnify_by = 0.5\n");
        assert_eq!((c.look.design, c.look.colors.back.as_str(), c.look.colors.round, c.look.colors.clear), (Design::Equalizer, "#281638", 1.5, true));
        assert_eq!((c.look.themes.len(), c.look.theme(None)), (1, Some(0)));
        let c = Config::parse("[look]\ndesign = \"paper\"\n");
        assert_eq!((c.look.design, c.look.colors.back.as_str(), c.look.theme(None)), (Design::Classic, "#2b251d", Some(0)));
        // Only once, and never for what is new.
        let again = Config::parse(&toml::to_string_pretty(&c).unwrap());
        assert_eq!(c, again);
        let mut c = Config::default();
        c.look.design = Design::Mosaic;
        assert_eq!(c, Config::parse(&toml::to_string_pretty(&c).unwrap()));
        c.look.design = Design::Classic;
        assert_eq!(c, Config::parse(&toml::to_string_pretty(&c).unwrap()));
    }
    #[test]
    fn tiles_come_and_go() {
        let mut c = Config::default();
        assert_eq!((c.bar.tiles.len(), c.bar.tiles[15]), (16, Tile::Lock));
        c.bar.tiles = vec![Tile::Awake, Tile::Quiet, Tile::Awake];
        c.repair();
        assert_eq!(c.bar.tiles, [Tile::Awake, Tile::Quiet]);
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
        c.bar.tiles.clear();
        assert!(Config::parse(&toml::to_string_pretty(&c).unwrap()).bar.tiles.is_empty());
    }
    #[test]
    fn icons_grow_in_one_way() {
        let c = Config::parse("[bar]\nmagnify = false\nmagnify_by = 0.16\nmagnify_bar = false\n");
        assert!(c.bar.magnify && c.bar.magnify_bar, "what was tried before is forgotten once");
        let mut c = Config::parse("[bar]\nmagnify = false\nmagnify_bar = false\n");
        assert!(!c.bar.magnify && !c.bar.magnify_bar);
        c.bar.magnify = true;
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
    }
    #[test]
    fn folders_go_where_they_are_put() {
        let mut s = SearchCfg::default();
        for n in ["a", "b", "c", "d"] {
            s.new_folder(n, vec![]);
        }
        let names = |s: &SearchCfg| s.folders.iter().map(|f| f.name.as_str()).collect::<String>();
        for (from, to, want) in [(0, 2, "bcad"), (3, 0, "dbca"), (1, 1, "dbca"), (0, 3, "bcad"), (9, 0, "bcad"), (0, 4, "bcad")] {
            s.move_folder(from, to);
            assert_eq!(names(&s), want);
        }
    }
}
