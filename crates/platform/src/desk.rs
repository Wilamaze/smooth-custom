//! The desktop: a right click on an empty part of it, and what can be done there.
//!
//! The hook only looks at the right button, and only takes a click that lands on the desktop itself. Whether something
//! lies there is asked outside of it, so the mouse never waits. If there is an icon, Windows gets the click after all.
use crate::util::thread;
use crate::Post;
use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, AtomicU8, Ordering::Relaxed};
use std::sync::mpsc::{channel, Sender};
use std::sync::Mutex;
use std::time::Duration;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Storage::EnhancedStorage::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::DataExchange::*;
use windows::Win32::System::Ole::*;
use windows::Win32::System::Registry::HKEY_CURRENT_USER;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::Common::ITEMIDLIST;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sort {
    Name,
    Size,
    Kind,
    Changed,
}
/// How the icons are shown at the moment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Look {
    pub size: i32,
    pub auto: bool,
    pub grid: bool,
    pub icons: bool,
    pub sort: Option<Sort>,
    /// There are files to paste.
    pub files: bool,
}
impl Default for Look {
    fn default() -> Look {
        Look { size: 48, auto: false, grid: true, icons: true, sort: None, files: false }
    }
}
/// An empty place on the desktop was clicked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Click {
    pub x: i32,
    pub y: i32,
    pub look: Look,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Do {
    Size(i32),
    Auto(bool),
    Grid(bool),
    Icons,
    Sort(Sort),
    Refresh,
    Paste,
    Folder,
    Text,
    Terminal,
    /// The menu of Windows, at that place.
    Windows(i32, i32),
}

/// Marks our own clicks.
const OURS: usize = 0x5300_4445;
static THREAD: AtomicU32 = AtomicU32::new(0);
/// The click that was taken: still down, let go already, or down and answered. The last one is still ours when it is
/// let go: Windows would open its menu for that alone.
static TAKEN: AtomicU8 = AtomicU8::new(NONE);
const NONE: u8 = 0;
const DOWN: u8 = 1;
const UP: u8 = 2;
const KEPT: u8 = 3;

thread_local! {
    static ASK: Cell<Option<Sender<POINT>>> = const { Cell::new(None) };
}

/// Is that the desktop, whatever lies on it?
fn on_desktop(p: POINT) -> bool {
    unsafe {
        let h = WindowFromPoint(p);
        let mut b = [0u16; 16];
        let n = GetClassNameW(GetAncestor(h, GA_ROOT), &mut b) as usize;
        matches!(String::from_utf16_lossy(&b[..n]).as_str(), "Progman" | "WorkerW")
    }
}
unsafe extern "system" fn hook(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        if code == HC_ACTION as i32 && matches!(w.0 as u32, WM_RBUTTONDOWN | WM_RBUTTONUP) {
            let m = &*(l.0 as *const MSLLHOOKSTRUCT);
            if m.dwExtraInfo != OURS {
                if w.0 as u32 == WM_RBUTTONDOWN {
                    let held = |k: VIRTUAL_KEY| GetAsyncKeyState(k.0 as i32) < 0;
                    // With Shift it is the menu of Windows that is wanted.
                    if !held(VK_SHIFT) && !held(VK_LBUTTON) && on_desktop(m.pt) {
                        let ask = ASK.take();
                        let sent = ask.as_ref().is_some_and(|a| a.send(m.pt).is_ok());
                        ASK.set(ask);
                        if sent {
                            TAKEN.store(DOWN, Relaxed);
                            return LRESULT(1);
                        }
                    }
                } else if TAKEN.compare_exchange(DOWN, UP, Relaxed, Relaxed).is_ok() || TAKEN.compare_exchange(KEPT, NONE, Relaxed, Relaxed).is_ok() {
                    return LRESULT(1);
                }
            }
        }
        CallNextHookEx(None, code, w, l)
    }
}
fn button(flags: MOUSE_EVENT_FLAGS) -> INPUT {
    INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dwFlags: flags, dwExtraInfo: OURS, ..Default::default() } } }
}
/// Give Windows the click that was taken from it. The button may still be down; then Windows sees by itself when it is let go.
fn give_back() {
    let up = TAKEN.swap(NONE, Relaxed) == UP;
    let both = [button(MOUSEEVENTF_RIGHTDOWN), button(MOUSEEVENTF_RIGHTUP)];
    unsafe { SendInput(&both[..if up { 2 } else { 1 }], size_of::<INPUT>() as i32) };
}

/// Listen for clicks. Does nothing if it already does.
pub fn start(post: Post<Click>) {
    if THREAD.load(Relaxed) != 0 {
        return;
    }
    let (ask, asked) = channel::<POINT>();
    thread("desk", move || {
        let ui: Option<IUIAutomation> = unsafe { CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER) }.ok();
        // The first time Explorer takes a while to answer. Nobody waits for that one.
        let _ = (look(), ui.as_ref().map(|ui| empty(ui, POINT::default())));
        while let Ok(p) = asked.recv() {
            match ui.as_ref().is_some_and(|ui| empty(ui, p)) {
                true => {
                    if TAKEN.compare_exchange(DOWN, KEPT, Relaxed, Relaxed).is_err() {
                        TAKEN.store(NONE, Relaxed);
                    }
                    post(Click { x: p.x, y: p.y, look: look() });
                }
                false => give_back(),
            }
        }
    });
    let (tx, rx) = channel();
    thread("desk hook", move || unsafe {
        ASK.set(Some(ask));
        let h = SetWindowsHookExW(WH_MOUSE_LL, Some(hook), None, 0);
        THREAD.store(GetCurrentThreadId(), Relaxed);
        let _ = tx.send(());
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() {}
        if let Ok(h) = h {
            let _ = UnhookWindowsHookEx(h);
        }
        ASK.set(None);
        THREAD.store(0, Relaxed);
    });
    let _ = rx.recv_timeout(Duration::from_secs(1));
}
pub fn stop() {
    let t = THREAD.load(Relaxed);
    if t != 0 {
        unsafe {
            let _ = PostThreadMessageW(t, WM_QUIT, WPARAM(0), LPARAM(0));
        }
        for _ in 0..50 {
            if THREAD.load(Relaxed) == 0 {
                break;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
    }
}

/// Nothing lies there. When it cannot be told, Windows gets the click.
fn empty(ui: &IUIAutomation, p: POINT) -> bool {
    unsafe {
        let kind = ui.ElementFromPoint(p).and_then(|e| e.CurrentControlType());
        #[cfg(debug_assertions)]
        eprintln!("on the desktop at {}, {}: {kind:?}", p.x, p.y);
        let Ok(kind) = kind else { return false };
        kind == UIA_ListControlTypeId || kind == UIA_PaneControlTypeId
    }
}
/// The view of the desktop that Explorer shows.
fn view() -> Result<IShellView> {
    unsafe {
        let all: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_ALL)?;
        let mut h = 0;
        let d = all.FindWindowSW(&VARIANT::from(CSIDL_DESKTOP as i32), &VARIANT::default(), SWC_DESKTOP, &mut h, SWFO_NEEDDISPATCH)?;
        let from: IServiceProvider = d.cast()?;
        let b: IShellBrowser = from.QueryService(&SID_STopLevelBrowser)?;
        b.QueryActiveShellView()
    }
}
const SORTS: [(Sort, PROPERTYKEY); 4] = [(Sort::Name, PKEY_ItemNameDisplay), (Sort::Size, PKEY_Size), (Sort::Kind, PKEY_ItemTypeText), (Sort::Changed, PKEY_DateModified)];
fn look() -> Look {
    let files = unsafe { IsClipboardFormatAvailable(CF_HDROP.0 as u32) }.is_ok();
    let icons = crate::util::reg_u32(HKEY_CURRENT_USER, r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "HideIcons") != Some(1);
    let base = Look { files, icons, ..Default::default() };
    (|| unsafe {
        let f: IFolderView2 = view()?.cast()?;
        let (mut mode, mut size) = (FOLDERVIEWMODE(0), 0);
        f.GetViewModeAndIconSize(&mut mode, &mut size)?;
        let flags = f.GetCurrentFolderFlags()?;
        let mut by = [SORTCOLUMN::default()];
        let sort = f.GetSortColumns(&mut by).ok().and_then(|_| SORTS.iter().find(|s| s.1 == by[0].propkey)).map(|s| s.0);
        Ok::<_, Error>(Look { size, auto: flags & FWF_AUTOARRANGE.0 as u32 != 0, grid: flags & FWF_SNAPTOGRID.0 as u32 != 0, sort, ..base })
    })()
    .unwrap_or(base)
}

pub fn folder() -> Option<PathBuf> {
    crate::apps::known_dir(&FOLDERID_Desktop).map(Into::into)
}
/// A name that is still free: `New folder`, `New folder (2)` and so on.
fn free(dir: &Path, name: &str, end: &str) -> PathBuf {
    (1..).map(|n| dir.join(if n == 1 { format!("{name}{end}") } else { format!("{name} ({n}){end}") })).find(|p| !p.exists()).unwrap_or_default()
}
/// One at a time, away from what draws.
pub fn act(what: Do) {
    static BUSY: Mutex<()> = Mutex::new(());
    thread("desk act", move || {
        let _one = BUSY.lock();
        let _ = run(what);
    });
}
fn run(what: Do) -> Result<()> {
    unsafe {
        let flag = |f: FOLDERFLAGS, on: bool| view()?.cast::<IFolderView2>()?.SetCurrentFolderFlags(f.0 as u32, if on { f.0 as u32 } else { 0 });
        match what {
            Do::Size(n) => view()?.cast::<IFolderView2>()?.SetViewModeAndIconSize(FVM_ICON, n),
            Do::Auto(on) => flag(FWF_AUTOARRANGE, on),
            Do::Grid(on) => flag(FWF_SNAPTOGRID, on),
            Do::Icons => {
                // What the line in the menu of Windows does.
                const TOGGLE: usize = 0x7402;
                let v = view()?.GetWindow()?;
                PostMessageW(Some(v), WM_COMMAND, WPARAM(TOGGLE), LPARAM(0))
            }
            Do::Sort(by) => {
                let key = SORTS.iter().find(|s| s.0 == by).map(|s| s.1).unwrap_or_default();
                // The newest and the largest first, names from A to Z.
                let direction = if matches!(by, Sort::Name | Sort::Kind) { SORT_ASCENDING } else { SORT_DESCENDING };
                view()?.cast::<IFolderView2>()?.SetSortColumns(&[SORTCOLUMN { propkey: key, direction }])
            }
            Do::Refresh => view()?.Refresh(),
            Do::Paste => paste(),
            Do::Folder | Do::Text => {
                let dir = folder().ok_or(E_FAIL)?;
                let made = if what == Do::Folder {
                    let p = free(&dir, "New folder", "");
                    std::fs::create_dir(&p).map(|_| p)
                } else {
                    let p = free(&dir, "New Text Document", ".txt");
                    std::fs::File::create_new(&p).map(|_| p)
                };
                rename(&made.map_err(|_| E_FAIL)?)
            }
            Do::Terminal => {
                let dir = folder().unwrap_or_default().to_string_lossy().into_owned();
                if !crate::util::run("wt.exe", &format!("-d \"{dir}\""), false) {
                    crate::util::run("powershell.exe", &format!("-NoExit -Command Set-Location -LiteralPath '{}'", dir.replace('\'', "''")), false);
                }
                Ok(())
            }
            Do::Windows(x, y) => {
                // Ours has to be gone first, or it would get the click.
                std::thread::sleep(Duration::from_millis(140));
                SetCursorPos(x, y)?;
                let key = |up: bool| INPUT {
                    r#type: INPUT_KEYBOARD,
                    Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VK_SHIFT, dwFlags: if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) }, ..Default::default() } },
                };
                SendInput(&[key(false), button(MOUSEEVENTF_RIGHTDOWN), button(MOUSEEVENTF_RIGHTUP)], size_of::<INPUT>() as i32);
                std::thread::sleep(Duration::from_millis(60));
                SendInput(&[key(true)], size_of::<INPUT>() as i32);
                Ok(())
            }
        }
    }
}
/// Let the user name what has just been made, as Explorer does.
fn rename(p: &Path) -> Result<()> {
    unsafe {
        let name = HSTRING::from(p);
        SHChangeNotify(if p.is_dir() { SHCNE_MKDIR } else { SHCNE_CREATE }, SHCNF_PATHW, Some(name.as_ptr() as _), None);
        let _ = SetForegroundWindow(FindWindowW(w!("Progman"), None)?);
        let mut all: *mut ITEMIDLIST = std::ptr::null_mut();
        SHParseDisplayName(&name, None, &mut all, 0, None)?;
        let v = view()?;
        let how = SVSI_SELECT.0 | SVSI_EDIT.0 | SVSI_DESELECTOTHERS.0 | SVSI_ENSUREVISIBLE.0 | SVSI_FOCUSED.0;
        // Explorer needs a moment to notice it.
        let mut done = Err(E_FAIL.into());
        for _ in 0..12 {
            std::thread::sleep(Duration::from_millis(70));
            done = v.SelectItem(ILFindLastID(all), how as u32);
            if done.is_ok() && v.cast::<IFolderView>().and_then(|f| f.ItemCount(SVGIO_SELECTION)).is_ok_and(|n| n > 0) {
                break;
            }
        }
        CoTaskMemFree(Some(all as _));
        done
    }
}
fn paste() -> Result<()> {
    unsafe {
        // It may ask something, and its windows want a thread of the old kind.
        CoUninitialize();
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let dir = folder().ok_or(E_FAIL)?;
        let Some((files, cut)) = crate::clipboard::files() else { return Ok(()) };
        let to: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(dir.as_path()), None)?;
        let op: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_ALL)?;
        // A copy of something that is there already gets a name of its own.
        let same = files.iter().all(|f| Path::new(f).parent() == Some(dir.as_path()));
        op.SetOperationFlags(if same && !cut { FOF_ALLOWUNDO | FOF_RENAMEONCOLLISION } else { FOF_ALLOWUNDO })?;
        if same && cut {
            return Ok(());
        }
        for f in &files {
            let Ok(item) = SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(f.as_str()), None) else { continue };
            if cut { op.MoveItem(&item, &to, None, None)? } else { op.CopyItem(&item, &to, None, None)? }
        }
        op.PerformOperations()?;
        if cut && !op.GetAnyOperationsAborted()?.as_bool() {
            crate::clipboard::clear();
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_new_folder_gets_a_free_name() {
        let d = std::env::temp_dir().join(format!("desk-{}", std::process::id()));
        std::fs::create_dir_all(d.join("New folder")).unwrap();
        assert_eq!(free(&d, "New folder", ""), d.join("New folder (2)"));
        std::fs::create_dir(d.join("New folder (2)")).unwrap();
        assert_eq!(free(&d, "New folder", ""), d.join("New folder (3)"));
        assert_eq!(free(&d, "New Text Document", ".txt"), d.join("New Text Document.txt"));
        let _ = std::fs::remove_dir_all(d);
    }
    /// Needs the desktop of a real Explorer.
    #[test]
    #[ignore]
    fn the_real_desktop_tells_how_it_looks() {
        let v = std::thread::spawn(|| unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let v = view().map(|_| look());
            println!("{v:?}");
            v.is_ok()
        });
        assert!(v.join().unwrap());
    }
}
