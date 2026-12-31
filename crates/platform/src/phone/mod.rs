//! Phone Link, which stays out of sight and does the talking to the iPhone. Everything that depends on how it is built is in
//! this file. It is not changed in any way: its window is moved off the screen and read the way a screen reader does it,
//! and nothing is pressed or typed unless the very control for it is there. No key is ever sent, for those would go to
//! whatever somebody is working in.
mod calls;
mod sight;

pub use calls::{Health, Live, Stage, CANCEL};
pub use sight::may_call;
use calls::Reading;
use crate::discord::pattern;
use crate::util::process_path;
use crate::Post;
use smooth_core::book::Book;
use smooth_core::phone::{self, addressed, clean, message, same, Part, Said, Thread};
use std::sync::atomic::Ordering::SeqCst;
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Diagnostics::ToolHelp::*;
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::System::Threading::{OpenProcess, TerminateProcess, PROCESS_TERMINATE};
use windows::Win32::UI::Shell::{ApplicationActivationManager, IApplicationActivationManager, AO_NOERRORUI};
use windows::Win32::UI::WindowsAndMessaging::*;

/// What Phone Link calls its own controls. These do not depend on the language.
const CHATS: &str = "CVSListView";
const BOX: &str = "InputTextBox";
const SEND: &str = "SendMessageButton";
const BODY: &str = "MessageBody";
/// For the report only.
const OTHERS: [&str; 6] = ["NewMessageButton", "ContactSuggestionsBox", "MessageNavButton", "CallsNavButton", "NotificationsNavButton", "PhotosNavButton"];

#[derive(Clone, Debug)]
pub enum Cmd {
    /// Is it there? It is started if not.
    Look,
    Threads,
    Open(String),
    Send(String, String),
    /// Somebody, their number, and what to tell them.
    SendNew(String, String, String),
    /// Get its window ready, so that nobody has to wait for it later.
    Ready,
    Health,
    /// Look for the phone again.
    Refresh,
    /// Read all contacts, bit by bit.
    Contacts,
    /// Ask Phone Link for these letters.
    Find(String),
    Call(String),
    /// Press something of the call that is there.
    Hold(Part),
    Key(char),
    /// Something has opened, or somebody is calling: see whether there is a call.
    Watch,
    /// It is not needed any more.
    Stop,
    /// Bring its window back for somebody who wants to see it.
    Show,
    /// Try everything that can be tried without telling anybody anything, and write down how it went.
    Check,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct State {
    pub running: bool,
    /// Its window, while it is off the screen.
    pub parked: isize,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Outcome {
    /// The message is in the chat, and Phone Link says that it was sent.
    Sent,
    /// The button was pressed, but nobody has confirmed it.
    Unsure,
    Failed(String),
}
#[derive(Clone, Debug)]
pub enum Event {
    State(State),
    Threads(std::result::Result<Vec<Thread>, String>),
    Chat(String, std::result::Result<Vec<Said>, String>),
    Sent(String, Outcome),
    Report(String),
    Health(Health),
    /// What was found for these letters, and how many milliseconds that took.
    Found(String, Vec<(String, String, String)>, u32),
    /// All contacts; `false` as long as there may be more.
    Book(Book, bool),
    /// How it is with the call.
    Call(Live),
    /// Nothing was dialed, for that reason.
    NoCall(String),
    /// A button of the call did not work.
    Stuck(String),
}
type Did<T> = std::result::Result<T, String>;

/// Which program it is. In a test that is another one.
#[derive(Clone)]
struct Target {
    program: String,
    /// How its title begins, if that matters.
    title: String,
    app: Option<&'static str>,
    /// Also when somebody has it open.
    always: bool,
}

fn running(program: &str) -> bool {
    pid(program) != 0
}
fn pid(program: &str) -> u32 {
    unsafe {
        let Ok(s) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return 0 };
        let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut more = Process32FirstW(s, &mut e).is_ok();
        let mut found = 0;
        while more && found == 0 {
            let n = e.szExeFile.iter().position(|c| *c == 0).unwrap_or(0);
            if String::from_utf16_lossy(&e.szExeFile[..n]).eq_ignore_ascii_case(program) {
                found = e.th32ProcessID;
            }
            more = Process32NextW(s, &mut e).is_ok();
        }
        let _ = CloseHandle(s);
        found
    }
}

struct Search<'a>(&'a Target, Option<(HWND, i64)>);
unsafe extern "system" fn each(h: HWND, l: LPARAM) -> BOOL {
    unsafe {
        let s = &mut *(l.0 as *mut Search);
        let n = GetWindowTextLengthW(h);
        if n == 0 || !IsWindowVisible(h).as_bool() || !GetWindow(h, GW_OWNER).unwrap_or_default().is_invalid() {
            return true.into();
        }
        let mut pid = 0;
        GetWindowThreadProcessId(h, Some(&mut pid));
        let own = process_path(pid).is_some_and(|p| p.rsplit('\\').next().is_some_and(|f| f.eq_ignore_ascii_case(&s.0.program)));
        let mut title = vec![0u16; n as usize + 1];
        let n = GetWindowTextW(h, &mut title).max(0) as usize;
        if own && String::from_utf16_lossy(&title[..n]).starts_with(&s.0.title) {
            // The largest is the one with everything in it. Minimized ones are small, but have a place to go back to.
            let mut p = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
            let r = if GetWindowPlacement(h, &mut p).is_ok() { p.rcNormalPosition } else { RECT::default() };
            let area = (r.right - r.left) as i64 * (r.bottom - r.top) as i64;
            if s.1.is_none_or(|x| area > x.1) {
                s.1 = Some((h, area));
            }
        }
        true.into()
    }
}
fn window(t: &Target) -> Option<HWND> {
    let mut s = Search(t, None);
    unsafe {
        let _ = EnumWindows(Some(each), LPARAM(&mut s as *mut Search as isize));
    }
    s.1.map(|x| x.0)
}

struct Engine {
    to: Target,
    ui: Option<IUIAutomation>,
    /// As long as this is held, its background part has a reason to stay.
    hold: Option<IUnknown>,
    /// The window, and where it was before.
    parked: Option<(HWND, RECT)>,
    /// What we have typed into the box for names.
    asked: String,
    /// The window with the buttons of the call.
    call: Option<HWND>,
    /// How often it did not react in a row.
    stuck: u32,
}
/// Waits until there is something, but not forever.
fn until<T>(ms: u64, mut f: impl FnMut() -> Option<T>) -> Option<T> {
    let end = Instant::now() + Duration::from_millis(ms);
    loop {
        if let Some(x) = f() {
            return Some(x);
        }
        if Instant::now() >= end {
            return None;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}
fn failed(e: Error) -> String {
    let m = e.message();
    if m.trim().is_empty() { format!("Phone Link did not answer ({:08x})", e.code().0) } else { m.trim().trim_end_matches('.').into() }
}

impl Engine {
    fn new(to: Target) -> Engine {
        Engine { to, ui: None, hold: None, parked: None, asked: String::new(), call: None, stuck: 0 }
    }
    /// In its place, and awake? One that hangs is started again, but never during a call.
    fn tend(&mut self) {
        let Some((h, _)) = self.parked else { return };
        unsafe {
            if !IsWindow(Some(h)).as_bool() {
                return;
            }
            self.stuck = if IsHungAppWindow(h).as_bool() { self.stuck + 1 } else { 0 };
            if self.stuck < 3 || self.to.always || sight::CALL.load(SeqCst) {
                return self.park(h);
            }
            self.stuck = 0;
            if let Ok(p) = OpenProcess(PROCESS_TERMINATE, false, pid(&self.to.program)) {
                let _ = TerminateProcess(p, 0);
                let _ = CloseHandle(p);
            }
        }
        (self.parked, self.ui, self.hold) = (None, None, None);
        until(3000, || (!running(&self.to.program)).then_some(()));
        self.wake();
    }
    /// In the background, as Windows itself starts it for a notification. No window comes with that.
    fn wake(&mut self) -> bool {
        if running(&self.to.program) {
            return true;
        }
        self.hold = None;
        if let Some(class) = self.to.app.and_then(crate::apps::listener) {
            self.hold = unsafe { CoCreateInstance(&class, None, CLSCTX_LOCAL_SERVER) }.ok();
        }
        until(4000, || running(&self.to.program).then_some(())).is_some()
    }
    /// Its window, off the screen. It is opened if there is none.
    fn window(&mut self) -> Did<HWND> {
        let h = match window(&self.to) {
            // Where somebody is using it, it stays. It can be read there just as well.
            Some(h) if !self.to.always && self.parked.is_none_or(|p| p.0 != h) && !unsafe { IsIconic(h) }.as_bool() => {
                sight::HIDING.store(false, SeqCst);
                return Ok(h);
            }
            Some(h) => h,
            None => {
                let app = self.to.app.ok_or("Phone Link is not open")?;
                let front = unsafe { GetForegroundWindow() };
                // In the background first: then its window can be caught before it is seen.
                self.wake();
                sight::watch(pid(&self.to.program));
                std::thread::sleep(Duration::from_millis(60));
                sight::HIDING.store(true, SeqCst);
                sight::OPENING.store(true, SeqCst);
                let go = || unsafe {
                    let m: IApplicationActivationManager = CoCreateInstance(&ApplicationActivationManager, None, CLSCTX_ALL)?;
                    m.ActivateApplication(&HSTRING::from(app), None, AO_NOERRORUI)
                };
                let h = go().map_err(|_| "Phone Link could not be started".to_string()).and_then(|_| until(20_000, || window(&self.to)).ok_or("Phone Link did not open".to_string()));
                if let Ok(h) = h {
                    self.park(h);
                    // It may put itself back once while it starts.
                    std::thread::sleep(Duration::from_millis(250));
                    self.park(h);
                }
                sight::OPENING.store(false, SeqCst);
                let h = h?;
                unsafe {
                    if GetForegroundWindow() == h && !front.is_invalid() {
                        let _ = SetForegroundWindow(front);
                    }
                    // Windows does not always allow that. Nobody may go on typing into something that can't be seen: a
                    // window that is minimized hands the keyboard back, and `park` opens it again without taking it.
                    if GetForegroundWindow() == h {
                        let _ = ShowWindow(h, SW_MINIMIZE);
                        std::thread::sleep(Duration::from_millis(120));
                    }
                }
                h
            }
        };
        self.park(h);
        Ok(h)
    }
    /// Off the screen, but open: one that is minimized has no lines in its lists. It never gets the keyboard for that.
    fn park(&mut self, h: HWND) {
        unsafe {
            let mut r = RECT::default();
            let small = IsIconic(h).as_bool();
            if small {
                let _ = ShowWindow(h, SW_SHOWNOACTIVATE);
            }
            let _ = GetWindowRect(h, &mut r);
            let (left, top) = (GetSystemMetrics(SM_XVIRTUALSCREEN), GetSystemMetrics(SM_YVIRTUALSCREEN));
            if self.parked.is_none_or(|p| p.0 != h) {
                let was = if r.right > left && r.bottom > top { r } else { RECT::default() };
                self.parked = Some((h, was));
            }
            let (w, tall) = ((r.right - r.left).max(1000), (r.bottom - r.top).max(760));
            sight::away(h, Some((w, tall)));
            if !self.to.always {
                sight::watch(pid(&self.to.program));
                sight::HIDING.store(true, SeqCst);
            }
        }
    }
    /// Back to where it was, or into the middle of the screen. `front`: somebody wants to use it.
    fn unpark(&mut self, front: bool) {
        sight::HIDING.store(false, SeqCst);
        let Some((h, was)) = self.parked.take() else { return };
        unsafe {
            if !IsWindow(Some(h)).as_bool() {
                return;
            }
            let (w, tall) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
            let r = if was.right - was.left > 200 { was } else { RECT { left: w / 2 - 550, top: tall / 2 - 400, right: w / 2 + 550, bottom: tall / 2 + 400 } };
            let _ = SetWindowPos(h, Some(HWND_TOP), r.left, r.top, r.right - r.left, r.bottom - r.top, if front { SET_WINDOW_POS_FLAGS(0) } else { SWP_NOACTIVATE });
            sight::back(h);
            if front {
                let _ = SetForegroundWindow(h);
            } else {
                let _ = ShowWindow(h, SW_SHOWMINNOACTIVE);
            }
        }
    }

    fn ui(&mut self) -> Did<IUIAutomation> {
        if self.ui.is_none() {
            self.ui = unsafe { CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER) }.ok();
        }
        self.ui.clone().ok_or("Windows does not let Gumdrop read other windows".into())
    }
    fn root(&mut self) -> Did<(IUIAutomation, IUIAutomationElement)> {
        let h = self.window()?;
        let a = self.ui()?;
        unsafe {
            // A page has to be asked first. Others do not mind.
            let _ = EnumChildWindows(Some(h), Some(crate::discord::wake), LPARAM(0));
            let root = a.ElementFromHandle(h).map_err(failed)?;
            Ok((a, root))
        }
    }
}
fn by_id(a: &IUIAutomation, id: &str) -> Option<IUIAutomationCondition> {
    unsafe { a.CreatePropertyCondition(UIA_AutomationIdPropertyId, &VARIANT::from(BSTR::from(id))) }.ok()
}
fn one(a: &IUIAutomation, root: &IUIAutomationElement, id: &str) -> Option<IUIAutomationElement> {
    unsafe { root.FindFirst(TreeScope_Descendants, &by_id(a, id)?) }.ok()
}
fn many(root: &IUIAutomationElement, c: &IUIAutomationCondition) -> Vec<IUIAutomationElement> {
    unsafe {
        let Ok(all) = root.FindAll(TreeScope_Descendants, c) else { return vec![] };
        (0..all.Length().unwrap_or(0)).filter_map(|i| all.GetElement(i).ok()).collect()
    }
}
fn items(a: &IUIAutomation, root: &IUIAutomationElement) -> Vec<IUIAutomationElement> {
    unsafe { a.CreatePropertyCondition(UIA_ControlTypePropertyId, &VARIANT::from(UIA_ListItemControlTypeId.0)) }.map(|c| many(root, &c)).unwrap_or_default()
}
fn name(e: &IUIAutomationElement) -> String {
    unsafe { e.CurrentName() }.map(|n| n.to_string()).unwrap_or_default()
}
/// What an element says, or what is in it does.
fn words(a: &IUIAutomation, e: &IUIAutomationElement) -> String {
    let own = name(e);
    if !own.trim().is_empty() {
        return own;
    }
    unsafe { a.CreatePropertyCondition(UIA_ControlTypePropertyId, &VARIANT::from(UIA_TextControlTypeId.0)) }.map(|c| many(e, &c).iter().map(name).collect::<Vec<_>>().join("")).unwrap_or_default()
}
fn written(e: &IUIAutomationElement) -> Option<String> {
    Some(unsafe { pattern::<IUIAutomationValuePattern>(e, UIA_ValuePatternId)?.CurrentValue() }.ok()?.to_string())
}
fn write(e: &IUIAutomationElement, t: &str) -> bool {
    pattern::<IUIAutomationValuePattern>(e, UIA_ValuePatternId).is_some_and(|v| unsafe { v.SetValue(&BSTR::from(t)) }.is_ok())
}

/// How many lines are read at once. The list only has those near what can be seen.
const MOST: usize = 40;

impl Engine {
    fn rows(&mut self) -> Did<(IUIAutomation, IUIAutomationElement, Vec<(IUIAutomationElement, Thread)>)> {
        let (a, root) = self.root()?;
        let list = until(12_000, || one(&a, &root, CHATS).filter(|l| !items(&a, l).is_empty())).ok_or("The list of chats was not found in Phone Link")?;
        let all = items(&a, &list);
        let known: Vec<_> = all.into_iter().filter_map(|e| Some((e.clone(), phone::thread(&name(&e))?))).take(MOST).collect();
        if known.is_empty() {
            return Err("Chats can only be read while Phone Link is in English".into());
        }
        Ok((a, root, known))
    }
    fn threads(&mut self) -> Did<Vec<Thread>> {
        Ok(self.rows()?.2.into_iter().map(|r| r.1).collect())
    }
    /// Go to this chat, and be sure that it is the one.
    fn enter(&mut self, who: &str) -> Did<(IUIAutomation, IUIAutomationElement, IUIAutomationElement)> {
        let (a, root, rows) = self.rows()?;
        let mut fit = rows.iter().filter(|r| r.1.who == who);
        let (Some(row), None) = (fit.next(), fit.next()) else { return Err("This chat was not found, or there are two with that name".into()) };
        let there = |a: &IUIAutomation, root: &IUIAutomationElement| one(a, root, BOX).filter(|b| addressed(&name(b), who));
        if there(&a, &root).is_none() {
            let done = unsafe {
                match pattern::<IUIAutomationSelectionItemPattern>(&row.0, UIA_SelectionItemPatternId) {
                    // The line can be chosen while another page is shown, such as that for a new message.
                    Some(s) if !s.CurrentIsSelected().is_ok_and(|x| x.as_bool()) => s.Select().is_ok(),
                    _ => pattern::<IUIAutomationInvokePattern>(&row.0, UIA_InvokePatternId).is_some_and(|i| i.Invoke().is_ok()),
                }
            };
            if !done {
                return Err("The chat could not be opened".into());
            }
        }
        let b = until(6000, || there(&a, &root)).ok_or("Phone Link did not show this chat")?;
        Ok((a, root, b))
    }
    fn said(a: &IUIAutomation, root: &IUIAutomationElement) -> Vec<Said> {
        let Some(c) = by_id(a, BODY) else { return vec![] };
        let Ok(up) = (unsafe { a.ControlViewWalker() }) else { return vec![] };
        let line = |e: &IUIAutomationElement| unsafe {
            let mut at = e.clone();
            for _ in 0..8 {
                at = up.GetParentElement(&at).ok()?;
                if at.CurrentControlType().ok()? == UIA_ListItemControlTypeId {
                    return Some(name(&at));
                }
            }
            None
        };
        many(root, &c).iter().filter_map(|e| message(&line(e)?, &words(a, e))).collect()
    }
    fn chat(&mut self, who: &str) -> Did<Vec<Said>> {
        let (a, root, _) = self.enter(who)?;
        // The lines come a moment after the box. When two looks agree, they are all there.
        let mut last = vec![];
        let all = until(5000, || {
            let now = Self::said(&a, &root);
            let settled = !now.is_empty() && now == last;
            last = now;
            settled.then(|| last.clone())
        });
        Ok(all.unwrap_or(last))
    }
    fn send(&mut self, who: &str, text: &str) -> Outcome {
        let go = |s: &mut Self| -> Did<(IUIAutomation, IUIAutomationElement, usize)> {
            let (a, root, b) = s.enter(who)?;
            let old = written(&b).ok_or("The box for the message was not found")?;
            if !clean(&old).is_empty() {
                return Err("There is unsent text in Phone Link. Send or delete it there first".into());
            }
            let fits = |x: &Said| x.mine && same(&x.text, text);
            let before = Self::said(&a, &root).iter().filter(|x| fits(x)).count();
            if !write(&b, text) {
                return Err("The message could not be written".into());
            }
            // Once more, right before it goes: this chat, these words, and a button that works.
            let clear = |why: &str| {
                if one(&a, &root, BOX).is_some_and(|b| addressed(&name(&b), who) && written(&b).is_some_and(|w| same(&w, text))) {
                    write(&b, "");
                }
                why.to_string()
            };
            let button = until(3000, || one(&a, &root, SEND).filter(|e| unsafe { e.CurrentIsEnabled() }.is_ok_and(|x| x.as_bool()))).ok_or_else(|| clear("The button to send was not found"))?;
            let now = one(&a, &root, BOX).filter(|b| addressed(&name(b), who) && written(b).is_some_and(|w| same(&w, text)));
            if now.is_none() {
                return Err("Something changed in Phone Link, so nothing was sent".into());
            }
            let press = pattern::<IUIAutomationInvokePattern>(&button, UIA_InvokePatternId).ok_or_else(|| clear("The button to send can't be pressed"))?;
            // From here on nobody can say that nothing was sent.
            let _ = unsafe { press.Invoke() };
            Ok((a, root, before))
        };
        let (a, root, before) = match go(self) {
            Ok(x) => x,
            Err(e) => return Outcome::Failed(e),
        };
        let there = until(15_000, || (Self::said(&a, &root).iter().filter(|x| x.mine && x.sent && same(&x.text, text)).count() > before).then_some(()));
        if there.is_some() { Outcome::Sent } else { Outcome::Unsure }
    }

    /// Everything that can be found out without changing anything on the phone. No names, no numbers, no messages.
    fn check(&mut self) -> String {
        let mut out = vec![];
        let ms = |t: Instant| t.elapsed().as_millis();
        out.push(format!("Gumdrop {}", env!("CARGO_PKG_VERSION")));
        out.push(format!("Windows language: {}", crate::util::ui_language()));
        let was = running(&self.to.program);
        out.push(format!("Phone Link running before: {was}"));
        out.push(format!("Listens to notifications: {}", self.to.app.and_then(crate::apps::listener).is_some()));
        let t = Instant::now();
        out.push(format!("Runs in the background: {} after {} ms", self.wake(), ms(t)));
        out.push(format!("Has a window without being opened: {}", window(&self.to).is_some()));
        let front = unsafe { GetForegroundWindow() };
        let t = Instant::now();
        let h = self.window();
        out.push(match &h {
            Ok(_) => format!("Window off the screen: yes after {} ms", ms(t)),
            Err(e) => format!("Window off the screen: no, {e}"),
        });
        std::thread::sleep(Duration::from_millis(600));
        out.push(format!("Your window kept the keyboard: {}", unsafe { GetForegroundWindow() } == front));
        if let Ok(h) = h {
            unsafe {
                let mut r = RECT::default();
                let _ = GetWindowRect(h, &mut r);
                let mut c = [0u16; 128];
                let n = GetClassNameW(h, &mut c).max(0) as usize;
                out.push(format!("Window: {} at {},{} size {}x{} scale {}", String::from_utf16_lossy(&c[..n]), r.left, r.top, r.right - r.left, r.bottom - r.top, windows::Win32::UI::HiDpi::GetDpiForWindow(h)));
            }
        }
        if let Ok((a, root)) = self.root() {
            let t = Instant::now();
            for id in [CHATS, BOX, SEND, BODY].iter().chain(&OTHERS) {
                out.push(format!("  {id}: {}", if one(&a, &root, id).is_some() { "found" } else { "not found" }));
            }
            out.push(format!("Looked for controls: {} ms", ms(t)));
            let t = Instant::now();
            match self.threads() {
                Ok(v) => out.push(format!("Chats read: {} after {} ms", v.len(), ms(t))),
                Err(e) => out.push(format!("Chats read: no, {e} ({} ms)", ms(t))),
            }
            // What the controls are, never what they say.
            out.push("Controls:".into());
            if let Ok(c) = unsafe { a.CreateTrueCondition() } {
                let mut seen: Vec<(String, usize)> = vec![];
                for e in many(&root, &c).iter().take(4000) {
                    let get = |r: Result<BSTR>| r.map(|b| b.to_string()).unwrap_or_default();
                    let (id, class) = unsafe { (get(e.CurrentAutomationId()), get(e.CurrentClassName())) };
                    // A name made of digits, or a long one, may be somebody's.
                    let plain = |s: &str| s.len() <= 48 && !s.chars().any(char::is_whitespace) && s.chars().filter(char::is_ascii_digit).count() < 4 && s.is_ascii();
                    let id = if id.is_empty() || !plain(&id) { "-".into() } else { id };
                    let kind = unsafe { e.CurrentControlType() }.map_or(0, |k| k.0);
                    let l = format!("  {kind} {id} {}", if plain(&class) { class.as_str() } else { "-" });
                    match seen.iter_mut().find(|s| s.0 == l) {
                        Some(s) => s.1 += 1,
                        None => seen.push((l, 1)),
                    }
                }
                out.extend(seen.into_iter().map(|(l, n)| format!("{l} x{n}")));
            }
        }
        let h = self.health();
        out.push(format!("Connected: {:?}, trouble: {:?}, calls allowed by Windows: {}", h.connected, h.problem, may_call()));
        let t = Instant::now();
        match self.lookup("a") {
            Ok(v) => out.push(format!("Contacts for one letter: {} after {} ms", v.len(), ms(t))),
            Err(e) => out.push(format!("Contacts for one letter: no, {e} ({} ms)", ms(t))),
        }
        out.push("Calls page:".into());
        match self.calls_page() {
            Ok(v) => out.extend(v),
            Err(e) => out.push(format!("  {e}")),
        }
        let _ = self.threads();
        if self.to.app.is_some() {
            out.push("Notifications:".into());
            out.extend(crate::notify::shapes(phone::is).into_iter().map(|s| format!("  {s}")));
        }
        out.join("\r\n")
    }
}

/// Runs until the sender is dropped. Then its window goes back to where it was.
pub fn start(post: Post<Event>) -> Sender<Cmd> {
    run(Target { program: phone::PROGRAM.into(), title: String::new(), app: Some(phone::APP), always: false }, post)
}
/// Its own banners and sounds are not wanted next to ours.
pub fn hush(on: bool) {
    sight::hush(on);
}
/// A call we are watching.
struct Eye {
    /// As long as nothing can be seen of it, until then.
    until: Instant,
    /// Somebody has dialed, so it matters if nothing comes.
    ours: bool,
    last: Option<Live>,
    gone: u32,
}
fn run(to: Target, post: Post<Event>) -> Sender<Cmd> {
    let (tx, rx) = channel();
    if !to.always {
        sight::tell(Some(tx.clone()));
    }
    crate::util::thread("phone", move || {
        let mut e = Engine::new(to);
        let (mut told, mut next) = (None, Instant::now());
        let mut reading: Option<Reading> = None;
        let mut eye: Option<Eye> = None;
        // If it does not want to run, it is asked less and less often.
        let mut pause = 60;
        loop {
            // Whatever somebody waits for goes first. In between there is a call to look at, or contacts to read.
            let wait = if eye.is_some() { 700 } else if reading.is_some() { 15 } else { 60_000 };
            let cmd = match rx.recv_timeout(Duration::from_millis(wait)) {
                Ok(c) => Some(c),
                Err(RecvTimeoutError::Timeout) if eye.is_some() || reading.is_some() => None,
                Err(RecvTimeoutError::Timeout) => Some(Cmd::Look),
                Err(_) => break,
            };
            match cmd {
                None => {}
                Some(Cmd::Stop) => break,
                Some(Cmd::Look) => {
                    if !running(&e.to.program) && Instant::now() >= next {
                        pause = if e.wake() { 60 } else { (pause * 2).min(1800) };
                        next = Instant::now() + Duration::from_secs(pause);
                    }
                    e.tend();
                }
                Some(Cmd::Ready) => {
                    let _ = e.window();
                }
                Some(Cmd::Health) => post(Event::Health(e.health())),
                Some(Cmd::Refresh) => {
                    e.refresh();
                    std::thread::sleep(Duration::from_millis(1500));
                    post(Event::Health(e.health()));
                }
                Some(Cmd::Contacts) => reading = reading.or_else(|| Some(Reading::new())),
                Some(Cmd::Find(q)) => {
                    let t = Instant::now();
                    if let Ok(v) = e.lookup(&q) {
                        post(Event::Found(q, v, t.elapsed().as_millis() as u32));
                    }
                }
                Some(Cmd::Call(number)) => match e.dial(&number) {
                    Ok(()) => {
                        post(Event::Call(Live { stage: Stage::Asked, ..Default::default() }));
                        eye = Some(Eye { until: Instant::now() + Duration::from_secs(14), ours: true, last: None, gone: 0 });
                    }
                    Err(why) => post(Event::NoCall(why)),
                },
                Some(Cmd::Hold(p)) => match e.hold(p) {
                    Ok(()) if eye.is_none() => eye = Some(Eye { until: Instant::now() + Duration::from_secs(8), ours: false, last: None, gone: 0 }),
                    Ok(()) => {}
                    Err(why) => post(Event::Stuck(why)),
                },
                Some(Cmd::Key(k)) => {
                    if let Err(why) = e.key(k) {
                        post(Event::Stuck(why));
                    }
                }
                Some(Cmd::Watch) => {
                    eye = eye.or_else(|| Some(Eye { until: Instant::now() + Duration::from_secs(20), ours: false, last: None, gone: 0 }));
                }
                Some(Cmd::Threads) => post(Event::Threads(e.threads())),
                Some(Cmd::Open(who)) => {
                    let r = e.chat(&who);
                    post(Event::Chat(who, r));
                }
                Some(Cmd::Send(who, text)) => {
                    let r = e.send(&who, &text);
                    let sent = r == Outcome::Sent;
                    post(Event::Sent(who.clone(), r));
                    if sent {
                        let r = e.chat(&who);
                        post(Event::Chat(who, r));
                    }
                }
                Some(Cmd::SendNew(who, number, text)) => {
                    let r = e.send_new(&who, &number, &text);
                    post(Event::Sent(if who.is_empty() { number } else { who }, r));
                }
                Some(Cmd::Show) => {
                    if e.parked.is_none() {
                        let _ = e.window();
                    }
                    match (e.parked, window(&e.to)) {
                        (None, Some(h)) => unsafe {
                            let _ = SetForegroundWindow(h);
                        },
                        _ => e.unpark(true),
                    }
                }
                Some(Cmd::Check) => post(Event::Report(e.check())),
            }
            if let Some(w) = &mut eye {
                match e.live() {
                    Some(l) => {
                        sight::CALL.store(true, SeqCst);
                        w.gone = 0;
                        if w.last.as_ref() != Some(&l) {
                            post(Event::Call(l.clone()));
                            w.last = Some(l);
                        }
                    }
                    // Between two of its windows there can be a moment without any.
                    None if w.last.is_some() && w.gone < 2 => w.gone += 1,
                    None if w.last.is_some() || Instant::now() > w.until => {
                        let stage = if w.last.is_none() && w.ours { Stage::Unsure } else { Stage::Over };
                        if w.last.is_some() || w.ours {
                            post(Event::Call(Live { stage, ..Default::default() }));
                        }
                        sight::CALL.store(false, SeqCst);
                        eye = None;
                    }
                    None => {}
                }
            } else if let Some(mut r) = reading.take() {
                let before = r.book.people.len();
                let done = e.step(&mut r);
                if done || r.book.people.len() / 25 != before / 25 {
                    post(Event::Book(r.book.clone(), done));
                }
                reading = (!done).then_some(r);
            }
            let parked = e.parked.filter(|p| unsafe { IsWindow(Some(p.0)) }.as_bool());
            if parked.is_none() {
                e.parked = None;
            }
            let now = State { running: running(&e.to.program), parked: parked.map_or(0, |p| p.0 .0 as isize) };
            if told != Some(now) {
                told = Some(now);
                post(Event::State(now));
            }
        }
        sight::unwatch();
        sight::tell(None);
        e.unpark(false);
    });
    tx
}

#[cfg(test)]
mod tests {
    use super::*;
    fn title(h: HWND) -> String {
        let mut b = [0u16; 128];
        let n = unsafe { GetWindowTextW(h, &mut b) }.max(0) as usize;
        String::from_utf16_lossy(&b[..n])
    }
    fn hear_call(rx: &std::sync::mpsc::Receiver<Event>, what: &str, f: &dyn Fn(&Live) -> bool) {
        let t = Instant::now();
        loop {
            match rx.recv_timeout(Duration::from_secs(30)).unwrap_or_else(|_| panic!("{what}: nothing came")) {
                Event::Call(l) if f(&l) => return println!("{what}: {} ms", t.elapsed().as_millis()),
                Event::Call(_) | Event::State(_) => assert!(t.elapsed() < Duration::from_secs(40), "{what}"),
                e => panic!("{what}: {e:?}"),
            }
        }
    }
    /// A page with the same controls stands in for Phone Link.
    #[test]
    #[ignore]
    fn reads_and_answers_a_chat_out_of_sight() {
        let dir = std::env::temp_dir().join(format!("smooth-phone-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let page = dir.join("page.html");
        std::fs::write(&page, r#"<!doctype html><meta charset=utf-8><title>Phone Link</title>
            <div role=listbox id=CVSListView aria-label=Chats></div>
            <div role=list id=pane></div>
            <textarea id=InputTextBox></textarea><button id=SendMessageButton disabled onclick="go()">Send</button>
            <button id=NewMessageButton onclick="fresh()">New message</button><button id=CallsNavButton onclick="calls.hidden = false">Calls (Ctrl+2). No unread items</button>
            <div id=ContactSuggestionsBox role=group aria-label=To hidden><input id=TextBox aria-label=To oninput="look()"><div role=list id=SuggestionsList aria-label=Contacts></div><div role=group id=ContactsScrollViewer aria-label=Chosen></div></div>
            <div id=calls hidden><input aria-label="Search contacts" id=dialbox oninput="calling.disabled = !dialbox.value"><button id=calling aria-label=Call disabled onclick="ring()">Call</button></div>
            <div id=live hidden><p id=time>Calling</p><button id=mute onclick="mute.textContent = mute.textContent == 'Mute' ? 'Unmute' : 'Mute'">Mute</button><button>Use mobile device</button><button onclick="pad.hidden = false">Keypad</button><span id=pad hidden><button onclick="document.title = 'Phone Link 7'">7</button></span><button onclick="live.hidden = true; clearInterval(tick)">End call</button></div>
            <script>
            let all = {'Ann Miller': [['Ann Miller', 'Hi there', 'Received']], 'Tom': [['Tom', 'Lunch?', 'Received']]}, open = 'Tom', lost = false;
            const box = document.getElementById('InputTextBox'), button = document.getElementById('SendMessageButton'), pane = document.getElementById('pane'), list = document.getElementById('CVSListView');
            function rows(){ list.innerHTML = ''; for (const k in all) { const d = document.createElement('div'); d.setAttribute('role', 'option'); d.tabIndex = 0; d.setAttribute('aria-selected', k == open);
                d.setAttribute('aria-label', 'Conversation with ' + k + '. ' + (k == 'Tom' ? 'Unread messages. ' : '') + all[k].at(-1)[1]); d.textContent = k; d.onclick = () => { setTimeout(() => { open = k; show() }, 400) }; list.append(d) } }
            function show(){ rows(); pane.innerHTML = ''; for (const [w, t, s] of all[open]) { const d = document.createElement('div'); d.setAttribute('role', 'listitem');
                d.setAttribute('aria-label', 'Message from ' + w + '. ' + t + '. Dec 30, 2026 4:21 PM - ' + s + '.'); const p = document.createElement('p'); p.id = 'MessageBody'; p.setAttribute('aria-label', t); p.setAttribute('role', 'note'); p.textContent = t; d.append(p); pane.append(d) }
                box.setAttribute('aria-label', 'Send a message from Home, Conversation with ' + open + '.') }
            const book = [['Ann Miller', '(301) 555-0134 (Mobile)'], ['Ann Miller', '(301) 555-0177 (Work)'], ['Zoe Park', '(301) 555-0199 (Mobile)']];
            const whom = document.getElementById('ContactSuggestionsBox'), typed = document.getElementById('TextBox'), hits = document.getElementById('SuggestionsList'), chips = document.getElementById('ContactsScrollViewer');
            const calls = document.getElementById('calls'), dialbox = document.getElementById('dialbox'), calling = document.getElementById('calling'), live = document.getElementById('live'), time = document.getElementById('time'), mute = document.getElementById('mute'), pad = document.getElementById('pad');
            let fit = 0, tick = 0;
            function fresh(){ whom.hidden = false; box.setAttribute('aria-label', 'New conversation'); }
            function look(){ const q = typed.value.toLowerCase(), n = ++fit; setTimeout(() => { if (n != fit) return; hits.innerHTML = '';
                for (const [w, k] of book) if (q && (w.toLowerCase().split(' ').some(x => x.startsWith(q)) || k.replace(/\D/g, '').includes(q))) { const d = document.createElement('div'); d.setAttribute('role', 'listitem'); d.tabIndex = 0;
                    d.innerHTML = '<span>' + w + '</span> <span>' + k + '</span>'; d.onclick = () => { typed.value = ''; hits.innerHTML = ''; const b = document.createElement('button'); b.id = 'RemoveButton'; b.setAttribute('aria-label', 'Remove recipient ' + w + ' - 1 of 1'); b.textContent = 'x'; b.onclick = () => b.remove(); chips.append(b); open = w; all[w] ??= []; }; hits.append(d) } }, 250) }
            function ring(){ document.title = 'Phone Link ' + dialbox.value; dialbox.value = ''; calling.disabled = true; live.hidden = false; let s = 0; setTimeout(() => tick = setInterval(() => time.textContent = '0:0' + s++ % 10, 1000), 1500) }
            box.oninput = () => button.disabled = !box.value;
            function go(){ const t = box.value, k = open; box.value = ''; whom.hidden = true; chips.innerHTML = ''; button.disabled = true; if (t == 'lost') return; setTimeout(() => { all[k].push(['you', t, 'Sent']); show() }, 700) }
            show()</script>"#).unwrap();
        let edge = [r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe", r"C:\Program Files\Microsoft\Edge\Application\msedge.exe"].into_iter().find(|p| std::path::Path::new(p).exists()).expect("no Edge");
        let run = std::process::Command::new(edge)
            .args([format!("--app=file:///{}", page.display().to_string().replace('\\', "/")), format!("--user-data-dir={}", dir.join("user").display()), "--no-first-run".into(), "--no-default-browser-check".into(), "--force-renderer-accessibility".into(), /* A page that nobody sees would fall asleep. */ "--disable-features=CalculateNativeWinOcclusion".into(), "--disable-backgrounding-occluded-windows".into(), "--disable-renderer-backgrounding".into(), "--disable-background-timer-throttling".into()])
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .unwrap();
        struct End(std::process::Child, std::path::PathBuf);
        impl Drop for End {
            fn drop(&mut self) {
                let _ = self.0.kill();
                let _ = self.0.wait();
                let _ = std::fs::remove_dir_all(&self.1);
            }
        }
        let _end = End(run, dir.clone());
        let to = Target { program: "msedge.exe".into(), title: "Phone Link".into(), app: None, always: true };
        until(30_000, || window(&to)).expect("no page");
        std::thread::sleep(Duration::from_secs(3));
        let (tx, rx) = channel();
        let phone = super::run(to.clone(), std::sync::Arc::new(move |e| drop(tx.send(e))));
        let hear = |what: &str, f: &dyn Fn(&Event) -> bool| {
            let t = Instant::now();
            loop {
                let e = rx.recv_timeout(Duration::from_secs(50)).unwrap_or_else(|_| panic!("{what}: nothing came"));
                if f(&e) {
                    println!("{what}: {} ms", t.elapsed().as_millis());
                    return e;
                }
                assert!(matches!(e, Event::State(_)), "{what}: {e:?}");
            }
        };
        let front = unsafe { GetForegroundWindow() };
        phone.send(Cmd::Threads).unwrap();
        let Event::Threads(v) = hear("chats", &|e| matches!(e, Event::Threads(_))) else { return };
        assert_eq!(v, Ok(vec![Thread { who: "Ann Miller".into(), unread: false, preview: "Hi there".into() }, Thread { who: "Tom".into(), unread: true, preview: "Lunch?".into() }]));
        // It is there, but nobody can see it.
        let h = window(&to).unwrap();
        let place = || unsafe {
            let mut r = RECT::default();
            GetWindowRect(h, &mut r).unwrap();
            r
        };
        assert!(place().right <= unsafe { GetSystemMetrics(SM_XVIRTUALSCREEN) }, "{:?}", place());
        phone.send(Cmd::Open("Ann Miller".into())).unwrap();
        let Event::Chat(who, said) = hear("one chat", &|e| matches!(e, Event::Chat(..))) else { return };
        if said.is_err() {
            let mut e = Engine::new(to.clone());
            let (a, root) = e.root().unwrap();
            let list: Vec<_> = items(&a, &root).iter().map(name).collect();
            panic!("{said:?}: the box is called {:?}, {list:?}", one(&a, &root, BOX).map(|b| name(&b)));
        }
        assert_eq!((who.as_str(), said.unwrap().iter().map(|s| (s.mine, s.text.clone())).collect::<Vec<_>>()), ("Ann Miller", vec![(false, "Hi there".to_string())]));
        phone.send(Cmd::Send("Tom".into(), "At one.\nBring Ann".into())).unwrap();
        let Event::Sent(_, how) = hear("an answer", &|e| matches!(e, Event::Sent(..))) else { return };
        if how != Outcome::Sent {
            let mut e = Engine::new(to.clone());
            let (a, root) = e.root().unwrap();
            panic!("{how:?}: {:?}, {:?}", Engine::said(&a, &root), items(&a, &root).iter().map(name).collect::<Vec<_>>());
        }
        let Event::Chat(_, said) = hear("the chat after it", &|e| matches!(e, Event::Chat(..))) else { return };
        let said = said.unwrap();
        assert_eq!((said.len(), said[1].mine, said[1].sent), (2, true, true), "{said:?}");
        // Nobody says that it was sent, so neither do we. And it is not sent again.
        phone.send(Cmd::Send("Tom".into(), "lost".into())).unwrap();
        hear("one that is lost", &|e| matches!(e, Event::Sent(_, Outcome::Unsure)));
        phone.send(Cmd::Send("Nobody".into(), "x".into())).unwrap();
        hear("nobody", &|e| matches!(e, Event::Sent(_, Outcome::Failed(_))));
        // Everybody the phone knows, then a message to one of them there is no chat with, with every step checked.
        phone.send(Cmd::Find("an".into())).unwrap();
        let Event::Found(q, v, ms) = hear("two numbers of one person", &|e| matches!(e, Event::Found(..))) else { return };
        if v.len() != 2 {
            let mut e = Engine::new(to.clone());
            let (a, root) = e.root().unwrap();
            let all = unsafe { root.FindAll(TreeScope_Descendants, &a.CreateTrueCondition().unwrap()).unwrap() };
            let n = unsafe { all.Length() }.unwrap_or(0);
            let each = |e: IUIAutomationElement| unsafe { format!("{:?} #{} {:?} {:?}", e.CurrentControlType().map(|c| c.0), e.CurrentAutomationId().unwrap_or_default(), name(&e), written(&e)) };
            panic!("{v:?} {ms} ms\n{}", (0..n).filter_map(|i| unsafe { all.GetElement(i) }.ok()).map(each).collect::<Vec<_>>().join("\n"));
        }
        assert_eq!((q.as_str(), v.len(), v[0].clone()), ("an", 2, ("Ann Miller".to_string(), "3015550134".to_string(), "mobile".to_string())), "{v:?} {ms}");
        phone.send(Cmd::SendNew("Zoe Park".into(), "3015550100".into(), "Hello".into())).unwrap();
        hear("a wrong number", &|e| matches!(e, Event::Sent(_, Outcome::Failed(_))));
        phone.send(Cmd::SendNew("Zoe Park".into(), "3015550199".into(), "Hello Zoe".into())).unwrap();
        let Event::Sent(who, how) = hear("a new chat", &|e| matches!(e, Event::Sent(..))) else { return };
        assert_eq!((who.as_str(), how), ("Zoe Park", Outcome::Sent));
        phone.send(Cmd::Contacts).unwrap();
        let mut all = Book::default();
        for _ in 0..200 {
            match rx.recv_timeout(Duration::from_secs(90)).expect("no contacts") {
                Event::Book(b, true) => {
                    all = b;
                    break;
                }
                Event::Book(..) | Event::State(_) => {}
                e => panic!("{e:?}"),
            }
        }
        assert_eq!((all.people.len(), all.person("Ann Miller").map(|p| p.lines.len())), (2, Some(2)), "{all:?}");
        // A call: dialed once, seen, muted, a key pressed, and ended.
        if may_call() {
            CANCEL.store(false, SeqCst);
            phone.send(Cmd::Call("+13015550134".into())).unwrap();
            let on = |what: &str, f: &dyn Fn(&Live) -> bool| hear_call(&rx, what, f);
            on("it rings", &|l| l.stage == Stage::Rings);
            until(6000, || title(h).ends_with("+13015550134").then_some(())).unwrap_or_else(|| panic!("dialed {:?}", title(h)));
            on("somebody answers", &|l| matches!(l.stage, Stage::On(_)) && !l.muted && l.can.contains(&Part::Move));
            phone.send(Cmd::Call("5550000".into())).unwrap();
            let t = Instant::now();
            while !matches!(rx.recv_timeout(Duration::from_secs(20)), Ok(Event::NoCall(_))) {
                assert!(t.elapsed() < Duration::from_secs(20), "a second call during the first");
            }
            phone.send(Cmd::Hold(Part::Mute)).unwrap();
            on("muted", &|l| l.muted);
            phone.send(Cmd::Key('7')).unwrap();
            until(8000, || title(h).ends_with(" 7").then_some(())).expect("the key was not pressed");
            phone.send(Cmd::Hold(Part::End)).unwrap();
            on("it is over", &|l| l.stage == Stage::Over);
        } else {
            println!("Windows does not allow calls here");
        }
        assert_eq!(unsafe { GetForegroundWindow() } == h, front == h, "it took the keyboard");
        phone.send(Cmd::Check).unwrap();
        let Event::Report(r) = hear("the report", &|e| matches!(e, Event::Report(_))) else { return };
        println!("{r}");
        assert!(r.contains("CVSListView: found") && r.contains("Chats read: 3") && !r.contains("Ann") && !r.contains("Lunch"));
        drop(phone);
        until(8000, || (unsafe { IsIconic(h) }.as_bool()).then_some(())).expect("it did not come back");
    }
}
