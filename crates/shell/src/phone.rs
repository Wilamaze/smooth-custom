//! The iPhone: what Smooth knows of it, and what it asks Phone Link to do. Nothing of this is ever written to disk.
use crate::app::{App, Tick};
use crate::jobs::Msg;
use crate::acts::At;
use crate::state::*;
use crate::views::{phone as panel, topic};
use smooth_core::phone::{self, Said, Thread};
use smooth_platform as os;
use smooth_platform::notify::Note;
use smooth_platform::phone::{Cmd, Event, Outcome};
use std::sync::mpsc::Sender;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PhoneTab {
    #[default]
    Notes,
    Chats,
    Dial,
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
        // The same phone can be there twice. The one that is connected counts.
        self.net.devices.iter().filter(like).max_by_key(|d| (d.connected, d.battery.is_some()))
    }
    pub fn phone_notes(&self) -> impl Iterator<Item = &Note> {
        self.notes.iter().filter(|n| phone::is(&n.aumid))
    }
}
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
            self.phone = None;
            self.st.phone = Phone::default();
            self.cancel(Tick::Phone);
            return;
        }
        if self.phone.is_some() || self.run.hands_off || self.run.trial {
            return;
        }
        let tx = os::phone::start(self.link.post(|e| Msg::Phone(News::Engine(e))));
        let _ = tx.send(Cmd::Look);
        self.phone = Some(tx);
        self.after(Tick::Phone, 0);
        let link = self.link.clone();
        os::util::thread("photos", move || link.send(Msg::Phone(News::Photos(photos()))));
    }
    fn phone_ask(&self, c: Cmd) {
        if let Some(p) = &self.phone {
            let _: Result<(), _> = Sender::send(p, c);
        }
    }
    /// Now and then: whether it is connected, and how full its battery is.
    pub fn phone_look(&mut self) {
        if self.phone.is_some() {
            let _ = self.to.net.send(os::net::Cmd::Devices);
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
            News::Engine(Event::Threads(t)) => p.threads = Some(t),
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
    fn phone_clear(&mut self) {
        if self.st.field == Some(Field::PhoneReply) {
            self.set_field(None);
        }
        self.st.drafts.remove(&Field::PhoneReply);
    }
    /// The panel has been opened.
    pub fn phone_opened(&mut self) {
        self.later(Tick::Phone, 0);
        self.phone_ask(Cmd::Look);
        if self.st.phone.tab == PhoneTab::Chats {
            self.phone_ask(Cmd::Threads);
        }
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
                (p.tab, p.chat, p.answer, p.sending) = (t, None, None, None);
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
                        self.phone_ask(Cmd::Send(who, text));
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
                p.sending = None;
                p.chat = who.clone().map(|w| (w, None));
                self.phone_ask(who.map_or(Cmd::Threads, Cmd::Open));
            }
            Act::PhoneKey(k) => {
                let t = self.st.drafts.entry(Field::PhoneNumber).or_default();
                match k {
                    '\u{8}' => t.delete(smooth_core::edit::Move::Left),
                    k => t.insert(&k.to_string()),
                }
                self.dirty |= topic::EDIT;
            }
            Act::PhoneCall => match phone::number(self.st.draft(Field::PhoneNumber)) {
                Some(n) => {
                    // Its window has to be where somebody can hang up.
                    if self.st.phone.state.parked != 0 {
                        self.phone_ask(Cmd::Show);
                    }
                    self.act(Act::Url(format!("tel:{n}")), at);
                }
                None => self.say("Enter a phone number", "Use digits, spaces, and an optional + at the start."),
            },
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
                self.phone_opened();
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
