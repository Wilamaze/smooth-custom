//! Our own pointers in place of those of Windows. They are only put in place for as long as this runs: nothing is written
//! to the settings of Windows, and reading them again brings back what was there.
use crate::util::{data_dir, reg_u32, thread};
use smooth_core::pointer::{draw, moving, Kind, Paint, Picture, Sway, TURNS};
use std::path::PathBuf;
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Registry::HKEY_CURRENT_USER;
use windows::Win32::UI::HiDpi::GetDpiForSystem;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Set {
    pub paint: Paint,
    /// Compared with the size chosen in Windows.
    pub size: f32,
    /// It leans while it moves and gives way to a click.
    pub sway: bool,
}
enum Cmd {
    Wear(Option<Set>),
    /// Windows has read its own again.
    Again,
    Rest(bool),
}
static WORN: AtomicBool = AtomicBool::new(false);
static LINE: Mutex<Option<Sender<Cmd>>> = Mutex::new(None);

fn tell(c: Cmd) {
    let mut line = LINE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(l) = line.as_ref() {
        let _ = l.send(c);
    } else if let Cmd::Wear(Some(_)) = c {
        let (tx, rx) = channel();
        let _ = tx.send(c);
        *line = Some(tx);
        thread("pointer", move || run(&rx));
    }
}
/// `None`: those of Windows.
pub fn wear(s: Option<Set>) {
    tell(Cmd::Wear(s));
}
pub fn again() {
    tell(Cmd::Again);
}
/// Nobody needs to see it lean, such as in a game.
pub fn rest(on: bool) {
    tell(Cmd::Rest(on));
}
/// Those of Windows are back, whoever took them away. Does nothing if nobody has.
pub fn restore() {
    let mark = file("busy");
    // Also where the mark could not be written.
    if WORN.swap(false, Relaxed) || mark.exists() {
        unsafe {
            let _ = SystemParametersInfoW(SPI_SETCURSORS, 0, None, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0));
        }
        let _ = std::fs::remove_file(mark);
        let _ = std::fs::remove_file(file("working"));
    }
}
/// They are there while ours are shown, which also tells the guard what to undo.
fn file(name: &str) -> PathBuf {
    data_dir().join(format!("pointer {name}.ani"))
}

fn cursor(p: &Picture) -> Option<HCURSOR> {
    unsafe {
        let n = p.size as i32;
        let head = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: n, biHeight: -n, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
        let mut to = std::ptr::null_mut();
        let color = CreateDIBSection(None, &head, DIB_RGB_COLORS, &mut to, None, 0).ok()?;
        if !to.is_null() {
            std::ptr::copy_nonoverlapping(p.bgra.as_ptr(), to as *mut u8, p.bgra.len());
        }
        let none = vec![0u8; (p.size.div_ceil(16) * 2 * p.size) as usize];
        let mask = CreateBitmap(n, n, 1, 1, Some(none.as_ptr() as _));
        let i = CreateIconIndirect(&ICONINFO { fIcon: false.into(), xHotspot: p.hot.0, yHotspot: p.hot.1, hbmMask: mask, hbmColor: color });
        let _ = (DeleteObject(color.into()), DeleteObject(mask.into()));
        i.ok().map(|i| HCURSOR(i.0))
    }
}
/// Windows keeps what it is given and frees it by itself.
fn put(c: HCURSOR, which: SYSTEM_CURSOR_ID) {
    unsafe {
        let _ = SetSystemCursor(c, which);
    }
}

/// The pointer in every pose, ready to be shown.
struct Poses {
    all: Vec<HCURSOR>,
}
const LEANS: i32 = 8;
const DEEP: usize = 4;
impl Poses {
    fn new(k: Kind, size: u32, p: &Paint, leans: i32) -> Poses {
        let all = (-leans..=leans)
            .flat_map(|l| (0..DEEP).map(move |d| (l as f32 / leans.max(1) as f32 * Sway::MOST, 1.0 - d as f32 / (DEEP - 1) as f32 * Sway::DEEPEST)))
            .filter_map(|(lean, press)| cursor(&draw(k, size, p, lean, press)))
            .collect();
        Poses { all }
    }
    fn show(&self, at: usize, which: SYSTEM_CURSOR_ID) {
        if let Some(c) = self.all.get(at) {
            if let Ok(copy) = unsafe { CopyIcon(HICON(c.0)) } {
                put(HCURSOR(copy.0), which);
            }
        }
    }
}
impl Drop for Poses {
    fn drop(&mut self) {
        for c in &self.all {
            let _ = unsafe { DestroyCursor(*c) };
        }
    }
}

struct Worn {
    set: Set,
    size: u32,
    /// Only while they lean.
    arrow: Option<Poses>,
    hand: Option<Poses>,
}
fn dress(set: Set) -> Worn {
    let base = reg_u32(HKEY_CURRENT_USER, r"Control Panel\Cursors", "CursorBaseSize").unwrap_or(32).clamp(32, 256) as f32;
    let size = (base * set.size * unsafe { GetDpiForSystem() }.max(96) as f32 / 96.0).round().clamp(24.0, 256.0) as u32;
    let p = &set.paint;
    let turn = |k: fn(u8) -> Kind| moving(&(0..TURNS).map(|i| draw(k(i), size, p, 0.0, 1.0)).collect::<Vec<_>>(), 2);
    let _ = std::fs::create_dir_all(data_dir());
    WORN.store(true, Relaxed);
    // First the files: if anything goes wrong from here on, the guard knows.
    for (name, b, which) in [("busy", turn(Kind::Busy), OCR_WAIT), ("working", turn(Kind::Working), OCR_APPSTARTING)] {
        let to = file(name);
        if std::fs::write(&to, b).is_ok() {
            if let Ok(c) = unsafe { LoadCursorFromFileW(&HSTRING::from(to.as_path())) } {
                put(c, which);
            }
        }
    }
    let still = [
        (Kind::Arrow, OCR_NORMAL),
        (Kind::Hand, OCR_HAND),
        (Kind::Text, OCR_IBEAM),
        (Kind::Cross, OCR_CROSS),
        (Kind::Up, OCR_UP),
        (Kind::No, OCR_NO),
        (Kind::Move, OCR_SIZEALL),
        (Kind::Size(0), OCR_SIZEWE),
        (Kind::Size(1), OCR_SIZENWSE),
        (Kind::Size(2), OCR_SIZENS),
        (Kind::Size(3), OCR_SIZENESW),
    ];
    for (k, which) in still {
        if let Some(c) = cursor(&draw(k, size, p, 0.0, 1.0)) {
            put(c, which);
        }
    }
    let poses = |k, leans| set.sway.then(|| Poses::new(k, size, p, leans));
    Worn { set, size, arrow: poses(Kind::Arrow, LEANS), hand: poses(Kind::Hand, 0) }
}

fn run(line: &std::sync::mpsc::Receiver<Cmd>) {
    let mut worn: Option<Worn> = None;
    let (mut sway, mut resting) = (Sway::default(), false);
    let (mut last, mut at) = (Instant::now(), crate::util::cursor());
    let (mut shown, mut quiet) = ((0i32, 0usize), 0u32);
    loop {
        let moves = !resting && worn.as_ref().is_some_and(|w| w.set.sway);
        let got = if !moves {
            line.recv().map_err(|_| RecvTimeoutError::Disconnected)
        } else {
            // While nothing happens a look now and then is enough.
            line.recv_timeout(Duration::from_millis(if quiet > 40 { 45 } else { 8 }))
        };
        match got {
            Ok(Cmd::Wear(None)) => {
                worn = None;
                restore();
                shown = (0, 0);
            }
            Ok(Cmd::Wear(Some(s))) => {
                if worn.as_ref().is_none_or(|w| w.set != s) {
                    worn = Some(dress(s));
                    shown = (0, 0);
                }
            }
            Ok(Cmd::Again) => {
                if let Some(w) = worn.take() {
                    worn = Some(dress(w.set));
                    shown = (0, 0);
                }
            }
            Ok(Cmd::Rest(on)) => {
                resting = on;
                (sway, last, at) = (Sway::default(), Instant::now(), crate::util::cursor());
                if let Some(w) = worn.as_ref().filter(|_| shown != (0, 0)) {
                    show(w, (0, 0), &mut shown);
                }
            }
            Err(RecvTimeoutError::Disconnected) => return restore(),
            Err(RecvTimeoutError::Timeout) => {
                let Some(w) = &worn else { continue };
                let (now, p) = (Instant::now(), crate::util::cursor());
                let down = unsafe { GetAsyncKeyState(VK_LBUTTON.0 as i32) } < 0;
                quiet = if p == at && !down && sway.still() { quiet.saturating_add(1) } else { 0 };
                sway.go((now - last).as_secs_f32(), (p.0 - at.0) as f32 * 32.0 / w.size as f32, down);
                (last, at) = (now, p);
                let lean = (sway.lean() / Sway::MOST * LEANS as f32).round() as i32;
                let deep = ((1.0 - sway.press()) / Sway::DEEPEST * (DEEP - 1) as f32).round().clamp(0.0, (DEEP - 1) as f32) as usize;
                show(w, (lean, deep), &mut shown);
            }
        }
    }
}
fn show(w: &Worn, to: (i32, usize), shown: &mut (i32, usize)) {
    if to == *shown {
        return;
    }
    if let Some(a) = &w.arrow {
        a.show((to.0 + LEANS) as usize * DEEP + to.1, OCR_NORMAL);
    }
    if let Some(h) = w.hand.as_ref().filter(|_| to.1 != shown.1) {
        h.show(to.1, OCR_HAND);
    }
    *shown = to;
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_core::color::Color;
    /// Changes the pointers of the PC it runs on for a moment.
    #[test]
    #[ignore]
    fn windows_takes_them_and_gets_its_own_back() {
        let paint = Paint { fill: Color::WHITE, edge: Color::BLACK, mark: Color::WHITE, form: Default::default() };
        let look = |c: HCURSOR| unsafe {
            let mut i = ICONINFO::default();
            GetIconInfo(HICON(c.0), &mut i).unwrap();
            let mut b = BITMAP::default();
            let of = if i.hbmColor.is_invalid() { i.hbmMask } else { i.hbmColor };
            GetObjectW(of.into(), size_of::<BITMAP>() as i32, Some(&mut b as *mut _ as _));
            let _ = (DeleteObject(i.hbmColor.into()), DeleteObject(i.hbmMask.into()));
            (i.xHotspot, i.yHotspot, b.bmWidth)
        };
        let now = || look(unsafe { LoadCursorW(None, IDC_ARROW) }.unwrap());
        let was = now();
        let w = dress(Set { paint, size: 2.0, sway: true });
        assert_eq!(w.arrow.as_ref().unwrap().all.len(), (2 * LEANS as usize + 1) * DEEP);
        let ours = now();
        println!("{was:?} {ours:?}");
        assert!(ours != was && ours.2 == w.size as i32);
        // Every pose points at the same place.
        assert!(w.arrow.as_ref().unwrap().all.iter().all(|c| look(*c) == ours));
        let mut shown = (0, 0);
        show(&w, (5, 2), &mut shown);
        assert_eq!((now(), shown), (ours, (5, 2)));
        restore();
        assert_eq!(now(), was);
        assert!(!file("busy").exists());
    }
}
