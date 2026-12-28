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
    fn find(&self, slot: Slot, is: impl Fn(&Act) -> bool) -> (f32, f32) {
        let s = self.a.screens[0].surface(slot).unwrap_or_else(|| panic!("{}: no {slot:?}", self.step));
        let p = s.page.order().into_iter().find(|p| s.page.spot(*p).is_some_and(|s| is(&s.act))).unwrap_or_else(|| panic!("{}: nothing to press on {:?}", self.step, s.what));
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
    w.press(STATUS, |a| matches!(a, Act::Toggle(What::Home)));
    same!(w, (w.what(STATUS), w.a.screens[0].grown), (Some(What::Home), Some(Island::Status)));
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
    w.a.st.downloads = vec![Download { name: "a.zip".into(), have: 5_000_000, total: Some(9_000_000), speed: 1e6, done: false, place: String::new() }];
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
        v.extend([What::Home, What::Start, What::Clips, What::Emoji, What::Calc, What::Notes, What::Spaces, What::Weather]);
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
    for (island, s) in [Island::Status, Island::Pill, Island::Apps].map(|i| (i, Slot::Bar(i))) {
        let round = {
            let s = w.a.screens[0].surface(s).unwrap();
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
    w.a.st.notes = (0..9).map(|i| smooth_platform::notify::Note { id: i, app: "App".into(), aumid: String::new(), title: format!("Title {i}"), body: "Words".into(), at: 0, face: None, link: None }).collect();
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

    w.at("emoji");
    w.a.set(|c| c.emoji = Default::default());
    w.a.open(What::Emoji, None, None);
    w.wait(500);
    w.fits(pill);
    same!(w, (w.a.st.field, w.a.st.picker.split, w.a.st.picker.found[0].as_str()), (Some(Field::Emoji), 0, "😀"));
    "rocket".chars().for_each(|c| w.a.input(Ev::Char(c)));
    w.wait(200);
    same!(w, w.a.st.picker.found.first().map(String::as_str), Some("🚀"));
    w.a.act(Act::PickMore(0), w.a.keyboard());
    w.a.act(Act::PickMore(0), w.a.keyboard());
    w.wait(200);
    same!(w, w.a.st.picker.gathered.as_str(), "🚀🚀");
    // Escape empties the search first.
    w.a.input(Ev::Key(VK_ESCAPE.0));
    w.wait(200);
    same!(w, (w.a.panel(), w.a.st.draft(Field::Emoji)), (Some(&What::Emoji), ""));
    w.press(pill, |a| matches!(a, Act::PickGroup(4)));
    ok!(w, w.a.st.picker.found.iter().any(|e| e == "🍕"));
    w.press(pill, |a| matches!(a, Act::PickTone));
    same!(w, w.a.st.cfg.emoji.tone, 1);
    let at = w.find(pill, |a| matches!(a, Act::Pick(3)));
    w.move_to(at);
    w.wait(100);
    same!(w, w.a.st.picker.selected, 3, "the pointer chooses nothing");
    w.a.input(Ev::Key(VK_DOWN.0));
    same!(w, w.a.st.picker.selected, 12);
    w.press(pill, |a| matches!(a, Act::PickTab(Shelf::Faces)));
    let face = w.a.st.picker.found[5].clone();
    w.press(pill, |a| matches!(a, Act::Pick(5)));
    ok!(w, w.a.panel().is_none(), "it stays open");
    same!(w, (w.a.st.cfg.emoji.recent.clone(), w.a.st.cfg.emoji.faces.clone()), (vec!["🚀".to_string()], vec![face]));
    w.at("GIFs");
    w.a.open(What::Emoji, None, None);
    w.wait(400);
    same!(w, (w.a.st.picker.split, w.a.st.picker.found[0].as_str()), (1, "🚀"), "what was used is not the first");
    w.press(pill, |a| matches!(a, Act::PickTab(Shelf::Gifs)));
    if option_env!("SMOOTH_GIF_KEY").is_none_or(str::is_empty) {
        same!(w, (w.a.st.field, w.a.st.has_gif_key()), (Some(Field::GifKey), false));
        "abcdefgh123".chars().for_each(|c| w.a.input(Ev::Char(c)));
        w.a.input(Ev::Key(VK_RETURN.0));
        w.wait(200);
        same!(w, (w.a.st.field, w.a.st.cfg.emoji.key.as_str()), (Some(Field::Emoji), "abcdefgh123"));
    }
    let gif = |i: usize| smooth_core::gif::Gif { small: format!("https://static.klipy.com/{i}"), full: String::new(), ratio: 0.6 + 0.1 * i as f32, name: "GIF".into() };
    w.a.gifs_here(String::new(), Ok((0..6).map(gif).collect()));
    w.wait(200);
    w.fits(pill);
    let frame = |c: u8| (smooth_platform::image::Pixels { w: 8, h: 5, bgra: vec![c; 160] }, 60);
    w.a.film_here(gif(0).small, vec![frame(90), frame(200), frame(255)]);
    let mut seen = vec![];
    let end = Instant::now() + Duration::from_secs(6);
    while Instant::now() < end && ![0, 1, 2].iter().all(|i| seen.contains(i)) {
        w.wait(16);
        seen.extend(w.a.st.picker.film.as_ref().map(|f| f.at));
    }
    ok!(w, [0, 1, 2].iter().all(|i| seen.contains(i)), "it does not move: {seen:?}");
    // One picture after the other has to be quick, or everything else waits.
    let mut took: Vec<f64> = (0..20)
        .map(|_| {
            let t = Instant::now();
            w.a.film_goes_on();
            w.a.settle();
            t.elapsed().as_secs_f64() * 1000.0
        })
        .collect();
    took.sort_by(f64::total_cmp);
    ok!(w, took[10] < 25.0, "a picture takes {:.1} ms, at best {:.1}, at worst {:.1}; it went {seen:?}", took[10], took[0], took[19]);
    w.close();
    ok!(w, w.a.st.picker.gifs.is_empty() && w.a.st.picker.film.is_none(), "GIFs are kept");
    w.a.set(|c| c.emoji = Default::default());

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
    for (name, what) in [("Start", What::Start), ("Home", What::Home), ("Quick", What::Quick(Quick::Main)), ("Look", What::Settings(Page::Look)), ("Bar", What::Settings(Page::Bar)), ("Emoji", What::Emoji), ("Switcher", What::Switcher)] {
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
    // From one emoji to the next, and to another group.
    w.a.open(What::Emoji, None, None);
    w.wait(800);
    for (name, act) in [("next emoji", None), ("group", Some(5)), ("group again", Some(2))] {
        let mut v: Vec<f64> = (0..12)
            .map(|i| {
                let t = Instant::now();
                match act {
                    None => w.a.input(Ev::Key(VK_RIGHT.0)),
                    Some(g) => w.a.act(Act::PickGroup(g + i % 2), w.a.keyboard()),
                }
                w.a.settle();
                let ms = t.elapsed().as_secs_f64() * 1000.0;
                w.wait(60);
                ms
            })
            .collect();
        v.sort_by(f64::total_cmp);
        out += &format!("{name} {:.1}, worst {:.1} ms; ", v[6], v[11]);
    }
    w.close();
    println!("::notice::{out}");
}
