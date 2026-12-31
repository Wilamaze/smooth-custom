//! The mouse and the keyboard.
use crate::acts::At;
use crate::app::{App, Tick};
use crate::overlay::{Cargo, Panel, Side, Slot};
use crate::state::*;
use crate::surface::{Place, Poke};
use crate::ui::{Paper, Role};
use crate::uia::Ask;
use crate::views::start::{folder_key, folder_of};
use crate::views::{settings, topic};
use crate::win::{self, Button, Ev};
use smooth_core::config::{Arrange, Bar, Edge, Island};
use smooth_core::edit::{Move, TextBox};
use smooth_core::i18n::tr;
use smooth_core::layout::{drop_index, move_item};
use smooth_core::tasks::{extra, Extra};
use smooth_core::{rect, Rect};
use smooth_platform::{audio, clipboard, keys, taskbar, util, wins};
use std::sync::atomic::Ordering::Relaxed;
use std::time::{Duration, Instant};
use windows::Win32::UI::Input::KeyboardAndMouse::*;

/// What the held mouse button is doing. Screens are given by their input window.
pub enum Grab {
    None,
    /// Pressed on a place; it counts when released on the same one.
    Press {
        win: isize,
        slot: Slot,
        place: Place,
        label: String,
        button: Button,
        x: f32,
        y: f32,
        drag: Option<String>,
        take: Option<u64>,
        tile: Option<String>,
    },
    /// The slider and its box, and whether it is one of the thick ones.
    Slide(Slide, Rect, bool),
    Text(Field, Slot),
    /// An app being moved along the bar.
    App(String, isize),
    /// A bubble, and where on it the pointer is: from 0 to 1.
    Island(Island, f32),
    /// A part of the bar in the picture of the screen in the settings, and how far that page is from the corner of the screen.
    Piece(Island, (f32, f32)),
    /// A window hanging on the pointer by its picture.
    Window,
    /// The settings, and where on them the pointer holds them.
    Sheet(f32, f32),
    /// An app in Start on its way into a folder, or a folder on its way to another place, and the panel it is in.
    Tile(String, Slot),
    /// On the colour wheel, which lies there.
    Wheel(Rect),
    /// Along the letters in Start.
    Letters(Slot),
    /// The weather map, and where on the screen it was taken.
    Map(f32, f32),
    /// An edge of the settings: which one, how large they were, and where it was taken.
    Edge((i8, i8), Rect, (f32, f32)),
}

/// Pointer travel that turns a click into a drag.
const APP_DRAG: f32 = 5.0;
const ISLAND_DRAG: f32 = 9.0;
const TAKE_DRAG: f32 = 6.0;
const PIECE_DRAG: f32 = 4.0;
/// A click on a preview may be a hurried one.
const WINDOW_DRAG: f32 = 14.0;
/// How far one notch of the wheel scrolls.
const NOTCH: f32 = 92.0;

/// How many percent louder or quieter a turn of the wheel makes something: one notch, which is 120, is one step of the
/// settings. Fine wheels send many small parts of a notch; `turned` keeps what is not a whole percent yet.
fn percent(turned: &mut i32, delta: i32, step: i32) -> i32 {
    *turned += delta * step;
    let by = *turned / 120;
    *turned -= by * 120;
    by
}

impl App {
    pub fn index(&self, win: isize) -> Option<usize> {
        self.screens.iter().position(|s| s.input == win)
    }

    pub fn input(&mut self, e: Ev) {
        match e {
            Ev::Move(h, x, y) => self.moved(h, x, y),
            Ev::Leave(h) => {
                // Automatic checks only pretend to have a pointer, so Windows says it is not here.
                if matches!(self.grab, Grab::None) && !self.run.hands_off {
                    if let Some(n) = self.index(h) {
                        self.point(n, None);
                    }
                }
            }
            Ev::Press(h, b, x, y) => self.press(h, b, x, y),
            Ev::Release(h, b, x, y) => self.release(h, b, x, y),
            // Letting go ourselves also reports this, perhaps after the next press.
            Ev::Lost if !win::captured() => self.let_go(),
            Ev::Wheel(h, d, x, y) => self.wheel(h, d, x, y),
            Ev::Key(k) => self.key_down(k),
            Ev::Char(c) => self.typed(c),
            Ev::Ime(ime) => self.ime(ime),
            _ => {}
        }
    }

    // The mouse.

    /// The pointer moved on screen `n`; if the bar is away, see whether it is being called.
    fn at_the_edge(&mut self, n: usize) {
        // What is full screen has the edge to itself: a video has buttons there, and in a game the
        // pointer goes anywhere without being seen.
        // Whoever only passes by does not count towards the time it takes.
        if self.st.cfg.bar.show_after > 0 && self.waiting(Tick::Reveal) && !self.at_edge(&self.screens[n]) {
            self.cancel(Tick::Reveal);
        }
        if self.screens[n].guest || self.screens[n].side == Side::Here || self.waiting(Tick::Reveal) || self.covered.contains(&self.screens[n].m.id) {
            return;
        }
        // While the bar is away, a panel in the middle of the screen hears the pointer too.
        if !self.at_edge(&self.screens[n]) || self.st.tucked {
            return;
        }
        let s = &self.screens[n];
        let x = s.point(self.last.0 - s.m.x, self.last.1 - s.m.y);
        self.screens[n].touched(&self.st, self.motion, x);
        self.after(Tick::Reveal, (self.st.cfg.bar.show_after as u64).max(30));
    }
    fn moved(&mut self, h: isize, sx: i32, sy: i32) {
        let Some(n) = self.index(h) else { return };
        let pos = (sx, sy);
        self.last = pos;
        if self.switch_cursor.is_some() && pointer_moved(&mut self.switch_cursor, pos) && matches!(self.hover, Some((_, Slot::Sheet, _))) {
            // Re-evaluate hover if a synthetic move already cached the spot under the still cursor.
            self.hover = None;
        }
        if matches!(self.grab, Grab::Window) {
            return self.haul();
        }
        self.at_the_edge(n);
        let (x, y) = self.screens[n].desktop_point(sx, sy);
        match &self.grab {
            Grab::None => {
                self.point(n, Some((x, y)));
                // One that comes up under a pointer nobody moves goes in its time all the same.
                let far = (sx - self.note_at.0).abs().max((sy - self.note_at.1).abs()) > 3;
                if far && matches!(self.hover, Some((_, Slot::Note, _))) {
                    self.hold_note(true);
                }
                self.point_clip();
            }
            Grab::Press { slot, place, x: px, y: py, tile: Some(id), button: Button::Left, .. } => {
                if (x - px).hypot(y - py) > TAKE_DRAG {
                    let (id, slot, place) = (id.clone(), *slot, *place);
                    self.squeeze(n, slot, false);
                    self.feel(n, slot, place, None);
                    self.point(n, None);
                    self.grab = Grab::Tile(id, slot);
                    self.dirty |= topic::VIEW;
                    self.drag_tile(n, x, y);
                }
            }
            Grab::Press { slot, place, x: px, y: py, take: Some(id), button: Button::Left, .. } => {
                if (x - px).hypot(y - py) > TAKE_DRAG {
                    let (id, slot, place, scale) = (*id, *slot, *place, self.screens[n].scale);
                    self.grab = Grab::None;
                    self.squeeze(n, slot, false);
                    self.feel(n, slot, place, None);
                    self.point(n, None);
                    self.take_out(id, scale);
                }
            }
            Grab::Press { slot, place, x: px, y: py, drag, button, .. } => {
                let far = (x - px).hypot(y - py);
                if *button != Button::Left {
                    return;
                }
                match (slot, drag.clone()) {
                    (Slot::Bar(Island::Apps), Some(key)) if far > APP_DRAG => {
                        let place = *place;
                        self.hide_tip();
                        self.feel(n, Slot::Bar(Island::Apps), place, None);
                        self.lifted(Some(&key));
                        self.grab = Grab::App(key, h);
                        self.drag_app(n, x, y);
                    }
                    // In a row the pill stays, and the others go around it.
                    (Slot::Bar(i), None) if far > ISLAND_DRAG && (*i != Island::Pill || self.st.cfg.bar.arrange != Arrange::Together) && self.movable() => {
                        let i = *i;
                        let place = *place;
                        self.hide_tip();
                        self.squeeze(n, Slot::Bar(i), false);
                        self.feel(n, Slot::Bar(i), place, None);
                        self.pin_down(n);
                        let grip = self.gripped(n, i, x, y);
                        self.grab = Grab::Island(i, grip);
                        self.drag_island(n, i, x, y);
                    }
                    (Slot::Sheet, None) if far > PIECE_DRAG => {
                        let place = *place;
                        let Some((Act::Piece(i), a, r)) = self.screens[n].spot(Slot::Sheet, place).map(|(s, r)| (s.act.clone(), s.r, r)) else { return };
                        self.hide_tip();
                        self.squeeze(n, Slot::Sheet, false);
                        self.feel(n, Slot::Sheet, place, None);
                        self.point(n, None);
                        self.st.piece = Some(i);
                        self.grab = Grab::Piece(i, (r.x - a.x, r.y - a.y));
                        self.drag_piece(x, y);
                    }
                    (Slot::Pop, None) if far > WINDOW_DRAG && matches!(self.panel(), Some(What::Windows(_))) => {
                        let (place, px, py) = (*place, *px, *py);
                        let Some((Act::Window(win), r)) = self.screens[n].spot(Slot::Pop, place).map(|(s, r)| (s.act.clone(), r)) else { return };
                        let home = self.screens[n].nest(&self.st).unwrap_or_default();
                        self.feel(n, Slot::Pop, place, None);
                        self.close(false);
                        self.point(n, None);
                        // An earlier press does not count.
                        util::pressed(VK_ESCAPE);
                        self.grab = Grab::Window;
                        self.shown.cargo = Some(Cargo { win, at: self.last, grip: (px - r.x, py - r.y), home, to: None });
                        self.haul();
                    }
                    _ => {}
                }
            }
            Grab::Slide(s, r, thick) => {
                let (s, r, thick) = (s.clone(), *r, *thick);
                self.slide(&s, r, thick, x, y);
            }
            Grab::Text(f, slot) => {
                let (f, slot) = (*f, *slot);
                self.place_caret(n, slot, f, (x, y), true);
            }
            Grab::Wheel(r) => {
                let r = *r;
                self.on_the_wheel(r, x, y);
            }
            Grab::Letters(slot) => {
                let slot = *slot;
                self.along_letters(n, slot, y);
            }
            Grab::Map(fx, fy) => {
                let (dx, dy) = (x - fx, y - fy);
                if dx.hypot(dy) >= 1.0 {
                    self.grab = Grab::Map(x, y);
                    self.pull_map(dx, dy);
                }
            }
            Grab::App(..) => self.drag_app(n, x, y),
            Grab::Tile(..) => self.drag_tile(n, x, y),
            Grab::Island(i, _) => {
                let i = *i;
                self.drag_island(n, i, x, y);
            }
            Grab::Piece(..) => self.drag_piece(x, y),
            Grab::Window => {}
            Grab::Edge(e, was, from) => {
                let r = settings::pulled(self.screens[n].ctx, *was, *e, (x - from.0, y - from.1));
                if self.st.sheet_size != Some((r.w, r.h)) {
                    self.st.sheet_size = Some((r.w, r.h));
                    self.shown.sheet_at = Some((self.screens[n].m.id, r.x, r.y));
                    self.shown.sizing = true;
                    // However many times the pointer has moved, it is painted once.
                    self.dirty |= topic::SIZE;
                }
            }
            Grab::Sheet(gx, gy) => {
                let (gx, gy) = (*gx, *gy);
                self.drag_sheet(n, (gx, gy), pos);
            }
        }
    }
    /// The settings follow the pointer, also to another screen. `n` is where they were taken: that one goes on hearing the
    /// pointer until the button is released.
    fn drag_sheet(&mut self, n: usize, grip: (f32, f32), at: (i32, i32)) {
        let Some(was) = self.shown.panel.as_ref().map(|p| p.monitor) else { return };
        let on = |m: &util::Monitor| (m.x..m.x + m.w).contains(&at.0) && (m.y..m.y + m.h).contains(&at.1);
        let to = match self.screens.iter().find(|s| on(&s.m)) {
            Some(s) => s.m.id,
            None => match util::monitors().into_iter().find(on) {
                Some(m) if self.invite(&m) => m.id,
                // Between two of them, or beyond all.
                _ => was,
            },
        };
        let Some(k) = self.screens.iter().position(|s| s.m.id == to) else { return };
        let (x, y) = self.screens[k].desktop_point(at.0, at.1);
        let (x, y) = (x - grip.0, y - grip.1);
        if to != was {
            self.point(n, None);
            let old = self.screens.iter().find(|s| s.m.id == was);
            let far = old.and_then(|s| s.surface(Slot::Sheet)?.page.scrolled()).map(|s| s.0);
            // There and back before anything was shown.
            self.brought = far.or(self.brought.map(|b| b.1)).map(|y| (to, y));
            if let Some(p) = &mut self.shown.panel {
                p.monitor = to;
            }
        }
        match self.screens[k].move_sheet(&self.st, self.motion, x, y) {
            Ok(Some(r)) if to == was => self.shown.sheet_at = Some((to, r.x, r.y)),
            // It is not there yet.
            _ => {
                self.shown.sheet_at = Some((to, x, y));
                self.dirty |= topic::VIEW;
            }
        }
    }

    /// The window on the pointer follows it, and where it would go is marked.
    pub fn haul(&mut self) {
        let Some(mut c) = self.shown.cargo else { return };
        // The keyboard belongs to another program, so nobody tells us about its keys.
        self.later(Tick::Haul, 60);
        if util::pressed(VK_ESCAPE) || !wins::exists(c.win) {
            win::capture(None);
            return self.let_go();
        }
        c.at = self.last;
        let (x, y) = c.at;
        let glass = |s: &crate::overlay::Overlay| {
            let (x, y) = s.point(x - s.m.x, y - s.m.y);
            s.hit(&self.st, x, y).is_some()
        };
        let back = c.home.contains(x as f32, y as f32) || self.screens.iter().any(glass);
        c.to = if back { None } else { wins::landing(c.win, x, y) };
        self.shown.cargo = Some(c);
        if self.dirty == 0 {
            // Nothing else has changed, so there is no need to look at everything.
            self.aside();
            for s in &mut self.screens {
                if s.haul(&self.st, self.motion, Some(&c), 0).is_err() {
                    self.dirty |= topic::VIEW;
                }
            }
        }
    }
    fn drop_window(&mut self) {
        self.dirty |= topic::VIEW;
        let Some((win, to)) = self.shown.cargo.take().and_then(|c| Some((c.win, c.to?))) else { return };
        if wins::move_to(win, &to) {
            if !self.run.hands_off {
                wins::front(win);
            }
            self.after(Tick::Windows, 200);
        } else {
            self.say(tr("This window can't be moved"), tr("It runs as administrator, so Windows protects it from other apps."));
        }
    }

    /// The edge of the settings under a point where nothing else is.
    fn edge(&self, n: usize, x: f32, y: f32) -> Option<(i8, i8)> {
        if self.shown.menu.is_some() || !matches!(self.panel(), Some(What::Settings(_))) {
            return None;
        }
        let Some((Slot::Sheet, None)) = self.screens[n].hit(&self.st, x, y) else { return None };
        smooth_core::layout::edges(self.screens[n].surface(Slot::Sheet)?.rect, x, y, 8.0, 26.0)
    }
    /// The settings have the size they are going to keep.
    fn sized(&mut self) {
        if std::mem::take(&mut self.shown.sizing) && !self.run.hands_off {
            let _ = smooth_core::store::save(&crate::app::file("settings-window.json"), &self.st.sheet_size);
        }
    }

    /// A notification at the corner stays while somebody points at it.
    fn hold_note(&mut self, on: bool) {
        if let Some(t) = self.st.toast.as_mut().filter(|t| t.held.is_some() != on && self.shown.note.is_some()) {
            t.hold(on);
            self.dirty |= topic::PILL;
        }
    }
    /// The pointer is at a point of screen `n`, or has left it.
    pub fn point(&mut self, n: usize, at: Option<(f32, f32)>) {
        let win = self.screens[n].input;
        let hit = at.and_then(|(x, y)| self.screens[n].hit(&self.st, x, y)).filter(|(s, _)| self.shown.menu.is_none() || *s == Slot::Menu).map(|(s, p)| (win, s, p));
        self.pointer = at.map(|(x, y)| (win, x, y));
        win::edge_cursor(at.and_then(|(x, y)| self.edge(n, x, y)));
        let over_apps = matches!(hit, Some((_, Slot::Bar(Island::Apps), _)));
        if hit == self.hover {
            if let (true, Some(at)) = (over_apps, at) {
                self.lens_at = Some((n, self.st.cfg.bar.edge_of(Island::Apps).turn(at).0));
            }
            return;
        }
        let was = std::mem::replace(&mut self.hover, hit);
        if !matches!(hit, Some((_, Slot::Note, _))) {
            self.hold_note(false);
        }
        // Another surface than before: that one loses its highlight.
        if let Some((w, slot, _)) = was.filter(|w| hit.is_none_or(|h| (h.0, h.1) != (w.0, w.1))) {
            if let Some(k) = self.index(w) {
                let _ = self.screens[k].with(&self.st, self.motion, slot, |cx, s| s.page.hover(cx, None));
                if let Slot::Bar(i) = slot {
                    self.screens[k].lift(&self.st, i, false, self.motion);
                }
                if slot == Slot::Bar(Island::Apps) {
                    self.screens[k].magnify(&self.st, None, self.motion);
                }
            }
        }
        if let Some((_, slot, place)) = hit {
            let _ = self.screens[n].with(&self.st, self.motion, slot, |cx, s| s.page.hover(cx, place));
            if let (Slot::Bar(i), true) = (slot, was.is_none_or(|w| (w.0, w.1) != (win, slot))) {
                self.screens[n].lift(&self.st, i, true, self.motion);
            }
            if over_apps && !matches!(was, Some((w, Slot::Bar(Island::Apps), _)) if w == win) {
                self.screens[n].magnify(&self.st, at.map(|a| self.st.cfg.bar.edge_of(Island::Apps).turn(a).0), self.motion);
            }
        }
        let spot = hit.and_then(|(_, s, p)| self.screens[n].spot(s, p?)).map(|(s, _)| s.clone());
        win::text_cursor(spot.as_ref().is_some_and(|s| s.role == Role::Field));
        // Pointing chooses in the switcher only after the cursor has moved.
        if let (Some(What::Switcher), Some(Act::Window(w))) = (self.panel(), spot.as_ref().map(|s| &s.act)) {
            if self.switch_cursor.is_none() {
                if let Some(i) = self.st.switch.iter().position(|x| x == w).filter(|i| *i != self.st.selected) {
                    self.st.selected = i;
                    self.dirty |= topic::VIEW;
                }
            }
        }
        self.previews(hit, spot.map(|s| (s.act, s.tip)));
    }

    /// Tooltips, and pictures of an app's windows when pointing at it.
    fn previews(&mut self, hit: Option<(isize, Slot, Option<Place>)>, spot: Option<(Act, Option<String>)>) {
        self.hide_tip();
        // Whoever has just called the bar is still looking for something, not pointing at it.
        let calling = self.revealed.is_some() && self.screens.iter().any(|s| self.at_edge(s));
        let rest = if calling { 1000 } else { 450 };
        // What comes up next to the pointer: the windows of an app, or what plays.
        let windows = match &spot {
            Some((Act::App(id), _)) if matches!(hit, Some((_, Slot::Bar(_), _))) => {
                self.st.tasks.iter().find(|t| t.id == *id).filter(|t| self.st.cfg.bar.previews && !t.windows.is_empty()).map(|t| What::Windows(t.id.clone()))
            }
            Some(_) if matches!(hit, Some((_, Slot::Bar(Island::Pill), _))) && self.plays_in_pill() => Some(What::Player),
            _ => None,
        };
        if self.soft {
            let over_it = matches!(hit, Some((_, s, _)) if s == Slot::Pop || matches!(s, Slot::Bar(i) if self.shown.panel.as_ref().and_then(|p| p.owner) == Some(i)));
            match (&windows, self.panel()) {
                (Some(a), Some(b)) if a == b => self.cancel(Tick::Unhover),
                // From one app to the next without waiting.
                (Some(_), Some(What::Windows(_) | What::Player)) => {
                    self.cancel(Tick::Unhover);
                    self.after(Tick::Tip, 60);
                }
                _ if over_it => self.cancel(Tick::Unhover),
                _ => self.after(Tick::Unhover, 260),
            }
            if windows.is_none() && spot.as_ref().is_some_and(|s| s.1.is_some()) {
                self.after(Tick::Tip, rest);
            }
        } else if self.free() && matches!(spot, Some((Act::Open(What::Shot), _))) {
            // Long enough for a pointer that only passes by.
            self.after(Tick::Tip, 140);
        } else if windows.is_some() && self.free() || windows.is_none() && spot.is_some_and(|s| s.1.is_some()) {
            self.after(Tick::Tip, rest);
        }
    }
    /// Whether the pill tells about a song, or about nothing while one waits.
    fn plays_in_pill(&self) -> bool {
        let shut = !matches!(self.panel(), Some(p) if *p != What::Player && !matches!(p, What::Windows(_) | What::Settings(_)));
        // While the parts of the bar are being arranged, it must be possible to take hold of it.
        let moving = matches!(self.panel(), Some(What::Settings(Page::Bar))) && self.st.cfg.bar.arrange != Arrange::Together;
        self.st.cfg.bar.player && !moving && self.st.track.is_some() && shut && matches!(self.st.pill(), Pill::Media | Pill::Idle)
    }
    /// An icon of the bar as large as it is under the pointer, for what goes next to it.
    fn raised(&self, slot: Slot, r: Rect) -> Rect {
        let by = crate::views::bar::swell(&self.st);
        if slot != Slot::Bar(Island::Apps) || by == 0.0 {
            return r;
        }
        let h = crate::views::bar::H;
        match self.st.cfg.bar.edge_of(Island::Apps) {
            Edge::Bottom => rect(r.x, r.cy() - h / 2.0 - by, r.w, h + by),
            Edge::Top => rect(r.x, r.cy() - h / 2.0, r.w, h + by),
            Edge::Left => rect(r.cx() - h / 2.0, r.y, h + by, r.h),
            Edge::Right => rect(r.cx() - h / 2.0 - by, r.y, h + by, r.h),
        }
    }
    fn hide_tip(&mut self) {
        self.cancel(Tick::Tip);
        if self.shown.tip.take().is_some() {
            self.dirty |= topic::VIEW;
        }
    }
    /// The pointer has rested on something long enough.
    pub fn show_tip(&mut self) {
        let Some((win, slot, Some(place))) = self.hover else { return };
        let Some(n) = self.index(win) else { return };
        if !matches!(self.grab, Grab::None) || self.shown.menu.is_some() {
            return;
        }
        let Some((s, r)) = self.screens[n].spot(slot, place).map(|(s, r)| (s.clone(), r)) else { return };
        let mon = self.screens[n].m.id;
        let r = if self.is_island(n, slot) { self.raised(slot, r) } else { r };
        if let (Act::App(id), Slot::Bar(_)) = (&s.act, slot) {
            if self.st.cfg.bar.previews && self.st.tasks.iter().any(|t| t.id == *id && !t.windows.is_empty()) {
                if self.soft || self.free() {
                    self.open_soft(What::Windows(id.clone()), mon, r);
                }
                return;
            }
        }
        if slot == Slot::Bar(Island::Pill) && self.plays_in_pill() {
            if self.soft || self.free() {
                let r = self.screens[n].surface(slot).map_or(r, |s| s.rect);
                self.open_soft(What::Player, mon, r);
            }
            return;
        }
        if matches!(s.act, Act::Open(What::Shot)) && self.free() {
            return self.open_soft(What::Shot, mon, r);
        }
        // The names of apps can be switched off; what a button without words does is always told.
        let name = matches!(s.act, Act::App(_)) && self.is_island(n, slot);
        if let Some(t) = s.tip.filter(|t| !t.is_empty() && (!name || self.st.cfg.bar.labels)) {
            if self.soft {
                self.close(false);
            }
            self.shown.tip = Some(Panel { what: What::Tip(t), monitor: mon, from: r, owner: None });
            self.dirty |= topic::VIEW;
        }
    }

    fn press(&mut self, h: isize, button: Button, sx: i32, sy: i32) {
        let Some(n) = self.index(h) else { return };
        if matches!(self.grab, Grab::Window) {
            // Any other button means "never mind".
            win::capture(None);
            return self.let_go();
        }
        let (x, y) = self.screens[n].desktop_point(sx, sy);
        self.point(n, Some((x, y)));
        self.hide_tip();
        self.show_focus(None);
        let hit = self.screens[n].hit(&self.st, x, y);
        if self.shown.menu.is_some() && !matches!(hit, Some((Slot::Menu, _))) {
            self.close_menu();
            // The menu was in the way of whatever is under it: this click only closed it.
            return;
        }
        let Some((slot, place)) = hit else { return };
        // Back to the settings: what was opened over them has had its turn.
        if slot == Slot::Sheet && self.shown.parked.is_some() {
            self.close(false);
        }
        let Some((spot, r)) = place.and_then(|p| self.screens[n].spot(slot, p)).map(|(s, r)| (s.clone(), r)) else {
            // On an empty part of the bar the right button still means the bar's menu.
            if self.is_island(n, slot) && button == Button::Right {
                self.open_menu(What::Menu(Menu::Bar), self.screens[n].m.id, x, y);
            } else {
                let settings = matches!(self.panel(), Some(What::Settings(_)));
                self.set_field(self.home_field().filter(|_| !settings));
                if slot == Slot::Sheet && button == Button::Left && matches!(self.panel(), Some(What::Settings(_))) {
                    if let Some(r) = self.screens[n].surface(slot).map(|s| s.rect) {
                        if wins::foreground() != h {
                            self.keep_open(h);
                        }
                        win::capture(Some(h));
                        self.grab = match self.edge(n, x, y) {
                            Some(e) => Grab::Edge(e, r, (x, y)),
                            None => Grab::Sheet(x - r.x, y - r.y),
                        };
                    }
                }
            }
            return;
        };
        let place = place.unwrap();
        // A tray right-click hands focus over on release, after the click is confirmed.
        if button != Button::Right || !matches!(spot.alt, Act::TrayMenu(_)) {
            self.resume_tray_input(h);
        }
        // Using a panel that opened by itself makes it stay, and gives it the keyboard.
        if self.soft && button == Button::Left && matches!(spot.act, Act::Field(_)) {
            self.keep_open(h);
        }
        // Back from another window to one of ours that stayed open.
        if slot == Slot::Sheet && matches!(self.panel(), Some(What::Settings(_) | What::Welcome(_))) && wins::foreground() != h {
            self.keep_open(h);
        }
        win::capture(Some(h));
        self.grab = match (&spot.act, button) {
            (Act::Slide(s), Button::Left) => {
                let thick = spot.r.h > 26.0;
                self.slide(s, r, thick, x, y);
                Grab::Slide(s.clone(), r, thick)
            }
            (Act::Letter(i), Button::Left) => {
                let i = *i;
                self.st.sliding = true;
                self.go_to_letter(i, self.screens[n].m.id);
                Grab::Letters(slot)
            }
            (Act::Wheel, Button::Left) => {
                self.set_field(None);
                self.on_the_wheel(r, x, y);
                Grab::Wheel(r)
            }
            (Act::MapGrab, Button::Left) => {
                Grab::Map(x, y)
            }
            (Act::Field(f), Button::Left) => {
                self.set_field(Some(*f));
                self.place_caret(n, slot, *f, (x, y), win::held(VK_SHIFT));
                Grab::Text(*f, slot)
            }
            _ => {
                if button == Button::Left && matches!(slot, Slot::Bar(_)) {
                    self.squeeze(n, slot, true);
                }
                self.feel(n, slot, place, Some((x, y)));
                Grab::Press { win: h, slot, place, label: spot.label.clone(), button, x, y, drag: spot.drag.clone(), take: spot.take, tile: spot.tile.clone() }
            }
        };
    }
    /// What was pressed gives way and lights up at that point; `None` when it is let go.
    fn feel(&mut self, n: usize, slot: Slot, place: Place, at: Option<(f32, f32)>) {
        let _ = self.screens[n].with(&self.st, self.motion, slot, |cx, s| {
            s.page.press(cx, place, at.map(|(x, y)| (x - s.rect.x, y - s.rect.y)))?;
            match s.page.spot(place).and_then(|p| p.pic.as_ref()) {
                Some(key) => s.page.poke(cx, key, if at.is_some() { Poke::Down } else { Poke::Up }),
                None => Ok(()),
            }
        });
    }
    /// A panel that has grown out of an island takes its place, but is not the bar.
    fn is_island(&self, n: usize, slot: Slot) -> bool {
        matches!(slot, Slot::Bar(_)) && matches!(self.screens[n].surface(slot).map(|s| &s.what), Some(What::Island(_)))
    }
    /// The glass gives way a little under the finger.
    fn squeeze(&mut self, n: usize, slot: Slot, down: bool) {
        let on = if down { self.motion.feedback() } else { self.motion.bounce() };
        let island = matches!(self.screens[n].surface(slot).map(|s| &s.what), Some(What::Island(i)) if *i != Island::Apps);
        // Letting go always counts, whatever the island has become since.
        if !down || island && !self.motion.reduced {
            let _ = self.screens[n].with(&self.st, self.motion, slot, |_, s| s.glass.press(down, on));
        }
    }

    fn release(&mut self, h: isize, button: Button, sx: i32, sy: i32) {
        let Some(n) = self.index(h) else { return };
        // Where it is let go is what counts.
        if matches!(self.grab, Grab::Window | Grab::Sheet(..) | Grab::Island(..)) {
            self.moved(h, sx, sy);
        }
        let (x, y) = self.screens[n].desktop_point(sx, sy);
        let monitor = self.screens[n].m.id;
        let grab = std::mem::replace(&mut self.grab, Grab::None);
        win::capture(None);
        match grab {
            Grab::Press { win, slot, place, label, button: b, .. } if win == h && b == button => {
                self.squeeze(n, slot, false);
                self.feel(n, slot, place, None);
                let hit = self.screens[n].hit(&self.st, x, y);
                let Some((spot, from)) = self.screens[n].spot(slot, place).map(|(s, r)| (s.clone(), r)) else { return };
                // The page may have changed in the meantime; then this is a different button.
                if hit != Some((slot, Some(place))) || spot.label != label {
                    return;
                }
                let at = At { monitor, slot, from, x, y };
                match button {
                    Button::Left => self.act(spot.act, at),
                    Button::Right => {
                        // The menu is about this one, so the card next to the results should be too.
                        if let Act::Result(i) = spot.act {
                            self.st.selected = i;
                            self.dirty |= topic::SEARCH;
                        }
                        let act = match (&spot.alt, slot) {
                            (Act::None, _) if self.is_island(n, slot) => Act::Open(What::Menu(Menu::Bar)),
                            (Act::TrayMenu(i), _) if win::held(VK_SHIFT) => {
                                let Some(icon) = self.st.tray.get(*i) else { return };
                                let pid = smooth_platform::tray::owner_pid(icon);
                                let end = (pid != 0 && !wins::is_shell(pid)).then_some(pid);
                                Act::Open(What::Menu(Menu::Tray(end, icon.pin_key.clone())))
                            }
                            _ => spot.alt,
                        };
                        self.act(act, at);
                    }
                    Button::Middle => match spot.act {
                        Act::App(id) if slot == Slot::Bar(Island::Apps) && self.st.cfg.bar.middle_click_closes => self.act(Act::CloseApp(id), at),
                        Act::App(id) => self.act(Act::NewWindow(id), at),
                        Act::Window(w) => self.act(Act::CloseWindow(w), at),
                        _ => {}
                    },
                }
            }
            Grab::Press { slot, place, .. } => {
                self.squeeze(n, slot, false);
                self.feel(n, slot, place, None);
            }
            Grab::Slide(s, ..) => self.slide_end(&s),
            Grab::Wheel(..) => self.styled(),
            Grab::App(id, _) => {
                if self.is_off(n, &id, x, y) {
                    self.screens[n].puff(&self.st, self.motion, x, y);
                    self.act(Act::Unpin(id.clone()), At { monitor, slot: Slot::Bar(Island::Apps), from: rect(x, y, 0.0, 0.0), x, y });
                }
                self.drop_app(n, &id)
            }
            Grab::Tile(id, slot) => self.drop_tile(n, id, slot, Some((x, y))),
            Grab::Island(..) => {
                self.shown.held = None;
                self.dirty |= topic::VIEW;
                self.put_down();
            }
            Grab::Piece(i, _) => self.drop_piece(n, i),
            Grab::Window => self.drop_window(),
            Grab::Edge(..) => self.sized(),
            Grab::Sheet(..) => {
                self.screens.iter_mut().for_each(|s| s.moved_sheet(&self.st));
                // On another screen now: that one gets the keyboard and the pointer.
                let there = self.shown.panel.as_ref().map(|p| p.monitor);
                if let Some(k) = self.screens.iter().position(|s| Some(s.m.id) == there).filter(|k| *k != n) {
                    if !self.run.hands_off {
                        win::focus(self.screens[k].input);
                    }
                    let (x, y) = self.screens[k].desktop_point(sx, sy);
                    return self.point(k, Some((x, y)));
                }
            }
            Grab::Letters(slot) => self.letters_done(n, slot),
            _ => {}
        }
        // What was pressed may have taken the bar off this screen.
        if let Some(n) = self.screens.iter().position(|s| s.m.id == monitor) {
            self.point(n, Some((x, y)));
        }
    }
    /// The button was released where we could not see it.
    pub fn let_go(&mut self) {
        match std::mem::replace(&mut self.grab, Grab::None) {
            Grab::None => {}
            Grab::Press { win, slot, place, .. } => {
                if let Some(n) = self.index(win) {
                    self.squeeze(n, slot, false);
                    self.feel(n, slot, place, None);
                }
            }
            Grab::Slide(s, ..) => self.slide_end(&s),
            Grab::Wheel(..) => self.styled(),
            Grab::App(id, win) => {
                if let Some(n) = self.index(win) {
                    self.drop_app(n, &id);
                }
            }
            Grab::Tile(id, slot) => self.drop_tile(0, id, slot, None),
            Grab::Island(..) => {
                self.shown.held = None;
                self.dirty |= topic::VIEW;
                self.put_down();
            }
            Grab::Piece(..) => {
                self.st.piece_at = None;
                self.dirty |= topic::VIEW;
            }
            Grab::Window => {
                self.shown.cargo = None;
                self.dirty |= topic::VIEW;
            }
            Grab::Edge(..) => self.sized(),
            Grab::Letters(..) => {
                self.st.sliding = false;
                self.dirty |= topic::VIEW;
            }
            Grab::Sheet(..) => self.screens.iter_mut().for_each(|s| s.moved_sheet(&self.st)),
            Grab::Text(..) | Grab::Map(..) => {}
        }
    }

    fn slide(&mut self, s: &Slide, r: Rect, thick: bool, x: f32, y: f32) {
        let v = if r.h > 1.6 * r.w {
            (r.bottom() - 9.0 - y) / (r.h - 18.0)
        } else if thick && r.w < 1.2 * r.h {
            // Around the middle, from the lower left.
            let turn = (x - r.cx()).atan2(r.cy() - y).to_degrees();
            (turn + 135.0) / 270.0
        } else if thick && r.h <= 60.0 {
            (x - r.x - r.h / 2.0) / (r.w - r.h)
        } else {
            (x - r.x) / r.w
        };
        self.slide_to(s, v.clamp(0.0, 1.0));
    }
    pub fn slide_to(&mut self, s: &Slide, v: f32) {
        match s {
            Slide::Volume => {
                if self.st.sound.muted && v > 0.0 {
                    let _ = self.to.audio.send(audio::Cmd::ToggleMute);
                }
                (self.st.sound.volume, self.st.sound.muted) = (v, false);
                let _ = self.to.audio.send(audio::Cmd::Volume(v));
                self.dirty |= topic::SOUND;
            }
            Slide::App(exe) => {
                let all = self.st.family(exe);
                for x in self.st.sound.sessions.iter_mut().filter(|x| all.contains(&x.exe)) {
                    (x.volume, x.muted) = (v, false);
                }
                let _ = self.to.audio.send(audio::Cmd::Session(all, v));
                self.st.turned = Some((exe.clone(), v));
                self.st.volume_until = Some(Instant::now() + Duration::from_millis(1500));
                self.dirty |= topic::PILL;
                // Turning it up is hearing it again.
                if let Some(c) = self.st.call.as_mut().filter(|c| c.exe.eq_ignore_ascii_case(exe)) {
                    c.deaf = false;
                }
                self.dirty |= topic::SOUND;
            }
            Slide::Brightness(m) => {
                for x in self.st.screens.iter_mut().filter(|x| x.monitor == *m) {
                    x.level = v;
                }
                let _ = self.to.light.send(smooth_platform::power::Cmd::Set(*m, v));
                self.dirty |= topic::SOUND;
            }
            Slide::Seek => {
                if let Some(t) = &self.st.track {
                    self.st.seeking = Some(t.duration * v as f64);
                    self.dirty |= topic::MEDIA;
                }
            }
            Slide::Bright => self.tint_to((self.st.hsv.0, self.st.hsv.1, v)),
            Slide::Cards | Slide::Round => {
                let v = v * smooth_core::config::Colors::MOST;
                // The middle is what the style does, and easy to find again.
                let v = if (v - 1.0).abs() < 0.06 { 1.0 } else { v };
                self.dress(|m, _| *if *s == Slide::Cards { &mut m.cards } else { &mut m.round } = v)
            }
            Slide::PointerSize => {
                use smooth_core::config::Look;
                let v = Look::POINTER_MIN + (Look::POINTER_MAX - Look::POINTER_MIN) * v;
                // As large as that of Windows is easy to find.
                self.set(|c| c.look.pointer_size = if (v - 1.0).abs() < 0.07 { 1.0 } else { (v * 20.0).round() / 20.0 })
            }
            Slide::Tint => self.set(|c| c.look.tint = 0.3 + 0.65 * v),
            Slide::IconSize => self.set(|c| c.bar.icon_size = (Bar::ICON_SIZE_MIN + (Bar::ICON_SIZE_MAX - Bar::ICON_SIZE_MIN) * v).round()),
            Slide::Picture => self.set(|c| c.look.picture_strength = v.max(0.05)),
            Slide::Hour => {
                let m = &mut self.st.map;
                if let Some(last) = m.forecast().map(|f| f.last()) {
                    // A full hour is what people look for; it is where there are numbers, too.
                    (m.hour, m.playing) = ((last * v).round(), false);
                    self.dirty |= topic::WEATHER;
                }
            }
        }
    }
    /// Now the rest of a new look can follow.
    fn styled(&mut self) {
        self.pointers();
        self.after(Tick::Restyle, 0);
    }
    fn slide_end(&mut self, s: &Slide) {
        if *s == Slide::PointerSize {
            self.pointers();
        }
        if matches!(s, Slide::Bright | Slide::Cards | Slide::Round | Slide::Tint | Slide::Picture) {
            self.styled();
        }
        // A song is moved once, when the finger lifts.
        if let (Slide::Seek, Some(to), Some(t)) = (s, self.st.seeking.take(), &mut self.st.track) {
            (t.position, t.at) = (to, Instant::now());
            self.st.sought = Some((Instant::now(), to, t.title.clone()));
            let _ = self.to.media.send(smooth_platform::media::Cmd::Seek(to));
            self.dirty |= topic::MEDIA;
        }
    }
    /// News from the player after its song was told to go somewhere: has it?
    pub fn has_moved(&mut self) {
        let (Some((when, to, title)), Some(t)) = (self.st.sought.clone(), self.st.track.clone()) else { return };
        let gone = when.elapsed();
        if t.title != title || gone > Duration::from_secs(4) {
            self.st.sought = None;
        } else if gone > Duration::from_millis(700) {
            self.st.sought = None;
            let to = to + if t.playing { gone.as_secs_f64() } else { 0.0 };
            if (t.now() - to).abs() > 5.0 {
                if !smooth_platform::tabs::browser(&t.app) && !self.st.stuck.contains(&t.app) {
                    self.st.stuck.push(t.app.clone());
                    self.dirty |= topic::MEDIA;
                }
                let app = self.st.player_sound().map_or(t.app.clone(), |s| s.exe.clone());
                self.say("The position could not be changed", &format!("{} does not let other programs move it here", self.st.app_name(&app)));
            }
        }
    }

    /// Is that so far away from the row of apps, across the bar?
    fn beside(&self, n: usize, x: f32, y: f32, far: f32) -> bool {
        let (turn, Some(r)) = (|p| self.st.cfg.bar.edge_of(Island::Apps).turn(p).1, self.screens[n].island(Island::Apps)) else { return false };
        turn((x, y)) < turn((r.x, r.y)) - far || turn((x, y)) > turn((r.right(), r.bottom())) + far
    }
    /// Whether something from the bar is so far away from it that it goes when it is let go.
    fn is_off(&self, n: usize, id: &str, x: f32, y: f32) -> bool {
        self.st.cfg.bar.drag_off && self.beside(n, x, y, 64.0) && self.st.pins().iter().any(|p| p == id)
    }
    fn drag_app(&mut self, n: usize, x: f32, y: f32) {
        let Grab::App(id, _) = &self.grab else { return };
        let id = id.clone();
        let scale = self.screens[n].scale;
        // Close to the bar it stays in the row.
        let up = self.st.cfg.bar.drag_off && self.beside(n, x, y, 16.0);
        let edge = self.st.cfg.bar.edge_of(Island::Apps);
        let along = edge.turn((x, y)).0;
        let _ = self.screens[n].with(&self.st, self.motion, Slot::Bar(Island::Apps), |_, s| {
            s.page.held = Some(id.clone());
            if up { s.page.carry_to(&id, x - s.rect.x, y - s.rect.y, scale) } else { s.page.carry(&id, along - edge.turn((s.rect.x, s.rect.y)).0, scale) }
        });
        let words = self.is_off(n, &id, x, y).then(|| What::Tip("Release to remove".into()));
        if words.is_some() || self.shown.tip.is_some() {
            let from = rect(x - 20.0, y - 26.0, 40.0, 52.0);
            self.shown.tip = words.map(|what| Panel { what, monitor: self.screens[n].m.id, from, owner: None });
            self.dirty |= topic::VIEW;
        }
        if up {
            return;
        }
        if self.st.cfg.bar.grouped {
            self.over_the_line(n, &id, along);
        }
        // The others make room.
        let of = |id: &str| smooth_core::tasks::group(id, self.st.pins().iter().any(|p| p == id));
        let own = self.st.cfg.bar.grouped.then(|| of(&id));
        let Some(s) = self.screens[n].surface(Slot::Bar(Island::Apps)) else { return };
        let centres: Vec<(String, f32)> = s.page.out.spots.iter().filter(|p| own.is_none() || p.drag.as_ref().map(|d| of(d)) == own).filter_map(|p| Some((p.drag.clone()?, edge.turn((p.r.cx() + s.rect.x, p.r.cy() + s.rect.y)).0))).collect();
        let Some(from) = centres.iter().position(|c| c.0 == id) else { return };
        let to = drop_index(&centres.iter().map(|c| c.1).collect::<Vec<_>>(), from, along);
        if to != from {
            let place = |st: &State, k: &str| st.order.iter().position(|o| o == k);
            if let (Some(a), Some(b)) = (place(&self.st, &id), place(&self.st, &centres[to].0)) {
                move_item(&mut self.st.order, a, b);
                self.windows();
            }
        }
    }
    /// An app that is dragged over the line between the pins and the other open apps changes sides.
    fn over_the_line(&mut self, n: usize, id: &str, along: f32) {
        use smooth_core::tasks::AFTER_PINS;
        if extra(id).is_some() {
            return;
        }
        let edge = self.st.cfg.bar.edge_of(Island::Apps);
        let line = self.screens[n].surface(Slot::Bar(Island::Apps)).and_then(|s| {
            let r = s.page.out.spots.iter().find(|p| p.pic.as_deref() == Some(AFTER_PINS))?.r;
            Some(edge.turn((r.cx() + s.rect.x, r.cy() + s.rect.y)).0)
        });
        let Some(line) = line else { return };
        let (pinned, pin) = (self.st.pins().iter().any(|p| p == id), along < line);
        // Without a window there would be nothing left of it.
        let open = self.st.tasks.iter().any(|t| t.id == id && !t.windows.is_empty());
        if pin == pinned || !pin && !open {
            return;
        }
        let mut pins = self.st.pins().to_vec();
        if pin {
            // After the last app, and before the folders.
            let at = pins.iter().rposition(|p| smooth_core::tasks::group(p, true) == 0).map_or(0, |p| p + 1);
            pins.insert(at, id.into());
        } else {
            pins.retain(|p| p != id);
        }
        self.set(|c| c.bar.pins = Some(pins));
        self.windows();
    }
    /// What there is only while something is on its way: a line to drag it over, and what an empty space looks like.
    fn lifted(&mut self, id: Option<&str>) {
        let open = |id: &str| self.st.tasks.iter().any(|t| t.id == id && !t.windows.is_empty()) && extra(id).is_none();
        let line = self.st.cfg.bar.grouped && id.is_some_and(open);
        let space = id.is_some_and(|id| extra(id) == Some(Extra::Space));
        if (line, space) != (self.st.over_line, self.st.over_space) {
            (self.st.over_line, self.st.over_space) = (line, space);
            self.dirty |= topic::APPS;
        }
    }
    fn drop_app(&mut self, n: usize, _id: &str) {
        self.lifted(None);
        let _ = self.screens[n].with(&self.st, self.motion, Slot::Bar(Island::Apps), |_, s| s.page.held = None);
        if self.shown.tip.take().is_some() {
            self.dirty |= topic::VIEW;
        }
        self.dirty |= topic::APPS;
        let pins: Vec<String> = self.st.order.iter().filter(|o| self.st.pins().contains(o)).cloned().collect();
        if pins != self.st.pins() {
            self.set(|c| c.bar.pins = Some(pins));
        }
    }
    /// What happens to an app that is let go over a place in Start.
    fn tile_goes(&self, n: usize, slot: Slot, id: &str, x: f32, y: f32) -> Option<(Place, Act)> {
        if folder_of(id).is_some() {
            return None;
        }
        let place = self.screens[n].hit(&self.st, x, y).filter(|h| h.0 == slot)?.1?;
        let act = match &self.screens[n].spot(slot, place)?.0.act {
            Act::Folder(Some(i)) => Act::FolderPut(*i, id.into(), true),
            Act::FolderNew(_) => Act::FolderNew(Some(id.into())),
            // On another app: together they make a folder. In a folder it takes that place.
            Act::Launch(o) if o != id => Act::Launch(o.clone()),
            _ => return None,
        };
        Some((place, act))
    }
    /// Which place among the folders is under the pointer. After the last one there is the button for a new one.
    fn folder_goes(&self, n: usize, slot: Slot, x: f32, y: f32) -> Option<usize> {
        let place = self.screens[n].hit(&self.st, x, y).filter(|h| h.0 == slot)?.1?;
        match &self.screens[n].spot(slot, place)?.0.act {
            Act::Folder(Some(i)) => Some(*i),
            Act::FolderNew(_) => self.st.cfg.search.folders.len().checked_sub(1),
            _ => None,
        }
    }
    fn drag_tile(&mut self, n: usize, x: f32, y: f32) {
        let Grab::Tile(id, slot) = &self.grab else { return };
        let (mut id, slot) = (id.clone(), *slot);
        let mut to = self.tile_goes(n, slot, &id, x, y).map(|t| t.0);
        if let Some(from) = folder_of(&id) {
            // The others make room at once.
            to = None;
            if let Some(there) = self.folder_goes(n, slot, x, y).filter(|t| *t != from) {
                self.set(|c| c.search.move_folder(from, there));
                id = folder_key(there);
                self.grab = Grab::Tile(id.clone(), slot);
                self.dirty |= topic::VIEW;
            }
        }
        let Some(r) = self.screens[n].surface(slot).map(|s| s.rect) else { return };
        let scale = self.screens[n].scale;
        let (px, py) = (x - r.x, y - r.y);
        self.st.lift = Some((id, px, py));
        let _ = self.screens[n].with(&self.st, self.motion, slot, |cx, s| {
            s.page.hover(cx, to)?;
            s.page.carry_to(crate::views::start::LIFT, px, py, scale)
        });
    }
    fn drop_tile(&mut self, n: usize, id: String, slot: Slot, at: Option<(f32, f32)>) {
        self.st.lift = None;
        self.dirty |= topic::VIEW;
        let Some((x, y)) = at else { return };
        let to = self.tile_goes(n, slot, &id, x, y);
        let _ = self.screens[n].with(&self.st, self.motion, slot, |cx, s| s.page.hover(cx, None));
        let here = At { monitor: self.screens[n].m.id, slot, from: rect(x, y, 0.0, 0.0), x, y };
        match (to, self.st.folder) {
            (Some((_, Act::Launch(o))), Some(i)) => self.set(|c| c.search.arrange(i, &id, &o)),
            (Some((_, Act::Launch(o))), None) => {
                self.act(Act::FolderNew(Some(o)), here);
                if let Some(i) = self.st.folder {
                    self.set(|c| c.search.put(i, &id, true));
                }
            }
            (Some((_, act)), _) => self.act(act, here),
            _ => {}
        }
    }
    /// Before the first part is moved to a place of its own, the others get theirs: where they are now.
    fn pin_down(&mut self, n: usize) {
        use crate::layout::MARGIN;
        if self.st.cfg.bar.arrange != Arrange::Free {
            return;
        }
        let screen = (self.screens[n].ctx.w, self.screens[n].ctx.h);
        let at: Vec<Edge> = self.screens[n].bar.iter().map(|b| self.st.cfg.bar.edge_of(b.0)).collect();
        let spots = &mut self.st.cfg.bar.spots;
        for ((i, s), edge) in self.screens[n].bar.iter().zip(at) {
            // Those that come and go stand next to the one before them.
            if !i.comes_and_goes() {
                spots.entry(*i).or_insert(smooth_core::layout::share_of(edge.seat(screen, s.rect).at, edge.seat(screen, s.rect).len, edge.turn(screen).0, MARGIN));
            }
        }
    }
    /// A part of the bar was let go: that is worth writing down.
    fn put_down(&mut self) {
        self.unsaved.config = true;
        self.after(Tick::Save, 400);
    }
    fn drag_piece(&mut self, x: f32, y: f32) {
        if let Grab::Piece(i, by) = self.grab {
            self.st.piece_at = Some((i, (x - by.0, y - by.1)));
            self.dirty |= topic::VIEW;
        }
    }
    /// Where it goes was worked out while it was painted.
    fn drop_piece(&mut self, n: usize, i: Island) {
        use smooth_core::config::Place;
        self.st.piece_at = None;
        self.dirty |= topic::VIEW;
        let Some(to) = self.st.piece_to.take() else { return };
        self.pin_down(n);
        self.set(|c| match to {
            // One bar for everything only has an order.
            Place::With(at, after) if c.bar.whole => {
                c.bar.take_apart();
                let mut order = c.bar.order.clone();
                order.retain(|o| *o != i);
                let k = order.iter().position(|o| *o == at).map_or(order.len(), |k| k + after as usize);
                order.insert(k, i);
                c.bar.move_to(i, order);
            }
            _ => c.bar.put(i, to),
        });
    }
    /// Bubbles can be dragged when that is wanted, and always while the settings of the bar are open.
    fn movable(&self) -> bool {
        self.free() && (self.st.cfg.bar.movable || matches!(self.panel(), Some(What::Settings(Page::Bar))))
    }
    /// All that hangs on the pointer with this one.
    fn along_with(&self, i: Island) -> Vec<Island> {
        let b = &self.st.cfg.bar;
        if b.whole { vec![i] } else { b.bubbles().into_iter().find(|v| v.contains(&i)).unwrap_or(vec![i]) }
    }
    /// Where the bubble is along its edge: its beginning, and how long it is.
    fn stretch(&self, n: usize, who: &[Island]) -> Option<(f32, f32)> {
        let edge = self.st.cfg.bar.edge_of(who[0]);
        let s = &self.screens[n];
        let seats: Vec<_> = s.bar.iter().filter(|b| who.contains(&b.0)).map(|b| edge.seat((s.ctx.w, s.ctx.h), b.1.rect)).collect();
        let from = seats.iter().map(|s| s.at).reduce(f32::min)?;
        Some((from, seats.iter().map(|s| s.end()).fold(from, f32::max) - from))
    }
    fn gripped(&self, n: usize, i: Island, x: f32, y: f32) -> f32 {
        let along = self.st.cfg.bar.edge_of(i).turn((x, y)).0;
        self.stretch(n, &self.along_with(i)).map_or(0.5, |(at, len)| ((along - at) / len.max(1.0)).clamp(0.0, 1.0))
    }
    /// The edge of the screen a dragged bubble goes to, so close to it.
    fn lands(&self, n: usize, i: Island, x: f32, y: f32) -> Option<Edge> {
        let (own, screen, p) = (self.st.cfg.bar.edge_of(i), (self.screens[n].ctx.w, self.screens[n].ctx.h), rect(x, y, 0.0, 0.0));
        let off = |e: &Edge| e.seat(screen, p).off;
        if self.st.cfg.bar.whole || off(&own) < 140.0 {
            return None;
        }
        [Edge::Bottom, Edge::Top, Edge::Left, Edge::Right].into_iter().filter(|e| *e != own && off(e) < 90.0).min_by(|a, b| off(a).total_cmp(&off(b)))
    }
    fn drag_island(&mut self, n: usize, i: Island, x: f32, y: f32) {
        let Grab::Island(_, grip) = self.grab else { return };
        let screen = (self.screens[n].ctx.w, self.screens[n].ctx.h);
        // Close to another edge it turns to that one, still in the air.
        let jumped = self.lands(n, i, x, y);
        if let Some(e) = jumped {
            let t = e.turn((x, y)).0 / e.turn(screen).0.max(1.0);
            self.set(|c| {
                c.bar.send(i, e);
                if c.bar.arrange != Arrange::Together {
                    c.bar.place_bubble(i, t);
                }
            });
        }
        let edge = self.st.cfg.bar.edge_of(i);
        let who = self.along_with(i);
        let seat = move |r: Rect| edge.seat(screen, r);
        let (along, whole) = (edge.turn((x, y)).0, edge.turn(screen).0);
        // Near its row it stays in that; further away it follows the pointer.
        let from_edge = seat(rect(x, y, 0.0, 0.0)).off;
        let off = if self.st.cfg.bar.whole { 0.0 } else { (from_edge - 70.0).max(0.0) };
        self.shown.held = Some(crate::overlay::Carry { who: who.clone(), x: along, off, grip });
        self.dirty |= topic::VIEW;
        if jumped.is_some() {
            return;
        }
        match self.st.cfg.bar.arrange {
            Arrange::Free if !self.st.cfg.bar.whole => {
                use crate::layout::MARGIN;
                let Some((_, len)) = self.stretch(n, &who) else { return };
                let bar = &self.st.cfg.bar;
                let others: Vec<(f32, f32)> = self.screens[n].bar.iter().filter(|b| !who.contains(&b.0) && bar.edge_of(b.0) == edge).map(|b| (seat(b.1.rect).at, seat(b.1.rect).len)).collect();
                let to = smooth_core::layout::snap(along - grip * len, len, &others, whole, bar.gap, MARGIN);
                self.st.cfg.bar.place_bubble(i, smooth_core::layout::share_of(to, len, whole, MARGIN));
                return;
            }
            Arrange::Sides if !self.st.cfg.bar.whole => {
                let side = smooth_core::config::Side::near(along / whole.max(1.0));
                if self.st.cfg.bar.side(self.st.cfg.bar.host(i)) != side {
                    self.set(|c| c.bar.place_bubble(i, side.at()));
                }
            }
            _ => {}
        }
        // The first one to the right of the pointer comes after it.
        let bar = &self.st.cfg.bar;
        let next = self.screens[n].bar.iter().filter(|b| !who.contains(&b.0) && bar.edge_of(b.0) == edge && seat(b.1.rect).middle() > along).min_by(|a, b| seat(a.1.rect).at.total_cmp(&seat(b.1.rect).at)).map(|b| b.0);
        let mut to = bar.clone();
        if bar.whole {
            let mut order = bar.order.clone();
            order.retain(|o| *o != i);
            let at = next.and_then(|k| order.iter().position(|o| *o == k)).unwrap_or(order.len());
            order.insert(at, i);
            to.move_to(i, order);
        } else {
            // Behind the last one of this edge, if there is nobody after it.
            to.move_bubble(i, next);
        }
        if to.order != self.st.cfg.bar.order {
            self.set(|c| c.bar = to);
        }
    }

    fn wheel(&mut self, h: isize, delta: i32, sx: i32, sy: i32) {
        let Some(n) = self.index(h) else { return };
        let (x, y) = self.screens[n].desktop_point(sx, sy);
        let Some((slot, _)) = self.screens[n].hit(&self.st, x, y) else { return };
        let bar = matches!(self.screens[n].surface(slot).map(|s| &s.what), Some(What::Island(Island::Pill | Island::Status)));
        if bar && self.st.cfg.general.wheel {
            let pill = matches!(self.screens[n].surface(slot).map(|s| &s.what), Some(What::Island(Island::Pill)));
            let player = pill && self.st.cfg.tools.wheel && self.st.track.as_ref().is_some_and(|t| t.playing);
            match percent(&mut self.turned, delta, self.st.cfg.general.step) {
                0 => {}
                by if player => self.player_volume(by),
                by => self.volume(by),
            }
            return;
        }
        if self.st.cfg.tools.wheel && matches!(self.screens[n].surface(slot).map(|s| &s.what), Some(What::Island(Island::Apps))) {
            let over = self.screens[n].hit(&self.st, x, y).and_then(|(s, p)| self.screens[n].spot(s, p?)).and_then(|(s, r)| match &s.act {
                Act::App(id) => Some((id.clone(), r)),
                _ => None,
            });
            if let Some((id, r)) = over {
                let by = percent(&mut self.turned, delta, self.st.cfg.general.step);
                if by != 0 {
                    let r = self.raised(slot, r);
                    self.app_volume(&id, by, self.screens[n].m.id, r);
                }
                return;
            }
        }
        if self.screens[n].surface(slot).is_some_and(|s| s.what == What::Map) {
            self.turned += delta;
            let steps = self.turned / 120;
            if steps != 0 {
                self.turned -= steps * 120;
                self.zoom_map(steps as isize);
            }
            return;
        }
        let _ = self.screens[n].with(&self.st, self.motion, slot, |cx, s| {
            let what = s.what.clone();
            s.page.scroll(cx, &what, -delta as f32 / 120.0 * NOTCH)
        });
        self.lettered(n, slot);
        if self.panel() == Some(&crate::views::mail::PANEL) && self.st.mail.open.is_none() && delta < 0 {
            // Near the end the next ones come by themselves.
            let near = self.screens[n].surface(slot).and_then(|s| s.page.scrolled()).is_some_and(|s| s.1 > 0.0 && s.0 > s.1 - 300.0);
            if near && self.st.mail.more && !self.st.mail.looking {
                self.act(Act::MailMore, self.keyboard());
            }
        }
        if matches!(self.grab, Grab::Tile(..)) {
            return self.drag_tile(n, x, y);
        }
        self.hover = None;
        self.point(n, Some((x, y)));
        self.point_clip();
    }
    /// Louder or quieter, and show how much.
    pub fn volume(&mut self, steps: i32) {
        let _ = self.to.audio.send(audio::Cmd::Step(steps));
        self.st.sound.volume = (self.st.sound.volume + steps as f32 / 100.0).clamp(0.0, 1.0);
        if steps > 0 {
            self.st.sound.muted = false;
        }
        self.volume_shown();
    }
    pub fn volume_shown(&mut self) {
        self.st.turned = None;
        self.st.volume_until = Some(Instant::now() + Duration::from_millis(1500));
        self.dirty |= topic::SOUND | topic::PILL;
    }

    // Text.

    /// The field that has the caret when nothing else does.
    fn home_field(&self) -> Option<Field> {
        match self.panel()? {
            What::Start | What::Search => Some(Field::Search),
            What::Clips => Some(Field::Clips),
            What::Settings(_) => Some(Field::Settings),
            What::Calc => Some(Field::Calc),
            What::Notes if self.st.note.is_none() => Some(Field::NoteFind),
            What::Spaces => Some(Field::Space),
            w if *w == crate::views::mail::PANEL && self.st.mail.open.is_none() && self.st.mail.line == crate::post::Line::Fine => Some(Field::MailFind),
            w if *w == crate::views::phone::PANEL => crate::views::phone::home_field(&self.st),
            _ => None,
        }
    }
    fn composing(&self) -> bool {
        self.st.field.and_then(|f| self.st.drafts.get(&f)).is_some_and(TextBox::composing)
    }
    fn cancel_ime(&mut self) {
        if let Some(f) = self.st.field {
            if let Some(t) = self.st.drafts.get_mut(&f) {
                if t.preedit.take().is_some() {
                    self.dirty |= topic::EDIT;
                }
            }
        }
        if let Some((n, _)) = self.front() {
            win::cancel_ime(self.screens[n].input);
        }
    }
    pub fn set_field(&mut self, f: Option<Field>) {
        if self.st.field == f {
            return;
        }
        self.cancel_ime();
        self.commit_field();
        self.st.field = f;
        if let Some(f) = f {
            self.st.drafts.entry(f).or_default();
        }
        self.dirty |= topic::EDIT;
    }
    fn place_caret(&mut self, n: usize, slot: Slot, f: Field, (x, y): (f32, f32), select: bool) {
        if self.composing() {
            self.cancel_ime();
        }
        if f == Field::Reply {
            let Some((a, size)) = self.screens[n].surface(slot).and_then(|s| s.page.edit(f).map(|(r, q)| (r.offset(s.rect.x, s.rect.y), q))) else { return };
            let sh = self.gfx.shared.clone();
            let Some(t) = self.st.drafts.get_mut(&f) else { return };
            let p = Paper::new(&sh, &t.text, t.caret, a, size);
            let i = (p.first as i32 + ((y - a.y) / p.h).floor() as i32).clamp(0, p.lines.len() as i32 - 1) as usize;
            t.place(on_line(&sh, t, p.lines[i], x - a.x, size), select);
            self.dirty |= topic::EDIT;
            return;
        }
        let Some((left, size)) = self.screens[n].surface(slot).and_then(|s| s.page.edit(f).map(|(r, q)| (r.x + s.rect.x, q))) else { return };
        let sh = self.gfx.shared.clone();
        let Some(t) = self.st.drafts.get_mut(&f) else { return };
        let shown = if f.secret() { "•".repeat(t.len()) } else { t.text.clone() };
        t.place(sh.char_at(&shown, size, 400, x - left), select);
        self.dirty |= topic::EDIT;
    }
    /// Typing into a field; `true` when it changed the text.
    fn edit_key(&mut self, f: Field, k: VIRTUAL_KEY, ctrl: bool, shift: bool) -> bool {
        let host = self.link_host();
        let t = self.st.drafts.entry(f).or_default();
        let before = t.text.clone();
        let paper = f == Field::Reply;
        match k {
            VK_RETURN if paper => t.insert_lines("\n"),
            VK_V if ctrl && paper => {
                if let Some(clipboard::Clip::Text(s)) = clipboard::read(host) {
                    t.insert_lines(&s);
                }
            }
            VK_LEFT => t.go(if ctrl { Move::WordLeft } else { Move::Left }, shift),
            VK_RIGHT => t.go(if ctrl { Move::WordRight } else { Move::Right }, shift),
            VK_HOME => t.go(Move::Start, shift),
            VK_END => t.go(Move::End, shift),
            VK_BACK => t.delete(if ctrl { Move::WordLeft } else { Move::Left }),
            VK_DELETE => t.delete(if ctrl { Move::WordRight } else { Move::Right }),
            VK_A if ctrl => t.select_all(),
            VK_C | VK_X | VK_INSERT if ctrl => {
                let s = t.selected();
                // A password is never copied out.
                if !s.is_empty() && !f.secret() {
                    clipboard::write(host, &clipboard::Clip::Text(s));
                    if k == VK_X {
                        t.insert("");
                    }
                }
            }
            VK_V if ctrl => {
                if let Some(clipboard::Clip::Text(s)) = clipboard::read(host) {
                    t.insert(&s);
                }
            }
            _ => return false,
        }
        self.dirty |= topic::EDIT;
        self.st.drafts[&f].text != before
    }
    /// Up, down, and to the end of a line, in a field that has more than one.
    fn paper_key(&mut self, k: VIRTUAL_KEY, ctrl: bool, shift: bool) -> bool {
        let f = Field::Reply;
        let up = match k {
            VK_UP => -1,
            VK_DOWN => 1,
            VK_HOME | VK_END if !ctrl => 0,
            _ => return false,
        };
        let edit = self.front().and_then(|(n, slot)| self.screens[n].surface(slot)?.page.edit(f));
        let (Some((a, size)), Some(t)) = (edit, self.st.drafts.get_mut(&f)) else { return false };
        let sh = self.gfx.shared.clone();
        let p = Paper::new(&sh, &t.text, t.caret, a, size);
        let l = p.lines[p.line];
        let to = match k {
            VK_HOME => l.0,
            // Behind the last letter, but before the space at which the line was broken.
            VK_END => if p.lines.get(p.line + 1).is_some_and(|n| n.0 == l.1) { l.1.saturating_sub(1).max(l.0) } else { l.1 },
            _ => match p.line as i32 + up {
                -1 => 0,
                i if i as usize >= p.lines.len() => t.len(),
                i => {
                    let x = sh.measure(&(t.before(t.caret).chars().skip(l.0).collect::<String>() + "."), size, 400, None).0 - sh.measure(".", size, 400, None).0;
                    on_line(&sh, t, p.lines[i as usize], x, size)
                }
            },
        };
        t.place(to, shift);
        self.dirty |= topic::EDIT;
        true
    }
    pub fn ime(&mut self, ime: win::Ime) {
        if self.shown.menu.is_some() {
            return;
        }
        if self.st.field.is_none() {
            self.set_field(self.home_field());
        }
        let Some(f) = self.st.field else { return };
        self.show_focus(None);
        match ime {
            win::Ime::Preedit(s, cursor) => {
                self.st.drafts.entry(f).or_default().set_preedit(&s, cursor);
                self.dirty |= topic::EDIT;
            }
            win::Ime::Commit(s) => {
                let changed = !s.is_empty();
                self.st.drafts.entry(f).or_default().commit_preedit(&s);
                self.dirty |= topic::EDIT;
                if changed {
                    self.edited(f);
                }
            }
            win::Ime::End => {
                if let Some(t) = self.st.drafts.get_mut(&f) {
                    if t.preedit.take().is_some() {
                        self.dirty |= topic::EDIT;
                    }
                }
            }
        }
    }
    pub fn typed(&mut self, c: char) {
        if self.key_used || c.is_control() || win::held(VK_CONTROL) && !win::held(VK_MENU) {
            return;
        }
        if self.shown.menu.is_some() {
            return;
        }
        if self.st.field.is_none() {
            self.set_field(self.home_field());
        }
        let Some(f) = self.st.field else { return };
        self.show_focus(None);
        self.st.drafts.entry(f).or_default().insert(c.encode_utf8(&mut [0; 4]));
        self.dirty |= topic::EDIT;
        self.edited(f);
    }
    /// The text of a field is different now.
    pub fn edited(&mut self, f: Field) {
        match f {
            Field::Search => {
                // Files take a moment. Until then those stay that still fit, so nothing leaves only to come back.
                (self.st.results, self.st.selected) = (crate::search::typed(&self.st, self.st.draft(f), &self.st.results), 0);
                self.later(Tick::Files, 120);
                self.dirty |= topic::SEARCH;
            }
            Field::Town => self.later(Tick::Towns, 350),
            Field::Filter => self.filter_switcher(),
            Field::Clips => self.first_clip(),
            Field::Look if self.st.look_said.take().is_some() => self.dirty |= topic::VIEW,
            Field::Line => self.note_typed(),
            Field::NoteFind => self.dirty |= topic::LISTS,
            Field::Reply => self.dirty |= topic::MAIL,
            Field::PhoneReply => self.dirty |= topic::PHONE,
            Field::PhoneFind => self.phone_typed(),
            // Emptied, it shows the inbox again.
            Field::MailFind if self.st.draft(f).trim().is_empty() => {
                self.st.mail.found = None;
                self.dirty |= topic::MAIL | topic::SIZE;
            }
            _ => {}
        }
    }

    // The keyboard.

    fn key_down(&mut self, k: u16) {
        let k = VIRTUAL_KEY(k);
        self.key_used = false;
        if self.composing() {
            return;
        }
        let (ctrl, shift) = (win::held(VK_CONTROL), win::held(VK_SHIFT));
        if self.shown.panel.is_none() && self.shown.menu.is_none() {
            return;
        }
        let menu = self.shown.menu.is_some();
        let searching = matches!(self.panel(), Some(What::Start | What::Search)) && !self.st.draft(Field::Search).trim().is_empty();
        match k {
            VK_ESCAPE if menu => return self.close_menu(),
            VK_ESCAPE => {
                match self.st.field {
                    Some(f) if !self.st.draft(f).is_empty() && matches!(f, Field::Search | Field::Filter | Field::Clips | Field::Settings | Field::MailFind | Field::PhoneFind) => {
                        self.st.drafts.insert(f, TextBox::default());
                        self.dirty |= topic::EDIT;
                        self.edited(f);
                    }
                    // Out of the folder first.
                    _ if self.panel() == Some(&What::Start) && self.st.folder.is_some() => self.open_folder(None),
                    _ if self.panel() == Some(&What::Notes) && self.st.note.is_some() => self.note_show(None),
                    _ if self.panel() == Some(&crate::views::mail::PANEL) && self.st.mail.open.is_some() => {
                        // First out of the answer, which is kept, and then out of the message.
                        let a = if self.st.field == Some(Field::Reply) { None } else { Some(Act::MailOpen(None)) };
                        self.set_field(None);
                        if let Some(a) = a {
                            self.act(a, self.keyboard());
                        }
                    }
                    _ if self.panel() == Some(&crate::views::phone::PANEL) && self.st.phone.writing => self.act(Act::PhoneChat(None), self.keyboard()),
                    _ if self.panel() == Some(&crate::views::phone::PANEL) && (self.st.phone.chat.is_some() || self.st.phone.answer.is_some()) => {
                        let a = if self.st.phone.chat.is_some() { Act::PhoneChat(None) } else { Act::PhoneAnswer(None) };
                        self.act(a, self.keyboard());
                    }
                    Some(Field::WifiPassword) => {
                        self.set_field(None);
                        self.forget_password();
                        self.dirty |= topic::VIEW;
                    }
                    _ => self.close(true),
                }
                return;
            }
            _ if !menu && self.focus.is_none() && self.st.field == Some(Field::Reply) && self.paper_key(k, ctrl, shift) => return,
            VK_RETURN if !menu && self.focus.is_none() && self.st.field == Some(Field::Reply) => {
                if ctrl {
                    self.act(Act::MailOut, self.keyboard());
                } else if self.edit_key(Field::Reply, k, ctrl, shift) {
                    self.edited(Field::Reply);
                }
                return;
            }
            _ if self.clips_key(k, ctrl) => return,
            _ if !menu && self.note_key(k, ctrl, shift) => return,
            VK_TAB => return self.step(if shift { -1 } else { 1 }),
            VK_UP | VK_DOWN if menu => return self.step(if k == VK_UP { -1 } else { 1 }),
            VK_UP | VK_DOWN if searching && self.focus.is_none() => {
                let n = self.st.results.len().min(crate::views::start::ROWS);
                if n > 0 {
                    self.st.selected = (self.st.selected + if k == VK_UP { n - 1 } else { 1 }) % n;
                    self.dirty |= topic::SEARCH;
                }
                return;
            }
            VK_UP | VK_DOWN if !menu && self.focus.is_none() && self.st.field == Some(Field::PhoneFind) => {
                let p = &mut self.st.phone;
                if !p.hits.is_empty() {
                    let n = p.hits.len();
                    p.pick = (p.pick + if k == VK_UP { n - 1 } else { 1 }) % n;
                    self.dirty |= topic::PHONE | topic::SIZE;
                }
                return;
            }
            VK_RETURN if self.focus.is_none() => {
                if searching {
                    let hit = self.st.results.get(self.st.selected).cloned();
                    if let Some(h) = hit {
                        let admin = h.more.iter().find(|m| ctrl && matches!(m.2, Act::Admin(_))).map(|m| m.2.clone());
                        self.act(admin.unwrap_or(h.act), self.keyboard());
                    }
                } else if let Some(f) = self.st.field {
                    self.submit(f);
                } else if let Some(What::Welcome(n)) = self.panel() {
                    let next = if *n < 2 { Act::Open(What::Welcome(n + 1)) } else { Act::Close };
                    self.act(next, self.keyboard());
                }
                return;
            }
            VK_RETURN | VK_SPACE if self.focus.is_some() => {
                self.key_used = true;
                return self.press_focus(false);
            }
            VK_APPS | VK_F10 if (k == VK_APPS || shift) && !menu => return self.press_focus(true),
            _ => {}
        }
        if let (Some(f), None) = (self.st.field, self.focus) {
            if self.edit_key(f, k, ctrl, shift) {
                self.edited(f);
            }
            if !matches!(k, VK_UP | VK_DOWN) {
                return;
            }
        }
        match k {
            VK_LEFT | VK_RIGHT if self.nudge(if k == VK_LEFT { -0.05 } else { 0.05 }) => {}
            VK_LEFT => self.go(-1.0, 0.0),
            VK_RIGHT => self.go(1.0, 0.0),
            VK_UP => self.go(0.0, -1.0),
            VK_DOWN => self.go(0.0, 1.0),
            _ => {}
        }
    }
    /// An action started from the keyboard happens on the open panel.
    pub fn keyboard(&self) -> At {
        let monitor = self.shown.panel.as_ref().map_or(self.st.monitor, |p| p.monitor);
        let r = self.screens.iter().find(|s| s.m.id == monitor).and_then(|s| s.island(Island::Pill)).unwrap_or_default();
        let slot = self.front().map(|f| f.1).filter(|s| matches!(s, Slot::Bar(_))).unwrap_or(Slot::Pop);
        At { monitor, slot, from: r, x: r.cx(), y: r.y }
    }
    /// The surface that has the keyboard.
    pub fn front(&self) -> Option<(usize, Slot)> {
        let p = self.shown.menu.as_ref().or(self.shown.panel.as_ref())?;
        let n = self.screens.iter().position(|s| s.m.id == p.monitor)?;
        let s = &self.screens[n];
        let slot = match &p.what {
            What::Menu(_) => Slot::Menu,
            w if crate::overlay::in_the_middle(w) => Slot::Sheet,
            _ => s.grown.map_or(Slot::Pop, Slot::Bar),
        };
        s.surface(slot).is_some().then_some((n, slot))
    }
    /// Move the focus along the reading order.
    fn step(&mut self, by: isize) {
        let Some((n, slot)) = self.front() else { return };
        let Some(s) = self.screens[n].surface(slot) else { return };
        let all = s.page.order();
        if all.is_empty() {
            return;
        }
        let now = self.focus.filter(|f| f.1 == slot).and_then(|f| all.iter().position(|p| *p == f.2));
        let next = match now {
            Some(i) => (i as isize + by).rem_euclid(all.len() as isize) as usize,
            None if by < 0 => all.len() - 1,
            // From a field to what comes after it.
            None => {
                let field = self.st.field.and_then(|f| all.iter().position(|p| matches!(s.page.spot(*p).map(|s| &s.act), Some(Act::Field(g)) if *g == f)));
                field.map_or(0, |i| (i + 1) % all.len())
            }
        };
        self.focus_on(n, slot, all[next]);
    }
    /// Move the focus to the nearest place in a direction.
    fn go(&mut self, dx: f32, dy: f32) {
        let Some((n, slot)) = self.front() else { return };
        let Some(s) = self.screens[n].surface(slot) else { return };
        let all: Vec<(Place, Rect)> = s.page.order().into_iter().filter_map(|p| Some((p, s.page.place(p)?))).collect();
        let here = match self.focus.filter(|f| f.1 == slot).and_then(|f| s.page.place(f.2)) {
            Some(r) => r,
            None => match self.st.field.and_then(|f| s.page.edit(f)) {
                Some((r, _)) => r,
                None => return self.step(1),
            },
        };
        let best = all
            .into_iter()
            .filter_map(|(p, r)| {
                let (ox, oy) = (r.cx() - here.cx(), r.cy() - here.cy());
                let (along, across) = if dx != 0.0 { (ox * dx, (oy.abs() - (r.h + here.h) / 2.0).max(0.0)) } else { (oy * dy, (ox.abs() - (r.w + here.w) / 2.0).max(0.0)) };
                let edge = if dx != 0.0 { along - (r.w + here.w) / 2.0 } else { along - (r.h + here.h) / 2.0 };
                (edge > -4.0 && along > 1.0).then(|| (p, edge.max(0.0) + across * 3.0 + if dx != 0.0 { oy.abs() } else { ox.abs() } * 0.2))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((p, _)) = best {
            self.focus_on(n, slot, p);
        }
    }
    fn focus_on(&mut self, n: usize, slot: Slot, p: Place) {
        let act = self.screens[n].spot(slot, p).map(|s| s.0.act.clone());
        if let Some(Act::Field(f)) = act {
            // A field shows its own caret.
            self.show_focus(None);
            self.set_field(Some(f));
            return;
        }
        if self.st.field.is_some() && self.st.field != self.home_field() {
            self.set_field(None);
        }
        self.show_focus(Some((self.screens[n].input, slot, p)));
    }
    pub fn show_focus(&mut self, f: Option<(isize, Slot, Place)>) {
        if f.is_none() && self.focus.is_none() {
            return;
        }
        if let Some((w, slot, _)) = self.focus.filter(|o| f.is_none_or(|n| (n.0, n.1) != (o.0, o.1))) {
            if let Some(n) = self.index(w) {
                let _ = self.screens[n].with(&self.st, self.motion, slot, |cx, s| s.page.focus(cx, &s.what.clone(), None));
            }
        }
        self.focus = f;
        if let Some((w, slot, p)) = f {
            if let Some(n) = self.index(w) {
                let _ = self.screens[n].with(&self.st, self.motion, slot, |cx, s| s.page.focus(cx, &s.what.clone(), Some(p)));
                self.focus_name = self.screens[n].spot(slot, p).map(|s| s.0.label.clone()).unwrap_or_default();
                self.lettered(n, slot);
            }
        }
        crate::uia::focused(self);
    }
    fn press_focus(&mut self, menu: bool) {
        let Some((w, slot, p)) = self.focus else { return };
        let Some(n) = self.index(w) else { return };
        let Some((s, r)) = self.screens[n].spot(slot, p).map(|(s, r)| (s.clone(), r)) else { return };
        // Shift+F10 opens the normal menu, never the Shift+right click action (End task).
        let act = if menu { s.alt } else { s.act };
        let (x, y) = if matches!(act, Act::Tray(_) | Act::TrayMenu(_)) { r.center_point() } else { (r.x, r.bottom()) };
        self.act(act, At { monitor: self.screens[n].m.id, slot, from: r, x, y });
    }
    /// Arrow keys on a slider change it.
    fn nudge(&mut self, by: f32) -> bool {
        let Some((w, slot, p)) = self.focus else { return false };
        let Some(n) = self.index(w) else { return false };
        let Some((Act::Slide(s), v)) = self.screens[n].spot(slot, p).map(|(s, _)| (s.act.clone(), s.value)) else { return false };
        self.slide_to(&s, (v + by).clamp(0.0, 1.0));
        self.slide_end(&s);
        true
    }
    /// After repainting: places have new numbers or are gone, and pages may be new.
    pub fn check_focus(&mut self) {
        // A list changed under its chrome: a place kept by number would be another control.
        let swapped: Vec<(isize, Slot)> = self.screens.iter_mut().flat_map(|s| s.swapped().into_iter().map(move |slot| (s.input, slot))).collect();
        if let Some((w, slot, p)) = self.focus.filter(|f| swapped.contains(&(f.0, f.1))) {
            // The tab that was pressed is still there, and the keyboard goes on from it.
            let name = self.index(w).and_then(|n| self.screens[n].spot(slot, p)).map(|s| s.0.label.as_str());
            if name != Some(self.focus_name.as_str()) {
                self.show_focus(None);
            }
        }
        if self.hover.is_some_and(|h| swapped.contains(&(h.0, h.1))) {
            self.hover = None;
        }
        if std::mem::take(&mut self.focus_tray) && self.panel() == Some(&What::Quick(Quick::Main)) && self.shown.menu.is_none() {
            if let Some((n, slot)) = self.front() {
                let p = self.screens[n].surface(slot).and_then(|s| first_tray(s.page.order().into_iter().filter_map(|p| Some((p, &s.page.spot(p)?.act)))));
                if let Some(p) = p {
                    self.focus_on(n, slot, p);
                }
            }
        } else if let Some((w, slot, p)) = self.focus {
            let there = self.index(w).is_some_and(|n| self.screens[n].spot(slot, p).is_some());
            self.show_focus(there.then_some((w, slot, p)));
        }
        if let (Some((w, x, y)), Grab::None) = (self.pointer, &self.grab) {
            if let Some(n) = self.index(w) {
                let over = self.hover;
                let hit = self.screens[n].hit(&self.st, x, y).map(|(s, p)| (w, s, p));
                if hit == over {
                    if let Some((_, slot, place)) = over {
                        let _ = self.screens[n].with(&self.st, self.motion, slot, |cx, s| s.page.hover(cx, place));
                    }
                } else {
                    self.point(n, Some((x, y)));
                }
            }
        }
        if self.st.field.is_some() {
            if let Some((n, slot)) = self.front() {
                let s = &self.screens[n];
                if let Some(r) = s.surface(slot).and_then(|f| Some(f.page.caret()?.offset(f.rect.x, f.rect.y))) {
                    let r = crate::surface::px(r, s.scale);
                    win::caret(s.input, r.x as i32 - s.input_bounds.0, r.y as i32 - s.input_bounds.1, r.h as i32);
                }
            }
        }
    }

    // Keys pressed anywhere, from the hook.

    pub fn key(&mut self, k: keys::Key) {
        use keys::Key;
        let toggle = |a: &mut App, w: What, any: bool| {
            let here = a.here();
            let open = a.shown.panel.as_ref().filter(|_| !a.soft).map(|p| (&p.what, p.monitor));
            match answer(open, &w, here, any) {
                Answer::Close if matches!(a.panel(), Some(What::Settings(_))) => a.shut(true),
                Answer::Close => a.close(true),
                Answer::Open => a.open(w, Some(here), None),
                Answer::Move => {
                    // The keyboard goes back to the same window as before.
                    let before = a.before;
                    a.close(false);
                    a.before = before;
                    a.open(w, Some(here), None)
                }
            }
        };
        match k {
            Key::Win => toggle(self, What::Start, true),
            Key::Search => toggle(self, What::Search, false),
            Key::Clips => toggle(self, What::Clips, false),
            Key::Sound => toggle(self, What::Quick(Quick::Sound), false),
            Key::Quick => toggle(self, What::Quick(Quick::Main), false),
            Key::Notifications => {
                if self.panel() == Some(&What::Home) && self.st.tab != Tab::Notes {
                    self.set_field(None);
                    self.st.tab = Tab::Notes;
                    self.open(What::Home, Some(self.here()), None);
                } else {
                    self.st.tab = Tab::Notes;
                    toggle(self, What::Home, false);
                }
            }
            Key::Tray => {
                self.open(What::Quick(Quick::Main), Some(self.here()), None);
                // The icons only have places once Quick settings has been painted.
                self.focus_tray = true;
            }
            Key::App(n, new) => {
                // Counted along the bar of the main screen, whatever the others show.
                let at = At { monitor: self.st.main, ..self.keyboard() };
                if let Some(id) = self.st.tasks_on(at.monitor).iter().filter(|t| !matches!(extra(&t.id), Some(Extra::Line | Extra::Space))).nth(n).map(|t| t.id.clone()) {
                    self.act(if new { Act::NewWindow(id) } else { Act::App(id) }, at);
                }
            }
            Key::VolumeUp => self.volume(self.st.cfg.general.step),
            Key::VolumeDown => self.volume(-self.st.cfg.general.step),
            Key::Mute => {
                let _ = self.to.audio.send(audio::Cmd::ToggleMute);
                self.st.sound.muted ^= true;
                self.volume_shown();
            }
            Key::Switch(back) => {
                if self.st.switch.is_empty() {
                    self.windows();
                    let stacked: Vec<isize> = self.st.wins.iter().map(|w| w.hwnd).collect();
                    self.switch_all = smooth_core::tasks::by_use(&stacked, &self.recent);
                    self.st.switch = self.switch_all.clone();
                    let minimized = self.switch_all.first().is_some_and(|h| wins::minimized(*h));
                    self.st.selected = smooth_core::tasks::begin(&self.switch_all, &self.recent, minimized, back);
                    self.st.drafts.remove(&Field::Filter);
                    // A quick press switches at once, without showing anything.
                    self.after(Tick::Switcher, 90);
                    self.dirty |= topic::VIEW;
                    return;
                }
                self.choose(if back { -1 } else { 1 });
            }
            Key::Tool(k) => self.tool_key(k),
            Key::Native(k, shift) => self.native(VIRTUAL_KEY(k), shift),
            Key::SwitchKey(k) => self.switch_key(VIRTUAL_KEY(k)),
            Key::SwitchDone => {
                let to = self.st.switch.get(self.st.selected).copied();
                self.end_switch(to.is_none());
                if let Some(h) = to {
                    wins::activate(h);
                }
            }
        }
    }
    /// What Windows does with Win and a letter. Only asked for when Windows did not get to see the keys.
    fn native(&mut self, k: VIRTUAL_KEY, shift: bool) {
        let program = match k {
            VK_L => return util::session::lock(),
            VK_UP | VK_DOWN => return wins::resize(wins::foreground(), k == VK_UP),
            VK_S if shift => "ms-screenclip:",
            VK_G => "ms-gamebar:",
            VK_I => "ms-settings:",
            VK_P => "DisplaySwitch.exe",
            VK_E => "explorer.exe",
            VK_R => {
                self.close(false);
                return util::thread("run", || {
                    taskbar::run_dialog();
                });
            }
            VK_D | VK_M => return self.show_desktop(),
            _ => return,
        };
        self.close(false);
        util::thread("open", move || {
            util::run(program, "", false);
        });
    }
    fn choose(&mut self, by: isize) {
        let n = self.st.switch.len();
        if n > 0 {
            self.st.selected = (self.st.selected as isize + by).rem_euclid(n as isize) as usize;
            self.dirty |= topic::VIEW;
        }
    }
    pub fn open_switcher(&mut self) {
        if keys::SWITCHING.load(Relaxed) && !self.switch_all.is_empty() {
            self.open(What::Switcher, Some(self.here()), None);
        }
    }
    fn end_switch(&mut self, back: bool) {
        if self.panel() == Some(&What::Switcher) {
            self.close(back);
        } else {
            self.clear_switch();
        }
    }
    pub fn clear_switch(&mut self) {
        self.cancel(Tick::Switcher);
        keys::SWITCHING.store(false, Relaxed);
        self.st.switch.clear();
        self.switch_all.clear();
    }
    fn switch_key(&mut self, k: VIRTUAL_KEY) {
        let filter = !self.st.draft(Field::Filter).is_empty();
        match k {
            VK_ESCAPE => return self.end_switch(true),
            VK_LEFT => return self.choose(-1),
            VK_RIGHT => return self.choose(1),
            VK_UP | VK_DOWN => return self.go_switcher(if k == VK_UP { -1.0 } else { 1.0 }),
            VK_DELETE => {
                if let Some(h) = self.st.switch.get(self.st.selected).copied() {
                    wins::close(h);
                    self.st.wins.retain(|x| x.hwnd != h);
                    self.st.switch.retain(|x| *x != h);
                    self.switch_all.retain(|x| *x != h);
                    self.st.selected = self.st.selected.min(self.st.switch.len().saturating_sub(1));
                    self.dirty |= topic::ALL;
                }
                return;
            }
            VK_RETURN => return self.key(keys::Key::SwitchDone),
            VIRTUAL_KEY(0x31..=0x39) if !filter => {
                let i = (k.0 - VK_1.0) as usize;
                if i < self.st.switch.len() {
                    self.st.selected = i;
                    self.key(keys::Key::SwitchDone);
                }
                return;
            }
            VK_BACK => self.st.drafts.entry(Field::Filter).or_default().delete(Move::Left),
            _ => {
                let c = unsafe { char::from_u32(MapVirtualKeyW(k.0 as u32, MAPVK_VK_TO_CHAR) & 0xffff) };
                let Some(c) = c.filter(|c| c.is_alphanumeric() || *c == ' ') else { return };
                self.st.drafts.entry(Field::Filter).or_default().insert(&c.to_lowercase().to_string());
            }
        }
        self.filter_switcher();
    }
    /// One row up or down.
    fn go_switcher(&mut self, dy: f32) {
        let Some((n, slot)) = self.front() else { return };
        let Some(s) = self.screens[n].surface(slot) else { return };
        let Some(here) = s.page.out.spots.get(self.st.selected).map(|s| s.r) else { return };
        let best = s.page.out.spots.iter().enumerate().filter(|(_, s)| (s.r.y - here.y) * dy > 1.0).min_by(|a, b| {
            let d = |r: &Rect| (r.y - here.y).abs() * 10.0 + (r.cx() - here.cx()).abs();
            d(&a.1.r).total_cmp(&d(&b.1.r))
        });
        if let Some((i, _)) = best {
            self.st.selected = i;
            self.dirty |= topic::VIEW;
        }
    }
    fn filter_switcher(&mut self) {
        let q = self.st.draft(Field::Filter).trim().to_string();
        let st = &self.st;
        let fits = |h: &isize| {
            let Some(w) = st.wins.iter().find(|w| w.hwnd == *h) else { return false };
            let app = st.owner.get(h).map(|o| st.app_name(o)).unwrap_or_default();
            q.is_empty() || smooth_core::search::score(&q, &app).max(smooth_core::search::score(&q, &w.title)).is_some()
        };
        let v: Vec<isize> = self.switch_all.iter().filter(|h| fits(h)).copied().collect();
        self.st.switch = v;
        self.st.selected = 0;
        self.dirty |= topic::VIEW | topic::EDIT;
        if self.waiting(Tick::Switcher) {
            self.later(Tick::Switcher, 0);
        }
    }

    /// Put a panel that opened by itself under the user's control.
    fn keep_open(&mut self, h: isize) {
        self.soft = false;
        self.cancel(Tick::Unhover);
        if !self.run.hands_off {
            let front = wins::foreground();
            if !self.screens.iter().any(|s| s.input == front) {
                self.before = front;
            }
            win::focus(h);
        }
    }

    // Dragging from other programs.

    pub fn dragged(&mut self, h: isize, at: Option<(i32, i32)>) {
        let Some(n) = self.index(h) else { return };
        match at {
            Some((sx, sy)) => {
                self.last = (sx, sy);
                self.at_the_edge(n);
                let (x, y) = self.screens[n].desktop_point(sx, sy);
                let on_pill = matches!(self.screens[n].hit(&self.st, x, y), Some((Slot::Bar(Island::Pill), _)));
                if on_pill && self.free() && self.st.cfg.home.stash {
                    (self.st.tab, self.st.day) = (Tab::Stash, self.st.today());
                    if let (m, Some(r)) = (self.screens[n].m.id, self.screens[n].island(Island::Pill)) {
                        self.open_soft(What::Home, m, r);
                    }
                }
                self.cancel(Tick::Unhover);
                self.take_aim(n, Some((x, y)));
            }
            None => {
                self.take_aim(n, None);
                self.after(Tick::Unhover, 350)
            }
        }
    }
    /// What on the bar a file is held over, and what would happen to it there.
    fn take_aim(&mut self, n: usize, at: Option<(f32, f32)>) {
        let files = crate::drop::FILES.load(Relaxed);
        let over = at.filter(|_| files).and_then(|(x, y)| {
            let (slot, place) = self.screens[n].hit(&self.st, x, y)?;
            let (s, r) = self.screens[n].spot(slot, place?)?;
            match &s.act {
                // That is what a bin is for, whatever the apps next to it do.
                Act::App(id) if slot == Slot::Bar(Island::Apps) && (self.st.cfg.bar.drop_files || extra(id) == Some(Extra::Bin)) => Some((id.clone(), r)),
                _ => None,
            }
        });
        let id = over.as_ref().map(|o| o.0.clone());
        if self.st.aim == id {
            return;
        }
        self.shown.tip = over.map(|(id, r)| {
            let name = self.st.app_name(&id);
            let words = match extra(&id) {
                Some(Extra::Bin) => "Move to the Recycle Bin".into(),
                Some(Extra::Folder(_)) => format!("Copy to {name}"),
                _ => format!("Open with {name}"),
            };
            Panel { what: What::Tip(words), monitor: self.screens[n].m.id, from: r, owner: None }
        });
        self.st.aim = id;
        self.dirty |= topic::APPS | topic::VIEW;
    }
    pub fn dropped(&mut self, _h: isize, files: Vec<String>, text: Option<String>) {
        use smooth_core::stash::StashKind;
        let aim = self.st.aim.take();
        if aim.is_some() {
            self.shown.tip = None;
            self.dirty |= topic::APPS | topic::VIEW;
        }
        if let Some(id) = aim.filter(|_| !files.is_empty()) {
            self.hand_over(&id, files);
        } else if !files.is_empty() {
            self.keep(StashKind::Files(files));
        } else if let Some(t) = text.filter(|t| !t.trim().is_empty()) {
            self.keep(StashKind::Text(t));
        }
        self.after(Tick::Unhover, 1200);
    }
    /// Asked for by a screen reader.
    pub fn asked(&mut self, h: isize, id: usize, what: Ask) {
        let Some((slot, place)) = crate::uia::decode(id) else { return };
        let Some(n) = self.index(h) else { return };
        let Some((s, r)) = self.screens[n].spot(slot, place).map(|(s, r)| (s.clone(), r)) else { return };
        match (what, &s.act) {
            (Ask::Focus, _) => self.focus_on(n, slot, place),
            (Ask::Value(v), Act::Slide(x)) => {
                self.slide_to(x, v);
                self.slide_end(x);
            }
            (Ask::Text(t), Act::Field(f)) => {
                self.set_field(Some(*f));
                self.st.drafts.insert(*f, TextBox::new(&t));
                self.dirty |= topic::EDIT;
                self.edited(*f);
            }
            _ => self.act(s.act, At { monitor: self.screens[n].m.id, slot, from: r, x: r.x, y: r.bottom() }),
        }
    }

    /// Beside the pointer, far enough for its shadow not to change the colour being picked.
    pub fn cursor_tip(&mut self, text: String, x: i32, y: i32) {
        let id = util::monitor_at(x, y);
        let Some(s) = self.screens.iter().find(|s| s.m.id == id) else { return };
        let (ux, uy) = s.point(x - s.m.x, y - s.m.y);
        let side = if ux + 180.0 > s.ctx.w { -90.0 } else { 90.0 };
        self.shown.picker = Some(Panel { what: What::Tip(text), monitor: id, from: rect(ux + side - 20.0, uy + 10.0, 40.0, 20.0), owner: None });
        self.dirty |= topic::VIEW;
    }
}

/// The letter that is so far from the beginning of a line.
fn on_line(sh: &smooth_compose::painter::Shared, t: &TextBox, l: (usize, usize), x: f32, size: f32) -> usize {
    let s: String = t.text.chars().skip(l.0).take(l.1 - l.0).collect();
    l.0 + sh.char_at(&s, size, 400, x).min(l.1 - l.0)
}
fn first_tray<'a>(mut spots: impl Iterator<Item = (Place, &'a Act)>) -> Option<Place> {
    spots.find_map(|(p, a)| matches!(a, Act::Tray(_)).then_some(p))
}

/// What a key for a panel does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Answer {
    Open,
    Close,
    /// What is open is on another screen than the pointer.
    Move,
}
/// `open`: the panel that is open and its screen. `any`: the key closes every panel, not only its own.
fn answer(open: Option<(&What, isize)>, key: &What, here: isize, any: bool) -> Answer {
    match open {
        Some((w, _)) if !any && w != key => Answer::Open,
        Some((_, screen)) if screen == here => Answer::Close,
        Some(_) => Answer::Move,
        None => Answer::Open,
    }
}

fn pointer_moved(origin: &mut Option<(i32, i32)>, at: (i32, i32)) -> bool {
    match *origin {
        Some(start) if (at.0 - start.0).abs().max((at.1 - start.1).abs()) <= 4 => false,
        Some(_) => {
            *origin = None;
            true
        }
        None => true,
    }
}

#[cfg(test)]
#[path = "walk.rs"]
mod walk;

/// How an edge of the screen is called.
pub fn side_name(e: Edge) -> &'static str {
    match e {
        Edge::Bottom => "bottom",
        Edge::Top => "top",
        Edge::Left => "left",
        Edge::Right => "right",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_notch_is_one_step_of_the_settings() {
        for step in [1, 2, 5, 10] {
            let mut turned = 0;
            assert_eq!((percent(&mut turned, 120, step), percent(&mut turned, -120, step), percent(&mut turned, 360, step), turned), (step, -step, 3 * step, 0));
            // A touchpad sends it in small parts.
            assert_eq!((0..12).map(|_| percent(&mut turned, 10, step)).sum::<i32>(), step);
            assert_eq!((0..40).map(|_| percent(&mut turned, -3, step)).sum::<i32>(), -step);
        }
    }
    #[test]
    fn win_b_skips_controls_and_hidden_icons() {
        let controls = [(Place::Chrome(0), &Act::Wifi(true))];
        assert_eq!(first_tray(controls.into_iter()), None);
        let icons = [(Place::Chrome(1), &Act::Tray(3)), (Place::Chrome(2), &Act::Tray(6))];
        assert_eq!(first_tray(controls.into_iter().chain(icons)), Some(Place::Chrome(1)));
    }

    #[test]
    fn a_key_opens_its_panel_where_the_pointer_is() {
        let (start, home, clips) = (What::Start, What::Home, What::Clips);
        assert_eq!(answer(None, &start, 1, true), Answer::Open);
        assert_eq!(answer(Some((&start, 1)), &start, 1, true), Answer::Close);
        assert_eq!(answer(Some((&start, 1)), &start, 2, true), Answer::Move);
        // The Windows key closes whatever is open, but only on its own screen.
        assert_eq!(answer(Some((&home, 1)), &start, 1, true), Answer::Close);
        assert_eq!(answer(Some((&home, 1)), &start, 2, true), Answer::Move);
        assert_eq!(answer(Some((&start, 1)), &clips, 1, false), Answer::Open);
        assert_eq!(answer(Some((&clips, 1)), &clips, 2, false), Answer::Move);
    }

    #[test]
    fn switcher_ignores_still_cursor_until_it_moves() {
        let mut origin = Some((500, 300));
        assert!(!pointer_moved(&mut origin, (500, 300)));
        assert!(!pointer_moved(&mut origin, (504, 297)));
        assert_eq!(origin, Some((500, 300)));
        assert!(pointer_moved(&mut origin, (505, 300)));
        assert_eq!(origin, None);
        assert!(pointer_moved(&mut origin, (500, 300)));
    }
}
