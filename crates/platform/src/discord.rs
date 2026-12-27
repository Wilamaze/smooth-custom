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
    /// Hang up.
    Leave,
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
            (Cmd::Leave, _) => self,
        }
    }
}

/// How soon after one press the next may follow. A window that is not on the screen does things late, and what comes too
/// soon is lost.
const GAP: [u64; 2] = [350, 1200];
/// When a press that shows no effect counts as lost.
const LOST: [u64; 2] = [1500, 4000];

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Stand {
    v: Voice,
    /// The microphone was off before the sound was.
    silent: bool,
}
impl Stand {
    fn after(self, c: Cmd) -> Stand {
        Stand { v: self.v.after(c, self.silent), silent: if c == Cmd::Deafen && !self.v.deaf { self.v.muted } else { self.silent } }
    }
    fn same(self, o: Voice) -> bool {
        (self.v.muted, self.v.deaf) == (o.muted, o.deaf)
    }
}
/// Brings Discord to where somebody wants it. Clicks only say what is wanted; the buttons are pressed one at a time, and
/// whether each press did something is looked at where that can be seen. All times are in milliseconds.
#[derive(Debug, Default)]
struct Hand {
    want: Stand,
    /// How it is, as far as is known.
    is: Stand,
    /// What was read last, since when, and what it was before the last press.
    read: Voice,
    since: u64,
    before: Voice,
    pressed: Option<u64>,
    /// The last press has not been seen to work yet.
    open: bool,
    tries: u8,
    /// The window has been seen to tell about a press while it was not on the screen. Only then its silence says something.
    tells: bool,
}
impl Hand {
    fn click(&mut self, c: Cmd) {
        self.want = self.want.after(c);
        self.tries = 0;
    }
    /// What the buttons say. `shown`: they can be seen on the screen.
    fn see(&mut self, v: Voice, shown: bool, now: u64) {
        if (v.muted, v.deaf) != (self.read.muted, self.read.deaf) {
            self.since = now;
        }
        self.read = v;
        (self.want.v.connected, self.is.v.connected) = (v.connected, v.connected);
        let moved = (v.muted, v.deaf) != (self.before.muted, self.before.deaf);
        let ago = self.pressed.map_or(u64::MAX, |p| now.saturating_sub(p));
        if !self.open {
            // Somebody has pressed them in Discord.
            // Hidden, what comes late from an earlier press looks the same for a while.
            if !self.is.same(v) && if shown { ago >= LOST[0] } else { ago >= LOST[1] && now - self.since >= 3000 } {
                if self.want.same(self.is.v) {
                    self.want.v = v;
                }
                self.is.v = v;
            }
        } else if self.is.same(v) && (moved || ago >= LOST[!shown as usize]) {
            self.tells |= !shown && moved;
            (self.open, self.tries) = (false, 0);
        } else if ago >= LOST[!shown as usize] && !self.is.same(v) && (shown || self.tells) {
            self.open = false;
            self.is.v = v;
            self.tries += 1;
            if self.tries > 2 {
                // It does not want to. Then what it shows is right.
                (self.want.v, self.tries) = (v, 0);
            }
        }
    }
    /// The button to press now, if any.
    fn due(&self, shown: bool, now: u64) -> Option<Cmd> {
        if self.want.same(self.is.v) || self.pressed.is_some_and(|p| now < p + GAP[!shown as usize]) || self.open && !shown && self.tells {
            return None;
        }
        // The microphone brings back both.
        let both = self.is.v.deaf && !self.want.v.deaf && !self.want.v.muted;
        Some(if self.want.v.deaf != self.is.v.deaf && !both { Cmd::Deafen } else { Cmd::Mute })
    }
    fn press(&mut self, c: Cmd, now: u64) {
        (self.before, self.pressed, self.open) = (self.read, Some(now), true);
        self.is = self.is.after(c);
    }
    /// The first look, or one after nothing could be found.
    fn begin(&mut self, v: Voice) {
        *self = Hand { want: Stand { v, ..self.want }, is: Stand { v, ..self.is }, read: v, before: v, ..Default::default() };
    }
    /// What it says after it was made to look again. That can be believed, on the screen or not.
    fn fresh(&mut self, v: Voice) {
        if !self.open {
            self.is.v = v;
        }
    }
    /// Something is still to be done or to be looked at.
    fn busy(&self) -> bool {
        self.open || !self.want.same(self.is.v)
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
pub(crate) unsafe extern "system" fn wake(h: HWND, _: LPARAM) -> BOOL {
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
pub(crate) fn pattern<T: Interface>(e: &IUIAutomationElement, id: UIA_PATTERN_ID) -> Option<T> {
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
/// A window that is not on the screen does not look at its own page again after something on it has changed. Its buttons
/// may be gone by then, and others in their place; a press on one of them does nothing. Any wish makes it look, also one
/// that changes nothing: to scroll to where the button is, and it is there already.
fn nudge(b: &Buttons) {
    for e in [&b.mute, &b.deafen] {
        if let Some(p) = pattern::<IUIAutomationScrollItemPattern>(e, UIA_ScrollItemPatternId) {
            let _ = unsafe { p.ScrollIntoView() };
        }
    }
    std::thread::sleep(Duration::from_millis(130));
}
fn read(b: &Buttons) -> Result<Voice> {
    // One that has been taken off the page does not answer any more.
    let connected = b.leave.as_ref().is_some_and(|e| unsafe { e.CurrentName() }.is_ok_and(|n| n.to_string().eq_ignore_ascii_case(LEAVE)));
    Ok(Voice { muted: on(&b.mute, MUTE)?, deaf: on(&b.deafen, DEAFEN)?, connected })
}
/// Whether the button can be seen: not in a window that is minimized, closed to the tray, or behind others. Those do not
/// draw, and so they do not say how it is now either.
fn shown(b: &Buttons) -> bool {
    unsafe {
        if !IsWindowVisible(b.window).as_bool() || IsIconic(b.window).as_bool() {
            return false;
        }
        let Ok(r) = b.mute.CurrentBoundingRectangle() else { return false };
        let at = WindowFromPoint(POINT { x: (r.left + r.right) / 2, y: (r.top + r.bottom) / 2 });
        r.right > r.left && GetAncestor(at, GA_ROOT) == b.window
    }
}

/// Tells how the buttons stand, `None` while they cannot be found. Runs until the sender is dropped.
pub fn start(exe: String, post: Post<Option<Voice>>) -> Sender<Cmd> {
    let (tx, rx) = channel();
    crate::util::thread("discord", move || {
        let Ok(a) = (unsafe { CoCreateInstance::<_, IUIAutomation>(&CUIAutomation, None, CLSCTX_INPROC_SERVER) }) else { return };
        let mut buttons: Option<Buttons> = None;
        let mut told: Option<Option<Voice>> = None;
        let mut hand: Option<Hand> = None;
        let start = Instant::now();
        let (mut looked, mut tries) = (None::<Instant>, 0u32);
        let mut clicks: Vec<Cmd> = vec![];
        // Somebody wants to hang up: when that was pressed last, and how often.
        let mut leaving: Option<(Option<Instant>, u8)> = None;
        loop {
            // It takes a moment until the page describes itself; later on there is no need to hurry.
            let pause = Duration::from_millis(if tries < 8 { 900 } else { 8_000 });
            if buttons.is_none() && (!clicks.is_empty() || looked.is_none_or(|t| t.elapsed() >= pause)) {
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
            let time = |t: Instant| t.duration_since(start).as_millis() as u64;
            match now {
                None => {
                    clicks.clear();
                    (hand, leaving) = (None, None);
                }
                Some(v) => {
                    let seen = buttons.as_ref().is_some_and(shown);
                    let mut v = v;
                    let mut fresh = false;
                    if !seen && (!clicks.is_empty() || leaving.is_some() || hand.as_ref().is_some_and(Hand::busy)) {
                        // The pill does not wait for that.
                        if let Some(h) = &mut hand {
                            clicks.drain(..).for_each(|c| h.click(c));
                            if told != Some(Some(h.want.v)) {
                                told = Some(Some(h.want.v));
                                post(Some(h.want.v));
                            }
                        }
                        if let Some(b) = &buttons {
                            nudge(b);
                        }
                        if let Some((b, now)) = find(&a, &exe).and_then(|b| read(&b).ok().map(|v| (b, v))) {
                            (buttons, v, fresh) = (Some(b), now, true);
                        }
                    }
                    let hand = hand.get_or_insert_with(|| {
                        let mut h = Hand::default();
                        h.begin(v);
                        h
                    });
                    hand.see(v, seen, time(Instant::now()));
                    if fresh {
                        hand.fresh(v);
                    }
                    clicks.drain(..).for_each(|c| hand.click(c));
                    // The pill shows it at once, whatever it takes to get there.
                    if told != Some(Some(hand.want.v)) {
                        told = Some(Some(hand.want.v));
                        post(Some(hand.want.v));
                    }
                    if let Some((last, times)) = leaving {
                        if !v.connected || times == 3 {
                            leaving = None;
                        } else if last.is_none_or(|t| t.elapsed() >= Duration::from_millis(LOST[!seen as usize])) {
                            // It has just been read under its name, so this is still the button to hang up.
                            if buttons.as_ref().and_then(|b| b.leave.as_ref()).is_some_and(|e| press(e).is_err()) {
                                buttons = None;
                            }
                            leaving = Some((Some(Instant::now()), times + 1));
                        }
                    }
                    if let Some(c) = hand.due(seen, time(Instant::now())) {
                        if let Some(b) = &buttons {
                            if press(if c == Cmd::Mute { &b.mute } else { &b.deafen }).is_ok() {
                                hand.press(c, time(Instant::now()));
                            } else {
                                buttons = None;
                            }
                        }
                    }
                }
            }
            if now.is_none() && told != Some(None) {
                told = Some(None);
                post(None);
            }
            let busy = leaving.is_some() || hand.as_ref().is_some_and(Hand::busy);
            match rx.recv_timeout(Duration::from_millis(if busy { 200 } else { 1000 })) {
                Ok(c) => clicks.push(c),
                Err(RecvTimeoutError::Timeout) => {}
                Err(_) => return,
            }
            clicks.extend(rx.try_iter());
            if clicks.contains(&Cmd::Leave) {
                clicks.retain(|c| *c != Cmd::Leave);
                leaving = leaving.or(Some((None, 0)));
            }
        }
    });
    tx
}

#[cfg(test)]
mod tests {
    use super::*;
    fn title(w: HWND) -> String {
        let mut b = [0u16; 200];
        let n = unsafe { GetWindowTextW(w, &mut b) };
        String::from_utf16_lossy(&b[..n as usize])
    }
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

    /// A Discord that loses what comes too soon after a press, and tells about itself late or not at all. `swaps`: each
    /// press puts another button in the place of the old one, and it only looks at its page again after a wish.
    struct Fake {
        is: Stand,
        said: Vec<(u64, Voice)>,
        last: Option<u64>,
        needs: u64,
        late: Option<u64>,
        swaps: bool,
        /// The button there is, and the one that is known outside, from when on.
        button: u32,
        known: Vec<(u64, u32, Voice)>,
    }
    impl Fake {
        fn press(&mut self, c: Cmd, now: u64) {
            let there = !self.swaps || self.known.iter().rev().find(|k| k.0 <= now).unwrap().1 == self.button;
            self.wish(now);
            if there && self.last.is_none_or(|l| now >= l + self.needs) {
                self.is = self.is.after(c);
                self.button += 1;
                if let Some(late) = self.late {
                    self.said.push((now + late, self.is.v));
                }
            }
            self.last = Some(now);
        }
        fn wish(&mut self, now: u64) {
            self.known.push((now + 90, self.button, self.is.v));
        }
        fn says(&self, now: u64) -> Voice {
            if self.swaps {
                return self.known.iter().rev().find(|k| k.0 <= now).unwrap().2;
            }
            self.said.iter().rev().find(|s| s.0 <= now).unwrap().1
        }
    }
    #[test]
    fn quick_clicks_all_arrive() {
        let mut n = 5u32;
        let mut next = |m: u32| {
            n = n.wrapping_mul(1664525).wrapping_add(1013904223);
            (n >> 8) % m
        };
        for i in 0..4000 {
            // On the screen, minimized with a late description, minimized without any, and minimized with buttons that change.
            let (shown, needs, late, swaps) = [(true, 300, Some(60), false), (true, 300, Some(900), false), (false, 1000, Some(700), false), (false, 1000, None, false), (false, 200, None, true)][i % 5];
            let begin = Stand { v: Voice { connected: true, muted: next(2) == 0, deaf: false }, silent: false };
            let mut d = Fake { is: begin, said: vec![(0, begin.v)], last: None, needs, late, swaps, button: 1, known: vec![(0, 1, begin.v)] };
            let mut h = Hand::default();
            h.begin(begin.v);
            if swaps && next(2) == 0 {
                // Somebody has pressed it in Discord right before it was minimized.
                d.press(Cmd::Mute, 0);
                d.known = vec![(0, 1, begin.v)];
            }
            let mut wanted = begin;
            let mut clicks: Vec<(u64, Cmd)> = (0..1 + next(7)).map(|_| (500 + next(1500) as u64, if next(3) == 0 { Cmd::Deafen } else { Cmd::Mute })).collect();
            clicks.sort_by_key(|c| c.0);
            for t in (0..40_000).step_by(200) {
                let clicked = clicks.first().is_some_and(|c| c.0 <= t);
                while clicks.first().is_some_and(|c| c.0 <= t) {
                    let c = clicks.remove(0).1;
                    wanted = wanted.after(c);
                    h.click(c);
                }
                let fresh = swaps && (clicked || h.busy());
                if fresh {
                    d.wish(t);
                }
                let now = if fresh { t + 130 } else { t };
                h.see(d.says(now), shown, now);
                if fresh {
                    h.fresh(d.says(now));
                }
                assert!(h.want.same(wanted.v), "{i}: the pill jumped at {t}");
                if let Some(c) = h.due(shown, now) {
                    d.press(c, now);
                    h.press(c, now);
                }
            }
            assert!(d.is.same(wanted.v), "{i}: wanted {wanted:?}, is {:?}, the pill says {:?}", d.is, h.want.v);
            assert!(!h.busy() || late.is_none() && !swaps);
        }
    }
    #[test]
    fn a_lost_press_is_repeated_but_not_for_ever() {
        let v = |muted| Voice { muted, deaf: false, connected: true };
        let mut h = Hand::default();
        h.begin(v(false));
        h.click(Cmd::Mute);
        let mut n = 0;
        for t in (0..20_000).step_by(120) {
            h.see(v(false), true, t);
            if let Some(c) = h.due(true, t) {
                h.press(c, t);
                n += 1;
            }
        }
        assert_eq!((n, h.want.v, h.busy()), (3, v(false), false));
        // One that never says anything is not pressed again: that could undo it.
        h.click(Cmd::Mute);
        n = 0;
        for t in (20_000..60_000).step_by(120) {
            h.see(v(false), false, t);
            if let Some(c) = h.due(false, t) {
                h.press(c, t);
                n += 1;
            }
        }
        assert_eq!((n, h.want.v), (1, v(true)));
        // Back on the screen, and it did work.
        h.see(v(true), true, 61_000);
        assert!(!h.busy());
        // Pressed in Discord itself.
        h.see(v(false), true, 70_000);
        assert_eq!(h.want.v, v(false));
    }

    /// Needs Edge, which shows pages the way Discord does. Two buttons like those of Discord have to be found, pressed and read.
    #[test]
    #[ignore]
    fn presses_buttons_in_a_page() {
        let dir = std::env::temp_dir().join(format!("smooth-page-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let page = dir.join("page.html");
        std::fs::write(&page, r#"<!doctype html><title>Page</title><p>Mute</p><button aria-label="Mute">x</button><p>some</p><button aria-label="Disconnect" onclick="this.remove(); left = ' left'; say()">z</button>
            <div><button role="switch" aria-label="Mute" aria-checked="false" onclick="t(this)">m</button>
            <button role="switch" aria-label="Deafen" aria-checked="false" onclick="t(this)">d</button></div>
            <script>
            // Like Discord it puts a new button in the place of the old one, and its title says how it really is.
            function t(b){let n = b.cloneNode(true); n.setAttribute('aria-checked', b.getAttribute('aria-checked') != 'true'); b.replaceWith(n); say()}
            var left = '';
            function say(){document.title = 'Page ' + [...document.querySelectorAll('[role=switch]')].map(b => b.getAttribute('aria-checked') == 'true' ? 1 : 0).join('') + left}
            say()</script>"#).unwrap();
        let edge = [r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe", r"C:\Program Files\Microsoft\Edge\Application\msedge.exe"].into_iter().find(|p| std::path::Path::new(p).exists()).expect("no Edge");
        let run = std::process::Command::new(edge)
            .args([format!("--app=file:///{}", page.display().to_string().replace('\\', "/")), format!("--user-data-dir={}", dir.join("user").display()), "--no-first-run".into(), "--no-default-browser-check".into()])
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .unwrap();
        // Whatever happens, the browser goes with the test.
        struct End(std::process::Child, std::path::PathBuf);
        impl Drop for End {
            fn drop(&mut self) {
                let _ = self.0.kill();
                let _ = self.0.wait();
                let _ = std::fs::remove_dir_all(&self.1);
            }
        }
        let _end = End(run, dir.clone());
        let (tx, rx) = channel();
        let to = start(edge.into(), std::sync::Arc::new(move |v| {
            let _ = tx.send(v);
        }));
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
        // Not on the screen, and by somebody in a hurry.
        let window = *windows_of(edge).iter().find(|w| title(**w).starts_with("Page ")).expect("no page");
        let mut told = Voice { connected: true, ..Default::default() };
        let mut said = vec![];
        let mut good = true;
        for (round, clicks) in [1, 2, 3, 5, 4, 1].into_iter().enumerate() {
            let open = round % 3 == 2;
            unsafe {
                let _ = ShowWindow(window, if open { SW_SHOWNOACTIVATE } else { SW_SHOWMINNOACTIVE });
            }
            std::thread::sleep(Duration::from_millis(1500));
            let start = Instant::now();
            for _ in 0..clicks {
                to.send(Cmd::Mute).unwrap();
                told.muted ^= true;
                std::thread::sleep(Duration::from_millis(90));
            }
            // How the page changes, and what the pill is told.
            let (mut pill, mut page, mut last) = (vec![], vec![], String::new());
            while start.elapsed() < Duration::from_secs(11) {
                let now = title(window);
                if now != last {
                    page.push((start.elapsed().as_millis(), now.replace("Page ", "")));
                    last = now;
                }
                while let Ok(v) = rx.try_recv() {
                    pill.push((start.elapsed().as_millis(), v.map(|v| v.muted as u8)));
                }
                std::thread::sleep(Duration::from_millis(30));
            }
            let ok = last.contains(&format!("Page {}0", told.muted as u8)) && pill.last().is_none_or(|p| p.1 == Some(told.muted as u8));
            good &= ok;
            said.push(format!("[{round} {} x{clicks} want {} {}: page {page:?} pill {pill:?}]", if open { "open" } else { "min" }, told.muted as u8, if ok { "ok" } else { "BAD" }));
        }
        println!("{}", said.join(" "));
        assert!(good, "{}", said.join(" "));
        // Hanging up works from behind as well, and the other two stay as they are.
        unsafe {
            let _ = ShowWindow(window, SW_SHOWMINNOACTIVE);
        }
        std::thread::sleep(Duration::from_millis(1500));
        to.send(Cmd::Leave).unwrap();
        expect(Voice { connected: false, ..told });
        assert!(title(window).contains("left"), "{}", title(window));
        drop(to);
    }
}
