//! Keeping Phone Link out of sight: its windows, its place on the taskbar and in Alt+Tab, and its own banners.
use super::Cmd;
use crate::util::{data_dir, reg_delete, reg_set_text, reg_set_u32, reg_text, reg_u32};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::SeqCst};
use std::sync::mpsc::Sender;
use std::sync::Mutex;
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Registry::*;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::Shell::{ITaskbarList, TaskbarList};
use windows::Win32::UI::WindowsAndMessaging::*;

/// New windows of it are put away the moment they appear.
pub static HIDING: AtomicBool = AtomicBool::new(false);
/// We are opening it ourselves, so its large window is not one that somebody asked for.
pub static OPENING: AtomicBool = AtomicBool::new(false);
/// There is a call, and what opens now belongs to that.
pub static CALL: AtomicBool = AtomicBool::new(false);
static WATCHED: AtomicU32 = AtomicU32::new(0);
static TELL: Mutex<Option<Sender<Cmd>>> = Mutex::new(None);

pub fn tell(to: Option<Sender<Cmd>>) {
    *TELL.lock().unwrap_or_else(|e| e.into_inner()) = to;
}
pub fn left() -> i32 {
    unsafe { GetSystemMetrics(SM_XVIRTUALSCREEN) }
}
fn on_taskbar(h: HWND, on: bool) {
    unsafe {
        if let Ok(t) = CoCreateInstance::<_, ITaskbarList>(&TaskbarList, None, CLSCTX_ALL) {
            let _ = t.HrInit().and_then(|_| if on { t.AddTab(h) } else { t.DeleteTab(h) });
        }
    }
}
/// Off the screen, neither on the taskbar nor in Alt+Tab. Its place there is what makes it neither: nothing in it changes.
pub fn away(h: HWND, size: Option<(i32, i32)>) {
    unsafe {
        let mut r = RECT::default();
        let _ = GetWindowRect(h, &mut r);
        let (w, tall) = size.unwrap_or((r.right - r.left, r.bottom - r.top));
        if r.right > left() || size.is_some_and(|s| s != (r.right - r.left, r.bottom - r.top)) {
            let _ = SetWindowPos(h, Some(HWND_BOTTOM), left() - w - 400, GetSystemMetrics(SM_YVIRTUALSCREEN), w, tall, SWP_NOACTIVATE);
        }
        let style = GetWindowLongPtrW(h, GWL_EXSTYLE);
        let tool = (style | WS_EX_TOOLWINDOW.0 as isize) & !(WS_EX_APPWINDOW.0 as isize);
        if style != tool {
            SetWindowLongPtrW(h, GWL_EXSTYLE, tool);
        }
        on_taskbar(h, false);
    }
}
pub fn back(h: HWND) {
    unsafe {
        let style = GetWindowLongPtrW(h, GWL_EXSTYLE);
        SetWindowLongPtrW(h, GWL_EXSTYLE, style & !(WS_EX_TOOLWINDOW.0 as isize));
        on_taskbar(h, true);
    }
}

unsafe extern "system" fn seen(_: HWINEVENTHOOK, event: u32, h: HWND, object: i32, child: i32, _: u32, _: u32) {
    unsafe {
        if object != OBJID_WINDOW.0 || child != 0 || !HIDING.load(SeqCst) || GetAncestor(h, GA_ROOT) != h {
            return;
        }
        let mut r = RECT::default();
        let _ = GetWindowRect(h, &mut r);
        let (w, tall) = (r.right - r.left, r.bottom - r.top);
        if event == EVENT_OBJECT_CREATE {
            // Before it is shown for the first time, so that nothing flashes.
            if OPENING.load(SeqCst) && w > 0 {
                let _ = SetWindowPos(h, None, left() - w.max(1000) - 400, r.top, 0, 0, SWP_NOACTIVATE | SWP_NOSIZE | SWP_NOZORDER);
            }
            return;
        }
        if !IsWindowVisible(h).as_bool() || w < 40 || tall < 40 {
            return;
        }
        // A large window that nobody here has asked for: somebody has opened it, and it is theirs until they close it.
        let theirs = !OPENING.load(SeqCst) && !CALL.load(SeqCst) && w >= 560 && tall >= 480;
        if !theirs {
            away(h, None);
            if let Some(t) = TELL.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
                let _ = t.send(Cmd::Watch);
            }
        } else {
            HIDING.store(false, SeqCst);
        }
    }
}
/// Hear of every window of this process. There is one listener, which moves on when the process is another one.
pub fn watch(pid: u32) {
    if pid == 0 || WATCHED.swap(pid, SeqCst) == pid {
        return;
    }
    crate::util::thread("phone windows", move || unsafe {
        let a = SetWinEventHook(EVENT_OBJECT_CREATE, EVENT_OBJECT_CREATE, None, Some(seen), pid, 0, WINEVENT_OUTOFCONTEXT);
        let b = SetWinEventHook(EVENT_OBJECT_SHOW, EVENT_OBJECT_SHOW, None, Some(seen), pid, 0, WINEVENT_OUTOFCONTEXT);
        // Looks now and then whether it is still wanted.
        let timer = SetTimer(None, 0, 5000, None);
        let mut m = MSG::default();
        while WATCHED.load(SeqCst) == pid && GetMessageW(&mut m, None, 0, 0).as_bool() {
            DispatchMessageW(&m);
        }
        let _ = KillTimer(None, timer);
        let _ = (UnhookWinEvent(a), UnhookWinEvent(b));
    });
}
pub fn unwatch() {
    WATCHED.store(0, SeqCst);
    HIDING.store(false, SeqCst);
}

const BANNERS: &str = r"Software\Microsoft\Windows\CurrentVersion\Notifications\Settings\Microsoft.YourPhone_8wekyb3d8bbwe!App";
/// The two switches of Windows for the banners and the sound of Phone Link. Its notifications stay on, or there would be
/// nothing to read. What they were before is written down, and comes back.
pub fn hush(on: bool) {
    let note = data_dir().join("phone banners.txt");
    let root = HKEY_CURRENT_USER;
    if on {
        if !note.exists() {
            let was = format!("{}\n{}", reg_u32(root, BANNERS, "ShowBanner").map_or("-".into(), |v| v.to_string()), reg_text(root, BANNERS, "SoundFile").map_or("-".into(), |s| format!("={s}")));
            if std::fs::write(&note, was).is_err() {
                return;
            }
        }
        let _ = reg_set_u32(root, BANNERS, "ShowBanner", 0);
        let _ = reg_set_text(root, BANNERS, "SoundFile", "");
    } else if let Ok(was) = std::fs::read_to_string(&note) {
        let mut l = was.lines();
        match l.next().and_then(|v| v.parse().ok()) {
            Some(v) => drop(reg_set_u32(root, BANNERS, "ShowBanner", v)),
            None => reg_delete(root, BANNERS, "ShowBanner"),
        }
        match l.next().and_then(|s| s.strip_prefix('=')) {
            Some(s) => drop(reg_set_text(root, BANNERS, "SoundFile", s)),
            None => reg_delete(root, BANNERS, "SoundFile"),
        }
        let _ = std::fs::remove_file(note);
    }
}
/// Whether Windows lets apps make calls: for all, for this user, and for Phone Link.
pub fn may_call() -> bool {
    const PLACE: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\phoneCall";
    let own = format!(r"{PLACE}\Microsoft.YourPhone_8wekyb3d8bbwe");
    let denied = |root: HKEY, at: &str| reg_text(root, at, "Value").is_some_and(|v| v.eq_ignore_ascii_case("Deny"));
    !denied(HKEY_LOCAL_MACHINE, PLACE) && !denied(HKEY_CURRENT_USER, PLACE) && !denied(HKEY_CURRENT_USER, &own)
}
