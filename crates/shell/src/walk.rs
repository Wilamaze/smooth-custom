//! Goes through the real program on a real screen, the way somebody would with a mouse. It needs a compositor, so it is only
//! run where there is one: on the machine that builds the releases.
use super::*;
use crate::app::Run;
use crate::overlay::Side;
use smooth_core::config::{Colors, Design, Part, Tile};
use smooth_core::downloads::Download;

struct Walk {
    a: App,
    /// What is being tried, for the message when it goes wrong.
    step: String,
    /// What was not as it should be. The walk goes on, so that one run tells everything.
    bad: Vec<String>,
}
impl Walk {
    fn new() -> Walk {
        // Kept until the test ends.
        std::mem::forget(crate::app::prepare().expect("no queue"));
        let home = std::env::temp_dir().join(format!("smooth-walk-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&home);
        unsafe { std::env::set_var("SMOOTH_HOME", &home) };
        let mut w = Walk { a: App::new(Run { trial: true, hands_off: true, screens: 0 }).expect("it does not start"), step: "start".into(), bad: vec![] };
        w.wait(1500);
        w
    }
    fn wait(&mut self, ms: u64) {
        let end = Instant::now() + Duration::from_millis(ms);
        // Windows Server has them off, but most people do not.
        if !self.a.st.look.animations {
            self.a.st.look.animations = true;
            self.a.look();
            self.a.dirty |= topic::ALL;
        }
        while Instant::now() < end {
            // Something is always due, so that a turn never waits for long.
            self.a.after(Tick::Second, 15);
            self.a.one_turn();
        }
        let n = std::mem::take(&mut self.a.broken);
        self.check(n == 0, format!("{n} pictures could not be shown"));
    }
    fn check(&mut self, ok: bool, what: String) {
        if !ok {
            let s = format!("[{}] {what}", self.step);
            println!("{s}");
            self.bad.push(s);
        }
    }
    fn at(&mut self, s: &str) {
        self.step = s.into();
    }
    fn what(&self, slot: Slot) -> Option<What> {
        self.a.screens[0].surface(slot).map(|s| s.what.clone())
    }
    fn rect(&self, slot: Slot) -> Rect {
        self.a.screens[0].surface(slot).unwrap_or_else(|| panic!("{}: no {slot:?}", self.step)).rect
    }
    /// The middle of something with that action, in units of the interface.
    #[track_caller]
    fn find(&self, slot: Slot, is: impl Fn(&Act) -> bool) -> (f32, f32) {
        let line = std::panic::Location::caller().line();
        let s = self.a.screens[0].surface(slot).unwrap_or_else(|| panic!("{}: no {slot:?}", self.step));
        let p = s.page.order().into_iter().find(|p| s.page.spot(*p).is_some_and(|s| is(&s.act))).unwrap_or_else(|| {
            let all: Vec<_> = s.page.order().into_iter().filter_map(|p| s.page.spot(p).map(|s| s.label.chars().take(24).collect::<String>())).collect();
            panic!("{}, line {}: nothing to press on {:?} among {}", self.step, line, s.what, all.join("; "))
        });
        let r = self.a.screens[0].spot(slot, p).unwrap().1;
        (r.cx(), r.cy())
    }
    fn move_to(&mut self, (x, y): (f32, f32)) {
        let s = &self.a.screens[0];
        let (h, x, y) = (s.input, s.m.x + (x * s.scale) as i32, s.m.y + (y * s.scale) as i32);
        self.a.input(Ev::Move(h, x, y));
    }
    fn button(&mut self, down: bool, (x, y): (f32, f32)) {
        let s = &self.a.screens[0];
        let (h, x, y) = (s.input, s.m.x + (x * s.scale) as i32, s.m.y + (y * s.scale) as i32);
        self.a.input(if down { Ev::Press(h, Button::Left, x, y) } else { Ev::Release(h, Button::Left, x, y) });
    }
    fn click(&mut self, at: (f32, f32)) {
        self.move_to(at);
        self.button(true, at);
        self.button(false, at);
        self.wait(450);
    }
    #[track_caller]
    fn press(&mut self, slot: Slot, is: impl Fn(&Act) -> bool) {
        let at = self.find(slot, is);
        self.click(at);
    }
    fn close(&mut self) {
        self.a.shut(false);
        self.move_to((300.0, 300.0));
        self.wait(350);
    }
    fn fits(&mut self, slot: Slot) {
        let (r, c) = (self.rect(slot), self.a.screens[0].ctx);
        self.check(r.x >= 0.0 && r.y >= 0.0 && r.right() <= c.w + 0.5 && r.bottom() <= c.h + 0.5, format!("{slot:?} {r:?} on {}x{}", c.w, c.h));
    }
}

macro_rules! ok {
    ($w:ident, $c:expr) => { ok!($w, $c, "{}", stringify!($c)) };
    ($w:ident, $c:expr, $($m:tt)*) => {{ let c = $c; let m = format!($($m)*); $w.check(c, m); }};
}
macro_rules! same {
    ($w:ident, $a:expr, $b:expr $(, $($m:tt)*)?) => {{ let m = { let (a, b) = (&$a, &$b); (a != b).then(|| format!("{a:?} is not {b:?}")) }; $w.check(m.is_none(), m.unwrap_or_default()); }};
}

const APPS: Slot = Slot::Bar(Island::Apps);
const STATUS: Slot = Slot::Bar(Island::Status);
fn start(a: &Act) -> bool {
    matches!(a, Act::Toggle(What::Start))
}
fn cog(a: &Act) -> bool {
    matches!(a, Act::Toggle(What::Settings(_)))
}

#[test]
#[ignore]
fn walks_through_everything() {
    let mut w = Walk::new();
    same!(w, w.a.screens[0].side, Side::Here, "the bar is not there");
    for s in [APPS, STATUS, Slot::Bar(Island::Pill)] {
        w.fits(s);
    }

    w.at("Start opens out of the apps");
    let was = w.rect(APPS);
    w.press(APPS, start);
    same!(w, (w.a.panel(), w.a.screens[0].grown), (Some(&What::Start), Some(Island::Apps)));
    same!(w, w.what(APPS), Some(What::Start));
    let now = w.rect(APPS);
    ok!(w, now.x <= was.cx() && now.right() >= was.cx(), "Start {now:?} is not where the apps were: {was:?}");
    w.fits(APPS);
    w.at("Escape closes it");
    w.a.input(Ev::Key(VK_ESCAPE.0));
    w.wait(450);
    ok!(w, w.a.panel().is_none());
    same!(w, w.what(APPS), Some(What::Island(Island::Apps)));

    w.at("the clock opens Home where it is");
    w.press(STATUS, |a| matches!(a, Act::Toggle(What::Calendar)));
    same!(w, (w.what(STATUS), w.a.screens[0].grown), (Some(What::Calendar), Some(Island::Status)));
    w.fits(STATUS);
    w.close();

    w.at("the settings stay while other things open");
    w.press(STATUS, cog);
    ok!(w, matches!(w.what(Slot::Sheet), Some(What::Settings(_))));
    w.a.input(Ev::Key(VK_ESCAPE.0));
    w.wait(300);
    ok!(w, matches!(w.a.panel(), Some(What::Settings(_))), "Escape closed the settings");
    w.press(APPS, start);
    same!(w, w.a.panel(), Some(&What::Start));
    ok!(w, w.a.shown.parked.is_some() && matches!(w.what(Slot::Sheet), Some(What::Settings(_))), "the settings are gone");
    // A press on the settings brings them back.
    let r = w.rect(Slot::Sheet);
    w.click((r.x + 60.0, r.y + 24.0));
    ok!(w, matches!(w.a.panel(), Some(What::Settings(_))) && w.a.shown.parked.is_none());
    same!(w, w.what(APPS), Some(What::Island(Island::Apps)));
    w.a.start_over();
    w.wait(900);
    ok!(w, matches!(w.what(Slot::Sheet), Some(What::Settings(_))), "the settings did not come back with the screen");
    w.press(Slot::Sheet, |a| matches!(a, Act::Close));
    ok!(w, w.a.panel().is_none() && w.what(Slot::Sheet).is_none(), "the button did not close the settings");

    w.at("floating panels");
    w.a.set(|c| c.bar.floating_panels = true);
    w.wait(200);
    let button = w.find(APPS, start);
    w.click(button);
    same!(w, (w.what(Slot::Pop), w.what(APPS)), (Some(What::Start), Some(What::Island(Island::Apps))));
    let r = w.rect(Slot::Pop);
    ok!(w, r.x <= button.0 && r.right() >= button.0, "{r:?} does not lie above {button:?}");
    w.fits(Slot::Pop);
    w.close();
    w.a.set(|c| c.bar.floating_panels = false);

    w.at("a call and downloads");
    w.a.st.call = Some(Call { exe: "discord.exe".into(), since: Instant::now(), quiet: false, voice: Some(smooth_platform::discord::Voice { connected: true, ..Default::default() }), deaf: false, muted: false, leaving: false });
    w.a.st.downloads = vec![Download { name: "a.zip".into(), have: 5_000_000, total: Some(9_000_000), speed: 1e6, done: false, place: String::new(), file: None }];
    w.a.dirty |= topic::ALL;
    w.wait(500);
    w.find(Slot::Bar(Island::Call), |a| matches!(a, Act::CallLeave));
    w.press(Slot::Bar(Island::Call), |a| matches!(a, Act::Toggle(What::Widget(Island::Call))));
    w.find(Slot::Bar(Island::Call), |a| matches!(a, Act::CallLeave));
    w.fits(Slot::Bar(Island::Call));
    same!(w, w.a.screens[0].grown, Some(Island::Call));
    w.press(Slot::Bar(Island::Call), |a| matches!(a, Act::CallMic));
    w.a.st.call = None;
    w.a.st.downloads.clear();
    w.a.dirty |= topic::ALL;
    w.wait(300);
    w.close();

    let all = {
        let mut v: Vec<What> = [Quick::Main, Quick::Sound, Quick::Power, Quick::Wifi, Quick::Bluetooth, Quick::Tray].map(What::Quick).to_vec();
        v.extend([What::Home, What::Calendar, What::Search, What::Start, What::Clips, What::Calc, What::Notes, What::Spaces, What::Weather]);
        v.extend([Island::Memory, Island::Cpu, Island::Disk, Island::Ai].map(What::Widget));
        v.extend(Page::ALL.map(What::Settings));
        v
    };
    for (i, d) in Design::ALL.iter().enumerate() {
        w.a.set(|c| c.look.everywhere(*d));
        for (k, what) in all.iter().enumerate() {
            // Every style on some, and one style on all.
            if i == 0 || k % Design::ALL.len() == i {
                w.at(&format!("{what:?} as {d:?}"));
                w.a.open(what.clone(), None, None);
                w.wait(180);
                same!(w, w.a.panel(), Some(what), "{}", w.step);
                let slot = w.a.front().unwrap_or_else(|| panic!("{} is nowhere", w.step)).1;
                w.fits(slot);
            }
        }
        w.close();
    }

    w.at("colours");
    w.a.open(What::Settings(Page::Look), None, None);
    w.wait(400);
    for part in [None, Some(Part::Home), Some(Part::Bar)] {
        w.a.act(Act::Part(part), w.a.keyboard());
        for ink in [Ink::Back, Ink::Fade, Ink::Accent, Ink::Text] {
            w.a.act(Act::Ink(ink), w.a.keyboard());
            for h in 0..6 {
                w.a.tint_to((h as f32 * 60.0, 0.8, 0.5));
                w.wait(25);
            }
            ok!(w, w.a.st.ink_color(ink).1, "{ink:?} was not taken");
        }
    }
    w.wait(200);
    let clean = |c: &mut smooth_core::config::Config| {
        c.look.like_the_rest(None);
        c.look.colors = Colors::default();
        c.look.accent.clear();
    };
    w.a.set(clean);
    w.a.act(Act::Part(None), w.a.keyboard());

    w.at("themes");
    for i in 0..6 {
        w.a.act(Act::Preset(i), w.a.keyboard());
        w.wait(120);
        same!(w, w.a.st.cfg.look.preset(None, w.a.st.dark), Some(i));
        same!(w, w.a.st.dark, i != 1 && w.a.st.cfg.look.theme != smooth_core::config::Theme::Light);
    }
    w.a.act(Act::MixNew, w.a.keyboard());
    w.wait(200);
    same!(w, (w.a.st.mix, w.a.st.cfg.look.themes.len()), (Some(Mix::Theme(0)), 1));
    w.a.tint_to((200.0, 0.7, 0.4));
    let blue = w.a.st.cfg.look.colors.back.clone();
    same!(w, w.a.st.cfg.look.themes[0].colors.back, blue, "the theme did not change along");
    w.a.act(Act::Accent("#facc15"), w.a.keyboard());
    same!(w, w.a.st.cfg.look.themes[0].colors.accent, "#facc15");
    w.wait(200);
    w.a.act(Act::Preset(0), w.a.keyboard());
    w.wait(100);
    w.a.act(Act::Theme(0), w.a.keyboard());
    w.wait(100);
    same!(w, w.a.st.cfg.look.colors.back, blue);
    for f in [(|c| c.clear ^= true) as fn(&mut Colors), |c| c.liquid = true, |c| c.liquid = false, |c| c.liquid = true, |c| c.glow ^= true, |c| c.edges = 2.0] {
        w.a.act(Act::Dress(f), w.a.keyboard());
        w.wait(120);
    }
    same!(w, w.a.st.cfg.look.theme(None), Some(0), "a switch took the theme off");
    w.a.act(Act::MixNew, w.a.keyboard());
    w.a.act(Act::MixNew, w.a.keyboard());
    w.wait(200);
    same!(w, (w.a.st.mix, w.a.st.cfg.look.themes.len()), (Some(Mix::Theme(2)), 3));
    for _ in 0..3 {
        w.a.act(Act::ThemeDelete(0), w.a.keyboard());
        w.wait(60);
    }
    same!(w, w.a.st.cfg.look.themes.len(), 0);
    w.a.act(Act::Finer, w.a.keyboard());
    w.a.act(Act::Mix(Some(Mix::Accent)), w.a.keyboard());
    w.wait(200);
    w.a.act(Act::Mix(None), w.a.keyboard());
    w.a.act(Act::Finer, w.a.keyboard());
    w.a.set(clean);
    w.close();

    w.at("the mixer grows");
    w.a.open(What::Quick(Quick::Main), None, None);
    w.wait(300);
    let slot = w.a.front().unwrap().1;
    let was = w.rect(slot).h;
    w.a.st.sound.sessions = (0..6).map(|i| smooth_platform::audio::Session { exe: format!("C:\\x\\{i}.exe"), volume: 0.5, muted: false, playing: false }).collect();
    w.a.st.mixer = true;
    w.a.dirty |= topic::ALL;
    w.wait(40);
    ok!(w, w.rect(slot).h > was + 100.0, "it did not grow");
    w.fits(slot);
    w.a.st.mixer = false;
    w.close();

    w.at("the highlight is as square as the style");
    w.a.set(|c| c.look.everywhere(Design::Mosaic));
    w.wait(200);
    for (_island, slot) in [Island::Status, Island::Pill, Island::Apps].map(|i| (i, Slot::Bar(i))) {
        let round = {
            let s = w.a.screens[0].surface(slot).unwrap();
            s.page.order().into_iter().filter_map(|p| s.page.spot(p).and_then(|s| s.glow)).fold(0.0, f32::max)
        };
        same!(w, round, 0.0, "{island:?}");
    }
    // A circle stays one, however square the rest is, and so does what lights up on it.
    w.a.set(|c| {
        c.look.everywhere(Design::Bubble);
        c.look.colors.round = 0.0;
    });
    w.a.open(What::Quick(Quick::Main), None, None);
    w.wait(400);
    let lit = {
        let s = w.a.screens[0].surface(STATUS).unwrap();
        s.page.order().into_iter().filter_map(|p| s.page.spot(p)).filter(|s| (s.r.w, s.r.h) == (64.0, 64.0)).map(|s| s.glow).collect::<Vec<_>>()
    };
    ok!(w, lit.len() >= 3 && lit.iter().all(|q| *q == Some(32.0)), "{lit:?}");
    w.close();
    // What fills the pill has its corners, whatever those are.
    for k in [0.0, 0.2, 0.5, 1.0, 2.0] {
        w.a.set(|c| c.look.colors.round = k);
        w.wait(150);
        let s = w.a.screens[0].surface(Slot::Bar(Island::Pill)).unwrap();
        let q = s.glass.target().radius / w.a.screens[0].scale;
        let all: Vec<_> = s.page.order().into_iter().filter_map(|p| s.page.spot(p)).filter(|x| x.r.w > s.rect.w - 2.0).map(|x| x.glow.unwrap_or(q)).collect();
        ok!(w, !all.is_empty() && all.iter().all(|g| (g - q).abs() < 0.6), "corners {k}: {all:?} on {q}");
    }
    w.a.set(|c| {
        c.look.everywhere(Design::Classic);
        c.look.colors.round = 1.0;
    });

    w.at("lists of four");
    w.a.st.notes = (0..9).map(|i| smooth_platform::notify::Note { id: i, app: "App".into(), aumid: String::new(), title: format!("Title {i}"), body: "Words".into(), at: 0, face: None, ..Default::default() }).collect();
    w.a.st.tab = Tab::Notes;
    w.a.open(What::Home, None, None);
    w.wait(40);
    let slot = w.a.front().unwrap().1;
    let seen = |w: &Walk| {
        let s = w.a.screens[0].surface(slot).unwrap();
        s.page.order().into_iter().filter(|p| s.page.spot(*p).is_some_and(|s| matches!(s.act, Act::NoteOpen(_)))).count()
    };
    if w.a.st.notes.len() == 9 {
        ok!(w, (2..=4).contains(&seen(&w)), "{} of nine", seen(&w));
        w.a.act(Act::AllNotes, w.a.keyboard());
        w.wait(40);
        ok!(w, seen(&w) == 9 || w.a.st.notes.len() != 9, "{} of all nine", seen(&w));
        w.a.act(Act::AllNotes, w.a.keyboard());
    }
    w.fits(slot);
    w.close();

    w.at("magnified icons");
    w.a.set(|c| (c.bar.labels, c.bar.previews) = (false, false));
    for big in [false, true] {
        w.a.set(|c| (c.bar.magnify, c.bar.magnify_bar) = (true, big));
        w.wait(200);
        let r = w.rect(APPS);
        let high = |w: &Walk| w.a.screens[0].surface(APPS).unwrap().glass.target().rect.h / w.a.screens[0].scale;
        let rest = high(&w);
        let mut painted = 0;
        for i in 0..30 {
            w.a.dirty = 0;
            w.move_to((r.x + 6.0 + (r.w - 12.0) * i as f32 / 29.0, r.cy()));
            painted += (w.a.dirty != 0) as u32;
            w.wait(16);
        }
        same!(w, painted, 0, "going from icon to icon paints something");
        let more = crate::views::bar::swell(&w.a.st);
        ok!(w, (high(&w) - rest - more).abs() < 1.0 && (more > 0.0) == big, "{} and {} at rest, wanted {more} more", high(&w), rest);
        same!(w, w.rect(APPS), r, "only the background may grow");
        w.move_to((300.0, 300.0));
        w.wait(300);
        same!(w, high(&w), rest);
    }

    w.at("parts of the bar at the sides");
    let c = w.a.screens[0].ctx;
    let pill = Slot::Bar(Island::Pill);
    w.a.set(|c| {
        c.bar.dividers = true;
        c.bar.arrange = smooth_core::config::Arrange::Sides;
        c.bar.sides.insert(Island::Status, smooth_core::config::Side::Right);
        c.bar.sides.insert(Island::Pill, smooth_core::config::Side::Left);
    });
    w.wait(600);
    let edge = crate::layout::MARGIN;
    ok!(w, (w.rect(pill).x - edge).abs() < 1.5 && (w.rect(STATUS).right() - (c.w - edge)).abs() < 1.5, "{:?} {:?} on {}", w.rect(pill), w.rect(STATUS), c.w);
    w.press(STATUS, |a| matches!(a, Act::Toggle(What::Quick(_))));
    w.fits(STATUS);
    w.close();
    w.at("parts of the bar anywhere");
    w.a.set(|c| c.bar.arrange = smooth_core::config::Arrange::Free);
    w.a.open(What::Settings(Page::Bar), None, None);
    w.wait(600);
    let drag = |w: &mut Walk, from: (f32, f32), to: (f32, f32)| {
        w.move_to(from);
        w.button(true, from);
        for k in 1..=10 {
            let t = k as f32 / 10.0;
            w.move_to((from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t));
            w.wait(30);
        }
        w.button(false, to);
        w.wait(600);
    };
    // Also the pill, which stays in its row otherwise.
    for slot in [STATUS, pill] {
        let r = w.rect(slot);
        for (x, want) in [(4.0, edge), (c.w - 4.0, c.w - edge - r.w)] {
            let r = w.rect(slot);
            drag(&mut w, (r.x + 24.0, r.cy()), (x, r.cy()));
            let now = w.rect(slot);
            ok!(w, (now.x - want).abs() < 2.0, "{slot:?} was at {r:?}, is at {now:?}, not at {want}; {:?} {:?}", w.a.st.cfg.bar.spots, w.a.pointer());
            ok!(w, w.a.shown.held.is_none() && w.a.unsaved.config | w.a.st.cfg.bar.spots.contains_key(&Island::Pill), "nobody wrote it down");
        }
    }
    for (a, b) in [(STATUS, pill), (STATUS, APPS), (pill, APPS)] {
        let (a, b) = (w.rect(a), w.rect(b));
        ok!(w, a.right() <= b.x || b.right() <= a.x, "{a:?} lies on {b:?}");
    }
    w.close();
    w.a.set(|c| {
        c.bar.arrange = smooth_core::config::Arrange::Together;
        (c.bar.dividers, c.bar.gap) = (false, 20.0);
        c.bar.sides.clear();
        c.bar.spots.clear();
    });
    w.wait(400);
    w.a.set(|c| c.bar.gap = smooth_core::config::Bar::GAP);

    w.at("a bin, a folder and a line on the bar");
    let was = w.a.st.cfg.bar.pins.clone();
    let folder = std::env::temp_dir().join(format!("smooth-walk-files-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&folder);
    for f in ["one.txt", "two.txt"] {
        let _ = std::fs::write(folder.join(f), f);
    }
    let shelf = smooth_core::tasks::folder_id(&folder.to_string_lossy());
    let notepad = "C:\\Windows\\System32\\notepad.exe".to_string();
    let pins = vec![notepad.clone(), smooth_core::tasks::new_line(&[]), shelf.clone(), smooth_core::tasks::BIN.to_string()];
    let all = pins.clone();
    w.a.set(move |c| c.bar.pins = Some(all));
    w.a.act(Act::LinePin, w.a.keyboard());
    w.wait(900);
    same!(w, w.a.st.pins().len(), 5);
    ok!(w, w.a.st.bin.is_some(), "nobody looked into the bin");
    let app = |id: &str| { let id = id.to_string(); move |a: &Act| matches!(a, Act::App(x) if *x == id) };
    w.press(APPS, app(&shelf));
    w.wait(500);
    same!(w, w.a.panel(), Some(&What::Files(folder.to_string_lossy().into_owned())));
    same!(w, w.what(Slot::Pop).is_some() && w.what(APPS) == Some(What::Island(Island::Apps)), true, "it does not float");
    w.fits(Slot::Pop);
    let files = {
        let s = w.a.screens[0].surface(Slot::Pop).unwrap();
        s.page.order().into_iter().filter(|p| s.page.spot(*p).is_some_and(|s| s.take.is_some())).count()
    };
    same!(w, files, 2);
    w.close();
    w.at("files over the bar");
    crate::drop::FILES.store(true, std::sync::atomic::Ordering::Relaxed);
    let at = w.find(APPS, app(&shelf));
    let (h, at) = {
        let s = &w.a.screens[0];
        (s.input, (s.m.x + (at.0 * s.scale) as i32, s.m.y + (at.1 * s.scale) as i32))
    };
    for on in [false, true] {
        w.a.set(|c| c.bar.drop_files = on);
        let kept = w.a.st.stash.items.len();
        w.a.dragged(h, Some(at));
        w.wait(200);
        same!(w, w.a.st.aim, on.then(|| shelf.clone()));
        w.a.dropped(h, vec![format!("C:\\walk-{on}.txt")], None);
        w.wait(200);
        same!(w, (w.a.st.aim.clone(), w.a.st.stash.items.len() > kept), (None, !on), "it went to the wrong place");
        w.a.dragged(h, None);
    }
    w.a.set(|c| c.bar.drop_files = false);
    // The bin takes them without being told to.
    let at = w.find(APPS, app(smooth_core::tasks::BIN));
    let at = {
        let s = &w.a.screens[0];
        (s.m.x + (at.0 * s.scale) as i32, s.m.y + (at.1 * s.scale) as i32)
    };
    let kept = w.a.st.stash.items.len();
    w.a.dragged(h, Some(at));
    w.wait(200);
    same!(w, w.a.st.aim.as_deref(), Some(smooth_core::tasks::BIN));
    ok!(w, matches!(w.a.shown.tip.as_ref().map(|t| &t.what), Some(What::Tip(t)) if t.contains("Recycle Bin")), "it does not say what will happen");
    w.a.dropped(h, vec!["C:\\walk.txt".into()], None);
    w.wait(200);
    same!(w, (w.a.st.aim.clone(), w.a.st.stash.items.len()), (None, kept), "it was kept instead");
    w.a.dragged(h, None);
    w.close();
    w.at("off the bar");
    for on in [false, true] {
        w.a.set(|c| c.bar.drag_off = on);
        w.wait(200);
        let at = w.find(APPS, app(&notepad));
        drag(&mut w, at, (at.0, at.1 - 220.0));
        same!(w, w.a.st.pins().contains(&notepad), !on);
        ok!(w, w.a.shown.tip.is_none(), "the hint stays");
    }
    w.a.set(move |c| (c.bar.drag_off, c.bar.pins) = (false, was));
    let _ = std::fs::remove_dir_all(folder);
    w.close();

    w.at("the bar goes with a key");
    w.a.tool_key(smooth_platform::keys::HIDE);
    w.wait(500);
    same!(w, w.a.screens[0].side, Side::Gone);
    w.a.tool_key(smooth_platform::keys::HIDE);
    w.wait(700);
    same!(w, w.a.screens[0].side, Side::Here);
    for wave in smooth_core::config::Wave::ALL {
        w.a.set(|c| c.bar.wave = *wave);
        w.wait(150);
        let r = w.rect(APPS);
        w.move_to((r.cx(), r.cy()));
        w.wait(100);
    }
    w.a.set(|c| c.bar.wave = smooth_core::config::Wave::Normal);
    w.close();

    w.at("small buttons");
    let arrows = |w: &Walk| {
        let s = w.a.screens[0].surface(STATUS).unwrap();
        s.page.order().into_iter().filter(|p| s.page.spot(*p).is_some_and(|s| matches!(s.act, Act::TilePage(_)))).count()
    };
    w.a.open(What::Quick(Quick::Main), None, None);
    w.wait(500);
    // Two dots and two arrows.
    same!(w, arrows(&w), 4);
    w.press(STATUS, |a| matches!(a, Act::TilePage(1)));
    same!(w, w.a.st.tiles, 1);
    w.press(STATUS, |a| matches!(a, Act::Choosing));
    ok!(w, w.a.st.choosing);
    w.fits(STATUS);
    for t in Tile::ALL[8..Tile::FIRST].iter().copied().chain([Tile::Notes, Tile::Notes, Tile::Quiet]) {
        w.press(STATUS, |a| matches!(a, Act::TilePin(x) if *x == t));
    }
    same!(w, w.a.st.cfg.bar.tiles, Tile::ALL[1..8].to_vec());
    w.press(STATUS, |a| matches!(a, Act::Choosing));
    same!(w, (w.a.st.choosing, arrows(&w)), (false, 0), "one page needs no arrows");
    w.fits(STATUS);
    w.close();

    w.at("patch notes");
    w.a.act(Act::Open(What::Settings(Page::Story)), w.a.keyboard());
    w.wait(500);
    let high = |w: &Walk| w.a.screens[0].surface(Slot::Sheet).and_then(|s| s.page.scrolled()).map_or(0.0, |s| s.1);
    let was = high(&w);
    w.press(Slot::Sheet, |a| matches!(a, Act::Unfold(1)));
    let less = high(&w);
    ok!(w, less < was && !w.a.st.unfolded.contains(&1), "it does not close: {was} {less}");
    // The newest one with a picture.
    let (i, name) = crate::story::all().iter().enumerate().skip(2).find_map(|(i, v)| Some((i, v.picture?))).unwrap();
    w.press(Slot::Sheet, move |a| matches!(a, Act::Unfold(k) if *k == i));
    w.wait(800);
    ok!(w, high(&w) > less + 200.0, "it does not open: {less} {}", high(&w));
    ok!(w, w.a.st.icons.borrow().get(&format!("{}{name}", crate::story::PICTURE)).is_some_and(|b| b.is_some()), "the picture does not come");
    w.a.st.unfolded = vec![1];
    w.close();
    w.at("a look from somebody else");
    w.a.act(Act::Open(What::Settings(Page::Look)), w.a.keyboard());
    w.wait(300);
    let mine = w.a.st.cfg.look.clone();
    let mut theirs = smooth_core::config::Look::default();
    theirs.everywhere(Design::Mosaic);
    (theirs.colors.back, theirs.colors.round) = ("#203040".into(), 0.0);
    let code = smooth_core::share::code(&theirs, true, smooth_core::color::Color::parse("#fb7185").unwrap());
    // Pasted into its box, first something else and then the code.
    let paste = |w: &mut Walk, t: &str| {
        w.a.st.drafts.insert(Field::Look, smooth_core::edit::TextBox::new(t));
        w.a.act(Act::Submit(Field::Look), w.a.keyboard());
        w.wait(300);
    };
    paste(&mut w, "no code at all");
    ok!(w, matches!(w.a.st.look_said, Some(Err(_))), "nobody was told");
    ok!(w, w.a.st.cfg.look == mine && w.a.st.look_before.is_none(), "something changed without a code");
    paste(&mut w, &format!("look: {code}"));
    ok!(w, w.a.st.look_said == Some(Ok(())) && w.a.st.draft(Field::Look).is_empty(), "it does not say that it worked");
    ok!(w, smooth_core::share::code(&w.a.st.cfg.look, w.a.st.dark, w.a.st.accent_now) == code, "the box shows another code");
    w.fits(Slot::Sheet);
    same!(w, (w.a.st.cfg.look.design, w.a.st.cfg.look.colors.back.as_str(), w.a.st.cfg.look.accent.as_str()), (Design::Mosaic, "#203040", "#fb7185"));
    w.a.act(Act::LookBack, w.a.keyboard());
    w.wait(300);
    ok!(w, w.a.st.cfg.look == mine, "one's own look did not come back");
    w.close();

    w.at("folders in another order");
    w.a.set(|c| {
        c.search.folders.clear();
        for n in ["One", "Two", "Three"] {
            c.search.new_folder(n, vec![]);
        }
    });
    let names = |w: &Walk| w.a.st.cfg.search.folders.iter().map(|f| f.name.clone()).collect::<Vec<_>>().join(" ");
    w.press(APPS, start);
    w.wait(300);
    let place = |w: &Walk, i: usize| w.find(APPS, |a| matches!(a, Act::Folder(Some(k)) if *k == i));
    let (from, last) = (place(&w, 0), place(&w, 2));
    w.move_to(from);
    w.button(true, from);
    for k in 1..=8 {
        let t = k as f32 / 8.0;
        w.move_to((from.0 + (last.0 - from.0) * t, from.1 + (last.1 - from.1) * t));
        w.wait(40);
    }
    ok!(w, w.a.st.lift.is_some(), "nothing hangs on the pointer");
    w.button(false, last);
    w.wait(200);
    same!(w, names(&w), "Two Three One".to_string());
    ok!(w, w.a.st.lift.is_none() && w.a.st.folder.is_none() && w.a.panel() == Some(&What::Start), "it did not end well");
    // A click still opens it.
    let at = place(&w, 1);
    w.click(at);
    same!(w, w.a.st.folder, Some(1));
    w.close();
    w.a.set(|c| c.search.folders.clear());

    w.at("the player next to the pill");
    let pill = Slot::Bar(Island::Pill);
    let other = smooth_platform::media::Source { key: 5, app: "MSEdge".into(), title: "A stream".into(), playing: true, can: true, can_next: true, ..Default::default() };
    let song = smooth_platform::media::Track { app: "Spotify.exe".into(), title: "A song".into(), artist: "Somebody".into(), cover: None, playing: true, position: 5.0, duration: 200.0, at: Instant::now(), can_next: true, can_prev: true, can_seek: true, start: 0.0, sources: 2, others: vec![other] };
    w.a.st.track = Some(song);
    w.a.dirty |= topic::ALL;
    w.wait(700);
    // It is the pill itself that opens, unless panels are to float.
    for floating in [false, true] {
        w.a.set(|c| c.bar.floating_panels = floating);
        w.wait(300);
        let slot = if floating { Slot::Pop } else { pill };
        let r = w.rect(pill);
        w.move_to((r.cx(), r.cy()));
        w.wait(900);
        same!(w, (w.a.panel(), w.a.screens[0].grown), (Some(&What::Player), (!floating).then_some(Island::Pill)));
        if w.a.panel() == Some(&What::Player) {
            w.fits(slot);
            // On the way there it stays, and all its buttons are there.
            let at = w.find(slot, |a| matches!(a, Act::Media(smooth_platform::media::Cmd::Next)));
            w.find(slot, |a| matches!(a, Act::Media(smooth_platform::media::Cmd::Preview(5, _))));
            w.move_to(at);
            w.wait(600);
            same!(w, w.a.panel(), Some(&What::Player), "it left before one could press");
            // A click on the song shows everything, and that stays.
            let r = w.rect(slot);
            w.click((r.x + 70.0, r.y + 76.0));
            same!(w, w.a.panel(), Some(&What::Home), "the click did nothing");
            w.move_to((300.0, 300.0));
            w.wait(600);
            same!(w, w.a.panel(), Some(&What::Home), "it left with the pointer");
            w.close();
            w.wait(300);
            let r = w.rect(pill);
            w.move_to((r.cx(), r.cy()));
            w.wait(900);
            w.press(slot, |a| matches!(a, Act::BigMusic));
            same!(w, (w.a.panel(), w.a.st.big_music), (Some(&What::Home), true), "larger does nothing");
            w.a.st.big_music = false;
            w.close();
        }
        w.move_to((300.0, 300.0));
        w.wait(300);
        let r = w.rect(pill);
        w.move_to((r.cx(), r.cy()));
        w.wait(900);
        w.move_to((300.0, 300.0));
        w.wait(900);
        same!(w, w.a.panel(), None);
    }
    w.a.set(|c| c.bar.floating_panels = false);
    w.at("one notch of the wheel");
    let exe = "C:\\x\\Spotify.exe";
    for step in [2, 5, 10] {
        w.a.set(|c| c.general.step = step);
        for (where_, plays) in [(STATUS, true), (pill, true), (pill, false)] {
            if let Some(t) = &mut w.a.st.track {
                t.playing = plays;
            }
            w.a.st.sound.volume = 0.5;
            w.a.st.sound.sessions = vec![smooth_platform::audio::Session { exe: exe.into(), volume: 0.5, muted: false, playing: true }];
            let (s, r) = (&w.a.screens[0], w.rect(where_));
            let (h, x, y) = (s.input, s.m.x + (r.cx() * s.scale) as i32, s.m.y + (r.cy() * s.scale) as i32);
            w.a.input(Ev::Wheel(h, -120, x, y));
            let now = (w.a.st.sound.volume, w.a.st.sound.sessions.first().map_or(0.0, |s| s.volume));
            let down = 0.5 - step as f32 / 100.0;
            let want = if where_ == pill && plays { (0.5, down) } else { (down, 0.5) };
            ok!(w, (now.0 - want.0).abs() < 0.001 && (now.1 - want.1).abs() < 0.001, "{step} over {where_:?} playing {plays}: {now:?}, not {want:?}");
        }
    }
    w.at("how loud an app is");
    w.a.st.turned = Some(("C:\\x\\Spotify.exe".into(), 0.4));
    w.a.st.volume_until = Some(Instant::now() + Duration::from_secs(2));
    w.a.dirty |= topic::ALL;
    w.wait(500);
    ok!(w, w.rect(pill).w > 200.0, "{:?}", w.rect(pill));
    (w.a.st.track, w.a.st.volume_until, w.a.st.turned) = (None, None, None);
    w.a.dirty |= topic::ALL;
    w.wait(300);

    w.at("settings on another screen");
    let m = w.a.screens[0].m.clone();
    let next = smooth_platform::util::Monitor { id: 4242, name: "next".into(), x: m.x + m.w, primary: false, ..m.clone() };
    for guest in [true, false] {
        w.a.st.sheet_size = None;
        w.a.open(What::Settings(Page::Bar), None, None);
        w.wait(500);
        ok!(w, w.a.invite(&next), "there is no second screen");
        w.a.screens[1].guest = guest;
        w.wait(300);
        same!(w, w.a.screens[1].side == Side::Here, !guest, "a bar where there should be none");
        let scroll = |w: &Walk, n: usize| w.a.screens[n].surface(Slot::Sheet).and_then(|s| s.page.scrolled()).map(|s| s.0);
        let r = w.rect(Slot::Sheet);
        w.a.input(Ev::Wheel(w.a.screens[0].input, -360, m.x + ((r.cx() + 60.0) * w.a.screens[0].scale) as i32, m.y + (r.cy() * w.a.screens[0].scale) as i32));
        w.wait(500);
        let far = scroll(&w, 0);
        ok!(w, far.is_some_and(|y| y > 50.0), "not scrolled: {far:?}");
        // Taken at the top, where nothing else is, and carried over the edge.
        let from = (r.x + r.w * 0.6, r.y + 12.0);
        w.move_to(from);
        w.button(true, from);
        ok!(w, matches!(w.a.grab, Grab::Sheet(..)), "not taken at {from:?} of {r:?}");
        for x in [from.0 + 30.0, m.w as f32 / w.a.screens[0].scale - 5.0, m.w as f32 / w.a.screens[0].scale + r.w * 0.8] {
            w.move_to((x, from.1 + 20.0));
            w.wait(120);
        }
        w.button(false, (m.w as f32 / w.a.screens[0].scale + r.w * 0.8, from.1 + 20.0));
        w.wait(600);
        ok!(w, w.a.screens[0].surface(Slot::Sheet).is_none(), "they are still on the first one");
        same!(w, w.a.screens[1].surface(Slot::Sheet).map(|s| (s.rect.w, s.rect.h)), Some((r.w, r.h)));
        same!(w, scroll(&w, 1), far, "they begin at the top again");
        same!(w, w.a.shown.panel.as_ref().map(|p| p.monitor), Some(4242));
        // What belongs to a bar opens where there is one, and a page of the settings stays.
        w.a.open(What::Settings(Page::Look), None, None);
        same!(w, w.a.shown.panel.as_ref().map(|p| p.monitor), Some(4242));
        w.a.open(What::Quick(Quick::Main), Some(4242), None);
        same!(w, w.a.shown.panel.as_ref().map(|p| p.monitor), Some(if guest { m.id } else { 4242 }));
        w.close();
        w.a.screens.truncate(1);
        w.a.shown.sheet_at = None;
        w.wait(300);
    }

    w.at("names while pointing");
    for on in [true, false] {
        w.a.set(|c| (c.bar.labels, c.bar.previews) = (on, false));
        let Some(id) = w.a.st.tasks.first().map(|t| t.id.clone()) else { break };
        let at = w.find(APPS, |a| matches!(a, Act::App(x) if *x == id));
        w.move_to((300.0, 300.0));
        w.wait(100);
        w.move_to(at);
        w.wait(800);
        same!(w, w.a.shown.tip.is_some(), on, "names {on}");
    }
    w.close();

    w.at("parts that somebody has switched on");
    let note = |id, title: &str| smooth_platform::notify::Note { id, app: "Mail".into(), aumid: "mail".into(), title: title.into(), body: "Are we still on for tomorrow? I can bring the prints, and somebody has to have the key.".into(), at: 0, face: None, ..Default::default() };
    let old = w.a.st.cfg.clone();
    let bar = |w: &Walk, i| w.a.screens[0].island(i);
    ok!(w, bar(&w, Island::Clock).is_none() && bar(&w, Island::Alerts).is_some(), "the bell is always there, the clock only when asked for");
    w.a.set(|c| {
        c.look.unfold = true;
        (c.bar.search, c.bar.task_view, c.bar.own_clock, c.bar.alerts, c.bar.upright) = (true, true, true, true, true);
        (c.home.tiles, c.home.tinted) = (true, true);
        c.bar.settle();
    });
    w.a.st.notes = vec![note(7, "Olek"), note(8, "Ada")];
    w.a.dirty |= topic::ALL;
    w.wait(700);
    let (quick, clock) = (bar(&w, Island::Status), bar(&w, Island::Clock));
    ok!(w, quick.zip(clock).is_some_and(|(q, c)| c.x >= q.right()), "{quick:?} {clock:?}");
    let places = w.a.screens[0].surface(APPS).map_or(0, |s| s.page.out.spots.iter().filter(|s| matches!(s.act, Act::TaskView | Act::Toggle(What::Search)) || start(&s.act)).count());
    same!(w, places, 3, "Start, the search and Task View");
    w.press(Slot::Bar(Island::Clock), |a| matches!(a, Act::Toggle(What::Calendar)));
    same!(w, (w.a.panel(), w.a.screens[0].grown), (Some(&What::Calendar), Some(Island::Clock)));
    w.fits(Slot::Bar(Island::Clock));
    w.wait(700);
    w.close();
    for what in [What::Start, What::Quick(Quick::Main), What::Settings(Page::Look), What::Home, What::Clips] {
        w.a.open(what.clone(), None, None);
        // Closed while it is still coming in, and then seen through.
        w.wait(120);
        w.close();
        w.a.open(what.clone(), None, None);
        w.wait(800);
        same!(w, w.a.panel(), Some(&what));
        w.close();
    }
    w.press(Slot::Bar(Island::Alerts), |a| matches!(a, Act::Toggle(What::Widget(Island::Alerts))));
    same!(w, w.a.screens[0].grown, Some(Island::Alerts));
    w.press(Slot::Bar(Island::Alerts), |a| matches!(a, Act::NotesClear));
    w.wait(500);
    ok!(w, w.a.panel().is_none() && bar(&w, Island::Alerts).is_some(), "a panel with nothing in it, or no bell");

    w.at("the power button");
    w.a.set(|c| c.bar.power = true);
    w.wait(400);
    let power = |a: &Act| matches!(a, Act::Open(What::Menu(Menu::Power)));
    w.press(Slot::Bar(Island::Clock), power);
    w.wait(300);
    same!(w, w.what(Slot::Menu), Some(What::Menu(Menu::Power)));
    w.fits(Slot::Menu);
    // The same button closes it.
    w.press(Slot::Bar(Island::Clock), power);
    w.wait(300);
    ok!(w, w.a.shown.menu.is_none(), "it stays open");

    w.at("a notification in the corner");
    w.a.set(|c| (c.alerts.corner, c.alerts.seconds) = (true, 4));
    w.move_to((300.0, 300.0));
    w.a.toast(note(9, "Come over"));
    w.wait(600);
    let r = w.rect(Slot::Note);
    let screen = w.a.screens[0].ctx;
    ok!(w, r.w > 300.0 && r.right() > screen.w - 20.0 && r.right() <= screen.w && r.bottom() < screen.h - 50.0, "{r:?} on {screen:?}");
    ok!(w, w.a.st.pill() != Pill::Toast, "in both places");
    // It does not go from under the pointer.
    w.move_to((r.x + 90.0, r.y + 30.0));
    w.wait(4500);
    ok!(w, w.a.shown.note.is_some() && w.a.st.toast.as_ref().is_some_and(|t| t.held.is_some()), "it left while somebody read it");
    w.move_to((300.0, 300.0));
    w.wait(400);
    ok!(w, w.a.st.toast.as_ref().is_some_and(|t| t.held.is_none() && t.left() < 1.0), "it does not go on");
    w.press(Slot::Note, |a| matches!(a, Act::NoteDismiss(9)));
    w.wait(500);
    ok!(w, w.a.shown.note.is_none() && w.what(Slot::Note).is_none(), "it cannot be sent away");
    // The pointer is still where that was, and nobody moves it.
    w.a.toast(note(10, "And once more"));
    w.wait(5200);
    ok!(w, w.a.shown.note.is_none() && w.a.st.toast.is_none(), "it does not leave by itself");

    w.at("the music on its own");
    w.a.set(|c| c.home.apart = true);
    for what in [What::Music, What::Home] {
        w.a.open(what.clone(), None, None);
        w.wait(700);
        same!(w, w.a.panel(), Some(&what));
        w.fits(Slot::Bar(w.a.screens[0].grown.unwrap_or(Island::Pill)));
        w.close();
    }

    w.at("what an app offers");
    let task = w.a.st.tasks.iter().find(|t| smooth_core::tasks::extra(&t.id).is_none()).cloned();
    if let Some(t) = task {
        use smooth_core::jumps::{Group, Jump};
        // Menus come up where the pointer is, not where the panels do.
        let screen = w.a.screens[0].m.id;
        w.a.open_menu(What::Menu(Menu::App(t.id.clone())), screen, 400.0, 400.0);
        w.a.st.jumps = vec![Group { title: String::new(), jumps: vec![Jump { label: "New private window".into(), exe: "x".into(), args: "--private".into() }] }];
        w.a.dirty |= topic::ALL;
        w.wait(600);
        w.fits(Slot::Menu);
        w.press(Slot::Menu, |a| matches!(a, Act::Open(What::Menu(Menu::More(_)))));
        w.wait(500);
        same!(w, w.what(Slot::Menu), Some(What::Menu(Menu::More(t.id.clone()))));
        w.fits(Slot::Menu);
        w.close();
        w.wait(300);

        w.at("badges");
        w.a.set(|c| c.bar.badges = true);
        w.a.st.numbers = [(t.id.to_lowercase(), "7".to_string())].into();
        w.a.dirty |= topic::ALL;
        w.wait(400);
        let worn = |w: &Walk| w.a.screens[0].surface(APPS).map_or(0, |s| s.page.out.sprites.iter().filter(|s| s.badge.is_some()).count());
        same!(w, worn(&w), 1);
        w.a.set(|c| c.bar.badges = false);
        w.wait(400);
        same!(w, worn(&w), 0);
    }

    w.at("a download that has come");
    w.a.set(|c| (c.alerts.finished, c.alerts.corner) = (true, false));
    let one = |done| smooth_core::downloads::Download { name: "plan.pdf".into(), have: 9, total: None, speed: 0.0, done, place: "C:\\".into(), file: done.then(|| "C:\\plan.pdf".into()) };
    w.a.message(crate::jobs::Msg::Downloads(vec![one(false)]));
    w.a.message(crate::jobs::Msg::Downloads(vec![one(true)]));
    w.wait(600);
    ok!(w, w.a.st.toast.as_ref().is_some_and(|t| matches!(t.to, To::File(_)) && t.left() > 0.5), "nobody says so");
    (w.a.st.toast, w.a.st.downloads) = (None, vec![]);
    w.a.set(move |c| *c = old.clone());
    w.wait(400);
    ok!(w, bar(&w, Island::Clock).is_none(), "not as before");
    w.close();

    w.at("from the patch notes to the setting");
    // Not there without a call, an album cover, or a style that has them.
    for (n, l) in crate::story::all().iter().flat_map(|v| v.lines.iter().map(|l| (v.number, l))) {
        let crate::story::Line::Change(c) = l else { continue };
        let Some(act) = crate::story::go(c.place) else { continue };
        w.a.act(Act::Open(What::Settings(Page::Story)), w.a.keyboard());
        w.wait(40);
        w.a.act(act.clone(), w.a.keyboard());
        w.wait(260);
        match &act {
            Act::Seek(p, row) => {
                same!(w, w.what(Slot::Sheet), Some(What::Settings(*p)));
                let found = w.a.screens[0].surface(Slot::Sheet).and_then(|s| s.page.ringed());
                ok!(w, row.is_empty() || found == Some(true), "{n} {}: {} {found:?}", c.title, c.place);
            }
            Act::Open(x) => same!(w, w.a.panel(), Some(x)),
            _ => {}
        }
    }
    w.wait(2700);
    ok!(w, w.a.st.led_to.is_none(), "it stays marked");
    w.a.act(Act::Close, w.a.keyboard());
    w.close();

    w.at("apps in groups");
    let was = w.a.st.cfg.bar.clone();
    let other = std::process::Command::new("charmap.exe").spawn();
    w.wait(2500);
    let (one, two) = ("C:\\Windows\\System32\\notepad.exe".to_string(), "C:\\Windows\\System32\\cmd.exe".to_string());
    let mine = vec![one.clone(), two.clone()];
    // Everybody new has it. Here it is turned on.
    // Without anything else on the bar there is room for all of them, whatever runs here.
    w.a.set(move |c| {
        (c.bar.pins, c.bar.grouped) = (Some(mine), false);
        c.bar.order.retain(|i| i.fixed());
    });
    w.a.act(Act::Group, w.a.keyboard());
    w.a.act(Act::SpacePin, w.a.keyboard());
    w.wait(700);
    let row = |w: &Walk| w.a.st.tasks_on(w.a.screens[0].m.id).iter().map(|t| t.id.clone()).collect::<Vec<_>>();
    same!(w, row(&w).last().cloned(), Some(smooth_core::tasks::BIN.to_string()));
    ok!(w, row(&w).contains(&smooth_core::tasks::BEFORE_FOLDERS.to_string()), "{:?}", row(&w));
    w.fits(APPS);
    let seen: Vec<String> = {
        let s = w.a.screens[0].surface(APPS).unwrap();
        s.page.order().into_iter().filter_map(|p| s.page.spot(p)).filter_map(|s| if let Act::App(x) = &s.act { Some(x.clone()) } else { None }).collect()
    };
    let own = w.a.st.tasks.iter().find(|t| !t.pinned && !t.windows.is_empty() && seen.contains(&t.id)).map(|t| t.id.clone());
    ok!(w, own.is_some(), "no program to try it with");
    if let Some(id) = own {
        let here = |w: &Walk, id: &str| w.find(APPS, |a| matches!(a, Act::App(x) if x == id));
        for pin in [true, false] {
            let (from, to) = (here(&w, &id), if pin { here(&w, &one) } else { here(&w, smooth_core::tasks::BIN) });
            w.button(true, from);
            for i in 1..=12 {
                w.move_to((from.0 + (to.0 - from.0) * i as f32 / 12.0, from.1));
                w.wait(40);
            }
            w.button(false, (to.0, from.1));
            w.wait(500);
            same!(w, w.a.st.pins().contains(&id), pin, "{:?}", row(&w));
            let (at, line) = (row(&w).iter().position(|x| *x == id), row(&w).iter().position(|x| x == smooth_core::tasks::AFTER_PINS));
            ok!(w, line.is_none() || at < line && pin || at > line && !pin, "{:?}", row(&w));
            same!(w, row(&w).last().cloned(), Some(smooth_core::tasks::BIN.to_string()));
        }
    }
    if let Ok(mut c) = other {
        let _ = c.kill();
    }
    w.a.set(move |c| c.bar = was);
    w.close();

    w.at("mail");
    ok!(w, w.a.screens[0].island(Island::Mail).is_none(), "there without an account");
    crate::render::mail(&mut w.a.st);
    w.a.dirty |= topic::ALL;
    w.wait(500);
    let post = Slot::Bar(Island::Mail);
    w.press(post, |a| matches!(a, Act::Toggle(What::Widget(Island::Mail))));
    w.wait(300);
    w.fits(post);
    w.press(post, |a| matches!(a, Act::MailOpen(Some(9))));
    w.wait(300);
    same!(w, (w.a.st.mail.open, w.a.st.mail.unread), (Some(9), 1));
    w.press(post, |a| matches!(a, Act::MailReply(true)));
    w.wait(300);
    same!(w, w.a.st.field, Some(Field::Reply));
    for c in "Yes, see you there on Saturday. I bring the tent and a cooler for everybody, and somebody else has to think of the plates".chars() {
        w.a.input(Ev::Char(c));
    }
    w.a.input(Ev::Key(VK_RETURN.0));
    w.a.input(Ev::Char('x'));
    w.a.input(Ev::Key(VK_UP.0));
    w.a.input(Ev::Key(VK_HOME.0));
    w.a.input(Ev::Char('!'));
    w.wait(300);
    let t = w.a.st.draft(Field::Reply).to_string();
    ok!(w, t.ends_with("\nx") && t.contains('!') && !t.starts_with('!') && !t.ends_with('!'), "{t:?}");
    w.fits(post);
    // Out of the answer, out of the message, and it is still there afterwards.
    w.a.input(Ev::Key(VK_ESCAPE.0));
    w.a.input(Ev::Key(VK_ESCAPE.0));
    w.wait(300);
    same!(w, (w.a.st.mail.open, w.a.st.mail.kept.get(&9).cloned()), (None, Some(t.clone())));
    w.press(post, |a| matches!(a, Act::MailOpen(Some(9))));
    same!(w, w.a.st.draft(Field::Reply).to_string(), t);
    w.press(post, |a| matches!(a, Act::MailReply(false)));
    w.press(post, |a| matches!(a, Act::MailAway(9, false)));
    w.wait(300);
    same!(w, (w.a.st.mail.open, w.a.st.mail.list.len()), (None, 6));
    // Older ones, everything that is new, and a search.
    w.press(post, |a| matches!(a, Act::MailLook));
    same!(w, w.a.st.mail.looking, true);
    w.a.st.mail.looking = false;
    for c in "lake".chars() {
        w.a.input(Ev::Char(c));
    }
    same!(w, w.a.st.draft(Field::MailFind), "lake");
    w.a.input(Ev::Key(VK_RETURN.0));
    w.wait(300);
    same!(w, w.a.st.mail.found.as_ref().map(|f| f.words.clone()), Some("lake".into()));
    w.fits(post);
    w.press(post, |a| matches!(a, Act::MailUnfind));
    w.wait(300);
    ok!(w, w.a.st.mail.found.is_none() && w.a.st.draft(Field::MailFind).is_empty(), "still searching");
    w.a.st.mail = Default::default();
    w.a.dirty |= topic::ALL;
    w.close();

    w.at("the phone");
    ok!(w, w.a.screens[0].island(Island::Phone).is_none(), "there without being asked for");
    let was = w.a.st.cfg.phone.clone();
    let notes = w.a.st.notes.clone();
    // With it the notifications are read, and those that are really there would take the place of ours.
    w.a.set(|c| c.phone.on = true);
    w.wait(900);
    let said = crate::render::phone(&mut w.a.st, true);
    w.a.st.cfg.phone.chats = true;
    w.a.dirty |= topic::ALL;
    w.wait(500);
    ok!(w, w.a.screens[0].island(Island::Phone).is_some(), "no button for it");
    // Somebody is calling: the pill has the buttons of the notification, and nothing else gets in between.
    let ring = w.a.st.notes.iter().find(|n| n.id == 75).cloned().unwrap();
    let other = w.a.st.notes.iter().find(|n| n.id == 71).cloned().unwrap();
    w.a.st.toast = None;
    w.a.toast(ring);
    w.a.toast(other.clone());
    w.wait(300);
    same!(w, w.a.st.toast.as_ref().map(|t| t.note.id), Some(75));
    w.press(Slot::Bar(Island::Pill), |a| matches!(a, Act::PhonePress(75, 1)));
    ok!(w, w.a.st.toast.is_none(), "still ringing");
    // An answer to a message starts in the pill and goes on in the panel, which opens out of it.
    let phone = Slot::Bar(Island::Pill);
    w.a.toast(smooth_platform::notify::Note { body: "Something else".into(), ..other.clone() });
    w.wait(300);
    w.press(Slot::Bar(Island::Pill), |a| matches!(a, Act::PhoneAnswer(Some(71))));
    w.wait(500);
    same!(w, (w.a.st.phone.answer, w.a.st.field), (Some(71), Some(Field::PhoneReply)));
    w.fits(phone);
    for c in "On my way".chars() {
        w.a.input(Ev::Char(c));
    }
    w.a.input(Ev::Key(VK_RETURN.0));
    same!(w, w.a.st.phone.told.clone(), Some((71, crate::phone::Told::Going)));
    w.a.phone_news(crate::phone::News::Answered(71, true));
    w.wait(300);
    same!(w, (w.a.st.phone.told.clone(), w.a.st.phone.answer, w.a.st.field), (Some((71, crate::phone::Told::Handed)), None, None));
    w.press(phone, |a| matches!(a, Act::PhoneMute(m) if m == "Messages"));
    w.a.st.toast = None;
    w.a.toast(smooth_platform::notify::Note { body: "Nobody sees this".into(), ..other.clone() });
    ok!(w, w.a.st.toast.is_none(), "muted, and still there");
    w.press(phone, |a| matches!(a, Act::PhoneMute(m) if m == "Messages"));
    w.a.st.cfg.phone.hide = true;
    w.a.toast(smooth_platform::notify::Note { body: "Nor this".into(), ..other });
    let t = w.a.st.toast.take().map(|t| format!("{}{}", t.note.title, t.note.body)).unwrap_or_default();
    ok!(w, t.contains("Messages") && !t.contains("Mara") && !t.contains("Nor"), "{t:?}");
    // One chat, a message that nobody confirms, and one that fails.
    w.press(phone, |a| matches!(a, Act::PhoneTab(crate::phone::PhoneTab::Chats)));
    w.wait(300);
    w.fits(phone);
    w.press(phone, |a| matches!(a, Act::PhoneChat(Some(p)) if p == "Mara"));
    let chat = |r| crate::phone::News::Engine(smooth_platform::phone::Event::Chat("Mara".into(), r));
    let sent = |o| crate::phone::News::Engine(smooth_platform::phone::Event::Sent("Mara".into(), o));
    w.a.phone_news(chat(Ok(said)));
    w.wait(300);
    w.fits(phone);
    w.a.set_field(Some(Field::PhoneReply));
    for c in "Yes".chars() {
        w.a.input(Ev::Char(c));
    }
    w.wait(300);
    w.press(phone, |a| matches!(a, Act::PhoneSend));
    same!(w, w.a.st.phone.sending.clone(), Some(crate::phone::Told::Going));
    w.a.phone_news(sent(smooth_platform::phone::Outcome::Failed("No".into())));
    same!(w, w.a.st.draft(Field::PhoneReply), "Yes");
    w.a.phone_news(sent(smooth_platform::phone::Outcome::Unsure));
    ok!(w, w.a.st.draft(Field::PhoneReply).is_empty(), "it would be sent twice");
    w.wait(300);
    w.fits(phone);
    w.a.input(Ev::Key(VK_ESCAPE.0));
    ok!(w, w.a.st.phone.chat.is_none(), "still in the chat");
    // Whoever fits what is typed, without a phone behind it: Down goes to the next one, and Enter calls.
    w.press(phone, |a| matches!(a, Act::PhoneTab(crate::phone::PhoneTab::Calls)));
    w.wait(300);
    w.fits(phone);
    w.a.set_field(Some(Field::PhoneFind));
    for c in "le".chars() {
        w.a.input(Ev::Char(c));
    }
    w.wait(300);
    w.fits(phone);
    same!(w, w.a.phone_choice().map(|c| c.0), Some("Lena Fischer".to_string()));
    // Phone Link is asked for a name when somebody presses that, and never before.
    ok!(w, w.a.st.phone.looking.is_none(), "it asks while somebody types");
    w.press(phone, |a| matches!(a, Act::PhoneAsk));
    ok!(w, w.a.st.phone.looking.as_deref() == Some("le"), "the button does nothing");
    w.a.phone_news(crate::phone::News::Engine(smooth_platform::phone::Event::Found("le".into(), vec![], 1)));
    w.wait(300);
    ok!(w, w.a.st.phone.looking.is_none() && w.a.st.phone.looked.is_some(), "it goes on looking");
    w.press(phone, |a| matches!(a, Act::PhoneLine(_, n) if n == "3015550143"));
    same!(w, w.a.phone_choice(), Some(("Lena Fischer".to_string(), "3015550143".to_string())));
    w.a.input(Ev::Key(VK_DOWN.0));
    w.wait(200);
    ok!(w, w.a.phone_choice().is_some_and(|c| c.0 != "Lena Fischer"), "still the first one");
    w.a.input(Ev::Key(VK_UP.0));
    w.a.input(Ev::Key(VK_RETURN.0));
    w.wait(300);
    ok!(w, w.a.st.phone.call.as_ref().is_some_and(|c| c.name == "Lena Fischer" && c.number == "3015550143"), "nobody is called");
    w.fits(phone);
    let live = |stage, can: &[smooth_core::phone::Part]| crate::phone::News::Engine(smooth_platform::phone::Event::Call(smooth_platform::phone::Live { stage, muted: false, can: can.to_vec() }));
    {
        use smooth_core::phone::Part;
        use smooth_platform::phone::Stage;
        // While one is there no other can begin.
        w.a.act(Act::PhoneCall("Mara".into(), "1".into()), w.a.keyboard());
        ok!(w, w.a.st.phone.call.as_ref().is_some_and(|c| c.name == "Lena Fischer"), "two calls at once");
        w.a.phone_news(live(Stage::On(5), &[Part::End, Part::Mute, Part::Move]));
        w.wait(300);
        w.fits(phone);
        w.press(phone, |a| matches!(a, Act::PhoneKeys));
        w.wait(200);
        w.press(phone, |a| matches!(a, Act::PhoneKey('5')));
        w.fits(phone);
        same!(w, w.a.st.phone.call.as_ref().map(|c| c.typed.clone()), Some("5".to_string()));
        ok!(w, w.a.screens[0].island(Island::Phone).is_some(), "the bar does not show the call");
        w.a.phone_news(live(Stage::Over, &[]));
        w.wait(300);
        ok!(w, w.a.st.phone.call.is_none(), "still on a call");
        same!(w, w.a.st.phone.book.calls.first().map(|c| c.name.clone()), Some("Lena Fischer".to_string()));
    }
    // Whom a new message goes to is found in the same way.
    w.press(phone, |a| matches!(a, Act::PhoneTab(crate::phone::PhoneTab::Chats)));
    w.press(phone, |a| matches!(a, Act::PhoneNew));
    w.wait(300);
    for c in "alex".chars() {
        w.a.input(Ev::Char(c));
    }
    w.a.input(Ev::Key(VK_RETURN.0));
    w.wait(300);
    same!(w, (w.a.st.phone.chat.as_ref().map(|c| c.0.clone()), w.a.st.phone.to.clone(), w.a.st.field), (Some("Alex Lee".to_string()), Some("3015550133".to_string()), Some(Field::PhoneReply)));
    w.fits(phone);
    // Something in the way says so, with a button that helps.
    w.press(phone, |a| matches!(a, Act::PhoneTab(crate::phone::PhoneTab::Calls)));
    w.a.st.phone.may_call = false;
    w.a.dirty |= topic::PHONE | topic::SIZE;
    w.wait(300);
    w.fits(phone);
    ok!(w, w.a.screens[0].surface(phone).is_some_and(|s| s.page.out.spots.iter().any(|x| matches!(&x.act, Act::Url(u) if u.ends_with("privacy-phonecalls")))), "no way to the settings of Windows");
    w.a.st.phone.may_call = true;
    w.a.st.drafts.remove(&Field::PhoneFind);
    w.close();
    w.wait(500);
    // From its own button.
    let phone = Slot::Bar(Island::Phone);
    w.press(phone, |a| matches!(a, Act::Toggle(What::Widget(Island::Phone))));
    w.wait(300);
    same!(w, w.a.panel().cloned(), Some(What::Widget(Island::Phone)));
    w.fits(phone);
    w.close();
    w.a.set(move |c| c.phone = was);
    (w.a.st.phone, w.a.st.notes, w.a.st.toast) = (Default::default(), notes, None);
    w.a.dirty |= topic::ALL;
    w.close();
    w.wait(300);

    w.at("a bar at the side");
    let was = w.rect(Slot::Bar(Island::Pill));
    for left in [true, false] {
        use smooth_core::config::Edge;
        // Once with panels that come out of the bar, once with panels next to it.
        w.a.set(move |c| (c.bar.edge, c.bar.floating_panels) = (if left { Edge::Left } else { Edge::Right }, !left));
        w.wait(700);
        let at = |i: Island| if left { Slot::Bar(i) } else { Slot::Pop };
        let c = w.a.screens[0].ctx;
        for s in [APPS, STATUS, Slot::Bar(Island::Pill)] {
            w.fits(s);
            let r = w.rect(s);
            ok!(w, if left { r.right() < 100.0 } else { r.x > c.w - 100.0 }, "{s:?} {r:?} is not at the side");
        }
        let button = w.find(APPS, start);
        w.click(button);
        same!(w, w.what(at(Island::Apps)), Some(What::Start));
        w.wait(300);
        w.fits(at(Island::Apps));
        let (r, b) = (w.rect(at(Island::Apps)), w.rect(APPS));
        ok!(w, if left { r.x < 20.0 && r.w > 300.0 } else { r.right() <= b.x }, "Start {r:?} covers the bar {b:?}");
        w.close();
        for (p, own) in [(What::Home, Island::Pill), (What::Quick(Quick::Main), Island::Status), (What::Settings(Page::Bar), Island::Pill)] {
            w.a.act(Act::Open(p.clone()), w.a.keyboard());
            w.wait(400);
            let slot = if matches!(p, What::Settings(_)) { Slot::Sheet } else { at(own) };
            same!(w, w.what(slot), Some(p));
            w.fits(slot);
            if slot == Slot::Sheet {
                w.press(slot, |a| matches!(a, Act::Close));
            }
            w.close();
        }
    }
    w.a.set(|c| (c.bar.edge, c.bar.floating_panels) = (smooth_core::config::Edge::Bottom, false));
    w.wait(700);
    same!(w, w.rect(Slot::Bar(Island::Pill)), was, "it did not come back");

    w.at("bubbles all around the screen");
    {
        use smooth_core::config::Edge;
        let usual = w.a.st.cfg.bar.clone();
        // As somebody does it in the settings: choose a part, then where it goes.
        w.a.act(Act::Open(What::Settings(Page::Bar)), w.a.keyboard());
        w.wait(600);
        w.press(Slot::Sheet, |a| matches!(a, Act::Piece(Island::Pill)));
        w.press(Slot::Sheet, |a| matches!(a, Act::PieceEdge(Edge::Top)));
        w.wait(900);
        w.press(Slot::Sheet, |a| matches!(a, Act::Piece(Island::Status)));
        w.press(Slot::Sheet, |a| matches!(a, Act::PieceEdge(Edge::Right)));
        w.wait(900);
        w.press(Slot::Sheet, |a| matches!(a, Act::Close));
        w.close();
        let c = w.a.screens[0].ctx;
        let (pill, status, apps) = (w.rect(Slot::Bar(Island::Pill)), w.rect(STATUS), w.rect(APPS));
        ok!(w, pill.y < 60.0 && status.x > c.w - 80.0 && apps.y > c.h - 100.0, "{pill:?} {status:?} {apps:?}");
        for (what, own) in [(What::Home, Island::Pill), (What::Quick(Quick::Main), Island::Status)] {
            w.a.act(Act::Toggle(what.clone()), w.a.keyboard());
            w.wait(500);
            let slot = [Slot::Pop, Slot::Bar(own)].into_iter().find(|s| w.what(*s) == Some(what.clone()));
            ok!(w, slot.is_some(), "{what:?} did not open");
            if let Some(s) = slot {
                w.fits(s);
                let r = w.rect(s);
                ok!(w, if what == What::Home { r.y < 80.0 } else { r.right() > c.w - 80.0 }, "{what:?} {r:?} is not at its edge");
            }
            w.close();
        }
        // Dragged across the screen: close to the top it turns to that, still in the air. Only where that is wanted.
        let from = w.find(Slot::Bar(Island::Clock), |a| !matches!(a, Act::None));
        let pull = |w: &mut Walk| {
            w.move_to(from);
            w.button(true, from);
            for i in 1..=10 {
                let t = i as f32 / 10.0;
                w.move_to((from.0 + (c.w * 0.25 - from.0) * t, from.1 + (20.0 - from.1) * t));
                w.wait(30);
            }
        };
        w.a.set(|c| c.bar.movable = false);
        pull(&mut w);
        ok!(w, w.a.shown.held.is_none(), "it was dragged all the same");
        w.button(false, (c.w * 0.25, 20.0));
        w.a.set(|c| c.bar.movable = true);
        w.close();
        pull(&mut w);
        ok!(w, w.a.shown.held.is_some() && w.a.st.cfg.bar.edge_of(Island::Clock) == Edge::Top, "{:?}", w.a.shown.held);
        let r = w.rect(Slot::Bar(Island::Clock));
        ok!(w, (r.cx() - c.w * 0.25).abs() < r.w && r.y < 60.0, "it is not under the pointer: {r:?}");
        w.button(false, (c.w * 0.25, 20.0));
        w.wait(900);
        same!(w, w.a.st.cfg.bar.edge_of(Island::Clock), Edge::Top);
        ok!(w, w.rect(Slot::Bar(Island::Clock)).y < 60.0, "{:?}", w.rect(Slot::Bar(Island::Clock)));
        w.close();
        // One bar for everything, over the whole width.
        w.a.set(|c| {
            c.bar.put_together();
            (c.bar.whole, c.bar.arrange) = (true, Arrange::Sides);
        });
        w.wait(900);
        for s in [APPS, STATUS, Slot::Bar(Island::Pill)] {
            w.fits(s);
        }
        w.a.act(Act::Toggle(What::Home), w.a.keyboard());
        w.wait(500);
        // Out of the bar here, too, and with a way back to it.
        same!(w, (w.what(Slot::Bar(Island::Pill)), w.a.st.grown.clone()), (Some(What::Home), Some((What::Home, Edge::Bottom))));
        w.fits(Slot::Bar(Island::Pill));
        w.press(Slot::Bar(Island::Pill), |a| matches!(a, Act::Close));
        w.wait(500);
        same!(w, (w.a.panel(), w.a.st.grown.clone()), (None, None));
        w.close();
        w.a.set(move |c| c.bar = usual);
        w.wait(900);
        same!(w, w.rect(Slot::Bar(Island::Pill)), was, "not as it was");
    }

    w.at("a part dragged in the picture of the screen");
    {
        let usual = w.a.st.cfg.bar.clone();
        w.a.act(Act::Open(What::Settings(Page::Bar)), w.a.keyboard());
        w.wait(700);
        let part = |w: &Walk, i: Island| w.find(Slot::Sheet, |a| matches!(a, Act::Piece(x) if *x == i));
        let pull = |w: &mut Walk, from: (f32, f32), to: (f32, f32)| {
            w.move_to(from);
            w.button(true, from);
            for i in 1..=8 {
                let t = i as f32 / 8.0;
                w.move_to((from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t));
                w.wait(20);
            }
            ok!(w, w.a.st.piece_at.is_some() && w.a.st.piece_to.get().is_some(), "it does not hang on the pointer");
            w.button(false, to);
            w.wait(700);
        };
        let (from, to) = (part(&w, Island::Clock), part(&w, Island::Apps));
        pull(&mut w, from, (to.0 + 5.0, to.1));
        ok!(w, w.a.st.cfg.bar.bubbles().iter().any(|b| b.ends_with(&[Island::Apps, Island::Clock])), "{:?}", w.a.st.cfg.bar.bubbles());
        ok!(w, w.a.st.piece_at.is_none() && w.a.st.piece == Some(Island::Clock), "it is still in the air");
        let (a, b) = (w.rect(APPS), w.rect(Slot::Bar(Island::Clock)));
        ok!(w, (b.x - a.right()).abs() < 2.0, "{a:?} {b:?} are not on the same glass");
        // And out of it, to one of the five places.
        w.a.set(|c| c.bar.arrange = Arrange::Sides);
        w.wait(400);
        let from = part(&w, Island::Clock);
        pull(&mut w, from, (from.0, from.1 - 40.0));
        ok!(w, !w.a.st.cfg.bar.shares(Island::Clock), "{:?}", w.a.st.cfg.bar.bubbles());
        w.a.set(move |c| c.bar = usual);
        w.a.act(Act::Close, w.a.keyboard());
        w.close();
    }

    w.at("typing into the search");
    {
        w.a.act(Act::Open(What::Search), w.a.keyboard());
        w.wait(500);
        let top = w.rect(Slot::Pop);
        for q in ["n", "no", "not", "notep", "zzzz", ""] {
            w.a.st.drafts.insert(Field::Search, TextBox::new(q));
            w.a.edited(Field::Search);
            w.wait(90);
            let r = w.rect(Slot::Pop);
            same!(w, (r.x, r.y, r.w), (top.x, top.y, top.w), "the line moves at {q:?}");
            // It grows downwards from the line, which is painted at its upper end.
            ok!(w, w.a.screens[0].surface(Slot::Pop).is_some_and(|s| s.glass.anchor() == (0.5, 0.0)), "it hangs at its lower end");
        }
        w.close();
    }

    w.at("the pointer in the settings, however far they are scrolled");
    {
        use smooth_core::config::{Burst, Moment, Pointer};
        use smooth_core::pointer::Form;
        let was = w.a.st.cfg.look.clone();
        w.a.act(Act::Open(What::Settings(Page::Look)), w.a.keyboard());
        w.a.st.pointer_more = true;
        w.a.dirty |= topic::VIEW;
        w.wait(700);
        let labels = |w: &Walk| -> Vec<String> { w.a.screens[0].surface(Slot::Sheet).map_or(vec![], |s| s.page.order().into_iter().filter_map(|p| s.page.spot(p).map(|s| s.label.clone())).collect()) };
        let all = labels(&w);
        ok!(w, ["White pointer", "Accent pointer", "Crosshair", "Dot", "Confetti", "Puff"].iter().all(|l| all.iter().any(|x| x == l)), "{all:?}");
        let mut y = 0.0;
        while y < 1500.0 {
            let _ = w.a.screens[0].with(&w.a.st, w.a.motion, Slot::Sheet, |cx, s| {
                let what = s.what.clone();
                s.page.scroll(cx, &what, 170.0)
            });
            w.wait(120);
            same!(w, labels(&w).len(), all.len(), "scrolled by {y}");
            y += 170.0;
        }
        // Each does what it says, whether it could be seen before or not.
        for (name, is) in [("Crosshair", Form::Crosshair), ("Pen", Form::Pen), ("Arrow", Form::Arrow)] {
            let act = w.a.screens[0].surface(Slot::Sheet).and_then(|s| s.page.order().into_iter().filter_map(|p| s.page.spot(p)).find(|s| s.label == name).map(|s| s.act.clone()));
            w.a.act(act.unwrap_or(Act::None), w.a.keyboard());
            w.wait(150);
            same!(w, w.a.st.cfg.look.pointer_form, is);
        }
        ok!(w, w.a.st.cfg.look.pointer != Pointer::Windows, "a shape and the pointer of Windows");
        w.a.act(Act::Moment(Moment::Double), w.a.keyboard());
        w.a.act(Act::Effect(Burst::Hearts), w.a.keyboard());
        w.wait(200);
        same!(w, w.a.st.cfg.look.effects.double, Burst::Hearts);
        w.a.set(move |c| c.look = was);
        w.a.st.pointer_more = false;
        w.a.act(Act::Close, w.a.keyboard());
        w.close();
    }

    w.at("effects around the pointer");
    {
        use smooth_core::config::{Burst, Tones, Trail};
        let at = |x: i32| (w.a.screens[0].m.x + 300 + x, w.a.screens[0].m.y + 300);
        let all = [at(0), at(40), at(200)];
        w.a.set(|c| c.look.effects.tones = Tones::Colorful);
        for b in Burst::ALL {
            w.a.burst(*b, all[0]);
            w.wait(40);
        }
        for t in Trail::ALL {
            for i in 0..12 {
                let c = crate::views::look::tones(&w.a.st);
                let r = w.a.screens[0].fx.trail(smooth_compose::fx::Trail::ALL[*t as usize], (300.0 + i as f32 * 25.0, 300.0 + (i % 3) as f32 * 9.0), &c);
                ok!(w, r.is_ok(), "{t:?} {r:?}");
                w.wait(8);
            }
        }
        w.wait(1600);
        ok!(w, w.a.screens[0].fx.tick(Instant::now()).is_none(), "something is left of them");
        // As the mouse tells it.
        w.a.set(|c| (c.look.effects.click, c.look.effects.hold) = (Burst::Ripple, Burst::Hearts));
        w.wait(300);
        w.a.set(|c| c.look.effects = Default::default());
        w.wait(200);
    }

    w.at("the menu of the desktop");
    w.a.st.desk = Some(smooth_platform::desk::Click { x: 500, y: 400, look: smooth_platform::desk::Look { files: true, ..Default::default() } });
    let here = w.a.screens[0].m.id;
    w.a.open_menu(What::Menu(Menu::Desk(None)), here, 500.0, 400.0);
    w.wait(400);
    w.fits(Slot::Menu);
    // Below the pointer, or above it where there is no room.
    let r = w.rect(Slot::Menu);
    ok!(w, (r.x - 500.0).abs() < 1.0 && r.y <= 401.0 && r.bottom() >= 399.0, "{r:?}");
    w.press(Slot::Menu, |a| matches!(a, Act::Open(What::Menu(Menu::Desk(Some(DeskPage::View))))));
    same!(w, w.what(Slot::Menu), Some(What::Menu(Menu::Desk(Some(DeskPage::View)))));
    w.fits(Slot::Menu);
    w.a.close_menu();
    w.wait(300);
    ok!(w, w.what(Slot::Menu).is_none(), "still open");
    w.close();
    // The real thing, where there is a desktop to click on.
    {
        use windows::Win32::Foundation::POINT;
        use windows::Win32::UI::Input::KeyboardAndMouse::*;
        use windows::Win32::UI::WindowsAndMessaging::*;
        let m = &w.a.screens[0].m;
        let p = POINT { x: m.x + m.w * 7 / 10, y: m.y + m.h * 4 / 10 };
        let there = || unsafe {
            let h = GetAncestor(WindowFromPoint(p), GA_ROOT);
            let mut b = [0u16; 64];
            let n = GetClassNameW(h, &mut b) as usize;
            (h, String::from_utf16_lossy(&b[..n]))
        };
        let mut class = there().1;
        for _ in 0..6 {
            println!("under the pointer: {class}");
            // Whatever runs this test has a window of its own.
            if !matches!(class.as_str(), "CASCADIA_HOSTING_WINDOW_CLASS" | "ConsoleWindowClass" | "Notepad" | "CabinetWClass") {
                break;
            }
            let _ = unsafe { ShowWindow(there().0, SW_MINIMIZE) };
            w.wait(800);
            class = there().1;
        }
        if matches!(class.as_str(), "Progman" | "WorkerW") {
            smooth_platform::desk::start(w.a.link.post(crate::jobs::Msg::Desk));
            let click = |f| INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dwFlags: f, ..Default::default() } } };
            // As long as a hand holds it. Let go alone it must not get to Windows, which would open its own menu then.
            unsafe {
                let _ = SetCursorPos(p.x, p.y);
                SendInput(&[click(MOUSEEVENTF_RIGHTDOWN)], size_of::<INPUT>() as i32);
            }
            w.wait(400);
            unsafe { SendInput(&[click(MOUSEEVENTF_RIGHTUP)], size_of::<INPUT>() as i32) };
            w.wait(2100);
            for _ in 0..10 {
                if w.what(Slot::Menu).is_none() {
                    w.wait(500);
                }
            }
            let other = unsafe { FindWindowW(windows::core::w!("#32768"), None) }.is_ok_and(|h| unsafe { IsWindowVisible(h) }.as_bool());
            ok!(w, !other, "the menu of Windows is there as well");
            same!(w, w.what(Slot::Menu), Some(What::Menu(Menu::Desk(None))), "a click on the desktop does nothing");
            println!("the desktop: {:?}", w.a.st.desk);
            smooth_platform::desk::stop();
            w.a.close_menu();
            w.wait(300);
        }
        w.close();
    }
    if !w.bad.is_empty() {
        let bad = w.bad.join(" | ");
        panic!("{} things: {bad}", w.bad.len());
    }
}

/// How long the things take that somebody does all the time. It only tells; nothing depends on it.
#[test]
#[ignore]
fn tells_how_fast_it_is() {
    let mut w = Walk::new();
    let sys = |n: &str| format!("C:\\Windows\\System32\\{n}.exe");
    w.a.set(|c| c.bar.pins = Some(["notepad", "mspaint", "cmd", "taskmgr", "charmap", "mmc", "regedt32", "msinfo32"].map(sys).to_vec()));
    w.a.set(|c| (c.bar.magnify, c.bar.labels, c.bar.previews) = (true, false, false));
    w.a.after(Tick::Windows, 0);
    w.wait(2500);
    let r = w.rect(APPS);
    let mut out = format!("{} apps; ", w.a.st.tasks.len());
    let mut all = vec![];
    for turn in 0..6 {
        let n = (r.w / 3.0) as i32;
        for i in 0..n {
            let i = if turn % 2 == 0 { i } else { n - 1 - i };
            let t = Instant::now();
            w.move_to((r.x + 2.0 + i as f32 * 3.0, r.cy()));
            w.a.settle();
            all.push(t.elapsed().as_secs_f64() * 1000.0);
            std::thread::sleep(Duration::from_millis(4));
        }
        w.move_to((300.0, 300.0));
        w.wait(200);
    }
    all.sort_by(f64::total_cmp);
    let sum: f64 = all.iter().sum();
    out += &format!("moving over them: {:.2} ms each, 90% {:.2}, worst {:.2}; ", sum / all.len() as f64, all[all.len() * 9 / 10], all[all.len() - 1]);
    for (name, what) in [("Start", What::Start), ("Home", What::Home), ("Quick", What::Quick(Quick::Main)), ("Look", What::Settings(Page::Look)), ("Bar", What::Settings(Page::Bar)), ("Switcher", What::Switcher)] {
        let mut v = vec![];
        for _ in 0..4 {
            let t = Instant::now();
            w.a.open(what.clone(), None, None);
            w.a.settle();
            v.push(t.elapsed().as_secs_f64() * 1000.0);
            w.wait(500);
            w.close();
        }
        out += &format!("{name} {:.1}/{:.1} ms; ", v[0], v[1..].iter().sum::<f64>() / 3.0);
    }
    w.a.open(What::Settings(Page::Look), None, None);
    w.wait(700);
    let time = |w: &mut Walk, n: usize, mut f: Box<dyn FnMut(&mut Walk, usize)>| {
        let mut v = vec![];
        for i in 0..n {
            let t = Instant::now();
            f(w, i);
            w.a.settle();
            v.push(t.elapsed().as_secs_f64() * 1000.0);
            std::thread::sleep(Duration::from_millis(6));
        }
        v.sort_by(f64::total_cmp);
        format!("{:.2}/{:.2} ms; ", v.iter().sum::<f64>() / n as f64, v[n * 9 / 10])
    };
    let s = w.rect(Slot::Sheet);
    let grip = (s.x + s.w * 0.62, s.y + 34.0);
    w.move_to(grip);
    w.button(true, grip);
    out += "settings: dragged ";
    out += &time(&mut w, 60, Box::new(move |w, i| w.move_to((grip.0 + (i as f32 * 0.2).sin() * 60.0, grip.1 - i as f32))));
    w.button(false, grip);
    w.wait(300);
    out += &format!("(from {s:?} to {:?}) ", w.rect(Slot::Sheet));
    out += "a slider ";
    w.a.grab = crate::input::Grab::Slide(Slide::Round, Rect::default(), false);
    out += &time(&mut w, 30, Box::new(|w, i| w.a.slide_to(&Slide::Round, 0.4 + 0.01 * i as f32)));
    out += "opacity ";
    out += &time(&mut w, 30, Box::new(|w, i| w.a.slide_to(&Slide::Tint, 0.4 + 0.01 * i as f32)));
    w.a.let_go();
    out += "bursts ";
    out += &time(&mut w, 40, Box::new(|w, i| w.a.burst(smooth_core::config::Burst::ALL[1 + i % 7], (500, 400))));
    out += "trail ";
    out += &time(&mut w, 60, Box::new(|w, i| {
        let c = [smooth_core::color::Color::WHITE];
        let _ = w.a.screens[0].fx.trail(smooth_compose::fx::Trail::ALL[1 + i % 4], (300.0 + i as f32 * 8.0, 400.0), &c);
    }));
    out += "styled ";
    out += &time(&mut w, 1, Box::new(|w, _| w.a.restyle()));
    out += "painted again ";
    out += &time(&mut w, 20, Box::new(|w, _| w.a.dirty |= topic::ALL));
    w.close();
    w.a.act(Act::Close, w.a.keyboard());
    w.a.st.piece = Some(Island::Status);
    out += "to another edge ";
    out += &time(&mut w, 8, Box::new(|w, i| {
        use smooth_core::config::Edge;
        w.a.act(Act::PieceEdge([Edge::Top, Edge::Right, Edge::Left, Edge::Bottom][i % 4]), w.a.keyboard())
    }));
    println!("::notice::{out}");
}
