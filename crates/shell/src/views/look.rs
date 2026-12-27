//! The page where the look of every panel is chosen. What it shows are the real panels, only smaller.
use crate::render;
use crate::state::*;
use crate::ui::*;
use smooth_core::config::{Design, Part, Theme};
use smooth_core::i18n::tr;
use smooth_core::{rect, Rect};
use std::rc::Rc;

const STAGE: f32 = 292.0;
/// Below the title of the page.
pub const HEIGHT: f32 = 2.0 * 52.0 + 6.0 + 10.0 + STAGE + 10.0 + 44.0 + 10.0 + 40.0 + 10.0 + 44.0;

fn part(p: Part) -> (char, &'static str) {
    match p {
        Part::Bar => (g::SCREEN, tr("Bar")),
        Part::Quick => (g::VOLUME[2], "Quick"),
        Part::Home => (g::HOME, tr("Home")),
        Part::Start => (g::APPS, tr("Start")),
        Part::Weather => (g::SUN, tr("Weather")),
        Part::Switcher => (g::WINDOW, "Alt+Tab"),
        Part::Tools => (g::EDIT, "Tools"),
        Part::Widgets => (g::CPU, "Widgets"),
        Part::Settings => (g::SETTINGS, tr("Settings")),
    }
}
/// Something that has this look, to be shown.
fn sample(st: &State, p: Part) -> Vec<What> {
    use smooth_core::config::Island;
    match p {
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
fn preview(ui: &mut Ui, a: Rect, p: Part, d: Design) {
    let (st, ctx) = (ui.st, ui.ctx);
    let old = st.trying.replace(Some(d));
    let all = sample(st, p);
    let sizes: Vec<_> = all.iter().map(|w| super::size(st, ui.p.shared(), ctx, w)).collect();
    let (w, h) = (sizes.iter().map(|s| s.0).fold(1.0, f32::max), sizes.iter().map(|s| s.1 + 16.0).sum::<f32>() - 16.0);
    let k = (a.w / w).min(a.h / h).min(1.0);
    let mut y = a.cy() - h * k / 2.0;
    for (what, s) in all.iter().zip(sizes) {
        ui.p.scaled(a.cx() - s.0 * k / 2.0, y, k, s, |p| {
            let r = rect(0.0, 0.0, s.0, s.1);
            render::glass(p, st, r, super::radius(what, s.1), &st.palette(d));
            render::view(p, st, ctx, what, r);
        });
        y += (s.1 + 16.0) * k;
    }
    st.trying.set(old);
}

pub fn page(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let look = &st.cfg.look;
    let (at, now) = (st.part, look.of(st.part));
    let mut kinds = Part::ALL.iter();
    for n in [5, 4] {
        for r in a.cut_top(52.0).columns(n, 6.0) {
            let Some(&p) = kinds.next() else { break };
            let (glyph, name) = part(p);
            let on = p == at;
            if on {
                ui.p.fill(r, 12.0, c.raised);
            }
            ui.p.icon(glyph, rect(r.x, r.y + 6.0, r.w, 22.0), 15.0, if on { c.text } else { c.dim });
            ui.center(name, rect(r.x + 2.0, r.y + 29.0, r.w - 4.0, 16.0), 11.0, if on { 600 } else { 400 }, if on { c.text } else { c.dim });
            ui.spot(r, name, 12.0, Act::Part(p)).role = Role::Radio(on);
            // It has one of its own.
            if look.parts.contains_key(p.key()) {
                ui.p.circle(r.right() - 9.0, r.y + 9.0, 2.5, c.accent);
            }
        }
        a.cut_top(if n == 5 { 6.0 } else { 10.0 });
    }

    let stage = a.cut_top(STAGE);
    a.cut_top(10.0);
    ui.card(stage);
    let show = rect(stage.x, stage.y + 12.0, stage.w, 206.0);
    ui.p.clip(stage.inset(1.0, 0.0));
    for by in [-1, 1] {
        let side = rect(show.cx() + by as f32 * 188.0 - 60.0, show.y + 26.0, 120.0, show.h - 52.0);
        preview(ui, side, at, now.step(by));
    }
    // The ones at the sides are further away.
    ui.p.fill(stage, ui.d.round(), c.solid.alpha(0.55));
    preview(ui, rect(show.cx() - 112.0, show.y, 224.0, show.h), at, now);
    ui.p.unclip();
    for (by, glyph, name) in [(-1, g::LEFT, tr("Earlier")), (1, g::RIGHT, tr("Later"))] {
        let x = if by < 0 { stage.x + 12.0 } else { stage.right() - 46.0 };
        let b = rect(x, show.cy() - 17.0, 34.0, 34.0);
        ui.p.circle(b.cx(), b.cy(), 17.0, c.solid.mix(c.text, 0.2).alpha(1.0));
        ui.p.icon(glyph, b, 12.0, c.text);
        let d = now.step(by);
        ui.spot(b, &format!("{name}: {}", d.name()), 17.0, Act::Set(Rc::new(move |c| c.look.give(at, d))));
    }
    ui.center(now.name(), rect(stage.x, show.bottom() + 8.0, stage.w, 22.0), 16.0, 600, c.text);
    ui.center(now.about(), rect(stage.x, show.bottom() + 29.0, stage.w, 18.0), 12.5, 400, c.dim);
    let n = Design::ALL.len() as f32;
    let mut x = stage.cx() - (n * 13.0 + 8.0) / 2.0;
    for &d in Design::ALL {
        let w = if d == now { 18.0 } else { 6.0 };
        let r = rect(x, stage.bottom() - 17.0, w, 6.0);
        ui.p.fill(r, 3.0, if d == now { c.text } else { c.faint });
        ui.spot(r.inset(-3.0, -6.0), d.name(), 6.0, Act::Set(Rc::new(move |c| c.look.give(at, d)))).role = Role::Radio(d == now);
        x += w + 7.0;
    }

    let same = look.parts.is_empty() && look.design == now;
    let r = a.cut_top(44.0);
    a.cut_top(10.0);
    if same {
        ui.card(r);
        ui.center(&format!("Every panel is \u{201c}{}\u{201d}", now.name()), r, 13.0, 400, c.dim);
    } else {
        ui.button(r, Some(g::COPY), &format!("Use \u{201c}{}\u{201d} for every panel", now.name()), Kind::Primary, Act::Set(Rc::new(move |c| c.look.everywhere(now))));
    }

    // Colours, as in the settings.
    let r = a.cut_top(40.0);
    a.cut_top(10.0);
    let choices = super::settings::ACCENTS;
    for (r, hex) in r.columns(choices.len(), 0.0).into_iter().zip(choices) {
        super::settings::swatch(ui, r.center(30.0, 30.0), hex);
    }

    let mut r = a.cut_top(44.0);
    let theme = r.cut_right(150.0).center(150.0, 36.0);
    r.cut_right(8.0);
    let set = |t: Theme| Act::Set(Rc::new(move |c| c.look.theme = t));
    ui.segments(theme, &[(tr("Dark").into(), c.dark, set(Theme::Dark)), (tr("Light").into(), !c.dark, set(Theme::Light))]);
    if look.picture.is_empty() {
        ui.button(r.center(r.w, 36.0), Some(g::PICTURE), "Picture behind", Kind::Normal, Act::Picture);
    } else {
        let off = r.cut_right(36.0).center(36.0, 36.0);
        r.cut_right(4.0);
        ui.slider(r.center(r.w, 28.0), look.picture_strength, None, "How much of the picture shows", Slide::Picture);
        ui.icon_button(off, g::CLOSE, tr("Remove"), Act::Set(Rc::new(|c| c.look.picture.clear())));
    }
}
