//! One screen: its two windows, the islands and whatever is open above them.
use crate::clips::Flight;
use crate::layout;
use crate::state::*;
use crate::surface::{px, Cx, Place, Surface};
use crate::ui::{Ctx, Spot};
use crate::views;
use crate::win;
use smooth_compose::parts::{Frame, Lens};
use smooth_compose::play::{Away, Carrier, Held, Touch};
use smooth_compose::{Backdrop, Bitmap, Gfx, Glass, GlassStyle, Layer, Shape, Thumbs};
use smooth_core::config::{Arrange, Edge, Island};
use smooth_core::{rect, Rect};
use smooth_motion::{Motion, Spring};
use smooth_platform::taskbar::Strip;
use smooth_platform::util::Monitor;
use smooth_platform::wins::Landing;
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::*;

/// Something open on a screen.
#[derive(Clone, Debug, PartialEq)]
pub struct Panel {
    pub what: What,
    pub monitor: isize,
    /// What it belongs to: an island, a button, the point of a click.
    pub from: Rect,
    /// The island that it grows out of.
    pub owner: Option<Island>,
}

/// A window taken from the bar by its picture, on its way to another place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cargo {
    pub win: isize,
    /// The pointer, on the desktop, and where on the picture it holds it, in units of the interface.
    pub at: (i32, i32),
    pub grip: (f32, f32),
    /// The part of the desktop where letting go puts it back.
    pub home: Rect,
    /// Where it goes when it is let go now, if anywhere.
    pub to: Option<Landing>,
}

/// Which island a panel grows out of, if it does: the one that was pressed, or the one it belongs to.
pub fn grows_from(st: &State, p: &Panel) -> Option<Island> {
    p.owner.filter(|_| !st.cfg.bar.floats())
}

/// The island a panel belongs to when nobody has pressed one, as with a key.
pub fn panel_owner(w: &What) -> Option<Island> {
    match w {
        What::Home | What::Player | What::Music | What::Code | What::Clips | What::Shot | What::Update | What::Calc | What::Notes | What::Spaces => Some(Island::Pill),
        What::Start => Some(Island::Apps),
        What::Quick(_) | What::Weather | What::Map | What::Calendar => Some(Island::Status),
        // The apps that did not fit float above the ones that did.
        What::Widget(i) if *i != Island::Apps => Some(*i),
        _ => None,
    }
}
pub fn in_the_middle(w: &What) -> bool {
    matches!(w, What::Settings(_) | What::Welcome(_) | What::Switcher)
}

/// How much of the bar a screen shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Here,
    /// Only the pill, because it has something to say.
    Pill,
    /// Nothing of it, but there is a panel in the middle of the screen.
    Panel,
    /// Nothing at all, and the window is gone too.
    Gone,
}

/// What decides about that.
#[derive(Clone, Copy, Debug, Default)]
pub struct Scene {
    /// The bar is not wanted right now.
    pub away: bool,
    /// The pointer called it back.
    pub revealed: bool,
    /// Something belonging to the bar is open.
    pub used: bool,
    pub middle: bool,
    pub news: bool,
}
impl Side {
    pub fn of(s: Scene) -> Side {
        match s {
            _ if !s.away || s.revealed || s.used => Side::Here,
            _ if s.news => Side::Pill,
            _ if s.middle => Side::Panel,
            _ => Side::Gone,
        }
    }
    pub fn shows(self, i: Island) -> bool {
        match self {
            Side::Here => true,
            Side::Pill => i == Island::Pill,
            Side::Panel | Side::Gone => false,
        }
    }
}

#[derive(Default, Clone)]
pub struct Shown {
    pub panel: Option<Panel>,
    /// The settings, while something else is open next to them. They stay until somebody closes them.
    pub parked: Option<Panel>,
    pub menu: Option<Panel>,
    /// A notification at the corner of the screen.
    pub note: Option<Panel>,
    pub tip: Option<Panel>,
    /// The colour preview outlives hover and the bar itself.
    pub picker: Option<Panel>,
    /// The bubble that hangs on the pointer.
    pub held: Option<Carry>,
    pub cargo: Option<Cargo>,
    /// Where the user has put the settings: the screen, and the upper left corner.
    pub sheet_at: Option<(isize, f32, f32)>,
    /// They are being pulled larger or smaller, and follow the pointer without a spring.
    pub sizing: bool,
}

/// A part of the bar that is being dragged, with all that shares its bubble.
#[derive(Clone, Debug, PartialEq)]
pub struct Carry {
    pub who: Vec<Island>,
    /// Along its edge, and how far it is lifted off that.
    pub x: f32,
    pub off: f32,
    /// Where it was taken: 0 at its beginning, 1 at its end.
    pub grip: f32,
}

/// The layers of a screen, from the top.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    Menu,
    Note,
    Sheet,
    Pop,
    Bar(Island),
}

struct Plate {
    /// The first of those on it.
    of: Island,
    glass: Glass,
    carrier: Carrier,
    rect: Rect,
    /// How much higher it is while the pointer is over the apps.
    swell: f32,
}
impl Plate {
    fn shape(&self, st: &State, k: f32) -> Shape {
        plate_shape(st, self.of, self.rect, self.swell, k)
    }
}
fn plate_shape(st: &State, of: Island, r: Rect, by: f32, k: f32) -> Shape {
    let radius = views::radius(st, &What::Island(of), (r.w, r.h)) * k;
    let r = match st.cfg.bar.edge_of(of) {
        Edge::Bottom => rect(r.x, r.y - by, r.w, r.h + by),
        Edge::Top => rect(r.x, r.y, r.w, r.h + by),
        Edge::Left => rect(r.x, r.y, r.w + by, r.h),
        Edge::Right => rect(r.x - by, r.y, r.w + by, r.h),
    };
    Shape { rect: px(r, k), radius }
}

pub struct Overlay {
    pub m: Monitor,
    /// It has no bar and is only there because the settings were pulled over to it.
    pub guest: bool,
    pub scale: f32,
    pub ctx: Ctx,
    pub show: isize,
    pub input: isize,
    pub input_bounds: (i32, i32, i32, i32),
    gfx: Rc<Gfx>,
    _target: DesktopWindowTarget,
    /// The islands, and what opens above them.
    bars: ContainerVisual,
    panels: ContainerVisual,
    /// Below the bar: the settings, while something else is open. `low` says whether they are there.
    under: ContainerVisual,
    low: bool,
    /// The island that is a panel right now.
    pub grown: Option<Island>,
    touch: Touch,
    /// What happens around the pointer. Above everything else, and nothing in it can be clicked.
    pub fx: smooth_compose::fx::Fx,
    style: GlassStyle,
    wall: Option<Layer>,
    lens: Lens,
    thumbs: Thumbs,
    thumbs_at: Option<Instant>,
    /// A panel that has just opened: the point it comes out of, how long that takes, when it began, and how it grows.
    opened: Option<((f32, f32), Duration, Instant, (f32, Option<Spring>))>,
    /// How long pictures take to appear on glass that is already there.
    soft: Duration,
    /// What moves them in the switcher, and how long each waits for the ones before it.
    dance: Option<Spring>,
    turns: [Duration; 9],
    thumbs_for: Vec<(isize, Rect)>,
    /// What keeps windows off each edge with a part of the bar, the window it goes by, and further windows for that.
    strips: Vec<(Edge, isize, Strip)>,
    pegs: Vec<isize>,
    strip_at: Option<Instant>,
    pub bar: Vec<(Island, Surface)>,
    /// What takes each of them over the edge and back.
    carriers: Vec<(Island, Carrier)>,
    /// Glass that several of them share.
    plates: Vec<Plate>,
    pop: Option<Surface>,
    sheet: Option<Surface>,
    menu: Option<Surface>,
    tip: Option<Surface>,
    /// It slides in from the side.
    note: Option<(Surface, Carrier)>,
    /// The picture under the pointer, and the outline and the shade of the place the window goes to.
    cargo: Option<Surface>,
    target: Option<[Frame; 2]>,
    leaving: Vec<(Surface, Option<Carrier>)>,
    /// Drag previews fading out after a drop, and when to remove them.
    fading_drags: Vec<(ContainerVisual, Instant)>,
    /// Only one screenshot can own the pill. Fading clipboard drags are independent.
    shot_flight: Option<ContainerVisual>,
    /// What is being dragged out of the stash.
    held: Option<Held>,
    region: Vec<(i32, i32, i32, i32, i32)>,
    pub side: Side,
    /// The pill is out without the others, so it takes the middle of the screen.
    alone: bool,
    /// What was out of sight goes to its new place unseen.
    unseen: bool,
    /// Something is full screen here, and the edge belongs to it.
    kept_off: bool,
    hide_at: Option<Instant>,
}

impl Overlay {
    pub fn new(gfx: &Rc<Gfx>, st: &State, m: &Monitor) -> Result<Overlay> {
        let (show, input) = win::pair(m.x, m.y, m.w, m.h)?;
        Self::inside(gfx, st, m, show, input).inspect_err(|_| {
            win::destroy(input);
            win::destroy(show);
        })
    }
    fn inside(gfx: &Rc<Gfx>, st: &State, m: &Monitor, show: isize, input: isize) -> Result<Overlay> {
        let scale = m.scale * st.cfg.general.size.factor();
        gfx.shared.used_at(scale);
        let c = &gfx.compositor;
        // Not the topmost layer: live pictures of windows go above it.
        let target = unsafe { c.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(smooth_platform::util::hwnd(show), false)? };
        let root = c.CreateContainerVisual()?;
        target.SetRoot(&root)?;
        let (bars, panels, under) = (c.CreateContainerVisual()?, c.CreateContainerVisual()?, c.CreateContainerVisual()?);
        let glow = st.pal.accent;
        let touch = Touch::new(gfx, (620.0 * scale, 150.0 * scale), glow.alpha(0.55))?;
        root.Children()?.InsertAtTop(&touch.visual)?;
        root.Children()?.InsertAtTop(&under)?;
        root.Children()?.InsertAtTop(&bars)?;
        root.Children()?.InsertAtTop(&panels)?;
        let fx = smooth_compose::fx::Fx::new(gfx, scale)?;
        root.Children()?.InsertAtTop(&fx.visual)?;
        let o = Overlay {
            ctx: Ctx { apps: 0, monitor: m.id, w: m.w as f32 / scale, h: m.h as f32 / scale },
            m: m.clone(),
            guest: false,
            scale,
            show,
            input,
            input_bounds: (0, 0, 1, 1),
            gfx: gfx.clone(),
            _target: target,
            bars,
            panels,
            under,
            low: false,
            grown: None,
            touch,
            fx,
            style: GlassStyle::new(gfx, Backdrop::Solid, scale, Self::shadow(st))?,
            wall: None,
            lens: Lens::new(gfx)?,
            thumbs: Thumbs::new(show),
            thumbs_at: None,
            opened: None,
            soft: Duration::ZERO,
            dance: None,
            turns: [Duration::ZERO; 9],
            thumbs_for: vec![],
            strips: vec![],
            pegs: vec![],
            strip_at: None,
            bar: vec![],
            carriers: vec![],
            plates: vec![],
            pop: None,
            sheet: None,
            menu: None,
            tip: None,
            note: None,
            cargo: None,
            target: None,
            leaving: vec![],
            fading_drags: vec![],
            shot_flight: None,
            held: None,
            region: vec![],
            side: Side::Here,
            alone: false,
            unseen: false,
            kept_off: false,
            hide_at: None,
        };
        win::visible(show, true);
        win::visible(input, true);
        Ok(o)
    }
    fn shadow(st: &State) -> f32 {
        if st.pal.dark {
            1.0
        } else {
            0.55
        }
    }
    /// Pixels of the window as units of the interface.
    pub fn point(&self, x: i32, y: i32) -> (f32, f32) {
        (x as f32 / self.scale, y as f32 / self.scale)
    }
    /// Pixels of the desktop as units of the interface on this screen.
    pub fn desktop_point(&self, sx: i32, sy: i32) -> (f32, f32) {
        self.point(sx - self.m.x, sy - self.m.y)
    }

    /// Glass made of a blurred picture of the wallpaper; `None` for live blur or a plain colour.
    /// Only the colours, while somebody is still pulling at them.
    pub fn tone(&self, st: &State) -> Result<()> {
        for s in self.bar.iter().map(|b| &b.1).chain([&self.pop, &self.sheet, &self.menu, &self.tip].into_iter().flatten()) {
            s.glass.tone(&st.paint(&s.what))?;
        }
        self.plates.iter().try_for_each(|p| p.glass.tone(&st.paint(&What::Island(p.of))))
    }
    /// `fresh`: nothing that was painted before can be used any more.
    pub fn restyle(&mut self, st: &State, motion: Motion, solid: bool, wall: Option<&Rc<Bitmap>>, fresh: bool) -> Result<()> {
        let backdrop = match wall {
            _ if solid => Backdrop::Solid,
            Some(b) => {
                let l = self.gfx.layer()?;
                l.paint(b.w as f32, b.h as f32, 1.0, |p| p.image(b, p.area(), 0.0, 1.0))?;
                l.stretch()?;
                let brush = l.brush().cast()?;
                self.wall = Some(l);
                Backdrop::Wallpaper(brush)
            }
            None => Backdrop::Live,
        };
        self.style = if fresh { GlassStyle::new(&self.gfx, backdrop, self.scale, Self::shadow(st))? } else { self.style.with(backdrop, Self::shadow(st)) };
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };
        for s in self.bar.iter_mut().map(|b| &mut b.1).chain([&mut self.pop, &mut self.sheet, &mut self.menu, &mut self.tip, &mut self.cargo].into_iter().flatten()).chain(self.note.as_mut().map(|n| &mut n.0)) {
            s.redo(&cx, &self.style)?;
        }
        self.target = None;
        for p in &self.plates {
            p.glass.style(&self.style, &st.paint(&What::Island(p.of)))?;
        }
        Ok(())
    }

    /// Keep maximised windows off the bar.
    pub fn reserve(&mut self, st: &State, on: bool) {
        if !on {
            self.strips.clear();
            self.strip_at = None;
            return;
        }
        let height = (layout::STRIP * self.scale).round() as i32;
        let edges = st.cfg.bar.edges();
        self.strips.retain(|s| edges.contains(&s.0));
        for e in edges {
            if !self.strips.iter().any(|s| s.0 == e) {
                // One window can only keep one strip.
                let free = std::iter::once(self.show).chain(self.pegs.iter().copied()).find(|h| !self.strips.iter().any(|s| s.1 == *h));
                let Some(h) = free.or_else(|| win::peg().ok().inspect(|h| self.pegs.push(*h))) else { continue };
                self.strips.push((e, h, Strip::new(h, win::STRIP)));
            }
            if let Some(s) = self.strips.iter().find(|s| s.0 == e) {
                s.2.set(&self.m, e, height);
            }
        }
        self.strip_at = Some(Instant::now());
    }
    /// Re-apply the reserved strip if Explorer dropped it from this screen's work area.
    pub fn check_strip(&mut self, st: &State) {
        if self.strips.is_empty() || self.strip_at.is_some_and(|t| t.elapsed() < Duration::from_secs(1)) {
            return;
        }
        let height = (layout::STRIP * self.scale).round() as i32;
        if smooth_platform::taskbar::work_area(self.m.id).is_some_and(|w| st.cfg.bar.edges().into_iter().any(|e| smooth_platform::taskbar::strip_uncovered(w, &self.m, e, height))) {
            self.reserve(st, true);
        }
    }
    /// The parts of the monitor the bar needs, down to the edge: `left, top, right, bottom`.
    pub fn areas(&self, st: &State) -> Vec<(i32, i32, i32, i32)> {
        let (m, h) = (&self.m, ((layout::STRIP + 4.0 - layout::MARGIN) * self.scale).round() as i32);
        st.cfg.bar.edges().into_iter().map(|e| match e {
            Edge::Bottom => (m.x, m.y + m.h - h, m.x + m.w, m.y + m.h),
            Edge::Top => (m.x, m.y, m.x + m.w, m.y + h),
            Edge::Left => (m.x, m.y, m.x + h, m.y + m.h),
            Edge::Right => (m.x + m.w - h, m.y, m.x + m.w, m.y + m.h),
        }).collect()
    }
    pub fn forget_strip(&mut self) {
        self.strips.clear();
        self.strip_at = None;
    }

    /// Bring everything on this screen in line with the state.
    pub fn refresh(&mut self, st: &State, motion: Motion, shown: &Shown, dirty: u32) -> Result<()> {
        let sh = self.gfx.shared.clone();
        let mine = |p: &Option<Panel>| p.clone().filter(|p| p.monitor == self.m.id);
        let (panel, menu, tip) = (mine(&shown.panel), mine(&shown.menu), mine(&shown.picker).or_else(|| mine(&shown.tip)));
        let parked = mine(&shown.parked).filter(|_| !panel.as_ref().is_some_and(|p| in_the_middle(&p.what)));
        let owner = panel.as_ref().and_then(|p| grows_from(st, p));
        // An island that is not on this screen cannot grow; then it floats.
        let owner = owner.filter(|o| self.bar.iter().any(|b| b.0 == *o) || layout::islands(st, &sh, &mut self.ctx, None).iter().any(|i| i.0 == *o));
        self.grown = owner;
        let grown = panel.as_ref().and_then(|p| Some((owner?, views::size(st, &sh, self.ctx, &p.what))));
        let mut places = layout::islands(st, &sh, &mut self.ctx, grown);
        // Adding a pin changes the width of the whole bar. Keep the switches under the pointer.
        let at = |i: Island| st.cfg.bar.edge_of(i);
        if !at(Island::Status).upright() && matches!(panel.as_ref().map(|p| &p.what), Some(What::Quick(Quick::Tray))) {
            let old = self.surface(Slot::Bar(Island::Status)).filter(|s| s.what == What::Quick(Quick::Tray));
            if let (Some(old), Some((_, new))) = (old, places.iter().find(|p| p.0 == Island::Status)) {
                let dx = old.rect.x - new.x;
                places.retain_mut(|(i, r)| {
                    r.x += dx;
                    *i == Island::Status || (r.x >= layout::MARGIN && r.right() <= self.ctx.w - layout::MARGIN)
                });
            }
        }
        // Where parts have places of their own it stays in its own.
        if self.alone && st.cfg.bar.arrange == Arrange::Together {
            if let Some(p) = places.iter_mut().find(|p| p.0 == Island::Pill) {
                let side = at(Island::Pill);
                p.1 = side.slide(p.1, ((side.turn((self.ctx.w, self.ctx.h)).0 - side.turn((p.1.w, p.1.h)).0) / 2.0).round());
            }
        }
        let carried = |i: Island| shown.held.as_ref().is_some_and(|h| h.who.contains(&i));
        if let Some(h) = &shown.held {
            let (side, screen) = (at(h.who[0]), (self.ctx.w, self.ctx.h));
            let seats: Vec<_> = places.iter().filter(|p| h.who.contains(&p.0)).map(|p| side.seat(screen, p.1)).collect();
            let (from, end) = (seats.iter().map(|s| s.at).fold(f32::MAX, f32::min), seats.iter().map(|s| s.end()).fold(0.0, f32::max));
            for p in places.iter_mut().filter(|p| h.who.contains(&p.0)) {
                let s = side.seat(screen, p.1);
                p.1 = side.place(screen, smooth_core::layout::Seat { at: s.at + h.x - h.grip * (end - from) - from, off: s.off + h.off, ..s });
            }
        }
        // One bar stays behind when a part of it is taken; a bubble comes along.
        let out = shown.held.as_ref().filter(|_| st.cfg.bar.whole).map(|h| h.who[0]);
        let plates = layout::plates(st, self.ctx, &places, out.or(owner));
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };
        let size = (self.m.w as f32, self.m.h as f32);
        let first = self.bar.is_empty();
        let unseen = std::mem::take(&mut self.unseen);

        let mut old = std::mem::take(&mut self.bar);
        for (i, r) in &places {
            let what = panel.as_ref().map(|p| &p.what).filter(|_| grown.is_some_and(|(owner, _)| owner == *i)).cloned().unwrap_or(What::Island(*i));
            match old.iter().position(|b| b.0 == *i) {
                Some(k) => {
                    let (_, mut s) = old.remove(k);
                    // It has gone to another edge of the screen.
                    if s.page.at_edge() != at(*i) && matches!(s.what, What::Island(_)) {
                        s.glass.set_anchor(at(*i).anchor().0, at(*i).anchor().1)?;
                        if s.page.at_edge().upright() != at(*i).upright() {
                            s.redo(&cx, &self.style)?;
                        }
                    }
                    let held = carried(*i);
                    let opens = matches!(s.what, What::Island(_)) && !matches!(what, What::Island(_));
                    // Growing swings a little, going back does not.
                    let spring = match panel {
                        _ if unseen => None,
                        // Also when it changes from one edge to another in the middle of it.
                        _ if held => motion.follow(),
                        None if r.w <= s.rect.w && r.h <= s.rect.h => motion.retreat(),
                        _ => motion.panel(),
                    };
                    s.update(&cx, &what, *r, dirty, spring)?;
                    if opens || held {
                        s.glass.lift((0.0, 0.0), motion.feedback())?;
                        // Panels lie above the other islands.
                        if let Some((_, c)) = self.carriers.iter().find(|c| c.0 == *i) {
                            self.bars.Children()?.Remove(&c.visual)?;
                            self.bars.Children()?.InsertAtTop(&c.visual)?;
                        }
                    }
                    if *i == Island::Apps {
                        s.page.turn(&cx, panel.as_ref().is_some_and(|p| p.what == What::Start))?;
                    }
                    self.bar.push((*i, s));
                }
                None => {
                    let s = Surface::new(&cx, &self.style, size, &what, *r, at(*i).anchor())?;
                    let c = Carrier::new(&self.gfx, &s.glass)?;
                    self.bars.Children()?.InsertAtTop(&c.visual)?;
                    if first || !self.side.shows(*i) {
                        c.stow()?;
                        s.glass.show()?;
                    } else {
                        s.glass.pop_in(px(*r, self.scale).center_point(), motion.popover(), motion.pop(true))?;
                    }
                    self.carriers.push((*i, c));
                    self.bar.push((*i, s));
                }
            }
        }
        for (i, s) in old {
            s.glass.pop_out(motion.popover())?;
            let c = self.carriers.iter().position(|c| c.0 == i).map(|k| self.carriers.remove(k).1);
            self.leaving.push((s, c));
        }

        // A line between those that stand next to each other. What is a panel right now has none.
        let line = st.cfg.bar.dividers.then(|| st.paint(&What::Island(Island::Apps)).text.alpha(0.38));
        for (i, r) in &places {
            // How far one ends before this one begins.
            let side = at(*i);
            let away = |o: Rect| if side.upright() { r.y - o.bottom() } else { r.x - o.right() };
            let before = |o: Rect| if side.upright() { r.y > o.y } else { r.x > o.x };
            let near = |o: &&(Island, Rect)| o.0 != *i && at(o.0) == side && before(o.1) && away(o.1) <= st.cfg.bar.gap + 1.5;
            let next = line.filter(|_| grown.is_none_or(|g| g.0 != *i) && !carried(*i)).and_then(|c| Some((c, places.iter().find(near)?)));
            let next = next.filter(|(_, o)| grown.is_none_or(|g| g.0 != o.0)).map(|(c, o)| {
                let k = self.scale;
                smooth_compose::Line { away: away(o.1) / 2.0 * k, thick: (2.0 * k).round(), long: (22.0 * k).round(), upright: side.upright(), col: c }
            });
            if let Some((_, s)) = self.bar.iter().find(|b| b.0 == *i) {
                s.glass.divide(next)?;
            }
        }

        self.plates(st, motion, plates, first, shown.held.is_some())?;
        if first {
            self.carry(st, motion, None, |i| self.side.shows(i).then_some(true));
        }
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };

        // What floats: at most one popover, one sheet, one menu, one tooltip.
        let floating = |p: &Option<Panel>, sheet: bool| p.clone().filter(|p| grown.is_none() && in_the_middle(&p.what) == sheet);
        // The edge that a panel or a word next to the bar belongs to.
        let side_of = |p: &Panel| match (&p.what, p.owner.or(panel_owner(&p.what))) {
            (What::Menu(_) | What::Tip(_), _) | (_, None) => layout::edge_near(st, cx.ctx, p.from),
            (_, Some(o)) => at(o),
        };
        let rect_of = |p: &Panel| {
            let s = views::size(st, &sh, cx.ctx, &p.what);
            match &p.what {
                What::Settings(_) => match shown.sheet_at.filter(|a| a.0 == p.monitor) {
                    Some((_, x, y)) => layout::on_screen(cx.ctx, x, y, s),
                    None => layout::middle(cx.ctx, s),
                },
                w if in_the_middle(w) => layout::middle(cx.ctx, s),
                What::Search => layout::upper(cx.ctx, s),
                What::Menu(_) => layout::at(st, cx.ctx, p.from.x, p.from.y, s),
                What::Tip(_) => layout::above(st, cx.ctx, p.from, s, 9.0),
                w if panel_owner(w).is_some_and(|_| st.cfg.bar.floats()) => layout::popover(st, cx.ctx, side_of(p), p.from, s),
                _ => layout::above(st, cx.ctx, p.from, s, 10.0),
            }
        };
        // The switcher does not grow out of the settings, or shrink back into them.
        let sheet = floating(&panel, true).or(parked.clone());
        if let (Some(a), Some(b)) = (self.sheet.as_ref().map(|s| std::mem::discriminant(&s.what)), sheet.as_ref().map(|p| std::mem::discriminant(&p.what))) {
            if a != b {
                let s = self.sheet.take().unwrap();
                s.glass.pop_out(motion.popover().mul_f32(0.8))?;
                self.leaving.push((s, None));
                self.low = false;
            }
        }
        let slots = [(&mut self.pop, floating(&panel, false), None), (&mut self.sheet, floating(&panel, true).or(parked.clone()), Some((0.5, 0.5))), (&mut self.menu, menu, Some((0.0, 0.0))), (&mut self.tip, tip, None)];
        for (slot, want, anchor) in slots {
            // The line somebody types into stays where it is. What is found comes and goes below it.
            let anchor = if want.as_ref().is_some_and(|p| p.what == What::Search) { Some((0.5, 0.0)) } else { anchor };
            match (slot.as_mut(), want) {
                (Some(s), Some(p)) => {
                    let r = rect_of(&p);
                    let jump = matches!(p.what, What::Menu(_)) && s.what != p.what;
                    // From one app to the next the pointer is waiting for the pictures.
                    let quick = s.what == p.what || matches!((&s.what, &p.what), (What::Windows(_) | What::Player, What::Windows(_) | What::Player));
                    let steady = motion.follow().map(|s| smooth_motion::Spring::new(s.omega, 1.0)).filter(|_| p.what == What::Search);
                    if let Some(a) = anchor.filter(|_| p.what == What::Search) {
                        s.glass.set_anchor(a.0, a.1)?;
                    }
                    s.update(&cx, &p.what, r, dirty, if steady.is_some() { steady } else if jump || shown.sizing && matches!(p.what, What::Settings(_)) { None } else { motion.follow().filter(|_| quick).or(motion.panel()) })?;
                }
                (None, Some(p)) => {
                    let r = rect_of(&p);
                    let s = Surface::new(&cx, &self.style, size, &p.what, r, anchor.unwrap_or(side_of(&p).anchor()))?;
                    self.panels.Children()?.InsertAtTop(&s.glass.root)?;
                    let at = match &p.what {
                        What::Menu(_) => (p.from.x, p.from.y),
                        What::Search => (r.cx(), r.y + 32.0),
                        _ if anchor == Some((0.5, 0.5)) => (r.cx(), r.cy()),
                        _ => match side_of(&p) {
                            Edge::Bottom => (p.from.cx(), r.bottom()),
                            Edge::Top => (p.from.cx(), r.y),
                            Edge::Left => (r.x, p.from.cy()),
                            Edge::Right => (r.right(), p.from.cy()),
                        },
                    };
                    let pop = if p.what == What::Switcher { motion.leap() } else { motion.pop(matches!(p.what, What::Menu(_) | What::Tip(_))) };
                    // It is there to be used right away; what is left to see is how it settles.
                    let time = motion.popover().mul_f32(0.7);
                    let at = (at.0 * self.scale, at.1 * self.scale);
                    s.glass.pop_in(at, time, pop)?;
                    if matches!(p.what, What::Switcher | What::Windows(_) | What::Player) {
                        self.opened = Some((at, time, Instant::now(), pop));
                    }
                    *slot = Some(s);
                }
                (Some(_), None) => {
                    let s = slot.take().unwrap();
                    s.glass.pop_out(motion.popover().mul_f32(0.8))?;
                    self.leaving.push((s, None));
                }
                (None, None) => {}
            }
        }
        // What has just been opened lies above the settings that were there before.
        let low = parked.is_some() && panel.is_some() && self.sheet.is_some();
        match &self.sheet {
            Some(s) if low != self.low => {
                let (from, to) = if low { (&self.panels, &self.under) } else { (&self.under, &self.panels) };
                from.Children()?.Remove(&s.glass.root)?;
                to.Children()?.InsertAtTop(&s.glass.root)?;
                self.low = low;
            }
            Some(_) => {}
            None => self.low = false,
        }
        self.notice(st, motion, shown, dirty)?;
        self.haul(st, motion, shown.cargo.as_ref(), dirty)?;
        if self.cargo.is_none() {
            self.pictures(motion);
        }
        self.mask(st);
        Ok(())
    }

    /// The glass behind those that share some, which then have none of their own.
    fn plates(&mut self, st: &State, motion: Motion, want: Vec<(Island, Rect)>, first: bool, held: bool) -> Result<()> {
        let k = self.scale;
        let mut old = std::mem::take(&mut self.plates);
        for (of, r) in want {
            // Another one can have become the first on it.
            let at = old.iter().position(|p| p.of == of).or_else(|| old.iter().position(|p| p.rect.x < r.right() && p.rect.right() > r.x && p.rect.y < r.bottom() && p.rect.bottom() > r.y));
            let p = match at {
                Some(at) => {
                    let p = Plate { of, rect: r, ..old.remove(at) };
                    let (ax, ay) = st.cfg.bar.edge_of(of).anchor();
                    p.glass.set_anchor(ax, ay)?;
                    p.glass.move_to(p.shape(st, k), if first { None } else if held { motion.follow() } else { motion.panel() })?;
                    p
                }
                None => {
                    let glass = Glass::new(&self.gfx, (self.m.w as f32, self.m.h as f32))?;
                    glass.style(&self.style, &st.paint(&What::Island(of)))?;
                    let (ax, ay) = st.cfg.bar.edge_of(of).anchor();
                    glass.set_anchor(ax, ay)?;
                    glass.move_to(plate_shape(st, of, r, 0.0, k), None)?;
                    let carrier = Carrier::new(&self.gfx, &glass)?;
                    self.bars.Children()?.InsertAtBottom(&carrier.visual)?;
                    if first || self.side != Side::Here {
                        carrier.stow()?;
                    }
                    glass.show()?;
                    Plate { of, glass, carrier, rect: r, swell: 0.0 }
                }
            };
            self.plates.push(p);
        }
        for p in old {
            self.bars.Children()?.Remove(&p.carrier.visual)?;
        }
        self.undress(st)
    }
    fn on_plate(&self, r: Rect) -> bool {
        self.plates.iter().any(|p| p.rect.contains(r.cx(), r.cy()))
    }
    /// Those on shared glass show none of their own, unless they are out alone.
    fn undress(&self, st: &State) -> Result<()> {
        for (i, s) in &self.bar {
            let with = matches!(s.what, What::Island(_)) && st.cfg.bar.shares(*i) && self.on_plate(s.rect);
            match self.side {
                Side::Pill if *i == Island::Pill => s.glass.bare(false)?,
                // On their way out they stay as they are.
                Side::Gone | Side::Panel => {}
                _ => s.glass.bare(with)?,
            }
        }
        Ok(())
    }

    /// What is at the corner: it comes in from the side and goes back there.
    fn notice(&mut self, st: &State, motion: Motion, shown: &Shown, dirty: u32) -> Result<()> {
        let want = shown.note.as_ref().filter(|p| p.monitor == self.m.id).map(|p| p.what.clone());
        let out = |r: Rect, k: f32| ((self.ctx.w - r.x) * k).round();
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };
        match (self.note.take(), want) {
            (old, Some(what)) => {
                let s = views::size(st, &self.gfx.shared, self.ctx, &what);
                // Not on top of what is open in that corner.
                let open = self.bar.iter().filter(|b| !matches!(b.1.what, What::Island(_))).map(|b| b.1.rect).chain(self.pop.as_ref().map(|p| p.rect));
                let r = layout::corner(st, self.ctx, s, self.side == Side::Here, open);
                self.note = Some(match old {
                    Some((mut n, c)) => {
                        n.update(&cx, &what, r, dirty, motion.follow())?;
                        (n, c)
                    }
                    None => {
                        let n = Surface::new(&cx, &self.style, (self.m.w as f32, self.m.h as f32), &what, r, (1.0, 0.5))?;
                        let c = Carrier::new(&self.gfx, &n.glass)?;
                        self.panels.Children()?.InsertAtTop(&c.visual)?;
                        c.stow()?;
                        n.glass.show()?;
                        c.enter(Away { x: out(r, self.scale), y: 0.0, scale: 1.0 }, motion.panel(), Duration::ZERO, motion.content_out())?;
                        (n, c)
                    }
                });
            }
            (Some((n, c)), None) => {
                c.leave(Away { x: out(n.rect, self.scale), y: 0.0, scale: 1.0 }, motion.sink(), Duration::ZERO, motion.popover().mul_f32(1.6))?;
                n.glass.pop_out(motion.popover().mul_f32(1.6))?;
                self.leaving.push((n, Some(c)));
            }
            (None, None) => {}
        }
        Ok(())
    }
    /// The picture of a carried window, if any of it is on this screen.
    fn card(&self, c: &Cargo) -> Option<Rect> {
        let (x, y) = self.point(c.at.0 - self.m.x, c.at.1 - self.m.y);
        let (w, h) = views::widgets::PREVIEW;
        let r = rect(x - c.grip.0, y - c.grip.1, w, h);
        (r.right() > 0.0 && r.x < self.ctx.w && r.bottom() > 0.0 && r.y < self.ctx.h).then_some(r)
    }
    pub fn concerns(&self, c: &Cargo) -> bool {
        c.to.is_some_and(|l| l.monitor == self.m.id) || self.card(c).is_some()
    }
    /// The pointer moves with a window, or without one again. Screens next to each other each show
    /// their part of the picture.
    pub fn haul(&mut self, st: &State, motion: Motion, cargo: Option<&Cargo>, dirty: u32) -> Result<()> {
        if cargo.is_none() && self.cargo.is_none() && self.target.is_none() {
            return Ok(());
        }
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };
        let size = (self.m.w as f32, self.m.h as f32);
        let card = cargo.and_then(|c| Some((What::Carried(c.win), self.card(c)?)));
        match (self.cargo.as_mut(), &card) {
            (Some(s), Some((what, r))) => s.update(&cx, what, *r, dirty, None)?,
            (None, Some((what, r))) => {
                // At once: it takes the place of what the pointer was on.
                let s = Surface::new(&cx, &self.style, size, what, *r, (0.0, 0.0))?;
                self.panels.Children()?.InsertAtTop(&s.glass.root)?;
                s.glass.show()?;
                self.cargo = Some(s);
            }
            (Some(_), None) => {
                let s = self.cargo.take().unwrap();
                s.glass.pop_out(motion.popover())?;
                self.leaving.push((s, None));
                self.thumbs.clear();
                self.thumbs_for.clear();
            }
            (None, None) => {}
        }
        if self.cargo.is_some() {
            self.thumbs_at = None;
            self.thumbs_for.clear();
            let list = self.wanted_pictures();
            self.thumbs.show(&list, 9.0 * self.scale, None);
        }

        let k = self.scale;
        let to = cargo.and_then(|c| c.to).filter(|l| l.monitor == self.m.id).map(|l| l.seen.offset(-self.m.x as f32, -self.m.y as f32).inset(3.0 * k, 3.0 * k));
        match (to, &self.target) {
            (Some(to), t) => {
                if t.is_none() {
                    let accent = st.pal.accent;
                    let f = [Frame::new(&self.gfx, size, (2.0 * k).round(), accent)?, Frame::new(&self.gfx, size, 0.0, accent.alpha(0.12))?];
                    for f in &f {
                        self.panels.Children()?.InsertAtBottom(&f.visual)?;
                    }
                    self.target = Some(f);
                }
                for f in self.target.iter().flatten() {
                    // It opens out of the picture.
                    if let (None, Some((_, r))) = (f.at(), &card) {
                        f.go(px(*r, k), 15.0 * k, None, motion.popover())?;
                    }
                    f.go(to, 11.0 * k, motion.follow(), motion.popover())?;
                }
            }
            (None, Some(t)) => {
                for f in t {
                    f.hide(motion.popover())?;
                }
            }
            (None, None) => {}
        }
        Ok(())
    }
    /// The open popover and what is between it and the edge, on the desktop.
    pub fn nest(&self, st: &State) -> Option<Rect> {
        let r = self.pop.as_ref()?.rect;
        let r = match layout::edge_near(st, self.ctx, r) {
            Edge::Bottom => rect(r.x, r.y, r.w, self.ctx.h - r.y),
            Edge::Top => rect(r.x, 0.0, r.w, r.bottom()),
            Edge::Left => rect(0.0, r.y, r.right(), r.h),
            Edge::Right => rect(r.x, r.y, self.ctx.w - r.x, r.h),
        };
        Some(px(r, self.scale).offset(self.m.x as f32, self.m.y as f32))
    }
    /// Drop the thumbnail composition device after a display or graphics reset and refresh any open preview.
    pub fn recover_thumbs(&mut self) {
        self.thumbs.recover();
        self.thumbs_for.clear();
        let list = self.wanted_pictures();
        if list.is_empty() {
            self.thumbs_at = None;
        } else {
            self.thumbs_for = list;
            self.thumbs_at = Some(Instant::now());
        }
    }
    /// Rebuild thumbnails only when their composition device has been lost.
    pub fn check_thumbs(&mut self) {
        if !self.thumbs.healthy() {
            self.recover_thumbs();
        }
    }
    /// Live pictures of windows belong to the compositor, not to our glass, so they are placed by hand. They
    /// cannot travel with it: they go when it sets out, and come when it is there.
    fn pictures(&mut self, motion: Motion) {
        let list = self.wanted_pictures();
        let now = Instant::now();
        let there = self.pop.as_ref().map_or(Duration::ZERO, |s| s.glass.left(now));
        // While going from window to window the pictures are what one looks at.
        let going = self.sheet.as_ref().is_some_and(|s| s.what == What::Switcher) && self.thumbs.any(&list);
        self.soft = motion.content_out();
        self.dance = motion.dance();
        self.turns = std::array::from_fn(|i| motion.turn(i));
        // One that opens brings its pictures along.
        let opens = Thumbs::soft() && self.opened.is_some_and(|o| now < o.2 + o.1 / 2);
        let delay = if going || opens { Duration::ZERO } else if self.sheet.is_some() { motion.content_out() / 2 } else { motion.popover().max(there) };
        match plan_thumbs(&list, self.thumbs.shows(&list), self.thumbs_at, &self.thumbs_for, now, delay) {
            ThumbPlan::Clear => {
                // As long as the glass takes to go.
                self.thumbs.leave(now, motion.popover().mul_f32(0.8));
                self.thumbs_at = None;
                self.thumbs_for.clear();
            }
            ThumbPlan::Shown => {
                self.thumbs_at = None;
                self.thumbs_for.clear();
            }
            ThumbPlan::Keep => {}
            ThumbPlan::Wait(at) => {
                if !self.thumbs.any(&list) {
                    // The windows of another app, whose panel this was a moment ago.
                    self.thumbs.clear();
                }
                self.thumbs_for = list;
                self.thumbs_at = Some(at);
            }
        }
    }
    fn wanted_pictures(&self) -> Vec<(isize, Rect)> {
        let k = self.scale;
        [&self.sheet, &self.pop, &self.cargo].into_iter().flatten().flat_map(|s| s.page.out.thumbs.iter().map(move |(h, r)| (*h, px(r.offset(s.rect.x, s.rect.y), k)))).collect()
    }

    /// Put the settings with their upper left corner there, or as near as the screen allows. Nothing is painted again.
    /// Where it takes clicks follows when it is let go: until then the pointer belongs to it anyway, and asking Windows for
    /// that at every step is what would make it stutter.
    pub fn move_sheet(&mut self, st: &State, motion: Motion, x: f32, y: f32) -> Result<Option<Rect>> {
        let ctx = self.ctx;
        let moved = self.with(st, motion, Slot::Sheet, |cx, s| {
            let r = layout::on_screen(ctx, x, y, (s.rect.w, s.rect.h));
            s.place(cx, r).map(|_| r)
        });
        moved.transpose()
    }
    pub fn moved_sheet(&mut self, st: &State) {
        self.mask(st);
    }

    /// Take clicks exactly where there is glass.
    fn mask(&mut self, st: &State) {
        let k = self.scale;
        let mut v: Vec<_> = vec![];
        if self.side != Side::Here && !self.kept_off {
            // A thread at the edge brings the bar back.
            let strip = (2.0 * k).round().max(2.0) as i32;
            v.extend(st.cfg.bar.edges().into_iter().map(|e| match e {
                Edge::Bottom => (0, self.m.h - strip, self.m.w, self.m.h, 0),
                Edge::Top => (0, 0, self.m.w, strip, 0),
                Edge::Left => (0, 0, strip, self.m.h, 0),
                Edge::Right => (self.m.w - strip, 0, self.m.w, self.m.h, 0),
            }));
        }
        let resting: Vec<Rect> = self.bar.iter().filter(|b| self.side.shows(b.0) && matches!(b.1.what, What::Island(_))).map(|b| self.to_the_edge(st, b.0, b.1.rect)).collect();
        for r in resting.into_iter() {
            let r = px(r, k);
            v.push((r.x as i32, r.y as i32, r.right() as i32, r.bottom() as i32, 0));
        }
        if self.side == Side::Here {
            for p in &self.plates {
                let r = px(p.rect, k);
                v.push((r.x as i32, r.y as i32, r.right() as i32, r.bottom() as i32, (views::radius(st, &What::Island(p.of), (p.rect.w, p.rect.h)) * k) as i32));
            }
        }
        for s in self.bar.iter().filter(|b| self.side.shows(b.0)).map(|b| &b.1).chain([&self.pop, &self.sheet, &self.menu].into_iter().flatten()).chain(self.note.as_ref().map(|n| &n.0)) {
            let r = px(s.rect, k);
            v.push((r.x as i32, r.y as i32, r.right() as i32, r.bottom() as i32, (views::radius(st, &s.what, (s.rect.w, s.rect.h)) * k) as i32));
        }
        if v != self.region {
            let bounds = smooth_core::layout::input_bounds(&v, self.m.w, self.m.h);
            if bounds != self.input_bounds {
                win::place(self.input, self.m.x + bounds.0, self.m.y + bounds.1, bounds.2, bounds.3);
                self.input_bounds = bounds;
            }
            win::region(self.input, (bounds.0, bounds.1), &v);
            self.region = v;
        }
    }

    /// The part between the middle of an island and the edge of the screen. It belongs to the island
    /// too: the edge is easy to hit, and the pointer is there when it has called the bar. The button for the
    /// desktop has all of its corner.
    fn to_the_edge(&self, st: &State, i: Island, r: Rect) -> Rect {
        let edge = st.cfg.bar.edge_of(i);
        let r = match i {
            Island::ShowDesktop if edge.upright() && r.bottom() > self.ctx.h - layout::MARGIN - 1.0 => rect(r.x, r.y, r.w, self.ctx.h - r.y),
            Island::ShowDesktop if !edge.upright() && r.right() > self.ctx.w - layout::MARGIN - 1.0 => rect(r.x, r.y, self.ctx.w - r.x, r.h),
            _ => r,
        };
        match edge {
            Edge::Left => rect(0.0, r.y, r.cx(), r.h),
            Edge::Right => rect(r.cx(), r.y, self.ctx.w - r.cx(), r.h),
            Edge::Bottom => rect(r.x, r.cy(), r.w, self.ctx.h - r.cy()),
            Edge::Top => rect(r.x, 0.0, r.w, r.cy()),
        }
    }

    /// The places whose list changed under its chrome since anyone asked.
    pub fn swapped(&mut self) -> Vec<Slot> {
        let mut out = vec![];
        for (i, s) in &mut self.bar {
            if std::mem::take(&mut s.swapped) {
                out.push(Slot::Bar(*i));
            }
        }
        for (slot, s) in [(Slot::Pop, &mut self.pop), (Slot::Sheet, &mut self.sheet), (Slot::Menu, &mut self.menu)] {
            if let Some(s) = s {
                if std::mem::take(&mut s.swapped) {
                    out.push(slot);
                }
            }
        }
        for s in [&mut self.tip, &mut self.cargo].into_iter().flatten() {
            s.swapped = false;
        }
        out
    }
    pub fn surface(&self, s: Slot) -> Option<&Surface> {
        match s {
            Slot::Menu => self.menu.as_ref(),
            Slot::Sheet => self.sheet.as_ref(),
            Slot::Pop => self.pop.as_ref(),
            Slot::Note => self.note.as_ref().map(|n| &n.0),
            Slot::Bar(i) => self.bar.iter().find(|b| b.0 == i).map(|b| &b.1),
        }
    }
    /// Do something to a surface that may paint.
    pub fn with<R>(&mut self, st: &State, motion: Motion, s: Slot, f: impl FnOnce(&Cx, &mut Surface) -> R) -> Option<R> {
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };
        let surface = match s {
            Slot::Menu => self.menu.as_mut(),
            Slot::Sheet => self.sheet.as_mut(),
            Slot::Pop => self.pop.as_mut(),
            Slot::Note => self.note.as_mut().map(|n| &mut n.0),
            Slot::Bar(i) => self.bar.iter_mut().find(|b| b.0 == i).map(|b| &mut b.1),
        }?;
        Some(f(&cx, surface))
    }
    /// What is at a point, from the top layer down.
    pub fn hit(&self, st: &State, x: f32, y: f32) -> Option<(Slot, Option<Place>)> {
        let mut slots = if self.low { vec![Slot::Menu, Slot::Note, Slot::Pop] } else { vec![Slot::Menu, Slot::Note, Slot::Sheet, Slot::Pop] };
        // An open panel covers its neighbours.
        let (open, rest): (Vec<_>, Vec<_>) = self.bar.iter().filter(|b| self.side.shows(b.0)).partition(|b| !matches!(b.1.what, What::Island(_)));
        slots.extend(open.into_iter().chain(rest).map(|b| Slot::Bar(b.0)));
        slots.extend(self.low.then_some(Slot::Sheet));
        slots.into_iter().find_map(|s| {
            let f = self.surface(s)?;
            let below = || {
                let What::Island(i) = f.what else { return None };
                let on = if st.cfg.bar.edge_of(i).upright() { (f.rect.w / 2.0, (y - f.rect.y).min(f.rect.h - 1.0)) } else { ((x - f.rect.x).min(f.rect.w - 1.0), f.rect.h / 2.0) };
                self.to_the_edge(st, i, f.rect).contains(x, y).then_some(on)
            };
            let (lx, ly) = f.local(x, y).or_else(below)?;
            Some((s, f.page.hit(lx, ly)))
        })
    }
    pub fn spot(&self, s: Slot, p: Place) -> Option<(&Spot, Rect)> {
        let f = self.surface(s)?;
        Some((f.page.spot(p)?, f.page.place(p)?.offset(f.rect.x, f.rect.y)))
    }
    pub fn island(&self, i: Island) -> Option<Rect> {
        self.bar.iter().find(|b| b.0 == i).map(|b| b.1.rect)
    }

    /// The pointer is over the apps, that far along the bar in units of the interface, or no longer there.
    pub fn magnify(&mut self, st: &State, x: Option<f32>, motion: Motion) {
        if let Some(x) = x {
            self.lens_to(st, x);
        }
        let _ = self.lens.strength(x.is_some() as u8 as f32, motion.popover());
        let by = if x.is_some() { views::bar::swell(st) } else { 0.0 };
        self.with(st, motion, Slot::Bar(Island::Apps), |cx, s| s.swell(cx, by));
        let Some(apps) = self.island(Island::Apps) else { return };
        let k = self.scale;
        for p in self.plates.iter_mut().filter(|p| p.rect.contains(apps.cx(), apps.cy()) && p.swell != by) {
            p.swell = by;
            let _ = p.glass.move_to(p.shape(st, k), motion.follow());
        }
    }
    pub fn lens_to(&self, st: &State, x: f32) {
        let left = self.island(Island::Apps).map_or(0.0, |r| st.cfg.bar.edge_of(Island::Apps).turn((r.x, r.y)).0);
        let _ = self.lens.follow((x - left) * self.scale);
    }

    pub fn levels(&self, v: &[f32; 5], time: Duration) {
        for (_, s) in &self.bar {
            s.page.levels(v, time);
        }
    }
    pub fn talk(&self, v: &[[f32; 5]; 2], time: Duration) {
        if let Some(s) = self.surface(Slot::Bar(Island::Call)) {
            s.page.talk(v, time);
        }
    }
    pub fn has_talk(&self) -> bool {
        self.side.shows(Island::Call) && self.surface(Slot::Bar(Island::Call)).is_some_and(|s| s.page.has_talk())
    }
    pub fn has_wave(&self) -> bool {
        self.bar.iter().any(|b| self.side.shows(b.0) && b.1.page.has_wave())
    }

    /// Send islands over the edge (`false`) or bring them back (`true`), in a wave that starts at
    /// `from`, a place along the bar, or ends there. Returns how long the last one is on its way.
    fn carry(&self, st: &State, motion: Motion, from: Option<(f32, f32)>, which: impl Fn(Island) -> Option<bool>) -> Duration {
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };
        let screen = (self.ctx.w, self.ctx.h);
        let at = |i: Island| st.cfg.bar.edge_of(i);
        let x = |edge: Edge| edge.turn(from.unwrap_or((screen.0 / 2.0, screen.1 / 2.0))).0;
        // One that lies on an upright bar reaches further into the screen.
        let out = |edge: Edge, r: Rect| (edge.seat(screen, r).far() + 22.0).max(76.0) * self.scale;
        let to = |edge: Edge, along: f32, r: Rect| {
            let (dx, dy) = edge.inward(-out(edge, r));
            let (px, py) = edge.turn((along, 0.0));
            (px + dx, py + dy)
        };
        // The pill alone comes out from below itself.
        let far = |edge: Edge, r: Rect| {
            let (s, x) = (edge.seat(screen, r), x(edge));
            if self.alone { 0.0 } else { (s.at - x).max(x - s.end()).max(0.0) }
        };
        let list: Vec<_> = self.bar.iter().filter_map(|(i, s)| Some((*i, s, &self.carriers.iter().find(|c| c.0 == *i)?.1, which(*i)?))).collect();
        let (first, last) = list.iter().map(|l| far(at(l.0), l.1.rect)).fold((f32::MAX, 0.0f32), |a, f| (a.0.min(f), a.1.max(f)));
        let mut longest = Duration::ZERO;
        // What shares glass moves with it as one.
        let shared = |r: Rect| self.plates.iter().find(|p| !self.alone && p.rect.contains(r.cx(), r.cy())).map(|p| p.rect);
        for p in self.plates.iter().filter(|_| !self.alone) {
            let Some(on) = which(p.of) else { continue };
            let e = at(p.of);
            let (x, y) = to(e, 0.0, p.rect);
            let _ = if on {
                p.carrier.enter(Away { x, y, scale: 1.0 }, motion.emerge(1.0), motion.wave(far(e, p.rect) - first), motion.content_out())
            } else {
                p.carrier.leave(Away { x, y, scale: 1.0 }, motion.sink(), motion.wave((last - far(e, p.rect)) * 0.4), motion.popover())
            };
        }
        for (i, s, c, on) in list {
            let edge = at(i);
            let x = x(edge);
            if let Some(r) = shared(s.rect) {
                let f = far(edge, r);
                let (dx, dy) = to(edge, 0.0, r);
                let _ = if on {
                    let after = motion.wave(f - first);
                    if i == Island::Apps {
                        let _ = s.page.emerge(&cx, x - edge.turn((s.rect.x, s.rect.y)).0, after);
                    }
                    c.enter(Away { x: dx, y: dy, scale: 1.0 }, motion.emerge(1.0), after, motion.content_out())
                } else {
                    let after = motion.wave((last - f) * 0.4);
                    longest = longest.max(after);
                    c.leave(Away { x: dx, y: dy, scale: 1.0 }, motion.sink(), after, motion.popover())
                };
                continue;
            }
            let f = far(edge, s.rect);
            // Gathered under the pointer, from where they spread out.
            let pull = if self.alone { 0.0 } else { ((x - edge.seat(screen, s.rect).middle()) * 0.24).clamp(-150.0, 150.0) * self.scale };
            let _ = if on {
                let after = motion.wave(f - first);
                if i == Island::Apps {
                    let _ = s.page.emerge(&cx, x - edge.turn((s.rect.x, s.rect.y)).0, after);
                }
                // What grows from less swings further, so the place of the pointer stands out.
                let near = (1.0 - f / 600.0).max(0.0);
                let (x, y) = to(edge, pull, s.rect);
                c.enter(Away { x, y, scale: 0.66 - 0.36 * near }, motion.emerge(near), after, motion.content_out())
            } else {
                // The furthest go first, the last one is where the pointer was.
                let after = motion.wave((last - f) * 0.4);
                longest = longest.max(after);
                let (x, y) = to(edge, pull * 0.6, s.rect);
                c.leave(Away { x, y, scale: 0.72 }, motion.sink(), after, motion.popover())
            };
        }
        longest + motion.popover()
    }

    /// Step aside, or come back. `from`: where along the bar the pointer is, if it is on this screen.
    pub fn step_aside(&mut self, st: &State, motion: Motion, side: Side, from: Option<(f32, f32)>) {
        let was = std::mem::replace(&mut self.side, side);
        if was == side {
            return;
        }
        if side.shows(Island::Pill) {
            let alone = side == Side::Pill;
            self.unseen |= !was.shows(Island::Pill) && self.alone != alone;
            self.alone = alone;
        }
        let _ = self.undress(st);
        let time = self.carry(st, motion, from, |i| Some(side.shows(i)).filter(|on| *on != was.shows(i)));
        if side == Side::Gone {
            // Gone from the screen altogether, so the system can hand it to the video or the game.
            self.hide_at = Some(Instant::now() + time + Duration::from_millis(60));
            if !self.kept_off {
                win::raise(self.input);
            }
        } else if was == Side::Gone {
            self.wake();
        }
        self.mask(st);
    }
    fn wake(&mut self) {
        self.hide_at = None;
        win::visible(self.show, true);
        win::raise(self.show);
        win::raise(self.input);
    }
    /// Leave the edge to what is full screen: neither the pointer nor clicks end up with us there.
    pub fn keep_off(&mut self, st: &State, on: bool) {
        if std::mem::replace(&mut self.kept_off, on) != on {
            self.mask(st);
        }
    }
    /// There is going to be something around the pointer, also where nothing else of ours can be seen.
    pub fn show_fx(&mut self) {
        if self.side == Side::Gone {
            if self.hide_at.is_none() {
                self.wake();
            }
            self.hide_at = Some(Instant::now() + Duration::from_millis(1500));
        }
    }
    /// The pointer touches the edge where the bar is hidden: answer at once.
    pub fn touched(&mut self, st: &State, motion: Motion, at: (f32, f32)) {
        let time = motion.bloom();
        if time.is_zero() || self.side == Side::Here {
            return;
        }
        if self.side == Side::Gone {
            self.wake();
            self.hide_at = Some(Instant::now() + time);
        }
        let edge = layout::edge_near(st, self.ctx, rect(at.0, at.1, 0.0, 0.0));
        let (x, w, h) = (edge.turn(at).0 * self.scale, self.m.w as f32, self.m.h as f32);
        let (x, y) = match edge {
            Edge::Bottom => (x, h),
            Edge::Top => (x, 0.0),
            Edge::Left => (0.0, x),
            Edge::Right => (w, x),
        };
        let _ = self.touch.at(x, y, time);
    }
    /// An island rises to meet the pointer.
    pub fn lift(&self, st: &State, i: Island, up: bool, motion: Motion) {
        let Some(s) = self.surface(Slot::Bar(i)).filter(|s| i != Island::Apps && (!up || matches!(s.what, What::Island(_)))) else { return };
        let by = st.cfg.bar.edge_of(i).inward((3.0 * self.scale).round());
        let _ = s.glass.lift(if up && !motion.reduced { by } else { (0.0, 0.0) }, motion.follow());
    }
    /// Would something of this size show here, with the pointer there on the desktop?
    pub fn touches(&self, (w, h): (f32, f32), at: (i32, i32)) -> bool {
        // As it leans, it takes a little more.
        let (x, y, r) = (at.0 - self.m.x, at.1 - self.m.y, (w.max(h) * self.scale) as i32 + 40);
        x > -r && x < self.m.w + r && y > -r && y < self.m.h + r
    }
    /// Something of the stash hangs on the pointer. Screens next to each other show their part of it.
    pub fn hold(&mut self, motion: Motion, b: &Bitmap, size: (f32, f32), at: (i32, i32), lean: f32) -> Result<()> {
        let k = self.scale;
        if self.held.is_none() {
            if !self.touches(size, at) {
                return Ok(());
            }
            let (w, h) = ((size.0 * k).round(), (size.1 * k).round());
            // By its lower part, so that the place it goes to can be seen.
            let v = Held::new(&self.gfx, b, (w, h), (w / 2.0, h * 0.86), k, motion.follow())?;
            self.panels.Children()?.InsertAtTop(&v.root)?;
            self.held = Some(v);
            // Over windows that stay on top as well.
            self.raise();
        }
        let v = self.held.as_ref().unwrap();
        v.at((at.0 - self.m.x) as f32, (at.1 - self.m.y) as f32)?;
        v.lean(lean, motion.swing())
    }
    /// The button is up. What was held goes into the program below, or is gone at once.
    pub fn let_go(&mut self, motion: Motion, gently: bool) {
        let Some(v) = self.held.take() else { return };
        let time = if gently { motion.popover() } else { Duration::ZERO };
        if !time.is_zero() {
            let _ = v.leave(motion.retreat(), time);
        }
        self.fading_drags.push((v.root, Instant::now() + time));
    }
    /// Something was taken off the bar and is gone in a puff.
    pub fn puff(&mut self, st: &State, motion: Motion, x: f32, y: f32) {
        let time = motion.bloom();
        if time.is_zero() {
            return;
        }
        let k = self.scale;
        let col = if st.pal.dark { smooth_core::color::rgb(0xffffff).alpha(0.8) } else { smooth_core::color::rgb(0x8a8a94).alpha(0.8) };
        if let Ok(v) = smooth_compose::play::puff(&self.gfx, (x * k, y * k), st.cfg.bar.icon_size * 2.4 * k, col, time) {
            let _ = self.panels.Children().and_then(|c| c.InsertAtTop(&v));
            self.fading_drags.push((v, Instant::now() + time));
        }
    }
    pub fn end_flight(&mut self) -> bool {
        let Some(v) = self.shot_flight.take() else { return false };
        let _ = self.panels.Children().and_then(|c| c.Remove(&v));
        true
    }
    /// The picture of a screenshot flies from the pointer into the pill. Says when it is there; `None`
    /// if it cannot go.
    pub fn fly(&mut self, st: &State, motion: Motion, f: &Flight) -> Option<Duration> {
        if st.pill() != Pill::Shot {
            return None;
        }
        let (b, at) = (&f.picture, f.at);
        let time = motion.flight();
        let k = self.scale;
        let pill = self.surface(Slot::Bar(Island::Pill)).filter(|s| !time.is_zero() && self.side.shows(Island::Pill) && matches!(s.what, What::Island(_)))?.rect;
        let to = px(views::bar::shot_place(st)?.offset(pill.x, pill.y), k);
        // As large as the pointer can hold, and all of it on the screen.
        let w = (f.width * k).min(self.m.w as f32 / 3.0);
        let h = w * to.h / to.w;
        let on = |at: i32, size: f32, all: i32| (at as f32 - size / 2.0).clamp(12.0 * k, (all as f32 - size - 12.0 * k).max(12.0 * k));
        let from = rect(on(at.0 - self.m.x, w, self.m.w), on(at.1 - self.m.y, h, self.m.h), w, h);
        let v = smooth_compose::play::fly(&self.gfx, b, k, from, to, views::bar::SHOT_ROUND * k, f.fresh, time).ok()?;
        self.panels.Children().and_then(|c| c.InsertAtTop(&v)).ok()?;
        self.shot_flight = Some(v);
        Some(time)
    }
    /// Something has landed in an island: it gives way for a moment.
    pub fn land(&self, i: Island, motion: Motion) {
        if let Some(s) = self.surface(Slot::Bar(i)).filter(|_| !motion.reduced && self.side.shows(i)) {
            let _ = s.glass.press(true, None).and_then(|_| s.glass.press(false, motion.bounce()));
        }
    }
    /// For games: not even the thread at the edge stays.
    pub fn vanish(&self, gone: bool) {
        win::visible(self.input, !gone);
    }

    /// Finish what was scheduled. Returns when to look again.
    pub fn tick(&mut self, now: Instant) -> Option<Instant> {
        let mut next: Option<Instant> = None;
        let mut soon = |t: Option<Instant>| {
            if let Some(t) = t {
                next = Some(next.map_or(t, |n| n.min(t)));
            }
        };
        for s in self.bar.iter_mut().map(|b| &mut b.1).chain([&mut self.pop, &mut self.sheet, &mut self.menu, &mut self.tip, &mut self.cargo].into_iter().flatten()).chain(self.note.as_mut().map(|n| &mut n.0)) {
            soon(s.tick(now));
        }
        self.leaving.retain_mut(|(s, c)| {
            let t = s.tick(now);
            soon(t);
            // A surface on its way out lives until its glass is hidden.
            let keep = s.glass.leaving();
            if !keep {
                let _ = match c {
                    Some(c) => self.bars.Children().and_then(|k| k.Remove(&c.visual)).or_else(|_| self.panels.Children().and_then(|k| k.Remove(&c.visual))),
                    None => self.panels.Children().and_then(|k| k.Remove(&s.glass.root)).or_else(|_| self.under.Children().and_then(|k| k.Remove(&s.glass.root))),
                };
            }
            keep
        });
        soon(self.fx.tick(now));
        if self.thumbs_at.is_some_and(|t| now >= t) {
            self.thumbs_at = None;
            self.thumbs_for.clear();
            let list = self.wanted_pictures();
            let fresh = !self.thumbs.any(&list);
            let switching = self.sheet.as_ref().is_some_and(|s| s.what == What::Switcher);
            self.thumbs.show(&list, 9.0 * self.scale, self.dance.filter(|_| switching && !fresh));
            let opened = self.opened.take().filter(|o| now < o.2 + o.1 / 2);
            if fresh {
                match opened {
                    Some((at, time, since, pop)) => {
                        self.thumbs.enter(Some((at, pop, since)), time);
                        if let Some(on) = self.dance.filter(|_| switching) {
                            self.thumbs.arrive(now, on, &self.turns);
                        }
                    }
                    None => self.thumbs.enter(None, self.soft),
                }
            }
        }
        for p in &self.plates {
            soon(p.glass.tick(now).ok().flatten());
        }
        soon(self.thumbs_at);
        soon(self.thumbs.tick(now));
        let panels = &self.panels;
        self.fading_drags.retain(|(v, t)| {
            if now >= *t {
                let _ = panels.Children().and_then(|c| c.Remove(v));
            }
            now < *t
        });
        soon(self.fading_drags.iter().map(|f| f.1).min());
        if self.hide_at.is_some_and(|t| now >= t) {
            self.hide_at = None;
            win::visible(self.show, false);
        }
        soon(self.hide_at);
        next
    }
    pub fn raise(&self) {
        if self.side != Side::Gone {
            win::raise(self.show);
            win::raise(self.input);
        } else if !self.kept_off {
            win::raise(self.input);
        }
    }
}

impl Drop for Overlay {
    fn drop(&mut self) {
        self.thumbs.clear();
        self.strips.clear();
        self.pegs.drain(..).for_each(win::destroy);
        crate::uia::forget(self.input);
        crate::drop::refuse(self.input);
        win::destroy(self.input);
        win::destroy(self.show);
    }
}

#[derive(Debug, PartialEq)]
enum ThumbPlan {
    Clear,
    Shown,
    Keep,
    Wait(Instant),
}

/// Decide whether live window previews need a new reveal timer. Repeated refreshes while a popover
/// is still opening must keep the first deadline instead of pushing it forward indefinitely.
fn plan_thumbs(list: &[(isize, Rect)], shown: bool, pending_at: Option<Instant>, pending_for: &[(isize, Rect)], now: Instant, delay: Duration) -> ThumbPlan {
    if list.is_empty() {
        return ThumbPlan::Clear;
    }
    if shown {
        return ThumbPlan::Shown;
    }
    if pending_at.is_some() && pending_for == list {
        return ThumbPlan::Keep;
    }
    ThumbPlan::Wait(now + delay)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn refreshes_do_not_starve_pending_window_previews() {
        let t0 = Instant::now();
        let delay = Duration::from_millis(180);
        let a = [(1, rect(10.0, 20.0, 160.0, 90.0))];
        let b = [(2, rect(10.0, 20.0, 160.0, 90.0))];

        assert_eq!(plan_thumbs(&a, false, None, &[], t0, delay), ThumbPlan::Wait(t0 + delay));
        // Another refresh arrives before the reveal deadline: keep the original deadline.
        assert_eq!(plan_thumbs(&a, false, Some(t0 + delay), &a, t0 + Duration::from_millis(80), delay), ThumbPlan::Keep);
        // Once shown on a healthy device, no extra timer is armed.
        assert_eq!(plan_thumbs(&a, true, None, &[], t0 + delay, delay), ThumbPlan::Shown);
        // Switching to another app reschedules for the new target.
        assert_eq!(plan_thumbs(&b, false, Some(t0 + delay), &a, t0 + Duration::from_millis(100), delay), ThumbPlan::Wait(t0 + Duration::from_millis(100) + delay));
        // If the preview device is lost (`shown == false`), a refresh schedules recovery immediately.
        assert_eq!(plan_thumbs(&a, false, None, &[], t0 + Duration::from_secs(5), delay), ThumbPlan::Wait(t0 + Duration::from_secs(5) + delay));
        assert_eq!(plan_thumbs(&[], false, Some(t0 + delay), &a, t0, delay), ThumbPlan::Clear);
    }
    #[test]
    fn floating_panels_leave_their_islands_in_place() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        for floating in [false, true, false] {
            st.cfg.bar.floating_panels = floating;
            let grows = |what: What| grows_from(&st, &Panel { owner: panel_owner(&what), what, monitor: 0, from: Rect::default() });
            for what in [What::Home, What::Player, What::Music, What::Clips, What::Code, What::Shot, What::Update] {
                assert_eq!(grows(what), (!floating).then_some(Island::Pill));
            }
            assert_eq!(grows(What::Start), (!floating).then_some(Island::Apps));
            assert_eq!(grows(What::Quick(Quick::Main)), (!floating).then_some(Island::Status));
            assert_eq!(grows(What::Widget(Island::Memory)), (!floating).then_some(Island::Memory));
            assert_eq!(grows(What::Windows("a".into())), None);
        }
    }
    #[test]
    fn the_bar_leaves_only_when_nobody_needs_it() {
        let away = Scene { away: true, ..Default::default() };
        assert_eq!(Side::of(Scene { news: true, middle: true, ..Default::default() }), Side::Here);
        assert_eq!(Side::of(away), Side::Gone);
        assert_eq!(Side::of(Scene { revealed: true, ..away }), Side::Here);
        assert_eq!(Side::of(Scene { used: true, news: true, ..away }), Side::Here);
        assert_eq!(Side::of(Scene { news: true, middle: true, ..away }), Side::Pill);
        assert_eq!(Side::of(Scene { middle: true, ..away }), Side::Panel);
        assert!(Side::Pill.shows(Island::Pill) && !Side::Pill.shows(Island::Apps));
    }
}
