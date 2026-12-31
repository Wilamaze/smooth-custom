//! Doing what was asked for.
use crate::app::{App, Tick};
use crate::jobs;
use crate::overlay::{grows_from, Slot};
use crate::state::*;
use crate::surface::{Poke, STEP};
use crate::views::topic;
use smooth_core::edit::TextBox;
use smooth_core::i18n::tr;
use smooth_core::removal::Remove;
use smooth_core::stash::StashKind;
use smooth_core::store::{OwnEvent, Todo};
use smooth_core::tasks::{extra, Extra};
use smooth_core::{quickadd, Rect};
use smooth_platform::{apps, audio, clipboard, media, net, notify, power, taskbar, tray, util, wallpaper, wins};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::RECT;

/// Where an action was started.
#[derive(Clone, Copy)]
pub struct At {
    pub monitor: isize,
    pub slot: Slot,
    pub from: Rect,
    pub x: f32,
    pub y: f32,
}

impl App {
    /// To the window of a player, or start it.
    pub fn to_player(&mut self, app: &str) {
        if let Some(a) = crate::views::home::player_target(&self.st, app) {
            let at = self.keyboard();
            self.act(a, at);
        }
    }
    pub fn show_desktop(&mut self) {
        self.close(false);
        if !taskbar::toggle_desktop() {
            self.say(tr("Show desktop"), tr("Something went wrong"));
        }
    }
    pub fn act(&mut self, a: Act, mut at: At) {
        // A menu is gone once something was chosen from it. The next one takes its place.
        if at.slot == Slot::Menu {
            if let (Act::Open(What::Menu(_)), Some(p)) = (&a, &self.shown.menu) {
                (at.x, at.y) = (p.from.x, p.from.y);
            }
            self.close_menu();
        }
        // From one page of a panel to the next it stays where it is.
        self.pressed = match at.slot {
            Slot::Bar(i) => Some(i),
            Slot::Pop => self.shown.panel.as_ref().and_then(|p| p.owner),
            _ => None,
        };
        self.carry_out(a, at);
        self.pressed = None;
    }
    fn carry_out(&mut self, a: Act, at: At) {
        match a {
            Act::None | Act::Slide(_) => {}
            Act::Open(What::Menu(m)) => {
                // A menu of the bar has nothing to do with the panel that is open next to it.
                if matches!(at.slot, Slot::Bar(i) if self.shown.panel.as_ref().is_some_and(|p| grows_from(&self.st, p) != Some(i))) {
                    self.close(false);
                }
                self.open_menu(What::Menu(m), at.monitor, at.x, at.y)
            }
            // It must not take the keyboard from whatever the screenshot is for.
            Act::Open(What::Shot) => self.open_soft(What::Shot, at.monitor, at.from),
            Act::Open(w) => {
                let from = match at.slot {
                    _ if matches!(w, What::Windows(_)) => Some(at.from),
                    Slot::Pop => self.shown.panel.as_ref().filter(|p| p.owner.is_some() && p.monitor == at.monitor).map(|p| p.from),
                    _ => None,
                };
                self.open(w, Some(at.monitor), from)
            }
            Act::Toggle(w) => {
                if self.is_open(&w, at.monitor) && !self.soft {
                    self.close(true)
                } else if matches!(w, What::Settings(_)) && self.shown.parked.is_some() {
                    // They are there already, behind what was opened since.
                    self.close(false)
                } else {
                    let from = matches!(at.slot, Slot::Bar(_)).then_some(at.from);
                    self.open(w, Some(at.monitor), from)
                }
            }
            Act::Close if matches!(self.panel(), Some(What::Settings(_))) => self.shut(true),
            Act::Close => self.close(true),

            // What is no app cannot be started, only opened.
            Act::App(id) | Act::Launch(id) | Act::NewWindow(id) | Act::Admin(id) if extra(&id).is_some() => match extra(&id) {
                Some(Extra::Bin) => self.act(Act::Url(smooth_platform::shelf::BIN.into()), at),
                Some(Extra::Folder(p)) => self.act(Act::Toggle(What::Files(p.into())), at),
                _ => {}
            },
            Act::CloseApp(id) if extra(&id).is_some() => {}
            Act::FolderPin => jobs::choose_folder(&self.link),
            Act::LinePin => {
                let line = smooth_core::tasks::new_line(self.st.pins());
                self.act(Act::Pin(line), at)
            }
            Act::SpacePin => {
                let space = smooth_core::tasks::new_space(self.st.pins());
                self.act(Act::Pin(space), at)
            }
            Act::Group => {
                self.set(|c| c.bar.grouped ^= true);
                // Its place is at the end, so it is there. Taken off again, it stays away.
                if self.st.cfg.bar.grouped {
                    self.act(Act::Pin(smooth_core::tasks::BIN.into()), at);
                }
            }
            Act::BinEmpty => {
                self.close(false);
                smooth_platform::shelf::empty_bin(self.link.post(crate::jobs::Msg::Moved));
            }
            Act::App(id) => self.app(&id, at.monitor),
            Act::Windows(id) => self.open(What::Windows(id), Some(at.monitor), Some(at.from)),
            Act::Launch(id) => self.launch(id, false),
            Act::Admin(id) => self.launch(id, true),
            Act::NewWindow(id) => self.launch(id, false),
            Act::Pin(id) => {
                let mut v = self.st.pins().to_vec();
                if !v.contains(&id) {
                    v.push(id);
                }
                self.set(|c| c.bar.pins = Some(v));
            }
            Act::Unpin(id) => {
                let mut v = self.st.pins().to_vec();
                v.retain(|p| *p != id);
                self.set(|c| c.bar.pins = Some(v));
            }
            Act::Folder(i) => self.open_folder(i),
            Act::FolderNew(id) => {
                let mut i = 0;
                self.set(|c| i = c.search.new_folder(crate::views::start::NEW_FOLDER, id.into_iter().collect()));
                self.rename_folder(i);
            }
            Act::FolderPut(i, id, on) => self.set(|c| c.search.put(i, &id, on)),
            Act::FolderPick => {
                self.set_field(Some(Field::Search));
                self.st.picking ^= true;
                self.st.letter = 0;
                self.dirty |= topic::VIEW;
            }
            Act::FolderRename(i) => self.rename_folder(i),
            Act::FolderDelete(i) => {
                self.open_folder(None);
                self.set(|c| {
                    if i < c.search.folders.len() {
                        c.search.folders.remove(i);
                    }
                });
            }
            Act::AppHidden(id, on) => self.set(|c| c.search.hide(&id, on)),
            Act::HiddenOpen => {
                self.st.hidden_open ^= true;
                self.dirty |= topic::VIEW;
            }
            Act::Letter(i) => self.go_to_letter(i, at.monitor),
            Act::Uninstall(id) => {
                self.expect();
                self.close(false);
                if let Some(a) = self.st.app(&id).cloned() {
                    if matches!(a.remove, Remove::Package(_)) {
                        self.say(&tr("Uninstalling {}").replace("{}", &a.name), "");
                    }
                    jobs::uninstall(&self.link, a);
                }
            }
            Act::HideApp(id) => self.set(|c| c.bar.hidden_apps.push(id)),
            Act::ChooseIcon(id) => {
                self.close(false);
                jobs::choose_icon(&self.link, id);
            }
            Act::ResetIcon(id) => self.set(|c| {
                c.bar.icons.remove(&id);
            }),
            Act::CloseApp(id) => {
                for h in self.windows_of(&id, at.monitor) {
                    wins::close(h);
                }
            }
            Act::EndTask(id) => {
                let mut pids: Vec<u32> = self.st.wins.iter().filter(|w| self.st.owner.get(&w.hwnd) == Some(&id)).map(|w| w.pid).collect();
                pids.sort_unstable();
                pids.dedup();
                let failed = pids.into_iter().filter(|p| !wins::end_task(*p)).count();
                if failed > 0 {
                    self.say(tr("Blocked by Windows"), &self.st.app_name(&id));
                }
            }
            Act::EndProcess(pid) => {
                if !wins::end_task(pid) {
                    self.say(tr("Blocked by Windows"), "");
                }
            }
            Act::Window(h) => {
                self.close(false);
                wins::activate(h);
            }
            Act::ShowDesktop => self.show_desktop(),
            Act::CloseWindow(h) => {
                wins::close(h);
                self.st.wins.retain(|x| x.hwnd != h);
                self.st.switch.retain(|x| *x != h);
                self.switch_all.retain(|x| *x != h);
                self.st.selected = self.st.selected.min(self.st.switch.len().saturating_sub(1));
                self.dirty |= topic::ALL;
                self.after(Tick::Windows, 200);
            }

            Act::Media(c) => {
                if c == media::Cmd::Toggle {
                    // Do not wait for the player to answer.
                    if let Some(t) = &mut self.st.track {
                        (t.position, t.at, t.playing) = (t.now(), Instant::now(), !t.playing);
                        self.dirty |= topic::MEDIA;
                    }
                }
                let _ = self.to.media.send(c);
            }
            Act::GoTo(i) => {
                let Some(t) = &self.st.track else { return };
                let Some((app, title)) = (if i == 0 { Some((t.app.clone(), t.title.clone())) } else { t.others.get(i - 1).map(|o| (o.app.clone(), o.title.clone())) }) else { return };
                if smooth_platform::tabs::browser(&app) {
                    self.expect();
                    self.close(false);
                    wins::let_forward();
                    let link = self.link.clone();
                    util::thread("tab", move || {
                        if !smooth_platform::tabs::go(&app, &title) {
                            link.send(crate::jobs::Msg::NoTab(app));
                        }
                    });
                } else {
                    self.to_player(&app);
                }
            }
            Act::Timer(s) => self.timer(s, false),
            Act::Focus => self.timer(self.st.cfg.home.focus_minutes * 60, true),
            Act::TimerPause => {
                if let Some(t) = &mut self.st.timer {
                    match t.paused.take() {
                        Some(left) => t.ends = Instant::now() + left,
                        None => t.paused = Some(t.left()),
                    }
                }
                self.cancel(Tick::Second);
                self.dirty |= topic::TIMER;
            }
            Act::TimerStop => {
                self.st.timer = None;
                self.cancel(Tick::Second);
                self.dirty |= topic::TIMER;
            }

            Act::Tab(t) => {
                self.set_field(None);
                self.st.tab = t;
                if !self.st.cfg.home.lists {
                    self.set(|c| c.home.lists = true);
                }
                self.dirty |= topic::VIEW;
            }
            Act::Paste(id) => self.paste(id),
            Act::StashCopy(id) => self.copy_item(id),
            Act::Sort(s) => self.sort_clips(s),
            Act::Words(p) => {
                self.close(true);
                jobs::words(&self.link, p);
            }
            Act::Edit(p) => self.draw_on(p),
            Act::StashPin(id) => {
                if let Some(i) = self.st.stash.items.iter_mut().find(|i| i.id == id) {
                    i.pinned ^= true;
                }
                self.forget_pictures(vec![]);
            }
            Act::StashDelete(id) => {
                let gone = self.st.stash.remove(id);
                self.forget_pictures(gone);
            }
            Act::StashClear => {
                let gone = self.st.stash.clear();
                self.forget_pictures(gone);
            }
            Act::TodoDone(i) => {
                if let Some(t) = self.st.todos.get_mut(i) {
                    t.done ^= true;
                }
                self.todos_changed();
            }
            Act::TodoDelete(i) => {
                if i < self.st.todos.len() {
                    self.st.todos.remove(i);
                }
                self.todos_changed();
            }
            Act::Agent(id) => {
                if self.st.toast.as_ref().is_some_and(|t| t.to == To::Thread(id.clone())) {
                    self.st.toast = None;
                    self.dirty |= topic::NOTES;
                }
                if let Some(link) = smooth_platform::agents::root().and_then(|r| smooth_platform::agents::link(&r, &id)) {
                    self.act(Act::Url(link), at);
                }
            }
            Act::NoteOpen(id) => {
                let note = self.st.notes.iter().find(|n| n.id == id).or(self.st.toast.as_ref().map(|t| &t.note)).cloned();
                self.dismiss(id);
                match note {
                    Some(notify::Note { click: Some(notify::Click::Open(l)), .. }) => self.act(Act::Url(l), at),
                    Some(n) if n.click.is_some() && !n.aumid.is_empty() && !self.run.hands_off => self.tell(n),
                    Some(n) if !n.aumid.is_empty() => self.show(&self.st.sender(&n)),
                    _ => {}
                }
            }
            Act::NoteDismiss(id) => self.dismiss(id),
            Act::NotesClear => {
                self.to.notes(notify::Cmd::Clear);
                self.st.notes.clear();
                self.st.toast = None;
                self.dirty |= topic::NOTES;
                // There is nothing left to look at.
                if self.panel() == Some(&What::Widget(smooth_core::config::Island::Alerts)) {
                    self.close(true);
                }
            }
            Act::CopyCode => {
                if let Some(c) = self.st.code.clone() {
                    if self.copy(&c.digits) {
                        self.st.code = Some(Code { copied: true, until: Instant::now() + Duration::from_millis(1800), ..c });
                        self.dirty |= topic::PILL;
                    }
                }
            }

            Act::Day(d) => {
                self.st.day = d;
                self.dirty |= topic::VIEW;
            }
            Act::BigMusic if self.panel() == Some(&What::Player) => {
                let to = crate::views::home::song_opens(&self.st);
                self.st.big_music = to == What::Home;
                self.open(to, Some(at.monitor), None);
            }
            Act::BigMusic => {
                self.st.big_music ^= true;
                self.dirty |= topic::MEDIA | topic::VIEW;
            }
            Act::Lists => {
                self.set_field(None);
                self.set(|c| c.home.lists ^= true);
            }
            Act::EventDelete(i) => {
                if i < self.st.own.len() {
                    self.st.own.remove(i);
                }
                self.events_changed();
            }
            Act::Field(f) => self.set_field(Some(f)),
            Act::Submit(f) => self.submit(f),
            Act::Result(i) => {
                if let Some(h) = self.st.results.get(i).cloned() {
                    self.act(h.act, at);
                }
            }

            Act::Session(s) => {
                self.close(false);
                self.save();
                match s {
                    Session::Lock => util::session::lock(),
                    Session::Sleep => util::session::sleep(),
                    Session::Hibernate => util::session::hibernate(),
                    Session::SignOut => util::session::sign_out(),
                    Session::Restart => util::session::restart(),
                    Session::ShutDown => util::session::shut_down(),
                }
            }

            Act::Wifi(on) => {
                self.st.net.wifi = Some(on);
                self.switch(net::Cmd::WifiPower(on));
                if on {
                    self.after(Tick::Rescan, 0);
                }
                self.dirty |= topic::NET;
            }
            Act::Airplane(on) => {
                self.st.net.airplane = Some(on);
                if on {
                    for x in [&mut self.st.net.wifi, &mut self.st.net.bluetooth] {
                        *x = x.map(|_| false);
                    }
                }
                self.switch(net::Cmd::Airplane(on));
                self.dirty |= topic::NET;
            }
            Act::Hotspot(on) => {
                self.st.net.hotspot = Some(on);
                self.switch(net::Cmd::Hotspot(on));
                self.dirty |= topic::NET;
            }
            Act::Vpn(name, on) => {
                let _ = self.to.net.send(net::Cmd::Vpn(name, on));
            }
            Act::RefreshWifi => self.after(Tick::Rescan, 0),
            Act::Bluetooth(on) => {
                self.st.net.bluetooth = Some(on);
                self.switch(net::Cmd::BluetoothPower(on));
                self.dirty |= topic::NET;
            }
            Act::Connect(ssid, ask) => {
                if ask {
                    self.st.drafts.insert(Field::WifiPassword, TextBox::default());
                    self.st.wifi_ask = Some(ssid);
                    self.set_field(Some(Field::WifiPassword));
                    self.dirty |= topic::VIEW;
                } else {
                    self.st.wifi_ask = None;
                    let _ = self.to.net.send(net::Cmd::Connect(ssid, None));
                }
            }
            Act::Disconnect => {
                let _ = self.to.net.send(net::Cmd::Disconnect);
            }
            Act::Output(id) => {
                self.st.sound.device.clone_from(&id);
                let _ = self.to.audio.send(audio::Cmd::Device(id));
                self.dirty |= topic::SOUND;
            }
            Act::AllNotes => {
                self.st.all_notes ^= true;
                self.dirty |= topic::ALL;
            }
            Act::CallOpen => {
                if let Some(id) = self.st.call_app() {
                    self.show(&id);
                }
            }
            Act::CallMic => self.call_mic(),
            Act::CallSound => self.call_sound(),
            Act::CallLeave => self.call_leave(),
            Act::Mixer => {
                self.st.mixer ^= true;
                let _ = self.to.audio.send(audio::Cmd::Watch(self.st.mixer));
                self.dirty |= topic::SOUND;
            }
            Act::Mute => {
                self.st.sound.muted ^= true;
                let _ = self.to.audio.send(audio::Cmd::ToggleMute);
                self.dirty |= topic::SOUND;
            }
            Act::MuteApp(exe, on) => {
                for exe in self.st.family(&exe) {
                    for s in self.st.sound.sessions.iter_mut().filter(|s| s.exe == exe) {
                        s.muted = on;
                    }
                    let _ = self.to.audio.send(audio::Cmd::SessionMute(exe, on));
                }
                self.dirty |= topic::SOUND;
            }
            Act::Mode(m) => {
                self.st.mode = Some(m);
                let _ = self.to.power.send(power::Pick::Mode(m));
                self.dirty |= topic::POWER;
            }
            Act::Plan(id) => {
                self.st.plans.iter_mut().for_each(|p| p.active = p.id == id);
                let _ = self.to.power.send(power::Pick::Plan(id));
                self.dirty |= topic::POWER;
            }

            Act::Tray(i) => {
                let again = self.tray_click.take().is_some_and(|(k, t)| k == i && t.elapsed() < tray::double_click_time());
                if !again {
                    self.tray_click = Some((i, Instant::now()));
                    self.later(Tick::TrayClick, tray::double_click_time().as_millis() as u64);
                }
                self.tray_icon(i, at, if again { tray::Click::Double } else { tray::Click::Left });
            }
            Act::TrayMenu(i) => self.tray_icon(i, at, tray::Click::Right),

            Act::Wallpaper(p) => util::thread("set wallpaper", move || {
                wallpaper::set(&p);
            }),
            Act::ScreenDay(d) => {
                self.st.screen_day = d.clamp(-59, 0);
                self.dirty |= topic::VIEW | topic::SCREEN;
            }
            Act::Url(u) => {
                self.expect();
                self.close(false);
                let shot = u.starts_with("ms-screenclip:");
                util::thread("open", move || {
                    if shot {
                        // Our own panel should not be in the picture.
                        std::thread::sleep(Duration::from_millis(350));
                    }
                    util::open(&u);
                });
            }
            Act::Reveal(p) => {
                self.expect();
                self.close(false);
                util::thread("open", move || util::reveal(&p));
            }
            Act::Copy(t) => {
                if self.copy(&t) {
                    self.close(true);
                    self.say(tr("Copied"), &t);
                }
            }
            Act::Town(t) => {
                self.st.drafts.insert(Field::Town, TextBox::default());
                self.set_field(None);
                self.set(|c| c.weather.town = Some(t));
            }
            Act::Part(p) => {
                self.st.part = p;
                self.st.mix = None;
                self.show_ink();
                self.dirty |= topic::VIEW;
            }
            Act::Picture => jobs::choose_picture(&self.link),
            Act::TilePage(i) => {
                self.st.tiles = i;
                self.dirty |= topic::VIEW;
            }
            Act::Choosing => {
                let on = !self.st.choosing || self.panel() != Some(&What::Quick(Quick::Main));
                if self.panel() != Some(&What::Quick(Quick::Main)) {
                    self.open(What::Quick(Quick::Main), Some(at.monitor), None);
                }
                (self.st.choosing, self.st.mixer, self.st.tiles) = (on, false, 0);
                self.dirty |= topic::ALL;
            }
            Act::TilePin(t) => {
                self.set(|c| {
                    let all = &mut c.bar.tiles;
                    match all.iter().position(|x| *x == t) {
                        Some(i) => drop(all.remove(i)),
                        None => all.push(t),
                    }
                });
                self.dirty |= topic::ALL;
            }
            Act::Calc(k) => self.calc_key(k),
            Act::CalcUse(i) => {
                if let Some((_, is)) = self.st.tape.get(i).cloned() {
                    self.set_field(Some(Field::Calc));
                    self.st.drafts.entry(Field::Calc).or_default().insert(&is);
                    self.dirty |= topic::EDIT;
                }
            }
            Act::NoteNew => self.note_new(),
            Act::NoteShow(id) => self.note_show(id),
            Act::NoteLine(i) => self.note_line(i, usize::MAX),
            Act::NoteTick(i) => self.note_tick(i),
            Act::NoteKind(k) => self.note_kind(k),
            Act::NoteDelete => self.note_delete(),
            Act::NoteShift => self.note_shift(),
            Act::NotesFolder => {
                let dir = crate::tools::notes_dir();
                let _ = std::fs::create_dir_all(&dir);
                util::open(&dir.to_string_lossy());
            }
            Act::Book(b) => {
                self.st.book = b;
                self.dirty |= topic::LISTS;
            }
            Act::SpaceOpen(i) => self.space_open(i),
            Act::SpaceDelete(i) => {
                if i < self.st.spaces.len() {
                    self.st.spaces.remove(i);
                    self.spaces_changed();
                }
            }
            Act::Sites(i) => {
                self.st.sites = i;
                self.set_field(Some(if i.is_some() { Field::Site } else { Field::Space }));
                self.dirty |= topic::VIEW;
            }
            Act::SiteDelete(k) => {
                if let Some(s) = self.st.sites.and_then(|i| self.st.spaces.get_mut(i)).filter(|s| k < s.sites.len()) {
                    s.sites.remove(k);
                    self.spaces_changed();
                }
            }
            Act::SpaceQuiet(i) => {
                if let Some(s) = self.st.spaces.get_mut(i) {
                    s.quiet ^= true;
                    self.spaces_changed();
                }
            }
            Act::Jump(exe, args) => {
                self.expect();
                self.close(false);
                if !self.run.hands_off {
                    util::thread("launch", move || {
                        util::run(&exe, &args, false);
                    });
                }
            }
            Act::Document(id, file) => {
                self.close(false);
                self.hand_over(&id, vec![file])
            }
            Act::Tile => self.tile(),
            Act::TaskView => {
                self.close(false);
                if !self.run.hands_off {
                    smooth_platform::keys::task_view();
                }
            }
            Act::MapZoom(by) => self.zoom_map(by),
            Act::SkyOf(n) => {
                self.act(Act::Open(What::Weather), at);
                self.act(Act::SkyDay(n), at);
            }
            Act::PlanOf(d) => {
                self.act(Act::Open(What::Calendar), at);
                self.act(Act::Day(d), at);
            }
            Act::SkyDay(n) => {
                self.st.sky_day = n;
                self.dirty |= topic::WEATHER;
            }
            Act::MapPlay => {
                let m = &mut self.st.map;
                if let Some(last) = m.forecast().map(|f| f.last()) {
                    m.playing ^= true;
                    if m.playing && m.hour >= last {
                        m.hour = 0.0;
                    }
                    self.dirty |= topic::WEATHER;
                    self.later(Tick::Play, 0);
                }
            }
            Act::MapGrab => {}
            Act::MapHome => self.map_home(),
            Act::MapAgain => {
                self.st.map.failed = false;
                self.dirty |= topic::WEATHER;
                self.later(Tick::Map, 0);
            }
            Act::Set(f) => self.set(|c| f(c)),
            Act::Autostart(on) => {
                if let Err(e) = crate::install::set_autostart(on) {
                    self.say(tr("Something went wrong"), &e.message());
                }
                self.st.autostart = crate::install::autostart();
                self.dirty |= topic::VIEW;
            }
            Act::Claude(to) => {
                let done = if to == Claude::Code { crate::install::claude_setup() } else { crate::install::claude_undo() };
                match &done {
                    Ok(()) if to == Claude::Code => self.say("Claude Code", tr("Connected. The limits appear after its next answer.")),
                    Ok(()) => {}
                    Err(e) => self.say(tr("Something went wrong"), e),
                }
                if done.is_ok() || to == Claude::Off {
                    self.set(|c| c.ai.claude = to != Claude::Off);
                }
                self.after(Tick::Limits, 0);
                self.st.claude_ready = crate::install::claude_ready();
                self.dirty |= topic::VIEW | topic::LIMITS;
            }
            Act::LookForUpdate => self.look_for_update(),
            Act::Update => {
                if let (Some(r), false) = (self.st.update.newer().cloned(), self.st.update.busy()) {
                    self.st.update.stage = Stage::Fetching(0.0);
                    self.dirty |= topic::UPDATE;
                    crate::update::fetch(&self.link, r, self.run.trial);
                }
            }
            Act::Wheel => {}
            Act::Ink(i) => {
                self.set_field(None);
                self.st.ink = i;
                self.show_ink();
            }
            Act::Preset(i) => {
                let at = self.st.part;
                self.st.mix = None;
                self.set(|c| c.look.wear_preset(at, i));
                self.dirty |= topic::VIEW;
            }
            Act::Theme(i) => {
                let at = self.st.part;
                self.st.mix = None;
                self.set(|c| c.look.wear_theme(at, i));
                self.dirty |= topic::VIEW;
            }
            Act::ThemeDelete(i) => {
                let at = self.st.part;
                self.set_field(None);
                self.st.mix = None;
                self.set(|c| c.look.remove_theme(at, i));
                self.dirty |= topic::VIEW;
            }
            Act::Mix(m) => self.mix(m),
            Act::MixNew => {
                self.set_field(None);
                let at = self.st.part;
                // It begins with the colours there are, written out, so that it stays the same whatever Windows does.
                let now = [Ink::Back, Ink::Fade, Ink::Accent].map(|i| self.st.ink_color(i).0);
                let mut new = None;
                self.set(|c| new = c.look.add_theme(at, (now[0], now[1]), now[2]));
                self.mix(new.map(Mix::Theme));
            }
            Act::Accent(hex) => {
                self.set_field(None);
                if self.st.mix == Some(Mix::Accent) {
                    self.st.mix = None;
                }
                self.dress(|_, a| *a = hex.into());
            }
            Act::AccentWith => {
                self.set_field(None);
                if self.st.mix == Some(Mix::Accent) {
                    self.st.mix = None;
                }
                let hex = self.st.cfg.look.accent_with(self.st.part, self.st.dark);
                self.dress(|_, a| *a = hex);
            }
            Act::Dress(f) => {
                self.dress(|c, _| f(c));
                if self.st.cfg.look.colors_of(self.st.part).clear && self.st.cfg.look.glass == smooth_core::config::Glass::Solid {
                    self.set(|c| c.look.glass = smooth_core::config::Glass::Live);
                }
            }
            Act::PointerMore => {
                self.st.pointer_more ^= true;
                self.dirty |= topic::VIEW;
            }
            Act::Moment(m) => {
                self.st.moment = m;
                self.dirty |= topic::VIEW;
            }
            Act::Effect(b) => {
                let m = self.st.moment;
                self.set(|c| *c.look.effects.at(m) = b);
                // A click shows itself.
                if m != smooth_core::config::Moment::Click {
                    self.burst(b, smooth_platform::util::cursor());
                }
            }
            Act::Finer => {
                self.st.finer ^= true;
                self.dirty |= topic::VIEW;
            }
            Act::Export => {
                let to = smooth_platform::util::downloads_dir().join("Gumdrop settings.toml");
                // Whose mail it is nobody else has to know.
                let mut c = self.st.cfg.clone();
                c.mail.address.clear();
                (c.phone.device, c.phone.muted) = Default::default();
                match c.save(&to) {
                    Ok(()) => {
                        self.say("Saved to Downloads", "Gumdrop settings.toml");
                        util::thread("open", move || util::reveal(&to.to_string_lossy()));
                    }
                    Err(e) => self.say("Something went wrong", &e.to_string()),
                }
            }
            Act::Import => jobs::choose_settings(&self.link),
            Act::Usual => {
                if std::mem::replace(&mut self.st.sure, false) {
                    let c = self.st.cfg.usual();
                    self.adopt(c);
                } else {
                    self.st.sure = true;
                    self.dirty |= topic::VIEW;
                }
            }
            Act::Awake => {
                self.st.awake ^= true;
                util::keep_awake(self.st.awake);
                self.dirty |= topic::VIEW;
            }
            Act::NightLight => {
                let on = smooth_platform::night::on();
                if on.is_some_and(|on| self.run.hands_off || smooth_platform::night::switch(!on)) {
                    self.st.night = on.map(|on| !on);
                    // What Windows makes of it.
                    self.later(Tick::Night, 1800);
                } else {
                    util::open("ms-settings:nightlight");
                    self.say("Turn it on there once", "After that, you can control it from Gumdrop.");
                }
                self.dirty |= topic::VIEW;
            }
            Act::Seek(p, row) => {
                // It would only show what is being looked for.
                self.st.drafts.remove(&Field::Settings);
                self.act(Act::Open(What::Settings(p)), at);
                if row == "Animate panel content" {
                    self.st.finer = true;
                }
                (self.st.led_to, self.reveal) = (Some(row).filter(|r| !r.is_empty()), true);
                self.dirty |= topic::VIEW;
                self.cancel(Tick::Sought);
                self.after(Tick::Sought, 2600);
            }
            Act::MailOpen(_) | Act::MailSeen(..) | Act::MailStar(..) | Act::MailAll | Act::MailAway(..) | Act::MailBrowse(_) | Act::MailReply(_) | Act::MailOut | Act::MailLook | Act::MailMore | Act::MailFind | Act::MailUnfind => self.mail_act(a, at),
            Act::MailLeave => self.mail_leave(),
            Act::Piece(i) => {
                self.st.piece = Some(i);
                self.dirty |= topic::VIEW;
            }
            Act::Desk(d) => {
                smooth_platform::desk::act(d);
                self.st.desk = None;
            }
            Act::PieceStep(right) => {
                if let Some(i) = self.st.piece {
                    let mut b = self.st.cfg.bar.clone();
                    b.take_apart();
                    let seen: Vec<_> = b.order.iter().copied().filter(|x| crate::layout::there(&self.st, *x)).collect();
                    b.step(i, right, |x| seen.contains(&x));
                    self.set(|c| c.bar = b);
                    self.dirty |= topic::VIEW;
                }
            }
            Act::PieceEdge(e) => {
                if let Some(i) = self.st.piece {
                    self.set(|c| {
                        c.bar.take_apart();
                        c.bar.send(i, e);
                    });
                    self.dirty |= topic::VIEW;
                }
            }
            Act::PieceSide(s) => {
                if let Some(i) = self.st.piece {
                    self.set(|c| {
                        c.bar.take_apart();
                        c.bar.place_bubble(i, s.at());
                    });
                    self.dirty |= topic::VIEW;
                }
            }
            Act::PhoneTab(_) | Act::PhoneAnswer(_) | Act::PhoneSend | Act::PhonePress(..) | Act::PhoneChat(_) | Act::PhoneNew | Act::PhoneSay(..) | Act::PhoneOpen(_) | Act::PhoneLine(..) | Act::PhoneStar(_) | Act::PhoneAsk | Act::PhoneForget | Act::PhoneGo | Act::PhoneCall(..) | Act::PhoneHold(_) | Act::PhoneKeys | Act::PhoneKey(_) | Act::PhoneClear | Act::PhoneMute(_) | Act::PhoneShow | Act::PhoneLook | Act::PhoneCheck => self.phone_act(a, at),
            Act::Unfold(i) => {
                let v = &mut self.st.unfolded;
                match v.iter().position(|x| *x == i) {
                    Some(at) => drop(v.remove(at)),
                    None => v.push(i),
                }
                self.dirty |= topic::VIEW;
            }
            Act::LookCopy => {
                let code = smooth_core::share::code(&self.st.cfg.look, self.st.dark, self.st.accent_now);
                if self.copy(&code) {
                    self.st.look_copied = true;
                    self.cancel(Tick::Copied);
                    self.after(Tick::Copied, 2200);
                    self.dirty |= topic::VIEW;
                }
            }
            Act::LookBack => {
                if let Some(l) = self.st.look_before.take() {
                    (self.st.mix, self.st.look_said) = (None, None);
                    self.set(|c| c.look = *l);
                }
            }
            Act::InkClear => self.dye(None),
            Act::InkPick => {
                self.st.pick_for = Some(self.st.ink);
                crate::pick::colour(&self.link);
            }
            Act::ColorPicker => {
                self.st.pick_for = None;
                self.close(false);
                crate::pick::colour(&self.link);
            }
            Act::Quit => self.quit(),
            Act::RestartExplorer => util::thread("explorer", || {
                let mut pids: Vec<u32> = taskbar::explorer_bars().into_iter().map(wins::pid).collect();
                pids.dedup();
                for p in pids {
                    wins::end(p);
                }
                // Windows usually starts it again by itself.
                std::thread::sleep(Duration::from_secs(3));
                if taskbar::explorer_bars().is_empty() {
                    util::run("explorer.exe", "", false);
                }
            }),
        }
    }

    /// Go into a folder of Start, or back out of it.
    pub fn open_folder(&mut self, i: Option<usize>) {
        // This is also when a new name is taken over.
        self.set_field(Some(Field::Search));
        let name = i.and_then(|i| self.st.cfg.search.folders.get(i)).map(|f| f.name.clone());
        self.st.folder = i.filter(|_| name.is_some());
        self.st.drafts.insert(Field::Folder, TextBox::new(&name.unwrap_or_default()));
        (self.st.picking, self.st.letter) = (false, 0);
        self.dirty |= topic::VIEW;
    }
    fn rename_folder(&mut self, i: usize) {
        self.open_folder(Some(i));
        self.set_field(Some(Field::Folder));
        if let Some(t) = self.st.drafts.get_mut(&Field::Folder) {
            t.select_all();
        }
    }
    /// Scroll the apps to one of the letters beside them.
    pub fn letters_done(&mut self, n: usize, slot: Slot) {
        self.st.sliding = false;
        self.reletter(n, slot);
    }
    /// The pointer is held on the letters: go to the one it is next to.
    pub fn along_letters(&mut self, n: usize, slot: Slot, y: f32) {
        let Some(s) = self.screens[n].surface(slot) else { return };
        let near = s.page.out.spots.iter().filter_map(|p| if let Act::Letter(i) = p.act { Some((i, (s.rect.y + p.r.cy() - y).abs())) } else { None });
        let Some((i, _)) = near.min_by(|a, b| a.1.total_cmp(&b.1)) else { return };
        if i != self.st.letter {
            self.go_to_letter(i, self.screens[n].m.id);
        }
    }
    pub fn go_to_letter(&mut self, i: usize, monitor: isize) {
        let Some((_, y)) = crate::views::start::letters(&self.st).get(i).copied() else { return };
        let Some((n, slot)) = self.front().filter(|(n, _)| self.screens[*n].m.id == monitor) else { return };
        let _ = self.screens[n].with(&self.st, self.motion, slot, |cx, s| s.page.scroll_to(cx, &s.what.clone(), y - 4.0));
        self.st.letter = i;
        self.reletter(n, slot);
    }
    /// The list of apps has moved: mark the letter it has got to.
    pub fn lettered(&mut self, n: usize, slot: Slot) {
        if self.panel() != Some(&What::Start) {
            return;
        }
        let Some((scroll, limit, view)) = self.screens[n].surface(slot).filter(|s| s.what == What::Start).and_then(|s| s.page.scrolled()) else { return };
        let tops: Vec<f32> = crate::views::start::letters(&self.st).iter().map(|l| l.1).collect();
        let now = smooth_core::layout::part_at(&tops, scroll, limit, view);
        if now != self.st.letter {
            self.st.letter = now;
            self.reletter(n, slot);
        }
    }
    /// Only what is around the list is painted again, so that scrolling stays light.
    fn reletter(&mut self, n: usize, slot: Slot) {
        let _ = self.screens[n].with(&self.st, self.motion, slot, |cx, s| s.page.rechrome(cx, &s.what.clone()));
    }

    fn windows_of(&self, id: &str, monitor: isize) -> Vec<isize> {
        self.st.windows_on(id, monitor).iter().map(|w| w.hwnd).collect()
    }
    /// A click on an app: start it, bring it forward, put it away, or go to its next window.
    fn app(&mut self, id: &str, monitor: isize) {
        let w = self.windows_of(id, monitor);
        let front = w.iter().position(|h| *h == self.st.active);
        let away = front.is_some_and(|i| self.st.wins.iter().any(|x| x.hwnd == w[i] && x.minimized));
        let Some(first) = w.first().copied() else {
            return self.launch(id.to_string(), false);
        };
        match front.filter(|_| !away) {
            Some(i) if w.len() == 1 => {
                self.close(false);
                self.poke(id, Poke::Dip);
                wins::minimize(w[i]);
            }
            Some(_) => {
                self.close(false);
                self.poke(id, Poke::Hop(STEP));
                // The one at the very back comes next, so clicking again goes through all of them.
                wins::activate(*w.last().unwrap());
            }
            None => {
                self.close(false);
                self.poke(id, Poke::Hop(STEP));
                wins::activate(first);
            }
        }
    }
    pub fn switch(&mut self, c: net::Cmd) {
        self.switched += 1;
        if !self.run.hands_off {
            let _ = self.to.net.send(c);
        }
    }
    /// A click on something an app said: bring it forward. Unlike a click on its icon, this never puts it away.
    pub fn show(&mut self, id: &str) {
        // On whatever screen it is.
        let all: Vec<isize> = self.st.wins.iter().filter(|w| self.st.owner.get(&w.hwnd).is_some_and(|o| o == id)).map(|w| w.hwnd).collect();
        let Some(w) = smooth_core::tasks::to_show(&all, self.st.active) else {
            return self.launch(id.to_string(), false);
        };
        self.close(false);
        self.poke(id, Poke::Hop(STEP));
        wins::activate(w);
    }
    /// A click on a notification leads where its program wants it to, such as to the chat it is about.
    fn tell(&mut self, n: notify::Note) {
        let (id, front) = (self.st.sender(&n), wins::foreground());
        self.expect();
        self.close(false);
        // A window that stays where it is has to be brought. A program that is only starting would open two.
        if self.st.wins.iter().any(|w| self.st.owner.get(&w.hwnd).is_some_and(|o| *o == id)) {
            self.unanswered = Some((id.clone(), front));
            self.later(Tick::Answer, 1000);
        }
        let link = self.link.clone();
        util::thread("click", move || {
            if !n.click.as_ref().is_some_and(|c| notify::clicked(&n.aumid, c)) {
                link.send(crate::jobs::Msg::Unheard(id));
            }
        });
    }
    /// Files were let go over something on the bar.
    pub fn hand_over(&mut self, id: &str, files: Vec<String>) {
        use smooth_platform::shelf;
        // Automatic checks do nothing to files.
        if self.run.hands_off {
            return;
        }
        let done = self.link.post(crate::jobs::Msg::Moved);
        match extra(id) {
            Some(Extra::Bin) => {
                self.poke(id, Poke::Hop(STEP));
                shelf::throw_away(files, done)
            }
            Some(Extra::Folder(to)) => {
                // What is there already would only get a second copy.
                let there = |f: &String| std::path::Path::new(f).parent().is_some_and(|p| p.as_os_str().eq_ignore_ascii_case(to.trim_end_matches('\\')));
                let files: Vec<String> = files.into_iter().filter(|f| !there(f)).collect();
                if !files.is_empty() {
                    self.poke(id, Poke::Hop(STEP));
                    shelf::copy_into(files, to.into(), done);
                }
            }
            Some(Extra::Line | Extra::Space) => {}
            None if id.eq_ignore_ascii_case(smooth_core::tasks::EXPLORER) => files.iter().take(1).for_each(|f| util::reveal(f)),
            None => {
                let exe = self.st.wins.iter().find(|w| self.st.owner.get(&w.hwnd).is_some_and(|o| o == id)).map(|w| w.exe.clone());
                let exe = exe.or_else(|| self.st.app(id).map(|a| a.target.clone())).unwrap_or_default();
                self.expect();
                self.starts(id);
                let (link, id) = (self.link.clone(), id.to_string());
                util::thread("hand over", move || {
                    if !shelf::open_with(&id, &exe, &files) {
                        link.send(crate::jobs::Msg::Refused(id));
                    }
                });
            }
        }
    }
    fn launch(&mut self, id: String, admin: bool) {
        self.expect();
        self.close(false);
        self.starts(&id);
        util::thread("launch", move || {
            apps::launch(&id, admin);
        });
    }
    fn timer(&mut self, secs: i64, focus: bool) {
        self.st.timer = Some(Timer { total: secs, ends: Instant::now() + Duration::from_secs(secs.max(1) as u64), paused: None, focus });
        self.cancel(Tick::Second);
        self.dirty |= topic::TIMER;
        if matches!(self.panel(), Some(What::Start | What::Search)) {
            self.close(true);
        }
    }
    fn dismiss(&mut self, id: u32) {
        if id != 0 {
            self.to.notes(notify::Cmd::Remove(id));
            self.st.notes.retain(|n| n.id != id);
        }
        if self.st.toast.as_ref().is_some_and(|t| t.note.id == id) {
            self.st.toast = None;
        }
        self.dirty |= topic::NOTES;
    }
    fn tray_icon(&mut self, i: usize, at: At, c: tray::Click) {
        // Keyboard users can have their pointer on an entirely different monitor.
        if let (Some(t), Some(screen)) = (self.st.tray.get(i).cloned(), self.screen(at.monitor)) {
            let point = |x: f32, y: f32| (screen.m.x + (x * screen.scale).round() as i32, screen.m.y + (y * screen.scale).round() as i32);
            let (x, y) = point(at.x, at.y);
            let ((left, top), (right, bottom)) = (point(at.from.x, at.from.y), point(at.from.right(), at.from.bottom()));
            // Some programs open their menu with the left button too.
            if c == tray::Click::Right || self.shown.panel.is_none() {
                self.begin_tray_menu(screen.input, t.hwnd, tray::owner_pid(&t));
            }
            tray::click(&t, c, x, y, RECT { left, top, right, bottom });
        }
    }
    pub fn copy(&self, t: &str) -> bool {
        // Automatic checks leave the user's clipboard alone.
        if self.run.hands_off {
            return true;
        }
        clipboard::write(self.link_host(), &clipboard::Clip::Text(t.into()))
    }
    fn todos_changed(&mut self) {
        self.unsaved.todos = true;
        self.after(Tick::Save, 500);
        self.dirty |= topic::LISTS;
    }
    fn events_changed(&mut self) {
        self.unsaved.own = true;
        self.after(Tick::Save, 500);
        self.dirty |= topic::AGENDA;
    }

    /// Enter in a field, or the button next to it.
    pub fn submit(&mut self, f: Field) {
        let text = self.st.draft(f).trim().to_string();
        let clear = |a: &mut App| {
            a.st.drafts.insert(f, TextBox::default());
            a.dirty |= topic::EDIT;
        };
        match f {
            Field::Search | Field::Filter | Field::Clips | Field::Settings | Field::NoteFind | Field::Line => {}
            Field::Calc => self.calc_done(),
            Field::Space => self.space_save(),
            Field::Look => self.wear_code(&text),
            Field::Site => self.site_add(),
            Field::Book => {
                let name = smooth_core::notes::book_name(&text);
                if !name.is_empty() {
                    clear(self);
                    self.set_field(None);
                    self.st.book = Some(name);
                    self.dirty |= topic::LISTS;
                }
            }
            Field::Todo | Field::Agenda => {
                let today = self.st.today();
                // On another day's page a day has to be named only to mean a different one.
                let page = if f == Field::Agenda { self.st.day } else { today };
                let Some(e) = quickadd::parse(&text, today, page) else { return };
                let day = e.day;
                match (f, e.minutes) {
                    (Field::Todo, None) => {
                        self.st.todos.push(Todo { text: e.title, done: false, day });
                        self.todos_changed();
                    }
                    (_, m) => {
                        self.st.own.push(OwnEvent { title: e.title, start: day.at(m.unwrap_or(0)) });
                        self.events_changed();
                        if f == Field::Todo {
                            self.st.day = day;
                        }
                    }
                }
                clear(self);
            }
            Field::Timer => {
                if let Some(s) = quickadd::duration(&text) {
                    clear(self);
                    self.set_field(None);
                    self.timer(s, false);
                }
            }
            Field::WifiPassword => {
                if let Some(ssid) = self.st.wifi_ask.take() {
                    let _ = self.to.net.send(net::Cmd::Connect(ssid, Some(self.st.draft(f).to_string())));
                }
                clear(self);
                self.set_field(None);
                self.dirty |= topic::VIEW;
            }
            Field::Town => {
                if let Some(t) = self.st.towns.first().cloned() {
                    clear(self);
                    self.set_field(None);
                    self.set(|c| c.weather.town = Some(t));
                }
            }
            Field::Calendar => {
                if let Some(url) = smooth_core::ics::address(&text) {
                    clear(self);
                    self.set_field(None);
                    self.set(|c| {
                        if !c.feeds.calendars.contains(&url) {
                            c.feeds.calendars.push(url)
                        }
                    });
                } else if !text.is_empty() {
                    self.say("This is not a calendar link", "Calendar links start with webcal:// or https://.");
                }
            }
            Field::MailAddress => self.set_field(Some(Field::MailPassword)),
            Field::MailPassword => self.mail_sign_in(),
            Field::Reply => {}
            Field::PhoneReply => self.act(Act::PhoneSend, self.keyboard()),
            Field::PhoneFind => self.act(Act::PhoneGo, self.keyboard()),
            Field::MailFind => self.act(Act::MailFind, self.keyboard()),
            Field::Limits => {
                // Explorer copies paths in quotes.
                let from = text.trim().trim_matches('"').to_string();
                if from.starts_with("http://") {
                    self.say(tr("Only addresses that start with https:// work"), "");
                } else if from.starts_with("https://") || std::path::Path::new(&from).is_file() {
                    clear(self);
                    self.set_field(None);
                    self.set(|c| {
                        if !c.ai.sources.contains(&from) {
                            c.ai.sources.push(from)
                        }
                    });
                } else if !from.is_empty() {
                    self.say(tr("File not found"), &from);
                }
            }
            Field::Name | Field::Font | Field::Github | Field::CallKeys | Field::MailSign | Field::Hex | Field::Theme => self.set_field(None),
            Field::Folder => self.set_field(Some(Field::Search)),
        }
    }
    /// Fields that hold a setting take effect when they are left.
    pub fn commit_field(&mut self) {
        let Some(f) = self.st.field else { return };
        let t = self.st.draft(f).trim().to_string();
        match f {
            Field::Name => self.set(|c| c.general.name = t),
            Field::MailSign => self.set(|c| c.mail.signature = t.chars().take(200).collect()),
            Field::Theme => {
                if let (Some(Mix::Theme(i)), false) = (self.st.mix, t.is_empty()) {
                    self.set(|c| {
                        if let Some(x) = c.look.themes.get_mut(i) {
                            x.name = t.chars().take(24).collect();
                        }
                    });
                }
            }
            Field::Font => self.set(|c| c.look.font = t),
            Field::Hex => {
                let was = self.st.ink_color(self.st.ink).0.hex();
                match smooth_core::color::Color::parse(&t) {
                    Some(c) if c.hex() != was => self.dye(Some(c)),
                    _ => {
                        self.st.drafts.insert(f, TextBox::new(&was));
                    }
                }
            }
            Field::CallKeys => {
                if t.is_empty() || smooth_platform::keys::combination(&t).is_some() {
                    self.set(|c| c.bar.call_keys = t);
                } else {
                    let old = self.st.cfg.bar.call_keys.clone();
                    self.st.drafts.insert(f, TextBox::new(&old));
                    self.say("This shortcut can't be used", "Use a format such as Ctrl+Shift+M or F13.");
                }
            }
            Field::Folder => {
                let i = self.st.folder.unwrap_or(usize::MAX);
                match self.st.cfg.search.folders.get(i).map(|f| f.name.clone()) {
                    // A folder without a name could not be told from others.
                    Some(name) if t.is_empty() => {
                        self.st.drafts.insert(f, TextBox::new(&name));
                    }
                    Some(name) if t != name => self.set(|c| c.search.folders[i].name = t.chars().take(40).collect()),
                    _ => {}
                }
            }
            Field::Github => {
                // A pasted address of the profile is fine too.
                let name = t.trim_end_matches('/').rsplit(['/', '@']).next().unwrap_or("").to_string();
                self.set(|c| c.feeds.github = name)
            }
            _ => {}
        }
    }

    /// The colour under the pointer, and the click that takes it.
    /// Give what is being looked at that colour, or the one of its style again.
    /// Open the wheel for something, or put it away.
    fn mix(&mut self, m: Option<Mix>) {
        self.set_field(None);
        self.st.mix = m;
        if let Some(m) = m {
            self.st.ink = if m == Mix::Accent { Ink::Accent } else { Ink::Back };
        }
        if let Some(Mix::Theme(i)) = m {
            let name = self.st.cfg.look.themes.get(i).map_or("", |t| t.name.as_str());
            self.st.drafts.insert(Field::Theme, TextBox::new(name));
        }
        self.show_ink();
    }
    /// Change the colours of what is being looked at, and the accent. A theme of one's own that is worn changes along.
    pub fn dress(&mut self, f: impl FnOnce(&mut smooth_core::config::Colors, &mut String)) {
        let at = self.st.part;
        let worn = self.st.cfg.look.theme(at);
        self.set(|c| {
            let mut accent = c.look.accent_of(at);
            let was = accent.clone();
            f(c.look.colors_mut(at), &mut accent);
            if accent != was {
                c.look.set_accent(at, accent);
            }
            let now = c.look.as_theme(at);
            if let Some(t) = worn.and_then(|i| c.look.themes.get_mut(i)) {
                t.colors = now;
            }
        });
        self.dirty |= topic::VIEW;
    }
    /// Put on the look in a code from somebody else. There is a way back.
    pub fn wear_code(&mut self, text: &str) {
        use smooth_core::share::{read, Wrong};
        match read(text) {
            Ok(l) => {
                self.set_field(None);
                self.st.mix = None;
                if self.st.look_before.is_none() {
                    self.st.look_before = Some(Box::new(self.st.cfg.look.clone()));
                }
                self.set(|c| l.wear(&mut c.look));
                self.st.drafts.remove(&Field::Look);
                self.st.look_said = Some(Ok(()));
            }
            Err(e) => {
                self.st.look_said = Some(Err(match e {
                    Wrong::Nothing if text.trim().is_empty() => "Paste a code first.",
                    Wrong::Nothing => "This is not a valid code. Codes start with GUMDROP-.",
                    Wrong::Damaged => "The code is incomplete. Copy the entire code.",
                    Wrong::Newer => "This code requires a newer version of Gumdrop.",
                }))
            }
        }
        self.dirty |= topic::VIEW;
    }
    /// Settings from a file, or the usual ones.
    pub fn adopt(&mut self, new: smooth_core::config::Config) {
        self.st.mix = None;
        self.set(|c| *c = new);
        let c = &self.st.cfg;
        for (f, t) in [(Field::Name, &c.general.name), (Field::Font, &c.look.font), (Field::CallKeys, &c.bar.call_keys), (Field::MailSign, &c.mail.signature)] {
            self.st.drafts.insert(f, TextBox::new(t));
        }
        self.dirty |= topic::ALL;
        self.start_over();
    }
    pub fn dye(&mut self, c: Option<smooth_core::color::Color>) {
        let ink = self.st.ink;
        let top = self.st.ink_color(Ink::Back).0.hex();
        let hex = c.map_or(String::new(), |c| c.hex());
        self.dress(|m, accent| match ink {
            Ink::Back => m.back = hex,
            Ink::Fade => {
                // One alone would have nothing to go on from.
                if m.back.is_empty() && !hex.is_empty() {
                    m.back = top;
                }
                m.fade = hex;
            }
            Ink::Accent => *accent = hex,
            Ink::Text => m.text = hex,
        });
    }
    /// The wheel and the numbers show the colour there is. The hue is kept where a colour has none, like black.
    pub fn show_ink(&mut self) {
        use smooth_core::color::Color;
        let now = self.st.ink_color(self.st.ink).0;
        let (h, s, v) = self.st.hsv;
        if Color::from_hsv(h, s, v).hex() != now.hex() {
            let (h2, s2, v2) = now.hsv();
            self.st.hsv = if v2 <= 0.0 { (h, s, 0.0) } else if s2 <= 0.0 { (h, 0.0, v2) } else { (h2, s2, v2) };
        }
        if self.st.field != Some(Field::Hex) {
            self.st.drafts.insert(Field::Hex, TextBox::new(&now.hex()));
        }
        self.dirty |= topic::VIEW | topic::EDIT;
    }
    /// The pointer is on the wheel, which lies in `r`.
    pub fn on_the_wheel(&mut self, r: Rect, x: f32, y: f32) {
        let (dx, dy) = (x - r.cx(), y - r.cy());
        let s = (dx.hypot(dy) / (r.w / 2.0 - 4.0)).min(1.0);
        // On a black one nothing would happen.
        let least = if matches!(self.st.ink, Ink::Back | Ink::Fade) { 0.12 } else { 0.5 };
        self.tint_to((dy.atan2(dx).to_degrees().rem_euclid(360.0), s, self.st.hsv.2.max(least)));
    }
    pub fn tint_to(&mut self, (h, s, v): (f32, f32, f32)) {
        self.st.hsv = (h, s, v);
        self.dye(Some(smooth_core::color::Color::from_hsv(h, s, v)));
    }
    pub fn picked(&mut self, p: Option<(smooth_core::color::Color, i32, i32, bool)>) {
        self.shown.picker = None;
        self.dirty |= topic::VIEW;
        let Some((c, x, y, taken)) = p else {
            self.st.pick_for = None;
            return;
        };
        let hex = c.hex();
        if let (true, Some(i)) = (taken, self.st.pick_for) {
            self.st.pick_for = None;
            self.st.ink = i;
            self.dye(Some(c));
        } else if taken {
            self.copy(&hex);
            self.keep(StashKind::Text(hex.clone()));
            self.say(tr("Copied"), &hex);
        } else {
            self.cursor_tip(hex, x, y);
        }
    }

    /// To-dos ticked off before today have done their duty.
    pub fn tidy(&mut self) {
        let today = self.st.today();
        self.st.todos.retain(|t| !(t.done && t.day < today));
        let old = self.st.now - 90 * 86400;
        self.st.own.retain(|e| e.start > old);
    }
}
