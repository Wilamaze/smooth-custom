//! What the calculator, the notes, the spaces and the page with the looks do.
use crate::app::{App, Tick};
use crate::jobs;
use crate::overlay::Panel;
use crate::state::*;
use crate::views::topic;
use smooth_core::edit::TextBox;
use smooth_core::notes::{self, Kind, Note};
use smooth_core::spaces::{Seat, Space, MOST};
use smooth_core::store;
use smooth_core::Rect;
use smooth_platform::{audio, util, wins};
use std::path::PathBuf;
use std::time::{Duration, Instant};
use windows::Win32::UI::Input::KeyboardAndMouse::*;

/// How long to wait for the window of something that was started for a space.
const PATIENCE: Duration = Duration::from_secs(30);
/// Many programs show a small window first. The place goes to the one that stays.
const STAYS: Duration = Duration::from_millis(1500);

/// A window that is on its way.
pub struct Due {
    app: String,
    seat: Seat,
    /// Those that were there before.
    known: Vec<isize>,
    since: Instant,
    found: Option<(isize, Instant)>,
}

pub fn notes_dir() -> PathBuf {
    util::data_dir().join("notes")
}
fn file(name: &str) -> PathBuf {
    util::data_dir().join(name)
}

impl App {
    /// What is needed from the disk.
    pub fn tools_start(&mut self) {
        self.st.spaces = store::load::<Vec<Space>>(&file("spaces.json"));
        self.st.spaces.truncate(MOST);
        self.st.last = Some(store::load::<Space>(&file("session.json"))).filter(|s| !s.seats.is_empty());
        self.st.notes_kept = notes::load(&notes_dir());
        self.picture_changed();
        self.after(Tick::Remember, 60_000);
        let t = &self.st.cfg.tools;
        if t.remember && t.ask && self.st.last.is_some() && util::uptime() < 5 * 60 {
            self.after(Tick::Ask, 8_000);
        }
    }
    pub fn picture_changed(&mut self) {
        self.st.picture = None;
        jobs::picture(&self.link, &self.st.cfg.look.picture);
    }

    // The calculator.

    pub fn calc_key(&mut self, k: char) {
        self.set_field(Some(Field::Calc));
        let t = self.st.drafts.entry(Field::Calc).or_default();
        match k {
            'C' => t.set(""),
            '=' => return self.calc_done(),
            _ => t.insert(k.encode_utf8(&mut [0; 4])),
        }
        self.dirty |= topic::EDIT;
    }
    /// The result takes the place of the sum, which goes on the tape.
    pub fn calc_done(&mut self) {
        let Some(is) = crate::views::tools::result(&self.st) else { return };
        let sum = self.st.draft(Field::Calc).trim().to_string();
        self.st.tape.push((sum, is.clone()));
        if self.st.tape.len() > 50 {
            self.st.tape.remove(0);
        }
        self.st.drafts.insert(Field::Calc, TextBox::new(&is));
        self.dirty |= topic::EDIT;
    }

    // Notes.

    fn note_mut(&mut self) -> Option<&mut Note> {
        let id = self.st.note.clone()?;
        self.st.notes_kept.iter_mut().find(|n| n.id == id)
    }
    /// The open note is different now.
    fn note_changed(&mut self) {
        let now = util::now();
        if let Some(n) = self.note_mut() {
            n.changed = now;
        }
        self.dirty |= topic::LISTS;
        self.later(Tick::Notes, 600);
    }
    pub fn save_note(&mut self) {
        self.cancel(Tick::Notes);
        let Some(n) = self.note_mut().map(|n| n.clone()) else { return };
        if !n.is_empty() && notes::save(&notes_dir(), &n).is_err() {
            self.say("This note could not be saved", "Is the disk full?");
        }
    }
    /// Open one, or go back to the list.
    pub fn note_show(&mut self, id: Option<String>) {
        self.set_field(None);
        if self.waiting(Tick::Notes) {
            self.save_note();
        }
        // One in which nothing was written is not worth keeping.
        if let Some(old) = self.st.note.take() {
            self.st.notes_kept.retain(|n| n.id != old || !n.is_empty());
        }
        self.st.notes_kept.sort_by_key(|n| std::cmp::Reverse(n.changed));
        self.st.note = id;
        self.dirty |= topic::LISTS | topic::VIEW;
    }
    pub fn note_new(&mut self) {
        let book = self.st.book.clone().unwrap_or_default();
        self.note_show(None);
        let mut n = Note::new(util::now(), &book);
        while self.st.notes_kept.iter().any(|o| o.id == n.id) {
            n.id.push('1');
        }
        let id = n.id.clone();
        self.st.notes_kept.insert(0, n);
        self.note_show(Some(id));
        self.note_line(0, usize::MAX);
    }
    /// Go on writing in a line, with the caret there. 0 is the title.
    pub fn note_line(&mut self, i: usize, at: usize) {
        let Some(n) = self.note_mut() else { return };
        let i = i.min(n.lines.len());
        let text = if i == 0 { n.title.clone() } else { n.lines[i - 1].text.clone() };
        self.set_field(None);
        self.st.note_line = i;
        let mut t = TextBox::new(&text);
        t.place(at.min(t.len()), false);
        self.st.drafts.insert(Field::Line, t);
        self.set_field(Some(Field::Line));
        self.reveal = true;
    }
    /// What was typed goes into the note at once.
    pub fn note_typed(&mut self) {
        let (i, text) = (self.st.note_line, self.st.draft(Field::Line).to_string());
        let Some(n) = self.note_mut() else { return };
        if i == 0 {
            n.title = text;
        } else if let Some(l) = n.lines.get_mut(i - 1) {
            let new = notes::line(&text);
            // `- ` at the start turns it into a point.
            if l.kind == Kind::Text && new.kind != Kind::Text {
                *l = new.clone();
                let mut t = TextBox::new(&new.text);
                t.place(0, false);
                self.st.drafts.insert(Field::Line, t);
            } else {
                l.text = text;
            }
        }
        self.reveal = true;
        self.note_changed();
    }
    /// Keys that lead from line to line. `true` when there is nothing left to do for this one.
    pub fn note_key(&mut self, k: VIRTUAL_KEY, ctrl: bool, shift: bool) -> bool {
        if self.panel() != Some(&What::Notes) || self.st.field != Some(Field::Line) || self.focus.is_some() {
            return false;
        }
        let i = self.st.note_line;
        let Some(t) = self.st.drafts.get(&Field::Line) else { return false };
        let (caret, picked, before) = (t.caret, !t.selected().is_empty(), t.before(t.caret));
        let after = t.text[before.len()..].to_string();
        match k {
            VK_RETURN => {
                let Some(n) = self.note_mut() else { return false };
                let to = if i == 0 {
                    n.title = before;
                    if !after.is_empty() {
                        n.lines.insert(0, notes::Line { kind: Kind::Text, text: after });
                    }
                    1
                } else {
                    n.split(i - 1, &before, &after) + 1
                };
                self.note_changed();
                self.note_line(to, 0);
            }
            VK_BACK if caret == 0 && !picked && i > 0 => {
                let Some(n) = self.note_mut() else { return false };
                let (to, at) = n.join(i - 1);
                self.note_changed();
                self.note_line(to + 1, at);
            }
            VK_UP if !shift && i > 0 => self.note_line(i - 1, caret),
            VK_DOWN if !shift => {
                if self.note_mut().is_some_and(|n| i < n.lines.len()) {
                    self.note_line(i + 1, caret);
                }
            }
            VK_V if ctrl => {
                // Several lines at once become several lines.
                let host = self.link_host();
                let Some(smooth_platform::clipboard::Clip::Text(s)) = smooth_platform::clipboard::read(host) else { return false };
                let mut all = s.lines();
                let Some(first) = all.next().filter(|_| s.contains('\n') && i > 0) else { return false };
                let Some(n) = self.note_mut() else { return false };
                n.lines[i - 1].text = before + first;
                let rest: Vec<_> = all.take(2000).map(notes::line).collect();
                let last = i + rest.len();
                n.lines.splice(i..i, rest);
                let at = n.lines[last - 1].text.chars().count();
                n.lines[last - 1].text.push_str(&after);
                self.note_changed();
                self.note_line(last, at);
            }
            _ => return false,
        }
        self.show_focus(None);
        true
    }
    pub fn note_tick(&mut self, i: usize) {
        if let Some(l) = self.note_mut().and_then(|n| n.lines.get_mut(i)) {
            if let Kind::Todo(on) = l.kind {
                l.kind = Kind::Todo(!on);
                self.note_changed();
            }
        }
    }
    pub fn note_kind(&mut self, k: Kind) {
        let i = self.st.note_line.max(1);
        if let Some(l) = self.note_mut().and_then(|n| n.lines.get_mut(i - 1)) {
            l.kind = if std::mem::discriminant(&l.kind) == std::mem::discriminant(&k) { Kind::Text } else { k };
            self.note_changed();
            self.note_line(i, usize::MAX);
        }
    }
    pub fn note_delete(&mut self) {
        let Some(n) = self.note_mut().map(|n| n.clone()) else { return };
        self.cancel(Tick::Notes);
        self.set_field(None);
        if notes::delete(&notes_dir(), &n).is_ok() {
            self.st.notes_kept.retain(|o| o.id != n.id);
        }
        self.st.note = None;
        self.dirty |= topic::LISTS | topic::VIEW;
    }
    /// Into the next notebook, and after the last one into none.
    pub fn note_shift(&mut self) {
        let mut all = vec![String::new()];
        all.extend(self.st.books());
        let Some(n) = self.note_mut() else { return };
        let i = all.iter().position(|b| *b == n.book).unwrap_or(0);
        let to = all[(i + 1) % all.len()].clone();
        let _ = notes::shift(&notes_dir(), n, &to);
        self.dirty |= topic::LISTS;
    }

    // Spaces.

    /// The windows as they are now.
    fn seats(&self) -> Vec<Seat> {
        let mut screens = util::monitors();
        screens.sort_by_key(|m| !m.primary);
        let of = |w: &&wins::Win| !w.minimized && w.pid != std::process::id();
        let mut v: Vec<Seat> = vec![];
        for w in self.st.wins.iter().filter(of).take(24) {
            let (Some(app), Some((r, work, full))) = (self.st.owner.get(&w.hwnd), wins::place_of(w.hwnd)) else { continue };
            let screen = screens.iter().position(|m| m.id == w.monitor).unwrap_or(0);
            v.push(Seat::new(app, screen, r, work, full));
        }
        v
    }
    pub fn space_save(&mut self) {
        let name = self.st.draft(Field::Space).trim().chars().take(30).collect::<String>();
        let seats = self.seats();
        if seats.is_empty() || self.st.spaces.len() >= MOST && !self.st.spaces.iter().any(|s| s.name == name) {
            return self.say("There is nothing to save", "Open the windows first that belong to this space");
        }
        let name = if name.is_empty() { format!("Space {}", self.st.spaces.len() + 1) } else { name };
        self.st.drafts.insert(Field::Space, TextBox::default());
        match self.st.spaces.iter_mut().find(|s| s.name == name) {
            Some(s) => s.seats = seats,
            None => self.st.spaces.push(Space { name, seats, quiet: false }),
        }
        self.spaces_changed();
    }
    pub fn spaces_changed(&mut self) {
        let _ = store::save(&file("spaces.json"), &self.st.spaces);
        self.dirty |= topic::LISTS | topic::EDIT;
    }
    /// Open all of a space, or of what was open last time.
    pub fn space_open(&mut self, i: usize) {
        let Some(s) = (if i == usize::MAX { self.st.last.clone() } else { self.st.spaces.get(i).cloned() }) else {
            if i == usize::MAX {
                self.say("Nothing to bring back", "Smooth remembers your windows from now on");
            }
            return;
        };
        self.close(false);
        self.windows();
        if s.quiet != self.st.cfg.alerts.do_not_disturb && (s.quiet || self.space_quiet) {
            self.set(|c| c.alerts.do_not_disturb = s.quiet);
        }
        self.space_quiet = s.quiet;
        let mut free: Vec<(isize, String)> = self.st.wins.iter().filter_map(|w| Some((w.hwnd, self.st.owner.get(&w.hwnd)?.clone()))).collect();
        let mut started: Vec<String> = vec![];
        self.due.clear();
        // From the back to the front, as they were.
        for seat in s.seats.iter().rev() {
            if let Some(k) = free.iter().position(|f| f.1 == seat.app) {
                let (h, _) = free.remove(k);
                self.seat(h, seat);
                wins::activate(h);
                continue;
            }
            let known = self.st.wins.iter().map(|w| w.hwnd).collect();
            self.due.push(Due { app: seat.app.clone(), seat: seat.clone(), known, since: Instant::now(), found: None });
            if !started.contains(&seat.app) {
                started.push(seat.app.clone());
                self.starts(&seat.app);
                let id = seat.app.clone();
                util::thread("launch", move || {
                    smooth_platform::apps::launch(&id, false);
                });
            }
        }
        if !self.due.is_empty() {
            self.later(Tick::Due, 300);
        }
    }
    fn seat(&self, h: isize, s: &Seat) {
        let mut screens = util::monitors();
        screens.sort_by_key(|m| !m.primary);
        let Some(m) = screens.get(s.screen).or(screens.first()) else { return };
        let Some(work) = wins::work_area(m.id) else { return };
        let (r, full) = (s.on(work), s.full);
        // A program that hangs must not take the bar with it.
        util::thread("place", move || wins::put(h, r, full));
    }
    /// Windows of a space that have come in the meantime.
    pub fn space_due(&mut self) {
        let mut taken: Vec<isize> = self.due.iter().filter_map(|d| d.found.map(|f| f.0)).collect();
        let mut due = std::mem::take(&mut self.due);
        due.retain_mut(|d| {
            match d.found {
                Some((h, _)) if !wins::exists(h) => d.found = None,
                Some((h, at)) if at.elapsed() > STAYS => {
                    self.seat(h, &d.seat);
                    return false;
                }
                Some(_) => return true,
                None => {}
            }
            let new = self.st.wins.iter().find(|w| !d.known.contains(&w.hwnd) && !taken.contains(&w.hwnd) && self.st.owner.get(&w.hwnd) == Some(&d.app));
            if let Some(w) = new {
                taken.push(w.hwnd);
                d.found = Some((w.hwnd, Instant::now()));
                self.seat(w.hwnd, &d.seat);
            }
            d.since.elapsed() < PATIENCE
        });
        self.due = due;
        if !self.due.is_empty() {
            self.after(Tick::Due, 400);
        }
    }
    /// Write down what is open, for the next day.
    pub fn remember(&mut self) {
        self.after(Tick::Remember, 60_000);
        if !self.st.cfg.tools.remember || self.game || !self.due.is_empty() {
            return;
        }
        let s = Space { name: String::new(), seats: self.seats(), quiet: false };
        if !s.seats.is_empty() && self.remembered != s.seats {
            self.remembered.clone_from(&s.seats);
            util::thread("session", move || {
                let _ = store::save(&file("session.json"), &s);
            });
        }
    }
    pub fn ask_back(&mut self) {
        let Some(n) = self.st.last.as_ref().map(|s| s.apps().len()) else { return };
        self.say("Pick up where you left off?", &format!("{} from last time. Click here, or press Win+Alt+0", if n == 1 { "1 app".into() } else { format!("{n} apps") }));
        if let Some(t) = &mut self.st.toast {
            (t.to, t.until) = (To::Spaces, Instant::now() + Duration::from_secs(15));
        }
    }
    /// All windows of a screen side by side; the next time in another way.
    pub fn tile(&mut self) {
        let monitor = self.here();
        self.close(false);
        self.windows();
        let mine: Vec<isize> = self.st.wins.iter().filter(|w| w.monitor == monitor && !w.minimized).map(|w| w.hwnd).take(9).collect();
        let Some(work) = wins::work_area(monitor).filter(|_| !mine.is_empty()) else { return };
        // The same windows again: another layout, and each keeps its turn.
        let mut a = mine.clone();
        let mut b = self.tiled.1.clone();
        (a.sort(), b.sort());
        if a == b && self.tiled.0.is_some_and(|t| t.elapsed() < Duration::from_secs(60)) {
            self.st.tiling = self.st.tiling.next();
        } else {
            self.tiled.1 = mine;
        }
        self.tiled.0 = Some(Instant::now());
        let places = self.st.tiling.places(self.tiled.1.len(), work, self.st.cfg.tools.gap);
        for (h, r) in self.tiled.1.iter().copied().zip(places) {
            util::thread("tile", move || wins::put(h, r, false));
        }
    }

    // The bar.

    /// The wheel was turned over an app: make only that one louder or quieter.
    pub fn app_volume(&mut self, id: &str, by: i32, monitor: isize, at: Rect) {
        if self.panel() != Some(&What::Quick(Quick::Sound)) {
            // The list is only kept up to date while somebody looks.
            let _ = self.to.audio.send(audio::Cmd::Watch(true));
            self.later(Tick::Unheard, 4_000);
        }
        let mine = |exe: &str| self.st.wins.iter().any(|w| w.exe.eq_ignore_ascii_case(exe) && self.st.owner.get(&w.hwnd).is_some_and(|o| o == id));
        let Some(s) = self.st.sound.sessions.iter().find(|s| !s.exe.is_empty() && mine(&s.exe)) else { return };
        let (exe, v) = (s.exe.clone(), (s.volume + by as f32 * 0.04).clamp(0.0, 1.0));
        self.slide_to(&Slide::App(exe), v);
        self.shown.tip = Some(Panel { what: What::Tip(format!("{}  {:.0}%", self.st.app_name(id), v * 100.0)), monitor, from: at });
        self.dirty |= topic::VIEW;
    }
    pub fn unheard(&mut self) {
        if !matches!(self.panel(), Some(What::Quick(_))) {
            let _ = self.to.audio.send(audio::Cmd::Watch(false));
        }
    }
    /// Win+Alt with that key.
    pub fn tool_key(&mut self, k: char) {
        let open = |a: &mut App, w: What| {
            if a.panel() == Some(&w) {
                a.close(true)
            } else {
                let here = a.here();
                a.open(w, Some(here), None)
            }
        };
        match k {
            'N' => open(self, What::Notes),
            'C' => open(self, What::Calc),
            'L' => open(self, What::Quick(Quick::Look)),
            'S' => open(self, What::Spaces),
            'T' => self.tile(),
            '0' => self.space_open(usize::MAX),
            _ => self.space_open(k as usize - '1' as usize),
        }
    }
}
