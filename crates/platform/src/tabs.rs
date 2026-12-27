//! Finds the tab of a browser in which something plays, and goes there. Windows only says which browser it is and what is
//! playing; the tabs are found by their names, the way a screen reader finds them. Only the strip with the tabs is looked
//! at, never the pages, and only when somebody opens the list or clicks on it.
use crate::discord::{pattern, wake};
use crate::util::process_path;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::*;

/// What browsers are called in the media controls, and their programs.
const BROWSERS: [(&str, &str); 10] = [
    ("msedge", "msedge"),
    ("vivaldi", "vivaldi"),
    ("brave", "brave"),
    ("opera", "opera"),
    ("thorium", "thorium"),
    ("chromium", "chrome"),
    ("chrome", "chrome"),
    ("firefox", "firefox"),
    ("308046b0af4a39cb", "firefox"),
    ("zen", "zen"),
];
fn program(app: &str) -> Option<&'static str> {
    let app = app.to_lowercase();
    BROWSERS.iter().find(|b| if b.0.len() < 4 { app.starts_with(b.0) } else { app.contains(b.0) }).map(|b| b.1)
}
/// Whether that is a browser, going by its name in the media controls.
pub fn browser(app: &str) -> bool {
    program(app).is_some()
}

/// Whether a tab or a window with that name shows what is called `title`.
fn shows(name: &str, title: &str) -> bool {
    let plain = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
    let title = plain(title);
    title.chars().count() > 1 && plain(name).contains(&title)
}

struct Search(&'static str, Vec<HWND>);
unsafe extern "system" fn each(h: HWND, l: LPARAM) -> BOOL {
    unsafe {
        let s = &mut *(l.0 as *mut Search);
        let mut pid = 0;
        GetWindowThreadProcessId(h, Some(&mut pid));
        let its = |p: String| p.rsplit('\\').next().is_some_and(|n| n.to_lowercase().trim_end_matches(".exe") == s.0);
        if IsWindowVisible(h).as_bool() && GetWindowTextLengthW(h) > 0 && process_path(pid).is_some_and(its) {
            s.1.push(h);
        }
        true.into()
    }
}
fn windows_of(program: &'static str) -> Vec<HWND> {
    let mut s = Search(program, vec![]);
    unsafe {
        let _ = EnumWindows(Some(each), LPARAM(&mut s as *mut Search as isize));
    }
    s.1
}
fn title_of(w: HWND) -> String {
    let mut b = [0u16; 512];
    let n = unsafe { GetWindowTextW(w, &mut b) };
    String::from_utf16_lossy(&b[..n as usize])
}

struct Tab {
    e: IUIAutomationElement,
    name: String,
    /// It says itself that it is a tab.
    sure: bool,
}
/// What could be the tabs of a window. `drawn`: the browser draws its tabs as a page of its own, so one page further in.
fn tabs(a: &IUIAutomation, w: HWND, drawn: bool) -> Result<Vec<Tab>> {
    unsafe {
        let ask = a.CreateCacheRequest()?;
        for p in [UIA_NamePropertyId, UIA_ControlTypePropertyId, UIA_BoundingRectanglePropertyId] {
            ask.AddProperty(p)?;
        }
        let all = a.ControlViewCondition()?;
        let mut next = std::collections::VecDeque::from([(a.ElementFromHandle(w)?, 0, 0)]);
        let (mut out, mut n) = (vec![], 0);
        let end = Instant::now() + Duration::from_millis(1500);
        while let Some((e, depth, pages)) = next.pop_front() {
            let Ok(list) = e.FindAllBuildCache(TreeScope_Children, &all, &ask) else { continue };
            for i in 0..list.Length().unwrap_or(0) {
                let Ok(c) = list.GetElement(i) else { continue };
                let kind = c.CachedControlType().unwrap_or_default();
                let page = kind == UIA_DocumentControlTypeId;
                if page && pages >= drawn as i32 {
                    // The page itself is nobody's business.
                    continue;
                }
                let name = c.CachedName().map(|n| n.to_string()).unwrap_or_default();
                let high = c.CachedBoundingRectangle().map_or(0, |r| r.bottom - r.top);
                if !name.is_empty() && (kind == UIA_TabItemControlTypeId || drawn && !page && (6..=140).contains(&high)) {
                    out.push(Tab { e: c.clone(), name, sure: kind == UIA_TabItemControlTypeId });
                }
                n += 1;
                if depth < 40 {
                    next.push_back((c, depth + 1, pages + page as i32));
                }
            }
            if n > 6000 || Instant::now() > end {
                break;
            }
        }
        Ok(out)
    }
}
/// The tab with that title among the windows of a browser. The innermost of those that only look like one comes first: it is
/// what somebody would click on.
fn find(a: &IUIAutomation, program: &'static str, title: &str) -> Option<(HWND, Tab)> {
    let drawn = program == "vivaldi";
    for round in 0..if drawn { 5 } else { 1 } {
        if round > 0 {
            // It takes a moment until it describes itself.
            std::thread::sleep(Duration::from_millis(350));
        }
        for w in windows_of(program) {
            if drawn && round == 0 {
                unsafe {
                    let _ = EnumChildWindows(Some(w), Some(wake), LPARAM(0));
                }
            }
            let mut all: Vec<Tab> = tabs(a, w, drawn).unwrap_or_default().into_iter().filter(|t| shows(&t.name, title)).collect();
            if let Some(i) = all.iter().position(|t| t.sure) {
                return Some((w, all.swap_remove(i)));
            }
            if let Some(t) = all.pop() {
                return Some((w, t));
            }
        }
    }
    None
}

fn settled(w: HWND, title: &str, ms: u64) -> bool {
    let end = Instant::now() + Duration::from_millis(ms);
    loop {
        if shows(&title_of(w), title) {
            return true;
        }
        if Instant::now() > end {
            return false;
        }
        std::thread::sleep(Duration::from_millis(40));
    }
}
/// Press on it with the mouse, if it can be seen, and put the pointer back.
fn click(w: HWND, e: &IUIAutomationElement) {
    unsafe {
        let Ok(r) = e.CurrentBoundingRectangle() else { return };
        // The left part: at the right end is the button that closes it.
        let at = POINT { x: r.left + (r.right - r.left) * 2 / 5, y: (r.top + r.bottom) / 2 };
        if r.right <= r.left || GetAncestor(WindowFromPoint(at), GA_ROOT) != w {
            return;
        }
        let mut was = POINT::default();
        let _ = GetCursorPos(&mut was);
        let _ = SetCursorPos(at.x, at.y);
        let press = |f| INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dwFlags: f, ..Default::default() } } };
        SendInput(&[press(MOUSEEVENTF_LEFTDOWN), press(MOUSEEVENTF_LEFTUP)], size_of::<INPUT>() as i32);
        std::thread::sleep(Duration::from_millis(60));
        let _ = SetCursorPos(was.x, was.y);
    }
}

fn automation() -> Option<IUIAutomation> {
    unsafe { CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok() }
}
/// Bring the tab to the front in which `title` plays. Takes a moment, so call it on a thread of its own. `false`: there is
/// none, and nothing was done.
pub fn go(app: &str, title: &str) -> bool {
    let Some(program) = program(app) else { return false };
    // It may be the one that is open anyway.
    if let Some(w) = windows_of(program).into_iter().find(|w| shows(&title_of(*w), title)) {
        crate::wins::activate(w.0 as isize);
        return true;
    }
    let Some(a) = automation() else { return false };
    let Some((w, tab)) = find(&a, program, title) else { return false };
    crate::wins::activate(w.0 as isize);
    unsafe {
        let done = pattern::<IUIAutomationSelectionItemPattern>(&tab.e, UIA_SelectionItemPatternId).is_some_and(|p| p.Select().is_ok())
            || pattern::<IUIAutomationInvokePattern>(&tab.e, UIA_InvokePatternId).is_some_and(|p| p.Invoke().is_ok())
            || pattern::<IUIAutomationLegacyIAccessiblePattern>(&tab.e, UIA_LegacyIAccessiblePatternId).is_some_and(|p| p.DoDefaultAction().is_ok());
        if !(done && settled(w, title, 700)) {
            std::thread::sleep(Duration::from_millis(150));
            // What was found before may have moved.
            let tab = find(&a, program, title).filter(|f| f.0 == w).map_or(tab, |f| f.1);
            click(w, &tab.e);
            settled(w, title, 700);
        }
    }
    true
}
/// Whether there is still a tab with that title.
pub fn there(app: &str, title: &str) -> bool {
    let Some(program) = program(app) else { return false };
    windows_of(program).into_iter().any(|w| shows(&title_of(w), title)) || automation().is_some_and(|a| find(&a, program, title).is_some())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn knows_browsers_and_titles() {
        assert_eq!(program("MSEdge"), Some("msedge"));
        assert_eq!(program("Vivaldi.AB12CD"), Some("vivaldi"));
        assert_eq!(program("Chrome"), Some("chrome"));
        assert_eq!(program("308046B0AF4A39CB"), Some("firefox"));
        assert!(!browser("AppleInc.AppleMusicWin_nzyj5cx40ttqa!App") && !browser("SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify") && !browser("Discord.exe"));
        assert!(shows("(3) How  to bake Bread - YouTube - Audio playing", "How to bake bread"));
        assert!(!shows("How to bake bread - YouTube", "How to bake a cake") && !shows("anything", "") && !shows("a", "a"));
    }

    /// Needs Edge, or the browser whose program is in `SMOOTH_BROWSER`. Three pages in one window; it has to go to each of
    /// them by its title.
    #[test]
    #[ignore]
    fn goes_to_the_right_tab() {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        let dir = std::env::temp_dir().join(format!("smooth-tabs-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let pages: Vec<String> = ["First song", "Second song", "Third song"]
            .iter()
            .enumerate()
            .map(|(i, t)| {
                let p = dir.join(format!("{i}.html"));
                // The titles of the others are on the page, too. That must not count.
                std::fs::write(&p, format!("<!doctype html><title>({i}) {t} - Player</title><p>First song</p><button>Second song</button><a href='#'>Third song</a>")).unwrap();
                format!("file:///{}", p.display().to_string().replace('\\', "/"))
            })
            .collect();
        let edge = [r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe", r"C:\Program Files\Microsoft\Edge\Application\msedge.exe"].map(String::from);
        let edge = std::env::var("SMOOTH_BROWSER").ok().into_iter().chain(edge).find(|p| std::path::Path::new(p).exists()).expect("no browser");
        let app = edge.rsplit('\\').next().unwrap().trim_end_matches(".exe").to_string();
        let mut run = std::process::Command::new(&edge).arg(format!("--user-data-dir={}", dir.join("user").display())).args(["--no-first-run", "--no-default-browser-check"]).args(&pages).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn().unwrap();
        let ours = || windows_of(program(&app).unwrap()).into_iter().map(title_of).find(|t| t.contains(" - Player")).unwrap_or_default();
        let end = Instant::now() + Duration::from_secs(40);
        while ours().is_empty() && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(300));
        }
        std::thread::sleep(Duration::from_secs(3));
        let mut said = vec![];
        for t in ["Second song", "First song", "Third song", "Second song"] {
            let there = there(&app, t);
            let went = go(&app, t);
            std::thread::sleep(Duration::from_millis(500));
            let now = ours();
            said.push((t, there, went, now.contains(t), now));
        }
        let none = go(&app, "No such song");
        let _ = run.kill();
        let _ = std::fs::remove_dir_all(&dir);
        println!("{said:?} {none}");
        assert!(said.iter().all(|s| s.1 && s.2 && s.3) && !none, "{said:?} {none}");
    }
}
