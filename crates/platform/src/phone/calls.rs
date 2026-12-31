//! Contacts and calls. A contact comes out of the box that Phone Link has for the people of a new message; a call goes
//! through its Calls page.
use super::*;
use smooth_core::book::{digits, same_number, Book};
use smooth_core::phone::{both, kind, lasted, part, problem, Part, Problem, Sort};
use std::collections::{HashSet, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};

const NEW: &str = "NewMessageButton";
const WHOM: &str = "ContactSuggestionsBox";
const FOUND: &str = "SuggestionsList";
const CHIPS: &str = "ContactsScrollViewer";
const CHIP: &str = "RemoveButton";
const STATUS: &str = "ConnectivityStatusTextBlock";
const PHONE: &str = "PhoneNameTextBlock";

/// Somebody has changed their mind. Looked at right before anything is pressed.
pub static CANCEL: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Health {
    /// `None`: it does not say.
    pub connected: Option<bool>,
    pub name: String,
    pub problem: Option<Problem>,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Stage {
    /// On its way to Phone Link.
    #[default]
    Asked,
    /// Phone Link has the call. Nobody has answered yet, as far as it shows.
    Rings,
    /// For so many seconds.
    On(u32),
    /// Pressed, but nothing can be seen of a call.
    Unsure,
    Over,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Live {
    pub stage: Stage,
    pub muted: bool,
    /// What can be pressed.
    pub can: Vec<Part>,
}
/// One line of what was found: the control, a name, a number and its kind.
type Hit = (IUIAutomationElement, String, String, String);

fn kinds(a: &IUIAutomation, root: &IUIAutomationElement, k: UIA_CONTROLTYPE_ID) -> Vec<IUIAutomationElement> {
    unsafe { a.CreatePropertyCondition(UIA_ControlTypePropertyId, &VARIANT::from(k.0)) }.map(|c| many(root, &c)).unwrap_or_default()
}
fn id(e: &IUIAutomationElement) -> String {
    unsafe { e.CurrentAutomationId() }.map(|n| n.to_string()).unwrap_or_default()
}
fn enabled(e: &IUIAutomationElement) -> bool {
    unsafe { e.CurrentIsEnabled() }.is_ok_and(|x| x.as_bool())
}
fn press(e: &IUIAutomationElement) -> bool {
    unsafe {
        pattern::<IUIAutomationInvokePattern>(e, UIA_InvokePatternId).is_some_and(|p| p.Invoke().is_ok())
            || pattern::<IUIAutomationSelectionItemPattern>(e, UIA_SelectionItemPatternId).is_some_and(|p| p.Select().is_ok())
            || pattern::<IUIAutomationTogglePattern>(e, UIA_TogglePatternId).is_some_and(|p| p.Toggle().is_ok())
    }
}
/// All of its windows that are open, the small ones of a call, too.
fn windows_of(t: &Target) -> Vec<HWND> {
    struct S<'a>(&'a Target, Vec<HWND>);
    unsafe extern "system" fn each(h: HWND, l: LPARAM) -> BOOL {
        unsafe {
            let s = &mut *(l.0 as *mut S);
            let mut pid = 0;
            GetWindowThreadProcessId(h, Some(&mut pid));
            if IsWindowVisible(h).as_bool() && process_path(pid).is_some_and(|p| p.rsplit('\\').next().is_some_and(|f| f.eq_ignore_ascii_case(&s.0.program))) {
                s.1.push(h);
            }
            true.into()
        }
    }
    let mut s = S(t, vec![]);
    unsafe {
        let _ = EnumWindows(Some(each), LPARAM(&mut s as *mut S as isize));
        // The smallest first: during a call that is the one with its buttons.
        s.1.sort_by_key(|h| {
            let mut r = RECT::default();
            let _ = GetWindowRect(*h, &mut r);
            (r.right - r.left) as i64 * (r.bottom - r.top) as i64
        });
    }
    s.1
}

/// Reading all contacts, a few letters at a time, so that everything else can go in between.
pub struct Reading {
    todo: VecDeque<String>,
    pub book: Book,
    asked: usize,
    failed: usize,
}
impl Reading {
    /// So many lines or more mean that there could be others that were not shown.
    const FULL: usize = 6;
    const MOST: usize = 420;
    pub fn new() -> Reading {
        // The usual letters first.
        Reading { todo: "aemjsrcldtbnkghpfvwizoyuxq".chars().map(String::from).collect(), book: Book::default(), asked: 0, failed: 0 }
    }
    /// What was found for these letters. Asks more closely where that is worth it.
    fn take(&mut self, q: &str, found: &[(String, String, String)]) {
        let mut new = 0;
        for (n, k, l) in found {
            new += self.book.learn(n, k, l, "") as usize;
        }
        if found.len() >= Self::FULL && q.len() < 3 && (q.len() < 2 || new > 0) {
            self.todo.extend("aeiourlnstmhcdgkbpyvwjzfxq".chars().map(|c| format!("{q}{c}")));
        }
    }
}

impl Engine {
    /// The page for a new message, empty.
    fn compose(&mut self) -> Did<(IUIAutomation, IUIAutomationElement, IUIAutomationElement)> {
        let (a, root) = self.root()?;
        let to = |a: &IUIAutomation, root: &IUIAutomationElement| kinds(a, &one(a, root, WHOM)?, UIA_EditControlTypeId).into_iter().next();
        if to(&a, &root).is_none() {
            let b = until(8000, || one(&a, &root, NEW).filter(enabled)).ok_or("The button for a new message was not found")?;
            if !press(&b) {
                return Err("A new message could not be started".into());
            }
        }
        let b = until(5000, || to(&a, &root)).ok_or("The box for the name was not found")?;
        let old = written(&b).unwrap_or_default();
        let half = one(&a, &root, BOX).and_then(|b| written(&b)).is_some_and(|t| !clean(&t).is_empty());
        if half || !self.chips(&a, &root).is_empty() || !clean(&old).is_empty() && old != self.asked {
            return Err("There is an unfinished message in Phone Link. Send or delete it there first".into());
        }
        Ok((a, root, b))
    }
    fn chips(&self, a: &IUIAutomation, root: &IUIAutomationElement) -> Vec<IUIAutomationElement> {
        let Some(l) = one(a, root, CHIPS) else { return vec![] };
        by_id(a, CHIP).map(|c| many(&l, &c)).unwrap_or_default()
    }
    fn hits(a: &IUIAutomation, root: &IUIAutomationElement) -> Vec<Hit> {
        let Some(l) = one(a, root, FOUND) else { return vec![] };
        items(a, &l)
            .into_iter()
            .filter_map(|e| {
                let t: Vec<String> = kinds(a, &e, UIA_TextControlTypeId).iter().map(|t| clean(&name(t))).filter(|t| !t.is_empty()).collect();
                let (who, number, label) = match t.iter().skip(1).find_map(|t| kind(t)) {
                    Some((number, label)) => (t[0].clone(), number, label),
                    None => both(&if t.is_empty() { name(&e) } else { t.join(" ") })?,
                };
                Some((e, who, number, label))
            })
            .collect()
    }
    /// Type into the box and read what it offers. The list fills up slowly, so two looks have to agree.
    fn suggest(&mut self, q: &str) -> Did<(IUIAutomation, IUIAutomationElement, Vec<Hit>)> {
        let (a, root, b) = self.compose()?;
        // A number is found by its digits alone.
        let d = digits(q);
        let q = if d.len() >= 3 && !q.chars().any(char::is_alphabetic) { d } else { q.to_string() };
        let names = |v: &[Hit]| v.iter().map(|h| format!("{} {}", h.1, h.2)).collect::<Vec<_>>();
        let before = names(&Self::hits(&a, &root));
        if !write(&b, &q) {
            return Err("The box for the name can't be written into".into());
        }
        let was = std::mem::replace(&mut self.asked, q);
        let start = Instant::now();
        let mut last: Option<Vec<String>> = None;
        let v = until(6000, || {
            let v = Self::hits(&a, &root);
            let now = names(&v);
            let same = last.as_ref() == Some(&now);
            // Those of the letters before stay for a moment. Typing on too early, they would stay for good.
            let least = if v.is_empty() { 1600 } else if now == before && self.asked != was { 1100 } else { 180 };
            last = Some(now);
            (same && start.elapsed() >= Duration::from_millis(least)).then_some(v)
        });
        Ok((a, root, v.unwrap_or_default()))
    }
    fn tidy(&mut self) {
        let Ok((a, root)) = self.root() else { return };
        for _ in 0..4 {
            let Some(c) = self.chips(&a, &root).into_iter().next() else { break };
            press(&c);
            std::thread::sleep(Duration::from_millis(150));
        }
        if let Some(b) = one(&a, &root, WHOM).and_then(|l| kinds(&a, &l, UIA_EditControlTypeId).into_iter().next()) {
            if written(&b).is_some_and(|t| t == self.asked) {
                write(&b, "");
            }
        }
        self.asked.clear();
    }
    pub(super) fn lookup(&mut self, q: &str) -> Did<Vec<(String, String, String)>> {
        let r = self.suggest(q).map(|r| r.2.into_iter().map(|h| (h.1, h.2, h.3)).collect());
        if r.is_err() {
            self.asked.clear();
        }
        r
    }
    /// One step of reading them all. `true`: that was the last one.
    pub(super) fn step(&mut self, r: &mut Reading) -> bool {
        let Some(q) = r.todo.pop_front().filter(|_| r.asked < Reading::MOST && r.failed < 3) else {
            self.tidy();
            // Given up halfway it is not all of them, and must not take the place of what is known.
            r.book.read = (r.failed < 3) as i64;
            return true;
        };
        r.asked += 1;
        match self.lookup(&q) {
            Ok(v) => {
                r.failed = 0;
                r.take(&q, &v);
            }
            Err(_) => r.failed += 1,
        }
        false
    }

    /// A message to somebody there is no chat with yet.
    pub(super) fn send_new(&mut self, who: &str, number: &str, text: &str) -> Outcome {
        // With a chat that is already there everything can be checked better.
        if let Ok(v) = self.threads() {
            if v.iter().filter(|t| t.who == who).count() == 1 {
                return self.send(who, text);
            }
        }
        let go = |s: &mut Self| -> Did<IUIAutomationElement> {
            let mut found = s.suggest(number)?;
            // The list can miss what was typed right after something else. Looking twice changes nothing.
            if !found.2.iter().any(|h| same_number(&h.2, number)) {
                s.tidy();
                std::thread::sleep(Duration::from_millis(400));
                found = s.suggest(number)?;
            }
            let (a, root, hits) = found;
            let mut fit = hits.iter().filter(|h| same_number(&h.2, number) && (who.is_empty() || h.1 == who));
            let row = match (fit.next(), fit.next()) {
                (Some(h), None) => h,
                (None, _) => return Err("This number was not found among your contacts".into()),
                _ => return Err("There are two contacts with this number".into()),
            };
            if !press(&row.0) {
                return Err("The contact could not be chosen".into());
            }
            let chips = until(4000, || Some(s.chips(&a, &root)).filter(|c| !c.is_empty())).unwrap_or_default();
            let right = |c: &IUIAutomationElement| {
                let n = clean(&name(c));
                n.contains(&row.1) || digits(&n).len() >= 7 && digits(&n).contains(&digits(number))
            };
            if chips.len() != 1 || !right(&chips[0]) {
                return Err("The contact could not be chosen".into());
            }
            s.asked.clear();
            let b = until(4000, || one(&a, &root, BOX).filter(enabled)).ok_or("The box for the message was not found")?;
            if written(&b).is_some_and(|t| !clean(&t).is_empty()) || !write(&b, text) {
                return Err("The message could not be written".into());
            }
            let button = until(3000, || one(&a, &root, SEND).filter(enabled));
            let Some(button) = button.filter(|_| one(&a, &root, BOX).and_then(|b| written(&b)).is_some_and(|w| same(&w, text))) else {
                if let Some(b) = one(&a, &root, BOX).filter(|b| written(b).is_some_and(|w| same(&w, text))) {
                    write(&b, "");
                }
                return Err("The button to send was not found".into());
            };
            Ok(button)
        };
        let button = match go(self) {
            Ok(b) => b,
            Err(e) => {
                self.tidy();
                return Outcome::Failed(e);
            }
        };
        let Some(p) = pattern::<IUIAutomationInvokePattern>(&button, UIA_InvokePatternId) else {
            self.tidy();
            return Outcome::Failed("The button to send can't be pressed".into());
        };
        let _ = unsafe { p.Invoke() };
        // It becomes a chat of its own, with the message in it.
        let Ok((a, root)) = self.root() else { return Outcome::Unsure };
        let there = until(15_000, || Self::said(&a, &root).iter().any(|x| x.mine && x.sent && same(&x.text, text)).then_some(()));
        if there.is_some() { Outcome::Sent } else { Outcome::Unsure }
    }

    /// Whether it is connected, and what it complains about.
    pub(super) fn health(&mut self) -> Health {
        let Ok((a, root)) = self.root() else { return Health::default() };
        let text = |id: &str| one(&a, &root, id).map(|e| clean(&words(&a, &e))).unwrap_or_default();
        let how = text(STATUS);
        let connected = match how.to_lowercase().as_str() {
            "" => None,
            s if s.starts_with("disconnected") || s.starts_with("not connected") => Some(false),
            s if s.starts_with("connected") => Some(true),
            _ => None,
        };
        // Only where there are no messages, whose words could be anything.
        let quiet = one(&a, &root, CHATS).is_none_or(|l| items(&a, &l).is_empty());
        let what = if connected == Some(true) || !quiet { None } else { Self::complaint(&a, &root) };
        Health { connected, name: text(PHONE), problem: what.or(problem(&how)) }
    }
    fn complaint(a: &IUIAutomation, root: &IUIAutomationElement) -> Option<Problem> {
        let all = kinds(a, root, UIA_TextControlTypeId);
        // What is said about calls matters more than that it is not connected.
        let found: Vec<Problem> = all.iter().take(400).map(name).filter(|t| t.len() < 260).filter_map(|t| problem(&t)).collect();
        found.iter().copied().find(|p| !matches!(p, Problem::Away | Problem::Bluetooth)).or(found.first().copied())
    }
    pub(super) fn refresh(&mut self) {
        let Ok((a, root)) = self.root() else { return };
        // Only the one at the top, by the state of the phone.
        let b = kinds(&a, &root, UIA_ButtonControlTypeId).into_iter().find(|e| enabled(e) && (clean(&name(e)).eq_ignore_ascii_case("refresh") || id(e).to_lowercase().starts_with("refresh")));
        if let Some(b) = b {
            press(&b);
        }
    }

    /// Everything of a call that can be pressed, in whichever window that is.
    fn deck(&mut self) -> Did<Vec<(Part, IUIAutomationElement)>> {
        let a = self.ui()?;
        for h in windows_of(&self.to) {
            let Ok(root) = (unsafe { a.ElementFromHandle(h) }) else { continue };
            let v: Vec<_> = kinds(&a, &root, UIA_ButtonControlTypeId).into_iter().filter_map(|e| Some((part(Sort::Button, &id(&e), &name(&e))?, e))).collect();
            // A call can be ended. Without that it is some other window.
            if v.iter().any(|x| x.0 == Part::End) {
                self.call = Some(h);
                return Ok(v);
            }
        }
        self.call = None;
        Ok(vec![])
    }
    pub(super) fn live(&mut self) -> Option<Live> {
        let v = self.deck().ok().filter(|v| !v.is_empty())?;
        let (a, h) = (self.ui().ok()?, self.call?);
        let root = unsafe { a.ElementFromHandle(h) }.ok()?;
        let secs = kinds(&a, &root, UIA_TextControlTypeId).iter().find_map(|t| lasted(&name(t)));
        let mut can: Vec<Part> = v.iter().filter(|x| enabled(&x.1)).map(|x| x.0).collect();
        can.dedup();
        Some(Live { stage: secs.map_or(Stage::Rings, Stage::On), muted: can.contains(&Part::Unmute), can })
    }
    /// Press one button of the call that is there.
    pub(super) fn hold(&mut self, p: Part) -> Did<()> {
        let v = self.deck()?;
        let mut fit = v.iter().filter(|x| x.0 == p && enabled(&x.1));
        match (fit.next(), fit.next()) {
            (Some(x), None) if press(&x.1) => Ok(()),
            (None, _) => Err("This is not possible right now".into()),
            _ => Err("Phone Link did not react".into()),
        }
    }
    /// A key for a menu one is asked to choose from.
    pub(super) fn key(&mut self, k: char) -> Did<()> {
        let is = |e: &IUIAutomationElement| {
            let n = clean(&name(e));
            let mut c = n.chars();
            c.next() == Some(k) && c.all(|c| c.is_alphabetic() || c == ' ' || c == ',')
        };
        for again in [false, true] {
            let _ = self.deck()?;
            let (a, h) = (self.ui()?, self.call.ok_or("There is no call")?);
            let root = unsafe { a.ElementFromHandle(h) }.map_err(failed)?;
            if let Some(b) = kinds(&a, &root, UIA_ButtonControlTypeId).into_iter().find(|e| enabled(e) && is(e)) {
                return if press(&b) { Ok(()) } else { Err("The key could not be pressed".into()) };
            }
            if again || self.hold(Part::Keypad).is_err() {
                break;
            }
            std::thread::sleep(Duration::from_millis(400));
        }
        Err("The keypad was not found".into())
    }

    /// Call this number, once. An error means that nothing has been dialed.
    pub(super) fn dial(&mut self, number: &str) -> Did<()> {
        if !sight::may_call() {
            return Err(Problem::Privacy.title().into());
        }
        if self.live().is_some() {
            return Err("You are already on a call".into());
        }
        sight::CALL.store(true, SeqCst);
        let r = self.dialed(number);
        if r.is_err() {
            sight::CALL.store(false, SeqCst);
        }
        r
    }
    fn dialed(&mut self, number: &str) -> Did<()> {
        let stop = || CANCEL.load(SeqCst).then(|| "Canceled".to_string()).map_or(Ok(()), Err);
        let (a, root) = self.root()?;
        let field = |a: &IUIAutomation, root: &IUIAutomationElement| kinds(a, root, UIA_EditControlTypeId).into_iter().find(|e| enabled(e) && part(Sort::Edit, &id(e), &name(e)) == Some(Part::Search));
        if field(&a, &root).is_none() {
            let tabs = [UIA_TabItemControlTypeId, UIA_ListItemControlTypeId, UIA_RadioButtonControlTypeId, UIA_ButtonControlTypeId];
            let is = |e: &IUIAutomationElement| {
                let (i, n) = (id(e), clean(&name(e)));
                i == "CallsNavButton" || i == "CallsTab" || n == "Calls" || n.starts_with("Calls (")
            };
            let tab = until(6000, || tabs.iter().flat_map(|k| kinds(&a, &root, *k)).find(|e| is(e))).ok_or("The Calls page was not found")?;
            if !press(&tab) {
                return Err("The Calls page could not be opened".into());
            }
        }
        stop()?;
        let Some(f) = until(5000, || field(&a, &root)) else {
            return Err(Self::complaint(&a, &root).map_or("The box to dial was not found".to_string(), |p| p.title().into()));
        };
        let d: String = number.chars().filter(|c| c.is_ascii_digit() || *c == '+').collect();
        if !write(&f, &d) {
            return Err("The number could not be typed".into());
        }
        let typed = |a: &IUIAutomation, root: &IUIAutomationElement| field(a, root).and_then(|f| written(&f)).is_some_and(|t| digits(&t) == digits(&d));
        // The button for exactly this number: there is one, and it can be pressed.
        let button = until(4000, || {
            let v: Vec<_> = kinds(&a, &root, UIA_ButtonControlTypeId).into_iter().filter(|e| enabled(e) && part(Sort::Button, &id(e), &name(e)) == Some(Part::Dial)).collect();
            (v.len() == 1).then(|| v.into_iter().next()).flatten()
        });
        let wipe = |why: &str| {
            if let Some(f) = field(&a, &root).filter(|_| typed(&a, &root)) {
                write(&f, "");
            }
            why.to_string()
        };
        let button = button.ok_or_else(|| wipe("The button to call was not found"))?;
        stop().map_err(|e| wipe(&e))?;
        if !typed(&a, &root) {
            return Err("The number was changed in Phone Link, so nothing was dialed".into());
        }
        let p = pattern::<IUIAutomationInvokePattern>(&button, UIA_InvokePatternId).ok_or_else(|| wipe("The button to call can't be pressed"))?;
        // From here on nobody can say that nothing was dialed.
        let _ = unsafe { p.Invoke() };
        Ok(())
    }
    /// For the report: what the page for calls is made of.
    pub(super) fn calls_page(&mut self) -> Did<Vec<String>> {
        let (a, root) = self.root()?;
        let tabs = [UIA_TabItemControlTypeId, UIA_ListItemControlTypeId, UIA_RadioButtonControlTypeId, UIA_ButtonControlTypeId];
        let tab = tabs.iter().flat_map(|k| kinds(&a, &root, *k)).find(|e| id(e) == "CallsNavButton" || clean(&name(e)).starts_with("Calls")).ok_or("no Calls page")?;
        press(&tab);
        std::thread::sleep(Duration::from_millis(1500));
        let mut v = vec![format!("  Trouble: {:?}", Self::complaint(&a, &root))];
        for (k, s) in [(UIA_EditControlTypeId, Sort::Edit), (UIA_ButtonControlTypeId, Sort::Button)] {
            for e in kinds(&a, &root, k).iter().take(80) {
                v.push(format!("  {s:?} {} -> {:?}", if id(e).is_empty() { "-".into() } else { id(e) }, part(s, &id(e), &name(e))));
            }
        }
        let mut seen = HashSet::new();
        v.retain(|l| seen.insert(l.clone()));
        Ok(v)
    }
}
