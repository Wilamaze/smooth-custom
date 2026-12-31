//! The iPhone: what Gumdrop knows of it, and what it asks Phone Link to do. Contacts and the
//! list of chats are kept on this PC, encrypted by Windows for this account, so that the panel is there at once.
use crate::app::{App, Tick};
use crate::jobs::Msg;
use crate::acts::At;
use crate::state::*;
use crate::views::{phone as panel, topic};
use smooth_core::book::{whole, Book, Call, Match, Way};
use smooth_core::phone::{self, Part, Problem, Said, Thread};
use smooth_platform as os;
use smooth_platform::notify::Note;
use smooth_platform::phone::{Cmd, Event, Health, Live, Outcome, Stage};
use std::sync::atomic::Ordering::SeqCst;
use std::sync::mpsc::Sender;
use std::time::Instant;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PhoneTab {
    #[default]
    Calls,
    Chats,
    Notes,
}
/// The call that is there, or is about to be.
#[derive(Clone, Debug, PartialEq)]
pub struct OnCall {
    pub name: String,
    pub number: String,
    pub since: Instant,
    pub live: Live,
    /// The small keypad for menus is open.
    pub keys: bool,
    pub typed: String,
    /// Something did not work.
    pub note: Option<String>,
}
/// How it went with an answer.
#[derive(Clone, Debug, PartialEq)]
pub enum Told {
    Going,
    /// Phone Link has taken it. Whether it has arrived it does not say.
    Handed,
    Sent,
    /// The button was pressed, but the message did not show up.
    Unsure,
    Failed(String),
}
type Did<T> = Result<T, String>;
#[derive(Clone, Debug, Default)]
pub struct Phone {
    pub state: os::phone::State,
    pub tab: PhoneTab,
    /// The notification that is being answered.
    pub answer: Option<u32>,
    /// How it went with the one that was answered last.
    pub told: Option<(u32, Told)>,
    pub threads: Option<Did<Vec<Thread>>>,
    pub chat: Option<(String, Option<Did<Vec<Said>>>)>,
    pub sending: Option<Told>,
    /// A new message: looking for somebody, and then whom it goes to. The number is empty where the chat is there already.
    pub writing: bool,
    pub to: Option<String>,
    pub book: Book,
    /// Whoever fits what was typed, and which of them is chosen.
    pub hits: Vec<Match>,
    pub pick: usize,
    /// All contacts are being read.
    pub reading: bool,
    pub call: Option<OnCall>,
    /// Why the last call did not come about.
    pub failed: Option<String>,
    pub health: Health,
    /// Windows lets apps make calls.
    pub may_call: bool,
    /// The chats have only been read from what was kept.
    pub stale: bool,
    pub checking: bool,
    /// Where iCloud keeps the photos, if it is on this PC.
    pub photos: Option<String>,
}
#[derive(Clone, Debug)]
pub enum News {
    Engine(Event),
    /// Whether Phone Link took an answer to this notification.
    Answered(u32, bool),
    Photos(Option<String>),
}

impl State {
    /// The iPhone among what is connected by Bluetooth.
    pub fn iphone(&self) -> Option<&os::net::Bluetooth> {
        let own = &self.cfg.phone.device;
        let like = |d: &&os::net::Bluetooth| if own.is_empty() { d.name.to_lowercase().contains("iphone") } else { d.name == *own };
        // Headphones are no phone, whatever somebody has chosen once.
        let like = |d: &&os::net::Bluetooth| like(d) && (d.phone || d.name.to_lowercase().contains("iphone"));
        // The same phone can be there twice. The one that is connected counts.
        let own = &self.phone.health.name;
        if let Some(d) = self.net.devices.iter().filter(|d| !own.is_empty() && d.name == *own).max_by_key(|d| (d.connected, d.battery.is_some())) {
            return Some(d);
        }
        self.net.devices.iter().filter(like).max_by_key(|d| (d.connected, d.battery.is_some()))
    }
    pub fn phone_notes(&self) -> impl Iterator<Item = &Note> {
        self.notes.iter().filter(|n| phone::is(&n.aumid))
    }
}
/// What is kept between two starts: people and calls, and the list of chats.
type Kept = (Book, Vec<(String, String)>);
fn place() -> std::path::PathBuf {
    os::util::data_dir().join("phone.bin")
}
fn load() -> Kept {
    std::fs::read(place()).ok().and_then(|b| os::util::unseal(&b)).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}
/// All of it is read again after so long.
const WEEK: i64 = 7 * 86400;
/// Which app on the phone it is from, as far as anybody says.
pub fn from(n: &Note) -> &str {
    n.source.as_deref().filter(|s| !s.is_empty()).unwrap_or(if n.title.is_empty() { "iPhone" } else { &n.title })
}
fn photos() -> Option<String> {
    let home = std::path::PathBuf::from(std::env::var_os("USERPROFILE")?);
    ["Pictures\\iCloud Photos\\Photos", "Pictures\\iCloud Photos", "iCloudPhotos\\Photos"].into_iter().map(|p| home.join(p)).find(|p| p.is_dir()).map(|p| p.to_string_lossy().into_owned())
}

impl App {
    /// Start or stop, as the settings say.
    pub fn phone_start(&mut self) {
        let on = self.st.cfg.phone.on;
        self.dirty |= topic::PHONE | topic::VIEW | topic::SIZE;
        if !on {
            self.phone_stop();
            self.st.phone = Phone::default();
            for t in [Tick::Phone, Tick::PhoneReady, Tick::PhoneFind] {
                self.cancel(t);
            }
            return;
        }
        if self.phone.is_some() || self.run.hands_off || self.run.trial {
            return;
        }
        let kept = load();
        self.st.phone.book = kept.0;
        self.st.phone.threads = (!kept.1.is_empty()).then(|| Ok(kept.1.into_iter().map(|(who, preview)| Thread { who, unread: false, preview }).collect()));
        self.st.phone.stale = true;
        self.st.phone.may_call = os::phone::may_call();
        os::phone::hush(self.st.cfg.phone.quiet);
        let tx = os::phone::start(self.link.post(|e| Msg::Phone(News::Engine(e))));
        let _ = tx.send(Cmd::Look);
        self.phone = Some(tx);
        self.after(Tick::Phone, 0);
        // Not while everything else is starting.
        self.after(Tick::PhoneReady, 12_000);
        let link = self.link.clone();
        os::util::thread("photos", move || link.send(Msg::Phone(News::Photos(photos()))));
    }
    /// Its window goes back to where it was, and its banners are on again.
    pub fn phone_stop(&mut self) {
        if let Some(p) = self.phone.take() {
            self.phone_keep();
            let _ = p.send(Cmd::Stop);
            os::phone::hush(false);
        }
    }
    /// Write down what the panel shows at once the next time.
    pub fn phone_keep(&mut self) {
        if self.run.hands_off || self.phone.is_none() && self.st.phone.book == Book::default() {
            return;
        }
        let p = &self.st.phone;
        let threads: Vec<(String, String)> = p.threads.iter().flatten().flatten().map(|t| (t.who.clone(), t.preview.chars().take(80).collect())).collect();
        if let Some(b) = serde_json::to_vec(&(&p.book, &threads)).ok().and_then(|b| os::util::seal(&b)) {
            let _ = std::fs::write(place(), b);
        }
    }
    /// The PC has calmed down after the start: get everything ready, so that nobody has to wait for it later.
    pub fn phone_ready(&mut self) {
        let c = &self.st.cfg.phone;
        if c.chats || c.dial {
            self.phone_ask(Cmd::Ready);
            self.phone_ask(Cmd::Health);
            if c.chats {
                self.phone_ask(Cmd::Threads);
            }
            if os::util::now() - self.st.phone.book.read > WEEK {
                self.st.phone.reading = true;
                self.phone_ask(Cmd::Contacts);
            }
        }
    }
    /// What was typed is different now.
    pub fn phone_typed(&mut self) {
        let q = self.st.draft(Field::PhoneFind).trim().to_string();
        let p = &mut self.st.phone;
        p.hits = p.book.find(&q, os::util::now());
        p.hits.truncate(30);
        p.pick = 0;
        p.failed = None;
        // What is not known here may be known there.
        if q.chars().count() >= 2 && p.hits.len() < 3 {
            self.later(Tick::PhoneFind, 220);
        }
        self.dirty |= topic::PHONE | topic::SIZE;
    }
    pub fn phone_find(&mut self) {
        let q = self.st.draft(Field::PhoneFind).trim().to_string();
        if !q.is_empty() {
            self.phone_ask(Cmd::Find(q));
        }
    }
    /// The person and the number that Enter means.
    pub fn phone_choice(&self) -> Option<(String, String)> {
        let p = &self.st.phone;
        if let Some(x) = p.hits.get(p.pick).and_then(|m| p.book.people.get(m.at)) {
            return Some((x.name.clone(), x.best()?.number.clone()));
        }
        whole(self.st.draft(Field::PhoneFind)).map(|n| (p.book.whose(&n).map_or(String::new(), |x| x.name.clone()), n))
    }
    pub fn phone_ask(&self, c: Cmd) {
        if let Some(p) = &self.phone {
            let _: Result<(), _> = Sender::send(p, c);
        }
    }
    /// Now and then: whether it is connected, and how full its battery is.
    pub fn phone_look(&mut self) {
        if self.phone.is_some() {
            let _ = self.to.net.send(os::net::Cmd::Devices);
            // Screens may have changed, and it has to stay out of sight.
            self.phone_ask(Cmd::Look);
            self.after(Tick::Phone, 5 * 60_000);
        }
    }
    /// Its hidden window has come to the front, so somebody has opened it.
    pub fn phone_front(&mut self) {
        let w = self.st.phone.state.parked;
        if w != 0 && os::wins::foreground() == w {
            self.phone_ask(Cmd::Show);
        }
    }
    pub fn phone_news(&mut self, n: News) {
        self.dirty |= topic::PHONE;
        let p = &mut self.st.phone;
        match n {
            News::Photos(x) => p.photos = x,
            News::Answered(id, yes) => {
                if p.told.as_ref().is_some_and(|t| t.0 == id) {
                    p.told = Some((id, if yes { Told::Handed } else { Told::Failed("Phone Link did not take the reply".into()) }));
                }
                if yes && p.answer == Some(id) {
                    p.answer = None;
                    self.phone_clear();
                } else if !yes && self.panel() != Some(&panel::PANEL) {
                    self.say("Phone Link did not respond", "Use your iPhone or open Phone Link.");
                }
            }
            News::Engine(Event::State(s)) => {
                if p.state != s {
                    p.state = s;
                    self.after(Tick::Windows, 0);
                }
            }
            News::Engine(Event::Threads(t)) => {
                // What is known already is better than an error, but only one that is new.
                if t.is_ok() || !p.stale || p.threads.is_none() {
                    p.stale = false;
                    p.threads = Some(t);
                }
                self.after(Tick::PhoneKeep, 3000);
            }
            News::Engine(Event::Health(h)) => {
                p.health = h;
                p.may_call = os::phone::may_call();
            }
            News::Engine(Event::Found(q, v, _)) => {
                let mut new = false;
                for (n, k, l) in &v {
                    new |= p.book.learn(n, k, l, "");
                }
                if new && self.st.draft(Field::PhoneFind).trim().starts_with(&q) {
                    let pick = self.st.phone.pick;
                    let at = self.st.phone.hits.get(pick).map(|h| h.at);
                    let q = self.st.draft(Field::PhoneFind).to_string();
                    let p = &mut self.st.phone;
                    p.hits = p.book.find(&q, os::util::now());
                    p.hits.truncate(30);
                    // Whoever was chosen stays that.
                    p.pick = p.hits.iter().position(|h| Some(h.at) == at).unwrap_or(0);
                    self.dirty |= topic::SIZE;
                    self.after(Tick::PhoneKeep, 3000);
                }
            }
            News::Engine(Event::Book(b, done)) => {
                if done && b.read > 0 && b.people.len() >= 3 {
                    p.book.renew(b, os::util::now());
                } else {
                    for x in &b.people {
                        for l in &x.lines {
                            p.book.learn(&x.name, &l.number, &l.label, &x.company);
                        }
                    }
                }
                p.reading = !done;
                if done {
                    // Places in the list have changed.
                    self.phone_typed();
                    self.after(Tick::PhoneKeep, 1000);
                }
            }
            News::Engine(Event::Call(l)) => self.phone_live(l),
            News::Engine(Event::NoCall(why)) => {
                p.call = None;
                p.failed = Some(why.clone());
                if self.panel() != Some(&panel::PANEL) {
                    self.say("The call was not placed", &why);
                }
            }
            News::Engine(Event::Stuck(why)) => {
                if let Some(c) = &mut p.call {
                    c.note = Some(why);
                }
            }
            News::Engine(Event::Chat(who, said)) => {
                if let Some(c) = p.chat.as_mut().filter(|c| c.0 == who) {
                    // What was there is better than an error after it.
                    if said.is_ok() || c.1.is_none() {
                        c.1 = Some(said);
                    }
                }
            }
            News::Engine(Event::Sent(who, how)) => {
                let how = match how {
                    Outcome::Sent => Told::Sent,
                    Outcome::Unsure => Told::Unsure,
                    Outcome::Failed(why) => Told::Failed(why),
                };
                let shown = p.chat.as_ref().is_some_and(|c| c.0 == who);
                p.sending = Some(how.clone()).filter(|_| shown);
                if shown && !matches!(how, Told::Failed(_)) {
                    self.phone_clear();
                }
                if !shown || self.panel() != Some(&panel::PANEL) {
                    match how {
                        Told::Sent => self.say("Message sent", &who),
                        Told::Unsure => self.say("Message not confirmed", &format!("{who}. Check your iPhone before you send it again.")),
                        _ => self.say("Message not sent", &who),
                    }
                }
            }
            News::Engine(Event::Report(r)) => {
                p.checking = false;
                let to = os::util::downloads_dir().join("Gumdrop iPhone check.txt");
                match std::fs::write(&to, r) {
                    Ok(()) => {
                        self.say("Saved to Downloads", "Gumdrop iPhone check.txt");
                        os::util::thread("open", move || os::util::reveal(&to.to_string_lossy()));
                    }
                    Err(e) => self.say("Something went wrong", &e.to_string()),
                }
            }
        }
    }
    fn phone_live(&mut self, l: Live) {
        let now = os::util::now();
        let p = &mut self.st.phone;
        if l.stage == Stage::Over {
            if p.call.take().is_some() {
                self.after(Tick::PhoneKeep, 1000);
            }
            return;
        }
        match &mut p.call {
            Some(c) => {
                if l.stage != Stage::Asked {
                    c.note = None;
                }
                c.live = l;
            }
            // One that began on the phone, or was answered there.
            None => {
                let last = p.book.calls.first().filter(|c| c.way != Way::Out && now - c.at < 90).cloned();
                if last.is_some() && matches!(l.stage, Stage::On(_)) {
                    p.book.was(Way::In);
                }
                let (name, number) = last.map_or_else(Default::default, |c| (c.name, c.number));
                p.call = Some(OnCall { name, number, since: Instant::now(), live: l, keys: false, typed: String::new(), note: None });
            }
        }
        self.dirty |= topic::SIZE;
    }
    fn phone_clear(&mut self) {
        if self.st.field == Some(Field::PhoneReply) {
            self.set_field(None);
        }
        self.st.drafts.remove(&Field::PhoneReply);
    }
    /// The panel has been opened.
    pub fn phone_opened(&mut self) {
        self.later(Tick::Phone, 0);
        self.phone_ask(Cmd::Health);
        if self.st.phone.tab == PhoneTab::Chats {
            self.phone_ask(Cmd::Threads);
        }
        self.st.drafts.remove(&Field::PhoneFind);
        self.phone_typed();
    }
    /// What a notification of the phone looks like on the bar. `None`: nobody wants to see it.
    pub fn phone_toast(&self, mut n: Note) -> Option<Toast> {
        let c = &self.st.cfg;
        if c.phone.muted.iter().any(|m| m == from(&n)) {
            return None;
        }
        if let Some(s) = &n.source {
            n.app.clone_from(s);
        }
        // Somebody who is calling waits longer than a message does.
        let secs = if n.offer.call { 45 } else { c.alerts.seconds as u64 };
        if c.phone.hide {
            n.title = if n.offer.call { "Incoming call".into() } else { from(&n).to_string() };
            // Without a name for the app that would be a person.
            if n.source.is_none() && !n.offer.call {
                n.title = "iPhone".into();
            }
            n.body = if n.offer.call { String::new() } else { "New notification".into() };
            n.face = None;
        }
        Some(Toast { to: To::Phone, ..Toast::new(n, secs) })
    }
    /// Somebody is calling, as far as a notification says.
    pub fn phone_rings(&mut self, n: &Note) {
        let who = if n.title.trim().is_empty() { &n.body } else { &n.title };
        let number = phone::number(who).unwrap_or_default();
        let name = self.st.phone.book.whose(&number).map_or(if number.is_empty() { who.clone() } else { String::new() }, |p| p.name.clone());
        self.st.phone.book.log(Call { name, number, way: Way::Missed, at: os::util::now() });
        self.phone_ask(Cmd::Watch);
        self.after(Tick::PhoneKeep, 5000);
    }
    /// Answer whoever is calling, or say no.
    pub fn phone_pick_up(&mut self, yes: bool) {
        let at = self.keyboard();
        let ring = self.st.phone_notes().find(|n| n.offer.call).and_then(|n| {
            let good = |i: usize, b: &phone::Button| b.good.unwrap_or(i == 0);
            n.offer.buttons.iter().enumerate().find(|(i, b)| b.input.is_none() && good(*i, b) == yes).map(|(i, _)| (n.id, i))
        });
        match ring {
            Some((id, i)) => self.act(Act::PhonePress(id, i), at),
            None if yes => self.phone_ask(Cmd::Hold(Part::Answer)),
            None if self.st.phone.call.is_some() => self.phone_act(Act::PhoneHold(Part::End), at),
            None => self.phone_ask(Cmd::Hold(Part::Decline)),
        }
    }
    /// Press a button of a notification, or send an answer through it.
    fn phone_tell(&mut self, n: &Note, words: String, typed: Vec<(String, String)>) {
        self.expect();
        if self.run.hands_off {
            return;
        }
        let (link, id, aumid) = (self.link.clone(), n.id, n.aumid.clone());
        os::util::thread("answer", move || link.send(Msg::Phone(News::Answered(id, os::notify::answered(&aumid, &words, &typed)))));
    }
    pub fn phone_act(&mut self, a: Act, at: At) {
        self.dirty |= topic::PHONE | topic::SIZE;
        let note = |a: &App, id: u32| a.st.phone_notes().find(|n| n.id == id).cloned();
        match a {
            Act::PhoneTab(t) => {
                self.phone_clear();
                let p = &mut self.st.phone;
                (p.tab, p.chat, p.answer, p.sending, p.writing, p.to) = (t, None, None, None, false, None);
                self.st.drafts.remove(&Field::PhoneFind);
                self.phone_typed();
                if t == PhoneTab::Chats {
                    self.phone_ask(Cmd::Threads);
                }
            }
            Act::PhoneAnswer(id) => {
                let had = self.st.phone.answer;
                if had != id {
                    self.phone_clear();
                }
                if id.is_some() && self.panel() != Some(&panel::PANEL) {
                    self.act(Act::Open(panel::PANEL), at);
                }
                self.st.toast.take_if(|t| t.to == To::Phone && Some(t.note.id) == id);
                let can = id.and_then(|id| note(self, id)).is_some_and(|n| n.offer.send().is_some()) && self.st.cfg.phone.answer;
                let p = &mut self.st.phone;
                if id.is_some() {
                    p.tab = PhoneTab::Notes;
                }
                p.answer = id.filter(|_| can);
                if p.answer.is_some() {
                    p.told = None;
                    self.set_field(Some(Field::PhoneReply));
                }
                self.dirty |= topic::NOTES;
            }
            Act::PhoneSend => {
                let text = self.st.draft(Field::PhoneReply).trim().to_string();
                if text.is_empty() {
                    return;
                }
                if let Some(who) = self.st.phone.chat.as_ref().map(|c| c.0.clone()) {
                    if self.st.phone.sending != Some(Told::Going) && (self.phone.is_some() || self.run.hands_off) {
                        self.st.phone.sending = Some(Told::Going);
                        let now = os::util::now();
                        let p = &mut self.st.phone;
                        p.book.used(&who, p.to.as_deref().unwrap_or(""), now);
                        let c = match p.to.clone() {
                            Some(number) => Cmd::SendNew(if number == who { String::new() } else { who }, number, text),
                            None => Cmd::Send(who, text),
                        };
                        self.phone_ask(c);
                    }
                } else if let Some(n) = self.st.phone.answer.and_then(|id| note(self, id)) {
                    let (Some(input), Some(send)) = (&n.offer.input, n.offer.send()) else { return };
                    if self.st.phone.told != Some((n.id, Told::Going)) {
                        self.st.phone.told = Some((n.id, Told::Going));
                        self.phone_tell(&n, send.words.clone(), vec![(input.id.clone(), text)]);
                    }
                }
            }
            Act::PhonePress(id, i) => {
                let Some(n) = note(self, id) else { return };
                let Some(b) = n.offer.buttons.get(i) else { return };
                self.st.toast.take_if(|t| t.note.id == id);
                self.phone_tell(&n, b.words.clone(), vec![]);
                self.dirty |= topic::NOTES;
            }
            Act::PhoneChat(who) => {
                self.phone_clear();
                let p = &mut self.st.phone;
                (p.sending, p.writing, p.to) = (None, false, None);
                p.chat = who.clone().map(|w| (w, None));
                self.phone_ask(who.map_or(Cmd::Threads, Cmd::Open));
            }
            Act::PhoneNew => {
                self.phone_clear();
                let p = &mut self.st.phone;
                (p.writing, p.chat, p.sending, p.to) = (true, None, None, None);
                self.st.drafts.remove(&Field::PhoneFind);
                self.phone_typed();
                self.set_field(Some(Field::PhoneFind));
            }
            Act::PhoneSay(name, number) => {
                if self.panel() != Some(&panel::PANEL) {
                    self.act(Act::Open(panel::PANEL), at);
                }
                self.phone_clear();
                let p = &mut self.st.phone;
                // With a chat that is there already, all of it can be seen.
                let known = !name.is_empty() && p.threads.iter().flatten().flatten().filter(|t| t.who == name).count() == 1;
                let who = if name.is_empty() { number.clone() } else { name };
                (p.tab, p.writing, p.sending, p.answer) = (PhoneTab::Chats, false, None, None);
                p.to = (!known).then_some(number);
                p.chat = Some((who.clone(), if known { None } else { Some(Ok(vec![])) }));
                if known {
                    self.phone_ask(Cmd::Open(who));
                }
                self.set_field(Some(Field::PhoneReply));
            }
            Act::PhoneOpen(name) => {
                if self.panel() != Some(&panel::PANEL) {
                    self.act(Act::Open(panel::PANEL), at);
                }
                self.st.phone.tab = PhoneTab::Calls;
                self.st.drafts.insert(Field::PhoneFind, smooth_core::edit::TextBox::new(&name));
                self.phone_typed();
                self.set_field(Some(Field::PhoneFind));
            }
            Act::PhoneLine(name, number) => {
                if let Some(p) = self.st.phone.book.people.iter_mut().find(|p| p.name == name) {
                    p.pick = number;
                }
                self.after(Tick::PhoneKeep, 2000);
            }
            Act::PhoneStar(name) => {
                self.st.phone.book.star(&name);
                self.after(Tick::PhoneKeep, 2000);
            }
            Act::PhoneContacts => {
                self.st.phone.reading = true;
                self.phone_ask(Cmd::Contacts);
            }
            // Enter in the box for names.
            Act::PhoneGo => {
                if let Some((name, number)) = self.phone_choice() {
                    let a = if self.st.phone.writing { Act::PhoneSay(name, number) } else { Act::PhoneCall(name, number) };
                    self.act(a, at);
                }
            }
            Act::PhoneCall(name, number) => {
                if self.st.phone.call.is_some() {
                    return;
                }
                if self.panel() != Some(&panel::PANEL) {
                    self.act(Act::Open(panel::PANEL), at);
                }
                let now = os::util::now();
                let p = &mut self.st.phone;
                p.tab = PhoneTab::Calls;
                p.failed = None;
                p.book.used(&name, &number, now);
                p.book.log(Call { name: name.clone(), number: number.clone(), way: Way::Out, at: now });
                p.call = Some(OnCall { name, number: number.clone(), since: Instant::now(), live: Live::default(), keys: false, typed: String::new(), note: None });
                os::phone::CANCEL.store(false, SeqCst);
                self.phone_ask(Cmd::Call(number));
                self.set_field(None);
                self.after(Tick::PhoneKeep, 3000);
            }
            Act::PhoneHold(part) => {
                let Some(c) = &mut self.st.phone.call else { return self.phone_ask(Cmd::Hold(part)) };
                c.note = None;
                if part == Part::End {
                    os::phone::CANCEL.store(true, SeqCst);
                    match c.live.stage {
                        // Nothing has been pressed yet, or nobody knows. If there is a call after all, it is ended.
                        Stage::Asked => self.phone_ask(Cmd::Hold(part)),
                        Stage::Unsure => {
                            self.st.phone.call = None;
                            return;
                        }
                        _ => self.phone_ask(Cmd::Hold(part)),
                    }
                } else {
                    self.phone_ask(Cmd::Hold(part));
                }
            }
            Act::PhoneKeys => {
                if let Some(c) = &mut self.st.phone.call {
                    c.keys ^= true;
                }
            }
            Act::PhoneKey(k) => {
                if let Some(c) = &mut self.st.phone.call {
                    c.typed.push(k);
                    self.phone_ask(Cmd::Key(k));
                }
            }
            Act::PhoneClear => {
                let v: Vec<u32> = self.st.phone_notes().filter(|n| !n.offer.call).map(|n| n.id).collect();
                for id in v {
                    self.act(Act::NoteDismiss(id), at.clone());
                }
            }
            Act::PhoneMute(who) => {
                self.set(|c| {
                    let m = &mut c.phone.muted;
                    match m.iter().position(|x| *x == who) {
                        Some(i) => drop(m.remove(i)),
                        None => m.push(who.clone()),
                    }
                });
                self.dirty |= topic::VIEW;
            }
            Act::PhoneShow => {
                self.close(false);
                self.phone_ask(Cmd::Show);
            }
            Act::PhoneLook => {
                self.phone_ask(Cmd::Refresh);
                self.later(Tick::Phone, 0);
                self.phone_ask(Cmd::Threads);
                match (&mut self.st.phone, self.st.cfg.phone.chats) {
                    (Phone { chat: Some((who, said)), .. }, true) => {
                        *said = None;
                        let who = who.clone();
                        self.phone_ask(Cmd::Open(who));
                    }
                    (p, _) => p.threads = None,
                }
            }
            Act::PhoneCheck => {
                if self.phone.is_some() && !self.st.phone.checking {
                    self.st.phone.checking = true;
                    self.phone_ask(Cmd::Check);
                }
                self.dirty |= topic::VIEW;
            }
            _ => {}
        }
    }
}

/// What is in the way right now, the most important first.
pub fn trouble(st: &State) -> Option<Problem> {
    let p = &st.phone;
    if st.net.bluetooth == Some(false) {
        return Some(Problem::Bluetooth);
    }
    if p.tab == PhoneTab::Calls && st.cfg.phone.dial && !p.may_call {
        return Some(Problem::Privacy);
    }
    p.health.problem.or_else(|| (p.book.read > 0 && p.book.people.is_empty() && !p.reading).then_some(Problem::Contacts))
}
