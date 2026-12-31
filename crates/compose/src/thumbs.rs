//! Live pictures of other windows, drawn by the window manager on top of everything else in ours.
use smooth_motion::{Animated, Spring};
use smooth_shapes::{rect, Rect};
use std::ffi::c_void;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::DirectComposition::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::System::LibraryLoader::*;
use windows_numerics::Matrix3x2;

type Shared = unsafe extern "system" fn(HWND, HWND, u32, *const DWM_THUMBNAIL_PROPERTIES, *mut c_void, *mut *mut c_void, *mut isize) -> HRESULT;

/// Not in the documentation, but what the system's own window switcher is made of. Without it
/// the pictures still work, only their corners are square.
fn shared() -> Option<Shared> {
    unsafe {
        let f = GetProcAddress(GetModuleHandleW(w!("dwmapi.dll")).ok()?, PCSTR(147 as _))?;
        Some(std::mem::transmute::<unsafe extern "system" fn() -> isize, Shared>(f))
    }
}

struct Tree {
    dev: IDCompositionDesktopDevice,
    host: IDCompositionVisual2,
    _target: IDCompositionTarget,
}

impl Tree {
    fn new(win: HWND) -> Option<Tree> {
        unsafe {
            (|| -> Result<Tree> {
                let dev: IDCompositionDesktopDevice = DCompositionCreateDevice2(None)?;
                let _target = dev.CreateTargetForHwnd(win, true)?;
                let host = dev.CreateVisual()?;
                _target.SetRoot(&host)?;
                Ok(Tree { dev, host, _target })
            })()
            .ok()
        }
    }
    fn valid(&self) -> bool {
        unsafe {
            match self.dev.cast::<IDCompositionDevice>() {
                Ok(d) => d.CheckDeviceState().is_ok_and(|ok| ok.as_bool()),
                Err(_) => true,
            }
        }
    }
}

pub struct Thumbs {
    win: HWND,
    tree: Option<Tree>,
    shown: Vec<Pic>,
    /// The last list applied on the current tree, including windows DWM refused to register.
    wanted: Vec<(isize, Rect)>,
    /// The point they came out of, and when they will have faded away.
    centre: Option<(f32, f32)>,
    gone: Option<Instant>,
}

struct Pic {
    source: isize,
    /// The place it was given, and the part of it that it fills.
    at: Rect,
    fills: Rect,
    k: f32,
    id: isize,
    /// Only with rounded corners.
    page: Option<Page>,
}
/// A picture in a tree of its own, which can be moved and sized as it is.
struct Page {
    v: IDCompositionVisual2,
    clip: IDCompositionRectangleClip,
    size: (f32, f32),
    /// Left, top, and how large. All on the same spring, so whatever is made of them is on it too.
    x: Animated,
    y: Animated,
    k: Animated,
}

#[derive(Debug, PartialEq)]
enum Recovery {
    /// Committed cleanly, or nothing needed DirectComposition.
    Done,
    /// Device failed on first try: drop it, build a fresh one, and try rounded thumbnails again.
    Rebuild,
    /// Still failing after a rebuild: drop it and fall back to plain DWM thumbnails.
    Plain,
}

fn after_commit(ok: bool, rebuilt: bool) -> Recovery {
    if ok {
        Recovery::Done
    } else if !rebuilt {
        Recovery::Rebuild
    } else {
        Recovery::Plain
    }
}

fn settled(tree_valid: bool, wanted: &[(isize, Rect)], list: &[(isize, Rect)]) -> bool {
    tree_valid && wanted == list
}

/// How finely a spring is followed, and until when it counts as moving.
const STEP: f32 = 1.0 / 90.0;
const STILL: f32 = 0.002;
/// This compositor knows no springs, only polynomials. Pieces that agree with the spring in place and speed at both ends
/// cannot be told from it.
fn follow(dev: &IDCompositionDesktopDevice, a: &Animated, now: Instant) -> Result<IDCompositionAnimation> {
    unsafe {
        let c = dev.CreateAnimation()?;
        let end = a.starts_in(now).as_secs_f32() + a.spring.settle(STILL);
        let n = (end / STEP).ceil().clamp(1.0, 120.0) as usize;
        let at = |i: usize| a.at(now + Duration::from_secs_f32(i as f32 * STEP));
        let mut p = at(0);
        for i in 0..n {
            let q = at(i + 1);
            let [b, c2, c3] = cubic(p, q, STEP);
            c.AddCubic((i as f32 * STEP) as f64, p.0, b, c2, c3)?;
            p = q;
        }
        c.End((n as f32 * STEP) as f64, a.target())?;
        Ok(c)
    }
}
/// From one place and speed to another within `h` seconds: the factors of t, t² and t³.
fn cubic((x0, v0): (f32, f32), (x1, v1): (f32, f32), h: f32) -> [f32; 3] {
    [v0, (3.0 * (x1 - x0) / h - 2.0 * v0 - v1) / h, (2.0 * (x0 - x1) / h + v0 + v1) / (h * h)]
}

const PIECES: usize = 12;
/// The curve that glass comes and goes by (`glass::ease`), as this compositor knows only polynomials.
fn eased(t: f32) -> f32 {
    let (mut a, mut b) = (0.0f32, 1.0f32);
    for _ in 0..24 {
        let u = (a + b) / 2.0;
        let x = 3.0 * (1.0 - u) * (1.0 - u) * u * 0.16 + 3.0 * (1.0 - u) * u * u * 0.3 + u * u * u;
        if x < t { a = u } else { b = u }
    }
    1.0 - (1.0 - (a + b) / 2.0).powi(3)
}

impl Thumbs {
    pub fn new(win: isize) -> Thumbs {
        Thumbs { win: HWND(win as _), tree: None, shown: vec![], wanted: vec![], centre: None, gone: None }
    }
    /// Whether the composition device, if created, is still valid.
    pub fn healthy(&self) -> bool {
        self.tree.as_ref().is_none_or(Tree::valid)
    }
    fn tree(&mut self) -> Option<&Tree> {
        if !self.healthy() {
            self.tree = None;
        }
        if self.tree.is_none() {
            self.tree = Tree::new(self.win);
        }
        self.tree.as_ref()
    }
    /// Whether this exact list has already been applied on a healthy device.
    pub fn shows(&self, list: &[(isize, Rect)]) -> bool {
        settled(self.healthy(), &self.wanted, list)
    }
    /// Drop the composition device so the next preview builds a fresh one after a display or DWM reset.
    pub fn recover(&mut self) {
        self.clear();
        self.tree = None;
    }
    /// Show exactly these windows at these places, in pixels of our window. Each is fitted inside its place.
    /// With a spring, those that are there already go to their new place and size on it.
    pub fn show(&mut self, list: &[(isize, Rect)], radius: f32, on: Option<Spring>) {
        if !self.healthy() {
            self.recover();
        }
        if self.wanted == list {
            return;
        }
        if self.gone.take().is_some() {
            self.steady();
        }
        self.apply(list, radius, true, on);
        let mut rebuilt = false;
        loop {
            let ok = self.tree.as_ref().is_none_or(|t| unsafe { t.dev.Commit() }.is_ok());
            match after_commit(ok, rebuilt) {
                Recovery::Done => break,
                Recovery::Rebuild => {
                    rebuilt = true;
                    self.recover();
                    self.apply(list, radius, true, None);
                }
                Recovery::Plain => {
                    self.recover();
                    self.apply(list, radius, false, None);
                    break;
                }
            }
        }
        self.wanted.clear();
        self.wanted.extend_from_slice(list);
    }
    fn apply(&mut self, list: &[(isize, Rect)], radius: f32, rounded: bool, on: Option<Spring>) {
        let mut old = std::mem::take(&mut self.shown);
        let now = Instant::now();
        for (source, at) in list {
            if let (Some(on), Some(i)) = (on, old.iter().position(|p| p.source == *source && p.page.is_some())) {
                let mut p = old.remove(i);
                if p.at != *at {
                    let grows = at.w > p.at.w;
                    let _ = p.glide(self.tree.as_ref(), *at, radius, on, now, grows);
                }
                self.shown.push(p);
                continue;
            }
            // Starting over makes it blink, so one that has only moved is moved. Rounding to whole
            // pixels may have changed its size by one.
            let same = |p: &Pic| p.source == *source && (p.at.w - at.w).abs() < 1.5 && (p.at.h - at.h).abs() < 1.5;
            let pic = match old.iter().position(same) {
                Some(i) => Some(old.remove(i).moved(*at)),
                None => {
                    let mut p = self.add(*source, *at, radius, rounded);
                    // One that joins the others grows into its place.
                    if let (Some(on), Some(p), Some(t)) = (on, p.as_mut(), self.tree.as_ref()) {
                        let _ = p.arrive(t, on, now, Duration::ZERO);
                    }
                    p
                }
            };
            self.shown.extend(pic);
        }
        for p in old {
            self.drop_pic(p);
        }
    }
    /// Whether any of these windows is on show.
    pub fn any(&self, list: &[(isize, Rect)]) -> bool {
        self.shown.iter().any(|p| list.iter().any(|l| l.0 == p.source))
    }
    pub fn clear(&mut self) {
        self.wanted.clear();
        if self.gone.take().is_some() {
            self.steady();
        }
        if self.shown.is_empty() {
            if !self.healthy() {
                self.tree = None;
            }
            return;
        }
        for p in std::mem::take(&mut self.shown) {
            self.drop_pic(p);
        }
        if let Some(t) = &self.tree {
            if !t.valid() || unsafe { t.dev.Commit() }.is_err() {
                self.tree = None;
            }
        }
    }
    /// Whether they can come and go softly. Without that they had better wait until the glass is there.
    pub fn soft() -> bool {
        shared().is_some()
    }
    /// They have just been shown: let them come in like the glass they lie on, which set out from a point at some moment,
    /// that small and on that spring.
    pub fn enter(&mut self, from: Option<((f32, f32), (f32, Option<Spring>), Instant)>, time: Duration) {
        self.centre = from.map(|f| f.0);
        let grow = from.and_then(|(c, (small, on), since)| {
            let mut a = Animated::new(small);
            a.go(since, 1.0, Some(on?));
            Some((c, Grow::On(a)))
        });
        self.play((0.0, 1.0), grow, time);
    }
    /// Each grows into its place, one after another.
    pub fn arrive(&mut self, now: Instant, on: Spring, turns: &[Duration]) {
        let Some(t) = &self.tree else { return };
        for (i, p) in self.shown.iter_mut().enumerate() {
            let _ = p.arrive(t, on, now, turns.get(i).or(turns.last()).copied().unwrap_or_default());
        }
        let _ = unsafe { t.dev.Commit() };
    }
    /// They fade together with the glass, and are taken away in `tick`.
    pub fn leave(&mut self, now: Instant, time: Duration) {
        if self.gone.is_some() {
            return;
        }
        self.wanted.clear();
        if self.shown.is_empty() || time.is_zero() || self.shown.iter().any(|p| p.page.is_none()) || !self.play((1.0, 0.0), self.centre.map(|c| (c, Grow::To(1.0, 0.96))), time) {
            return self.clear();
        }
        self.gone = Some(now + time);
    }
    /// When there is something to do again.
    pub fn tick(&mut self, now: Instant) -> Option<Instant> {
        if self.gone.is_some_and(|t| now >= t) {
            self.clear();
        }
        self.gone
    }
    /// All of them as they are, without any movement.
    fn steady(&self) {
        if let Some(t) = &self.tree {
            unsafe {
                let _ = t.host.SetEffect(None);
                let _ = t.host.SetTransform2(&Matrix3x2::identity());
            }
        }
    }
    fn play(&self, fade: (f32, f32), zoom: Option<((f32, f32), Grow)>, time: Duration) -> bool {
        let Some(t) = self.tree.as_ref().filter(|_| !time.is_zero()) else { return false };
        let curve = |from: f32, to: f32| -> Result<IDCompositionAnimation> {
            unsafe {
                let (a, s) = (t.dev.CreateAnimation()?, time.as_secs_f32());
                let at = |i: usize| from + (to - from) * eased(i as f32 / PIECES as f32);
                let piece = s / PIECES as f32;
                for i in 0..PIECES {
                    a.AddCubic((i as f32 * piece) as f64, at(i), (at(i + 1) - at(i)) / piece, 0.0, 0.0)?;
                }
                a.End(s as f64, to)?;
                Ok(a)
            }
        };
        (|| -> Result<()> {
            unsafe {
                let g = t.dev.CreateEffectGroup()?;
                g.SetOpacity(&curve(fade.0, fade.1)?)?;
                t.host.SetEffect(&g)?;
                if let Some(((x, y), how)) = zoom {
                    let k = t.dev.CreateScaleTransform()?;
                    k.SetCenterX2(x)?;
                    k.SetCenterY2(y)?;
                    let run = || match &how {
                        Grow::To(from, to) => curve(*from, *to),
                        Grow::On(a) => follow(&t.dev, a, Instant::now()),
                    };
                    k.SetScaleX(&run()?)?;
                    k.SetScaleY(&run()?)?;
                    t.host.SetTransform(&k)?;
                }
                t.dev.Commit()
            }
        })()
        .is_ok()
    }
    fn drop_pic(&self, p: Pic) {
        unsafe {
            let _ = DwmUnregisterThumbnail(p.id);
            if let (Some(v), Some(t)) = (p.page, &self.tree) {
                let _ = t.host.RemoveVisual(&v.v);
            }
        }
    }
    fn add(&mut self, src: isize, at: Rect, radius: f32, rounded: bool) -> Option<Pic> {
        let win = self.win;
        let source = HWND(src as _);
        unsafe {
            let plain = DwmRegisterThumbnail(win, source).ok()?;
            let size = DwmQueryThumbnailSourceSize(plain).unwrap_or_default();
            if size.cx <= 0 || size.cy <= 0 {
                let _ = DwmUnregisterThumbnail(plain);
                return None;
            }
            let (w, h) = (size.cx as f32, size.cy as f32);
            let (q, k) = fitted((w, h), at);
            let whole = RECT { left: 0, top: 0, right: size.cx, bottom: size.cy };
            if rounded {
                if let (Some(f), Some(t)) = (shared(), self.tree()) {
                    const ENABLE_3D: u32 = 0x400_0000;
                    let p = DWM_THUMBNAIL_PROPERTIES {
                        dwFlags: DWM_TNP_VISIBLE | DWM_TNP_RECTDESTINATION | DWM_TNP_RECTSOURCE | DWM_TNP_OPACITY | ENABLE_3D,
                        rcDestination: whole,
                        rcSource: whole,
                        opacity: 255,
                        fVisible: true.into(),
                        ..Default::default()
                    };
                    let (mut v, mut id) = (std::ptr::null_mut(), 0isize);
                    if f(win, source, 2, &p, t.dev.as_raw(), &mut v, &mut id).is_ok() && !v.is_null() {
                        let v = IUnknown::from_raw(v);
                        if let Ok(page) = place(t, &v, q, k, (w, h), radius) {
                            let _ = DwmUnregisterThumbnail(plain);
                            return Some(Pic { source: src, at, fills: q, k, id, page: Some(page) });
                        }
                        let _ = DwmUnregisterThumbnail(id);
                    }
                }
            }
            let mut p = Pic { source: src, at, fills: q, k, id: plain, page: None };
            p.put();
            Some(p)
        }
    }
}

/// How the pictures grow or shrink together.
enum Grow {
    To(f32, f32),
    On(Animated),
}
/// The part of a place that a picture fills, on whole pixels, and how large that makes it.
fn fitted((w, h): (f32, f32), at: Rect) -> (Rect, f32) {
    let k = (at.w / w).min(at.h / h).min(1.0);
    let q = at.center((w * k).round(), (h * k).round());
    (rect(q.x.round(), q.y.round(), q.w, q.h), k)
}

impl Page {
    /// Move on from where it is right now.
    fn play(&self, dev: &IDCompositionDesktopDevice, now: Instant) -> Result<()> {
        unsafe {
            let (k, m) = (dev.CreateScaleTransform()?, dev.CreateTranslateTransform()?);
            k.SetScaleX(&follow(dev, &self.k, now)?)?;
            k.SetScaleY(&follow(dev, &self.k, now)?)?;
            m.SetOffsetX(&follow(dev, &self.x, now)?)?;
            m.SetOffsetY(&follow(dev, &self.y, now)?)?;
            let both = dev.CreateTransformGroup(&[Some(k.cast()?), Some(m.cast()?)])?;
            self.v.SetTransform(&both)
        }
    }
    fn still(&mut self, q: Rect, k: f32) {
        (self.x, self.y, self.k) = (Animated::new(q.x), Animated::new(q.y), Animated::new(k));
        let _ = unsafe { self.v.SetTransform2(&Matrix3x2 { M11: k, M12: 0.0, M21: 0.0, M22: k, M31: q.x, M32: q.y }) };
    }
}

impl Pic {
    fn glide(&mut self, t: Option<&Tree>, at: Rect, radius: f32, on: Spring, now: Instant, top: bool) -> Result<()> {
        let (Some(t), Some(p)) = (t, self.page.as_mut()) else { return Ok(()) };
        let (q, k) = fitted(p.size, at);
        (self.at, self.fills, self.k) = (at, q, k);
        round(&p.clip, radius / k)?;
        for (a, to) in [(&mut p.x, q.x), (&mut p.y, q.y), (&mut p.k, k)] {
            a.go(now, to, Some(on));
        }
        if top {
            unsafe {
                t.host.RemoveVisual(&p.v)?;
                t.host.AddVisual(&p.v, false, None)?;
            }
        }
        p.play(&t.dev, now)
    }
    /// Out of its own middle, `after` a while.
    fn arrive(&mut self, t: &Tree, on: Spring, now: Instant, after: Duration) -> Result<()> {
        const SMALL: f32 = 0.82;
        let Some(p) = self.page.as_mut() else { return Ok(()) };
        let q = self.fills;
        for (a, from, to) in [(&mut p.x, q.x + q.w * (1.0 - SMALL) / 2.0, q.x), (&mut p.y, q.y + q.h * (1.0 - SMALL) / 2.0, q.y), (&mut p.k, self.k * SMALL, self.k)] {
            *a = Animated::new(from);
            a.go(now + after, to, Some(on));
        }
        p.play(&t.dev, now)
    }
    fn moved(mut self, at: Rect) -> Pic {
        self.fills = self.fills.offset(at.x - self.at.x, at.y - self.at.y);
        self.at = at;
        self.put();
        self
    }
    fn put(&mut self) {
        let q = self.fills;
        unsafe {
            let _ = match &mut self.page {
                Some(p) => {
                    p.still(q, self.k);
                    Ok(())
                }
                None => {
                    let to = RECT { left: q.x as i32, top: q.y as i32, right: q.right() as i32, bottom: q.bottom() as i32 };
                    let p = DWM_THUMBNAIL_PROPERTIES { dwFlags: DWM_TNP_VISIBLE | DWM_TNP_RECTDESTINATION, rcDestination: to, fVisible: true.into(), ..Default::default() };
                    DwmUpdateThumbnailProperties(self.id, &p)
                }
            };
        }
    }
}

fn place(t: &Tree, v: &IUnknown, at: Rect, k: f32, size: (f32, f32), radius: f32) -> Result<Page> {
    unsafe {
        let v: IDCompositionVisual2 = v.cast()?;
        let clip = t.dev.CreateRectangleClip()?;
        clip.SetLeft2(0.0)?;
        clip.SetTop2(0.0)?;
        clip.SetRight2(size.0)?;
        clip.SetBottom2(size.1)?;
        round(&clip, radius / k)?;
        let page = t.dev.CreateVisual()?;
        page.SetTransform2(&Matrix3x2 { M11: k, M12: 0.0, M21: 0.0, M22: k, M31: at.x, M32: at.y })?;
        page.SetClip(&clip)?;
        page.AddVisual(&v, false, None)?;
        t.host.AddVisual(&page, false, None)?;
        Ok(Page { v: page, clip, size, x: Animated::new(at.x), y: Animated::new(at.y), k: Animated::new(k) })
    }
}
fn round(clip: &IDCompositionRectangleClip, q: f32) -> Result<()> {
    unsafe {
        clip.SetTopLeftRadiusX2(q)?;
        clip.SetTopLeftRadiusY2(q)?;
        clip.SetTopRightRadiusX2(q)?;
        clip.SetTopRightRadiusY2(q)?;
        clip.SetBottomLeftRadiusX2(q)?;
        clip.SetBottomLeftRadiusY2(q)?;
        clip.SetBottomRightRadiusX2(q)?;
        clip.SetBottomRightRadiusY2(q)
    }
}

impl Drop for Thumbs {
    fn drop(&mut self) {
        self.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pieces_are_the_spring() {
        let t0 = Instant::now();
        let mut a = Animated::new(0.8);
        a.go(t0, 1.0, Some(Spring::new(23.0, 0.56)));
        for i in 0..60 {
            let (p, q) = (a.at(t0 + Duration::from_secs_f32(i as f32 * STEP)), a.at(t0 + Duration::from_secs_f32((i + 1) as f32 * STEP)));
            let [b, c, d] = cubic(p, q, STEP);
            for f in [0.25f32, 0.5, 0.75, 1.0] {
                let t = f * STEP;
                let there = a.value(t0 + Duration::from_secs_f32((i as f32 + f) * STEP));
                assert!((p.0 + b * t + c * t * t + d * t * t * t - there).abs() < 1e-4, "{i} {f}");
            }
        }
    }

    /// Needs a real screen. What is seen there has to be the window behind the picture, after it has come in, and gone
    /// when it has left.
    #[test]
    #[ignore]
    fn pictures_come_and_go_on_a_real_screen() {
        use windows::Win32::Graphics::Gdi::*;
        use windows::Win32::UI::WindowsAndMessaging::*;
        unsafe extern "system" fn plain(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
            unsafe { DefWindowProcW(h, m, w, l) }
        }
        let wait = |ms: u64| {
            let until = Instant::now() + Duration::from_millis(ms);
            while Instant::now() < until {
                unsafe {
                    let mut m = MSG::default();
                    while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                        DispatchMessageW(&m);
                    }
                }
                std::thread::sleep(Duration::from_millis(5));
            }
        };
        unsafe {
            let here = HINSTANCE(GetModuleHandleW(None).unwrap().0);
            let class = |name: PCWSTR, brush| RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(plain), hInstance: here, lpszClassName: name, hbrBackground: brush, ..Default::default() });
            class(w!("PicturesRed"), CreateSolidBrush(COLORREF(0x0000ff)));
            class(w!("PicturesHost"), HBRUSH::default());
            let red = CreateWindowExW(Default::default(), w!("PicturesRed"), w!("red"), WS_POPUP | WS_VISIBLE, 500, 60, 400, 250, None, None, Some(here), None).unwrap();
            let host = CreateWindowExW(WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOPMOST | WS_EX_TOOLWINDOW, w!("PicturesHost"), w!("host"), WS_POPUP | WS_VISIBLE, 40, 60, 420, 270, None, None, Some(here), None).unwrap();
            wait(300);
            let seen = || {
                let dc = GetDC(None);
                let c = GetPixel(dc, 40 + 210, 60 + 135).0;
                ReleaseDC(None, dc);
                (c & 255) > 200 && (c >> 8 & 255) < 60 && (c >> 16 & 255) < 60
            };
            assert!(!seen(), "red before there is a picture");
            let mut t = Thumbs::new(host.0 as isize);
            let list = [(red.0 as isize, rect(10.0, 10.0, 400.0, 250.0))];
            t.show(&list, 9.0, None);
            println!("soft: {}, round: {}", Thumbs::soft(), t.shown[0].page.is_some());
            t.enter(Some(((210.0, 135.0), (0.8, Some(Spring::new(23.0, 0.56))), Instant::now())), Duration::from_millis(140));
            t.arrive(Instant::now(), Spring::new(24.0, 0.64), &[Duration::from_millis(14)]);
            wait(500);
            assert!(seen(), "no picture after coming in");
            // Smaller and somewhere else, on a spring, and back again.
            for r in [rect(300.0, 10.0, 80.0, 50.0), list[0].1] {
                t.show(&[(list[0].0, r)], 9.0, Some(Spring::new(24.0, 0.64)));
                wait(700);
                assert_eq!(seen(), r == list[0].1, "{r:?}");
            }
            t.leave(Instant::now(), Duration::from_millis(100));
            wait(300);
            assert!(!seen(), "still there after leaving");
            assert_eq!(t.tick(Instant::now()), None);
            assert!(t.shown.is_empty());
            // And back while it is on its way out.
            t.show(&list, 9.0, None);
            t.leave(Instant::now(), Duration::from_millis(400));
            wait(60);
            t.show(&list, 9.0, None);
            wait(300);
            assert!(seen(), "gone although it was asked for again");
            t.clear();
            let _ = (DestroyWindow(host), DestroyWindow(red));
        }
    }
    #[test]
    fn eases_like_the_glass() {
        assert!(eased(0.0) < 0.001 && eased(1.0) > 0.999);
        let all: Vec<f32> = (0..=PIECES).map(|i| eased(i as f32 / PIECES as f32)).collect();
        assert!(all.windows(2).all(|w| w[0] <= w[1]));
        // Most of the way in the first third.
        assert!(eased(0.33) > 0.85, "{}", eased(0.33));
    }
    #[test]
    fn commit_failure_rebuilds_once_then_falls_back_to_plain() {
        assert_eq!(after_commit(true, false), Recovery::Done);
        assert_eq!(after_commit(true, true), Recovery::Done);
        assert_eq!(after_commit(false, false), Recovery::Rebuild);
        assert_eq!(after_commit(false, true), Recovery::Plain);
    }

    #[test]
    fn settled_list_requires_a_healthy_device_and_matching_targets() {
        let a = [(1, rect(0.0, 0.0, 100.0, 60.0))];
        let b = [(2, rect(0.0, 0.0, 100.0, 60.0))];
        assert!(settled(true, &a, &a));
        assert!(!settled(false, &a, &a), "a lost device must rebuild even for the same list");
        assert!(!settled(true, &a, &b));
        assert!(!settled(true, &[], &a));
    }
}
