//! Draws any view into a file, without touching the screen: `smooth --render home out.png`.
//! Used to look at the interface while working on it, and for the pictures in the docs.
use crate::state::*;
use crate::ui::*;
use crate::{layout, views};
use smooth_compose::{Bitmap, Gfx, Painter};
use smooth_core::agents::{Agent, Phase};
use smooth_core::color::{rgb, Color, Palette};
use smooth_core::config::{Edge, Agents, Config, Island, Layer, Side};
use smooth_core::date::Date;
use smooth_core::edit::TextBox;
use smooth_core::feeds::{Sky, Town, Weather};
use smooth_core::i18n::tr;
use smooth_core::ics::Event;
use smooth_core::map;
use smooth_core::release::{Note, Release, Version};
use smooth_core::removal::{Entry, Remove};
use smooth_core::stash::{Picture, Sort, StashKind};
use smooth_core::store::{OwnEvent, Todo};
use smooth_core::tasks::Task;
use smooth_core::usage::{Plan, Window};
use smooth_core::{rect, Rect};
use smooth_platform as os;
use smooth_platform::image::Pixels;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::core::Result;
use windows::Win32::System::WinRT::*;

/// `what out.png [light] [en|pl|ru|…] [scale=1.5] [wall=picture.jpg] [accent=#rrggbb] [edge=left] [with=home]`
/// `with`: the panel that is open next to the bar.
/// With an accent the picture is used as it is, so that several views can be put back into one scene.
pub fn run(args: &[String]) -> Result<()> {
    unsafe {
        RoInitialize(RO_INIT_SINGLETHREADED)?;
        let _queue = CreateDispatcherQueueController(DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA })?;
        let has = |f: &str| args.iter().any(|a| a == f);
        let val = |f: &str| args.iter().find_map(|a| a.strip_prefix(f)?.strip_prefix('='));
        smooth_core::i18n::set_language(args.iter().find(|a| smooth_core::i18n::find(a).is_some()).map_or("en", |a| a.as_str()));
        let gfx = Gfx::new()?;
        gfx.shared.set_locale(smooth_core::i18n::tag());
        let scale: f32 = val("scale").and_then(|s| s.parse().ok()).unwrap_or(1.0);
        gfx.shared.used_at(scale);
        let mut st = demo(!has("light"), val("wall"), val("accent").and_then(Color::parse));
        let name = args.first().map_or("bar", |s| s.as_str());
        if name == "layers" {
            let dir = std::path::PathBuf::from(args.get(1).map_or(".", |s| s.as_str()));
            let names: Vec<_> = args[2.min(args.len())..].iter().filter(|a| *a != "light" && smooth_core::i18n::find(a).is_none() && !a.contains('=')).collect();
            // Sharp enough to be seen from up close.
            crate::icons::SIZE.store(256, std::sync::atomic::Ordering::Relaxed);
            let picture = |f: &str| val(f).and_then(|p| os::image::load(p, 512).ok()).map(|p| Bitmap::new(p.w, p.h, p.bgra));
            let mut icons = std::collections::HashMap::from([("Notes".to_string(), picture("icon"))]);
            icons.insert(format!("{}{}", crate::icons::FACE, val("face").unwrap_or("")), picture("face"));
            let staged = || {
                let mut st = demo(!has("light"), None, val("accent").and_then(Color::parse));
                st.notes[0].face = val("face").map(|f| smooth_core::toast::Face { path: f.into(), round: true });
                if let Some(p) = val("cover").and_then(|p| os::image::load(p, 640).ok()) {
                    let tint = smooth_core::color::accent(&p.rgba());
                    st.cover = Some((Arc::new(p.clone()), Bitmap::new(p.w, p.h, p.bgra), tint));
                }
                st
            };
            return layers(&gfx, staged, icons, &dir, &names, scale);
        }
        let Some(list) = pick(&mut st, name) else {
            eprintln!("unknown view: {name}");
            std::process::exit(2);
        };
        let with = val("with").and_then(|n| pick(&mut st, n)).and_then(|l| l.into_iter().next());
        st.crowded = with.is_some();
        if has("around") {
            let _ = pick(&mut st, "bar-around");
        }
        if has("ends") {
            st.cfg.bar.arrange = smooth_core::config::Arrange::Sides;
        }
        st.piece = match val("piece") {
            Some("pill") => Some(Island::Pill),
            Some("clock") => Some(Island::Clock),
            _ => None,
        };
        if has("free") {
            st.cfg.bar.arrange = smooth_core::config::Arrange::Free;
            for (i, t) in [(Island::Pill, 0.1), (Island::Apps, 0.42), (Island::Status, 0.9)] {
                st.cfg.bar.spots.insert(i, t);
            }
        }
        if has("back") {
            st.grown = Some((What::Home, st.cfg.bar.edge));
        }
        if has("quiet") {
            st.notes.clear();
        }
        if has("whole") {
            st.cfg.bar.whole = true;
        }
        // A part of the bar on its way over the picture in the settings.
        if let Some((x, y)) = val("drag").and_then(|v| v.split_once(',')) {
            st.piece = Some(Island::Power);
            st.piece_at = Some((Island::Power, (x.parse().unwrap_or(0.0), y.parse().unwrap_or(0.0))));
            (st.cfg.bar.power, st.cfg.bar.cog) = (true, true);
        }
        if has("studio") {
            st.pointer_more = true;
            st.cfg.look.pointer = smooth_core::config::Pointer::Custom;
            st.cfg.look.effects.click = smooth_core::config::Burst::Confetti;
        }
        if let Some(q) = val("round").and_then(|q| q.parse().ok()) {
            st.cfg.look.colors.round = q;
        }
        st.cfg.bar.edge = match val("edge") {
            Some("left") => Edge::Left,
            Some("right") => Edge::Right,
            Some("top") => Edge::Top,
            _ => Edge::Bottom,
        };
        let out = args.get(1).cloned().unwrap_or("out.png".into());
        // The first pass finds out which pictures are needed.
        for _ in 0..2 {
            gfx.shared.cut();
            let (w, h, px) = paint(&gfx, &st, &list, with.as_ref(), scale)?;
            let wanted: Vec<String> = st.wanted.borrow_mut().drain().collect();
            for k in wanted {
                let i = crate::icons::load(&k, None).map(|p| Bitmap::new(p.w, p.h, p.bgra));
                st.icons.borrow_mut().insert(k, i);
            }
            os::image::save_png(std::path::Path::new(&out), &Pixels { w, h, bgra: px })?;
        }
        for s in gfx.shared.cut() {
            eprintln!("does not fit: {s}");
        }
        Ok(())
    }
}

fn pick(st: &mut State, name: &str) -> Option<Vec<What>> {
    let page = |s: &str| Page::ALL.into_iter().find(|p| format!("{p:?}").to_lowercase() == s);
    let island = |s: &str| Island::ALL.iter().copied().find(|i| format!("{i:?}").to_lowercase() == s);
    Some(vec![match name {
        "bar" => return Some(vec![]),
        "home" => What::Home,
        "month" => {
            st.tab = Tab::Todo;
            What::Home
        }
        "notifications" => {
            st.tab = Tab::Notes;
            What::Home
        }
        "start" => What::Start,
        "start-lift" => {
            if st.cfg.search.folders.len() < 2 {
                let ids: Vec<String> = st.apps.iter().take(3).map(|a| a.id.clone()).collect();
                st.cfg.search.new_folder("Study", ids);
            }
            st.lift = Some((crate::views::start::folder_key(0), 250.0, 150.0));
            What::Start
        }
        "search" => {
            st.drafts.insert(Field::Search, TextBox::new("no"));
            st.field = Some(Field::Search);
            st.results = crate::search::results(st, "no");
            What::Start
        }
        "spotlight" | "spotlight-empty" => {
            let q = if name.ends_with("empty") { "" } else { "no" };
            st.drafts.insert(Field::Search, TextBox::new(q));
            st.field = Some(Field::Search);
            st.results = if q.is_empty() { vec![] } else { crate::search::results(st, q) };
            What::Search
        }
        "calendar" => What::Calendar,
        "code" => What::Code,
        "update" | "updating" | "updated" | "stuck" => {
            st.update = new_version(name != "updated");
            match name {
                "updating" => st.update.stage = Stage::Fetching(0.46),
                "stuck" => st.update.stage = Stage::Failed(tr("The download could not be verified").into()),
                _ => {}
            }
            What::Update
        }
        "clips" | "clips-pictures" | "clips-search" | "clips-empty" | "shot" | "pill-shot" => {
            st.reads = Some(true);
            copy(st);
            if name.ends_with("pictures") {
                st.sort = Sort::Pictures;
            }
            if name.ends_with("search") {
                st.drafts.insert(Field::Clips, TextBox::new("the"));
            }
            if name.ends_with("empty") {
                st.stash = Default::default();
            }
            st.field = Some(Field::Clips);
            st.clips = st.stash.find(st.draft(Field::Clips), st.sort);
            st.selected = st.newest();
            match name {
                "shot" => What::Shot,
                "pill-shot" => {
                    (st.track, st.code) = (None, None);
                    What::Island(Island::Pill)
                }
                _ => What::Clips,
            }
        }
        "about" => {
            st.update = new_version(true);
            What::Settings(Page::About)
        }
        "newer" => {
            st.update = new_version(true);
            What::Home
        }
        "switcher" => What::Switcher,
        "player" => What::Player,
        "windows" => What::Windows("Notes".into()),
        "media-preview" | "media-paused" => {
            let id = "MSEdge";
            st.players.push(os::media::Player { key: 1, app: id.into(), playing: name == "media-preview", can_play_pause: true, can_prev: true, can_next: true });
            st.owner.insert(401, id.into());
            st.wins.push(os::wins::Win { hwnd: 401, title: "Northern Lights – The Quiet Hours".into(), aumid: id.into(), exe: String::new(), pid: 1, minimized: true, monitor: 1 });
            What::Windows(id.into())
        }
        "carried" => What::Carried(61),
        "quick" => {
            st.night = Some(true);
            What::Quick(Quick::Main)
        }
        "tray-quick" | "tray-pins" | "tray-bar" => {
            for (id, label) in [
                ("Microsoft.Windows.Explorer", "Explorer"),
                (r"C:\Windows\System32\notepad.exe", "Notepad"),
                (r"C:\Windows\System32\Taskmgr.exe", "Task Manager"),
                ("MSEdge", "Microsoft Edge"),
                (r"C:\Windows\System32\SnippingTool.exe", "Snipping Tool"),
                (r"C:\Windows\System32\mstsc.exe", "Remote Desktop"),
            ] {
                let Some(p) = crate::icons::load(id, None) else { continue };
                let i = st.tray.len();
                st.icons.borrow_mut().insert(format!("tray:{i}"), Some(Bitmap::new(p.w, p.h, p.bgra.clone())));
                let mut icon = os::tray::Icon::default();
                icon.tip = label.into();
                icon.pin_key = id.into();
                icon.image = Some(Arc::new(p));
                st.tray.push(icon);
                if matches!(i, 0 | 2 | 3) {
                    st.cfg.bar.toggle_tray_pin(id);
                }
            }
            match name {
                "tray-bar" => {
                    st.cfg.bar.order.retain(|i| !matches!(i, Island::Wallpaper | Island::Github | Island::Ai));
                    st.tasks.retain(|t| matches!(t.id.as_str(), "Microsoft.Windows.Explorer" | "MSEdge" | "Notes"));
                    st.code = None;
                    return Some(vec![]);
                }
                "tray-quick" => What::Quick(Quick::Main),
                _ => What::Quick(Quick::Tray),
            }
        }
        "wifi" | "wifi-refreshing" => {
            st.net.scanning = name == "wifi-refreshing";
            What::Quick(Quick::Wifi)
        }
        "bluetooth" => What::Quick(Quick::Bluetooth),
        "mixer" | "mixer-empty" => {
            st.mixer = true;
            if name == "mixer-empty" {
                st.sound.sessions.clear();
            }
            What::Quick(Quick::Main)
        }
        "sound" => What::Quick(Quick::Sound),
        "power" => What::Quick(Quick::Power),
        "weather" | "weather-rain" | "weather-sun" | "weather-night" | "weather-snow" | "weather-storm" | "weather-fog" | "weather-cloud" => {
            use smooth_core::feeds::Sky;
            if let Some(w) = st.weather.as_mut() {
                match name {
                    "weather-rain" => st.sky_day = 1,
                    "weather-sun" => st.sky_day = 2,
                    "weather-night" => (w.sky, w.day) = (Sky::Clear, false),
                    "weather-snow" => w.sky = Sky::Snow,
                    "weather-storm" => w.sky = Sky::Storm,
                    "weather-fog" => w.sky = Sky::Fog,
                    "weather-cloud" => w.sky = Sky::Cloudy,
                    _ => {}
                }
            }
            What::Weather
        }
        "look" => What::Settings(Page::Look),
        "share" | "share-done" | "share-wrong" => {
            st.look_copied = name == "share-done";
            if name != "share" {
                st.look_said = Some(if name == "share-done" { Ok(()) } else { Err("The code is incomplete. Copy the entire code.") });
            }
            if name == "share-done" {
                st.look_before = Some(Box::default());
            } else {
                st.drafts.insert(Field::Look, TextBox::new("SMOOTH-AEAAAPD2UL33"));
            }
            st.look.transparency = false;
            st.cfg.look.colors.clear = true;
            What::Settings(Page::Look)
        }
        "arranged" | "arranged-free" | "bar-extras" => {
            use smooth_core::config::{Arrange};
            use smooth_core::tasks::{folder_id, new_line, BIN};
            let b = &mut st.cfg.bar;
            b.order.retain(|i| !matches!(i, Island::Wallpaper | Island::Github));
            if name != "bar-extras" {
                (b.arrange, b.dividers) = (if name == "arranged" { Arrange::Sides } else { Arrange::Free }, true);
                b.sides = [(Island::Cpu, Side::Left), (Island::Memory, Side::Left), (Island::Status, Side::Right), (Island::Ai, Side::Right), (Island::Disk, Side::Right), (Island::Pill, Side::Left)].into();
                b.spots = [(Island::Pill, 0.0), (Island::Cpu, 0.22), (Island::Memory, 0.36), (Island::Status, 1.0), (Island::Apps, 0.62)].into();
            }
            let mut ids: Vec<String> = st.tasks.iter().map(|t| t.id.clone()).collect();
            ids.insert(4, new_line(&ids));
            ids.extend([folder_id(r"C:\Users\Ada\Downloads"), BIN.into()]);
            st.tasks = ids.iter().map(|id| st.tasks.iter().find(|t| t.id == *id).cloned().unwrap_or(Task { id: id.clone(), windows: vec![], pinned: true })).collect();
            st.taskbar_pins = ids;
            st.bin = Some(os::shelf::Bin { items: 3, bytes: 1 });
            st.code = None;
            if name == "bar-extras" {
                st.aim = Some("Notes".into());
            }
            return Some(vec![]);
        }
        "arranging" | "arranging-free" => {
            use smooth_core::config::{Arrange, Hide};
            st.cfg.bar.arrange = if name == "arranging" { Arrange::Sides } else { Arrange::Free };
            (st.cfg.bar.dividers, st.cfg.bar.hide) = (true, Hide::Always);
            st.cfg.bar.sides.insert(Island::Status, Side::Right);
            st.cfg.bar.spots.insert(Island::Status, 1.0);
            What::Settings(Page::Bar)
        }
        "badges" => {
            use os::tray::{Pace, Progress};
            st.cfg.bar.badges = true;
            let ids: Vec<(String, isize)> = st.tasks.iter().filter(|t| !t.windows.is_empty()).map(|t| (t.id.to_lowercase(), t.windows[0])).collect();
            st.numbers = [(ids[0].0.clone(), "3".to_string()), (ids[1].0.clone(), "12".into())].into();
            st.progress = [(ids[2].1, Progress { percent: 60, pace: Pace::Going })].into();
            return Some(vec![]);
        }
        "arrived" => {
            let note = os::notify::Note { app: "Downloads".into(), title: "Holiday plan.pdf".into(), body: "Download complete. Click to open.".into(), ..Default::default() };
            (st.toast, st.code) = (Some(Toast { to: To::File("C:\\Holiday plan.pdf".into()), ..Toast::new(note, 15) }), None);
            return Some(vec![]);
        }
        "groups" | "groups-many" => {
            use smooth_core::tasks::{folder_id, new_space, sort_groups, Task, BIN};
            mail(st);
            st.cfg.bar.grouped = true;
            st.cfg.bar.order.retain(|i| !matches!(i, Island::Wallpaper | Island::Github | Island::Ai | Island::Disk));
            let ids: Vec<String> = st.apps.iter().map(|a| a.id.clone()).collect();
            let mut pins = ids[..5].to_vec();
            pins.insert(2, new_space(&[]));
            pins.extend([folder_id(r"C:\Users\Ada\Downloads"), BIN.into()]);
            if name == "groups-many" {
                pins.extend((0..30).map(|i| format!("App {i}")));
            }
            let mut order: Vec<String> = pins.iter().chain(&ids[5..]).cloned().collect();
            sort_groups(&mut order, &pins);
            st.tasks = order.iter().enumerate().map(|(i, id)| Task { id: id.clone(), pinned: pins.contains(id), windows: if !pins.contains(id) || i % 3 == 0 && smooth_core::tasks::extra(id).is_none() { vec![i as isize + 900] } else { vec![] } }).collect();
            st.taskbar_pins = pins;
            return Some(vec![]);
        }
        "mail" | "mail-read" | "mail-reply" | "mail-none" => {
            if name != "mail-none" {
                mail(st);
            }
            if name == "mail-read" || name == "mail-reply" {
                st.mail.open = Some(9);
            }
            if name == "mail-reply" {
                st.mail.replying = true;
                st.field = Some(Field::Reply);
                let mut t = TextBox::default();
                t.insert_lines("Hi Lena,\n\nSaturday at 10 works for me. I can bring the tent and the big cooler, so nobody else needs to carry one.\nSee you there");
                st.drafts.insert(Field::Reply, t);
            }
            crate::views::mail::PANEL
        }
        "phone" | "phone-reply" | "phone-chats" | "phone-chat" | "phone-find" | "phone-new" | "phone-on" | "phone-keys" | "phone-lost" | "phone-calling" | "phone-blocked" | "phone-notes" | "phone-dial" | "phone-none" | "phone-bar" | "phone-toast" | "phone-call" | "phone-corner" => {
            use crate::phone::{PhoneTab, Told};
            use smooth_core::phone::Part;
            let said = phone(st, name == "phone-call");
            st.cfg.phone.chats = true;
            match name {
                "phone-reply" => {
                    st.phone.tab = PhoneTab::Notes;
                    st.phone.answer = Some(71);
                    st.field = Some(Field::PhoneReply);
                    st.drafts.insert(Field::PhoneReply, TextBox::new("Sure, see you at six"));
                    st.phone.told = Some((72, Told::Handed));
                }
                "phone-chats" => st.phone.tab = PhoneTab::Chats,
                "phone-chat" => {
                    st.phone.tab = PhoneTab::Chats;
                    st.phone.chat = Some(("Mara".into(), Some(Ok(said))));
                    st.phone.sending = Some(Told::Unsure);
                }
                "phone-find" | "phone-new" => {
                    if name == "phone-new" {
                        (st.phone.tab, st.phone.writing) = (PhoneTab::Chats, true);
                    }
                    st.drafts.insert(Field::PhoneFind, TextBox::new("le"));
                    st.field = Some(Field::PhoneFind);
                    st.phone.hits = st.phone.book.find("le", os::util::now());
                }
                "phone-on" | "phone-keys" | "phone-lost" | "phone-calling" => {
                    use os::phone::{Live, Stage};
                    let on = name == "phone-on" || name == "phone-keys";
                    st.phone.call = Some(crate::phone::OnCall {
                        name: "Lena Fischer".into(),
                        number: "3015550142".into(),
                        since: Instant::now(),
                        live: Live { stage: if on { Stage::On(162) } else if name == "phone-lost" { Stage::Unsure } else { Stage::Asked }, muted: false, can: if on { vec![Part::End, Part::Mute, Part::Move, Part::Keypad] } else { vec![] } },
                        keys: name == "phone-keys",
                        typed: if name == "phone-keys" { "12".into() } else { String::new() },
                        note: None,
                    });
                }
                "phone-blocked" => st.phone.may_call = false,
                "phone-notes" => st.phone.tab = PhoneTab::Notes,
                "phone-dial" => {
                    st.drafts.insert(Field::PhoneFind, TextBox::new("+49 30 5550134"));
                }
                "phone-none" => {
                    st.notes.clear();
                    st.net.devices.clear();
                }
                "phone-bar" => return Some(vec![]),
                "phone-toast" | "phone-call" | "phone-corner" => {
                    let n = st.notes.iter().find(|n| n.id == if name == "phone-call" { 75 } else { 71 }).cloned()?;
                    (st.toast, st.code) = (Some(Toast { to: To::Phone, ..Toast::new(n, 15) }), None);
                    if name == "phone-corner" {
                        st.cfg.alerts.corner = true;
                        return Some(vec![What::Note]);
                    }
                    return Some(vec![]);
                }
                _ => {}
            }
            crate::views::phone::PANEL
        }
        "bar-around" => {
            let b = &mut st.cfg.bar;
            (b.own_clock, b.alerts, b.power) = (true, true, true);
            b.settle();
            b.take_apart();
            b.send(Island::Pill, Edge::Top);
            b.send(Island::Status, Edge::Right);
            st.code = None;
            return Some(vec![]);
        }
        "bar-whole" | "bar-wide" | "bar-pieces" => {
            let b = &mut st.cfg.bar;
            (b.search, b.task_view, b.own_clock, b.alerts, b.power) = (true, true, true, true, true);
            b.order = vec![Island::Apps, Island::Pill, Island::Status, Island::Clock];
            b.settle();
            b.take_apart();
            if name == "bar-pieces" {
                for i in [Island::Power, Island::Cog] {
                    for _ in 0..30 {
                        b.step(i, false, |i| !i.comes_and_goes());
                    }
                    b.step(i, true, |i| !i.comes_and_goes());
                }
            }
            b.whole = name != "bar-pieces";
            if name == "bar-wide" {
                b.arrange = smooth_core::config::Arrange::Sides;
                b.sides = [(Island::Apps, Side::Left), (Island::Pill, Side::Middle)].into();
                for i in [Island::Weather, Island::Status, Island::Clock, Island::Cog, Island::Power, Island::Alerts] {
                    b.sides.insert(i, Side::Right);
                }
            }
            st.code = None;
            return Some(vec![]);
        }
        "bar-parts" | "bar-call" => {
            let b = &mut st.cfg.bar;
            (b.search, b.task_view, b.own_clock, b.alerts, b.call_bars, b.power) = (true, true, true, true, true, true);
            if name == "bar-call" {
                busy(st);
                (st.sound.mic_muted, st.downloads) = (false, vec![]);
            }
            st.cfg.bar.settle();
            return Some(vec![]);
        }
        "upright" => {
            st.cfg.bar.upright = true;
            What::Quick(Quick::Main)
        }
        "tiles" | "tiles-timer" => {
            st.cfg.home.tiles = true;
            if name == "tiles-timer" {
                st.timer = Some(Timer { total: 1500, ends: Instant::now() + Duration::from_secs(1112), paused: None, focus: true });
            }
            What::Home
        }
        "tinted" => {
            (st.cfg.home.tinted, st.big_music) = (true, true);
            What::Home
        }
        "song" => {
            st.cfg.home.apart = true;
            What::Music
        }
        "day" => {
            st.cfg.home.apart = true;
            What::Home
        }
        "corner" => {
            st.cfg.alerts.corner = true;
            st.toast = st.notes.first().map(|n| Toast { until: Instant::now() + Duration::from_secs(4), ..Toast::new(n.clone(), 6) });
            What::Note
        }
        "files" => {
            let one = |n: &str, folder| os::shelf::Entry { name: n.into(), path: format!(r"C:\Users\Ada\Downloads\{n}"), folder };
            let v = vec![one("lecture-07.mp4", false), one("Budget 2027.xlsx", false), one("Photos", true), one("ticket.pdf", false), one("poster-final.png", false), one("notes.txt", false), one("Gumdrop.zip", false)];
            st.shelf = Some((r"C:\Users\Ada\Downloads".into(), Some(Some((v, 7)))));
            What::Files(r"C:\Users\Ada\Downloads".into())
        }
        "story" => {
            st.unfolded = vec![0, 2, 12];
            What::Settings(Page::Story)
        }
        "music" => {
            st.big_music = true;
            What::Home
        }
        "calc" => {
            st.tape = [("125 ÷ 4", "31.25"), ("31.25 × 2", "62.5")].map(|t| (t.0.into(), t.1.into())).to_vec();
            st.drafts.insert(Field::Calc, TextBox::new("48 × 1.2 + 6"));
            st.field = Some(Field::Calc);
            What::Calc
        }
        "notes" | "note" | "notes-empty" => {
            use smooth_core::notes::Note;
            let now = os::util::now();
            if name != "notes-empty" {
                st.notes_kept = vec![
                    Note::read("1", "Trips", "Weekend in Gdańsk\n\nTrain at 8:12 from platform 4. Ask Ola about the flat near the river, and book the museum before Friday.\n# To pack\n[x] tickets\n[x] charger\n[ ] rain jacket\n[ ] the long cable\n- something to read\n- snacks", now - 240),
                    Note::read("2", "", "Groceries\n\n[x] milk\n[x] eggs\n[x] bread", now - 9000),
                    Note::read("3", "Work", "Ideas for the summer issue\n\nA long walk along the coast", now - 200_000),
                ];
            }
            if name == "note" {
                (st.note, st.note_line, st.field) = (Some("1".into()), 6, Some(Field::Line));
                st.drafts.insert(Field::Line, TextBox::new("the long cable"));
            }
            What::Notes
        }
        "spaces" | "sites" => {
            st.sites = (name == "sites").then_some(1);
            let ids: Vec<String> = st.pins().to_vec();
            let seat = |i: usize| smooth_core::spaces::Seat { app: ids[i % ids.len().max(1)].clone(), screen: 0, at: (0.0, 0.0, 0.5, 1.0), full: false };
            let space = |name: &str, n: usize, quiet| smooth_core::spaces::Space { name: name.into(), seats: (0..n).map(seat).collect(), quiet, sites: if quiet { vec!["https://youtube.com".into(), "https://www.wikipedia.org/wiki/Rust".into()] } else { vec![] } };
            (st.last, st.spaces) = (Some(space("", 4, false)), vec![space("Work", 3, false), space("Gaming", 2, true), space("Study", 4, true)]);
            What::Spaces
        }
        "map" | "map-temperature" | "map-wind" | "map-loading" | "map-moved" | "map-failed" => {
            let w = &mut st.cfg.weather;
            w.layer = match name {
                "map-temperature" => Layer::Temperature,
                "map-wind" => Layer::Wind,
                _ => Layer::Rain,
            };
            let v = crate::views::map::view(w.town.as_ref()?, w.zoom, Ctx { apps: 0, monitor: 0, w: 1600.0, h: 900.0 });
            let known = if matches!(name, "map-loading" | "map-failed") { None } else { Some((v.zoom, Known { when: Instant::now(), view: v, forecast: Rc::new(sample_map(st.now)) })) };
            let v = if name == "map-moved" { v.pulled(150.0, -70.0) } else { v };
            st.map = Map { view: Some(v), drawn: Some(v), base: Rc::new(map::Base::new(&v, crate::views::map::ROUND)), known: known.into_iter().collect(), middle: (v.home != (v.lat, v.lon)).then_some((v.lat, v.lon)), failed: name == "map-failed", hour: 5.0, playing: false };
            What::Map
        }
        "bar-busy" => {
            busy(st);
            return Some(vec![]);
        }
        "call" | "downloads" => {
            busy(st);
            What::Widget(if name == "call" { Island::Call } else { Island::Downloads })
        }
        "menu-browser" | "menu-explorer" => {
            use smooth_core::jumps::{Group, Jump};
            let jump = |label: &str, exe: &str, args: &str| Jump { label: label.into(), exe: exe.into(), args: args.into() };
            st.jumps = if name == "menu-browser" {
                vec![Group { title: String::new(), jumps: vec![jump("New private window", "x", "--private")] }, Group { title: "Recent".into(), jumps: ["Garden plan.pdf", "Letter to Ola.pdf"].map(|f| jump(f, "", f)).to_vec() }]
            } else {
                vec![Group { title: "Folders".into(), jumps: ["Desktop", "Downloads", "Documents", "Pictures", "Recipes"].map(|f| jump(f, f, "")).to_vec() }]
            };
            What::Menu(Menu::App("Notes".into()))
        }
        "menu-more" => What::Menu(Menu::More("Notes".into())),
        "menu" => What::Menu(Menu::App("Notes".into())),
        "menu-desk" | "menu-view" => {
            st.desk = Some(os::desk::Click { x: 0, y: 0, look: os::desk::Look { files: true, sort: Some(os::desk::Sort::Name), ..Default::default() } });
            What::Menu(Menu::Desk((name == "menu-view").then_some(DeskPage::View)))
        }
        "menu-start" => What::Menu(Menu::StartApp("Notes".into())),
        "menu-power" => {
            st.hibernates = true;
            What::Menu(Menu::Power)
        }
        "menu-language" => What::Menu(Menu::Language),
        "menu-uninstall" => What::Menu(Menu::Uninstall("Notes".into())),
        "tip" => What::Tip("Visual Studio Code".into()),
        "welcome0" => What::Welcome(0),
        "welcome1" => What::Welcome(1),
        "welcome2" => What::Welcome(2),
        _ => match name.split_once('-') {
            Some(("settings", p)) => What::Settings(page(p)?),
            Some(("widget", i)) => What::Widget(island(i)?),
            Some(("pill", mode)) => {
                if mode != "music" {
                    st.track = None;
                }
                let soon = Instant::now() + Duration::from_secs(60);
                match mode {
                    "toast" => st.toast = st.notes.first().map(|n| Toast { until: soon, ..Toast::new(n.clone(), 6) }),
                    "agent" => st.agents = Some(vec![agent("Dark theme for the settings", Phase::Question)]),
                    "agents" => st.agents = Some(vec![agent("Dark theme for the settings", Phase::Working), agent("Release notes", Phase::Working)]),
                    "code" => {}
                    "volume" => st.volume_until = Some(soon),
                    "timer" => st.timer = Some(Timer { total: 1500, ends: Instant::now() + Duration::from_secs(1112), paused: None, focus: true }),
                    _ => {}
                }
                st.cfg.alerts.agents = Agents::All;
                if mode != "code" {
                    st.code = None;
                }
                if mode == "next" {
                    st.events[0].start = st.now + 720;
                }
                What::Island(Island::Pill)
            }
            _ => return None,
        },
    }])
}

/// Somebody has been copying for a while; the pictures are the ones Windows comes with.
fn copy(st: &mut State) {
    let utc = os::util::now();
    let mut put = |k, ago, p| {
        st.stash.push(k, utc - ago, p);
    };
    let mut at = 86400 * 3;
    for (i, name) in [
        "Screen\\img105",
        "Wallpaper\\ThemeB\\img25",
        "Wallpaper\\ThemeC\\img30",
        "Screen\\img104",
        "Wallpaper\\ThemeD\\img33",
        "Wallpaper\\ThemeA\\img21",
        "Wallpaper\\Windows\\img19",
        "Screen\\img101",
    ]
    .into_iter()
    .enumerate()
    {
        let path = format!("C:\\Windows\\Web\\{name}.jpg");
        if let Ok(Pixels { w, h, .. }) = os::image::load(&path, 4096) {
            let bytes = std::fs::metadata(&path).map_or(0, |m| m.len());
            put(StashKind::Image(path), at, Some(Picture { w, h, bytes, shot: i % 2 == 1 }));
            at /= 3;
        }
    }
    put(StashKind::Text("#2f7cf6".into()), 400, None);
    put(
        StashKind::Text("The harbour office opens at eight. Bring the blue folder and both sets of keys, and ask for the tide table at the desk.\n\nThe boat leaves from the second pier.".into()),
        200,
        None,
    );
    put(StashKind::Files(vec![r"C:\Windows\notepad.exe".into(), r"C:\Windows\win.ini".into()]), 120, None);
    put(StashKind::Text("https://www.rust-lang.org/learn".into()), 50, None);
    if let Some(i) = st.stash.items.iter().find(|i| i.shot()) {
        st.shot = Some(Shot { id: i.id, until: Instant::now() + Duration::from_secs(60), away: false });
    }
}

/// The parts of views, each in a file of its own and without the glass, for putting them together elsewhere.
/// `layers.json` says where everything goes. A view can have a value: `pill-volume:0.4`, `search:timer 10`.
fn layers(gfx: &Rc<Gfx>, demo: impl Fn() -> State, mut icons: std::collections::HashMap<String, Option<Rc<Bitmap>>>, dir: &std::path::Path, names: &[&String], scale: f32) -> Result<()> {
    let _ = std::fs::create_dir_all(dir);
    let sh = &gfx.shared;
    let four = |r: Rect| serde_json::json!([r.x, r.y, r.w, r.h]);
    let hex = |c: Color| serde_json::json!([c.r, c.g, c.b, c.a]);
    let mut all = serde_json::Map::new();
    for (n, full) in names.iter().enumerate() {
        let (name, value) = full.split_once(':').unwrap_or((full, ""));
        let mut st = demo();
        let Some(list) = pick(&mut st, name) else {
            eprintln!("unknown view: {name}");
            continue;
        };
        let number = value.parse::<f32>().ok();
        match (name, number) {
            ("pill-volume", Some(v)) => st.sound.volume = v,
            ("pill-timer", Some(v)) => st.timer = Some(Timer { total: 600, ends: Instant::now(), paused: None, focus: false }).map(|t| Timer { ends: t.ends + Duration::from_secs_f32(v), ..t }),
            ("switcher", Some(v)) => {
                st.selected = v as usize;
                st.switch.truncate(6);
            }
            ("search", _) if !value.is_empty() => {
                st.drafts.insert(Field::Search, TextBox::new(value));
                st.results = crate::search::results(&st, value);
                st.selected = 0;
            }
            _ => {}
        }
        let mut ctx = Ctx { apps: 10, monitor: 1, w: 1920.0, h: 1080.0 };
        let whole = list.is_empty();
        let parts: Vec<(What, Rect)> = if whole {
            layout::islands(&st, sh, &mut ctx, None).into_iter().map(|(i, r)| (What::Island(i), r)).collect()
        } else {
            let s = views::size(&st, sh, ctx, &list[0]);
            vec![(list[0].clone(), rect(0.0, 0.0, s.0, s.1))]
        };
        for (what, r) in parts {
            let key = match &what {
                What::Island(i) if whole => format!("{full}/{}", format!("{i:?}").to_lowercase()),
                _ => full.to_string(),
            };
            let file = |k: &str| format!("{n}{}{k}.png", if whole { key.rsplit('/').next().unwrap_or("") } else { "" });
            let mut out = Out::default();
            // Twice: the first time finds out which pictures are needed.
            for _ in 0..2 {
                st.icons.borrow_mut().extend(icons.clone());
                let (w, h) = ((r.w * scale).ceil() as u32, (r.h * scale).ceil() as u32);
                let bgra = gfx.offscreen(w, h, scale, |p| {
                    p.inner(rect(0.0, 0.0, r.w, r.h), |p| {
                        let mut ui = Ui::of(p, &st, ctx, &what);
                        views::draw(&mut ui, &what);
                        out = ui.out;
                    });
                    if let Some((a, h)) = out.body {
                        p.clip(a);
                        p.inner(rect(a.x, a.y, a.w, h), |p| views::body(&mut Ui::of(p, &st, ctx, &what), &what));
                        p.unclip();
                    }
                })?;
                os::image::save_png(&dir.join(file("")), &Pixels { w, h, bgra })?;
                for k in st.wanted.borrow_mut().drain() {
                    icons.entry(k.clone()).or_insert_with(|| crate::icons::load(&k, None).map(|p| Bitmap::new(p.w, p.h, p.bgra)));
                }
            }
            let mut sprites = vec![];
            for (i, s) in out.sprites.iter().enumerate() {
                let (w, h) = ((s.r.w * scale * 1.5).ceil() as u32, (s.r.h * scale * 1.5).ceil() as u32);
                let bgra = gfx.offscreen(w, h, scale * 1.5, |p| draw_sprite(p, &st.pal, &s.draw, p.area()))?;
                let name = file(&format!("-{i}"));
                os::image::save_png(&dir.join(&name), &Pixels { w, h, bgra })?;
                sprites.push(serde_json::json!({ "key": s.key, "at": four(s.r), "file": name }));
            }
            let view = serde_json::json!({
                "file": file(""), "at": four(r), "radius": views::radius(&st, &what, (r.w, r.h)), "sprites": sprites,
                "ring": out.ring.map(|(r, q)| serde_json::json!([r.x, r.y, r.w, r.h, q])),
                "wave": out.wave.map(|(r, c)| serde_json::json!({ "at": four(r), "colour": hex(c) })),
                "caret": out.caret.map(four),
                "windows": out.thumbs.iter().map(|(h, r)| serde_json::json!({ "id": h, "at": four(*r) })).collect::<Vec<_>>(),
                "spots": out.spots.iter().map(|s| serde_json::json!({ "name": s.label, "at": four(s.r) })).collect::<Vec<_>>(),
            });
            all.insert(key, view);
        }
        let p = &st.pal;
        all.insert("palette".into(), serde_json::json!({ "accent": hex(p.accent), "text": hex(p.text), "dim": hex(p.dim), "rim": hex(p.rim), "top": hex(p.tint.0), "bottom": hex(p.tint.1) }));
    }
    let _ = std::fs::write(dir.join("layers.json"), serde_json::Value::Object(all).to_string());
    Ok(())
}

fn new_version(newer: bool) -> Update {
    let own = Version::own();
    let item = |t: &str| Note::Item(t.into());
    let notes = vec![
        Note::Head("New".into()),
        item("Gumdrop updates itself: the pill tells when there is a new version, one click brings it."),
        item("Windows can be moved to another screen by dragging their preview."),
        Note::Head("Better".into()),
        item("Alt+Tab lays windows out wider than tall."),
        item("Notifications show the picture of whoever wrote."),
    ];
    let version = if newer { Version(own.0, own.1 + 1, 0) } else { own };
    let release = Release { version, notes, url: String::new(), api: String::new(), size: 1, sum: String::new(), page: String::new() };
    Update { release: Some(release), stage: Stage::Rest, looked: Some(Date::new(2026, 5, 14).at(16 * 60)) }
}

fn agent(title: &str, phase: Phase) -> Agent {
    Agent { id: title.into(), title: title.into(), project: "Notes".into(), run: String::new(), phase }
}

pub fn glass(p: &mut Painter, st: &State, r: Rect, radius: f32, pal: &Palette) {
    for i in (1..=14).rev() {
        let g = i as f32 * 1.6;
        p.fill(rect(r.x - g, r.y - g + 5.0, r.w + 2.0 * g, r.h + 2.0 * g), radius + g, Color::BLACK.alpha(if st.pal.dark { 0.018 } else { 0.007 }));
    }
    p.fill_gradient(r, radius, &[(0.0, pal.tint.0), (1.0, pal.tint.1)], false);
    p.stroke(r, radius, 1.0, pal.rim);
}

/// One view the way the compositor would show it.
pub fn view(p: &mut Painter, st: &State, ctx: Ctx, w: &What, r: Rect) -> Out {
    let mut out = Out::default();
    let pal = st.paint(w);
    p.inner(r, |p| {
        let mut ui = Ui::of(p, st, ctx, w);
        views::draw(&mut ui, w);
        out = ui.out;
        if let Some(c) = &out.sky {
            smooth_compose::sky::draw(p, c);
            // What is painted on it lies above, as on the screen.
            let mut ui = Ui::of(p, st, ctx, w);
            views::draw(&mut ui, w);
        }
        if let Some((r, q)) = out.ring {
            p.stroke(r, q, 2.0, pal.accent);
        }
        for s in &out.sprites {
            draw_sprite(p, &pal, &s.draw, s.r);
            if let Some(b) = &s.badge {
                b.draw(p, b.place(s.r));
            }
        }
        for (r, c) in out.wave.into_iter().chain(out.talk.into_iter().flatten()) {
            for i in 0..5 {
                let h = r.h * [0.45, 0.8, 1.0, 0.6, 0.3][i];
                p.fill(rect(r.x + i as f32 * 5.6, r.cy() - h / 2.0, 3.4, h), 1.7, c);
            }
        }
        if let Some((r, t, s)) = &out.marquee {
            p.text(t, *r, *s);
        }
        if let Some(r) = out.caret {
            p.fill(r, 0.8, pal.accent);
        }
        for (_, r) in &out.thumbs {
            p.fill_gradient(*r, 9.0, &[(0.0, rgb(0x2b3350)), (1.0, rgb(0x10131f))], false);
        }
        if let Some((r, h)) = out.body {
            p.clip(r);
            p.inner(rect(r.x, r.y, r.w, h), |p| {
                let mut ui = Ui::of(p, st, ctx, w);
                views::body(&mut ui, w);
                let o = ui.out;
                if let Some((r, q)) = o.ring {
                    p.stroke(r, q, 2.0, pal.accent);
                }
                if let Some(c) = o.caret {
                    p.fill(c, 0.8, pal.accent);
                }
            });
            p.unclip();
        }
    });
    out
}
fn paint(gfx: &Rc<Gfx>, st: &State, list: &[What], with: Option<&What>, scale: f32) -> Result<(u32, u32, Vec<u8>)> {
    let sh = &gfx.shared;
    let mut ctx = Ctx { apps: 10, monitor: 1, w: 1920.0, h: 1080.0 };
    let (w, h) = match list.first() {
        None if !st.cfg.bar.elsewhere.is_empty() => (ctx.w, ctx.h),
        None if st.cfg.bar.edge.upright() => (if with.is_some() { 760.0 } else { 520.0 }, ctx.h),
        None if with.is_some() => (ctx.w, ctx.h),
        None => (1920.0, 130.0),
        Some(x) => {
            let s = views::size(st, sh, ctx, x);
            (s.0 + 80.0, s.1 + 80.0)
        }
    };
    let (pw, ph) = ((w * scale) as u32, (h * scale) as u32);
    let px = gfx.offscreen(pw, ph, scale, |p| {
        match &st.wallpaper {
            Some(b) => p.image(b, p.area(), 0.0, 1.0),
            None => p.fill_gradient(p.area(), 0.0, &[(0.0, rgb(0x3a4a7a)), (1.0, rgb(0xb0688c))], true),
        }
        match list.first() {
            None => {
                let all = layout::islands(st, sh, &mut ctx, None);
                let (dx, dy) = match st.cfg.bar.edge {
                    Edge::Bottom => (0.0, h - ctx.h),
                    Edge::Right => (w - ctx.w, 0.0),
                    Edge::Top | Edge::Left => (0.0, 0.0),
                };
                if let Some(x) = with {
                    let owner = crate::overlay::panel_owner(x).unwrap_or(Island::Apps);
                    let from = all.iter().find(|p| p.0 == owner).map_or(Rect::default(), |p| p.1);
                    let r = layout::popover(st, ctx, st.cfg.bar.edge_of(owner), from, views::size(st, sh, ctx, x)).offset(dx, dy);
                    glass(p, st, r, views::radius(st, x, (r.w, r.h)), &st.paint(x));
                    view(p, st, ctx, x, r);
                }
                let plates = layout::plates(st, ctx, &all, None);
                for (i, r) in &plates {
                    let (r, what) = (r.offset(dx, dy), What::Island(*i));
                    glass(p, st, r, views::radius(st, &what, (r.w, r.h)), &st.paint(&what));
                }
                for (i, r) in all {
                    let shared = plates.iter().any(|p| p.1.contains(r.cx(), r.cy()));
                    let r = r.offset(dx, dy);
                    let what = What::Island(i);
                    if !shared {
                        glass(p, st, r, views::radius(st, &what, (r.w, r.h)), &st.paint(&what));
                    }
                    view(p, st, ctx, &what, r);
                }
            }
            Some(x) => {
                let r = rect(40.0, 40.0, w - 80.0, h - 80.0);
                glass(p, st, r, views::radius(st, x, (r.w, r.h)), &st.paint(x));
                view(p, st, ctx, x, r);
            }
        }
    })?;
    Ok((pw, ph, px))
}

/// A made-up phone. `call`: it rings.
pub fn phone(st: &mut State, call: bool) -> Vec<smooth_core::phone::Said> {
    use smooth_core::phone::{offer, Said, Thread, APP};
    let now = os::util::now();
    let reply = r#"<toast><actions><input id="t" type="text" placeHolderContent="Reply"/><action content="Send" hint-inputId="t" arguments="s"/></actions></toast>"#;
    let ring = r#"<toast scenario="incomingCall"><actions><action content="Accept" hint-buttonStyle="Success" arguments="a"/><action content="Decline" hint-buttonStyle="Critical" arguments="d"/></actions></toast>"#;
    let one = |id, app: &str, title: &str, body: &str, ago: i64, x: &str| os::notify::Note {
        id,
        app: "Phone Link".into(),
        aumid: APP.into(),
        title: title.into(),
        body: body.into(),
        at: now - ago * 60,
        source: Some(app.into()),
        offer: offer(x),
        ..Default::default()
    };
    st.notes.retain(|n| !smooth_core::phone::is(&n.aumid));
    st.notes.extend([
        one(71, "Messages", "Mara", "The train is on time, I will be there at six. Can you pick up bread on the way?", 3, reply),
        one(72, "Messages", "Tom Becker", "See you Monday!", 42, reply),
        one(73, "Calendar", "Dentist", "Tomorrow at 9:30", 65, ""),
        one(74, "Weather", "Rain starting soon", "Light rain for the next 40 minutes.", 130, ""),
    ]);
    if call {
        st.notes.push(one(75, "Phone", "Lena Fischer", "Incoming call", 0, ring));
    }
    st.cfg.phone.on = true;
    st.cfg.bar.settle();
    st.net.bluetooth = Some(true);
    st.net.devices.insert(0, os::net::Bluetooth { name: "Ada\u{2019}s iPhone".into(), connected: true, battery: Some(78), phone: true });
    st.phone.state.running = true;
    st.phone.may_call = true;
    st.phone.health.connected = Some(true);
    let b = &mut st.phone.book;
    for (n, k, l, firm) in [
        ("Lena Fischer", "3015550142", "mobile", ""),
        ("Lena Fischer", "3015550143", "work", ""),
        ("Mara", "3015550151", "mobile", ""),
        ("Tom Becker", "3015550160", "mobile", ""),
        ("Leo Marsh", "3015550171", "home", ""),
        ("City Library", "3015550180", "", ""),
        ("Alex Lee", "3015550133", "mobile", "Northwind"),
    ] {
        b.learn(n, k, l, firm);
    }
    b.read = now;
    b.used("Mara", "3015550151", now);
    b.used("Lena Fischer", "3015550142", now - 9000);
    for n in ["Mara", "Lena Fischer", "Tom Becker"] {
        b.star(n);
    }
    use smooth_core::book::{Call, Way};
    let c = |name: &str, number: &str, way, ago: i64| Call { name: name.into(), number: number.into(), way, at: now - ago * 60 };
    b.calls = vec![c("Lena Fischer", "3015550142", Way::Missed, 12), c("Mara", "3015550151", Way::Out, 95), c("", "3015550199", Way::In, 1500), c("Tom Becker", "3015550160", Way::In, 2900)];
    st.phone.photos = Some(r"C:\Users\Ada\Pictures\iCloud Photos\Photos".into());
    let t = |who: &str, unread, preview: &str| Thread { who: who.into(), unread, preview: preview.into() };
    st.phone.threads = Some(Ok(vec![t("Mara", true, "The train is on time, I will be there at six."), t("Tom Becker", false, "See you Monday!"), t("Lena Fischer", false, "Saturday at 10 then"), t("+49 30 5550134", false, "Your parcel has arrived at the shop.")]));
    let s = |mine, text: &str| Said { mine, who: if mine { "you" } else { "Mara" }.into(), text: text.into(), when: String::new(), sent: true };
    st.phone.chat = None;
    vec![s(false, "Are you home tonight?"), s(true, "Yes, from five on"), s(false, "Great. I bring the photos from the lake"), s(true, "Looking forward to it"), s(false, "The train is on time, I will be there at six. Can you pick up bread on the way?")]
}

/// A made-up inbox.
pub fn mail(st: &mut State) {
    use smooth_core::mail::{Brief, Inbox, Person};
    use smooth_core::mime::{Block, Content};
    let now = os::util::now();
    let one = |uid, seen, ago: i64, name: &str, address: &str, subject: &str, preview: &str| {
        let from = Person { name: name.into(), address: address.into() };
        Brief { uid, seen, date: now - ago * 60, answer: from.clone(), from, subject: subject.into(), preview: preview.into(), ..Default::default() }
    };
    let list = vec![
        one(9, false, 6, "Lena Fischer", "lena@example.com", "Saturday at the lake", "Hi Ada, are you still in for Saturday? We meet at 10 at the north entrance and take the path along the water."),
        one(8, false, 48, "City Library", "notice@library.example", "Two items are due on Friday", "The following items are due soon. You can renew them online."),
        one(7, true, 190, "Tom Becker", "tom@example.org", "Re: Slides for Monday", "Looks great, I only changed the last chart. Thanks!"),
        one(6, true, 1500, "Northwind Rail", "tickets@rail.example", "Your ticket to Hamburg", "Show this ticket on your phone. Platform and seat are below."),
        one(5, true, 1700, "Mara", "mara@example.net", "Photos from last week", "Here is the album. The one with the dog is my favorite."),
        one(4, true, 2900, "Course Office", "office@college.example", "Room change on Thursday", "The seminar moves to room 204. Times stay the same."),
        one(3, true, 4400, "Jonas Weber", "jonas@example.org", "Lunch?", "I am in town next week."),
    ];
    st.cfg.mail.address = "ada@gmail.com".into();
    st.cfg.bar.settle();
    st.mail.line = crate::post::Line::Fine;
    st.mail.put(Inbox { valid: 1, list, unread: 2, more: true }, "");
    let b = |t: &str, links: &[(&str, &str)]| Block { text: t.into(), links: links.iter().map(|l| (l.0.to_string(), l.1.to_string())).collect() };
    let blocks = vec![
        b("Hi Ada,", &[]),
        b("are you still in for Saturday? We meet at 10 at the north entrance and take the path along the water. Bring something warm, it gets windy up there.", &[]),
        b("The route is on this map, about three hours with a break at the hut.", &[("this map", "https://www.maps.example/route/42")]),
        b("Answer the poll", &[("Answer the poll", "https://poll.example/lake")]),
        b("See you soon\nLena", &[]),
    ];
    st.mail.has_read(9, Ok(Content { blocks, files: vec!["packing-list.pdf".into()], pictures: true }));
}

/// A made-up day, so that every view has something to show.
fn demo(dark: bool, wall: Option<&str>, accent: Option<Color>) -> State {
    let mut cfg = Config::default();
    cfg.general.name = "Ada".into();
    cfg.bar.order = vec![Island::Wallpaper, Island::Github, Island::Cpu, Island::Memory, Island::Status, Island::Pill, Island::Apps, Island::Ai, Island::Disk, Island::ShowDesktop];
    cfg.weather.town = Some(Town { name: "Kraków".into(), region: "Małopolskie, Polska".into(), lat: 50.0, lon: 20.0 });
    cfg.feeds.github = "ada".into();
    cfg.bar.hidden_apps = vec!["Hidden".into()];
    let mut st = State::new(cfg, os::util::SystemLook { dark, transparency: true, animations: true, h24: true, language: "en", accent: None });
    let day = Date::new(2026, 5, 14);
    (st.now, st.day) = (day.at(16 * 60 + 29), day);
    st.user = "Ada Nowak".into();
    let picture = match wall {
        Some(f) => os::image::load(f, if accent.is_some() { 4096 } else { 480 }).ok(),
        None => None,
    };
    if let (None, Some(a)) = (&picture, accent) {
        st.accent = a;
        st.cfg.bar.order.retain(|i| *i != Island::Wallpaper);
    }
    if let Some(mut p) = picture {
        match accent {
            Some(a) => {
                st.accent = a;
                st.cfg.bar.order.retain(|i| *i != Island::Wallpaper);
            }
            None => {
                st.accent = smooth_core::color::accent(&p.rgba()).unwrap_or(st.accent);
                p.blur(9);
            }
        }
        st.wallpaper = Some(Bitmap::new(p.w, p.h, p.bgra));
    }
    st.dark = dark;
    st.accent_now = st.accent;
    st.pal = st.palette(&st.cfg.look.colors);
    let app = |id: &str, name: &str, t: &str| os::apps::App { id: id.into(), name: name.into(), target: t.into(), ..Default::default() };
    st.apps = vec![
        app("Microsoft.Windows.Explorer", "Explorer", ""),
        app("Microsoft.WindowsNotepad_8wekyb3d8bbwe!App", "Notepad", ""),
        app("Microsoft.WindowsCalculator_8wekyb3d8bbwe!App", "Calculator", ""),
        app("Microsoft.Paint_8wekyb3d8bbwe!App", "Paint", ""),
        app("Microsoft.WindowsTerminal_8wekyb3d8bbwe!App", "Terminal", ""),
        app("MSEdge", "Microsoft Edge", ""),
        app("Notes", "Notes", ""),
        app("windows.immersivecontrolpanel_cw5n1h2txyewy!microsoft.windows.immersivecontrolpanel", "Settings", ""),
    ];
    let notes = &mut st.apps[6];
    (notes.target, notes.remove) = (r"C:\Program Files\Notes\notes.exe".into(), Remove::Entry(Entry { name: "Notes".into(), ..Default::default() }));
    let ids: Vec<String> = st.apps.iter().map(|a| a.id.clone()).collect();
    st.taskbar_pins = ids[..5].to_vec();
    st.tasks = ids
        .iter()
        .enumerate()
        .map(|(i, id)| Task { id: id.clone(), windows: if i % 2 == 0 { (0..1 + i as isize / 3).map(|k| (i * 10) as isize + k + 1).collect() } else { vec![] }, pinned: i < 5 })
        .collect();
    for t in &st.tasks {
        for w in &t.windows {
            st.owner.insert(*w, t.id.clone());
            let title = match w {
                1 => "Pictures",
                21 => "Calculator",
                41 => "cargo build",
                42 => "~/projects",
                61 => "Packing list",
                62 => "Recipes",
                _ => "Ideas for the garden",
            };
            st.wins.push(os::wins::Win { hwnd: *w, title: title.into(), aumid: t.id.clone(), exe: String::new(), pid: 1, minimized: w % 4 == 3, monitor: 1 });
        }
    }
    st.active = 21;
    st.attention.insert(61);
    st.switch = st.wins.iter().map(|w| w.hwnd).collect();
    st.selected = 1;
    let mut cover = vec![];
    for y in 0..96u32 {
        for x in 0..96u32 {
            let d = ((x as f32 - 60.0).hypot(y as f32 - 38.0) / 26.0).min(1.0);
            cover.extend_from_slice(&[(150.0 - 70.0 * d) as u8, (120.0 + 60.0 * (1.0 - d)) as u8, (240.0 - 60.0 * d - y as f32 * 0.6) as u8, 255]);
        }
    }
    let cover = Arc::new(Pixels { w: 96, h: 96, bgra: cover });
    let tint = smooth_core::color::accent(&cover.rgba());
    st.cover = Some((cover.clone(), Bitmap::new(96, 96, cover.bgra.clone()), tint));
    st.track = Some(os::media::Track {
        start: 0.0,
        app: "MSEdge".into(),
        title: "Northern Lights".into(),
        artist: "The Quiet Hours".into(),
        cover: Some(cover),
        playing: true,
        position: 83.0,
        duration: 214.0,
        at: Instant::now(),
        can_next: true,
        can_prev: true,
        can_seek: true,
        sources: 2,
        others: vec![],
    });
    let dev = |id: &str, name: &str, h| os::audio::Device { id: id.into(), name: name.into(), headphones: h };
    let ses = |exe: &str, volume, muted| os::audio::Session { exe: exe.into(), volume, muted, playing: true };
    st.sound = os::audio::Sound {
        volume: 0.62,
        muted: false,
        device: "a".into(),
        devices: vec![dev("a", "Headphones", true), dev("b", "Desk speakers", false)],
        sessions: vec![ses(r"C:\Windows\explorer.exe", 0.8, false), ses(r"C:\Windows\notepad.exe", 0.4, true), ses("", 0.5, false)],
        mic: "c".into(),
        mic_muted: false,
    };
    let wifi = |s: &str, signal, secure, known, connected| os::net::Wifi { ssid: s.into(), signal, secure, known, connected, profile: String::new() };
    let bt = |n: &str, connected, battery| os::net::Bluetooth { name: n.into(), connected, battery, phone: false };
    st.net = os::net::Net {
        online: true,
        name: "Lighthouse".into(),
        wireless: true,
        bars: 3,
        wifi: Some(true),
        airplane: Some(false),
        hotspot: Some(false),
        vpns: vec![os::vpn::Vpn { name: "Office".into(), connected: true }],
        dialing: None,
        switched: 0,
        scanning: false,
        bluetooth: Some(true),
        networks: vec![wifi("Lighthouse", 90, true, true, true), wifi("Harbour Guest", 70, false, false, false), wifi("Library", 40, true, false, false)],
        blocked: false,
        failed: Some("Harbour Guest".into()),
        devices: vec![bt("Headphones", true, Some(80)), bt("Keyboard", false, None)],
    };
    st.wifi_ask = Some("Library".into());
    st.battery = Some(os::power::Battery { percent: 78, charging: false, plugged: false, saver: false, minutes: Some(312) });
    st.screens = vec![os::power::Screen { monitor: 1, level: 0.7 }];
    st.mode = Some(os::power::Mode::Balanced);
    st.plans = vec![os::power::Plan { id: 1, name: "Balanced".into(), active: true }, os::power::Plan { id: 2, name: "High performance".into(), active: false }];
    const GB: u64 = 1 << 30;
    let disk = |letter, label: &str, free, total, busy| os::stats::Disk { letter, label: label.into(), free: free * GB, total: total * GB, busy };
    st.stats = os::stats::Stats { cpu: 0.41, mem_used: 27 * GB, mem_total: 32 * GB, disks: vec![disk('C', "", 296, 953, 0.23), disk('D', "Games", 120, 1862, 0.04)], down: 1.4e6, up: 9.2e4 };
    st.cpu = (0..60).map(|i| 0.25 + 0.2 * (i as f32 * 0.35).sin().abs() + if i % 13 == 0 { 0.25 } else { 0.0 }).collect();
    st.traffic = (0..60).map(|i| (6e5 + 5e5 * (i as f32 * 0.3).sin(), 1e5 + 8e4 * (i as f32 * 0.5).cos())).collect();
    st.top = [("explorer", 0.12, 900), ("notepad", 0.06, 420), ("regedit", 0.02, 300), ("write", 0.01, 210), ("hh", 0.01, 120), ("splwow64", 0.0, 80)]
        .iter()
        .map(|p| os::stats::Process { exe: format!(r"C:\Windows\{}.exe", p.0), cpu: p.1, memory: p.2 << 20 })
        .collect();
    let utc = os::util::now();
    let note = |id, app: &str, aumid: &str, title: &str, body: &str, ago| os::notify::Note {
        id,
        app: app.into(),
        aumid: aumid.into(),
        title: title.into(),
        body: body.into(),
        at: utc - ago,
        face: None,
        ..Default::default()
    };
    st.notes = vec![
        note(1, "Mail", "MSEdge", "Olek Kowal", "Are we still on for tomorrow? I can bring the prints.", 240),
        note(2, "Calendar", "Microsoft.WindowsNotepad_8wekyb3d8bbwe!App", "Design review", "Starts in 15 minutes in the small room", 3000),
    ];
    st.code = Some(Code { digits: "482913".into(), from: "Messages".into(), copied: false, until: Instant::now() + Duration::from_secs(60) });
    for (t, k) in [
        (500, StashKind::Text("https://www.rust-lang.org/learn".into())),
        (90, StashKind::Files(vec![r"C:\Windows\notepad.exe".into(), "b".into()])),
        (40, StashKind::Text("Meet at the north entrance, 13:00".into())),
        (5, StashKind::Code { code: "482913".into(), from: "Messages".into() }),
    ] {
        st.stash.push(k, utc - t, None);
    }
    st.stash.items[1].pinned = true;
    st.todos = [("Send the invoice", false), ("Water the plants", false), ("Book train tickets", true)].iter().map(|t| Todo { text: t.0.into(), done: t.1, day }).collect();
    let ev = |t: &str, place: &str, d: i64, m: i64, len: i64| Event { title: t.into(), place: place.into(), start: day.add(d).at(m), end: day.add(d).at(m + len), all_day: false };
    st.events = vec![ev("Design review", "Small room", 0, 990, 45), ev("Dinner with Ola", "", 0, 1140, 90), ev("Dentist", "", 2, 600, 30), ev("Release day", "", 4, 540, 60)];
    st.own = vec![OwnEvent { title: "Call the bank".into(), start: day.at(17 * 60 + 30) }];
    st.weather = Some(Weather {
        temp: 17.0,
        feels: 15.4,
        wind: 14.0,
        humidity: 62.0,
        sky: Sky::Partly,
        day: true,
        hours: (0..24).map(|i| (((16 + i) % 24) as u8, 17.0 - i as f32 * 0.4, if i % 5 == 3 { Sky::Rain } else { Sky::Partly }, i as f32 * 7.0 % 60.0)).collect(),
        days: (0..7).map(|i| (day.add(i), 6.0 + i as f32, 15.0 + (i % 3) as f32 * 2.0, [Sky::Partly, Sky::Rain, Sky::Clear][i as usize % 3])).collect(),
        more: (0..7).map(|i| smooth_core::feeds::Day { rain: (i * 23 % 80) as f32, wind: 9.0 + i as f32 * 3.0, sun: Some((435, 965)), hours: (0..24).map(|h| (h as u8, 6.0 + i as f32 + 9.0 * (1.0 - ((h as f32 - 15.0) / 12.0).abs().min(1.0)), if h % 5 == 3 { Sky::Rain } else { Sky::Partly }, (h * 7 % 60) as f32)).collect() }).collect(),
    });
    let win = |label: &str, used, left, length| Window { label: label.into(), used, resets_at: utc + left, length };
    let plan = |id: &str, name: &str, maker: &str, windows, ago| Plan { id: id.into(), name: name.into(), maker: maker.into(), windows, seen: utc - ago, spare: 0 };
    st.accounts = vec![
        plan("claude", "Claude", "Claude", vec![win("", 58.0, 7200, 18000), win("", 34.0, 4 * 86400, 7 * 86400)], 0),
        plan("codex", "Codex", "Codex", vec![win("", 81.0, 9000, 18000), win("", 61.0, 2 * 86400, 7 * 86400)], 4000),
    ];
    st.found = crate::jobs::Found { t3: Some(2), claude: true, ..Default::default() };
    st.github = (0..200).map(|i| (day.add(i - 199), [0, 2, 1, 3, 4, 0, 1][(i * i) as usize % 7], (i * i) as u32 % 7 * 2)).map(|(d, l, n)| (d, l, if l == 0 { 0 } else { n.max(1) })).collect();
    for d in 0..7 {
        for (i, a) in ids.iter().enumerate().take(5) {
            st.screen.add(day.add(-d), a, 900 * (5 - i as i64) + d * 700);
        }
    }
    st.recent = vec![("notepad.exe".into(), r"C:\Windows\notepad.exe".into()), ("win.ini".into(), r"C:\Windows\win.ini".into())];
    st.wallpapers = os::wallpaper::choices(12);
    st.towns = vec![];
    st
}

/// A call and two downloads.
fn busy(st: &mut State) {
    st.cfg.bar.settle();
    let ago = Instant::now().checked_sub(Duration::from_secs(754)).unwrap_or_else(Instant::now);
    st.call = Some(Call { exe: "Notes".into(), since: ago, quiet: false, voice: None, deaf: false, muted: false, leaving: false });
    st.sound.mic_muted = true;
    st.sound.sessions.push(os::audio::Session { exe: "Notes".into(), volume: 0.55, muted: false, playing: true });
    let one = |name: &str, have, total, speed, done| smooth_core::downloads::Download { name: name.into(), have, total, speed, done, place: "C:\\".into(), file: done.then(|| "C:\\notes.pdf".into()) };
    st.downloads = vec![one("Hades II", 7_300_000_000, Some(17_800_000_000), 41e6, false), one("lecture-07.mp4", 245_000_000, None, 12e6, false), one("notes.pdf", 1_200_000, None, 0.0, true)];
}

/// Weather that somebody made up: a front that comes in from the west.
fn sample_map(now: i64) -> map::Forecast {
    let hour = |t: usize| {
        let one = |x: f32, y: f32| {
            let t = t as f32;
            let d = x - 0.1 - t * 0.05 + 0.25 * y;
            let bumps = 0.6 + 0.4 * (9.0 * x + 7.0 * y + t).sin();
            let turn = (d * 4.0).clamp(-1.0, 1.0);
            map::Spot { rain: 9.0 * bumps * (-(d * 6.0).powi(2)).exp(), temp: 6.0 + 8.0 * x + 7.0 * y - 5.0 * turn, wind: 14.0 + 30.0 * (-(d * 3.0).powi(2)).exp(), from: 230.0 - 50.0 * turn }
        };
        let (w, h) = (map::COLS, map::ROWS);
        std::iter::once(one(0.5, 0.5)).chain((0..w * h).map(|i| one((i % w) as f32 / (w - 1) as f32, (i / w) as f32 / (h - 1) as f32))).collect()
    };
    map::Forecast { start: now - now.rem_euclid(3600), hours: (0..=map::HOURS).map(hour).collect() }
}
