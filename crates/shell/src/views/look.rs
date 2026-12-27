//! Where the look of every panel is chosen, in the settings. What it shows is the real panel, only smaller.
use crate::render;
use crate::state::*;
use crate::ui::*;
use smooth_compose::painter::Painter;
use smooth_core::config::{Design, Island, Part};
use smooth_core::{rect, Rect};
use std::rc::Rc;

const CHIP: f32 = 50.0;
const TILE: f32 = 70.0;
const GAP: f32 = 8.0;
const STAGE: f32 = 4.0 * TILE + 3.0 * GAP;
pub const HEIGHT: f32 = 2.0 * CHIP + 6.0 + 10.0 + STAGE + 10.0 + 34.0;

/// `None` is all of them together.
fn part(p: Option<Part>) -> (char, &'static str) {
    let Some(p) = p else { return (g::BRUSH, "Everything") };
    match p {
        Part::Bar => (g::SCREEN, "Bar"),
        Part::Quick => (g::VOLUME[2], "Quick Settings"),
        Part::Home => (g::HOME, "Home"),
        Part::Start => (g::APPS, "Start Menu"),
        Part::Weather => (g::SUN, "Weather"),
        Part::Switcher => (g::WINDOW, "App Switcher"),
        Part::Tools => (g::EDIT, "Notes and Tools"),
        Part::Widgets => (g::CPU, "Bar Widgets"),
        Part::Settings => (g::SETTINGS, "Settings and Menus"),
    }
}
/// Something that has this look, to be shown.
fn sample(st: &State, p: Option<Part>) -> Vec<What> {
    match p.unwrap_or(Part::Quick) {
        Part::Bar => vec![What::Island(Island::Status), What::Island(Island::Pill), What::Island(Island::Memory)],
        Part::Quick => vec![What::Quick(Quick::Main)],
        Part::Home => vec![What::Home],
        Part::Start => vec![What::Start],
        Part::Weather if st.weather.is_some() => vec![What::Weather],
        Part::Weather | Part::Tools => vec![What::Calc],
        Part::Switcher | Part::Widgets => vec![What::Widget(Island::Memory)],
        Part::Settings => vec![What::Settings(Page::General)],
    }
}

/// Draw it in that design, as large as it fits into `a`.
fn preview(ui: &mut Ui, a: Rect, p: Option<Part>, d: Design) {
    let (st, ctx) = (ui.st, ui.ctx);
    let old = st.trying.replace(Some((d, p)));
    let all = sample(st, p);
    let sizes: Vec<_> = all.iter().map(|w| super::size(st, ui.p.shared(), ctx, w)).collect();
    let (w, h) = (sizes.iter().map(|s| s.0).fold(1.0, f32::max), sizes.iter().map(|s| s.1 + 16.0).sum::<f32>() - 16.0);
    let k = (a.w / w).min(a.h / h).min(1.0);
    let mut y = a.cy() - h * k / 2.0;
    for (what, s) in all.iter().zip(sizes) {
        ui.p.scaled(a.cx() - s.0 * k / 2.0, y, k, s, |p| {
            let r = rect(0.0, 0.0, s.0, s.1);
            render::glass(p, st, r, super::radius(st, what, s.1), &st.paint(what));
            render::view(p, st, ctx, what, r);
        });
        y += (s.1 + 16.0) * k;
    }
    st.trying.set(old);
}

/// What a design is like at a glance: its glass, a switch that is on and one that is off, and a slider.
fn glance(p: &mut Painter, st: &State, ctx: Ctx, r: Rect, d: Design) {
    const K: f32 = 0.5;
    p.scaled(r.x, r.y, K, (r.w / K, r.h / K), |p| {
        let a = p.area();
        let mut ui = Ui::with(p, st, ctx, d, st.cfg.look.colors_of(st.part));
        ui.p.fill_gradient(a, 20.0, &[(0.0, ui.c.tint.0), (1.0, ui.c.tint.1)], false);
        ui.p.stroke(a, 20.0, 2.0, ui.c.rim);
        let mut q = a.inset(10.0, 10.0);
        let line = q.cut_bottom(28.0);
        q.cut_bottom(9.0);
        let (c, round) = (ui.c, ui.round() * 0.8);
        for (i, r) in q.columns(2, 8.0).into_iter().enumerate() {
            if i == 0 {
                ui.p.fill(r, round, c.accent);
            } else {
                ui.plate(r, round, c.card);
            }
            ui.p.circle(r.x + 15.0, r.cy(), 6.0, if i == 0 { c.on_accent } else { c.dim });
        }
        ui.slider(line, 0.62, None, "", Slide::Tint);
    });
}

pub fn page(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let look = &st.cfg.look;
    let at = st.part;
    let now = at.map_or(look.design, |p| look.of(p));
    let give = |d: Design| {
        Act::Set(Rc::new(move |c| match at {
            Some(p) => c.look.give(p, d),
            None => c.look.everywhere(d),
        }))
    };
    let mut kinds = std::iter::once(None).chain(Part::ALL.iter().map(|p| Some(*p)));
    for row in 0..2 {
        for r in a.cut_top(CHIP).columns(5, 6.0) {
            let Some(p) = kinds.next() else { break };
            let (glyph, name) = part(p);
            let on = p == at;
            if on {
                ui.p.fill(r, 12.0, c.raised);
            }
            ui.p.icon(glyph, rect(r.x, r.y + 6.0, r.w, 20.0), 14.0, if on { c.accent } else { c.dim });
            ui.center(name, rect(r.x + 2.0, r.y + 28.0, r.w - 4.0, 16.0), 11.0, if on { 600 } else { 400 }, if on { c.text } else { c.dim });
            ui.spot(r, name, 12.0, Act::Part(p)).role = Role::Radio(on);
            // It has one of its own.
            if p.is_some_and(|p| look.own(p)) {
                ui.p.circle(r.right() - 9.0, r.y + 9.0, 2.5, c.accent);
            }
        }
        a.cut_top(if row == 0 { 6.0 } else { 10.0 });
    }

    let mut all = a.cut_top(STAGE);
    a.cut_top(10.0);
    let stage = all.cut_left((all.w * 0.46).round());
    all.cut_left(10.0);
    ui.p.fill(stage, 16.0, c.track);
    ui.p.clip(stage);
    preview(ui, stage.inset(16.0, 16.0), at, now);
    ui.p.unclip();
    let mut designs = Design::ALL.iter();
    for _ in 0..4 {
        for r in all.cut_top(TILE).columns(2, GAP) {
            let Some(&d) = designs.next() else { break };
            let on = d == now;
            ui.p.fill(r, 14.0, if on { c.raised } else { c.card });
            if on {
                ui.p.stroke(r.inset(1.0, 1.0), 13.0, 2.0, c.accent);
            }
            let mut q = r.inset(9.0, 9.0);
            let pic = q.cut_left((q.w * 0.48).min(72.0).round());
            glance(ui.p, st, ui.ctx, pic, d);
            q.cut_left(10.0);
            ui.text(d.name(), q, 13.0, if on { 600 } else { 400 }, c.text);
            let s = ui.spot(r, d.name(), 14.0, give(d));
            (s.role, s.detail) = (Role::Radio(on), d.about().into());
        }
        all.cut_top(GAP);
    }

    let mut r = a.cut_top(34.0);
    let own = at.filter(|p| look.own(*p));
    let count = Part::ALL.iter().filter(|p| look.own(**p)).count();
    let button = match (own, at) {
        (Some(p), _) => Some(("Same as the others", Act::Set(Rc::new(move |c: &mut smooth_core::config::Config| c.look.like_the_rest(Some(p)))) as Act)),
        (None, None) if count > 0 => Some(("Same for everything", Act::Set(Rc::new(|c| c.look.like_the_rest(None))))),
        _ => None,
    };
    if let Some((label, act)) = button {
        let w = ui.p.measure(label, 13.0, 600) + 32.0;
        ui.button(r.cut_right(w).center(w, 32.0), None, label, Kind::Normal, act);
        r.cut_right(10.0);
    }
    let own = count;
    let words = match at {
        None if own > 0 => format!("{}. {own} of the panels {} a look of {} own", now.about(), if own == 1 { "has" } else { "have" }, if own == 1 { "its" } else { "their" }),
        _ => now.about().to_string(),
    };
    ui.text(&words, r.inset(4.0, 0.0), 12.5, 400, c.dim);
}
