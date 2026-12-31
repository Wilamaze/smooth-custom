//! Everything the interface can show, and everything it can ask for.
use crate::ui::Badge;
use smooth_compose::Bitmap;
use smooth_core::agents::{Agent, Phase};
use smooth_core::color::{Color, Palette};
use smooth_core::config::{Agents, AppsOn, Colors, Config, Design, Island, Part, Tile};
use smooth_core::date::{minutes, Date};
use smooth_core::edit::TextBox;
use smooth_core::feeds::{Town, Weather};
use smooth_core::ics::Event;
use smooth_core::map;
use smooth_core::notes::Note;
use smooth_core::spaces::{Space, Tiling};
use smooth_core::release::{Release, Version};
use smooth_core::stash::{Sort, Stash};
use smooth_core::store::{OwnEvent, ScreenTime, Todo};
use smooth_core::tasks::{extra, Extra, Task};
use smooth_core::usage::Plan;
use smooth_platform as os;
use smooth_platform::image::Pixels;
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Something that can be shown in a piece of glass.
#[derive(Clone, Debug, PartialEq)]
pub enum What {
    Island(Island),
    Home,
    Start,
    /// Only a field, and what is found, in the middle of the screen.
    Search,
    /// The month and what is planned, by the clock.
    Calendar,
    Code,
    /// What was copied, to choose from.
    Clips,
    /// The screenshot that was just taken.
    Shot,
    /// A new version, and what is new in it.
    Update,
    Switcher,
    Quick(Quick),
    Widget(Island),
    Weather,
    /// The weather around the town.
    Map,
    Calc,
    Notes,
    Spaces,
    /// What is playing, large.
    /// The windows of one app.
    Windows(String),
    /// What plays, with its buttons, next to the pill.
    Player,
    /// The newest things in a folder on the bar.
    Files(String),
    /// One of them, taken from there by the pointer.
    Carried(isize),
    Menu(Menu),
    Tip(String),
    /// The song and everything else that can be heard.
    Music,
    /// What somebody has sent, at the corner of the screen.
    Note,
    Settings(Page),
    Welcome(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quick {
    Main,
    Tray,
    Wifi,
    Bluetooth,
    Sound,
    Power,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Menu {
    App(String),
    /// What is needed less often.
    More(String),
    StartApp(String),
    /// The folders an app can go to.
    AddTo(String),
    Folder(usize),
    /// Asks first: many uninstallers do not.
    Uninstall(String),
    File(String),
    Bar,
    /// An empty part of the desktop: everything, or how icons are shown or sorted.
    Desk(Option<DeskPage>),
    Power,
    /// The languages to choose from.
    Language,
    /// The panels that can look different.
    Part,
    Stash(u64),
    Mail(u32),
    /// A program that may have nothing but its icon in the notification area.
    Tray(Option<u32>, String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeskPage {
    View,
    Sort,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    General,
    Look,
    Bar,
    /// The apps and what else is on it.
    Items,
    /// Start and the home panel.
    Home,
    Alerts,
    Keys,
    Ai,
    Feeds,
    Mail,
    Phone,
    Privacy,
    /// What each version brought.
    Story,
    About,
}
impl Page {
    /// With which ones a new group begins in the list.
    pub const GROUPS: [Page; 3] = [Page::Bar, Page::Alerts, Page::Privacy];
    pub const ALL: [Page; 14] = [Page::General, Page::Look, Page::Bar, Page::Items, Page::Home, Page::Alerts, Page::Keys, Page::Feeds, Page::Mail, Page::Phone, Page::Ai, Page::Privacy, Page::Story, Page::About];
}

impl Field {
    /// What is typed here is not shown, copied or read out.
    pub fn secret(self) -> bool {
        matches!(self, Field::WifiPassword | Field::MailPassword)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Stash,
    Todo,
    Notes,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Field {
    Search,
    Todo,
    Agenda,
    Timer,
    WifiPassword,
    /// The account whose mail is shown, its password, and an answer that is being written.
    MailAddress,
    /// What goes below an answer.
    MailSign,
    MailPassword,
    Reply,
    MailFind,
    /// An answer to somebody on the phone, and a number to call.
    PhoneReply,
    PhoneFind,
    Town,
    Github,
    Calendar,
    /// A file or address with limits.
    Limits,
    Name,
    Font,
    /// The keys that mute in Discord.
    CallKeys,
    /// A colour as numbers.
    Hex,
    /// What a theme of one's own is called.
    Theme,
    /// The code of a look from somebody else.
    Look,
    Filter,
    /// The search in what was copied.
    Clips,
    /// The search in the settings.
    Settings,
    /// The name of the open folder.
    Folder,
    Calc,
    /// The search in the notes, a new notebook, and the line that is being written.
    NoteFind,
    Book,
    Line,
    /// The name of a new space.
    Space,
    /// The address of a website.
    Site,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Slide {
    Volume,
    Brightness(isize),
    App(String),
    Seek,
    Tint,
    /// How bright the colour is that the wheel is for.
    Bright,
    Cards,
    Round,
    IconSize,
    PointerSize,
    /// How large icons get under the pointer.
    /// The time on the weather map.
    Hour,
    /// How much of the picture behind the panels shows.
    Picture,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Session {
    Lock,
    Sleep,
    Hibernate,
    SignOut,
    Restart,
    ShutDown,
}

/// A change to the settings.
pub type Change = Rc<dyn Fn(&mut Config)>;

/// Which programs of Claude tell its limits. Claude Code has to be connected; the app is read as well then.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Claude {
    Off,
    App,
    Code,
}

/// What happens when something is clicked.
#[derive(Clone)]
pub enum Act {
    None,
    Open(What),
    Toggle(What),
    Close,
    App(String),
    Windows(String),
    Launch(String),
    Admin(String),
    NewWindow(String),
    Pin(String),
    Unpin(String),
    /// Choose a folder for the bar; a line between two apps; and what is in the Recycle Bin goes.
    FolderPin,
    LinePin,
    SpacePin,
    /// Whether the apps are in groups.
    Group,
    BinEmpty,
    /// Open a folder in Start, or go back to all of them.
    Folder(Option<usize>),
    /// A new folder, perhaps with an app in it.
    FolderNew(Option<String>),
    FolderPut(usize, String, bool),
    FolderPick,
    FolderRename(usize),
    FolderDelete(usize),
    /// Keep an app out of the list of all apps.
    AppHidden(String, bool),
    HiddenOpen,
    /// Scroll to the apps with this letter.
    Letter(usize),
    Uninstall(String),
    HideApp(String),
    ChooseIcon(String),
    ResetIcon(String),
    CloseApp(String),
    EndTask(String),
    EndProcess(u32),
    Window(isize),
    ShowDesktop,
    CloseWindow(isize),
    Media(os::media::Cmd),
    /// To where something plays, down to the tab: 0 is what is shown large, then come the others.
    GoTo(usize),
    Timer(i64),
    Focus,
    TimerPause,
    TimerStop,
    Tab(Tab),
    /// Copy it and put it where the user was writing.
    Paste(u64),
    StashCopy(u64),
    StashPin(u64),
    StashDelete(u64),
    StashClear,
    Sort(Sort),
    /// Draw on a picture.
    Edit(String),
    /// Copy the text in a picture.
    Words(String),
    TodoDone(usize),
    TodoDelete(usize),
    NoteOpen(u32),
    /// Show a thread of T3 Code.
    Agent(String),
    NoteDismiss(u32),
    NotesClear,
    CopyCode,
    Day(Date),
    /// Show the lists in the home panel, or only their names.
    /// The music large, or small again.
    BigMusic,
    Lists,
    EventDelete(usize),
    Field(Field),
    Submit(Field),
    Slide(Slide),
    Result(usize),
    Session(Session),
    Wifi(bool),
    RefreshWifi,
    Airplane(bool),
    Hotspot(bool),
    /// Connect the one called so, or let it go.
    Vpn(String, bool),
    Bluetooth(bool),
    Connect(String, bool),
    Disconnect,
    Output(String),
    Mixer,
    Mute,
    MuteApp(String, bool),
    Mode(os::power::Mode),
    Plan(u128),
    Tray(usize),
    TrayMenu(usize),
    Wallpaper(String),
    ScreenDay(i64),
    Url(String),
    Reveal(String),
    Copy(String),
    Town(Town),
    /// The page with the looks is about this one.
    Part(Option<Part>),
    /// Choose a picture to put behind the panels.
    Picture,
    Calc(char),
    CalcUse(usize),
    NoteNew,
    NoteShow(Option<String>),
    NoteLine(usize),
    NoteTick(usize),
    NoteKind(smooth_core::notes::Kind),
    NoteDelete,
    NoteShift,
    NotesFolder,
    Book(Option<String>),
    SpaceOpen(usize),
    SpaceDelete(usize),
    SpaceQuiet(usize),
    /// Start something with these words behind it.
    Jump(String, String),
    /// Open a file with an app.
    Document(String, String),
    Tile,
    /// All windows and desktops, as Windows shows them.
    TaskView,
    /// Closer or further away.
    MapZoom(isize),
    MapPlay,
    /// Another day of the forecast.
    SkyDay(usize),
    /// The same in the panel for the weather, and a day of the calendar in that of the clock.
    SkyOf(usize),
    PlanOf(smooth_core::date::Date),
    /// Bring the program of the call forward.
    CallOpen,
    CallMic,
    /// Everything one hears from it, on or off.
    CallSound,
    CallLeave,
    /// Another microphone.
    /// All the notifications in the home panel, or only the last ones.
    AllNotes,
    /// Another page of the small buttons; choosing which there are; one more or one less.
    TilePage(usize),
    Choosing,
    TilePin(Tile),
    /// The websites of a space; `None` goes back to all spaces.
    Sites(Option<usize>),
    SiteDelete(usize),
    /// Take hold of the map.
    MapGrab,
    /// Back to the town.
    MapHome,
    /// Ask for the map again.
    MapAgain,
    Set(Change),
    Autostart(bool),
    Claude(Claude),
    /// Ask for a new version now.
    LookForUpdate,
    Update,
    ColorPicker,
    /// The colour wheel, and what it is for; back to the colour of the style; one from the screen.
    Wheel,
    Ink(Ink),
    /// Colours to begin with, one's own, and what they are made with.
    Preset(usize),
    Theme(usize),
    ThemeDelete(usize),
    Mix(Option<Mix>),
    MixNew,
    Accent(&'static str),
    /// Back to the one that comes with the colours.
    AccentWith,
    /// Change something about the look that goes with the colours.
    Dress(fn(&mut Colors)),
    Finer,
    PointerMore,
    Moment(smooth_core::config::Moment),
    /// Choose an effect and show it.
    Effect(smooth_core::config::Burst),
    /// The settings as a file, from one, and as they were at first.
    Export,
    Import,
    Usual,
    Awake,
    NightLight,
    /// Open one of the versions in the patch notes, or close it.
    Unfold(usize),
    /// Show an e-mail, or the list again.
    MailOpen(Option<u32>),
    MailSeen(u32, bool),
    MailStar(u32, bool),
    /// All of them are read.
    MailAll,
    /// Archive it, or delete it.
    MailAway(u32, bool),
    /// In the browser: one, or the inbox.
    MailBrowse(Option<u32>),
    MailReply(bool),
    /// See what is new, show older ones, and search all mail.
    MailLook,
    MailMore,
    MailFind,
    MailUnfind,
    /// Choose a part of the bar, and move it one step to the right or to the left.
    Piece(smooth_core::config::Island),
    /// Something on the desktop itself.
    Desk(smooth_platform::desk::Do),
    PieceStep(bool),
    PieceEdge(smooth_core::config::Edge),
    PieceSide(smooth_core::config::Side),
    PhoneTab(crate::phone::PhoneTab),
    /// Show a notification of the phone and write an answer, if it takes one.
    PhoneAnswer(Option<u32>),
    PhoneSend,
    /// Press this button of a notification.
    PhonePress(u32, usize),
    PhoneChat(Option<String>),
    /// Begin a new message: first to whom.
    PhoneNew,
    /// Write to somebody: the name, if there is one, and the number.
    PhoneSay(String, String),
    /// Find somebody in the panel.
    PhoneOpen(String),
    /// Take this number from now on.
    PhoneLine(String, String),
    PhoneStar(String),
    /// Read all contacts again.
    /// Look for what was typed in Phone Link, and forget everybody who was found there.
    PhoneAsk,
    PhoneForget,
    PhoneGo,
    PhoneCall(String, String),
    /// A button of the call that is there.
    PhoneHold(smooth_core::phone::Part),
    /// The small keypad of a call, and a key on it.
    PhoneKeys,
    PhoneKey(char),
    /// Dismiss all notifications of the phone.
    PhoneClear,
    PhoneMute(String),
    PhoneShow,
    PhoneLook,
    PhoneCheck,
    MailLeave,
    MailOut,
    /// To a page of the settings, and to the row there that is called so.
    Seek(Page, &'static str),
    /// The look as a code, one from somebody else, and back to one's own.
    LookCopy,
    LookBack,
    InkClear,
    InkPick,
    Quit,
    RestartExplorer,
}

#[derive(Clone, Debug, PartialEq)]
pub enum IconRef {
    Glyph(char),
    App(String),
    File(String),
}

#[derive(Clone)]
pub struct Hit {
    pub title: String,
    pub sub: String,
    pub icon: IconRef,
    pub act: Act,
    pub kind: &'static str,
    /// Further things to do: glyph, name, action.
    pub more: Vec<(char, &'static str, Act)>,
    pub score: i32,
}

#[derive(Clone, Debug)]
pub struct Timer {
    pub total: i64,
    pub ends: Instant,
    pub paused: Option<Duration>,
    pub focus: bool,
}
impl Timer {
    pub fn left(&self) -> Duration {
        self.paused.unwrap_or_else(|| self.ends.saturating_duration_since(Instant::now()))
    }
}

/// Something the pill says for a few seconds, or a corner of the screen.
#[derive(Clone, Debug)]
pub struct Toast {
    pub note: os::notify::Note,
    pub until: Instant,
    /// For how long in all, and what was left when somebody pointed at it: until the pointer is gone it stays.
    pub all: Duration,
    pub held: Option<Duration>,
    /// Where a click leads.
    pub to: To,
}
impl Toast {
    pub fn new(note: os::notify::Note, secs: u64) -> Toast {
        let all = Duration::from_secs(secs);
        Toast { note, until: Instant::now() + all, all, held: None, to: To::Sender }
    }
    /// How much of its time is left, from 1 to 0.
    pub fn left(&self) -> f32 {
        let left = self.held.unwrap_or_else(|| self.until.saturating_duration_since(Instant::now()));
        (left.as_secs_f32() / self.all.as_secs_f32().max(0.1)).clamp(0.0, 1.0)
    }
    /// Somebody points at it, or no longer does. It does not go from under the pointer, and stays for a moment after.
    pub fn hold(&mut self, on: bool) {
        let now = Instant::now();
        match self.held {
            None if on => {
                self.held = Some(self.until.saturating_duration_since(now));
                self.until = now + Duration::from_secs(86_400);
            }
            Some(left) if !on => {
                self.held = None;
                self.until = now + left.max(Duration::from_millis(1500));
            }
            _ => {}
        }
    }
}
#[derive(Clone, Debug, PartialEq)]
pub enum To {
    /// Whoever sent it.
    Sender,
    /// A thread of T3 Code.
    Thread(String),
    Update,
    /// Bring back what was open.
    Spaces,
    /// A file that has just come.
    File(String),
    /// An e-mail, or all of them.
    Mail(Option<u32>),
    /// A notification of the iPhone.
    Phone,
}

/// What a colour can be chosen for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mix {
    /// Only the accent.
    Accent,
    /// A theme that somebody has made, by its number.
    Theme(usize),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ink {
    Back,
    Fade,
    Accent,
    Text,
}

/// A call in Discord, as far as Windows knows: the program uses the microphone.
#[derive(Clone, Debug, PartialEq)]
pub struct Call {
    pub exe: String,
    pub since: Instant,
    /// Muted with Discord's own keys, if we have pressed them right.
    pub quiet: bool,
    /// How its own buttons stand, once they have been found.
    pub voice: Option<os::discord::Voice>,
    /// Somebody has hung up here.
    pub leaving: bool,
    /// We have muted what comes from Discord, or the microphone. Both are undone when the call is over.
    pub deaf: bool,
    pub muted: bool,
}

/// The weather map.
#[derive(Clone, Default)]
pub struct Map {
    pub view: Option<map::View>,
    /// The outlines, and what they were made for.
    pub base: Rc<map::Base>,
    pub drawn: Option<map::View>,
    /// The forecast by zoom, and when it came.
    pub known: HashMap<usize, Known>,
    /// Where somebody has moved it.
    pub middle: Option<(f64, f64)>,
    pub failed: bool,
    /// Hours from now.
    pub hour: f32,
    pub playing: bool,
}
impl Map {
    /// The forecast for what is looked at, or for a place not far from it.
    pub fn forecast(&self) -> Option<&Rc<map::Forecast>> {
        self.known.get(&self.view?.zoom).map(|k| &k.forecast)
    }
    /// The one there is belongs to just this piece of the world.
    pub fn fits(&self) -> bool {
        self.view.is_some_and(|v| self.known.get(&v.zoom).is_some_and(|k| k.view == v))
    }
}
#[derive(Clone)]
pub struct Known {
    pub when: Instant,
    pub view: map::View,
    pub forecast: Rc<map::Forecast>,
}

/// What is known about new versions.
#[derive(Clone, Debug, Default)]
pub struct Update {
    /// The newest one, which may be the one that is running.
    pub release: Option<Release>,
    pub stage: Stage,
    /// When GitHub answered last, in local time.
    pub looked: Option<i64>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Stage {
    #[default]
    Rest,
    Looking,
    Fetching(f32),
    /// In place; this copy is about to end.
    Ready,
    Failed(String),
}
impl Update {
    /// A version newer than this one.
    pub fn newer(&self) -> Option<&Release> {
        self.release.as_ref().filter(|r| r.version > Version::own())
    }
    pub fn busy(&self) -> bool {
        matches!(self.stage, Stage::Fetching(_) | Stage::Ready)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Code {
    pub digits: String,
    pub from: String,
    pub copied: bool,
    pub until: Instant,
}

/// A screenshot the pill has on offer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shot {
    pub id: u64,
    pub until: Instant,
    /// Its picture is still on the way there.
    pub away: bool,
}

/// What the pill is showing while closed; the first that applies.
#[derive(Clone, Debug, PartialEq)]
pub enum Pill {
    /// Agents that wait or work, when there is nothing else to tell.
    Agents,
    Volume,
    Toast,
    Shot,
    Code,
    Timer,
    Media,
    /// When it starts, and its title.
    Next(i64, String),
    Idle,
}

/// The newest things in a folder, and how many there are in all.
pub type Shelf = Option<(Vec<os::shelf::Entry>, usize)>;

pub struct State {
    pub cfg: Config,
    pub look: os::util::SystemLook,
    pub pal: Palette,
    /// Whether the setting, or Windows, asks for a dark look, and the accent for everything.
    pub dark: bool,
    pub accent_now: Color,
    /// Where a song is being pulled to; and what it was told, to see whether it did it.
    pub seeking: Option<f64>,
    pub sought: Option<(Instant, f64, String)>,
    /// The colour that the wheel is for, as hue, how strong and how bright, and the picture of the wheel.
    pub ink: Ink,
    /// What the colour wheel is open for.
    pub mix: Option<Mix>,
    /// The settings show the finer points of the look, too.
    pub finer: bool,
    /// All about the pointer is unfolded, and which moment the effects are chosen for.
    pub pointer_more: bool,
    pub moment: smooth_core::config::Moment,
    pub all_notes: bool,
    /// Asked once whether everything should be as it was at first.
    pub sure: bool,
    /// The row of the settings that somebody was brought to.
    pub led_to: Option<&'static str>,
    /// The part of the bar that was chosen in the settings.
    /// Where the desktop was clicked, and how it looked then.
    pub desk: Option<smooth_platform::desk::Click>,
    pub piece: Option<smooth_core::config::Island>,
    /// One that is being dragged in the picture of the screen, where the pointer is on that page, and where it would go.
    pub piece_at: Option<(smooth_core::config::Island, (f32, f32))>,
    pub piece_to: std::cell::Cell<Option<smooth_core::config::Place>>,
    /// The same, while the page for it is open.
    pub marked: Option<smooth_core::config::Island>,
    /// The day of the forecast that is shown.
    pub sky_day: usize,
    /// The panel that a bubble has grown into, and the edge of the screen that bubble is at. It shows the way back.
    pub grown: Option<(What, smooth_core::config::Edge)>,
    pub mail: crate::post::Mail,
    pub phone: crate::phone::Phone,
    pub awake: bool,
    /// Whether the night light of Windows is on, if it can be switched from here.
    pub night: Option<bool>,
    /// The versions that are open in the patch notes.
    pub unfolded: Vec<usize>,
    /// The look there was before one from somebody else was put on.
    pub look_before: Option<Box<smooth_core::config::Look>>,
    /// How it went with the code from somebody else, until something else happens. And whether one's own was just copied.
    pub look_said: Option<Result<(), &'static str>>,
    pub look_copied: bool,
    pub hsv: (f32, f32, f32),
    pub wheel: std::cell::OnceCell<Rc<Bitmap>>,
    /// A colour is being taken from the screen for this.
    pub pick_for: Option<Ink>,
    /// Taken from the wallpaper.
    pub accent: Color,
    /// Local time in seconds.
    pub now: i64,
    pub user: String,
    /// The picture that goes with the account in Windows.
    pub face: Option<Rc<Bitmap>>,

    pub apps: Vec<os::apps::App>,
    pub wins: Vec<os::wins::Win>,
    /// Window → app id.
    pub owner: HashMap<isize, String>,
    pub names: HashMap<String, String>,
    pub active: isize,
    pub attention: HashSet<isize>,
    pub tasks: Vec<Task>,
    pub order: Vec<String>,
    pub taskbar_pins: Vec<String>,
    /// The same pins as Windows keeps them.
    pub shortcuts: Vec<smooth_core::tasks::Shortcut>,
    /// What is in the Recycle Bin, while it is on the bar.
    pub bin: Option<os::shelf::Bin>,
    /// The folder that is being looked into, and what is in it: nothing yet, or `None` inside when it cannot be read.
    pub shelf: Option<(String, Option<Shelf>)>,
    /// What a file from elsewhere is held over on the bar.
    pub aim: Option<String>,
    /// The bar was taken away with a key.
    pub tucked: bool,
    pub icons: RefCell<HashMap<String, Option<Rc<Bitmap>>>>,
    pub wanted: RefCell<HashSet<String>>,

    pub track: Option<os::media::Track>,
    pub players: Vec<os::media::Player>,
    pub cover: Option<(Arc<Pixels>, Rc<Bitmap>, Option<Color>)>,
    pub levels: [f32; os::audio::BANDS],
    pub sound: os::audio::Sound,
    pub mixer: bool,
    pub net: os::net::Net,
    pub battery: Option<os::power::Battery>,
    pub screens: Vec<os::power::Screen>,
    pub mode: Option<os::power::Mode>,
    pub plans: Vec<os::power::Plan>,
    pub in_use: os::privacy::InUse,
    pub call: Option<Call>,
    pub downloads: Vec<smooth_core::downloads::Download>,
    /// The space whose websites are being looked at.
    pub sites: Option<usize>,

    pub stats: os::stats::Stats,
    pub cpu: VecDeque<f32>,
    pub traffic: VecDeque<(f32, f32)>,
    pub top: Vec<os::stats::Process>,

    pub notes: Vec<os::notify::Note>,
    pub notes_denied: bool,
    pub toast: Option<Toast>,
    /// The threads of T3 Code, once they are known.
    pub agents: Option<Vec<Agent>>,
    pub code: Option<Code>,
    pub shot: Option<Shot>,
    pub volume_until: Option<Instant>,
    /// The program that has been turned and how loud it is now, when it was not the whole computer.
    pub turned: Option<(String, f32)>,
    /// Players that say one can move their song, and then do not.
    pub stuck: Vec<String>,
    /// Since when we listen to who makes a sound, and a turn of the wheel that waits for the answer: app, steps, screen, place.
    pub heard: Instant,
    pub notch: Option<(String, i32, isize, smooth_core::Rect)>,
    /// The music in the home panel is the large one.
    pub big_music: bool,
    pub tray: Vec<os::tray::Icon>,

    pub weather: Option<Weather>,
    pub map: Map,
    pub towns: Vec<Town>,
    pub events: Vec<Event>,
    pub own: Vec<OwnEvent>,
    pub todos: Vec<Todo>,
    pub stash: Stash,
    /// The pictures programs put on their taskbar buttons, by window.
    pub badges: HashMap<isize, Rc<Bitmap>>,
    /// How far they are with something, by window.
    pub progress: HashMap<isize, os::tray::Progress>,
    /// What apps from the Store have to say, by their id in small letters.
    pub numbers: os::badges::Numbers,
    /// Can Windows read the words in a picture? Unknown until somebody looks at one.
    pub reads: Option<bool>,
    /// A panel is open next to the bar.
    pub crowded: bool,
    /// Can this computer write itself to the disk and switch off?
    pub hibernates: bool,
    /// What the app offers whose menu is open.
    pub jumps: Vec<smooth_core::jumps::Group>,
    pub screen: ScreenTime,
    pub accounts: Vec<Plan>,
    pub found: crate::jobs::Found,
    pub github: Vec<(Date, u8, u32)>,
    pub update: Update,
    pub wallpaper: Option<Rc<Bitmap>>,
    pub wallpapers: Vec<String>,
    /// What the user has put behind the panels.
    pub picture: Option<Rc<Bitmap>>,
    /// The design that is being drawn as a preview, whatever the settings say.
    pub trying: std::cell::Cell<Option<(Design, Option<Part>)>>,
    /// Which panel the page with the looks is about.
    /// What the look is being chosen for; `None` is everything.
    pub part: Option<Part>,
    /// Which of the pages with small buttons quick settings show, and whether somebody chooses them.
    pub tiles: usize,
    pub choosing: bool,
    /// The pointer goes along the letters of Start.
    pub sliding: bool,
    /// Sums and what they came to.
    pub tape: Vec<(String, String)>,
    pub notes_kept: Vec<Note>,
    /// The open one, and its line with the caret; 0 is the title.
    pub note: Option<String>,
    pub note_line: usize,
    /// The notebook that is shown; `None`: all of them.
    pub book: Option<String>,
    pub spaces: Vec<Space>,
    /// What was open when Smooth ran before.
    pub last: Option<Space>,
    pub tiling: Tiling,
    pub recent: Vec<(String, String)>,
    pub timer: Option<Timer>,

    // The interface itself.
    pub tab: Tab,
    pub day: Date,
    pub drafts: BTreeMap<Field, TextBox>,
    /// How large the user has made the settings.
    pub sheet_size: Option<(f32, f32)>,
    /// The open folder in Start, and whether apps are being chosen for it.
    pub folder: Option<usize>,
    pub picking: bool,
    pub hidden_open: bool,
    /// Which letter the list of apps has got to.
    pub letter: usize,
    /// An app on the pointer, and where on the page that is.
    pub lift: Option<(String, f32, f32)>,
    /// An open app that is pinned is being dragged, so there is a line it can go over.
    pub over_line: bool,
    /// So is an empty space, which can be seen as long as that takes.
    pub over_space: bool,
    /// What became of the calendars, by address.
    pub calendars: HashMap<String, crate::jobs::Fetched>,
    pub field: Option<Field>,
    pub results: Vec<Hit>,
    /// What the list of copied things shows, and which part of them.
    pub clips: Vec<u64>,
    pub sort: Sort,
    /// Which of them, in search, in that list and in the switcher.
    pub selected: usize,
    pub screen_day: i64,
    pub wifi_ask: Option<String>,
    pub switch: Vec<isize>,
    pub monitor: isize,
    /// The main one of the screens with a bar.
    pub main: isize,
    pub claude_ready: bool,
    pub autostart: bool,
}

impl What {
    /// Which kind of panel it is, for its look.
    pub fn part(&self) -> Part {
        match self {
            What::Island(_) | What::Tip(_) | What::Note => Part::Bar,
            What::Quick(_) => Part::Quick,
            What::Home | What::Calendar | What::Player | What::Music | What::Code | What::Shot | What::Update => Part::Home,
            What::Start | What::Search => Part::Start,
            What::Weather | What::Map => Part::Weather,
            What::Switcher => Part::Switcher,
            What::Clips | What::Calc | What::Notes | What::Spaces => Part::Tools,
            What::Widget(_) | What::Windows(_) | What::Files(_) | What::Carried(_) => Part::Widgets,
            What::Settings(_) | What::Welcome(_) | What::Menu(_) => Part::Settings,
        }
    }
}
impl State {
    pub fn open_note(&self) -> Option<&Note> {
        let id = self.note.as_ref()?;
        self.notes_kept.iter().find(|n| n.id == *id)
    }
    /// The names of the notebooks.
    pub fn books(&self) -> Vec<String> {
        let mut v: Vec<String> = self.notes_kept.iter().map(|n| n.book.clone()).chain(self.book.clone()).filter(|b| !b.is_empty()).collect();
        v.sort_by_key(|b| b.to_lowercase());
        v.dedup();
        v
    }
    pub fn design(&self, w: &What) -> Design {
        self.trying.get().map_or(self.cfg.look.of(w.part()), |t| t.0)
    }
    pub fn colors(&self, w: &What) -> &Colors {
        self.cfg.look.colors_of(self.trying.get().map_or(Some(w.part()), |t| t.1))
    }
    /// The colours of a panel.
    pub fn paint(&self, w: &What) -> Palette {
        self.palette(self.colors(w))
    }
    pub fn palette(&self, c: &Colors) -> Palette {
        c.on(self.dark, self.accent_now, self.cfg.look.tint)
    }
    /// A colour of what is being looked at in the settings, and whether somebody has chosen it.
    pub fn ink_color(&self, i: Ink) -> (Color, bool) {
        let (look, at) = (&self.cfg.look, self.part);
        let c = look.colors_of(at);
        let p = self.palette(c);
        let (own, or) = match i {
            Ink::Back => (&c.back, p.tint.0.alpha(1.0)),
            Ink::Fade => (&c.fade, p.tint.1.alpha(1.0)),
            Ink::Text => (&c.text, p.text),
            Ink::Accent if at.is_some() => (&c.accent, self.accent_now),
            Ink::Accent => (&look.accent, self.accent_now),
        };
        Color::parse(own).map_or((or, false), |c| (c, true))
    }
    /// How far a song is: where somebody is pulling it to, or where it plays.
    pub fn song_time(&self, t: &os::media::Track) -> f64 {
        self.seeking.unwrap_or_else(|| t.now())
    }
    pub fn new(cfg: Config, look: os::util::SystemLook) -> State {
        let accent = smooth_core::color::rgb(0x7aa2f7);
        let now = os::util::local_now();
        State {
            pal: cfg.look.colors.on(true, accent, cfg.look.tint),
            dark: true,
            accent_now: accent,
            seeking: None,
            sought: None,
            ink: Ink::Back,
            mix: None,
            finer: false,
            pointer_more: false,
            moment: Default::default(),
            all_notes: false,
            sure: false,
            led_to: None,
            desk: None,
            piece: None,
            piece_at: None,
            piece_to: Default::default(),
            marked: None,
            sky_day: 0,
            grown: None,
            mail: Default::default(),
            phone: Default::default(),
            awake: false,
            night: None,
            unfolded: vec![1],
            look_before: None,
            look_said: None,
            look_copied: false,
            hsv: (0.0, 0.0, 0.0),
            wheel: Default::default(),
            pick_for: None,
            cfg,
            look,
            accent,
            now,
            user: String::new(),
            face: None,
            apps: vec![],
            wins: vec![],
            owner: Default::default(),
            names: Default::default(),
            active: 0,
            attention: Default::default(),
            agents: None,
            tasks: vec![],
            order: vec![],
            taskbar_pins: vec![],
            shortcuts: vec![],
            bin: None,
            shelf: None,
            aim: None,
            tucked: false,
            icons: Default::default(),
            wanted: Default::default(),
            track: None,
            players: vec![],
            cover: None,
            levels: Default::default(),
            sound: Default::default(),
            mixer: false,
            net: Default::default(),
            battery: None,
            screens: vec![],
            mode: None,
            plans: vec![],
            in_use: Default::default(),
            call: None,
            downloads: vec![],
            sites: None,
            stats: Default::default(),
            cpu: Default::default(),
            traffic: Default::default(),
            top: vec![],
            notes: vec![],
            notes_denied: false,
            toast: None,
            code: None,
            shot: None,
            volume_until: None,
            turned: None,
            stuck: vec![],
            heard: Instant::now(),
            notch: None,
            big_music: false,
            tray: vec![],
            weather: None,
            map: Map::default(),
            towns: vec![],
            events: vec![],
            own: vec![],
            todos: vec![],
            jumps: vec![],
            badges: Default::default(),
            progress: Default::default(),
            numbers: Default::default(),
            reads: None,
            crowded: false,
            hibernates: os::util::session::can_hibernate(),
            stash: Default::default(),
            screen: Default::default(),
            accounts: vec![],
            found: Default::default(),
            github: vec![],
            update: Update::default(),
            wallpaper: None,
            wallpapers: vec![],
            picture: None,
            trying: Default::default(),
            part: None,
            tiles: 0,
            choosing: false,
            sliding: false,
            tape: vec![],
            notes_kept: vec![],
            note: None,
            note_line: 0,
            book: None,
            spaces: vec![],
            last: None,
            tiling: Tiling::Main,
            recent: vec![],
            timer: None,
            tab: Tab::Stash,
            day: Date::of(now),
            drafts: Default::default(),
            sheet_size: None,
            folder: None,
            picking: false,
            hidden_open: false,
            letter: 0,
            lift: None,
            over_line: false,
            over_space: false,
            calendars: Default::default(),
            field: None,
            results: vec![],
            clips: vec![],
            sort: Sort::All,
            selected: 0,
            screen_day: 0,
            wifi_ask: None,
            switch: vec![],
            monitor: 0,
            main: 0,
            claude_ready: false,
            autostart: false,
        }
    }
    pub fn today(&self) -> Date {
        Date::of(self.now)
    }
    pub fn h24(&self) -> bool {
        use smooth_core::config::Clock;
        match self.cfg.general.clock {
            Clock::Auto => self.look.h24,
            Clock::H24 => true,
            Clock::H12 => false,
        }
    }
    pub fn clock(&self, minutes: i64) -> String {
        smooth_core::date::clock(minutes, self.h24())
    }
    pub fn draft(&self, f: Field) -> &str {
        self.drafts.get(&f).map_or("", |t| t.text.as_str())
    }
    /// Which of the listed clips to begin with: the one copied last. Those kept for good stand above
    /// it. In a search the best is always the first.
    pub fn newest(&self) -> usize {
        let kept = |id: &u64| self.stash.get(*id).is_some_and(|i| i.pinned);
        self.clips.iter().position(|id| !kept(id)).filter(|_| self.draft(Field::Clips).trim().is_empty()).unwrap_or(0)
    }
    /// The picture for an app or file, or nothing yet; a missing one is asked for.
    pub fn icon(&self, key: &str) -> Option<Rc<Bitmap>> {
        let icons = self.icons.borrow();
        match icons.get(key) {
            Some(i) => i.clone(),
            None => {
                self.wanted.borrow_mut().insert(key.to_string());
                None
            }
        }
    }
    /// The app behind a notification. Some programs send theirs under a name of their own.
    pub fn sender(&self, n: &os::notify::Note) -> String {
        let (id, name) = (&n.aumid, &n.app);
        let under = |a: &str| id.strip_prefix(a).is_some_and(|r| r.starts_with('.'));
        let app = self.apps.iter().find(|a| a.id == *id).or_else(|| self.apps.iter().filter(|a| under(&a.id)).max_by_key(|a| a.id.len()));
        app.or_else(|| self.apps.iter().find(|a| !name.is_empty() && a.name == *name)).map_or(id, |a| &a.id).clone()
    }
    pub fn app_name(&self, id: &str) -> String {
        match extra(id) {
            Some(Extra::Bin) => return "Recycle Bin".into(),
            Some(Extra::Line) => return "Divider".into(),
            Some(Extra::Space) => return "Spacer".into(),
            Some(Extra::Folder(p)) => return p.trim_end_matches('\\').rsplit('\\').next().unwrap_or(p).into(),
            None => {}
        }
        if let Some(a) = self.app(id) {
            return a.name.clone();
        }
        self.names.get(id).cloned().unwrap_or_else(|| os::util::file_stem(id))
    }
    pub fn app(&self, id: &str) -> Option<&os::apps::App> {
        self.apps.iter().find(|a| a.id == id)
    }
    pub fn pins(&self) -> &[String] {
        self.cfg.bar.pins.as_deref().unwrap_or(&self.taskbar_pins)
    }
    /// Whether the bar of a screen leaves out what is on the others.
    fn own_only(&self, monitor: isize) -> bool {
        let b = &self.cfg.bar;
        b.all_screens && (b.apps_on == AppsOn::Own || b.apps_on == AppsOn::MainAndOwn && monitor != self.main)
    }
    /// The app buttons of one screen.
    pub fn tasks_on(&self, monitor: isize) -> Vec<Task> {
        let v = self.apps_on(monitor);
        if self.cfg.bar.grouped { smooth_core::tasks::with_lines(v, self.over_line) } else { v }
    }
    /// Those with a place on the bar, those without one, and those that come after them. There is always room for the
    /// Recycle Bin and the folders when the apps are in groups.
    pub fn split(&self, ctx: crate::ui::Ctx) -> [Vec<Task>; 3] {
        let mut all = self.tasks_on(ctx.monitor);
        if all.len() <= ctx.apps {
            return [all, vec![], vec![]];
        }
        let last = if self.cfg.bar.grouped { all.iter().position(|t| smooth_core::tasks::group(&t.id, true) > 1).unwrap_or(all.len()) } else { all.len() };
        // The line in front of them comes along, but not all of a screen full of folders.
        let last = last.saturating_sub((last > 0 && last < all.len()) as usize).max(all.len().saturating_sub(ctx.apps / 2));
        let tail = all.split_off(last);
        let mut rest = all.split_off((ctx.apps - tail.len()).min(all.len()));
        // Dividers and gaps are only something on the bar. Among the others there is nothing to divide, and at the end
        // of the bar neither.
        let between = |t: &Task| matches!(extra(&t.id), Some(Extra::Line | Extra::Space));
        rest.retain(|t| !between(t));
        while !rest.is_empty() && all.last().is_some_and(between) {
            all.pop();
        }
        [all, rest, tail]
    }
    fn apps_on(&self, monitor: isize) -> Vec<Task> {
        if !self.own_only(monitor) {
            return self.tasks.clone();
        }
        smooth_core::tasks::only(&self.tasks, monitor == self.main, |h| self.wins.iter().any(|w| w.hwnd == h && w.monitor == monitor))
    }
    /// The windows an app button of that screen stands for, front to back. If they are all elsewhere, those.
    pub fn windows_on(&self, id: &str, monitor: isize) -> Vec<&os::wins::Win> {
        let all: Vec<_> = self.wins.iter().filter(|w| self.owner.get(&w.hwnd).is_some_and(|o| o == id)).collect();
        let own: Vec<_> = all.iter().copied().filter(|w| w.monitor == monitor).collect();
        if own.is_empty() || !self.own_only(monitor) {
            all
        } else {
            own
        }
    }
    /// Whether the others in the call hear nothing.
    pub fn call_muted(&self) -> bool {
        if let Some(v) = self.call.as_ref().and_then(|c| c.voice) {
            return v.muted;
        }
        if self.cfg.bar.call_keys.is_empty() { self.sound.mic_muted } else { self.call.as_ref().is_some_and(|c| c.quiet) }
    }
    /// Whether its own button to hang up is there to be pressed.
    pub fn can_leave(&self) -> bool {
        self.call.as_ref().is_some_and(|c| !c.leaving && c.voice.is_some_and(|v| v.connected))
    }
    /// Whether nothing is to be heard from it.
    pub fn call_deaf(&self) -> bool {
        self.call.as_ref().is_some_and(|c| c.voice.map_or(c.deaf, |v| v.deaf))
    }
    /// What the program of the call is to the mixer.
    pub fn call_sound(&self) -> Option<&os::audio::Session> {
        let c = self.call.as_ref()?;
        self.sound.sessions.iter().find(|s| s.exe.eq_ignore_ascii_case(&c.exe)).or_else(|| self.sound.sessions.iter().find(|s| smooth_core::tasks::discord(&s.exe)))
    }
    /// The app the call is in.
    pub fn call_app(&self) -> Option<String> {
        let c = self.call.as_ref()?;
        let win = self.wins.iter().find(|w| w.exe.eq_ignore_ascii_case(&c.exe)).and_then(|w| self.owner.get(&w.hwnd));
        let stem = c.exe.rsplit('\\').next().unwrap_or("").to_lowercase();
        let named = || self.apps.iter().find(|a| a.target.eq_ignore_ascii_case(&c.exe) || format!("{}.exe", a.name.to_lowercase().replace(' ', "")) == stem);
        win.cloned().or_else(|| named().map(|a| a.id.clone()))
    }
    /// The programs of an app that make a sound.
    pub fn sounds_of(&self, id: &str) -> Vec<String> {
        let all: Vec<&str> = self.sound.sessions.iter().map(|s| s.exe.as_str()).collect();
        let mut exes: Vec<&str> = self.wins.iter().filter(|w| self.owner.get(&w.hwnd).is_some_and(|o| o == id)).map(|w| w.exe.as_str()).collect();
        exes.extend(self.app(id).map(|a| a.target.as_str()));
        // Some apps go by the path of their program.
        exes.push(id);
        smooth_core::tasks::sounds_of(id, &self.app_name(id), &exes, &all).into_iter().map(|i| all[i].to_string()).collect()
    }
    /// What the player of the song is to the mixer.
    pub fn player_sound(&self) -> Option<&os::audio::Session> {
        let t = self.track.as_ref()?;
        let all: Vec<&str> = self.sound.sessions.iter().map(|s| s.exe.as_str()).collect();
        let found = smooth_core::tasks::sounds_from(&t.app, &all).into_iter().map(|i| &self.sound.sessions[i]);
        // Without a name to go by it is the only one that plays, if there is only one.
        let only = || {
            let mut on = self.sound.sessions.iter().filter(|s| t.playing && s.playing && !s.exe.is_empty() && !smooth_core::tasks::discord(&s.exe));
            on.next().filter(|_| on.next().is_none())
        };
        found.max_by_key(|s| s.playing).or_else(only)
    }
    /// Whether a song can be moved to another place. Videos in a browser can; some players only say so.
    pub fn can_seek(&self, t: &os::media::Track) -> bool {
        t.duration > 0.0 && (os::tabs::browser(&t.app) || t.can_seek && !t.app.to_lowercase().contains("applemusic") && !self.stuck.contains(&t.app))
    }
    /// The programs of the same app that make a sound, such as Apple Music and its helper.
    pub fn family(&self, exe: &str) -> Vec<String> {
        let whose = self.whose_sound(exe);
        let mut all: Vec<String> = self.sound.sessions.iter().filter(|s| s.exe != exe && !whose.is_empty() && self.whose_sound(&s.exe) == whose).map(|s| s.exe.clone()).collect();
        all.insert(0, exe.into());
        all
    }
    /// The app a sound belongs to. What came in one package from the Store is one app, whatever its programs are called.
    fn whose_sound(&self, exe: &str) -> String {
        let low = exe.to_lowercase();
        match low.split_once("\\windowsapps\\").and_then(|(_, rest)| rest.split_once('\\')) {
            Some((package, _)) => package.into(),
            None => self.sound_name(exe).1,
        }
    }
    /// What makes a sound, each app once: as loud as that part of it which can be heard.
    pub fn mixer(&self) -> Vec<(os::audio::Session, String, String)> {
        let mut out: Vec<(os::audio::Session, String, String)> = vec![];
        let mut whose: Vec<String> = vec![];
        for s in &self.sound.sessions {
            let (name, icon) = self.sound_name(&s.exe);
            let app = self.whose_sound(&s.exe);
            match whose.iter().position(|w| !app.is_empty() && *w == app) {
                Some(i) => {
                    let o = &mut out[i];
                    let louder = (s.playing, !s.muted, s.volume) > (o.0.playing, !o.0.muted, o.0.volume);
                    if louder {
                        o.0 = s.clone();
                    }
                }
                None => {
                    out.push((s.clone(), name, icon));
                    whose.push(app);
                }
            }
        }
        out
    }
    /// What a program that makes a sound is called, and where its icon is. Helpers go by the app they belong to.
    pub fn sound_name(&self, exe: &str) -> (String, String) {
        if exe.is_empty() {
            return (smooth_core::i18n::tr("System sounds").into(), String::new());
        }
        let apps: Vec<(&str, &str)> = self.apps.iter().map(|a| (a.id.as_str(), a.target.as_str())).collect();
        let app = apps.iter().position(|a| smooth_core::tasks::packaged(a.0, exe)).or_else(|| smooth_core::tasks::match_app("", exe, &apps));
        if exe.to_lowercase().ends_with("\\smooth.exe") {
            return (smooth_core::APP.into(), exe.into());
        }
        let low = exe.to_lowercase();
        let helper = [("appletvwin", "Apple TV"), ("applemusicwin", "Apple Music"), ("\\amplibraryagent.exe", "Apple Music")].iter().find(|p| low.contains(p.0)).map(|p| p.1.to_string());
        match app {
            Some(i) => (self.apps[i].name.clone(), self.apps[i].id.clone()),
            None => (helper.unwrap_or_else(|| self.app_name(exe)), exe.into()),
        }
    }
    /// Does the pill lie down over the windows next to an upright bar? It does for what takes words and is soon over, unless
    /// something is open there.
    pub fn pill_lies(&self) -> bool {
        self.cfg.bar.edge_of(Island::Pill).upright() && !self.crowded && matches!(self.pill(), Pill::Volume | Pill::Shot | Pill::Toast | Pill::Code)
    }
    pub fn pill(&self) -> Pill {
        let now = Instant::now();
        let toast = self.toast.as_ref().map(|t| t.until).filter(|t| *t > now && !self.cfg.alerts.corner);
        let shot = self.shot.map(|s| s.until).filter(|t| *t > now);
        if self.volume_until.is_some_and(|t| t > now) {
            Pill::Volume
        } else if shot.is_some() && shot > toast {
            // Of these two whichever came last.
            Pill::Shot
        } else if toast.is_some() {
            Pill::Toast
        } else if self.code.as_ref().is_some_and(|c| c.until > now) {
            Pill::Code
        } else {
            self.pill_rest()
        }
    }
    /// What it shows for as long as nothing comes in between.
    pub fn pill_rest(&self) -> Pill {
        if self.timer.is_some() {
            Pill::Timer
        } else if self.track.as_ref().is_some_and(|t| t.playing) {
            Pill::Media
        } else if let Some((start, title)) = self.next_event() {
            Pill::Next(start, title.into())
        } else if !self.busy_agents().is_empty() {
            Pill::Agents
        } else if self.track.is_some() {
            Pill::Media
        } else {
            Pill::Idle
        }
    }
    /// T3 Code, if it is installed.
    pub fn t3(&self) -> Option<&os::apps::App> {
        self.apps.iter().find(|a| a.name.starts_with("T3 Code"))
    }
    /// The agents that wait for the user, or else those at work, if that is of interest.
    pub fn busy_agents(&self) -> Vec<&Agent> {
        let all = || self.agents.iter().flatten();
        let waiting: Vec<_> = all().filter(|a| a.phase.waits()).collect();
        if waiting.is_empty() && self.cfg.alerts.agents == Agents::All {
            all().filter(|a| a.phase == Phase::Working).collect()
        } else {
            waiting
        }
    }
    /// What an app wears on its icon: the picture of its first window that has one, or else its number.
    pub fn badge(&self, t: &Task) -> Option<Badge> {
        if !self.cfg.bar.badges {
            return None;
        }
        let number = |id: &str| self.numbers.get(&id.to_lowercase()).cloned();
        let of_window = || self.wins.iter().filter(|w| t.windows.contains(&w.hwnd)).find_map(|w| number(&w.aumid));
        let picture = t.windows.iter().find_map(|w| self.badges.get(w)).cloned();
        picture.map(Badge::Picture).or_else(|| number(&t.id).or_else(of_window).map(Badge::Number))
    }
    /// How far an app is with something; of several windows the one that will take longest.
    pub fn progress(&self, t: &Task) -> Option<os::tray::Progress> {
        t.windows.iter().filter_map(|w| self.progress.get(w)).filter(|_| self.cfg.bar.badges).min_by_key(|p| p.percent).copied()
    }
    /// Does a program want the user?
    pub fn alert(&self, t: &Task) -> bool {
        t.windows.iter().any(|w| self.attention.contains(w)) || !t.windows.is_empty() && self.t3().is_some_and(|a| a.id == t.id) && self.agents.iter().flatten().any(|a| a.phase.waits())
    }
    /// The first event starting within the hour, own ones included.
    fn next_event(&self) -> Option<(i64, &str)> {
        let events = self.events.iter().filter(|e| !e.all_day).map(|e| (e.start, e.title.as_str()));
        // Without a time they are kept at midnight.
        let own = self.own.iter().filter(|e| minutes(e.start) != 0).map(|e| (e.start, e.title.as_str()));
        events.chain(own).filter(|e| (self.now - 300..=self.now + 3600).contains(&e.0)).min_by_key(|e| e.0)
    }
    /// Events of one day, own ones included, in order: start, end, title, place, index of an own event.
    pub fn agenda(&self, day: Date) -> Vec<(i64, i64, String, String, Option<usize>)> {
        let (a, b) = (day.at(0), day.add(1).at(0));
        let mut v: Vec<_> = self
            .events
            .iter()
            .filter(|e| e.start < b && e.end.max(e.start + 1) > a)
            .map(|e| (if e.all_day { a } else { e.start }, if e.all_day { b } else { e.end }, e.title.clone(), e.place.clone(), None))
            .collect();
        v.extend(self.own.iter().enumerate().filter(|(_, e)| e.start >= a && e.start < b).map(|(i, e)| (e.start, e.start, e.title.clone(), String::new(), Some(i))));
        v.sort_by(|a, b| a.0.cmp(&b.0).then(a.2.cmp(&b.2)));
        v
    }
    /// Something is to be said at the corner of the screen.
    pub fn in_corner(&self) -> bool {
        self.cfg.alerts.corner && self.toast.as_ref().is_some_and(|t| t.until > Instant::now())
    }
    /// Nobody wants to be told anything now.
    pub fn quiet(&self) -> bool {
        self.cfg.alerts.do_not_disturb || self.timer.as_ref().is_some_and(|t| t.focus && t.paused.is_none())
    }
    pub fn unread(&self) -> usize {
        self.notes.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn an_app_with_a_helper_is_there_once() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        let of = |p: &str, name: &str| format!(r"C:\Program Files\WindowsApps\{p}\{name}.exe");
        let (music, tv) = ("AppleInc.AppleMusicWin_1.7_x64__nzyj5cx40ttqa", "AppleInc.AppleTVWin_1.5_x64__nzyj5cx40ttqa");
        let ses = |exe: &str, volume, playing| os::audio::Session { exe: exe.into(), volume, muted: false, playing };
        let (player, helper) = (of(music, "AppleMusic"), of(music, "AMPLibraryAgent"));
        st.sound.sessions = vec![ses("", 1.0, false), ses(&player, 0.0, false), ses(&helper, 0.2, true), ses(r"C:\a\Discord.exe", 0.9, false), ses(&of(tv, "AMPLibraryAgent"), 0.5, false)];
        let all = st.mixer();
        assert_eq!(all.iter().map(|m| m.1.as_str()).collect::<Vec<_>>(), ["System sounds", "Apple Music", "Discord", "Apple TV"]);
        assert_eq!((all[1].0.volume, all[1].0.exe == helper), (0.2, true), "the one that plays counts");
        assert_eq!(st.family(&helper), [helper.clone(), player.clone()]);
        assert_eq!(st.family("").len(), 1);
    }
    #[test]
    fn a_song_can_be_moved_where_that_works() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        let song = |app: &str, can_seek| {
            os::media::Track { app: app.into(), title: String::new(), artist: String::new(), cover: None, playing: true, position: 0.0, duration: 200.0, at: Instant::now(), can_next: true, can_prev: true, can_seek, start: 0.0, sources: 1, others: vec![] }
        };
        assert!(!st.can_seek(&song("AppleInc.AppleMusicWin_nzyj5cx40ttqa!App", true)));
        assert!(st.can_seek(&song("MSEdge", true)) && st.can_seek(&song("Spotify.exe", true)));
        st.stuck.push("Spotify.exe".into());
        assert!(!st.can_seek(&song("Spotify.exe", true)));
    }
    #[test]
    fn a_second_screen_shows_what_is_on_it() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        st.cfg.bar.grouped = false;
        st.main = 1;
        for (hwnd, id, monitor) in [(10, "a", 1), (11, "a", 2), (12, "b", 1)] {
            st.wins.push(os::wins::Win { hwnd, title: "x".into(), aumid: id.into(), exe: String::new(), pid: 1, minimized: false, monitor });
            st.owner.insert(hwnd, id.into());
        }
        let task = |id: &str, windows: &[isize], pinned| Task { id: id.into(), windows: windows.to_vec(), pinned };
        st.tasks = vec![task("pin", &[], true), task("a", &[10, 11], false), task("b", &[12], false)];
        let shown = |st: &State, m| st.tasks_on(m).iter().map(|t| format!("{}{}", t.id, t.windows.len())).collect::<Vec<_>>().join(" ");
        let windows = |st: &State, id, m| st.windows_on(id, m).iter().map(|w| w.hwnd).collect::<Vec<_>>();
        assert_eq!((shown(&st, 1), shown(&st, 2)), ("pin0 a2 b1".into(), "pin0 a2 b1".into()));
        st.cfg.bar.apps_on = AppsOn::MainAndOwn;
        assert_eq!((shown(&st, 1), shown(&st, 2)), ("pin0 a2 b1".into(), "a1".into()));
        assert_eq!((windows(&st, "a", 1), windows(&st, "a", 2)), (vec![10, 11], vec![11]));
        assert_eq!(windows(&st, "b", 2), [12], "better the one elsewhere than a second one");
        st.cfg.bar.apps_on = AppsOn::Own;
        assert_eq!((shown(&st, 1), shown(&st, 2)), ("pin0 a1 b1".into(), "a1".into()));
        // With a single bar nothing may go missing.
        st.cfg.bar.all_screens = false;
        assert_eq!(shown(&st, 1), "pin0 a2 b1");
    }
    #[test]
    fn a_holiday_lasts_all_day() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        let d = Date::new(2026, 12, 24);
        st.events = vec![Event { title: "Holiday".into(), place: String::new(), start: d.at(0), end: d.add(2).at(0), all_day: true }];
        for day in [d, d.add(1)] {
            let v = st.agenda(day);
            assert_eq!((v.len(), v[0].0, v[0].1), (1, day.at(0), day.add(1).at(0)));
        }
        assert!(st.agenda(d.add(2)).is_empty());
    }
    #[test]
    fn the_pill_shows_events_of_your_own() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        let d = Date::new(2026, 12, 24);
        let own = |title: &str, start| OwnEvent { title: title.into(), start };
        st.now = d.at(14 * 60 + 30);
        st.own = vec![own("Later", d.at(16 * 60)), own("Dentist", d.at(15 * 60))];
        assert_eq!(st.pill(), Pill::Next(d.at(15 * 60), "Dentist".into()));
        st.events = vec![Event { title: "Call".into(), place: String::new(), start: d.at(14 * 60 + 45), end: d.at(15 * 60), all_day: false }];
        assert_eq!(st.pill(), Pill::Next(d.at(14 * 60 + 45), "Call".into()));
        // One without a time is kept at midnight, and does not start then.
        st.now = d.at(23 * 60 + 30);
        st.own = vec![own("Birthday", d.add(1).at(0))];
        assert_eq!(st.next_event(), None);
    }
}
