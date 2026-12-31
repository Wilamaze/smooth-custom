//! The mail of one account: who talks to the server, and what there is to show. Nothing of it is written to the disk.
use crate::acts::At;
use crate::app::{App, Tick};
use crate::jobs::{Link, Msg};
use crate::state::*;
use crate::views::{mail as panel, topic};
use smooth_core::config::MarkRead;
use smooth_core::edit::TextBox;
use smooth_core::mail::{self, Answer, Brief, Fail, Imap, Inbox};
use smooth_core::mime::Content;
use smooth_platform::mail::{Cut, Secure};
use smooth_platform::util::{now, thread, to_local};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::time::Duration;

/// How it stands with the server.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Line {
    /// There is no account.
    #[default]
    Off,
    Connecting,
    Fine,
    /// It goes on trying.
    Down(String),
    /// Somebody has to sign in again.
    Refused(String),
}
/// An answer on its way.
#[derive(Clone, Debug, PartialEq)]
pub enum Sending {
    Going,
    Failed(String),
    Sent,
}

pub enum News {
    Inbox(Inbox),
    Line(Line),
    Read(u32, Result<Content, String>),
    /// This was not done, for that reason.
    Undone(Order, String),
    Sent(u32, Result<(), Fail>),
    /// A code to sign in with has come, and from whom.
    Code(String, String),
    /// What was found for these words.
    Found(String, Result<Vec<Brief>, String>),
}
#[derive(Clone, Debug)]
pub enum Order {
    Read(u32),
    Seen(u32, bool),
    AllSeen(Vec<u32>),
    Star(u32, bool),
    Away(u32, bool),
    Send(Box<(Brief, String, Content)>),
    /// See what there is now.
    Look,
    /// Search all mail.
    Find(String),
}
/// What somebody was looking for in all mail.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Found {
    pub words: String,
    /// `None` until there is an answer.
    pub done: Option<Result<(), String>>,
    pub list: Vec<Brief>,
}
/// How much is wanted. It can change while there is a connection.
#[derive(Default)]
struct Want {
    primary: AtomicBool,
    most: AtomicUsize,
    codes: AtomicBool,
}
/// How old a code may be to be of any use.
const FRESH: i64 = 10 * 60;
/// How much is found at the most.
const FINDS: usize = 40;

#[derive(Default)]
pub struct Mail {
    pub line: Line,
    /// What is in the inbox, the newest first.
    pub list: Vec<Brief>,
    pub unread: usize,
    /// The one that is open.
    pub open: Option<u32>,
    read: HashMap<u32, Result<Content, String>>,
    /// Somebody writes an answer to the open one.
    pub replying: bool,
    pub sending: Option<(u32, Sending)>,
    /// Answers that are not finished, to other messages than the open one.
    pub kept: HashMap<u32, String>,
    /// Done here, but perhaps not there yet.
    gone: HashSet<u32>,
    marks: HashMap<u32, bool>,
    stars: HashMap<u32, bool>,
    /// The highest number so far. What is above it is new.
    top: Option<(u32, u32)>,
    /// The address that somebody is signing in with. Only once that works it is written down.
    pub trying: Option<String>,
    /// There are older ones, and how many are wanted by now.
    pub more: bool,
    pub most: usize,
    /// Somebody wants to know what is new, and when that was last known.
    pub looking: bool,
    pub looked: Option<i64>,
    pub found: Option<Found>,
}
impl Mail {
    pub fn get(&self, uid: u32) -> Option<&Brief> {
        self.list.iter().chain(self.found.iter().flat_map(|f| &f.list)).find(|b| b.uid == uid)
    }
    pub fn content(&self, uid: u32) -> Option<&Result<Content, String>> {
        self.read.get(&uid)
    }
    /// Take over what the server has. Returns what is new since the last time.
    pub fn put(&mut self, i: Inbox, own: &str) -> Vec<Brief> {
        if self.top.is_some_and(|t| t.0 != i.valid) {
            // The numbers mean something else now.
            (self.gone, self.marks, self.stars, self.read, self.top) = Default::default();
            (self.open, self.replying, self.found) = (None, false, None);
        }
        (self.more, self.looking, self.looked) = (i.more, false, Some(now()));
        self.marks.retain(|u, on| i.list.iter().any(|b| b.uid == *u && b.seen != *on));
        self.stars.retain(|u, on| i.list.iter().any(|b| b.uid == *u && b.star != *on));
        let (mut unread, mut list) = (i.unread, vec![]);
        for mut b in i.list {
            if self.gone.contains(&b.uid) {
                unread -= (!b.seen).min(unread > 0) as usize;
                continue;
            }
            if let Some(on) = self.marks.get(&b.uid) {
                unread = if *on { unread.saturating_sub(1) } else { unread + 1 };
                b.seen = *on;
            }
            if let Some(on) = self.stars.get(&b.uid) {
                b.star = *on;
            }
            list.push(b);
        }
        let most = list.iter().map(|b| b.uid).max().unwrap_or(0);
        let before = self.top.map(|t| t.1);
        let new = list.iter().filter(|b| before.is_some_and(|t| b.uid > t) && !b.seen && !b.from.address.eq_ignore_ascii_case(own)).cloned().collect();
        self.top = Some((i.valid, before.unwrap_or(0).max(most)));
        // What is being read stays, also when it left the inbox somewhere else.
        if let Some(b) = self.open.filter(|u| u & mail::FOUND == 0 && !list.iter().any(|b| b.uid == *u)).and_then(|u| self.get(u)).cloned() {
            let at = list.iter().position(|x| x.uid < b.uid).unwrap_or(list.len());
            list.insert(at, b);
        }
        self.read.retain(|u, _| u & mail::FOUND != 0 || list.iter().any(|b| b.uid == *u));
        (self.list, self.unread) = (list, unread);
        new
    }
    pub fn mark(&mut self, uid: u32, on: bool) -> bool {
        if uid & mail::FOUND != 0 {
            // The inbox hears of it from the server, if it is in there.
            let b = self.found.iter_mut().flat_map(|f| &mut f.list).find(|b| b.uid == uid && b.seen != on);
            return b.map(|b| b.seen = on).is_some();
        }
        let Some(b) = self.list.iter_mut().find(|b| b.uid == uid && b.seen != on) else { return false };
        b.seen = on;
        self.unread = if on { self.unread.saturating_sub(1) } else { self.unread + 1 };
        self.marks.insert(uid, on);
        true
    }
    pub fn star(&mut self, uid: u32, on: bool) -> bool {
        let all = if uid & mail::FOUND != 0 { self.found.as_mut().map(|f| &mut f.list) } else { Some(&mut self.list) };
        let Some(b) = all.into_iter().flatten().find(|b| b.uid == uid && b.star != on) else { return false };
        b.star = on;
        if uid & mail::FOUND == 0 {
            self.stars.insert(uid, on);
        }
        true
    }
    /// What is listed: everything, or what is unread. The one that has just been read stays until it is closed.
    pub fn shown(&self, unread: bool) -> impl Iterator<Item = &Brief> {
        let (list, all) = self.found.as_ref().map_or((&self.list, !unread), |f| (&f.list, true));
        list.iter().filter(move |b| all || !b.seen || self.open == Some(b.uid))
    }
    /// The one below it in the list, or above the last one.
    fn after(&self, uid: u32, unread: bool) -> Option<u32> {
        let v: Vec<u32> = self.shown(unread).map(|b| b.uid).collect();
        let at = v.iter().position(|u| *u == uid)?;
        v.get(at + 1).or(at.checked_sub(1).and_then(|i| v.get(i))).copied()
    }
    pub fn take(&mut self, uid: u32) {
        if let Some(f) = self.found.as_mut().filter(|_| uid & mail::FOUND != 0) {
            f.list.retain(|b| b.uid != uid);
        } else {
            if self.get(uid).is_some_and(|b| !b.seen) {
                self.unread = self.unread.saturating_sub(1);
            }
            self.gone.insert(uid);
            self.list.retain(|b| b.uid != uid);
        }
        if self.open == Some(uid) {
            (self.open, self.replying) = (None, false);
        }
        self.read.remove(&uid);
    }
    /// It did not work, so the next list tells how it is.
    pub fn undo(&mut self, o: &Order) {
        match o {
            Order::Away(u, _) => drop(self.gone.remove(u)),
            Order::Seen(u, _) => drop(self.marks.remove(u)),
            Order::AllSeen(v) => self.marks.retain(|u, _| !v.contains(u)),
            Order::Star(u, _) => drop(self.stars.remove(u)),
            _ => {}
        }
    }
    pub fn has_read(&mut self, uid: u32, c: Result<Content, String>) {
        self.read.insert(uid, c);
    }
    pub fn forget_failed(&mut self, uid: u32) {
        if self.read.get(&uid).is_some_and(|r| r.is_err()) {
            self.read.remove(&uid);
        }
    }
}

/// Two connections: one waits for news all the time, and one does what somebody wants, whenever that is.
pub struct Engine {
    pub number: u32,
    address: String,
    want: Arc<Want>,
    orders: Sender<Order>,
    nudge: Sender<()>,
    stop: Arc<AtomicBool>,
    cuts: [Cut; 2],
}
impl Drop for Engine {
    fn drop(&mut self) {
        self.stop.store(true, SeqCst);
        let _ = self.nudge.send(());
        self.cuts.iter().for_each(Cut::cut);
    }
}
impl Engine {
    pub fn start(link: &Link, number: u32, address: String, password: String, primary: bool, codes: bool) -> Engine {
        let _ = smooth_core::mime::OLD.set(smooth_platform::mail::old_text);
        let (orders, todo) = channel();
        let (nudge, nudged) = channel();
        let want = Arc::new(Want { primary: primary.into(), most: mail::LISTED.into(), codes: codes.into() });
        let e = Engine { number, address: address.clone(), want: want.clone(), orders, nudge, stop: Default::default(), cuts: Default::default() };
        let say = |link: Link| move |n: News| link.send(Msg::Mail(number, n));
        let (tell, stop, cut, who) = (say(link.clone()), e.stop.clone(), e.cuts[0].clone(), (address.clone(), password.clone()));
        thread("mail", move || listen(tell, &stop, &cut, &nudged, &who.0, &who.1, &want));
        let (tell, stop, cut, want) = (say(link.clone()), e.stop.clone(), e.cuts[1].clone(), e.want.clone());
        thread("mail orders", move || obey(tell, &stop, &cut, &todo, &address, &password, &want));
        e
    }
    pub fn order(&self, o: Order) {
        let _ = self.orders.send(o);
    }
    /// After sleep or on another network the old connection leads nowhere, and nobody would notice for minutes.
    pub fn wake(&self) {
        self.cuts.iter().for_each(Cut::cut);
        let _ = self.nudge.send(());
    }
}

fn listen(tell: impl Fn(News), stop: &AtomicBool, cut: &Cut, nudged: &Receiver<()>, address: &str, password: &str, want: &Want) {
    let mut known: Vec<Brief> = vec![];
    let (mut valid, mut wait, mut last) = (0, 5, 0);
    while !stop.load(SeqCst) {
        let mut go = || -> mail::Res<()> {
            let mut c = Imap::open(Secure::connect(mail::IMAP, cut)?, address, password)?;
            let v = c.select()?;
            if v != valid {
                (valid, known, last) = (v, vec![], c.next.saturating_sub(1));
            }
            loop {
                // First what somebody is waiting for.
                if want.codes.load(SeqCst) && last > 0 {
                    for b in c.since(last)? {
                        last = last.max(b.uid);
                        if let Some(k) = b.code.as_ref().filter(|_| (now() - b.date).abs() < FRESH) {
                            tell(News::Code(k.clone(), b.from.shown().to_string()));
                        }
                    }
                }
                let i = c.list(&known, want.primary.load(SeqCst), want.most.load(SeqCst))?;
                known.clone_from(&i.list);
                wait = 5;
                tell(News::Inbox(i));
                // Gmail hangs up on whoever says nothing for ten minutes.
                while !c.wait(Duration::from_secs(9 * 60))? {}
                // What comes together is listed together.
                std::thread::sleep(Duration::from_millis(500));
            }
        };
        let why = match go() {
            Ok(()) => continue,
            Err(Fail::Refused(s)) => return tell(News::Line(Line::Refused(s))),
            Err(Fail::Gone(s) | Fail::Said(s)) => s,
            Err(_) => "The server does not answer".into(),
        };
        if stop.load(SeqCst) {
            return;
        }
        // Cut off by a nudge: at once again. Otherwise less and less often.
        let mut again = nudged.try_recv().is_ok();
        if !again {
            tell(News::Line(Line::Down(why)));
            again = !matches!(nudged.recv_timeout(Duration::from_secs(wait)), Err(RecvTimeoutError::Timeout));
            wait = if again { 5 } else { (wait * 2).min(300) };
        }
        while nudged.try_recv().is_ok() {}
        if again {
            // A network that is just coming up needs a moment.
            std::thread::sleep(Duration::from_millis(1500));
        }
    }
}

fn obey(tell: impl Fn(News), stop: &AtomicBool, cut: &Cut, todo: &Receiver<Order>, address: &str, password: &str, want: &Want) {
    let mut known: Vec<Brief> = vec![];
    let mut line: Option<Imap<Secure>> = None;
    loop {
        let o = match todo.recv_timeout(Duration::from_secs(240)) {
            Ok(o) => o,
            // Nobody has wanted anything for a while.
            Err(RecvTimeoutError::Timeout) => {
                if let Some(mut c) = line.take() {
                    c.bye();
                }
                continue;
            }
            Err(_) => return,
        };
        if stop.load(SeqCst) {
            return;
        }
        if let Order::Send(b) = &o {
            // Only ever once: twice would be worse than not at all.
            let (to, text, said) = &**b;
            let t = now();
            let a = Answer { from: address, to, text, said, now: t, zone: (to_local(t) - t) / 60, token: &token() };
            let r = Secure::connect(mail::SMTP, cut).and_then(|w| mail::send(w, password, &a));
            tell(News::Sent(to.uid, r));
            continue;
        }
        let mut old = line.is_some();
        let r = loop {
            let r = ask(&mut line, cut, address, password, &o, &mut known, want);
            match r {
                // It may have been cut while nobody used it. All of these can be done twice.
                Err(Fail::Gone(_) | Fail::Quiet) if old => (line, old) = (None, false),
                r => break r,
            }
        };
        if matches!(r, Err(Fail::Gone(_) | Fail::Quiet)) {
            line = None;
        }
        let words = |f: Fail| match f {
            Fail::Gone(s) | Fail::Said(s) | Fail::Refused(s) => s,
            _ => "The server does not answer".into(),
        };
        match (&o, r) {
            (Order::Read(u), Ok(Got::Content(c))) => tell(News::Read(*u, Ok(c))),
            (Order::Look, Ok(Got::Inbox(i))) => tell(News::Inbox(i)),
            (Order::Look, Err(f)) => tell(News::Line(Line::Down(words(f)))),
            (Order::Find(q), Ok(Got::Found(v))) => tell(News::Found(q.clone(), Ok(v))),
            (Order::Find(q), Err(f)) => tell(News::Found(q.clone(), Err(words(f)))),
            (Order::Read(u), Err(f)) => tell(News::Read(*u, Err(words(f)))),
            (_, Err(f)) => tell(News::Undone(o.clone(), words(f))),
            _ => {}
        }
    }
}
enum Got {
    Nothing,
    Content(Content),
    Inbox(Inbox),
    Found(Vec<Brief>),
}
fn ask(line: &mut Option<Imap<Secure>>, cut: &Cut, address: &str, password: &str, o: &Order, known: &mut Vec<Brief>, want: &Want) -> mail::Res<Got> {
    if line.is_none() {
        let mut c = Imap::open(Secure::connect(mail::IMAP, cut)?, address, password)?;
        c.select()?;
        *line = Some(c);
    }
    let Some(c) = line else { return Ok(Got::Nothing) };
    match o {
        Order::Read(u) => c.read(*u).map(Got::Content),
        Order::Seen(u, on) => c.seen(*u, *on).map(|_| Got::Nothing),
        Order::AllSeen(v) => c.all_seen(v).map(|_| Got::Nothing),
        Order::Star(u, on) => c.star(*u, *on).map(|_| Got::Nothing),
        Order::Away(u, bin) => c.away(*u, *bin).map(|_| Got::Nothing),
        Order::Look => {
            // A server need not tell of what is new until it is asked for the box again.
            c.select()?;
            let i = c.list(known, want.primary.load(SeqCst), want.most.load(SeqCst))?;
            known.clone_from(&i.list);
            Ok(Got::Inbox(i))
        }
        Order::Find(q) => c.find(q, FINDS).map(Got::Found),
        Order::Send(_) => Ok(Got::Nothing),
    }
}
/// Different for every message.
fn token() -> String {
    use std::hash::{BuildHasher, Hasher};
    let r = || std::collections::hash_map::RandomState::new().build_hasher().finish();
    format!("{:016x}{:016x}", r(), r())
}

impl App {
    /// Connect to the account in the settings, or to none.
    pub fn mail_start(&mut self) {
        let m = self.st.cfg.mail.clone();
        self.post = None;
        self.dirty |= topic::MAIL | topic::VIEW | topic::SIZE;
        if m.address.is_empty() || self.run.hands_off {
            self.st.mail = Mail::default();
            return;
        }
        match smooth_platform::mail::password(&m.address) {
            Some(p) => self.mail_connect(m.address, p, m.primary),
            None => self.st.mail = Mail { line: Line::Refused("There is no saved password".into()), ..Default::default() },
        }
    }
    fn mail_connect(&mut self, address: String, password: String, primary: bool) {
        self.post_number = self.post_number.wrapping_add(1);
        self.st.mail = Mail { line: Line::Connecting, ..Default::default() };
        self.post = Some(Engine::start(&self.link, self.post_number, address, password, primary, self.st.cfg.mail.codes));
        self.dirty |= topic::MAIL | topic::VIEW | topic::SIZE;
    }
    /// The settings are different now.
    pub fn mail_changed(&mut self) {
        let m = &self.st.cfg.mail;
        let same = self.post.as_ref().is_some_and(|e| {
            e.want.codes.store(m.codes, SeqCst);
            // The same account, only sorted in another way.
            if e.address == m.address && e.want.primary.swap(m.primary, SeqCst) != m.primary {
                e.order(Order::Look);
            }
            e.address == m.address
        });
        if !same && self.st.mail.trying.is_none() {
            self.mail_start();
        }
    }
    /// Try the address and the password that were typed. They are kept once Google takes them.
    pub fn mail_sign_in(&mut self) {
        let typed = self.st.draft(Field::MailAddress).trim().to_lowercase();
        let address = if self.st.cfg.mail.address.is_empty() { typed } else { self.st.cfg.mail.address.clone() };
        // Google shows it in four groups.
        let password: String = self.st.draft(Field::MailPassword).chars().filter(|c| !c.is_whitespace()).collect();
        if !mail::sound(&address) {
            return self.say("Enter your Gmail address", "Use a format such as name@gmail.com.");
        }
        if password.len() != 16 || !password.chars().all(|c| c.is_ascii_alphanumeric()) {
            return self.say("Enter an app password", "It has 16 letters. Your normal Google password does not work here.");
        }
        self.set_field(None);
        self.st.drafts.remove(&Field::MailPassword);
        self.mail_connect(address.clone(), password.clone(), self.st.cfg.mail.primary);
        self.st.mail.trying = Some(address);
        self.post_key = Some(password);
    }
    pub fn mail_leave(&mut self) {
        smooth_platform::mail::forget(&self.st.cfg.mail.address);
        self.st.drafts.remove(&Field::Reply);
        self.set(|c| c.mail.address.clear());
        self.say("Signed out", "You can also delete the app password in your Google Account.");
    }
    pub fn mail_news(&mut self, number: u32, n: News) {
        if self.post.as_ref().is_none_or(|e| e.number != number) {
            return;
        }
        self.dirty |= topic::MAIL;
        match n {
            News::Inbox(i) => {
                if self.st.mail.line != Line::Fine {
                    self.st.mail.line = Line::Fine;
                    self.dirty |= topic::VIEW | topic::SIZE;
                }
                if let (Some(a), Some(p)) = (self.st.mail.trying.take(), self.post_key.take()) {
                    if let Err(e) = smooth_platform::mail::remember(&a, &p) {
                        self.say("The password could not be saved", &e.message());
                    }
                    self.st.drafts.remove(&Field::MailAddress);
                    self.set(|c| {
                        c.mail.address = a;
                        c.bar.settle();
                    });
                }
                let own = self.st.cfg.mail.address.clone();
                let new = self.st.mail.put(i, &own);
                // The button on the bar comes with the first list.
                self.dirty |= topic::SIZE;
                self.mail_tell(&new);
            }
            News::Line(l) => {
                if let Line::Refused(_) = l {
                    // Asking again with the same password could lock the account.
                    (self.post, self.post_key, self.st.mail.trying) = (None, None, None);
                }
                (self.st.mail.line, self.st.mail.looking) = (l, false);
                self.dirty |= topic::VIEW | topic::SIZE;
            }
            News::Read(u, c) => {
                self.st.mail.has_read(u, c.map_err(|e| e.trim_end_matches('.').to_string()));
                self.dirty |= topic::SIZE;
            }
            News::Code(digits, from) => {
                if self.st.cfg.mail.codes {
                    self.code(digits, from);
                }
            }
            News::Found(q, r) => {
                if let Some(f) = self.st.mail.found.as_mut().filter(|f| f.words == q) {
                    match r {
                        Ok(v) => (f.done, f.list) = (Some(Ok(())), v),
                        Err(e) => f.done = Some(Err(e.trim_end_matches('.').to_string())),
                    }
                    self.dirty |= topic::SIZE;
                }
            }
            News::Undone(o, why) => {
                self.st.mail.undo(&o);
                let what = match o {
                    Order::Away(_, true) => "The message was not deleted",
                    Order::Away(..) => "The message was not archived",
                    _ => "The message was not updated",
                };
                self.say(what, &why);
                // The list tells how it really is.
                if let Some(e) = &self.post {
                    e.wake();
                }
            }
            News::Sent(u, r) => {
                let open = self.st.mail.open == Some(u);
                let state = match &r {
                    Ok(()) => Sending::Sent,
                    Err(Fail::Unsure) => Sending::Failed("The connection was lost. Check Sent in Gmail before you try again.".into()),
                    Err(Fail::Gone(w) | Fail::Said(w) | Fail::Refused(w)) => Sending::Failed(format!("Not sent. {}", w.chars().take(110).collect::<String>())),
                    Err(Fail::Quiet) => Sending::Failed("Not sent. The server does not answer.".into()),
                };
                if r.is_ok() {
                    self.st.mail.kept.remove(&u);
                    if open {
                        self.st.mail.replying = false;
                        if self.st.field == Some(Field::Reply) {
                            self.set_field(None);
                        }
                        self.st.drafts.remove(&Field::Reply);
                    }
                } else if !open {
                    self.say("Your reply was not sent", "Open the message to try again.");
                    if let Some(t) = &mut self.st.toast {
                        t.to = To::Mail(Some(u));
                    }
                }
                self.st.mail.sending = Some((u, state));
            }
        }
    }
    fn mail_tell(&mut self, new: &[Brief]) {
        // One with a code has said what there is to say.
        let codes = self.st.cfg.mail.codes;
        let new: Vec<Brief> = new.iter().filter(|b| !codes || b.code.is_none()).cloned().collect();
        if new.is_empty() || !self.st.cfg.mail.tell || !self.st.cfg.alerts.in_pill || self.quiet() || self.panel() == Some(&panel::PANEL) {
            return;
        }
        let one = |b: &Brief| b.from.shown().to_string();
        let (title, words, to) = match &new[..] {
            [b] => (one(b), panel::subject(b).to_string(), Some(b.uid)),
            v => {
                let mut who: Vec<String> = vec![];
                for b in v {
                    if !who.contains(&one(b)) {
                        who.push(one(b));
                    }
                }
                (format!("{} new messages", v.len()), who.join(", "), None)
            }
        };
        self.say(&title, &words);
        if let Some(t) = &mut self.st.toast {
            t.note.app = "Mail".into();
            t.to = To::Mail(to);
        }
    }
    /// What is being written is kept with its message.
    fn mail_keep(&mut self) {
        if let Some(u) = self.st.mail.open.filter(|_| self.st.mail.replying) {
            let t = self.st.drafts.remove(&Field::Reply).map_or(String::new(), |t| t.text);
            if self.st.field == Some(Field::Reply) {
                self.set_field(None);
                self.st.drafts.remove(&Field::Reply);
            }
            self.st.mail.replying = false;
            if !t.trim().is_empty() {
                self.st.mail.kept.insert(u, t);
            }
        }
    }
    /// The message that is open has been read.
    pub fn mail_read(&mut self) {
        if let Some(u) = self.st.mail.open.filter(|_| self.panel() == Some(&panel::PANEL)) {
            if self.st.mail.mark(u, true) {
                self.mail_order(Order::Seen(u, true));
                self.dirty |= topic::MAIL | topic::SIZE;
            }
        }
    }
    fn mail_order(&mut self, o: Order) {
        if let Some(e) = &self.post {
            e.order(o);
        }
    }
    pub fn mail_act(&mut self, a: Act, at: At) {
        self.dirty |= topic::MAIL | topic::SIZE;
        match a {
            Act::MailOpen(u) => {
                if self.panel() != Some(&panel::PANEL) {
                    self.act(Act::Open(panel::PANEL), at);
                }
                if self.st.mail.open != u {
                    self.mail_keep();
                }
                self.st.mail.open = u;
                let Some(u) = u else { return };
                if let Some(t) = self.st.mail.kept.remove(&u) {
                    self.st.drafts.insert(Field::Reply, TextBox::new(&t));
                    self.st.mail.replying = true;
                }
                self.st.mail.forget_failed(u);
                if self.st.mail.content(u).is_none() {
                    self.mail_order(Order::Read(u));
                }
                self.cancel(Tick::Read);
                match self.st.cfg.mail.read {
                    MarkRead::Opened => self.mail_read(),
                    MarkRead::Later => self.after(Tick::Read, 3000),
                    MarkRead::Never => {}
                }
            }
            Act::MailAll => {
                let v: Vec<u32> = self.st.mail.list.iter().filter(|b| !b.seen).map(|b| b.uid).collect();
                for u in &v {
                    self.st.mail.mark(*u, true);
                }
                if !v.is_empty() {
                    self.mail_order(Order::AllSeen(v));
                }
            }
            Act::MailStar(u, on) => {
                if self.st.mail.star(u, on) {
                    self.mail_order(Order::Star(u, on));
                }
            }
            Act::MailSeen(u, on) => {
                if self.st.mail.mark(u, on) {
                    self.mail_order(Order::Seen(u, on));
                }
                if !on && self.st.mail.open == Some(u) {
                    self.mail_keep();
                    self.st.mail.open = None;
                }
            }
            Act::MailAway(u, bin) => {
                let mut next = None;
                if self.st.mail.open == Some(u) {
                    self.mail_keep();
                    next = self.st.mail.after(u, self.st.cfg.mail.unread).filter(|_| self.st.cfg.mail.next);
                }
                self.st.mail.take(u);
                self.mail_order(Order::Away(u, bin));
                if next.is_some() {
                    self.mail_act(Act::MailOpen(next), at);
                }
            }
            Act::MailLook => {
                self.st.mail.looking = true;
                match self.st.mail.line {
                    // It is waiting to try again. It need not wait any longer.
                    Line::Down(_) => {
                        if let Some(e) = &self.post {
                            e.wake();
                        }
                    }
                    _ => self.mail_order(Order::Look),
                }
            }
            Act::MailMore => {
                let m = &mut self.st.mail;
                if m.more && !m.looking && m.found.is_none() && m.list.len() < mail::UTMOST {
                    (m.most, m.looking) = (m.most.max(mail::LISTED) + mail::LISTED, true);
                    if let Some(e) = &self.post {
                        e.want.most.store(m.most, SeqCst);
                        e.order(Order::Look);
                    }
                }
            }
            Act::MailFind => {
                let words = self.st.draft(Field::MailFind).trim().to_string();
                if words.is_empty() {
                    self.st.mail.found = None;
                } else if self.st.mail.found.as_ref().is_none_or(|f| f.words != words || matches!(f.done, Some(Err(_)))) {
                    self.st.mail.found = Some(Found { words: words.clone(), ..Default::default() });
                    self.mail_order(Order::Find(words));
                }
            }
            Act::MailUnfind => {
                self.st.drafts.remove(&Field::MailFind);
                self.set_field(None);
                self.st.mail.found = None;
            }
            Act::MailBrowse(u) => {
                let who = self.st.cfg.mail.address.clone();
                let b = u.and_then(|u| self.st.mail.get(u)).cloned().unwrap_or_default();
                self.act(Act::Url(mail::page(&who, &b)), at);
            }
            Act::MailReply(on) => {
                if on {
                    self.st.mail.sending = None;
                    self.st.mail.replying = true;
                    self.set_field(Some(Field::Reply));
                } else {
                    self.set_field(None);
                    self.st.drafts.remove(&Field::Reply);
                    (self.st.mail.replying, self.st.mail.sending) = (false, None);
                }
            }
            Act::MailOut => {
                let text = self.st.draft(Field::Reply).trim().to_string();
                let Some(b) = self.st.mail.open.and_then(|u| self.st.mail.get(u)).cloned() else { return };
                let going = matches!(self.st.mail.sending, Some((_, Sending::Going)));
                if text.is_empty() || going || self.post.is_none() {
                    return;
                }
                let said = match self.st.mail.content(b.uid) {
                    Some(Ok(c)) => c.clone(),
                    _ => Content::default(),
                };
                self.st.mail.sending = Some((b.uid, Sending::Going));
                let sign = self.st.cfg.mail.signature.trim();
                let text = if sign.is_empty() { text } else { format!("{text}\n\n{sign}") };
                self.mail_order(Order::Send(Box::new((b, text, said))));
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn inbox(valid: u32, all: &[(u32, bool)]) -> Inbox {
        Inbox { valid, list: all.iter().map(|(uid, seen)| Brief { uid: *uid, seen: *seen, ..Default::default() }).collect(), unread: all.iter().filter(|a| !a.1).count(), more: false }
    }
    fn uids(v: &[Brief]) -> Vec<u32> {
        v.iter().map(|b| b.uid).collect()
    }
    #[test]
    fn shows_what_is_unread_and_goes_to_the_next_one() {
        let mut m = Mail::default();
        m.put(inbox(1, &[(9, false), (8, true), (7, false), (5, false)]), "me@x.org");
        let shown = |m: &Mail| m.shown(true).map(|b| b.uid).collect::<Vec<_>>();
        assert_eq!(shown(&m), [9, 7, 5]);
        assert_eq!((m.after(9, true), m.after(9, false), m.after(5, true)), (Some(7), Some(8), Some(7)));
        // It does not vanish while it is being read.
        m.open = Some(7);
        m.mark(7, true);
        assert_eq!(shown(&m), [9, 7, 5]);
        m.open = None;
        assert_eq!((shown(&m), m.unread), (vec![9, 5], 2));
        assert!(m.star(5, true) && !m.star(5, true));
        // The server has not heard of it yet.
        m.put(inbox(1, &[(9, false), (5, false)]), "me@x.org");
        assert!(m.list[1].star);
        m.undo(&Order::Star(5, true));
        m.put(inbox(1, &[(9, false), (5, false)]), "me@x.org");
        assert!(!m.list[1].star);
    }
    #[test]
    fn tells_only_what_is_new() {
        let mut m = Mail::default();
        assert!(m.put(inbox(1, &[(5, false), (3, true)]), "me@x.org").is_empty(), "the first time everything is old");
        assert_eq!(uids(&m.put(inbox(1, &[(7, false), (6, true), (5, false)]), "me@x.org")), [7]);
        assert!(m.put(inbox(1, &[(5, false)]), "me@x.org").is_empty());
        assert!(m.put(inbox(1, &[(7, false), (5, false)]), "me@x.org").is_empty(), "back again is not new");
        assert!(m.put(inbox(2, &[(90, false)]), "me@x.org").is_empty(), "other numbers");
        let mut own = inbox(2, &[(91, false)]);
        own.list[0].from.address = "Me@x.org".into();
        assert!(m.put(own, "me@x.org").is_empty());
    }
    #[test]
    fn what_was_done_here_stays_done() {
        let mut m = Mail::default();
        m.put(inbox(1, &[(5, false), (4, false), (3, true)]), "");
        assert!(m.mark(5, true) && !m.mark(5, true));
        m.take(4);
        assert_eq!((m.unread, uids(&m.list)), (0, vec![5, 3]));
        // The server has not heard of it yet.
        m.put(inbox(1, &[(5, false), (4, false), (3, true)]), "");
        assert_eq!((m.unread, uids(&m.list), m.list[0].seen), (0, vec![5, 3], true));
        // Now it has, and later somebody marks it as unread on the phone.
        m.put(inbox(1, &[(5, true), (3, true)]), "");
        m.put(inbox(1, &[(5, false), (3, true)]), "");
        assert_eq!((m.unread, m.list[0].seen), (1, false));
        // It did not work after all.
        m.take(3);
        m.undo(&Order::Away(3, false));
        m.put(inbox(1, &[(5, false), (3, true)]), "");
        assert_eq!(uids(&m.list), [5, 3]);
    }
    #[test]
    fn what_is_being_read_stays() {
        let mut m = Mail::default();
        m.put(inbox(1, &[(5, true), (4, true)]), "");
        (m.open, m.replying) = (Some(5), true);
        m.has_read(5, Ok(Content::default()));
        m.put(inbox(1, &[(6, false), (4, true)]), "");
        assert!(m.replying && uids(&m.list) == [6, 5, 4] && m.content(5).is_some());
        m.take(5);
        assert_eq!((m.open, m.replying), (None, false));
        // Another numbering: nothing that was known is still true.
        m.open = Some(6);
        m.put(inbox(9, &[(6, false)]), "");
        assert_eq!(m.open, None);
    }
}
