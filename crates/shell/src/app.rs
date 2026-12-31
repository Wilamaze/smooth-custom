//! The program: one thread that waits, hears what happened, changes the state and repaints
//! what the change touched. Between events it sleeps.
use crate::icons::FACE;
use crate::jobs::{self, Link, Loader, Msg, StatsAsk};
use crate::update::Answer;
use crate::overlay::{in_the_middle, Overlay, Panel, Scene, Shown, Side, Slot};
use crate::state::*;
use crate::surface::{Place, Poke, LEAP};
use crate::views::topic;
use crate::win::{self, Call, Ev};
use smooth_compose::{Bitmap, Gfx};
use smooth_core::agents::{Agent, Phase};
use smooth_core::color::Color;
use smooth_core::config::{Burst, Trail, Agents, Config, DiskShows, Edge, Glass, Hide, Island, MotionSpeed, MotionStyle, Seat, Theme, Tile};
use smooth_core::edit::TextBox;
use smooth_core::i18n::tr;
use smooth_core::map;
use smooth_core::release::{Memory, News, Version};
use smooth_core::stash::StashKind;
use smooth_core::store::{self, KeptTimer};
use smooth_core::tray_menu::{self, Foreground, MenuFocus};
use smooth_core::usage::{self, Turn};
use smooth_core::{rect, Rect};
use smooth_motion::{Motion, Speed, Style};
use smooth_platform as os;
use smooth_platform::{audio, keys, media, net, notify, power, taskbar, tray, util, wins};
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::mpsc::{Receiver, Sender};
use std::time::{Duration, Instant};
use windows::core::Result;
use windows::Win32::System::WinRT::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Things that happen at a time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tick {
    Minute,
    /// A button of the mouse has been down for a while.
    Held,
    /// How it is with the iPhone.
    Phone,
    /// Get Phone Link ready, ask it for what was typed, and write down what is known.
    PhoneReady,
    PhoneFind,
    PhoneKeep,
    Second,
    Stats,
    /// Something the pill shows has run out.
    Pill,
    /// The ring of a notification gets shorter.
    Fuse,
    /// Does a banner that was put away have to come back?
    Banner,
    /// Has a program come forward that was told of a click?
    Answer,
    Windows,
    /// Is anything covering a screen?
    Look,
    Cover,
    Tip,
    /// The pointer left a preview.
    Unhover,
    /// Nothing has come of what was started.
    Passing,
    /// Put what was chosen where the user was writing.
    Paste,
    /// The picture of a screenshot reaches the pill.
    Land,
    /// What is being dragged hangs straight again.
    Level,
    Reveal,
    /// Is the window on the pointer still wanted there?
    Haul,
    /// Icons of what is being started hop again.
    Hop,
    Switcher,
    Apps,
    Files,
    Towns,
    /// Is the night light as it was told to be?
    Night,
    /// The PC has woken up: connect to the mail server again.
    Post,
    /// Somebody has looked at a message for long enough to have read it.
    Read,
    /// The row somebody was brought to has been seen.
    Sought,
    /// Long enough was said that something is on the clipboard.
    Copied,
    /// What is in the Recycle Bin on the bar?
    Bin,
    Rescan,
    Weather,
    /// Ask for what the weather map shows.
    Map,
    /// The time on it goes on.
    Play,
    /// Notes to be written to the disk.
    Notes,
    /// Windows of a space are on their way.
    Due,
    /// Write down what is open, and offer what was.
    Remember,
    Ask,
    /// Nobody turns the wheel over an app any more.
    Unheard,
    /// The list of sounds should have been here by now.
    Notch,
    /// Discord has let go of the microphone. Is the call over?
    CallOver,
    Calendars,
    Github,
    Limits,
    Agents,
    /// Is there a new version?
    Update,
    /// What an update has left behind can go.
    Clean,
    Save,
    Restyle,
    /// Other edges have a part of the bar now.
    Reserve,
    Display,
    Trim,
    /// The second click of a double click on a tray icon did not come.
    TrayClick,
    /// Give a tray app time to take focus or finish exiting.
    TrayMenu,
}

struct TrayMenu {
    window: isize,
    pid: u32,
    input: isize,
    focus: MenuFocus,
}

/// After this many failures the taskbar comes back while we keep trying.
const GIVE_BACK: u32 = 3;
/// How long a login code is offered.
const CODE: Duration = Duration::from_secs(45);

/// What must be written to disk.
#[derive(Default)]
pub struct Unsaved {
    pub config: bool,
    pub todos: bool,
    pub own: bool,
    pub stash: bool,
    pub screen: bool,
}

/// Something is being started. Until its window comes, the keyboard stays where it was, and that may be
/// with us. Windows lets the new window have it only sometimes: not after the next key, and that is
/// already the release of Enter; and not if a program hands the work to a copy that is running, as browsers do.
struct Passing {
    /// Who had the keyboard at the start, and who gets it back if nothing comes.
    holder: isize,
    before: isize,
    /// The windows that were open then.
    known: Vec<isize>,
}

pub struct Services {
    pub audio: Sender<audio::Cmd>,
    pub media: Sender<media::Cmd>,
    pub net: Sender<net::Cmd>,
    /// While something needs them.
    pub notes: Option<Sender<notify::Cmd>>,
    pub light: Sender<power::Cmd>,
    pub power: Sender<power::Pick>,
    pub stats: Sender<StatsAsk>,
    pub clips: Sender<()>,
    pub downloads: Sender<bool>,
    pub loader: Loader,
}
impl Services {
    pub fn notes(&self, c: notify::Cmd) {
        if let Some(to) = &self.notes {
            let _ = to.send(c);
        }
    }
}

/// How it was started.
#[derive(Clone, Copy, Default)]
pub struct Run {
    /// Beside the Windows taskbar: no keys taken, nothing hidden.
    pub trial: bool,
    /// Never take the keyboard; for automatic checks.
    pub hands_off: bool,
    /// Only on these screens: the first is bit 0. None of them means whatever the settings say.
    pub screens: u32,
}

pub struct App {
    pub gfx: Rc<Gfx>,
    pub st: State,
    pub motion: Motion,
    pub run: Run,
    pub link: Link,
    rx: Receiver<Msg>,
    host: isize,
    pub to: Services,
    pub screens: Vec<Overlay>,
    pub shown: Shown,
    pub dirty: u32,
    timers: Vec<(Tick, Instant)>,
    /// Pictures that could not be shown.
    #[cfg(test)]
    pub broken: usize,
    /// The part of the bar that was just pressed.
    pub pressed: Option<Island>,
    /// Where the lens goes before the next picture: the screen and the place.
    pub lens_at: Option<(usize, f32)>,
    /// Where the picture of the account came from.
    face: Option<String>,
    /// Whoever talks to the mail server, and a password that has not been accepted yet.
    pub post: Option<crate::post::Engine>,
    pub post_number: u32,
    /// Whoever talks to Phone Link.
    pub phone: Option<std::sync::mpsc::Sender<smooth_platform::phone::Cmd>>,
    pub post_key: Option<String>,
    /// The screen the settings were pulled to, and how far they were scrolled.
    pub brought: Option<(isize, f32)>,
    /// To the buttons of Discord, during a call.
    pub voice: Option<Sender<os::discord::Cmd>>,
    /// Whether somebody looks for downloads.
    looking: bool,
    pub unsaved: Unsaved,
    lister: wins::Lister,
    walls: HashMap<isize, Rc<Bitmap>>,
    /// How full each limit was at the last look: account, limit, length.
    used_up: HashMap<(String, String, i64), f32>,
    /// When T3 Code last wrote something.
    agents_at: Option<(u64, std::time::SystemTime)>,
    // The pointer and the keyboard.
    pub hover: Option<(isize, Slot, Option<Place>)>,
    /// Where it is, on which input window.
    pub pointer: Option<(isize, f32, f32)>,
    /// Where the last event had it, on the desktop.
    pub last: (i32, i32),
    /// Cursor position when the switcher opened; hover selection waits until it moves.
    pub switch_cursor: Option<(i32, i32)>,
    /// The pointers that Windows shows for us, and whether they hold still.
    worn: Option<smooth_platform::cursors::Set>,
    /// Whether the mouse is listened to, and to its moves as well.
    mousing: Option<bool>,
    clicked: Option<((i32, i32), Instant)>,
    pressed_at: Option<(i32, i32)>,
    wheeled: Option<Instant>,
    pointer_rests: bool,
    /// Parts of a wheel step not used yet.
    pub turned: i32,
    pub grab: crate::input::Grab,
    pub focus_tray: bool,
    pub focus: Option<(isize, Slot, Place)>,
    /// What the place with the focus is called.
    pub focus_name: String,
    /// The last key pressed what has the focus, so the letter it makes is not for the field.
    pub key_used: bool,
    /// The panel was opened by pointing, so it leaves with the pointer and never takes the keyboard.
    pub soft: bool,
    /// Whose keyboard it was before a panel took it.
    pub before: isize,
    active: bool,
    tray_menu: Option<TrayMenu>,
    passing: Option<Passing>,
    // The world outside.
    /// Screens covered by something that is full screen, and those where a window reaches the bar.
    pub covered: Vec<isize>,
    reached: Vec<isize>,
    /// The screen where the pointer called the bar back.
    pub revealed: Option<isize>,
    /// Since when the pointer is no longer where the bar came for it.
    left_at: Option<Instant>,
    pub game: bool,
    visible: bool,
    /// The player whose sound moves the bars.
    listening: Option<String>,
    /// The program whose call is being followed, and how loud it was just now, the newest first.
    following: Option<String>,
    /// Which menu the last question for an app's files belongs to.
    menu_turn: u32,
    /// The windows by when they were used, the last one first.
    pub recent: Vec<isize>,
    /// Goes on as long as this is here.
    numbers: Option<Sender<()>>,
    /// How many times a radio was switched here.
    pub switched: u32,
    banner: smooth_core::banner::Banner,
    /// Who was told of a click, and what was in front then.
    pub unanswered: Option<(String, isize)>,
    /// Where the pointer was when a notification came in at the corner.
    pub note_at: (i32, i32),
    talk: [[f32; 3]; 2],
    used: (String, i64),
    /// The last notification shown, and when.
    said: (String, Instant),
    /// How many times in a row the screens could not be set up.
    failed: u32,
    pub tray_click: Option<(usize, Instant)>,
    /// Apps being started, how many windows each had before, and how many hops are left.
    starting: Vec<(String, usize, u32)>,
    pub switch_all: Vec<isize>,
    // What was copied; see `clips`.
    pub pasting: Option<crate::clips::Pasting>,
    pub flight: Option<crate::clips::Flight>,
    pub shots: smooth_core::stash::ShotOffers,
    /// What Windows shows the volume in, and whether the pill does it instead.
    bubble: (isize, smooth_core::bubble::Bubble),
    /// The last version of a screenshot that is being drawn on.
    pub sketch: Option<u64>,
    /// What is being dragged into another program.
    pub taking: Option<crate::clips::Taking>,
    /// Bring what is selected into view after the next painting.
    pub reveal: bool,
    pub due: Vec<crate::tools::Due>,
    /// Do not disturb was switched on by a space.
    pub space_quiet: bool,
    pub remembered: Vec<smooth_core::spaces::Seat>,
    /// When windows were put side by side, and which.
    pub tiled: (Option<Instant>, Vec<isize>),
    apps_at: Option<Instant>,
    /// How long to wait before each further look at them, the next one last.
    apps_again: Vec<u64>,
    /// About updates, from one run to the next.
    memory: Memory,
    /// The pins the order of the apps was made for.
    pins_were: Vec<String>,
    pub quit: bool,
}

pub fn file(name: &str) -> PathBuf {
    util::data_dir().join(name)
}

fn power_source_changed(before: Option<power::Battery>, after: Option<power::Battery>) -> bool {
    before.map(|b| (b.plugged, b.saver)) != after.map(|b| (b.plugged, b.saver))
}

impl App {
    pub fn new(run: Run) -> Result<App> {
        let _ = std::fs::create_dir_all(util::data_dir());
        let cfg = Config::load(&file("config.toml"));
        let look = util::system_look();
        win::register()?;
        let host = win::host()?;
        let (link, rx) = Link::new(host);
        let gfx = Gfx::new()?;
        gfx.shared.set_family(&cfg.look.font);
        let mut st = State::new(cfg, look);
        st.user = util::user_name();
        st.todos = store::load(&file("todos.json"));
        st.own = store::load(&file("events.json"));
        st.stash = store::load(&file("stash.json"));
        st.screen = store::load(&file("screen.json"));
        st.sheet_size = store::load(&file("settings-window.json"));
        st.battery = power::battery();
        st.claude_ready = crate::install::claude_ready();
        st.autostart = crate::install::autostart();
        let to = Services {
            audio: audio::start(link.post(Msg::Sound)),
            media: media::start(link.post(Msg::Track), link.post(Msg::Players)),
            net: net::start(link.post(Msg::Net)),
            notes: st.cfg.reads_notifications().then(|| notify::start(link.post(Msg::Notes))),
            light: power::brightness(link.post(Msg::Screens)),
            power: power::schemes(link.post(Msg::Schemes)),
            stats: jobs::stats(&link),
            clips: jobs::clips(&link),
            downloads: os::downloads::start(link.post(Msg::Downloads)),
            loader: Loader::new(&link),
        };
        let mut a = App {
            gfx,
            st,
            motion: Motion::default(),
            run,
            link,
            rx,
            host,
            to,
            screens: vec![],
            shown: Shown::default(),
            dirty: topic::ALL,
            timers: vec![],
            looking: false,
            voice: None,
            #[cfg(test)]
            broken: 0,
            pressed: None,
            lens_at: None,
            face: None,
            brought: None,
            post: None,
            post_number: 0,
            phone: None,
            post_key: None,
            unsaved: Unsaved::default(),
            lister: wins::Lister::default(),
            walls: HashMap::new(),
            used_up: HashMap::new(),
            agents_at: None,
            hover: None,
            pointer: None,
            last: (0, 0),
            switch_cursor: None,
            worn: None,
            mousing: None,
            clicked: None,
            pressed_at: None,
            wheeled: None,
            pointer_rests: false,
            key_used: false,
            turned: 0,
            grab: crate::input::Grab::None,
            focus_tray: false,
            focus: None,
            focus_name: String::new(),
            soft: false,
            before: 0,
            passing: None,
            active: false,
            tray_menu: None,
            covered: vec![],
            reached: vec![],
            revealed: None,
            left_at: None,
            game: false,
            visible: true,
            listening: None,
            following: None,
            menu_turn: 0,
            recent: vec![],
            numbers: None,
            switched: 0,
            banner: Default::default(),
            unanswered: None,
            note_at: (0, 0),
            talk: [[0.0; 3]; 2],
            used: (String::new(), util::now()),
            said: (String::new(), Instant::now()),
            failed: 0,
            tray_click: None,
            starting: vec![],
            switch_all: vec![],
            pasting: None,
            flight: None,
            shots: Default::default(),
            bubble: Default::default(),
            sketch: None,
            taking: None,
            reveal: false,
            due: vec![],
            space_quiet: false,
            remembered: vec![],
            tiled: (None, vec![]),
            apps_at: None,
            apps_again: vec![],
            memory: store::load(&crate::update::memory_file()),
            pins_were: vec![],
            quit: false,
        };
        a.tidy();
        if a.st.stash.forget_codes() {
            a.unsaved.stash = true;
            a.after(Tick::Save, 1000);
        }
        a.look();
        a.windows();
        a.build()?;
        // take_over reserves space after asking Explorer to hide its bar. Reserving it
        // in build would queue a strip helper per screen ahead of that request.
        a.take_over();
        // Everything else arrives while the bar is already there.
        wins::watch(a.link.post(Msg::Windows));
        jobs::face(&a.link, None);
        os::privacy::watch(a.link.post(Msg::InUse));
        os::apps::watch(a.link.post(|()| Msg::AppsChanged));
        a.refresh_apps();
        a.wallpaper();
        a.power();
        let now = Instant::now();
        for t in [Tick::Minute, Tick::Weather, Tick::Calendars, Tick::Github, Tick::Limits, Tick::Agents, Tick::Look] {
            a.at(t, now);
        }
        a.tools_start();
        a.mail_start();
        a.phone_start();
        a.arrived();
        if !a.st.cfg.general.welcomed && !run.hands_off {
            a.open(What::Welcome(0), None, None);
        }
        Ok(a)
    }

    // Time.

    /// Do this at `when`; an earlier appointment is kept.
    pub fn at(&mut self, t: Tick, when: Instant) {
        match self.timers.iter_mut().find(|x| x.0 == t) {
            Some(x) => x.1 = x.1.min(when),
            None => self.timers.push((t, when)),
        }
    }
    pub fn after(&mut self, t: Tick, ms: u64) {
        self.at(t, Instant::now() + Duration::from_millis(ms));
    }
    /// Do this `ms` from now, however often it was asked for before.
    pub fn later(&mut self, t: Tick, ms: u64) {
        self.cancel(t);
        self.after(t, ms);
    }
    pub fn cancel(&mut self, t: Tick) {
        self.timers.retain(|x| x.0 != t);
    }
    pub fn waiting(&self, t: Tick) -> bool {
        self.timers.iter().any(|x| x.0 == t)
    }

    pub fn main_loop(&mut self) {
        while !self.quit {
            self.one_turn();
        }
        self.leave();
    }
    /// Show what is new, wait for the next thing, and deal with it.
    pub fn one_turn(&mut self) {
        {
            let next = self.settle();
            // The compositor sends what was changed from inside `GetMessageW`. Waiting in any
            // other way, however similar, leaves its changes lying around until something else happens.
            unsafe {
                let mut m = MSG::default();
                let due = next.is_some_and(|t| t <= Instant::now());
                if !due {
                    let ms = next.map_or(60_000, |t| t.saturating_duration_since(Instant::now()).as_millis().min(60_000) as u32 + 1);
                    SetTimer(Some(util::hwnd(self.host)), 1, ms, None);
                    if !GetMessageW(&mut m, None, 0, 0).as_bool() {
                        self.quit = true;
                    }
                    // Without this the key that wakes us up types nothing.
                    let _ = TranslateMessage(&m);
                    DispatchMessageW(&m);
                }
                while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                    if m.message == WM_QUIT {
                        self.quit = true;
                    }
                    let _ = TranslateMessage(&m);
                    DispatchMessageW(&m);
                }
            }
            while let Some(e) = win::next() {
                self.event(e);
            }
            self.link.awake();
            while let Ok(m) = self.rx.try_recv() {
                self.message(m);
            }
            let now = Instant::now();
            let due: Vec<Tick> = self.timers.iter().filter(|t| t.1 <= now).map(|t| t.0).collect();
            for t in due {
                self.cancel(t);
                self.tick(t);
            }
        }
    }

    /// Repaint what changed and find out when something happens next.
    pub fn settle(&mut self) -> Option<Instant> {
        if let Some((n, x)) = self.lens_at.take() {
            if let Some(s) = self.screens.get(n) {
                s.lens_to(&self.st, x);
            }
        }
        if self.dirty != 0 {
            self.aside();
            let dirty = std::mem::take(&mut self.dirty);
            self.refresh(dirty);
        }
        let now = Instant::now();
        let mut next = None::<Instant>;
        for s in &mut self.screens {
            if let Some(t) = s.tick(now) {
                next = Some(next.map_or(t, |n| n.min(t)));
            }
        }
        self.timers.iter().map(|t| t.1).chain(next).min()
    }

    fn refresh(&mut self, mut dirty: u32) {
        let mut failed = false;
        // What the pill of an upright bar says in words would lie on it.
        let crowded = self.shown.panel.as_ref().is_some_and(|p| !in_the_middle(&p.what));
        if std::mem::replace(&mut self.st.crowded, crowded) != crowded && self.st.cfg.bar.edge_of(Island::Pill).upright() {
            dirty |= topic::PILL;
        }
        // The part that is chosen in the settings is marked on the bar itself.
        let marked = self.st.piece.filter(|_| matches!(self.shown.panel.as_ref().map(|p| &p.what), Some(What::Settings(Page::Bar))));
        if std::mem::replace(&mut self.st.marked, marked) != marked {
            dirty = topic::ALL;
        }
        let grown = self.shown.panel.as_ref().and_then(|p| Some((p.what.clone(), self.st.cfg.bar.edge_of(crate::overlay::grows_from(&self.st, p)?))));
        if self.st.grown != grown {
            self.st.grown = grown;
            dirty |= topic::VIEW;
        }
        // Once for every picture, however often the pointer has pulled at the map in between.
        let m = &mut self.st.map;
        if let Some(v) = m.view.filter(|v| m.drawn != Some(*v)) {
            (m.base, m.drawn) = (Rc::new(map::Base::new(&v, crate::views::map::ROUND)), Some(v));
        }
        for s in &mut self.screens {
            failed |= s.refresh(&self.st, self.motion, &self.shown, dirty).is_err();
        }
        #[cfg(test)]
        if failed {
            self.broken += 1;
        }
        // The graphics device can be taken away at any time: a driver update, a crash, sleep.
        if failed && self.gfx.recover() {
            for s in &mut self.screens {
                s.recover_thumbs();
            }
            self.make_new(true);
            for s in &mut self.screens {
                let _ = s.refresh(&self.st, self.motion, &self.shown, topic::ALL);
            }
        }
        // The settings have just come from another screen.
        if let Some((m, y)) = self.brought.take() {
            if let Some(n) = self.screens.iter().position(|s| s.m.id == m) {
                let _ = self.screens[n].with(&self.st, self.motion, Slot::Sheet, |cx, s| {
                    let what = s.what.clone();
                    s.page.resume(cx, &what, y)
                });
            }
        }
        let wanted: Vec<String> = self.st.wanted.borrow_mut().drain().collect();
        self.take_off();
        if std::mem::take(&mut self.reveal) {
            if let Some((n, slot)) = self.front() {
                let _ = self.screens[n].with(&self.st, self.motion, slot, |cx, s| {
                    let what = s.what.clone();
                    s.page.reveal(cx, &what)
                });
            }
        }
        if !wanted.is_empty() {
            self.thin_out();
        }
        for k in wanted {
            // Remember that it is on its way, or it would be asked for with every repaint.
            if self.st.icons.borrow_mut().insert(k.clone(), None).is_none() {
                let window = self.st.tasks.iter().find(|t| t.id == k).and_then(|t| t.windows.first().copied());
                self.to.loader.load(k, window);
            }
        }
        self.check_focus();
        self.demand();
        crate::uia::publish(self);
    }

    /// The home panel is open and shows how the PC is doing.
    fn tiled_home(&self) -> bool {
        self.st.cfg.home.tiles && matches!(self.panel(), Some(What::Home))
    }
    /// Start and stop whatever costs something, depending on what is on show.
    fn demand(&mut self) {
        let bar = self.visible && !self.game && self.screens.iter().any(|s| s.side == Side::Here);
        let widget = match self.shown.panel.as_ref().map(|p| &p.what) {
            Some(What::Widget(i)) => Some(*i),
            _ => None,
        };
        let measured = |i: &Island| matches!(i, Island::Memory | Island::Cpu | Island::Disk | Island::Network);
        let tiles = self.tiled_home();
        let stats = tiles || widget.is_some_and(|i| measured(&i)) || bar && self.st.cfg.bar.order.iter().any(measured);
        if stats && !self.waiting(Tick::Stats) {
            // Real numbers as soon as possible: the processor's load needs two looks.
            self.after(
                Tick::Stats,
                if self.st.cpu.len() < 2 {
                    250
                } else if widget.is_some() || tiles {
                    1000
                } else {
                    2000
                },
            );
        } else if !stats {
            self.cancel(Tick::Stats);
        }
        // Windows does not say when something is thrown away.
        if self.visible && !self.game && self.st.tasks.iter().any(|t| t.id == smooth_core::tasks::BIN) {
            if !self.waiting(Tick::Bin) {
                self.after(Tick::Bin, if self.st.bin.is_none() { 0 } else { 6000 });
            }
        } else {
            self.cancel(Tick::Bin);
        }
        let look = (self.st.cfg.bar.downloads || self.st.cfg.alerts.finished) && !self.game && self.visible;
        if look != std::mem::replace(&mut self.looking, look) {
            let _ = self.to.downloads.send(look);
        }
        // The second hand: a running timer, or a song that is being looked at.
        let home = self.shown.panel.as_ref().is_some_and(|p| matches!(p.what, What::Home | What::Music));
        let playing = self.st.track.as_ref().is_some_and(|t| t.playing);
        let running = self.st.timer.as_ref().filter(|t| t.paused.is_none()).map(|t| t.left());
        if let Some(left) = running {
            let ms = left.subsec_millis() as u64 + 2;
            self.after(Tick::Second, if ms > 990 || left.is_zero() { 1 } else { ms });
        } else if home && playing || self.st.call.is_some() {
            self.after(Tick::Second, 1000);
        }
        // When does what the pill shows run out?
        let now = Instant::now();
        let ends = [self.st.volume_until, self.st.toast.as_ref().map(|t| t.until), self.st.code.as_ref().map(|c| c.until), self.st.shot.map(|s| s.until)];
        if let Some(t) = ends.into_iter().flatten().filter(|t| *t > now).min() {
            self.cancel(Tick::Pill);
            self.at(Tick::Pill, t);
        }
        if self.shown.note.is_some() && self.st.toast.as_ref().is_some_and(|t| t.held.is_none()) {
            self.after(Tick::Fuse, 40);
        }
        let call = self.st.call.as_ref().filter(|_| self.visible && !self.game && !self.motion.reduced && self.screens.iter().any(|s| s.has_talk())).map(|c| c.exe.clone());
        if call != self.following {
            self.following = call.clone();
            self.talk = Default::default();
            match call {
                Some(exe) => audio::follow_call(move |x| x.eq_ignore_ascii_case(&exe) || smooth_core::tasks::discord(x), self.link.post(Msg::Talk)),
                None => audio::forget_call(),
            }
        }
        let dance = self.visible && !self.game && playing && !self.motion.reduced && self.screens.iter().any(|s| s.has_wave());
        let player = self.st.track.as_ref().filter(|_| dance).map(|t| t.app.clone());
        if player != self.listening {
            self.listening = player.clone();
            if let Some(app) = player {
                audio::listen(app, self.link.post(Msg::Levels));
            } else {
                audio::stop_listening();
                self.st.levels = [0.0; os::audio::BANDS];
                let time = if self.motion.reduced { Duration::from_millis(1) } else { Duration::from_millis(250) };
                for s in &self.screens {
                    s.levels(&[0.0; 5], time);
                }
            }
        }
    }

    fn tick(&mut self, t: Tick) {
        match t {
            Tick::Minute => {
                self.st.now = util::local_now();
                self.dirty |= topic::CLOCK | topic::AGENDA;
                self.power();
                self.screen_time();
                self.after(Tick::Minute, (60 - self.st.now.rem_euclid(60)) as u64 * 1000 + 20);
            }
            Tick::Second => {
                if self.st.timer.as_ref().is_some_and(|t| t.paused.is_none() && t.left().is_zero()) {
                    self.timer_done();
                }
                self.dirty |= topic::TIMER | if self.shown.panel.as_ref().is_some_and(|p| matches!(p.what, What::Home | What::Music)) { topic::MEDIA } else { 0 };
            }
            Tick::Stats => {
                let widget = match self.shown.panel.as_ref().map(|p| &p.what) {
                    Some(What::Widget(i)) => Some(*i),
                    _ => None,
                };
                let bar = self.visible && !self.game && self.screens.iter().any(|s| s.side == Side::Here);
                let disk_bar = bar && self.st.cfg.bar.order.contains(&Island::Disk);
                let ask = StatsAsk {
                    disks: widget == Some(Island::Disk) || disk_bar || self.tiled_home(),
                    disk_activity: widget == Some(Island::Disk) || disk_bar && self.st.cfg.bar.disk == DiskShows::Activity,
                    top: match widget {
                        Some(Island::Memory) => Some(true),
                        Some(Island::Cpu) => Some(false),
                        _ => None,
                    },
                };
                let _ = self.to.stats.send(ask);
            }
            Tick::Pill => {
                let now = Instant::now();
                if self.st.toast.as_ref().is_some_and(|t| t.until <= now) {
                    self.st.toast = None;
                }
                if self.st.code.as_ref().is_some_and(|c| c.until <= now) {
                    self.st.code = None;
                    if self.soft && self.panel() == Some(&What::Code) {
                        self.close(false);
                    }
                }
                self.shot_expires();
                self.dirty |= topic::PILL | topic::NOTES;
            }
            Tick::Banner => {
                if self.banner.missed() {
                    wins::let_banner();
                }
            }
            Tick::Answer => {
                if let Some((id, _)) = self.unanswered.take().filter(|u| u.1 == wins::foreground()) {
                    self.show(&id);
                }
            }
            Tick::Fuse => {
                if let Some((p, t)) = self.shown.note.as_ref().zip(self.st.toast.as_ref().filter(|t| t.held.is_none())) {
                    let (left, monitor) = (t.left(), p.monitor);
                    for s in self.screens.iter_mut().filter(|s| s.m.id == monitor) {
                        s.with(&self.st, self.motion, Slot::Note, |cx, s| s.page.burn(cx, left));
                    }
                    self.after(Tick::Fuse, 40);
                }
            }
            Tick::Paste => self.go_on_pasting(),
            Tick::Land => self.land(),
            Tick::Level => self.level(),
            Tick::Windows => {
                self.windows();
                self.look_around();
            }
            Tick::Passing => {
                if let Some(p) = self.passing.take() {
                    let ours = self.screens.iter().any(|s| s.input == p.holder);
                    if ours && wins::foreground() == p.holder && self.shown.panel.is_none() && wins::exists(p.before) {
                        wins::activate(p.before);
                    }
                }
            }
            Tick::Haul => self.haul(),
            Tick::Look => {
                self.look_around();
                self.after(Tick::Look, 2000);
            }
            Tick::Cover => taskbar::cover_again(),
            Tick::Tip => self.show_tip(),
            Tick::Phone => self.phone_look(),
            Tick::Unhover => {
                if self.soft {
                    self.close(false);
                }
            }
            Tick::Reveal => {
                if let Some(s) = self.screens.iter().find(|s| !s.guest && s.side != Side::Here && !self.covered.contains(&s.m.id) && self.at_edge(s)) {
                    (self.revealed, self.left_at) = (Some(s.m.id), None);
                    self.look_around();
                }
            }
            Tick::Hop => self.hop(),
            Tick::Switcher => self.open_switcher(),
            Tick::Apps => {
                self.apps_at = None;
                self.refresh_apps();
                if let Some(ms) = self.apps_again.pop() {
                    self.after(Tick::Apps, ms);
                }
            }
            Tick::Files => {
                let q = self.st.draft(Field::Search).trim().to_string();
                if self.st.cfg.search.files && q.chars().count() >= 2 {
                    jobs::files(&self.link, q);
                }
            }
            Tick::Bin => jobs::bin(&self.link),
            Tick::Post => {
                if let Some(e) = &self.post {
                    e.wake();
                }
            }
            Tick::Sought => {
                self.st.led_to = None;
                self.dirty |= topic::VIEW;
            }
            Tick::Copied => {
                self.st.look_copied = false;
                self.dirty |= topic::VIEW;
            }
            Tick::Night => {
                self.st.night = os::night::on();
                self.dirty |= topic::VIEW;
            }
            Tick::Towns => {
                let q = self.st.draft(Field::Town).trim().to_string();
                if q.chars().count() >= 2 {
                    jobs::towns(&self.link, &q);
                }
            }
            Tick::Rescan => {
                let cmd = match self.panel() {
                    Some(What::Quick(Quick::Wifi)) => net::Cmd::Scan,
                    Some(What::Quick(Quick::Bluetooth)) => net::Cmd::Devices,
                    _ => return,
                };
                let _ = self.to.net.send(cmd);
                self.after(Tick::Rescan, 10_000);
            }
            Tick::Weather => {
                if let Some(t) = &self.st.cfg.weather.town {
                    jobs::weather(&self.link, t);
                    self.after(Tick::Weather, 30 * 60_000);
                }
            }
            Tick::Map => {
                if let (Some(What::Map), Some(v)) = (self.panel(), self.st.map.view) {
                    jobs::map(&self.link, v);
                }
            }
            Tick::Notes => self.save_note(),
            Tick::Due => self.space_due(),
            Tick::Remember => self.remember(),
            Tick::Ask => self.ask_back(),
            Tick::Unheard => self.unheard(),
            Tick::Notch => self.notched(),
            Tick::CallOver => self.call_over(),
            Tick::Play => {
                let open = self.panel() == Some(&What::Map);
                let m = &mut self.st.map;
                let last = m.forecast().map_or(0.0, |f| f.last());
                m.playing &= open && m.hour < last;
                if m.playing {
                    m.hour = (m.hour + 0.2).min(last);
                    self.after(Tick::Play, 90);
                }
                self.dirty |= topic::WEATHER;
            }
            Tick::Calendars => {
                let urls = self.st.cfg.feeds.calendars.clone();
                if !urls.is_empty() {
                    jobs::calendars(&self.link, urls);
                    self.after(Tick::Calendars, 30 * 60_000);
                }
            }
            Tick::Github => {
                if !self.st.cfg.feeds.github.is_empty() {
                    jobs::github(&self.link, &self.st.cfg.feeds.github);
                    self.after(Tick::Github, 60 * 60_000);
                }
            }
            Tick::Limits => {
                jobs::limits(&self.link, &self.st.cfg.ai);
                self.after(Tick::Limits, if self.st.cfg.bar.order.contains(&Island::Ai) { 60_000 } else { 600_000 });
            }
            Tick::Agents if self.st.cfg.alerts.agents != Agents::Off => {
                let now = smooth_platform::agents::root().and_then(|r| smooth_platform::agents::stamp(&r));
                if now != self.agents_at {
                    self.agents_at = now;
                    jobs::agents(&self.link);
                }
                self.after(Tick::Agents, 2000);
            }
            Tick::Read => self.mail_read(),
            Tick::PhoneReady => self.phone_ready(),
            Tick::PhoneFind => self.phone_find(),
            Tick::PhoneKeep => self.phone_keep(),
            Tick::Agents => {
                (self.agents_at, self.st.agents) = (None, None);
                self.dirty |= topic::APPS | topic::PILL;
            }
            Tick::Update => {}
            Tick::Clean if self.st.update.busy() => {}
            Tick::Clean => crate::update::clean(),
            Tick::Save => self.save(),
            Tick::Restyle => self.restyle(),
            // Not while the bubble is still in the air.
            Tick::Reserve if self.shown.held.is_some() => self.after(Tick::Reserve, 350),
            Tick::Reserve => self.reserve(),
            Tick::Held => {
                if let Some(at) = self.pressed_at.take() {
                    self.burst(self.st.cfg.look.effects.hold, at);
                }
            }
            Tick::Display => self.rebuild(),
            Tick::Trim => {
                if self.shown.panel.is_none() && self.shown.parked.is_none() {
                    // Where there are effects the other screens stay, too.
                    let stay = self.effects();
                    self.screens.retain(|s| !s.guest || stay);
                    self.thin_out();
                    self.gfx.trim();
                    util::give_back();
                }
            }
            Tick::TrayClick => {
                self.tray_click = None;
                let ours = self.screens.iter().any(|s| s.input == wins::foreground());
                if !ours && !self.soft && self.tray_menu.is_none() && self.panel().is_some_and(|p| matches!(p, What::Quick(_))) {
                    self.close(false);
                }
            }
            Tick::TrayMenu => self.tray_foreground(true),
        }
    }

    // What the system says.

    fn event(&mut self, e: Ev) {
        match e {
            Ev::Active(h, on) => {
                if !self.screens.iter().any(|s| s.input == h) {
                    return;
                }
                self.active = on;
                if self.tray_menu.is_some() {
                    self.tray_foreground(false);
                    return;
                }
                // The first click on an icon may bring its program forward; the second one still needs the icon.
                if !on && self.tray_click.is_some() {
                    return;
                }
                // Clicking anywhere else closes what is open. If it is on another screen, the keyboard has only gone there.
                let here = |p: &Option<Panel>| p.as_ref().is_some_and(|p| self.screen(p.monitor).is_none_or(|s| s.input == h));
                // What is in the middle of the screen is a window of its own, and stays next to the others.
                if !on && !self.soft && here(&self.shown.panel) && !self.panel().is_some_and(in_the_middle) {
                    self.close(false);
                } else if !on {
                    if here(&self.shown.menu) {
                        self.close_menu();
                    }
                    if matches!(self.panel(), Some(What::Settings(_) | What::Welcome(_))) {
                        // What is typed now goes elsewhere.
                        self.set_field(None);
                    }
                }
            }
            Ev::Shell(code, h) => self.shell(code, h),
            Ev::Clipboard => {
                if self.st.cfg.feeds.clipboard {
                    let _ = self.to.clips.send(());
                }
            }
            Ev::Settings(what) => {
                // SPI_SETDESKWALLPAPER
                if what == 0x14 {
                    self.wallpaper();
                }
                // SPI_SETCURSORS: Windows has read its own again.
                if what == 0x57 && self.worn.is_some() {
                    smooth_platform::cursors::again();
                }
                let look = util::system_look();
                if look != self.st.look {
                    self.st.look = look;
                    self.look();
                    self.restyle();
                    self.wallpaper();
                }
                self.after(Tick::Display, 400);
            }
            Ev::Display => self.after(Tick::Display, 400),
            Ev::Resumed => {
                self.after(Tick::Display, 800);
                self.after(Tick::Minute, 0);
                for t in [Tick::Weather, Tick::Calendars, Tick::Github] {
                    self.later(t, 8000);
                }
                let _ = self.to.net.send(net::Cmd::Refresh);
                self.after(Tick::Post, 5000);
                self.power();
                self.refresh_power();
            }
            Ev::Visible(on) => {
                self.screen_time();
                self.visible = on;
                self.pointers();
                self.dirty |= topic::CLOCK;
            }
            Ev::Power => {
                if self.power() {
                    self.refresh_power();
                }
            }
            Ev::Explorer => {
                // A new taskbar knows nothing about the old one, nor about our strips.
                if !self.run.trial {
                    taskbar::cover_again();
                }
                for s in &mut self.screens {
                    s.forget_strip();
                }
                self.reserve();
                self.after(Tick::Cover, 1500);
            }
            Ev::Strip => {
                for s in &mut self.screens {
                    s.check_strip(&self.st);
                }
            }
            Ev::Ending => {
                self.screen_time();
                self.save();
            }
            Ev::Call(Call::Quit) => self.quit(),
            Ev::Call(Call::Show) => self.open(What::Settings(Page::General), None, None),
            Ev::Drop(h, files, text) => self.dropped(h, files, text),
            Ev::Drag(h, at) => self.dragged(h, at),
            Ev::Ask(h, n, a) => self.asked(h, n, a),
            e => self.input(e),
        }
    }

    fn shell(&mut self, code: u32, h: isize) {
        const ACTIVATED: [u32; 2] = [4, 0x8004];
        const FLASH: u32 = 0x8006;
        if code == FLASH && self.pass_to(h) {
            return;
        }
        if code == FLASH {
            if h != self.st.active && self.st.attention.insert(h) {
                self.dirty |= topic::APPS;
                if let Some(id) = self.st.owner.get(&h).cloned() {
                    self.poke(&id, Poke::Hop(LEAP));
                }
            }
            return;
        }
        if ACTIVATED.contains(&code) {
            self.activated();
            for s in &self.screens {
                // A tray app's own popup must be free to appear over Quick settings.
                if !self.tray_menu.as_ref().is_some_and(|menu| menu.input == s.input) {
                    s.raise();
                }
            }
        }
        self.after(Tick::Windows, 40);
    }
    /// Something is about to be started: its window is to have the keyboard.
    pub fn expect(&mut self) {
        let known = self.st.wins.iter().filter(|w| !w.minimized).map(|w| w.hwnd).collect();
        let holder = wins::foreground();
        self.passing = Some(Passing { holder, before: self.before, known });
        // Started from the bar, the keyboard is with another program, where somebody may go on typing.
        let ours = self.screens.iter().any(|s| s.input == holder);
        self.later(Tick::Passing, if ours { 15_000 } else { 5000 });
        wins::let_forward();
    }
    /// This is the window that was started, or one that wants to come forward and may not.
    fn pass_to(&mut self, h: isize) -> bool {
        let Some(p) = self.passing.take() else { return false };
        self.cancel(Tick::Passing);
        // Somebody else has the keyboard by now, most likely the right one.
        let still = wins::foreground() == p.holder && h != p.holder;
        if still {
            wins::activate(h);
        }
        still
    }
    /// Let the icon of an app feel something, wherever it can be seen.
    pub fn poke(&mut self, id: &str, p: Poke) {
        for s in self.screens.iter_mut().filter(|s| s.side == Side::Here) {
            let _ = s.with(&self.st, self.motion, Slot::Bar(Island::Apps), |cx, s| s.page.poke(cx, id, p));
        }
    }
    /// The icon hops until the app has a new window, or it takes too long.
    pub fn starts(&mut self, id: &str) {
        let had = self.open_windows(id);
        self.starting.retain(|s| s.0 != id);
        // An app that is open already may only come to the front.
        self.starting.push((id.into(), had, if had > 0 { 2 } else { 8 }));
        self.later(Tick::Hop, 0);
    }
    fn open_windows(&self, id: &str) -> usize {
        self.st.tasks.iter().find(|t| t.id == id).map_or(0, |t| t.windows.len())
    }
    fn hop(&mut self) {
        let mut list = std::mem::take(&mut self.starting);
        list.retain_mut(|(id, had, left)| {
            let on = *left > 0 && self.open_windows(id) <= *had;
            if on {
                *left -= 1;
                self.poke(id, Poke::Hop(LEAP));
            }
            on
        });
        self.starting = list;
        let time = self.motion.hop();
        if !self.starting.is_empty() && !time.is_zero() {
            self.after(Tick::Hop, time.as_millis() as u64 + 40);
        }
    }
    /// Another window came to the front.
    fn activated(&mut self) {
        let front = wins::foreground();
        let h = wins::root_owner(front);
        if self.screens.iter().any(|s| s.input == h) || h == 0 {
            return;
        }
        // A window can belong to another one and still have a place of its own in the list.
        let own = self.st.wins.iter().any(|w| w.hwnd == front);
        smooth_core::tasks::used(&mut self.recent, if own { front } else { h });
        if self.st.active != h {
            self.screen_time();
            self.st.active = h;
            self.st.attention.remove(&h);
            self.dirty |= topic::APPS;
        }
        self.used.0 = self.st.owner.get(&h).cloned().unwrap_or_default();
    }

    pub fn message(&mut self, m: Msg) {
        let st = &mut self.st;
        match m {
            Msg::Key(k) => self.key(k),
            Msg::Desk(c) => self.on_desk(c),
            Msg::Mouse(e) => self.moused(e),
            Msg::Players(players) => {
                st.players = players;
                self.dirty |= topic::PLAYERS;
            }
            Msg::Track(t) => {
                let new = t.as_ref().and_then(|t| t.cover.clone());
                match new {
                    Some(p) => {
                        if !st.cover.as_ref().is_some_and(|c| std::sync::Arc::ptr_eq(&c.0, &p)) {
                            let tint = smooth_core::color::accent(&p.rgba());
                            st.cover = Some((p.clone(), Bitmap::new(p.w, p.h, p.bgra.clone()), tint));
                        }
                    }
                    None => st.cover = None,
                }
                let (new, n) = (st.track.as_ref().map(|t| &t.title) != t.as_ref().map(|t| &t.title), st.track.as_ref().map_or(0, |t| t.others.len()));
                st.track = t;
                self.dirty |= topic::MEDIA;
                if self.shown.panel.as_ref().is_some_and(|p| matches!(p.what, What::Home | What::Music)) {
                    if n != self.st.track.as_ref().map_or(0, |t| t.others.len()) {
                        self.dirty |= topic::ALL;
                    }
                    if new {
                        let _ = self.to.media.send(media::Cmd::Look);
                    }
                }
                if self.st.track.is_none() && self.panel() == Some(&What::Player) {
                    self.close(!self.soft);
                }
                self.has_moved();
            }
            Msg::Levels(v) => {
                let playing = st.track.as_ref().is_some_and(|t| t.playing);
                let Some(v) = active_levels(self.listening.is_some(), playing, v) else { return };
                st.levels = v;
                let flat = v == [0.0; os::audio::BANDS];
                for s in self.screens.iter().filter(|s| flat || s.has_wave()) {
                    s.levels(&v, Duration::from_millis(60));
                }
            }
            Msg::Jumps(turn, g) => {
                if turn == self.menu_turn && matches!(self.shown.menu.as_ref().map(|p| &p.what), Some(What::Menu(Menu::App(_)))) && !g.jumps.is_empty() {
                    st.jumps.push(g);
                    self.dirty |= topic::VIEW;
                }
            }
            Msg::Talk(v) => {
                if self.following.is_none() {
                    return;
                }
                let v = [if st.call_muted() { 0.0 } else { v[0] }, if st.call_deaf() { 0.0 } else { v[1] }];
                for (all, now) in self.talk.iter_mut().zip(v) {
                    *all = [now, all[0], all[1]];
                }
                // A voice starts in the middle and runs out to both sides.
                let bars = self.talk.map(|t| [t[2] * 0.7, t[1] * 0.9, t[0], t[1] * 0.9, t[2] * 0.7]);
                for s in &self.screens {
                    s.talk(&bars, Duration::from_millis(70));
                }
            }
            Msg::Sound(s) => {
                // While a slider is being dragged it knows better.
                let mine = matches!(&self.grab, crate::input::Grab::Slide(Slide::Volume | Slide::App(_), ..));
                if !mine && st.sound != s {
                    let turned = st.sound.device == s.device && (st.sound.volume, st.sound.muted) != (s.volume, s.muted);
                    st.sound = s;
                    self.dirty |= topic::SOUND;
                    if turned && self.bubble.1.volume(Instant::now()) {
                        self.instead_of_bubble();
                    }
                }
                if !self.st.sound.sessions.is_empty() {
                    self.notched();
                }
            }
            Msg::Net(mut n) => {
                if n.switched < self.switched {
                    n.keep_switches(&st.net);
                }
                if st.net != n {
                    st.net = n;
                    self.dirty |= topic::NET;
                }
            }
            Msg::Screens(v) => {
                if !matches!(&self.grab, crate::input::Grab::Slide(Slide::Brightness(_), ..)) {
                    st.screens = v;
                    self.dirty |= topic::SOUND;
                }
            }
            Msg::Schemes((mode, plans)) => {
                if (st.mode, &st.plans) != (mode, &plans) {
                    (st.mode, st.plans) = (mode, plans);
                    self.dirty |= topic::POWER;
                }
            }
            Msg::InUse(v) => {
                st.in_use = v;
                self.dirty |= topic::PRIVACY;
                self.calls();
            }
            Msg::Voice(v) => {
                if let Some(c) = &mut st.call {
                    c.voice = v;
                    self.dirty |= topic::CALL;
                    // Hung up here: nothing to wait for.
                    if c.leaving && v.is_some_and(|v| !v.connected) {
                        self.hung_up();
                    }
                }
            }
            Msg::Downloads(v) => {
                let new = smooth_core::downloads::finished(&st.downloads, &v).cloned();
                st.downloads = v;
                if let Some(d) = new {
                    self.downloaded(d);
                }
                let st = &self.st;
                self.dirty |= topic::DOWNLOADS;
                if st.downloads.is_empty() && self.panel() == Some(&What::Widget(Island::Downloads)) {
                    self.close(true);
                }
            }
            // Automatic checks bring their own.
            Msg::Notes(_) if self.run.hands_off => {}
            Msg::Notes(e) => self.notes(e),
            Msg::Tray(e) => self.tray(e),
            Msg::Windows(wins::Change::List) => self.after(Tick::Windows, 40),
            Msg::Windows(wins::Change::Foreground) => {
                self.tray_foreground(false);
                self.phone_front();
                if self.game {
                    self.after(Tick::Windows, 40);
                }
            }
            Msg::Windows(wins::Change::Banner) => {
                // If nobody can say what it was about, it comes back.
                if self.banner.shown(Instant::now()) {
                    wins::let_banner();
                }
                self.later(Tick::Banner, 2500);
            }
            Msg::Numbers(all) => {
                st.numbers = all;
                self.dirty |= topic::APPS;
            }
            Msg::Reads(yes) => {
                st.reads = Some(yes);
                self.dirty |= topic::LISTS;
            }
            Msg::Words(found) => match found {
                None => self.say("The text could not be read", "The language may not be installed in Windows."),
                Some(t) if t.is_empty() => self.say("No text found", ""),
                Some(t) => {
                    if self.copy(&t) {
                        let line = t.lines().next().unwrap_or_default().to_string();
                        self.say("Text copied", &line);
                    }
                }
            },
            Msg::Unheard(id) => {
                self.unanswered = None;
                self.show(&id);
            }
            Msg::Windows(wins::Change::Moved) => self.after(Tick::Look, 60),
            Msg::Windows(wins::Change::Bubble(h)) => {
                self.bubble.0 = h;
                if self.bubble.1.window(Instant::now()) {
                    self.instead_of_bubble();
                }
            }
            Msg::Windows(wins::Change::Taskbar) => {
                if !self.run.trial {
                    taskbar::cover();
                    self.after(Tick::Cover, 300);
                }
            }
            Msg::Stats(s, top) => {
                st.cpu.push_back(s.cpu);
                st.traffic.push_back((s.down as f32, s.up as f32));
                while st.cpu.len() > 60 {
                    st.cpu.pop_front();
                }
                while st.traffic.len() > 60 {
                    st.traffic.pop_front();
                }
                st.stats = s;
                if let Some(t) = top {
                    st.top = t;
                }
                self.dirty |= topic::STATS;
                if self.tiled_home() {
                    self.dirty |= topic::VIEW;
                }
            }
            Msg::Copied(c) => self.copied(c),
            Msg::Dragged => self.drag_on(),
            Msg::Taken(yes) => self.taken(yes),
            Msg::Icon(k, p) => {
                // Whatever is still in use will be asked for again.
                if st.icons.borrow().len() > 500 {
                    st.icons.borrow_mut().retain(|k, _| k.starts_with("tray:"));
                }
                st.icons.borrow_mut().insert(k, p.map(|p| Bitmap::new(p.w, p.h, p.bgra)));
                self.dirty |= topic::ICONS;
            }
            Msg::Apps(v) => {
                if st.apps == v {
                    return;
                }
                let gone: Vec<String> = st.apps.iter().map(|a| a.id.clone()).filter(|id| !v.iter().any(|a| a.id == *id)).collect();
                if !gone.is_empty() {
                    let mut icons = st.icons.borrow_mut();
                    for id in &gone {
                        icons.remove(id);
                    }
                    self.dirty |= topic::ICONS;
                }
                st.apps = v;
                self.mend_pins();
                self.windows();
                self.refresh_search();
                self.dirty |= topic::APPS | topic::SEARCH;
            }
            Msg::AppsChanged => {
                self.apps_changed(1200);
            }
            Msg::Uninstalled(_, name, Err(e)) => self.say(&format!("{}: {name}", tr("Something went wrong")), &e),
            Msg::Uninstalled(id, name, Ok(())) => {
                st.apps.retain(|a| a.id != id);
                st.icons.borrow_mut().remove(&id);
                let kept = st.cfg.search.hidden.contains(&id) || st.cfg.search.folders.iter().any(|f| f.apps.contains(&id));
                if kept {
                    self.set(|c| c.search.forget(&id));
                }
                let st = &mut self.st;
                let start = st.cfg.bar.start_pins.clone().filter(|v| v.contains(&id));
                let bar = Some(st.pins().to_vec()).filter(|v| v.contains(&id));
                if start.is_some() || bar.is_some() {
                    let without = |v: Vec<String>| v.into_iter().filter(|p| *p != id).collect::<Vec<_>>();
                    let (start, bar) = (start.map(without), bar.map(without));
                    self.set(|c| {
                        c.bar.start_pins = start.or(c.bar.start_pins.take());
                        c.bar.pins = bar.or(c.bar.pins.take());
                    });
                }
                self.windows();
                self.refresh_search();
                self.dirty |= topic::APPS | topic::SEARCH | topic::ICONS;
                // Its shortcut may go a moment later, so rescan once it has settled.
                self.apps_changed(2000);
                self.say(&tr("{} is uninstalled").replace("{}", &name), "");
            }
            Msg::Pins(v) => {
                st.taskbar_pins = v.iter().map(|p| p.id.clone()).collect();
                st.shortcuts = v;
                self.mend_pins();
                self.windows();
            }
            Msg::Name(exe, name) => {
                st.names.insert(exe, name);
                self.dirty |= topic::APPS | topic::STATS;
            }
            Msg::Recent(v) => {
                st.recent = v;
                self.dirty |= topic::SEARCH;
            }
            Msg::Files(q, v) => {
                if st.draft(Field::Search).trim() == q {
                    st.results.retain(|h| !matches!(h.icon, IconRef::File(_)));
                    st.results.extend(v.iter().map(crate::search::file_hit));
                    crate::search::sort(&mut st.results);
                    self.dirty |= topic::SEARCH;
                }
            }
            Msg::Weather(w) => match w {
                Some(w) => {
                    st.weather = Some(w);
                    self.dirty |= topic::WEATHER;
                }
                // Perhaps there is no network yet.
                None => self.later(Tick::Weather, 60_000),
            },
            Msg::Map(v, f) => {
                // The town may be another one by now.
                if st.map.view.is_some_and(|n| n.home == v.home && (n.w, n.h) == (v.w, v.h)) {
                    match f {
                        // An answer about a place that has been left again is not better than what there is.
                        Some(f) if st.map.view == Some(v) || !st.map.known.contains_key(&v.zoom) => {
                            st.map.known.insert(v.zoom, Known { when: Instant::now(), view: v, forecast: Rc::new(f) });
                        }
                        Some(_) => {}
                        None => st.map.failed |= st.map.view == Some(v) && !st.map.fits(),
                    }
                    self.dirty |= topic::WEATHER;
                }
            }
            Msg::Towns(v) => {
                st.towns = v;
                self.dirty |= topic::VIEW;
            }
            Msg::Events(v, found) => {
                st.events = v;
                st.calendars = found;
                self.dirty |= topic::AGENDA | topic::VIEW;
            }
            Msg::Github(v) => {
                st.github = v;
                self.dirty |= topic::GITHUB;
            }
            Msg::Limits(accounts, found) => {
                if st.found.codex_since != found.codex_since {
                    // A new account's lower usage is not a reset of the previous plan.
                    self.used_up.retain(|(id, _, _), _| id != "codex");
                }
                if st.accounts != accounts || st.found != found {
                    (st.accounts, st.found) = (accounts, found);
                    self.dirty |= topic::LIMITS;
                }
                self.limits();
            }
            Msg::Release(a) => self.newest(a),
            Msg::Fetched(v) => {
                if st.update.busy() {
                    st.update.stage = Stage::Fetching(v);
                    self.dirty |= topic::UPDATE;
                }
            }
            Msg::Updated(Ok(())) => {
                st.update.stage = Stage::Ready;
                self.dirty |= topic::UPDATE;
                self.keep_timer();
                self.quit();
            }
            Msg::Updated(Err(e)) => {
                if self.panel() != Some(&What::Update) {
                    self.say(tr("Something went wrong"), &e);
                }
                self.st.update.stage = Stage::Failed(e);
                self.dirty |= topic::UPDATE;
            }
            Msg::Agents(now) => {
                if now != st.agents {
                    self.agents(now);
                }
            }
            Msg::Wallpaper(small, accent, blurred) => {
                st.wallpaper = Some(Bitmap::new(small.w, small.h, small.bgra));
                self.walls = blurred.into_iter().map(|(id, p)| (id, Bitmap::new(p.w, p.h, p.bgra))).collect();
                let accent = accent.unwrap_or(smooth_core::color::rgb(0x7aa2f7));
                let glass = !self.walls.is_empty();
                if accent != st.accent || glass {
                    st.accent = accent;
                    self.look();
                    self.restyle();
                }
                self.dirty |= topic::WALL;
            }
            Msg::Wallpapers(v) => {
                st.wallpapers = v;
                self.dirty |= topic::WALL;
            }
            Msg::ChosenIcon(id, path) => self.set(move |c| {
                c.bar.icons.insert(id.clone(), path.clone());
            }),
            Msg::Face(from, p) => {
                self.face = from;
                st.face = p.map(|p| Bitmap::new(p.w, p.h, p.bgra));
                self.dirty |= topic::ICONS;
            }
            Msg::Picked(p) => self.picked(p),
            Msg::Picture(path, p) => {
                if path == self.st.cfg.look.picture {
                    if p.is_none() {
                        self.say("The picture could not be opened", &path);
                    }
                    self.st.picture = p.map(|p| Bitmap::new(p.w, p.h, p.bgra));
                    self.dirty |= topic::ALL;
                }
            }
            Msg::Bin(b) => {
                // Only whether there is something in it can be seen.
                let some = |b: Option<os::shelf::Bin>| b.map(|b| b.items > 0);
                // Known to be empty is not the same as not known yet.
                let b = b.or(st.bin).or(Some(Default::default()));
                if some(st.bin) != some(b) {
                    self.dirty |= topic::APPS;
                }
                st.bin = b;
                self.demand();
            }
            Msg::Shelf(p, v) => {
                if let Some(s) = st.shelf.as_mut().filter(|s| s.0 == p) {
                    s.1 = Some(v);
                    self.dirty |= topic::LISTS;
                }
            }
            Msg::ChosenFolder(p) => self.act(Act::Pin(smooth_core::tasks::folder_id(&p)), self.keyboard()),
            Msg::Moved(()) => {
                self.later(Tick::Bin, 0);
                if let Some(What::Files(p)) = self.panel().cloned() {
                    jobs::shelf(&self.link, p);
                }
            }
            Msg::Refused(id) => self.say(&format!("{} does not take files here", self.st.app_name(&id)), "Open them from inside the app"),
            Msg::ChosenPicture(p) => self.set(move |c| c.look.picture = p),
            Msg::Mail(n, x) => self.mail_news(n, x),
            Msg::Phone(n) => self.phone_news(n),
            Msg::Settings(Some(mut c)) => {
                // The password is not in the file, so the account stays what it is here.
                c.mail.address.clone_from(&self.st.cfg.mail.address);
                self.adopt(*c)
            }
            Msg::NoTab(app) => self.to_player(&app),
            Msg::Settings(None) => self.say("This file does not contain Gumdrop settings.", ""),
        }
    }

    // The desktop around.

    /// Everything about how it looks: language, colours, motion.
    pub fn look(&mut self) {
        let (cfg, sys) = (&self.st.cfg, self.st.look);
        smooth_core::i18n::set_language(smooth_core::i18n::resolve(&cfg.general.language, sys.language));
        smooth_core::i18n::set_typed(&util::typed_languages());
        self.gfx.shared.set_locale(smooth_core::i18n::tag());
        let dark = match cfg.look.theme {
            Theme::Dark => true,
            Theme::Light => false,
            Theme::Auto => sys.dark,
        };
        let accent = match cfg.look.accent.as_str() {
            "windows" => sys.accent.map(|c| smooth_core::color::readable(smooth_core::color::rgb(c))),
            c => Color::parse(c),
        };
        let accent = accent.unwrap_or(self.st.accent);
        self.motion = Motion {
            style: if cfg.look.style == MotionStyle::Calm { Style::Calm } else { Style::Springy },
            speed: match cfg.look.speed {
                MotionSpeed::Relaxed => Speed::Relaxed,
                MotionSpeed::Normal => Speed::Normal,
                MotionSpeed::Snappy => Speed::Snappy,
            },
            reduced: !sys.animations,
        };
        let pal = cfg.look.colors.on(dark, accent, cfg.look.tint);
        (self.st.pal, self.st.dark, self.st.accent_now) = (pal, dark, accent);
        self.pointers();
    }
    /// Without transparency in Windows there is nothing to blur.
    fn solid(&self) -> bool {
        !self.st.look.transparency || self.st.cfg.look.glass == Glass::Solid
    }
    fn wallpaper_glass(&self) -> bool {
        self.st.cfg.look.glass == Glass::Wallpaper || (self.st.cfg.look.glass == Glass::Live && !util::win11())
    }
    /// Whether somebody has hold of a slider or the colour wheel right now.
    pub fn pulling(&self) -> bool {
        matches!(self.grab, crate::input::Grab::Slide(..) | crate::input::Grab::Wheel(..))
    }
    pub fn restyle(&mut self) {
        self.make_new(false);
    }
    fn make_new(&mut self, fresh: bool) {
        let solid = self.solid();
        let use_wall = self.wallpaper_glass();
        for s in &mut self.screens {
            let wall = self.walls.get(&s.m.id).filter(|_| use_wall);
            let _ = s.restyle(&self.st, self.motion, solid, wall, fresh);
        }
        self.dirty |= topic::ALL;
    }
    pub fn wallpaper(&self) {
        let v = if self.wallpaper_glass() { self.screens.iter().map(|s| (s.m.id, s.m.x, s.m.y, s.m.w, s.m.h)).collect() } else { vec![] };
        let main = self.screens.first().map_or((0, 0), |s| (s.m.x + s.m.w / 2, s.m.y + s.m.h / 2));
        jobs::wallpaper(&self.link, main, v);
    }

    fn monitors(&self) -> Vec<util::Monitor> {
        let all = util::monitors();
        match self.run.screens {
            0 if self.st.cfg.bar.all_screens => all,
            0 => all.into_iter().take(1).collect(),
            bits => all.into_iter().enumerate().filter(|(n, _)| bits >> n & 1 == 1).map(|m| m.1).collect(),
        }
    }
    /// Have something on that screen, too, for the settings to lie on. It gets no bar.
    pub fn invite(&mut self, m: &util::Monitor) -> bool {
        if self.screens.iter().any(|s| s.m.id == m.id) {
            return true;
        }
        let Ok(mut s) = Overlay::new(&self.gfx, &self.st, m) else { return false };
        (s.guest, s.side) = (true, Side::Panel);
        let wall = self.walls.get(&m.id).filter(|_| self.wallpaper_glass());
        let _ = s.restyle(&self.st, self.motion, self.solid(), wall, true);
        self.screens.push(s);
        self.wallpaper();
        true
    }
    fn build(&mut self) -> Result<()> {
        self.screens.clear();
        for m in self.monitors() {
            self.screens.push(Overlay::new(&self.gfx, &self.st, &m)?);
        }
        for s in &self.screens {
            crate::drop::accept(s.input);
        }
        self.st.monitor = self.screens.first().map_or(0, |s| s.m.id);
        self.st.main = self.st.monitor;
        let px = if self.screens.iter().any(|s| s.scale > 1.55) { 96 } else { 64 };
        if crate::icons::SIZE.swap(px, Relaxed) != px {
            self.st.icons.borrow_mut().retain(|k, _| k.starts_with("tray:"));
        }
        self.restyle();
        // Both take a while to answer, and the panel that shows them should open complete.
        let _ = self.to.light.send(power::Cmd::Refresh);
        let _ = self.to.power.send(power::Pick::Refresh);
        // Effects around the pointer are on every screen, with or without a bar.
        self.listen_to_mouse();
        Ok(())
    }
    /// Screens came, went or changed size.
    fn rebuild(&mut self) {
        let same = {
            let now = self.monitors();
            let (guests, own): (Vec<_>, Vec<_>) = self.screens.iter().partition(|s| s.guest);
            let all = if guests.is_empty() { vec![] } else { util::monitors() };
            now.len() == own.len() && now.iter().zip(own).all(|(a, b)| *a == b.m) && guests.iter().all(|g| all.contains(&g.m))
        };
        if same {
            if self.gfx.recover() {
                for s in &mut self.screens {
                    s.recover_thumbs();
                }
                self.restyle();
            } else {
                for s in &mut self.screens {
                    s.check_thumbs();
                }
            }
            for s in &mut self.screens {
                s.check_strip(&self.st);
            }
            return;
        }
        self.start_over();
    }
    pub fn start_over(&mut self) {
        // Another screen, or the same one after a sleep, does not close the settings.
        let settings = [self.shown.panel.take(), self.shown.parked.take()].into_iter().flatten().find(|p| matches!(p.what, What::Settings(_)));
        self.shown = Shown { panel: settings, sheet_at: self.shown.sheet_at, ..Default::default() };
        (self.hover, self.pointer, self.focus, self.switch_cursor) = (None, None, None, None);
        self.grab = crate::input::Grab::None;
        self.gfx.recover();
        if self.build().is_ok() {
            let there = self.screens.first().map(|s| s.m.id);
            // They stay where they are, also where there is no bar.
            if let Some(m) = self.shown.panel.as_ref().and_then(|p| util::monitors().into_iter().find(|m| m.id == p.monitor)) {
                self.invite(&m);
            }
            if let Some(p) = self.shown.panel.as_mut().filter(|p| !self.screens.iter().any(|s| s.m.id == p.monitor)) {
                p.monitor = there.unwrap_or(p.monitor);
            }
            if self.failed >= GIVE_BACK {
                self.take_over();
            } else {
                self.reserve();
            }
            self.failed = 0;
        } else {
            self.after(Tick::Display, 2000);
            self.failed += 1;
            if self.failed == GIVE_BACK && !self.run.trial {
                // Nothing to show, so nobody should have to do without the real one.
                keys::stop();
                smooth_platform::desk::stop();
                tray::stop();
                taskbar::give_back(Duration::ZERO);
            }
        }
        self.wallpaper();
        self.look_around();
    }

    /// The pointers as somebody wants them, in the colours of now.
    pub fn pointers(&mut self) {
        if self.run.trial || self.run.hands_off {
            return;
        }
        self.listen_to_mouse();
        // Windows takes its time with new pointers.
        if self.pulling() {
            return;
        }
        let set = crate::views::look::pointer(&self.st);
        if set != self.worn {
            self.worn = set;
            smooth_platform::cursors::wear(set);
        }
        let rest = self.game || !self.visible;
        if set.is_some() && rest != self.pointer_rests {
            self.pointer_rests = rest;
            smooth_platform::cursors::rest(rest);
        }
    }
    /// Whether anything happens around the pointer at the moment.
    fn effects(&self) -> bool {
        self.st.cfg.look.effects.any() && !self.motion.reduced && !self.game && self.visible && !self.run.trial
    }
    /// Listen to the mouse only for as long as there is something to show.
    fn listen_to_mouse(&mut self) {
        let on = self.effects();
        let moves = self.st.cfg.look.effects.trail != Trail::None;
        if self.mousing != on.then_some(moves) {
            self.mousing = on.then_some(moves);
            if on {
                smooth_platform::mouse::start(self.link.post(Msg::Mouse), moves);
            } else {
                smooth_platform::mouse::stop();
            }
        }
        if on {
            for m in util::monitors() {
                self.invite(&m);
            }
        }
    }
    fn moused(&mut self, e: smooth_platform::mouse::Event) {
        use smooth_platform::mouse::Did;
        if self.mousing.is_none() {
            return;
        }
        let fx = self.st.cfg.look.effects;
        match e.did {
            Did::Move => {
                if self.pressed_at.is_some_and(|p| (p.0 - e.at.0).abs().max((p.1 - e.at.1).abs()) > 6) {
                    self.cancel(Tick::Held);
                }
                let colors = self.tones();
                self.around(e.at, |s, p| s.fx.trail(smooth_compose::fx::Trail::ALL[fx.trail as usize], p, &colors));
            }
            Did::Down { right } => {
                let near = |p: (i32, i32)| (p.0 - e.at.0).abs().max((p.1 - e.at.1).abs()) <= 6;
                let twice = !right && self.clicked.is_some_and(|(p, t)| near(p) && t.elapsed() < util::double_click());
                self.clicked = (!right && !twice).then(|| (e.at, Instant::now()));
                let kind = if right { fx.right } else if twice && fx.double != Burst::None { fx.double } else { fx.click };
                self.burst(kind, e.at);
                if fx.hold != Burst::None {
                    self.pressed_at = Some(e.at);
                    self.later(Tick::Held, 480);
                }
            }
            Did::Up => {
                self.pressed_at = None;
                self.cancel(Tick::Held);
            }
            Did::Wheel => {
                if self.wheeled.is_none_or(|t| t.elapsed() > Duration::from_millis(130)) {
                    self.wheeled = Some(Instant::now());
                    self.burst(fx.scroll, e.at);
                }
            }
        }
    }
    fn tones(&self) -> Vec<Color> {
        crate::views::look::tones(&self.st)
    }
    pub fn burst(&mut self, kind: Burst, at: (i32, i32)) {
        let colors = self.tones();
        self.around(at, |s, p| s.fx.burst(smooth_compose::fx::Burst::ALL[kind as usize], p, &colors));
    }
    /// On the screen that the pointer is on, in its own pixels.
    fn around(&mut self, at: (i32, i32), f: impl FnOnce(&mut Overlay, (f32, f32)) -> smooth_platform::Result<()>) {
        let inside = |s: &&mut Overlay| (s.m.x..s.m.x + s.m.w as i32).contains(&at.0) && (s.m.y..s.m.y + s.m.h as i32).contains(&at.1);
        if let Some(s) = self.screens.iter_mut().find(inside) {
            s.show_fx();
            let _ = f(s, ((at.0 - s.m.x) as f32, (at.1 - s.m.y) as f32));
        }
    }
    /// Something other than the keys has changed the volume, and Windows is about to say so.
    fn instead_of_bubble(&mut self) {
        // Whoever leaves the volume keys to Windows wants its bubble, and in a game nothing of ours is in the way.
        if keys::VOLUME.load(Relaxed) && !self.game {
            wins::hide_bubble(self.bubble.0);
            self.volume_shown();
        }
    }
    fn take_keys(&self) {
        let g = &self.st.cfg.general;
        let on = !self.run.trial && !self.game;
        let win_only = !self.run.trial && self.game && g.win_key;
        keys::WIN_ONLY.store(win_only, Relaxed);
        keys::WIN.store(on && g.win_key, Relaxed);
        let alt_tab = !self.run.trial && g.alt_tab;
        keys::ALT_TAB.store(alt_tab, Relaxed);
        keys::VOLUME.store(on && g.media_keys, Relaxed);
        // The list of Windows does the job when ours has nothing to show.
        let clips = g.clips_key && self.st.cfg.feeds.clipboard;
        keys::CLIPS.store(on && clips, Relaxed);
        keys::NOTES.store(on && self.st.cfg.home.notifications, Relaxed);
        let tools = self.st.cfg.tools.keys;
        let hide = self.st.cfg.tools.hide_key;
        keys::TOOL_KEYS.store(on && tools, Relaxed);
        keys::CALL_KEYS.store(on && tools && self.st.cfg.phone.on, Relaxed);
        keys::HIDE_KEY.store(on && hide, Relaxed);
        if win_only || alt_tab || on && (tools || hide || g.win_key || g.media_keys || clips) {
            keys::start(self.link.post(Msg::Key));
        } else {
            keys::stop();
        }
        // Never while a game runs.
        if on && g.desk_menu {
            smooth_platform::desk::start(self.link.post(Msg::Desk));
        } else {
            smooth_platform::desk::stop();
        }
    }
    /// Hide the taskbar, take the keys: whatever the settings say.
    pub fn take_over(&mut self) {
        self.take_keys();
        let g = &self.st.cfg.general;
        let on = !self.run.trial;
        if on && g.replace_taskbar {
            self.listen();
            taskbar::hide();
            self.after(Tick::Cover, 500);
            // Better before there is a tray host of ours in between, but not at any price.
            taskbar::finish(Duration::from_millis(300));
            tray::start(self.link.post(Msg::Tray));
        } else if on {
            tray::stop();
            taskbar::give_back(Duration::ZERO);
            self.st.tray.clear();
        }
        self.reserve();
    }
    /// Keep maximised windows off the bar, or keep an eye on whether they reach it.
    pub fn reserve(&mut self) {
        let c = &self.st.cfg;
        wins::FOLLOW.store(c.bar.hide == Hide::Covered, Relaxed);
        let on = c.bar.reserve_space && c.bar.hide == Hide::Never && c.general.replace_taskbar && !self.run.trial && !self.st.tucked;
        for s in self.screens.iter_mut().filter(|s| !s.guest) {
            s.reserve(&self.st, on);
        }
    }

    pub fn refresh_apps(&mut self) {
        if self.apps_at.is_none_or(|t| t.elapsed().as_secs() > 600) {
            self.apps_at = Some(Instant::now());
            jobs::apps(&self.link);
        }
    }
    /// Look at the apps again in `ms`, and twice more: Windows takes some seconds to put a new shortcut into its own
    /// list, or to drop one, and does not say when it has.
    fn apps_changed(&mut self, ms: u64) {
        self.apps_at = None;
        self.apps_again = vec![10_000, 4000];
        self.later(Tick::Apps, ms);
    }
    fn refresh_search(&mut self) {
        if !matches!(self.panel(), Some(What::Start | What::Search)) {
            return;
        }
        let q = self.st.draft(Field::Search).to_string();
        if q.trim().is_empty() {
            return;
        }
        self.st.results = crate::search::refresh(&self.st, &q, &self.st.results);
        self.st.selected = self.st.selected.min(self.st.results.len().saturating_sub(1));
    }

    /// Exchange pins that cannot be started for the apps they stand for.
    fn mend_pins(&mut self) {
        let st = &mut self.st;
        let apps: Vec<(&str, &str)> = st.apps.iter().map(|a| (a.id.as_str(), a.target.as_str())).collect();
        let mend = |v: &[String]| smooth_core::tasks::mend(v, &st.shortcuts, &apps);
        let (bar, start) = (st.cfg.bar.pins.as_deref().map(mend), st.cfg.bar.start_pins.as_deref().map(mend));
        st.taskbar_pins = mend(&st.taskbar_pins);
        self.set(|c| (c.bar.pins, c.bar.start_pins) = (bar, start));
    }

    /// Read the list of windows and match them with apps.
    pub fn windows(&mut self) {
        let mut list = self.lister.list();
        // Phone Link while it is out of sight.
        list.retain(|w| self.st.phone.state.parked == 0 || w.hwnd != self.st.phone.state.parked);
        let st = &mut self.st;
        let apps: Vec<(&str, &str)> = st.apps.iter().map(|a| (a.id.as_str(), a.target.as_str())).collect();
        let mut owner = HashMap::new();
        for w in &list {
            let own = smooth_core::tasks::own_shortcut(&w.aumid, &st.shortcuts, &apps).map(str::to_string);
            let app = || smooth_core::tasks::match_app(&w.aumid, &w.exe, &apps).map(|i| st.apps[i].id.clone());
            let id = own.or_else(app).unwrap_or_else(|| {
                // A pinned program that is not in the app list goes by its path.
                if !w.exe.is_empty() {
                    w.exe.clone()
                } else {
                    w.aumid.clone()
                }
            });
            owner.insert(w.hwnd, id);
        }
        let pairs: Vec<(isize, String)> = list.iter().map(|w| (w.hwnd, owner[&w.hwnd].clone())).collect();
        let pins = st.pins().to_vec();
        if st.cfg.bar.pins.is_none() && self.pins_were != pins {
            // The taskbar's pins arrive after the first look at the windows, and again with better ids. An arrangement
            // of one's own is in the settings.
            smooth_core::tasks::pins_first(&mut st.order, &pins);
            self.pins_were.clone_from(&pins);
        }
        let arrange = |order: &mut Vec<String>| smooth_core::tasks::arrange(order, &pins, &pairs, &st.cfg.bar.hidden_apps);
        let mut tasks = arrange(&mut st.order);
        if st.cfg.bar.grouped {
            smooth_core::tasks::sort_groups(&mut st.order, &pins);
            tasks = arrange(&mut st.order);
        }
        for id in owner.values() {
            if id.contains(":\\") && !st.apps.iter().any(|a| a.id == *id) && !st.names.contains_key(id) {
                st.names.insert(id.clone(), util::file_stem(id));
                jobs::describe(&self.link, id.clone());
            }
        }
        for t in smooth_core::tasks::opened(&st.tasks, &tasks).filter(|t| t.id.contains(":\\") && st.icons.borrow().contains_key(&t.id)) {
            // Its picture was looked for while there was no window to ask.
            self.to.loader.load(t.id.clone(), t.windows.first().copied());
        }
        if tasks != st.tasks || list != st.wins {
            self.dirty |= topic::APPS;
        }
        st.attention.retain(|h| owner.contains_key(h));
        (st.wins, st.owner, st.tasks) = (list, owner, tasks);
        self.recent.retain(|h| wins::exists(*h));
        self.activated();
        // The last window of the app that is being looked at is gone, so there is nothing to look at.
        if matches!(self.panel(), Some(What::Windows(id)) if !self.st.owner.values().any(|o| o == id)) {
            self.close(!self.soft);
        }
        if let Some(p) = &self.passing {
            if let Some(h) = self.st.wins.iter().find(|w| !w.minimized && !p.known.contains(&w.hwnd)).map(|w| w.hwnd) {
                self.pass_to(h);
            }
        }
    }

    /// Step aside on screens where something covers everything; respect the Start and switcher preferences in games.
    pub fn look_around(&mut self) {
        let foreground = wins::foreground();
        // Start takes focus from the game. Keep checking the window it will return to.
        let front = if self.game && self.panel().is_some() && self.before != 0 && self.screens.iter().any(|s| s.input == foreground) { self.before } else { foreground };
        let mut covered: Vec<isize> = vec![];
        self.reached.clear();
        for s in &self.screens {
            let reaches = |w: &wins::Win| !w.minimized && s.areas(&self.st).into_iter().any(|a| wins::reaches(w.hwnd, s.m.id, a));
            if self.st.cfg.bar.hide == Hide::Covered && self.st.wins.iter().any(reaches) {
                self.reached.push(s.m.id);
            }
            // What is in front on that screen decides, not only what has the keyboard.
            let top = self.st.wins.iter().find(|w| w.monitor == s.m.id && !w.minimized).map(|w| w.hwnd);
            if [Some(front), top].into_iter().flatten().any(|h| wins::fullscreen(h) == Some(s.m.id)) {
                covered.push(s.m.id);
            }
        }
        let front_is_game = !covered.is_empty() && {
            let exe = self.st.wins.iter().find(|w| w.hwnd == front).map(|w| w.exe.to_lowercase()).unwrap_or_default();
            let known = exe.contains("\\steamapps\\common\\") || self.st.cfg.games.exes.iter().any(|e| exe.ends_with(&e.to_lowercase())) || wins::listed_game(&exe);
            wins::fullscreen(front).is_some() && known || wins::game_running()
        };
        let front_is_shell_overlay = self.game && !front_is_game && wins::shell_overlay(front);
        let game = step_aside_game(self.st.cfg.games.step_aside, self.game, !covered.is_empty(), front_is_game, front_is_shell_overlay);
        if game != self.game {
            self.game = game;
            self.pointers();
            if game {
                self.shut(false);
                self.take_keys();
            } else {
                self.take_over();
            }
            for s in &self.screens {
                s.vanish(game);
            }
            self.dirty |= topic::CLOCK;
        }
        if let Some(m) = self.revealed {
            // Shown by the pointer at the edge; hidden again once the pointer is elsewhere.
            let near = !covered.contains(&m) && self.screens.iter().any(|s| s.m.id == m && self.near(s));
            let busy = self.shown.panel.is_some() || self.shown.menu.is_some() || !matches!(self.grab, crate::input::Grab::None) || self.in_tray_menu();
            if near || busy {
                self.left_at = None;
            }
            let wait = Duration::from_millis(self.st.cfg.bar.hide_after as u64);
            let gone = self.left_at.get_or_insert_with(Instant::now).elapsed();
            if !near && !busy && gone >= wait {
                (self.revealed, self.left_at) = (None, None);
            } else if !near && !busy {
                // On time, and not only at the next look.
                self.after(Tick::Look, ((wait - gone).as_millis() as u64 + 5).min(400));
            } else {
                self.after(Tick::Look, 400);
            }
        }
        self.covered = covered;
        // The settings stay open next to other windows, but not on top of a video.
        let full = wins::fullscreen(front);
        if [&self.shown.panel, &self.shown.parked].into_iter().flatten().any(|p| matches!(p.what, What::Settings(_)) && full == Some(p.monitor)) {
            self.shut(false);
        }
        self.aside();
    }
    /// Show as much of the bar on each screen as is wanted there.
    pub fn aside(&mut self) {
        // It stays on the screen where it came. Not over a video, nor in a game.
        let at = self.shown.note.as_ref().map(|p| p.monitor).filter(|m| self.screen(*m).is_some_and(|s| !s.guest)).unwrap_or_else(|| self.here());
        let free = !self.game && !self.covered.contains(&at);
        let there = self.shown.note.is_some();
        self.shown.note = (self.st.in_corner() && free).then(|| Panel { what: What::Note, monitor: at, from: Rect::default(), owner: None });
        if !there && self.shown.note.is_some() {
            self.note_at = self.pointer();
        }
        for n in 0..self.screens.len() {
            let id = self.screens[n].m.id;
            let full = self.covered.contains(&id) || self.game && self.covered.is_empty();
            // Without a bar there is nothing to call back.
            let guest = self.screens[n].guest;
            self.screens[n].keep_off(&self.st, full || guest);
            let s = &self.screens[n];
            let tucked = self.st.tucked;
            let away = full || guest || tucked || self.st.cfg.bar.hide == Hide::Always || self.reached.contains(&id);
            // It does not leave from under the pointer, except for something that is full screen.
            if away && !full && !guest && !tucked && s.side == Side::Here && self.revealed.is_none() && self.near(s) {
                self.revealed = Some(id);
                self.after(Tick::Look, 400);
            }
            let s = &self.screens[n];
            let panel = self.shown.panel.as_ref().filter(|p| p.monitor == id).map(|p| in_the_middle(&p.what));
            let parked = self.shown.parked.as_ref().is_some_and(|p| p.monitor == id);
            let cargo = self.shown.cargo.as_ref().is_some_and(|c| s.concerns(c)) || self.taking.as_ref().is_some_and(|t| s.touches(t.size, t.at));
            let menu = self.shown.menu.as_ref().is_some_and(|p| p.monitor == id);
            let note = self.shown.note.as_ref().is_some_and(|p| p.monitor == id);
            // A screenshot preview can float above the pill while the other islands stay hidden.
            let shot = panel.is_some() && self.panel() == Some(&What::Shot);
            // Nor does the pill, while it is pointed at.
            let pointed = s.side == Side::Pill && matches!(self.hover, Some((w, Slot::Bar(Island::Pill), _)) if w == s.input);
            let side = Side::of(Scene {
                away,
                revealed: self.revealed == Some(id),
                used: panel == Some(false) && !shot || panel.is_none() && menu,
                middle: panel == Some(true) || parked || cargo || note || self.shown.picker.as_ref().is_some_and(|p| p.monitor == id),
                news: pointed || shot || !tucked && self.news(full),
            });
            let side = match side {
                Side::Here | Side::Pill if guest => if menu || panel.is_some() || parked { Side::Panel } else { Side::Gone },
                s => s,
            };
            if s.side != side {
                let from = self.along(&self.screens[n]);
                self.screens[n].step_aside(&self.st, self.motion, side, from);
                self.dirty |= topic::CLOCK;
            }
            if pointed {
                self.after(Tick::Look, 400);
            }
        }
    }
    /// Has the pill something to say that is worth coming out for? Over a video only the volume is.
    fn news(&self, full: bool) -> bool {
        let (st, now) = (&self.st, Instant::now());
        let secs = Duration::from_secs(st.cfg.alerts.seconds as u64);
        // A code is offered for longer than anyone wants the pill in the way.
        let code = st.code.as_ref().is_some_and(|c| c.until > now && (c.copied || c.until - now + secs > CODE));
        let shot = st.shot.is_some_and(|s| s.until > now);
        st.volume_until.is_some_and(|t| t > now) || !full && (shot || !st.cfg.alerts.corner && st.toast.as_ref().is_some_and(|t| t.until > now) || code)
    }
    /// Where the pointer is on the desktop. Automatic checks only pretend to have one.
    pub fn pointer(&self) -> (i32, i32) {
        if self.run.hands_off {
            self.last
        } else {
            util::cursor()
        }
    }
    /// How far the pointer is from the edge the bar is at, if it is on that screen.
    pub fn depth(&self, s: &Overlay) -> Option<i32> {
        let (x, y) = self.pointer();
        let from = |e: Edge| match e {
            Edge::Bottom => s.m.y + s.m.h - y,
            Edge::Top => y - s.m.y,
            Edge::Left => x - s.m.x,
            Edge::Right => s.m.x + s.m.w - x,
        };
        self.st.cfg.bar.edges().into_iter().map(from).min().filter(|_| util::monitor_at(x, y) == s.m.id)
    }
    /// Where the pointer is, if it is on that screen.
    fn along(&self, s: &Overlay) -> Option<(f32, f32)> {
        let (x, y) = self.pointer();
        (util::monitor_at(x, y) == s.m.id).then(|| s.point(x - s.m.x, y - s.m.y))
    }
    pub fn at_edge(&self, s: &Overlay) -> bool {
        self.depth(s).is_some_and(|d| (d as f32) <= (6.0 * s.scale).max(4.0))
    }
    fn near(&self, s: &Overlay) -> bool {
        self.depth(s).is_some_and(|d| (d as f32) < 80.0 * s.scale)
    }

    fn power(&mut self) -> bool {
        let before = self.st.battery;
        let b = power::battery();
        if b != before {
            self.st.battery = b;
            self.dirty |= topic::POWER;
        }
        power_source_changed(before, b)
    }
    fn refresh_power(&mut self) {
        let _ = self.to.power.send(power::Pick::Refresh);
        let _ = self.to.light.send(power::Cmd::Refresh);
    }
    /// Give the time since the last look to the app that was in front, unless nobody was there.
    fn screen_time(&mut self) {
        let now = util::now();
        let secs = now - self.used.1;
        self.used.1 = now;
        if self.visible && (1..=300).contains(&secs) && util::idle_seconds() < 180 && !self.used.0.is_empty() {
            let id = self.used.0.clone();
            self.st.screen.add(self.st.today(), &id, secs);
            self.unsaved.screen = true;
            self.after(Tick::Save, 60_000);
            self.dirty |= topic::SCREEN;
        }
    }

    // Panels.

    pub fn panel(&self) -> Option<&What> {
        self.shown.panel.as_ref().map(|p| &p.what)
    }
    /// The screen to open something on when nobody said which.
    pub fn here(&self) -> isize {
        let (x, y) = util::cursor();
        let m = util::monitor_at(x, y);
        if self.screens.iter().any(|s| s.m.id == m && !s.guest) {
            m
        } else {
            self.st.monitor
        }
    }
    pub fn screen(&self, id: isize) -> Option<&Overlay> {
        self.screens.iter().find(|s| s.m.id == id)
    }

    /// Open a panel. `from`: what it belongs to; found out when not given.
    pub fn open(&mut self, what: What, monitor: Option<isize>, from: Option<Rect>) {
        self.clear_tray_menu();
        self.close_menu();
        self.cancel(Tick::Unhover);
        // A screen that has just lost its bar cannot show anything.
        // Where there is no bar, there are only the settings.
        let fits = |a: &App, m: isize| a.screen(m).is_some_and(|s| !s.guest || matches!(what, What::Settings(_)));
        let monitor = monitor.filter(|m| fits(self, *m)).unwrap_or_else(|| match &self.shown.panel {
            Some(p) if fits(self, p.monitor) => p.monitor,
            _ => self.here(),
        });
        // It opens out of what was pressed.
        let owner = crate::overlay::panel_owner(&what).map(|o| self.pressed.unwrap_or(o));
        let island = match &what {
            What::Widget(i) => *i,
            What::Windows(_) | What::Files(_) => Island::Apps,
            _ => owner.unwrap_or(Island::Pill),
        };
        // From the forecast to the map and back it stays where it is.
        let same = |w: &What| matches!(w, What::Weather | What::Map);
        let from = from.or_else(|| self.shown.panel.as_ref().filter(|p| p.monitor == monitor && same(&p.what) && same(&what)).map(|p| p.from));
        let from = from.or_else(|| {
            let s = self.screen(monitor)?;
            if !self.st.cfg.bar.floats() || crate::overlay::panel_owner(&what).is_none() {
                return s.island(island).or_else(|| s.island(Island::Pill));
            }
            // Keyboard shortcuts and deeper Quick settings pages use the same button as a click.
            let target = if matches!(what, What::Quick(_)) { &What::Quick(Quick::Main) } else { &what };
            let bar = s.surface(Slot::Bar(island)).or_else(|| s.surface(Slot::Bar(Island::Pill)))?;
            let button = bar.page.out.spots.iter().find(|b| matches!(&b.act, Act::Toggle(w) if w == target));
            Some(button.map_or(bar.rect, |b| b.r.offset(bar.rect.x, bar.rect.y)))
        });
        if self.game && matches!(what, What::Start | What::Search | What::Switcher) {
            if let Some(screen) = self.screen(monitor) {
                screen.vanish(false);
            }
        }
        self.park(&what);
        let fresh = self.panel() != Some(&what);
        let was = std::mem::take(&mut self.soft);
        self.shown.panel = Some(Panel { what: what.clone(), monitor, from: from.unwrap_or(rect(0.0, 0.0, 0.0, 0.0)), owner });
        self.passing = None;
        self.shown.tip = None;
        if self.screen(monitor).is_some_and(|s| !s.guest) {
            self.st.monitor = monitor;
        }
        self.focus = None;
        self.set_field(None);
        // Choosing a page ends the search in all of them.
        if matches!(what, What::Settings(_)) {
            self.st.drafts.remove(&Field::Settings);
            self.st.drafts.remove(&Field::Look);
            self.st.look_said = None;
        }
        if fresh {
            self.switch_cursor = matches!(what, What::Switcher).then(|| self.pointer());
        }
        if fresh || was {
            self.prepare(&what);
        }
        self.dirty |= topic::VIEW;
        // A game can keep recentering the pointer until it loses foreground focus.
        let switcher = what == What::Switcher;
        if !self.run.hands_off && (!switcher || self.game || wins::fullscreen(wins::foreground()).is_some() || win::cursor_confined()) {
            if let Some(h) = self.screen(monitor).map(|s| s.input) {
                let front = wins::foreground();
                if front != h {
                    if !self.screens.iter().any(|s| s.input == front) {
                        self.before = front;
                    }
                    win::focus(h);
                }
                if switcher && wins::foreground() == h {
                    win::release_cursor();
                    self.switch_cursor = Some(self.pointer());
                }
            }
        }
    }
    /// The settings stay when something else opens; opening them again takes them back.
    fn park(&mut self, next: &What) {
        if matches!(next, What::Settings(_)) {
            self.shown.parked = None;
        } else if matches!(self.panel(), Some(What::Settings(_))) {
            self.commit_field();
            self.shown.parked = self.shown.panel.take();
        }
    }
    /// Nothing is open that would be in the way of something else.
    pub fn free(&self) -> bool {
        self.panel().is_none_or(|p| matches!(p, What::Settings(_)))
    }
    /// Open by pointing: no keyboard, and it leaves with the pointer.
    pub fn open_soft(&mut self, what: What, monitor: isize, from: Rect) {
        self.park(&what);
        let owner = crate::overlay::panel_owner(&what);
        self.shown.panel = Some(Panel { what, monitor, from, owner });
        self.shown.tip = None;
        self.soft = true;
        self.dirty |= topic::VIEW;
    }
    /// Have ready what a panel is going to show.
    fn prepare(&mut self, w: &What) {
        (self.st.mixer, self.st.choosing) = (false, false);
        let watch = matches!(w, What::Quick(Quick::Sound));
        let _ = self.to.audio.send(audio::Cmd::Watch(watch));
        match w {
            What::Weather => self.st.sky_day = 0,
            What::Calendar => {
                self.st.day = self.st.today();
                self.st.now = util::local_now();
            }
            What::Start | What::Search => {
                self.st.drafts.insert(Field::Search, TextBox::default());
                (self.st.results, self.st.selected) = (vec![], 0);
                self.open_folder(None);
                (self.st.hidden_open, self.st.lift) = (false, None);
                self.refresh_apps();
                jobs::face(&self.link, self.face.clone());
                if self.st.cfg.search.recent {
                    jobs::recent(&self.link);
                }
            }
            What::Clips => {
                self.can_read();
                self.open_clips();
            }
            What::Shot => self.can_read(),
            What::Home => {
                // Whether the tabs that played before are still there.
                let _ = self.to.media.send(media::Cmd::Look);
                self.st.day = self.st.today();
                self.st.now = util::local_now();
                // For the volume of the player.
                self.st.heard = Instant::now();
                let _ = self.to.audio.send(audio::Cmd::Watch(true));
            }
            What::Widget(Island::Phone) => self.phone_opened(),
            What::Music => {
                let _ = self.to.media.send(media::Cmd::Look);
                self.st.heard = Instant::now();
                let _ = self.to.audio.send(audio::Cmd::Watch(true));
            }
            What::Quick(q) => {
                let _ = self.to.power.send(power::Pick::Refresh);
                let _ = self.to.light.send(power::Cmd::Refresh);
                match q {
                    Quick::Wifi | Quick::Bluetooth => {
                        self.forget_password();
                        self.after(Tick::Rescan, 0);
                    }
                    Quick::Main => {
                        self.st.night = os::night::on();
                        let has = |t| self.st.cfg.bar.tiles.contains(&t);
                        let _ = self.to.net.send(net::Cmd::Watch(has(Tile::Hotspot), has(Tile::Vpn)));
                    }
                    _ => {}
                }
            }
            What::Map => {
                (self.st.map.hour, self.st.map.playing, self.st.map.failed) = (0.0, false, false);
                self.st.map.middle = None;
                self.aim_map(0);
            }
            What::Widget(Island::Call) => {
                let _ = self.to.audio.send(audio::Cmd::Watch(true));
            }
            What::Files(p) => {
                self.st.shelf = Some((p.clone(), None));
                jobs::shelf(&self.link, p.clone());
            }
            What::Spaces => self.st.sites = None,
            What::Widget(Island::Wallpaper) => jobs::wallpapers(&self.link),
            What::Widget(Island::Ai) => self.after(Tick::Limits, 0),
            What::Widget(Island::ScreenTime) => {
                self.st.screen_day = 0;
                self.screen_time();
            }
            What::Widget(Island::Memory | Island::Cpu | Island::Disk | Island::Network) => {
                self.st.top.clear();
                self.later(Tick::Stats, 0);
            }
            What::Settings(_) => {
                self.st.pick_for = None;
                self.st.sure = false;
                let c = &self.st.cfg;
                for (f, t) in [(Field::Name, &c.general.name), (Field::Font, &c.look.font), (Field::CallKeys, &c.bar.call_keys), (Field::Github, &c.feeds.github), (Field::MailSign, &c.mail.signature)] {
                    self.st.drafts.insert(f, TextBox::new(t));
                }
                self.show_ink();
                self.st.autostart = crate::install::autostart();
                self.st.claude_ready = crate::install::claude_ready();
            }
            _ => {}
        }
    }
    /// Point the weather map at the town. What is missing is asked for in `ms`.
    fn aim_map(&mut self, ms: u64) {
        let Some(ctx) = self.screen(self.st.monitor).map(|s| s.ctx) else { return };
        let w = &self.st.cfg.weather;
        let Some(v) = w.town.as_ref().map(|t| crate::views::map::view(t, w.zoom, ctx)) else { return };
        let m = &mut self.st.map;
        let v = m.middle.map_or(v, |(lat, lon)| v.middle(lat, lon));
        if m.view != Some(v) {
            if m.view.is_none_or(|o| o.home != v.home || (o.w, o.h) != (v.w, v.h)) {
                m.known.clear();
            }
            (m.view, m.failed) = (Some(v), false);
        }
        // It is about the hours from now on.
        m.known.retain(|_, k| k.when.elapsed() < Duration::from_secs(20 * 60));
        if !m.fits() {
            m.playing &= m.forecast().is_some();
            self.later(Tick::Map, ms);
        }
        self.dirty |= topic::WEATHER;
    }
    /// The pointer pulls the map along. The forecast for where it gets to is asked for when it is let go.
    pub fn pull_map(&mut self, dx: f32, dy: f32) {
        let m = &mut self.st.map;
        let Some(v) = m.view.map(|v| v.pulled(dx, dy)) else { return };
        (m.middle, m.failed) = (Some((v.lat, v.lon)), false);
        self.aim_map(450);
    }
    pub fn map_home(&mut self) {
        self.st.map.middle = None;
        self.aim_map(0);
    }
    pub fn zoom_map(&mut self, by: isize) {
        let old = self.st.cfg.weather.zoom;
        self.set(|c| c.weather.zoom = c.weather.zoom.saturating_add_signed(-by));
        if self.st.cfg.weather.zoom != old {
            // Somebody who goes on turning the wheel does not need what lies between.
            self.aim_map(350);
        }
    }
    /// Close the settings, too.
    pub fn shut(&mut self, back: bool) {
        self.shown.parked = None;
        self.end(back);
    }
    /// Close what is open. `back`: return the keyboard to whoever had it. The settings are like a window: only their own
    /// button closes them.
    pub fn close(&mut self, back: bool) {
        if matches!(self.panel(), Some(What::Settings(_))) {
            self.clear_tray_menu();
            self.close_menu();
            self.shown.tip = None;
            return self.set_field(None);
        }
        self.end(back);
        if let Some(p) = self.shown.parked.take() {
            self.shown.panel = Some(p);
        }
    }
    fn end(&mut self, back: bool) {
        self.clear_tray_menu();
        self.close_menu();
        self.shown.tip = None;
        let Some(p) = self.shown.panel.take() else { return };
        if p.what == What::Switcher {
            self.clear_switch();
        }
        self.commit_field();
        self.set_field(None);
        self.forget_password();
        if matches!(p.what, What::Welcome(_)) && !self.st.cfg.general.welcomed {
            self.set(|c| c.general.welcomed = true);
        }
        let _ = self.to.audio.send(audio::Cmd::Watch(false));
        // The next turn of the wheel has to wait for the list again.
        self.cancel(Tick::Unheard);
        self.focus = None;
        self.soft = false;
        self.switch_cursor = None;
        self.dirty |= topic::VIEW;
        self.later(Tick::Trim, 5000);
        let mine = wins::foreground();
        if back && self.before != 0 && self.screens.iter().any(|s| s.input == mine) {
            // The window that was in front may be the one that was just closed.
            let next = Some(self.before).filter(|w| wins::exists(*w)).or_else(|| self.st.wins.iter().find(|w| !w.minimized && wins::exists(w.hwnd)).map(|w| w.hwnd));
            if let Some(w) = next {
                wins::activate(w);
            }
        }
        self.before = 0;
        if self.game {
            if let Some(screen) = self.screen(p.monitor) {
                screen.vanish(true);
            }
        }
    }
    pub fn forget_password(&mut self) {
        self.st.drafts.remove(&Field::MailPassword);
        self.st.wifi_ask = None;
        self.st.drafts.remove(&Field::WifiPassword);
    }
    pub fn close_menu(&mut self) {
        if self.shown.menu.take().is_some() {
            self.focus = None;
            self.dirty |= topic::VIEW;
        }
    }
    /// Find out what an app has to offer for its menu. Its files and folders come a moment later.
    fn offers(&mut self, id: String) {
        use smooth_core::jumps::{has_private, has_recent, private, Group, Jump};
        use smooth_core::tasks::{extra, EXPLORER};
        self.menu_turn = self.menu_turn.wrapping_add(1);
        self.st.jumps = vec![];
        if !self.st.cfg.bar.jumps || extra(&id).is_some() || id.starts_with("steam:") {
            return;
        }
        let own: Vec<&wins::Win> = self.st.wins.iter().filter(|w| self.st.owner.get(&w.hwnd).is_some_and(|o| *o == id)).collect();
        // An app that is pinned by its path has its list under the name its windows go by.
        let mut names = vec![id.clone()];
        for w in &own {
            if !w.aumid.is_empty() && !names.iter().any(|n| n.eq_ignore_ascii_case(&w.aumid)) {
                names.push(w.aumid.clone());
            }
        }
        let mut all = names.iter().map(|n| smooth_platform::jumps::read(n)).find(|g| !g.is_empty()).unwrap_or_default();
        let app = self.st.app(&id).map(|a| a.target.clone());
        let exe = own.iter().map(|w| w.exe.clone()).chain(app).chain([id.clone()]).find_map(|e| private(&e).map(|p| (e, p)));
        if let Some((exe, args)) = exe.filter(|e| e.0.contains(":\\") && !has_private(&all)) {
            all.push(Group { title: String::new(), jumps: vec![Jump { label: "New private window".into(), exe, args: args.into() }] });
        }
        let recent = !has_recent(&all);
        self.st.jumps = all;
        let (link, turn) = (self.link.clone(), self.menu_turn);
        if id.eq_ignore_ascii_case(EXPLORER) {
            util::thread("folders", move || link.send(crate::jobs::Msg::Jumps(turn, Group { title: "Folders".into(), jumps: smooth_platform::jumps::folders(8) })));
        } else if recent {
            util::thread("documents", move || {
                let files = names.iter().map(|n| smooth_platform::jumps::recent(n)).find(|v| !v.is_empty()).unwrap_or_default();
                link.send(crate::jobs::Msg::Jumps(turn, Group { title: tr("Recent").into(), jumps: smooth_core::jumps::documents(files) }))
            });
        }
    }
    /// The menu of the desktop, at the pointer.
    fn on_desk(&mut self, c: smooth_platform::desk::Click) {
        let m = util::monitor_at(c.x, c.y);
        let Some(s) = self.screen(m) else { return smooth_platform::desk::act(smooth_platform::desk::Do::Windows(c.x, c.y)) };
        let (x, y) = s.point(c.x - s.m.x, c.y - s.m.y);
        if !self.panel().is_some_and(|w| matches!(w, What::Settings(_))) {
            self.close(false);
        }
        self.st.desk = Some(c);
        self.open_menu(What::Menu(Menu::Desk(None)), m, x, y);
    }
    pub fn open_menu(&mut self, what: What, monitor: isize, x: f32, y: f32) {
        self.clear_tray_menu();
        if let What::Menu(Menu::App(id)) = &what {
            self.offers(id.clone());
        }
        self.shown.tip = None;
        self.cancel(Tick::Tip);
        self.focus = None;
        self.shown.menu = Some(Panel { what, monitor, from: rect(x, y, 0.0, 0.0), owner: None });
        self.dirty |= topic::VIEW;
        if !self.run.hands_off {
            if let Some(h) = self.screen(monitor).map(|s| s.input) {
                if wins::foreground() != h {
                    self.before = wins::foreground();
                    win::focus(h);
                }
            }
        }
    }
    /// Whether this is already open, in any of its variants.
    pub fn is_open(&self, w: &What, monitor: isize) -> bool {
        self.shown.panel.as_ref().is_some_and(|p| p.monitor == monitor && (p.what == *w || matches!((&p.what, w), (What::Quick(_), What::Quick(_)) | (What::Settings(_), What::Settings(_)) | (What::Map, What::Weather))))
    }

    // Things that happen to the user.

    fn notes(&mut self, e: notify::Event) {
        if self.to.notes.is_none() {
            // Read before they were switched off.
            return;
        }
        match e {
            notify::Event::Denied => self.st.notes_denied = true,
            notify::Event::All(v, new) => {
                self.st.notes_denied = false;
                self.st.notes = v;
                if !new.is_empty() {
                    self.banner.told(Instant::now());
                }
                // Even from an app that is muted. The banner may be a moment behind.
                if self.st.notes.iter().any(|n| n.asks && new.contains(&n.id)) && !wins::let_banner() {
                    self.banner.asked(Instant::now());
                }
                // Pictures of people go when their messages do.
                let notes = &self.st.notes;
                self.st.icons.borrow_mut().retain(|k, _| k.strip_prefix(FACE).is_none_or(|p| notes.iter().any(|n| n.face.as_ref().is_some_and(|f| f.path == p))));
                let fresh: Vec<_> = self.st.notes.iter().filter(|n| new.contains(&n.id) && !self.st.cfg.alerts.muted.contains(&n.aumid)).cloned().collect();
                // The phone has stopped ringing.
                let notes = &self.st.notes;
                self.st.toast.take_if(|t| t.to == To::Phone && t.note.offer.call && !notes.iter().any(|n| n.id == t.note.id));
                for n in fresh.into_iter().rev() {
                    if n.offer.call && self.st.cfg.phone.on && smooth_core::phone::is(&n.aumid) {
                        self.phone_rings(&n);
                    }
                    self.toast(n);
                }
            }
        }
        self.banners();
        self.dirty |= topic::NOTES;
    }
    /// Badges are only looked for while somebody wants to see them.
    pub fn listen(&mut self) {
        let on = self.st.cfg.bar.badges && !self.run.trial && !self.run.hands_off;
        tray::listen(on);
        if on != self.numbers.is_some() {
            self.numbers = on.then(|| smooth_platform::badges::start(self.link.post(Msg::Numbers)));
        }
        if !on {
            self.st.badges.clear();
            self.st.progress.clear();
            self.st.numbers.clear();
        }
    }
    /// Ask Windows once whether it can read.
    fn can_read(&mut self) {
        if self.st.reads.is_none() {
            jobs::reads(&self.link);
        }
    }
    /// What we show needs no banner of Windows. While we may not read it, there is only the banner.
    pub fn banners(&self) {
        let off = self.st.cfg.hides_banners() && !self.st.notes_denied && !self.run.trial && !self.run.hands_off;
        if wins::NO_BANNERS.swap(off, Relaxed) && !off {
            wins::let_banner();
        }
    }
    /// Asked when there is something to tell, so nobody has to watch whether others see the screen.
    pub fn quiet(&self) -> bool {
        self.st.quiet() || self.st.cfg.alerts.quiet_shared && smooth_platform::privacy::shared()
    }
    /// Let the pill say something.
    pub fn toast(&mut self, n: notify::Note) {
        // The same thing said twice: by a program and by the phone, or as a balloon that Windows
        // turns into a notification.
        let text = format!("{}\n{}", n.title, n.body);
        let again = self.said.0 == text && self.said.1.elapsed() < Duration::from_secs(4);
        self.said = (text, Instant::now());
        if again || self.told_by_shot(&n.aumid) {
            return;
        }
        // The agents of T3 Code are told about by `agents`, which knows the thread.
        if self.st.cfg.alerts.agents != Agents::Off && self.st.t3().is_some_and(|a| a.id == self.st.sender(&n)) {
            return;
        }
        if self.st.cfg.alerts.codes {
            if let Some(d) = smooth_core::codes::find(&format!("{}\n{}", n.title, n.body)) {
                let from = if n.title.is_empty() { n.app.clone() } else { n.title.clone() };
                // What is on the phone stays there.
                if !self.st.cfg.phone.on || !smooth_core::phone::is(&n.aumid) {
                    self.keep(StashKind::Code { code: d.clone(), from: from.clone() });
                }
                return self.code(d, from);
            }
        }
        if self.st.cfg.alerts.in_pill && !self.quiet() {
            let t = match self.st.cfg.phone.on && smooth_core::phone::is(&n.aumid) {
                true => self.phone_toast(n),
                false => Some(Toast::new(n, self.st.cfg.alerts.seconds as u64)),
            };
            let Some(t) = t else { return };
            // Nothing takes the place of somebody who is calling.
            if self.st.toast.as_ref().is_some_and(|t| t.to == To::Phone && t.note.offer.call && t.until > Instant::now()) {
                return;
            }
            self.st.toast = Some(t);
            self.dirty |= topic::NOTES;
        }
    }
    /// The pill offers it for a while.
    pub fn code(&mut self, digits: String, from: String) {
        self.st.code = Some(Code { digits, from, copied: false, until: Instant::now() + CODE });
        self.dirty |= topic::PILL;
    }
    /// A message of our own.
    pub fn say(&mut self, title: &str, body: &str) {
        let n = notify::Note { id: 0, app: smooth_core::APP.into(), aumid: String::new(), title: title.into(), body: body.into(), at: util::now(), face: None, ..Default::default() };
        self.st.toast = Some(Toast::new(n, self.st.cfg.alerts.seconds as u64));
        crate::uia::announce(self, &format!("{title} {body}"));
        self.dirty |= topic::NOTES;
    }
    /// Whether the tray icons are shown in a panel, which has the keyboard. On the bar they leave it where it is.
    fn tray_in_panel(&self) -> bool {
        self.panel() == Some(&What::Quick(Quick::Main))
    }
    /// A tray app can only take focus for its menu if the foreground app grants it. Until the menu is gone the bar stays
    /// below it.
    pub fn begin_tray_menu(&mut self, input: isize, window: isize, pid: u32) {
        if pid == 0 || self.run.hands_off {
            return;
        }
        let panel = self.tray_in_panel();
        if panel && wins::foreground() != input {
            win::focus(input);
        }
        self.tray_menu = Some(TrayMenu { window, pid, input, focus: MenuFocus::Waiting });
        // On the bar nothing waits to be closed, so a slow program may take its time.
        self.later(Tick::TrayMenu, if panel { 500 } else { 3000 });
    }

    pub fn resume_tray_input(&mut self, input: isize) {
        if !self.run.hands_off && self.tray_in_panel() && self.tray_menu.as_ref().is_some_and(|menu| menu.input == input) && wins::foreground() != input {
            win::focus(input);
        }
    }

    /// Is the menu of a tray icon open, or about to be? The bar does not leave from under it.
    fn in_tray_menu(&self) -> bool {
        self.tray_menu.as_ref().is_some_and(|m| matches!(m.focus, MenuFocus::Waiting) || wins::menu_of(m.pid, |h| self.st.wins.iter().any(|w| w.hwnd == h)))
    }
    fn clear_tray_menu(&mut self) {
        self.tray_menu = None;
        self.cancel(Tick::TrayMenu);
    }

    fn tray_foreground(&mut self, settled: bool) {
        let Some(menu) = &mut self.tray_menu else { return };
        let front = wins::foreground();
        let foreground = if front == menu.input {
            Foreground::Panel
        } else if wins::pid(util::hwnd(front)) == menu.pid {
            Foreground::Owner
        } else {
            Foreground::Elsewhere
        };
        match menu.focus.change(foreground, settled, wins::exists(menu.window)) {
            tray_menu::Action::KeepWaiting => {}
            tray_menu::Action::TrackOwner => {
                menu.focus = MenuFocus::App;
                self.cancel(Tick::TrayMenu);
            }
            tray_menu::Action::WaitForExit => self.later(Tick::TrayMenu, 120),
            tray_menu::Action::Clear => self.clear_tray_menu(),
            tray_menu::Action::Close => self.close(false),
            tray_menu::Action::Restore => {
                let input = menu.input;
                self.clear_tray_menu();
                if self.tray_in_panel() {
                    win::focus(input);
                }
            }
        }
    }

    fn tray(&mut self, e: tray::Event) {
        match e {
            tray::Event::Icons(v) => {
                let mut icons = self.st.icons.borrow_mut();
                icons.retain(|k, _| !k.starts_with("tray:"));
                for (i, t) in v.iter().enumerate() {
                    let b = t.image.as_ref().map(|p| Bitmap::new(p.w, p.h, p.bgra.clone()));
                    icons.insert(format!("tray:{i}"), b);
                }
                drop(icons);
                self.st.tray = v;
                self.dirty |= topic::TRAY;
            }
            tray::Event::Badges(all) => {
                self.st.badges = all.into_iter().map(|(w, p)| (w, Bitmap::new(p.w, p.h, p.bgra.clone()))).collect();
                self.dirty |= topic::APPS;
            }
            tray::Event::Progress(all) => {
                self.st.progress = all;
                self.dirty |= topic::APPS;
            }
            tray::Event::Balloon { hwnd, title, body } => {
                let exe = self.st.tray.iter().find(|i| i.hwnd == hwnd).and_then(|i| util::process_path(tray::owner_pid(i))).unwrap_or_default();
                let id = self.st.apps.iter().find(|a| a.target.eq_ignore_ascii_case(&exe)).map_or(exe, |a| a.id.clone());
                if !self.st.cfg.alerts.muted.contains(&id) {
                    let app = self.st.app_name(&id);
                    self.toast(notify::Note { id: 0, app, aumid: id, title, body, at: util::now(), face: None, ..Default::default() });
                }
            }
        }
    }
    /// Say when a limit is nearly used up, and when it is back.
    fn limits(&mut self) {
        let now = util::now();
        let seats = usage::seats(&self.st.cfg.ai, &self.st.accounts);
        let mut news = vec![];
        for (p, seat) in self.st.accounts.iter().zip(seats) {
            for w in &p.windows {
                let is = w.current(now);
                let was = self.used_up.insert((p.id.clone(), w.label.clone(), w.length), is.used);
                if let Some(t) = was.and_then(|was| usage::turn(was, is.used)).filter(|_| seat != Seat::Hidden) {
                    news.push((p.name.clone(), t, is));
                }
            }
        }
        if self.st.cfg.ai.warn && !self.quiet() {
            for (name, t, w) in news {
                let what = crate::views::widgets::window_name(&w);
                let limit = |used| crate::views::bar::limit(&self.st.cfg.ai, used);
                match t {
                    Turn::NearlyOut if w.resets_at > now => self.say(
                        &format!("{name}: {}", tr("limit nearly used up")),
                        &format!("{what}: {}, {}", limit(w.used), tr("resets in {}").replace("{}", &smooth_core::i18n::span(w.resets_at - now))),
                    ),
                    Turn::NearlyOut => self.say(&format!("{name}: {}", tr("limit nearly used up")), &format!("{what}: {}", limit(w.used))),
                    Turn::Fresh => self.say(&format!("{name}: {}", tr("limit is back")), &what),
                }
            }
        }
    }
    /// Agents have moved on. What matters most is told, unless the user is looking at T3 Code anyway.
    fn agents(&mut self, now: Option<Vec<Agent>>) {
        let was = std::mem::replace(&mut self.st.agents, now);
        self.dirty |= topic::APPS | topic::PILL;
        let (Some(was), Some(now)) = (was, &self.st.agents) else { return };
        let mut news = smooth_core::agents::news(&was, now);
        news.retain(|a| a.phase.wanted(self.st.cfg.alerts.agents));
        let Some(a) = news.into_iter().max_by_key(|a| (a.phase.waits(), a.phase == Phase::Failed)).cloned() else { return };
        let app = self.st.t3().map_or(String::new(), |a| a.id.clone());
        let looking = !app.is_empty() && self.st.owner.get(&self.st.active) == Some(&app);
        if looking || self.quiet() {
            return;
        }
        let body = [crate::views::bar::doing(a.phase), a.project.as_str()].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" · ");
        self.say(&a.title, &body);
        if let Some(t) = &mut self.st.toast {
            (t.note.app, t.note.aumid, t.to) = ("T3 Code".into(), app, To::Thread(a.id));
        }
    }
    // New versions.

    /// The first moments of this copy. If it is an update, or one that had to be taken back, that is worth a word.
    fn arrived(&mut self) {
        let kept = file("timer.json");
        if kept.exists() {
            let t: KeptTimer = store::load(&kept);
            let _ = std::fs::remove_file(kept);
            if let Some(ms) = t.now(util::now()) {
                let left = Duration::from_millis(ms as u64);
                self.st.timer = Some(Timer { total: t.total, ends: Instant::now() + left, paused: t.paused.then_some(left), focus: t.focus });
            }
        }
        let was = self.memory.clone();
        let own = Version::own();
        let news = self.memory.begin(own);
        if self.memory != was {
            crate::install::refresh();
            let _ = store::save(&crate::update::memory_file(), &self.memory);
        }
        // By then the old copy has seen that this one is well.
        self.after(Tick::Clean, 40_000);
        let own = own.to_string();
        match news {
            Some(News::Updated) => self.say_update(&tr("Gumdrop was updated to {}").replace("{}", &own), tr("Click to see what's new.")),
            Some(News::Failed(v)) => self.say_update(&tr("Gumdrop {} could not start").replace("{}", &v), &tr("Version {} was restored.").replace("{}", &own)),
            None => {}
        }
    }
    /// A word about a version; a click on it shows more.
    /// A download is there. It waits for a moment, to be opened or dragged away.
    fn downloaded(&mut self, d: smooth_core::downloads::Download) {
        let Some(file) = d.file.filter(|_| self.st.cfg.alerts.finished && !self.quiet()) else { return };
        self.say(&d.name, if smooth_core::downloads::is_program(&file) { "Download complete. Click to show in folder." } else { "Download complete. Click to open." });
        if let Some(t) = &mut self.st.toast {
            t.note.app = "Downloads".into();
            t.to = To::File(file);
            t.until += Duration::from_secs(9);
            t.all += Duration::from_secs(9);
        }
    }
    fn say_update(&mut self, title: &str, body: &str) {
        self.say(title, body);
        if let Some(t) = &mut self.st.toast {
            t.to = To::Update;
            t.until += Duration::from_secs(6);
            t.all += Duration::from_secs(6);
        }
    }
    pub fn look_for_update(&mut self) {
        if crate::update::possible() && !self.st.update.busy() {
            self.st.update.stage = Stage::Looking;
            self.dirty |= topic::UPDATE;
            crate::update::look(&self.link);
        }
    }
    fn newest(&mut self, a: Answer) {
        let u = &mut self.st.update;
        if u.busy() {
            return;
        }
        let asked = u.stage == Stage::Looking;
        u.stage = Stage::Rest;
        match a {
            Answer::Newest(r) => (u.release, u.looked) = (Some(r), Some(util::local_now())),
            Answer::Nothing => u.looked = Some(util::local_now()),
            Answer::Silence => {
                if asked {
                    u.stage = Stage::Failed(tr("GitHub is not responding").into());
                }
            }
        }
        self.dirty |= topic::UPDATE;
        if let Some(v) = self.st.update.newer().map(|r| r.version) {
            if self.memory.tell(v) {
                let _ = store::save(&crate::update::memory_file(), &self.memory);
            }
        }
    }
    /// A timer goes on in the next copy.
    fn keep_timer(&self) {
        if let Some(t) = &self.st.timer {
            let t = KeptTimer { total: t.total, left: t.left().as_millis() as i64, at: util::now(), paused: t.paused.is_some(), focus: t.focus };
            let _ = store::save(&file("timer.json"), &t);
        }
    }

    fn timer_done(&mut self) {
        let Some(t) = self.st.timer.take() else { return };
        unsafe {
            let _ = windows::Win32::System::Diagnostics::Debug::MessageBeep(MB_ICONASTERISK);
        }
        let len = smooth_core::i18n::exact(t.total);
        self.say(if t.focus { tr("Focus session complete") } else { tr("Time is up") }, &len);
        self.dirty |= topic::TIMER;
    }

    // Settings and files.

    /// Change the settings and do whatever follows from the change.
    pub fn set(&mut self, f: impl FnOnce(&mut Config)) {
        let was = self.st.cfg.clone();
        f(&mut self.st.cfg);
        self.st.cfg.repair();
        let now = self.st.cfg.clone();
        if was == now {
            return;
        }
        self.unsaved.config = true;
        self.after(Tick::Save, 400);
        self.banners();
        self.listen();
        if was.look != now.look || was.general.language != now.general.language {
            if was.look.font != now.look.font {
                self.gfx.shared.set_family(&now.look.font);
            }
            self.look();
            self.show_ink();
            if was.look.glass != now.look.glass {
                self.wallpaper();
            }
            if self.pulling() {
                // The colours follow at once. What is painted by hand waits until the slider is let go.
                self.screens.iter().for_each(|s| drop(s.tone(&self.st)));
                self.dirty |= if was.look.colors == now.look.colors && was.look.accent == now.look.accent { topic::VIEW } else { topic::ALL };
            } else {
                self.after(Tick::Restyle, 25);
            }
        }
        if was.general.size != now.general.size || was.bar.edge != now.bar.edge || was.bar.all_screens != now.bar.all_screens {
            let open = self.shown.panel.clone();
            self.start_over();
            // Stay in the settings while trying things out.
            if let Some(p) = open {
                self.open(p.what, Some(p.monitor), None);
            }
        }
        // A bubble went to another edge: it glides there. Windows make room for it when somebody is done with that.
        if was.bar.edge == now.bar.edge && was.bar.edges() != now.bar.edges() {
            self.after(Tick::Reserve, 350);
        }
        let g = |c: &Config| {
            let g = &c.general;
            (g.replace_taskbar, g.win_key, g.alt_tab, g.media_keys, g.clips_key && c.feeds.clipboard, c.home.notifications, c.bar.reserve_space, c.bar.hide)
        };
        if g(&was) != g(&now) {
            self.take_over();
            self.look_around();
        }
        if !now.alerts.shots || !now.feeds.clipboard {
            self.drop_shot();
        }
        if was.look.picture != now.look.picture {
            self.picture_changed();
        }
        if was.bar.calls != now.bar.calls {
            self.calls();
        }
        if (was.tools.keys, was.tools.hide_key, was.general.desk_menu, was.phone.on) != (now.tools.keys, now.tools.hide_key, now.general.desk_menu, now.phone.on) {
            self.take_over();
        }
        if was.weather.town != now.weather.town {
            self.st.weather = None;
            self.st.map = Map::default();
            self.st.towns.clear();
            self.later(Tick::Weather, 0);
        }
        if was.feeds.calendars != now.feeds.calendars {
            self.st.events.clear();
            self.st.calendars.retain(|u, _| now.feeds.calendars.contains(u));
            self.later(Tick::Calendars, 0);
        }
        if now.reads_notifications() != self.to.notes.is_some() {
            self.to.notes = now.reads_notifications().then(|| notify::start(self.link.post(Msg::Notes)));
            self.st.notes.clear();
            self.st.notes_denied = false;
        }
        if was.alerts.agents != now.alerts.agents {
            self.after(Tick::Agents, 0);
        }
        if was.ai != now.ai {
            self.after(Tick::Limits, 0);
        }
        if was.mail != now.mail {
            self.mail_changed();
        }
        if was.phone.on != now.phone.on {
            self.phone_start();
        }
        if was.phone.quiet != now.phone.quiet && self.phone.is_some() {
            smooth_platform::phone::hush(now.phone.quiet);
        }
        if was.phone != now.phone {
            self.dirty |= topic::PHONE;
        }
        if was.feeds.github != now.feeds.github {
            self.st.github.clear();
            self.later(Tick::Github, 0);
        }
        if was.bar.pins != now.bar.pins || was.bar.hidden_apps != now.bar.hidden_apps {
            self.windows();
        }
        if was.bar.pins != now.bar.pins || was.bar.start_pins != now.bar.start_pins {
            crate::search::pins_changed(&mut self.st);
        }
        if (was.bar.order != now.bar.order || was.bar.disk != now.bar.disk) && now.bar.order.contains(&Island::Disk) {
            self.later(Tick::Stats, 0);
        }
        if was.bar.icons != now.bar.icons || was.bar.magnify != now.bar.magnify || was.bar.magnify_bar != now.bar.magnify_bar || was.bar.icon_size != now.bar.icon_size || was.bar.wave != now.bar.wave {
            self.after(Tick::Restyle, 0);
        }
        if was.tools.hide_key && !now.tools.hide_key && self.st.tucked {
            // Nobody could bring it back.
            self.tuck();
        }
        self.dirty = topic::ALL;
    }

    pub fn save(&mut self) {
        if self.waiting(Tick::Notes) {
            self.save_note();
        }
        let u = std::mem::take(&mut self.unsaved);
        let st = &self.st;
        let mut ok = true;
        if u.config {
            ok &= st.cfg.save(&file("config.toml")).is_ok();
        }
        if u.todos {
            ok &= store::save(&file("todos.json"), &st.todos).is_ok();
        }
        if u.own {
            ok &= store::save(&file("events.json"), &st.own).is_ok();
        }
        if u.stash {
            ok &= store::save(&file("stash.json"), &st.stash).is_ok();
        }
        if u.screen {
            ok &= store::save(&file("screen.json"), &st.screen).is_ok();
        }
        if !ok {
            // The disk may be full or busy; what is not written yet is not forgotten.
            self.unsaved = u;
            self.later(Tick::Save, 30_000);
        }
    }

    pub fn quit(&mut self) {
        self.quit = true;
    }
    fn leave(&mut self) {
        self.hang_up();
        wins::let_banner();
        self.screen_time();
        self.save();
        audio::stop_listening();
        if self.worn.take().is_some() {
            smooth_platform::mouse::stop();
            smooth_platform::cursors::wear(None);
            std::thread::sleep(Duration::from_millis(15));
            smooth_platform::cursors::restore();
        }
        smooth_platform::desk::stop();
        self.phone_stop();
        keys::stop();
        tray::stop();
        self.screens.clear();
        if !self.run.trial {
            taskbar::give_back(Duration::from_secs(2));
        }
    }

    // For the parts of the program that live in other files.

    pub fn link_host(&self) -> isize {
        self.host
    }
    /// Whose keyboard it was before a panel took it, or 0.
    pub fn before(&self) -> isize {
        self.before
    }
}

/// Whether Smooth should step aside for a game.
/// While already stepped aside, keep hands off as long as a native Windows shell overlay (Start
/// menu, Search, Task View) holds foreground focus so a second `Win` press closes the native menu
/// instead of opening Smooth's bar and Start menu underneath it.
fn step_aside_game(enabled: bool, was_game: bool, covered: bool, front_is_game: bool, front_is_shell_overlay: bool) -> bool {
    enabled && (covered && front_is_game || was_game && front_is_shell_overlay)
}

/// What Windows wants of a thread before it shows anything.
pub fn prepare() -> Result<windows::System::DispatcherQueueController> {
    unsafe { RoInitialize(RO_INIT_SINGLETHREADED)? };
    let queue = unsafe { CreateDispatcherQueueController(DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA })? };
    // For dragging things onto the bar.
    unsafe { windows::Win32::System::Ole::OleInitialize(None)? };
    Ok(queue)
}
/// Start the interface and stay in it until the end.
pub fn start(run: Run) -> Result<()> {
    // Animations need it for as long as the thread runs.
    let _queue = prepare()?;
    App::new(run)?.main_loop();
    Ok(())
}

fn active_levels(listening: bool, playing: bool, incoming: [f32; os::audio::BANDS]) -> Option<[f32; os::audio::BANDS]> {
    (listening && playing).then_some(incoming)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn step_aside_survives_native_start_menu_until_focus_leaves() {
        // Enter game mode when a fullscreen game covers a screen.
        assert!(step_aside_game(true, false, true, true, false));
        // Native Start opens over a borderless fullscreen game (still covered) -> stay stepped aside.
        assert!(step_aside_game(true, true, true, false, true));
        // Native Start opens after an exclusive fullscreen game minimizes (not covered) -> stay stepped aside.
        assert!(step_aside_game(true, true, false, false, true));
        // Focus leaves native Start for the desktop or a regular app -> exit game mode.
        assert!(!step_aside_game(true, true, false, false, false));
        assert!(!step_aside_game(true, true, true, false, false));
        // Native Start opened outside a game (or over a non-game fullscreen video) -> never enter game mode.
        assert!(!step_aside_game(true, false, false, false, true));
        assert!(!step_aside_game(true, false, true, false, true));
        // Disabling the setting exits game mode immediately even while native Start is open.
        assert!(!step_aside_game(false, true, true, true, false));
        assert!(!step_aside_game(false, true, true, false, true));
    }
    #[test]
    fn stale_levels_after_pause_are_ignored() {
        let live = [0.7, 0.5, 0.9, 0.4, 0.6];
        assert_eq!(active_levels(true, true, live), Some(live));
        assert_eq!(active_levels(false, false, live), None);
        assert_eq!(active_levels(true, false, live), None);
        assert_eq!(active_levels(false, true, live), None);
    }
    fn bat(percent: u8, charging: bool, plugged: bool, saver: bool, minutes: Option<u32>) -> power::Battery {
        power::Battery { percent, charging, plugged, saver, minutes }
    }

    #[test]
    fn power_source_changed_tracks_ac_saver_and_presence() {
        let dc = Some(bat(80, false, false, false, Some(240)));
        let ac = Some(bat(80, false, true, false, Some(240)));
        assert!(power_source_changed(dc, ac));
        assert!(power_source_changed(ac, dc));

        let dc_saver = Some(bat(80, false, false, true, Some(240)));
        assert!(power_source_changed(dc, dc_saver));
        assert!(power_source_changed(dc_saver, dc));

        assert!(power_source_changed(None, dc));
        assert!(power_source_changed(dc, None));
    }

    #[test]
    fn power_source_changed_ignores_level_charging_or_none() {
        let base = Some(bat(80, false, false, false, Some(240)));
        assert!(!power_source_changed(base, Some(bat(79, false, false, false, Some(240)))));
        assert!(!power_source_changed(base, Some(bat(80, false, false, false, Some(230)))));
        assert!(!power_source_changed(base, Some(bat(80, true, false, false, Some(240)))));
        assert!(!power_source_changed(base, Some(bat(81, true, false, false, None))));
        assert!(!power_source_changed(None, None));
    }
}
