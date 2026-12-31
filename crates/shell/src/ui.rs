//! The controls. A view is a function that draws itself and says what can be clicked;
//! anything that has to move is declared here and carried out by the compositor.
use crate::state::*;
use smooth_compose::{Align, Bitmap, Painter, TextStyle};
use smooth_core::color::{Color, Palette};
use smooth_core::config::Design;
use smooth_core::{rect, Rect};
use std::rc::Rc;

pub mod g {
    //! Glyphs of Segoe Fluent Icons.
    pub const SETTINGS: char = '\u{E713}';
    pub const MOUSE: char = '\u{E962}';
    pub const STAR: char = '\u{E734}';
    pub const STARRED: char = '\u{E735}';
    /// An open letter: it has been read.
    pub const OPENED: char = '\u{E8C3}';
    pub const LIST: char = '\u{E8CB}';
    pub const SEARCH: char = '\u{E721}';
    pub const REFRESH: char = '\u{E72C}';
    pub const WIFI: [char; 5] = ['\u{EB5E}', '\u{E872}', '\u{E873}', '\u{E874}', '\u{E701}'];
    pub const ETHERNET: char = '\u{E839}';
    pub const OFFLINE: char = '\u{F384}';
    pub const BLUETOOTH: char = '\u{E702}';
    pub const VOLUME: [char; 4] = ['\u{E992}', '\u{E993}', '\u{E994}', '\u{E995}'];
    pub const MUTE: char = '\u{E74F}';
    pub const POWER: char = '\u{E7E8}';
    pub const LOCK: char = '\u{E72E}';
    pub const MOON: char = '\u{E708}';
    pub const RESTART: char = '\u{E777}';
    pub const SIGN_OUT: char = '\u{F3B1}';
    pub const PLAY: char = '\u{F5B0}';
    pub const PAUSE: char = '\u{F8AE}';
    pub const NEXT: char = '\u{F8AD}';
    pub const PREV: char = '\u{F8AC}';
    pub const BELL: char = '\u{EA8F}';
    pub const CALENDAR: char = '\u{E787}';
    pub const ADD: char = '\u{E710}';
    pub const DOWNLOAD: char = '\u{E896}';
    pub const DELETE: char = '\u{E74D}';
    pub const PIN: char = '\u{E718}';
    pub const UNPIN: char = '\u{E77A}';
    pub const CLOSE: char = '\u{E711}';
    pub const CHECK: char = '\u{E73E}';
    pub const RIGHT: char = '\u{E76C}';
    pub const LEFT: char = '\u{E76B}';
    pub const DOWN: char = '\u{E70D}';
    pub const UP: char = '\u{E70E}';
    pub const BACK: char = '\u{E72B}';
    pub const FOLDER: char = '\u{E8B7}';
    pub const FILE: char = '\u{E8A5}';
    pub const GLOBE: char = '\u{E774}';
    pub const CALC: char = '\u{E8EF}';
    pub const COPY: char = '\u{E8C8}';
    pub const PASTE: char = '\u{E77F}';
    pub const CAMERA: char = '\u{E722}';
    pub const MIC: char = '\u{E720}';
    pub const SUN: char = '\u{E706}';
    pub const NIGHT: char = '\u{F08C}';
    pub const TIMER: char = '\u{E916}';
    pub const CLOCK: char = '\u{E823}';
    pub const CPU: char = '\u{E950}';
    pub const MEMORY: char = '\u{EEA0}';
    pub const DISK: char = '\u{EDA2}';
    pub const NETWORK: char = '\u{E968}';
    pub const STORY: char = '\u{E81C}';
    pub const HANG_UP: char = '\u{E778}';
    pub const HEADPHONES: char = '\u{E7F6}';
    pub const SPEAKER: char = '\u{E7F5}';
    pub const KEYBOARD: char = '\u{E765}';
    pub const PERSON: char = '\u{E77B}';
    pub const BRUSH: char = '\u{E771}';
    pub const APPS: char = '\u{E71D}';
    pub const INFO: char = '\u{E946}';
    pub const LINK: char = '\u{E71B}';
    pub const MAIL: char = '\u{E715}';
    pub const REPLY: char = '\u{E8CA}';
    pub const PHONE: char = '\u{E8EA}';
    pub const CALL: char = '\u{E717}';
    pub const CHAT: char = '\u{E8BD}';
    pub const ERASE: char = '\u{E750}';
    pub const ARCHIVE: char = '\u{E7B8}';
    pub const SHIELD: char = '\u{EA18}';
    pub const PICTURE: char = '\u{E8B9}';
    pub const TEXT: char = '\u{E8D2}';
    pub const MORE: char = '\u{E712}';
    pub const LEAF: char = '\u{EC0A}';
    pub const SPEED: char = '\u{EC4A}';
    pub const CODE: char = '\u{E943}';
    pub const HOME: char = '\u{E80F}';
    pub const HIDE: char = '\u{ED1A}';
    pub const WINDOW: char = '\u{E8A7}';
    pub const FOCUS: char = '\u{F272}';
    pub const TODO: char = '\u{E9D5}';
    pub const STASH: char = '\u{F0E3}';
    pub const BOLT: char = '\u{E945}';
    pub const SCREEN: char = '\u{E7F4}';
    pub const PLACE: char = '\u{E707}';
    pub const CAST: char = '\u{EC15}';
    pub const PICKER: char = '\u{EF3C}';
    pub const ACCESS: char = '\u{E776}';
    pub const GROW: char = '\u{E740}';
    pub const SHRINK: char = '\u{E73F}';
    pub const EDIT: char = '\u{E70F}';
    pub const KEY: char = '\u{E8D7}';
    pub const STOP: char = '\u{E71A}';
    pub const TASKS: char = '\u{E7C4}';
    pub const HOTSPOT: char = '\u{E704}';
    pub const VPN: char = '\u{E705}';
    pub const PLANE: char = '\u{E709}';
    pub const BATTERY: [char; 11] = ['\u{E850}', '\u{E851}', '\u{E852}', '\u{E853}', '\u{E854}', '\u{E855}', '\u{E856}', '\u{E857}', '\u{E858}', '\u{E859}', '\u{E83F}'];
    pub const CHARGING: [char; 11] = ['\u{E85A}', '\u{E85B}', '\u{E85C}', '\u{E85D}', '\u{E85E}', '\u{E85F}', '\u{E860}', '\u{E861}', '\u{E862}', '\u{E83E}', '\u{EA93}'];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Button,
    Toggle(bool),
    Radio(bool),
    Slider,
    Field,
}

#[derive(Clone)]
pub struct Spot {
    pub r: Rect,
    pub act: Act,
    /// Right click.
    pub alt: Act,
    /// For screen readers.
    pub label: String,
    /// What it shows at the moment, also for them; may change while the button is held.
    pub detail: String,
    pub role: Role,
    /// Corner radius of the hover highlight; `None`: no highlight.
    pub glow: Option<f32>,
    /// Where the highlight goes when that is not all of `r`.
    pub lit: Option<Rect>,
    /// A slider's value.
    pub value: f32,
    /// Shown in a bubble while hovering.
    pub tip: Option<String>,
    /// Can be dragged along the bar.
    pub drag: Option<String>,
    /// Something of the stash that can be dragged into other programs.
    pub take: Option<u64>,
    /// An app that can be dragged into a folder.
    pub tile: Option<String>,
    /// The sprite that gives way when this is pressed.
    pub pic: Option<String>,
}

/// A picture that keeps its identity between redraws, so it can glide to its new place.
#[derive(Clone)]
pub struct Sprite {
    pub key: String,
    pub r: Rect,
    pub draw: Drawn,
    /// On its corner.
    pub badge: Option<Badge>,
    /// Grows when the pointer comes near.
    pub magnify: bool,
}
/// What an app wants to say on its icon.
#[derive(Clone)]
pub enum Badge {
    /// Painted by the program.
    Picture(Rc<Bitmap>),
    /// To be painted by us; empty for a plain dot.
    Number(String),
}
impl PartialEq for Badge {
    fn eq(&self, o: &Self) -> bool {
        match (self, o) {
            (Badge::Picture(a), Badge::Picture(b)) => Rc::ptr_eq(a, b),
            (Badge::Number(a), Badge::Number(b)) => a == b,
            _ => false,
        }
    }
}
impl Badge {
    /// Where it goes on an icon: over the upper right corner and a little beyond, large enough to read a number, small
    /// enough to leave the icon recognisable.
    pub fn place(&self, icon: Rect) -> Rect {
        let n = (icon.w * 0.62).round();
        let (w, h) = match self {
            Badge::Number(t) if t.is_empty() => (n * 0.65, n * 0.65),
            Badge::Number(t) => (n * [1.0, 1.0, 1.25, 1.6][t.len().min(3)], n),
            Badge::Picture(_) => (n, n),
        };
        rect((icon.right() + icon.w * 0.2 - w).round(), (icon.y - icon.w * 0.16).round(), w.round(), h.round())
    }
    pub fn draw(&self, p: &Painter, r: Rect) {
        match self {
            Badge::Picture(b) => p.image_fit(b, r, 1.0),
            Badge::Number(t) => {
                p.fill(r, r.h / 2.0, BADGE);
                p.text(t, r, Ui::style(r.h * 0.68, 700, Color::WHITE, Align::Center));
            }
        }
    }
}
/// The red that programs use for theirs, dark enough for white letters.
const BADGE: Color = smooth_core::color::rgb(0xd92d3a);

#[derive(Clone)]
pub enum Drawn {
    Icon(Rc<Bitmap>, f32),
    /// Name to take a letter from while there is no icon.
    Letter(String),
    Dot(Color),
    /// A thin upright line in the middle of its place.
    Rule(Color),
    /// The mark of Start.
    Mark,
    /// A folder with the first of what is in it, and how round it is.
    Folder(Vec<Rc<Bitmap>>, f32),
    /// A letter in a round of its own.
    Bubble(char),
    /// One of the symbols, as large as the icons next to it.
    Sign(char, Color),
    /// A ring that runs out: how much of it is left, its colour, and that of the rest.
    Fuse(f32, Color, Color),
}
impl PartialEq for Drawn {
    fn eq(&self, o: &Self) -> bool {
        match (self, o) {
            (Drawn::Icon(a, x), Drawn::Icon(b, y)) => Rc::ptr_eq(a, b) && x == y,
            (Drawn::Letter(a), Drawn::Letter(b)) => a == b,
            (Drawn::Dot(a), Drawn::Dot(b)) => a == b,
            (Drawn::Rule(a), Drawn::Rule(b)) => a == b,
            (Drawn::Sign(a, x), Drawn::Sign(b, y)) => a == b && x == y,
            (Drawn::Fuse(a, b, c), Drawn::Fuse(x, y, z)) => a == x && b == y && c == z,
            (Drawn::Mark, Drawn::Mark) => true,
            (Drawn::Folder(a, x), Drawn::Folder(b, y)) => x == y && a.len() == b.len() && a.iter().zip(b).all(|(a, b)| Rc::ptr_eq(a, b)),
            (Drawn::Bubble(a), Drawn::Bubble(b)) => a == b,
            _ => false,
        }
    }
}

/// Everything a view declares besides what it paints.
#[derive(Default, Clone)]
pub struct Out {
    pub spots: Vec<Spot>,
    /// Where the scrolled part goes and how tall it is.
    pub body: Option<(Rect, f32)>,
    pub caret: Option<Rect>,
    /// The sprite that is chosen: it hops when it becomes that.
    pub chosen: Option<String>,
    /// The selection frame; it glides between places.
    pub ring: Option<(Rect, f32)>,
    pub sprites: Vec<Sprite>,
    pub wave: Option<(Rect, Color)>,
    /// The weather, moving. It lies below everything else.
    pub sky: Option<smooth_compose::sky::Card>,
    /// The same for a call: how loud you are, and everybody else.
    pub talk: [Option<(Rect, Color)>; 2],
    pub thumbs: Vec<(isize, Rect)>,
    /// Text too long for its place: it scrolls by.
    pub marquee: Option<(Rect, String, TextStyle)>,
    /// Text fields: where the text starts, how wide it is, its size.
    pub edits: Vec<(Field, Rect, f32)>,
}

impl Out {
    /// All of it stands somewhere else.
    pub fn shift(&mut self, x: f32, y: f32) {
        let go = |r: &mut Rect| *r = r.offset(x, y);
        for s in &mut self.spots {
            go(&mut s.r);
            s.lit.as_mut().map_or((), go);
        }
        self.body.as_mut().map_or((), |b| go(&mut b.0));
        self.caret.as_mut().map_or((), go);
        self.ring.as_mut().map_or((), |r| go(&mut r.0));
        self.sprites.iter_mut().for_each(|s| go(&mut s.r));
        self.wave.as_mut().map_or((), |w| go(&mut w.0));
        self.talk.iter_mut().flatten().for_each(|w| go(&mut w.0));
        self.thumbs.iter_mut().for_each(|t| go(&mut t.1));
        self.marquee.as_mut().map_or((), |m| go(&mut m.0));
        if let Some(s) = &mut self.sky {
            go(&mut s.r);
            go(&mut s.icon);
            s.words.iter_mut().for_each(|w| go(&mut w.at));
            if let Some(t) = &mut s.tab {
                go(&mut t.0);
            }
        }
        self.edits.iter_mut().for_each(|e| go(&mut e.1));
    }
}

pub struct Ui<'a, 'p> {
    pub p: &'a mut Painter<'p>,
    pub st: &'a State,
    pub c: Palette,
    pub out: Out,
    pub ctx: Ctx,
    pub d: Design,
    /// How round corners are, as a part of what the style does.
    pub k: f32,
    /// With lines around everything.
    pub lines: bool,
}

/// How the text of a field with more than one line lies.
pub struct Paper {
    pub lines: Vec<(usize, usize)>,
    /// The line with the caret, and the first one that can be seen.
    pub line: usize,
    pub first: usize,
    /// How many can be, and how high each is.
    pub fit: usize,
    pub h: f32,
    caret: usize,
}
fn line_height(size: f32) -> f32 {
    (size * 1.45).round()
}
impl Paper {
    pub fn new(sh: &smooth_compose::painter::Shared, text: &str, caret: usize, a: Rect, size: f32) -> Paper {
        let lines = smooth_core::edit::wrap(text, a.w, |s| sh.measure(s, size, 400, None).0);
        let line = smooth_core::edit::line_of(&lines, caret);
        let h = line_height(size);
        let fit = ((a.h / h).floor() as usize).max(1);
        Paper { line, first: (line + 1).saturating_sub(fit), fit, h, lines, caret }
    }
}

/// What depends on the screen the view is on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ctx {
    /// How many app buttons fit in the bar.
    pub apps: usize,
    pub monitor: isize,
    pub w: f32,
    pub h: f32,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Primary,
    Normal,
    Quiet,
}

impl<'a, 'p> Ui<'a, 'p> {
    pub fn new(p: &'a mut Painter<'p>, st: &'a State, ctx: Ctx) -> Self {
        Ui { p, st, c: st.pal, out: Out::default(), ctx, d: st.cfg.look.design, k: st.cfg.look.colors.round, lines: st.cfg.look.colors.outline() }
    }
    /// With the look that this panel has.
    pub fn of(p: &'a mut Painter<'p>, st: &'a State, ctx: Ctx, w: &What) -> Self {
        Ui { p, st, c: st.paint(w), out: Out::default(), ctx, d: st.design(w), k: st.colors(w).round, lines: st.colors(w).outline() }
    }
    /// Corners of cards and buttons.
    pub fn round(&self) -> f32 {
        self.d.round() * self.k
    }
    pub fn style(size: f32, weight: u16, color: Color, align: Align) -> TextStyle {
        TextStyle { size, weight, align, color, wrap: false }
    }
    pub fn text(&self, s: &str, r: Rect, size: f32, weight: u16, color: Color) {
        self.p.text(s, r, Self::style(size, weight, color, Align::Left));
    }
    pub fn center(&self, s: &str, r: Rect, size: f32, weight: u16, color: Color) {
        self.p.text(s, r, Self::style(size, weight, color, Align::Center));
    }
    pub fn right(&self, s: &str, r: Rect, size: f32, weight: u16, color: Color) {
        self.p.text(s, r, Self::style(size, weight, color, Align::Right));
    }
    /// Wrapped text. Returns its height.
    pub fn para(&self, s: &str, r: Rect, size: f32, color: Color) -> f32 {
        let h = self.p.shared().measure(s, size, 400, Some(r.w)).1;
        self.p.text(s, rect(r.x, r.y, r.w, h.min(r.h) + 1.0), TextStyle { size, weight: 400, align: Align::Left, color, wrap: true });
        h
    }
    pub fn card(&self, r: Rect) {
        self.plate(r, self.round(), self.c.card);
    }
    /// A surface for something. A list has none, only a line below.
    pub fn plate(&self, r: Rect, radius: f32, col: Color) {
        let q = radius.min(r.h / 2.0).min(r.w / 2.0);
        if self.d == Design::List && col.a < 0.2 {
            self.p.fill(rect(r.x, r.bottom() - 0.5, r.w, 1.0), 0.0, self.c.line);
            return;
        }
        self.p.fill(r, q, col);
        if self.lines {
            self.p.stroke(r.inset(0.5, 0.5), q, 1.0, self.c.line);
        }
    }
    /// Corners of something small: a button, a field, a chip.
    pub fn small_round(&self, h: f32) -> f32 {
        let q = match self.d {
            Design::Bubble => 40.0,
            Design::Mosaic => 0.0,
            Design::Equalizer | Design::List => 7.0,
            // A third of its height: small things have small corners, and nothing looks like a pill unless the style is like that.
            _ => (h * 0.32).min(14.0),
        };
        (q * if self.k > 0.0 { self.k.max(0.4) } else { 0.0 }).min(h / 2.0)
    }
    /// What stands on something that is as bright as the text.
    pub fn on_text(&self) -> Color {
        self.c.solid.alpha(1.0)
    }
    /// How far from the side something on a card of this height begins: never less than `least`, and further in the
    /// rounder the card is.
    pub fn side(&self, h: f32, least: f32) -> f32 {
        least.max((self.round().min(h / 2.0) * 0.62).round())
    }
    /// Corners of what is highlighted: as round as the view says, unless the style is not round at all.
    pub fn lit_round(&self, q: f32) -> f32 {
        // The less round somebody wants it, the less round this is, too.
        let k = self.k.clamp(0.0, 1.0);
        match self.d {
            Design::Mosaic => 0.0,
            Design::Equalizer | Design::List => q.min(9.0) * k,
            _ => q * k,
        }
    }
    /// Make an area clickable.
    pub fn spot(&mut self, r: Rect, label: &str, glow: f32, act: Act) -> &mut Spot {
        let glow = self.lit_round(glow);
        self.out.spots.push(Spot {
            r,
            act,
            alt: Act::None,
            label: label.into(),
            detail: String::new(),
            role: Role::Button,
            glow: Some(glow),
            lit: None,
            value: 0.0,
            tip: None,
            drag: None,
            take: None,
            tile: None,
            pic: None,
        });
        self.out.spots.last_mut().unwrap()
    }
    pub fn icon_button(&mut self, r: Rect, glyph: char, label: &str, act: Act) -> &mut Spot {
        self.p.icon(glyph, r, 15.0, self.c.dim);
        self.spot(r, label, r.h / 2.0, act)
    }
    pub fn button(&mut self, r: Rect, glyph: Option<char>, label: &str, kind: Kind, act: Act) -> &mut Spot {
        let (bg, fg) = match kind {
            Kind::Primary => (self.c.accent, self.c.on_accent),
            Kind::Normal => (self.c.track, self.c.text),
            Kind::Quiet => (Color::BLACK.alpha(0.0), self.c.dim),
        };
        let q = self.small_round(r.h);
        if (self.d == Design::List || self.lines) && kind == Kind::Normal {
            self.p.stroke(r.inset(0.5, 0.5), q, 1.0, self.c.text.alpha(0.2));
        } else {
            self.p.fill(r, q, bg);
        }
        match glyph {
            Some(gl) if label.is_empty() => self.p.icon(gl, r, 14.0, fg),
            Some(gl) => {
                let w = self.p.measure(label, 13.0, 600) + 22.0;
                let mut row = r.center(w.min(r.w - 12.0), r.h);
                self.p.icon(gl, row.cut_left(16.0), 14.0, fg);
                row.cut_left(6.0);
                self.text(label, row, 13.0, 600, fg);
            }
            None => self.center(label, r.inset(8.0, 0.0), 13.0, 600, fg),
        }
        self.spot(r, label, q, act)
    }
    /// The whole row is interactive. Padding positions only the switch itself.
    pub fn toggle(&mut self, r: Rect, pad: f32, radius: f32, on: bool, label: &str, act: Act) {
        self.draw_toggle(r, pad, on);
        self.spot(r, label, radius, act).role = Role::Toggle(on);
    }
    fn draw_toggle(&self, r: Rect, pad: f32, on: bool) {
        let t = rect(r.right() - pad - 42.0, r.cy() - 12.0, 42.0, 24.0);
        let (c, k) = (self.c, if on { 1.0 } else { 0.0 });
        let knob = if on { c.on_accent } else { c.dim };
        match self.d {
            Design::Mosaic => {
                self.p.fill(t, 0.0, if on { c.accent } else { c.track });
                self.p.fill(rect(t.x + 4.0 + 18.0 * k, t.y + 4.0, 16.0, 16.0), 0.0, knob);
            }
            Design::Equalizer => {
                self.p.fill(t, 6.0, if on { c.accent } else { c.track });
                self.p.fill(rect(t.x + 5.0 + 20.0 * k, t.y + 5.0, 12.0, 14.0), 3.0, knob);
            }
            Design::List => {
                let t = t.inset(1.0, 2.0);
                self.p.stroke(t, 10.0, 1.6, if on { c.accent } else { c.faint });
                self.p.circle(t.x + 10.0 + (t.w - 20.0) * k, t.cy(), 5.5, if on { c.accent } else { c.faint });
            }
            Design::Compact => {
                let t = rect(t.right() - 34.0, t.y + 3.0, 34.0, 18.0);
                self.p.fill(t, 9.0, if on { c.accent } else { c.track });
                self.p.circle(t.x + 9.0 + (t.w - 18.0) * k, t.cy(), 6.0, knob);
            }
            _ => {
                self.p.fill(t, 12.0, if on { c.accent } else { c.track });
                self.p.circle(t.x + 12.0 + (t.w - 24.0) * k, t.cy(), 8.5, knob);
            }
        }
        if self.lines && !on && self.d != Design::List {
            self.p.stroke(t.inset(0.5, 0.5), if self.d == Design::Mosaic { 0.0 } else { 12.0 }, 1.0, c.line);
        }
    }
    /// A slider, with an icon where there is room for one.
    pub fn slider(&mut self, r: Rect, value: f32, glyph: Option<char>, label: &str, slide: Slide) {
        let v = value.clamp(0.0, 1.0);
        match self.d {
            Design::Equalizer | Design::List | Design::Gauges | Design::Compact => return self.fine_slider(r, v, glyph, label, slide),
            _ => {}
        }
        let c = self.c;
        let q = match self.d {
            Design::Bubble => r.h / 2.0,
            Design::Mosaic => 0.0,
            Design::Poster => 6.0,
            _ => (r.h / 2.0).min(if r.h > 34.0 { 13.0 } else { 9.0 }),
        };
        self.p.fill(r, q, c.track);
        let (fill, ink) = if self.d == Design::Classic { (c.text, self.on_text()) } else { (c.accent, c.on_accent) };
        // The icon stands on the full part, so there is always some of it.
        let least = if glyph.is_some() || self.d == Design::Bubble { r.h } else { 0.0 };
        let w = least + (r.w - least) * v;
        if w > 0.5 {
            let part = rect(r.x, r.y, w, r.h);
            if matches!(self.d, Design::Mosaic | Design::Poster) {
                // It ends in a straight edge.
                self.p.clip(part);
                self.p.fill(r, q, fill);
                self.p.unclip();
            } else {
                self.p.fill(part, q, fill);
            }
        }
        if self.lines {
            self.p.stroke(r.inset(0.5, 0.5), q, 1.0, c.line);
        }
        if let Some(gl) = glyph {
            self.p.icon(gl, rect(r.x, r.y, r.h, r.h), (r.h * 0.44).min(17.0), ink);
            if r.w > 150.0 {
                let full = w > r.w - 44.0;
                let bold = self.d == Design::Poster;
                self.right(&format!("{:.0}", v * 100.0), rect(r.right() - 60.0, r.y, 47.0, r.h), if bold { 17.0 } else { 13.0 }, if bold { 700 } else { 600 }, if full { ink } else { c.text });
            }
        }
        self.slides(r, q, v, label, slide);
    }
    fn slides(&mut self, r: Rect, q: f32, v: f32, label: &str, slide: Slide) {
        let s = self.spot(r, label, q, Act::Slide(slide));
        s.role = Role::Slider;
        s.glow = None;
        s.value = v;
    }
    /// The slim ones: a row of notches, a line with a knob, a line with a ring, or only a line.
    fn fine_slider(&mut self, r: Rect, v: f32, glyph: Option<char>, label: &str, slide: Slide) {
        let mut a = r;
        let c = self.c;
        if let Some(gl) = glyph {
            if matches!(self.d, Design::Equalizer | Design::Gauges) {
                self.plate(r, self.round(), c.card);
            }
            self.p.icon(gl, a.cut_left(r.h.min(38.0)), 16.0, c.text);
            if self.d == Design::Compact {
                a.cut_right(4.0);
            } else {
                let n = a.cut_right(44.0);
                self.right(&format!("{:.0}", v * 100.0), rect(n.x, n.y, n.w - 13.0, n.h), 13.0, 600, c.text);
            }
        }
        let h = a.h.min(26.0);
        let a = rect(a.x, a.cy() - h / 2.0, a.w, h);
        let line = |p: &Painter, h: f32| {
            p.fill(rect(a.x, a.cy() - h / 2.0, a.w, h), h / 2.0, c.track);
            p.fill(rect(a.x, a.cy() - h / 2.0, (a.w * v).max(h), h), h / 2.0, c.accent);
        };
        match self.d {
            Design::Equalizer => {
                let n = (a.w / 7.0).floor().max(2.0);
                for i in 0..n as usize {
                    let on = (i as f32 + 0.5) / n < v || i == 0 && v > 0.0;
                    self.p.fill(rect(a.x + a.w * i as f32 / n, a.cy() - 9.0, 3.6, 18.0), 1.8, if on { c.accent } else { c.track });
                }
            }
            Design::Gauges => {
                line(self.p, 6.0);
                let x = a.x + 9.0 + (a.w - 18.0) * v;
                self.p.circle(x, a.cy(), 10.5, self.on_text());
                self.p.ring(x, a.cy(), 7.5, 4.0, 1.0, c.accent, c.accent);
            }
            Design::Compact => line(self.p, 8.0),
            _ => {
                line(self.p, 2.0);
                self.p.circle(a.x + 6.0 + (a.w - 12.0) * v, a.cy(), 6.0, c.accent);
            }
        }
        self.slides(a, 8.0, v, label, slide);
    }
    /// A tall one, filled from the bottom in steps.
    pub fn tall_slider(&mut self, r: Rect, v: f32, glyph: char, label: &str, slide: Slide) {
        let v = v.clamp(0.0, 1.0);
        if self.d != Design::Equalizer {
            return self.column(r, v, glyph, label, slide);
        }
        self.plate(r, self.round(), self.c.card);
        let a = r.inset(9.0, 9.0);
        let n = (a.h / 11.0).floor();
        for i in 0..n as usize {
            let on = (i as f32 + 0.5) / n < v || i == 0 && v > 0.0;
            let y = a.bottom() - a.h * (i + 1) as f32 / n;
            self.p.fill(rect(a.x, y + 2.0, a.w, a.h / n - 4.0), 3.0, if on { self.c.accent } else { self.c.track });
        }
        let chip = rect(r.cx() - 19.0, r.bottom() - 51.0, 38.0, 38.0);
        self.p.fill(chip, 10.0, self.on_text().alpha(0.82));
        self.p.icon(glyph, chip, 16.0, self.c.text);
        let top = rect(r.cx() - 21.0, r.y + 13.0, 42.0, 24.0);
        self.p.fill(top, 8.0, self.on_text().alpha(0.82));
        self.center(&format!("{:.0}", v * 100.0), top, 13.0, 600, self.c.text);
        let s = self.spot(r, label, self.round(), Act::Slide(slide));
        s.role = Role::Slider;
        s.glow = None;
        s.value = v;
    }
    /// A column that fills from below. The number is at its head and what it is for at its foot.
    fn column(&mut self, r: Rect, v: f32, glyph: char, label: &str, slide: Slide) {
        let c = self.c;
        let q = if self.d == Design::Bubble { r.w / 2.0 } else { self.lit_round(24.0) };
        // The same colours as those of the sliders that lie down.
        let (fill, ink) = if self.d == Design::Classic { (c.text, self.on_text()) } else { (c.accent, c.on_accent) };
        self.p.fill(r, q, c.track);
        // The symbol stands on the full part, so there is always some of it.
        let least = r.w.min(56.0);
        let h = least + (r.h - least) * v;
        self.p.clip(rect(r.x, r.bottom() - h, r.w, h));
        self.p.fill(r, q, fill);
        self.p.unclip();
        if self.lines {
            self.p.stroke(r.inset(0.5, 0.5), q, 1.0, c.line);
        }
        self.p.icon(glyph, rect(r.x, r.bottom() - least, r.w, least), 19.0, ink);
        let head = rect(r.x, r.y + 13.0, r.w, 22.0);
        self.center(&format!("{:.0}", v * 100.0), head, 15.0, if self.d == Design::Poster { 700 } else { 600 }, if h > r.h - 28.0 { ink } else { c.text });
        let s = self.spot(r, label, q, Act::Slide(slide));
        s.role = Role::Slider;
        s.glow = None;
        s.value = v;
    }
    /// A round one, turned from the lower left to the lower right.
    pub fn dial(&mut self, r: Rect, v: f32, glyph: char, label: &str, col: Color, slide: Option<Slide>) {
        let v = v.clamp(0.0, 1.0);
        let (x, y, q) = (r.cx(), r.cy(), r.w.min(r.h) / 2.0 - 5.0);
        self.p.arc(x, y, q, 7.0, 0.625, 1.375, self.c.track);
        self.p.arc(x, y, q, 7.0, 0.625, 0.625 + 0.75 * v.max(0.003), col);
        self.center(&format!("{:.0}", v * 100.0), rect(r.x, y - 17.0, r.w, 28.0), 23.0, 600, self.c.text);
        self.p.icon(glyph, rect(x - 10.0, y + 13.0, 20.0, 20.0), 14.0, self.c.dim);
        if let Some(slide) = slide {
            let s = self.spot(rect(x - q - 5.0, y - q - 5.0, 2.0 * q + 10.0, 2.0 * q + 10.0), label, q, Act::Slide(slide));
            s.role = Role::Slider;
            s.glow = None;
            s.value = v;
        }
    }
    pub fn segments(&mut self, r: Rect, items: &[(String, bool, Act)]) {
        let c = self.c;
        let (list, full) = (self.d == Design::List, matches!(self.d, Design::Poster | Design::Mosaic));
        // As round as buttons and fields, and what is chosen as much less as it lies further in.
        let q = self.small_round(r.h);
        if list {
            self.p.fill(rect(r.x, r.bottom() - 1.0, r.w, 1.0), 0.0, c.line);
        } else {
            self.plate(r, q, c.well);
        }
        let gap = if self.d == Design::Mosaic { 0.0 } else { 3.0 };
        let cells = r.inset(gap, gap).columns(items.len(), gap);
        for ((label, on, act), cell) in items.iter().zip(cells) {
            let q = (q - gap).max(0.0);
            if *on && list {
                self.p.fill(rect(cell.x + 6.0, r.bottom() - 2.0, cell.w - 12.0, 2.0), 1.0, c.accent);
            } else if *on {
                self.p.fill(cell, q, if full { c.accent } else { c.raised });
            }
            let ink = if *on && full { c.on_accent } else if *on { c.text } else { c.dim };
            self.center(label, cell.inset(4.0, 0.0), 12.5, if *on { 600 } else { 400 }, ink);
            let s = self.spot(cell, label, q, act.clone());
            (s.role, s.glow) = (Role::Radio(*on), Some(q));
        }
    }
    pub fn field(&mut self, r: Rect, f: Field, placeholder: &str, glyph: Option<char>, size: f32) {
        let on = self.st.field == Some(f);
        let q = self.small_round(r.h);
        self.plate(r, q, if on { self.c.raised } else { self.c.well });
        let mut a = r.inset(14.0, 0.0);
        if let Some(gl) = glyph {
            self.p.icon(gl, a.cut_left(18.0), 15.0, self.c.dim);
            a.cut_left(8.0);
        }
        let s = self.spot(r, placeholder, q, Act::Field(f));
        s.role = Role::Field;
        s.glow = None;
        self.edit(a, f, placeholder, size);
    }
    /// The text of a field, its selection, inline IME composition and caret.
    pub fn edit(&mut self, a: Rect, f: Field, placeholder: &str, size: f32) {
        let empty = Default::default();
        let t = self.st.drafts.get(&f).unwrap_or(&empty);
        let on = self.st.field == Some(f);
        let secret = f.secret();
        let mask = |s: String| if secret { "•".repeat(s.chars().count()) } else { s };
        let shown = mask(if on { t.display_text() } else { t.text.clone() });
        if shown.is_empty() {
            self.text(placeholder, a, size, 400, self.c.faint);
        }
        let x = |at: usize| {
            let prefix: String = shown.chars().take(at).collect();
            self.p.measure(&prefix, size, 400)
        };
        let caret = x(if on { t.display_caret() } else { t.caret });
        let preedit = on.then(|| t.preedit_range()).flatten().map(|(l, r)| (x(l), x(r)));
        let marked = if preedit.is_some() {
            None
        } else {
            let m = t.selection();
            (m.0 != m.1).then(|| (x(m.0), x(m.1)))
        };
        // Keep the caret in view.
        let shift = (caret - a.w + 4.0).max(0.0);
        self.out.edits.push((f, rect(a.x - shift, a.y, a.w + shift, a.h), size));
        self.p.clip(a.inset(-1.0, 0.0));
        if let Some((l, r)) = marked.filter(|_| on) {
            self.p.fill(rect(a.x + l - shift, a.cy() - size * 0.75, r - l, size * 1.5), 4.0, self.c.accent.alpha(0.35));
        }
        if !shown.is_empty() {
            self.text(&shown, rect(a.x - shift, a.y, a.w + shift + 1000.0, a.h), size, 400, self.c.text);
        }
        if let Some((l, r)) = preedit {
            let y = a.cy() + size * 0.65;
            self.p.fill(rect(a.x + l - shift, y, (r - l).max(2.0), 1.5), 0.75, self.c.accent.alpha(0.85));
        }
        self.p.unclip();
        if on {
            self.out.caret = Some(rect(a.x + caret - shift, a.cy() - size * 0.7, 1.6, size * 1.4));
        }
    }
    /// A field with more than one line. It scrolls by itself so that the caret can be seen.
    pub fn paper(&mut self, r: Rect, f: Field, placeholder: &str, size: f32) {
        let on = self.st.field == Some(f);
        let q = self.small_round(40.0);
        self.plate(r, q, if on { self.c.raised } else { self.c.well });
        let s = self.spot(r, placeholder, q, Act::Field(f));
        s.role = Role::Field;
        s.glow = None;
        let a = r.inset(13.0, 10.0);
        let empty = Default::default();
        let t = self.st.drafts.get(&f).unwrap_or(&empty);
        let shown = if on { t.display_text() } else { t.text.clone() };
        if shown.is_empty() {
            self.text(placeholder, rect(a.x, a.y, a.w, line_height(size)), size, 400, self.c.faint);
        }
        let sh = self.p.shared();
        let letters: Vec<char> = shown.chars().collect();
        let part = |from: usize, to: usize| letters[from.min(letters.len())..to.min(letters.len())].iter().collect::<String>();
        let p = Paper::new(&sh, &shown, if on { t.display_caret() } else { t.caret }, a, size);
        self.out.edits.push((f, a, size));
        let x = |from: usize, to: usize| if to > from { sh.measure(&(part(from, to) + "."), size, 400, None).0 - sh.measure(".", size, 400, None).0 } else { 0.0 };
        let marked = Some(t.selection()).filter(|m| on && m.0 != m.1 && t.preedit_range().is_none());
        let wet = if on { t.preedit_range() } else { None };
        self.p.clip(a.inset(-1.0, -1.0));
        for (i, l) in p.lines.iter().enumerate().skip(p.first).take(p.fit + 1) {
            let y = a.y + (i - p.first) as f32 * p.h;
            if let Some((m, n)) = marked.map(|m| (m.0.max(l.0), m.1.min(l.1))).filter(|m| m.0 < m.1) {
                self.p.fill(rect(a.x + x(l.0, m), y, x(m, n).max(3.0), p.h), 3.0, self.c.accent.alpha(0.35));
            }
            self.text(&part(l.0, l.1), rect(a.x, y, a.w + 40.0, p.h), size, 400, self.c.text);
            if let Some((m, n)) = wet.map(|m| (m.0.max(l.0), m.1.min(l.1))).filter(|m| m.0 < m.1) {
                self.p.fill(rect(a.x + x(l.0, m), y + p.h - 2.0, x(m, n), 1.5), 0.75, self.c.accent.alpha(0.85));
            }
        }
        self.p.unclip();
        if on {
            let at = p.lines[p.line];
            self.out.caret = Some(rect(a.x + x(at.0, p.caret.min(at.1)).min(a.w), a.y + (p.line - p.first) as f32 * p.h + 1.0, 1.6, p.h - 2.0));
        }
    }
    /// Draw an app or file picture, or its first letter until it arrives.
    pub fn picture(&self, i: &IconRef, r: Rect) {
        // Out of sight there is no need to load anything either.
        if !self.p.sees(r) {
            return;
        }
        match i {
            IconRef::Glyph(gl) => self.p.icon(*gl, r, r.h * 0.56, self.c.text),
            IconRef::App(k) | IconRef::File(k) => match self.st.icon(k) {
                Some(b) => self.p.image_fit(&b, r, 1.0),
                None => letter(self.p, &self.c, &self.st.app_name(k), r),
            },
        }
    }
    /// Who a notification is from: their picture with the app in the corner, or just the app.
    pub fn sender(&self, n: &smooth_platform::notify::Note, r: Rect) {
        let app = if n.aumid.is_empty() { IconRef::Glyph(g::BELL) } else { IconRef::App(self.st.sender(n)) };
        match n.face.as_ref().filter(|_| self.p.sees(r)).and_then(|f| Some((self.st.icon(&format!("{}{}", crate::icons::FACE, f.path))?, f.round))) {
            Some((b, round)) => {
                self.p.image(&b, r, if round { r.h / 2.0 } else { r.h * 0.26 }, 1.0);
                if !n.aumid.is_empty() {
                    let s = (r.h * 0.5).round();
                    self.picture(&app, rect(r.right() - s + 3.0, r.bottom() - s + 3.0, s, s));
                }
            }
            None => self.picture(&app, r),
        }
    }
    pub fn empty(&self, r: Rect, glyph: char, title: &str, sub: &str) {
        let a = r.center(r.w - 40.0, 78.0);
        self.p.icon(glyph, rect(a.x, a.y, a.w, 26.0), 22.0, self.c.faint);
        self.center(title, rect(a.x, a.y + 32.0, a.w, 20.0), 13.0, 600, self.c.dim);
        self.center(sub, rect(a.x, a.y + 52.0, a.w, 18.0), 12.0, 400, self.c.faint);
    }
}

pub fn letter(p: &Painter, c: &Palette, name: &str, r: Rect) {
    p.fill(r, r.h * 0.26, c.track);
    let l: String = name.chars().next().unwrap_or('?').to_uppercase().collect();
    p.text(&l, r, Ui::style(r.h * 0.5, 600, c.dim, Align::Center));
}

/// Where the four small pictures on a folder go.
pub fn folder_places(r: Rect) -> [Rect; 4] {
    let (edge, small) = (r.w * 0.115, r.w * 0.36);
    let step = r.w - 2.0 * edge - small;
    [0, 1, 2, 3].map(|k| rect(r.x + edge + (k % 2) as f32 * step, r.y + edge + (k / 2) as f32 * step, small, small))
}
pub fn draw_sprite(p: &Painter, c: &Palette, d: &Drawn, r: Rect) {
    match d {
        Drawn::Icon(b, o) => p.image_fit(b, r, *o),
        Drawn::Letter(n) => letter(p, c, n, r),
        Drawn::Dot(col) => p.fill(r, r.h / 2.0, *col),
        Drawn::Rule(col) => p.fill(r.center(1.6, r.h), 0.8, *col),
        Drawn::Fuse(v, col, rest) => p.ring(r.cx(), r.cy(), r.h / 2.0 - 2.0, 2.2, *v, *col, *rest),
        Drawn::Sign(glyph, col) => p.icon(*glyph, r, r.h * 0.74, *col),
        Drawn::Bubble(l) => {
            p.fill(r, r.h / 2.0, c.accent);
            p.text(&l.to_string(), r, Ui::style(24.0, 600, c.on_accent, Align::Center));
        }
        Drawn::Folder(all, q) => {
            p.fill(r, *q, c.solid.mix(c.text, 0.16));
            for (b, a) in all.iter().zip(folder_places(r)) {
                p.image_fit(b, a, 1.0);
            }
        }
        // Four drops around a point.
        Drawn::Mark => {
            let s = r.h * 0.74;
            gumdrop(p, r.center(s, s), c.accent);
        }
    }
}

/// The mark, colored in.
pub fn gumdrop(p: &Painter, r: Rect, col: Color) {
    let at = smooth_core::mark::gumdrop().into_iter().map(|(x, y)| (r.x + x * r.w, r.y + y * r.h)).collect();
    p.areas(&[at], col);
}
/// `1,5 GB` style, short.
pub fn bytes(n: u64) -> String {
    let n = n as f64;
    let (v, u) = match n {
        n if n >= 1e12 => (n / 1099511627776.0, "TB"),
        n if n >= 1e9 => (n / 1073741824.0, "GB"),
        n if n >= 1e6 => (n / 1048576.0, "MB"),
        _ => (n / 1024.0, "KB"),
    };
    let s = if v >= 100.0 || u == "KB" { format!("{v:.0}") } else { format!("{v:.1}") };
    format!("{} {}", if smooth_core::i18n::decimal_comma() { s.replace('.', ",") } else { s }, smooth_core::i18n::tr(u))
}
