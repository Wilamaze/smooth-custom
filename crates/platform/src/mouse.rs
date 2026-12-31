//! What the mouse does, wherever it is, for the effects around the pointer. Windows sends it along as raw input, so
//! nothing waits for us, as it would with a hook. Nothing is written down or kept.
use crate::util::thread;
use crate::Post;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::*;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Did {
    Down { right: bool },
    Up,
    Wheel,
    Move,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Event {
    pub did: Did,
    pub at: (i32, i32),
}
/// Fast mice tell a thousand times a second where they are. A screen shows a part of that.
const EACH: Duration = Duration::from_millis(6);
static THREAD: AtomicU32 = AtomicU32::new(0);
static MOVES: AtomicBool = AtomicBool::new(false);
static TO: Mutex<Option<Post<Event>>> = Mutex::new(None);

/// `moves`: also when it only moves.
pub fn start(to: Post<Event>, moves: bool) {
    MOVES.store(moves, Relaxed);
    if TO.lock().unwrap_or_else(|e| e.into_inner()).replace(to).is_none() {
        thread("mouse", run);
    }
}
pub fn stop() {
    if TO.lock().unwrap_or_else(|e| e.into_inner()).take().is_some() {
        let id = THREAD.load(Relaxed);
        if id != 0 {
            unsafe {
                let _ = PostThreadMessageW(id, WM_QUIT, WPARAM(0), LPARAM(0));
            }
        }
    }
}
fn wanted() -> bool {
    TO.lock().unwrap_or_else(|e| e.into_inner()).is_some()
}
fn tell(did: Did) {
    let to = TO.lock().unwrap_or_else(|e| e.into_inner()).clone();
    if let Some(to) = to {
        to(Event { did, at: crate::util::cursor() });
    }
}

fn run() {
    unsafe {
        let Ok(own) = GetModuleHandleW(None) else { return };
        let class = w!("SmoothMouse");
        RegisterClassW(&WNDCLASSW { hInstance: own.into(), lpszClassName: class, lpfnWndProc: Some(hear), ..Default::default() });
        let Ok(h) = CreateWindowExW(WINDOW_EX_STYLE(0), class, None, WINDOW_STYLE(0), 0, 0, 0, 0, Some(HWND_MESSAGE), None, Some(own.into()), None) else { return };
        THREAD.store(GetCurrentThreadId(), Relaxed);
        let one = |flags, to| RAWINPUTDEVICE { usUsagePage: 1, usUsage: 2, dwFlags: flags, hwndTarget: to };
        let _ = RegisterRawInputDevices(&[one(RIDEV_INPUTSINK, h)], size_of::<RAWINPUTDEVICE>() as u32);
        let mut m = MSG::default();
        // It may have been called off before there was anybody to tell.
        while wanted() && GetMessageW(&mut m, None, 0, 0).0 > 0 {
            DispatchMessageW(&m);
        }
        THREAD.store(0, Relaxed);
        let _ = RegisterRawInputDevices(&[one(RIDEV_REMOVE, HWND::default())], size_of::<RAWINPUTDEVICE>() as u32);
        let _ = DestroyWindow(h);
    }
    // Wanted again in the meantime.
    if wanted() {
        run();
    }
}
unsafe extern "system" fn hear(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    thread_local!(static LAST: std::cell::Cell<Option<Instant>> = const { std::cell::Cell::new(None) });
    if m == WM_INPUT {
        let mut r = RAWINPUT::default();
        let mut n = size_of::<RAWINPUT>() as u32;
        let got = unsafe { GetRawInputData(HRAWINPUT(l.0 as _), RID_INPUT, Some(&mut r as *mut _ as _), &mut n, size_of::<RAWINPUTHEADER>() as u32) };
        if got != u32::MAX && r.header.dwType == RIM_TYPEMOUSE.0 {
            let b = unsafe { r.data.mouse.Anonymous.Anonymous.usButtonFlags } as u32;
            let did = |f: u32| b & f != 0;
            if did(RI_MOUSE_LEFT_BUTTON_DOWN) || did(RI_MOUSE_RIGHT_BUTTON_DOWN) {
                tell(Did::Down { right: did(RI_MOUSE_RIGHT_BUTTON_DOWN) });
            } else if did(RI_MOUSE_LEFT_BUTTON_UP) || did(RI_MOUSE_RIGHT_BUTTON_UP) {
                tell(Did::Up);
            } else if did(RI_MOUSE_WHEEL) {
                tell(Did::Wheel);
            } else if b == 0 && MOVES.load(Relaxed) && LAST.get().is_none_or(|t| t.elapsed() >= EACH) {
                LAST.set(Some(Instant::now()));
                tell(Did::Move);
            }
        }
    }
    unsafe { DefWindowProcW(h, m, w, l) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::UI::Input::KeyboardAndMouse::*;
    /// Moves the mouse of the PC it runs on.
    #[test]
    #[ignore]
    fn windows_tells_what_the_mouse_does() {
        let (tx, rx) = std::sync::mpsc::channel();
        for moves in [false, true] {
            let tx = tx.clone();
            start(std::sync::Arc::new(move |e| drop(tx.send(e))), moves);
            std::thread::sleep(Duration::from_millis(300));
            let send = |flags, dx| unsafe {
                let i = INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dx, dwFlags: flags, ..Default::default() } } };
                SendInput(&[i], size_of::<INPUT>() as i32);
                std::thread::sleep(Duration::from_millis(30));
            };
            send(MOUSEEVENTF_MOVE, 5);
            send(MOUSEEVENTF_MIDDLEDOWN, 0);
            send(MOUSEEVENTF_MIDDLEUP, 0);
            send(MOUSEEVENTF_WHEEL, 0);
            std::thread::sleep(Duration::from_millis(200));
            let got: Vec<Did> = rx.try_iter().map(|e: Event| e.did).collect();
            println!("{moves}: {got:?}");
            assert_eq!((got.contains(&Did::Move), got.contains(&Did::Wheel)), (moves, true));
            stop();
            std::thread::sleep(Duration::from_millis(200));
            send(MOUSEEVENTF_MOVE, -5);
            assert!(rx.try_iter().next().is_none(), "it goes on listening");
        }
    }
}
