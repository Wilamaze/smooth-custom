//! The buttons of Discord for the microphone and the sound, pressed the way a screen reader presses them. So Discord itself
//! is muted and shows it, whatever microphone it uses. Nothing in Discord is changed, and nothing else in its window is read.
use crate::util::process_path;
use crate::Post;
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Voice {
    pub muted: bool,
    pub deaf: bool,
    /// There is a button to hang up.
    pub connected: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cmd {
    Mute,
    Deafen,
}

impl Voice {
    /// What Discord makes of a press. Whoever hears nothing says nothing either; asking for the microphone back brings the
    /// sound back as well. `silent`: the microphone was off before the sound was.
    fn after(self, c: Cmd, silent: bool) -> Voice {
        match (c, self.deaf) {
            (Cmd::Mute, true) => Voice { muted: false, deaf: false, ..self },
            (Cmd::Mute, false) => Voice { muted: !self.muted, ..self },
            (Cmd::Deafen, false) => Voice { muted: true, deaf: true, ..self },
            (Cmd::Deafen, true) => Voice { muted: silent, deaf: false, ..self },
        }
    }
}

/// What the buttons are called: while off, and while on. Some versions keep the name and say that it is on.
const MUTE: [&str; 2] = ["Mute", "Unmute"];
const DEAFEN: [&str; 2] = ["Deafen", "Undeafen"];
const LEAVE: &str = "Disconnect";

/// Among the names, in the order of the page, the two that stand next to each other at the bottom left.
fn pair(names: &[String]) -> Option<(usize, usize)> {
    let is = |n: &str, of: [&str; 2]| of.iter().any(|o| n.eq_ignore_ascii_case(o));
    (1..names.len()).find(|i| is(&names[i - 1], MUTE) && is(&names[*i], DEAFEN)).map(|i| (i - 1, i))
}

struct Buttons {
    window: HWND,
    mute: IUIAutomationElement,
    deafen: IUIAutomationElement,
    leave: Option<IUIAutomationElement>,
}

struct Search(String, Vec<HWND>);
unsafe extern "system" fn each(h: HWND, l: LPARAM) -> BOOL {
    unsafe {
        let s = &mut *(l.0 as *mut Search);
        let mut pid = 0;
        GetWindowThreadProcessId(h, Some(&mut pid));
        if GetWindowTextLengthW(h) > 0 && process_path(pid).is_some_and(|p| p.eq_ignore_ascii_case(&s.0)) {
            s.1.push(h);
        }
        true.into()
    }
}
fn windows_of(exe: &str) -> Vec<HWND> {
    let mut s = Search(exe.into(), vec![]);
    unsafe {
        let _ = EnumWindows(Some(each), LPARAM(&mut s as *mut Search as isize));
    }
    s.1
}
/// The page in a window begins to describe itself once somebody asks for it in this way.
unsafe extern "system" fn wake(h: HWND, _: LPARAM) -> BOOL {
    unsafe {
        let _ = SendMessageTimeoutW(h, WM_GETOBJECT, WPARAM(0), LPARAM(1), SMTO_ABORTIFHUNG, 200, None);
        true.into()
    }
}

fn find(a: &IUIAutomation, exe: &str) -> Option<Buttons> {
    for window in windows_of(exe) {
        let found = (|| -> Result<Option<Buttons>> {
            unsafe {
                let _ = EnumChildWindows(Some(window), Some(wake), LPARAM(0));
                let root = a.ElementFromHandle(window)?;
                let named = |n: &str| a.CreatePropertyCondition(UIA_NamePropertyId, &VARIANT::from(BSTR::from(n)));
                let mut any = named(MUTE[0])?;
                for n in [MUTE[1], DEAFEN[0], DEAFEN[1], LEAVE] {
                    any = a.CreateOrCondition(&any, &named(n)?)?;
                }
                let all = root.FindAll(TreeScope_Descendants, &any)?;
                let list: Vec<_> = (0..all.Length()?).filter_map(|i| all.GetElement(i).ok()).filter(|e| usable(e)).collect();
                let names: Vec<String> = list.iter().map(|e| e.CurrentName().map(|n| n.to_string()).unwrap_or_default()).collect();
                let leave = names.iter().position(|n| n.eq_ignore_ascii_case(LEAVE)).map(|i| list[i].clone());
                Ok(pair(&names).map(|(m, d)| Buttons { window, mute: list[m].clone(), deafen: list[d].clone(), leave }))
            }
        })();
        if let Ok(Some(b)) = found {
            return Some(b);
        }
    }
    None
}
fn pattern<T: Interface>(e: &IUIAutomationElement, id: UIA_PATTERN_ID) -> Option<T> {
    unsafe { e.GetCurrentPattern(id).ok()?.cast().ok() }
}
/// Words that only stand there cannot be pressed.
fn usable(e: &IUIAutomationElement) -> bool {
    pattern::<IUIAutomationTogglePattern>(e, UIA_TogglePatternId).is_some() || pattern::<IUIAutomationInvokePattern>(e, UIA_InvokePatternId).is_some()
}
fn press(e: &IUIAutomationElement) -> Result<()> {
    unsafe {
        if let Some(t) = pattern::<IUIAutomationTogglePattern>(e, UIA_TogglePatternId) {
            return t.Toggle();
        }
        if let Some(i) = pattern::<IUIAutomationInvokePattern>(e, UIA_InvokePatternId) {
            return i.Invoke();
        }
        pattern::<IUIAutomationLegacyIAccessiblePattern>(e, UIA_LegacyIAccessiblePatternId).ok_or(Error::from(E_NOINTERFACE))?.DoDefaultAction()
    }
}
fn on(e: &IUIAutomationElement, names: [&str; 2]) -> Result<bool> {
    unsafe {
        if e.CurrentName()?.to_string().eq_ignore_ascii_case(names[1]) {
            return Ok(true);
        }
        Ok(match pattern::<IUIAutomationTogglePattern>(e, UIA_TogglePatternId) {
            Some(t) => t.CurrentToggleState()? == ToggleState_On,
            // STATE_SYSTEM_PRESSED or CHECKED
            None => pattern::<IUIAutomationLegacyIAccessiblePattern>(e, UIA_LegacyIAccessiblePatternId).is_some_and(|l| l.CurrentState().is_ok_and(|s| s & 0x18 != 0)),
        })
    }
}
fn read(b: &Buttons) -> Result<Voice> {
    // One that has been taken off the page does not answer any more.
    let connected = b.leave.as_ref().is_some_and(|e| unsafe { e.CurrentName() }.is_ok_and(|n| n.to_string().eq_ignore_ascii_case(LEAVE)));
    Ok(Voice { muted: on(&b.mute, MUTE)?, deaf: on(&b.deafen, DEAFEN)?, connected })
}
fn hidden(w: HWND) -> bool {
    unsafe { !IsWindowVisible(w).as_bool() || IsIconic(w).as_bool() }
}

/// Tells how the buttons stand, `None` while they cannot be found. Runs until the sender is dropped.
pub fn start(exe: String, post: Post<Option<Voice>>) -> Sender<Cmd> {
    let (tx, rx) = channel();
    crate::util::thread("discord", move || {
        let Ok(a) = (unsafe { CoCreateInstance::<_, IUIAutomation>(&CUIAutomation, None, CLSCTX_INPROC_SERVER) }) else { return };
        let mut buttons: Option<Buttons> = None;
        let mut told: Option<Option<Voice>> = None;
        // After a press: what it should be like, and until when to believe that more than what is read.
        let mut hoped: Option<(Voice, Instant)> = None;
        // Whether the microphone was off before the sound was.
        let mut silent = false;
        let (mut looked, mut tries) = (None::<Instant>, 0u32);
        let mut cmd: Option<Cmd> = None;
        loop {
            // It takes a moment until the page describes itself; later on there is no need to hurry.
            let pause = Duration::from_millis(if tries < 8 { 900 } else { 8_000 });
            if buttons.is_none() && (cmd.is_some() || looked.is_none_or(|t| t.elapsed() >= pause)) {
                buttons = find(&a, &exe);
                (looked, tries) = (Some(Instant::now()), tries + 1);
            }
            let mut now = buttons.as_ref().and_then(|b| read(b).ok());
            let lost = now.is_none() || now.is_some_and(|v| !v.connected) && looked.is_none_or(|t| t.elapsed() > Duration::from_secs(3));
            if buttons.is_some() && lost {
                // The page was drawn anew.
                buttons = find(&a, &exe);
                looked = Some(Instant::now());
                now = buttons.as_ref().and_then(|b| read(b).ok());
            }
            if let (Some(c), Some(b), Some(v)) = (cmd.take(), &buttons, now) {
                let v = hoped.map_or(v, |h| h.0);
                let e = if c == Cmd::Mute { &b.mute } else { &b.deafen };
                let next = v.after(c, silent);
                if c == Cmd::Deafen && !v.deaf {
                    silent = v.muted;
                }
                if press(e).is_ok() {
                    // A window that is not on the screen does not keep its description up to date.
                    let trust = if hidden(b.window) { Duration::from_secs(3600) } else { Duration::from_millis(1200) };
                    hoped = Some((next, Instant::now() + trust));
                } else {
                    buttons = None;
                }
            }
            if let (Some(v), Some((h, until))) = (now, &mut hoped) {
                // On the screen again: what is read counts, after a moment.
                if buttons.as_ref().is_some_and(|b| !hidden(b.window)) {
                    *until = (*until).min(Instant::now() + Duration::from_millis(1200));
                }
                h.connected = v.connected;
                if v == *h || Instant::now() >= *until {
                    hoped = None;
                }
            }
            let tell = now.map(|v| hoped.map_or(v, |h| h.0));
            if told != Some(tell) {
                told = Some(tell);
                post(tell);
            }
            cmd = match rx.recv_timeout(Duration::from_millis(if hoped.is_some() { 300 } else { 1000 })) {
                Ok(c) => Some(c),
                Err(RecvTimeoutError::Timeout) => None,
                Err(_) => return,
            };
        }
    });
    tx
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn finds_the_two_that_belong_together() {
        let p = |v: &[&str]| pair(&v.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        assert_eq!(p(&["Mute", "Deafen"]), Some((0, 1)));
        // The menu of somebody else can say the same.
        assert_eq!(p(&["Mute", "Mute", "Deafen"]), Some((1, 2)));
        assert_eq!(p(&["Unmute", "Undeafen"]), Some((0, 1)));
        assert_eq!(p(&["Mute"]), None);
        assert_eq!(p(&["Deafen", "Mute"]), None);
        assert_eq!(p(&["Disconnect", "Mute", "Deafen"]), Some((1, 2)));
        assert_eq!(p(&[]), None);
    }

    #[test]
    fn knows_what_a_press_does() {
        let v = |muted, deaf| Voice { muted, deaf, connected: true };
        assert_eq!(v(false, false).after(Cmd::Mute, false), v(true, false));
        assert_eq!(v(false, false).after(Cmd::Deafen, false), v(true, true));
        assert_eq!(v(true, true).after(Cmd::Deafen, true), v(true, false));
        assert_eq!(v(true, true).after(Cmd::Deafen, false), v(false, false));
        assert_eq!(v(true, true).after(Cmd::Mute, false), v(false, false));
    }

    /// Needs Edge, which shows pages the way Discord does. Two buttons like those of Discord have to be found, pressed and read.
    #[test]
    #[ignore]
    fn presses_buttons_in_a_page() {
        let dir = std::env::temp_dir().join(format!("smooth-page-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let page = dir.join("page.html");
        std::fs::write(&page, r#"<!doctype html><title>Page</title><p>Mute</p><button aria-label="Mute">x</button><p>some</p><button aria-label="Disconnect" onclick="this.remove()">z</button>
            <div><button role="switch" aria-label="Mute" aria-checked="false" onclick="t(this)">m</button>
            <button role="switch" aria-label="Deafen" aria-checked="false" onclick="t(this)">d</button></div>
            <script>function t(b){b.setAttribute('aria-checked', b.getAttribute('aria-checked') != 'true')}</script>"#).unwrap();
        let edge = [r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe", r"C:\Program Files\Microsoft\Edge\Application\msedge.exe"].into_iter().find(|p| std::path::Path::new(p).exists()).expect("no Edge");
        let mut run = std::process::Command::new(edge)
            .args([format!("--app=file:///{}", page.display().to_string().replace('\\', "/")), format!("--user-data-dir={}", dir.join("user").display()), "--no-first-run".into(), "--no-default-browser-check".into()])
            .spawn()
            .unwrap();
        let (tx, rx) = channel();
        let to = start(edge.into(), std::sync::Arc::new(move |v| drop(tx.send(v))));
        let expect = |want: Voice| {
            let end = Instant::now() + Duration::from_secs(40);
            let mut last = None;
            while Instant::now() < end {
                if let Ok(v) = rx.recv_timeout(Duration::from_millis(500)) {
                    println!("{v:?}");
                    last = v;
                }
                if last == Some(want) {
                    return;
                }
            }
            panic!("wanted {want:?}, got {last:?}");
        };
        expect(Voice { connected: true, ..Default::default() });
        to.send(Cmd::Mute).unwrap();
        expect(Voice { muted: true, deaf: false, connected: true });
        // Not only hoped for, but there.
        std::thread::sleep(Duration::from_secs(3));
        while let Ok(v) = rx.try_recv() {
            assert_eq!(v, Some(Voice { muted: true, deaf: false, connected: true }));
        }
        to.send(Cmd::Mute).unwrap();
        expect(Voice { connected: true, ..Default::default() });
        drop(to);
        let _ = run.kill();
        let _ = std::fs::remove_dir_all(&dir);
    }
}
