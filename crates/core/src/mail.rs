//! Talking to a mail server: IMAP to read and SMTP to answer. Whoever calls this brings the connection, which is
//! encrypted, and everything that arrives through it is taken with care.
use crate::date::Date;
use crate::mime::{self, base64, Content};
use std::time::Duration;

pub const IMAP: (&str, u16) = ("imap.gmail.com", 993);
pub const SMTP: (&str, u16) = ("smtp.gmail.com", 465);
/// How many are listed at first, and how many more each time somebody wants to see older ones.
pub const LISTED: usize = 40;
/// The most that are kept in memory.
pub const UTMOST: usize = 400;
/// Marks the number of a message that was found in all mail. There the numbers are others than in the inbox, and none of
/// them is that large.
pub const FOUND: u32 = 1 << 31;
/// How much of each is fetched for the list, and of the one that is read.
const START: usize = 12 << 10;
const WHOLE: usize = 3 << 20;
/// More than that in one answer is not taken.
const MOST: usize = 24 << 20;
const PATIENCE: Duration = Duration::from_secs(30);

#[derive(Clone, Debug, PartialEq)]
pub enum Fail {
    /// The connection does not work, for now.
    Gone(String),
    /// Address and password do not fit. Trying again would not help, and might lock the account.
    Refused(String),
    /// The server does not want to.
    Said(String),
    /// Nothing came in time.
    Quiet,
    /// It was sent, but there was no answer to say so.
    Unsure,
}
pub type Res<T> = Result<T, Fail>;

/// An encrypted connection.
pub trait Wire {
    /// `Fail::Quiet` when nothing came for so long; what comes later is not lost.
    fn read(&mut self, buf: &mut Vec<u8>, wait: Duration) -> Res<()>;
    fn write(&mut self, b: &[u8]) -> Res<()>;
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Person {
    pub name: String,
    pub address: String,
}
impl Person {
    /// The first of those in a header.
    fn of(h: &[u8]) -> Person {
        // Commas and brackets may be in a name, too.
        let (mut quoted, mut end) = (false, h.len());
        for (i, c) in h.iter().enumerate() {
            match c {
                b'"' if i == 0 || h[i - 1] != b'\\' => quoted ^= true,
                b',' if !quoted => {
                    end = i;
                    break;
                }
                _ => {}
            }
        }
        let h = &h[..end];
        let open = h.iter().rposition(|c| *c == b'<');
        let (name, address) = match open {
            Some(i) => (&h[..i], h[i + 1..].split(|c| *c == b'>').next().unwrap_or(&[])),
            None => (&h[..0], h),
        };
        let name = mime::words(name.trim_ascii()).replace("\\\"", "\"");
        let address: String = String::from_utf8_lossy(address).chars().filter(|c| !c.is_whitespace() && !c.is_control()).collect();
        Person { name: name.trim_matches('"').trim().to_string(), address }
    }
    pub fn shown(&self) -> &str {
        if self.name.is_empty() { &self.address } else { &self.name }
    }
}

/// One in the list.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Brief {
    pub uid: u32,
    /// Its conversation, for the browser.
    pub thread: u64,
    pub seen: bool,
    /// It has a star.
    pub star: bool,
    pub from: Person,
    /// Where an answer goes.
    pub answer: Person,
    pub subject: String,
    /// Seconds since 1970, in UTC.
    pub date: i64,
    pub preview: String,
    pub id: String,
    pub refs: String,
    /// A code to sign in with, if that is what it brings.
    pub code: Option<String>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Inbox {
    /// Changes when the numbers mean something else.
    pub valid: u32,
    /// The newest first.
    pub list: Vec<Brief>,
    pub unread: usize,
    /// There are older ones that are not listed.
    pub more: bool,
}

/// A part of an answer of the server.
#[derive(Clone, Debug, PartialEq)]
enum Val {
    Word(Vec<u8>),
    Text(Vec<u8>),
    List(Vec<Val>),
}
impl Val {
    fn bytes(&self) -> &[u8] {
        match self {
            Val::Word(b) | Val::Text(b) => b,
            Val::List(_) => &[],
        }
    }
    fn is(&self, s: &str) -> bool {
        self.bytes().eq_ignore_ascii_case(s.as_bytes())
    }
    fn number(&self) -> Option<u64> {
        std::str::from_utf8(self.bytes()).ok()?.parse().ok()
    }
}
fn values(b: &[u8], at: &mut usize, deep: usize) -> Vec<Val> {
    let mut out = vec![];
    while let Some(c) = b.get(*at) {
        match c {
            b' ' | b'\r' | b'\n' => *at += 1,
            b')' => {
                *at += 1;
                // One too many at the top is nothing.
                if deep > 0 {
                    break;
                }
            }
            b'(' => {
                *at += 1;
                if deep > 30 {
                    *at = b.len();
                    break;
                }
                out.push(Val::List(values(b, at, deep + 1)));
            }
            b'"' => {
                *at += 1;
                let mut s = vec![];
                while let Some(c) = b.get(*at) {
                    *at += 1;
                    match c {
                        b'"' => break,
                        b'\\' => {
                            s.extend(b.get(*at));
                            *at += 1;
                        }
                        c => s.push(*c),
                    }
                }
                out.push(Val::Text(s));
            }
            b'{' => {
                let end = b[*at..].iter().position(|c| *c == b'\n').map_or(b.len(), |n| *at + n + 1);
                let n = literal(&b[*at..end]).unwrap_or(0);
                let to = end.saturating_add(n).min(b.len());
                out.push(Val::Text(b[end..to].to_vec()));
                *at = to;
            }
            _ => {
                let (from, mut inside) = (*at, 0);
                while let Some(c) = b.get(*at) {
                    match c {
                        b'[' => inside += 1,
                        b']' => inside -= 1,
                        b' ' | b'(' | b')' | b'\r' | b'\n' if inside <= 0 => break,
                        _ => {}
                    }
                    *at += 1;
                }
                out.push(Val::Word(b[from..*at].to_vec()));
            }
        }
    }
    out
}
/// How many bytes follow a line that ends with `{123}`.
fn literal(l: &[u8]) -> Option<usize> {
    let l = l.trim_ascii_end().strip_suffix(b"}")?;
    let from = l.iter().rposition(|c| *c == b'{')?;
    std::str::from_utf8(&l[from + 1..]).ok()?.parse().ok()
}
/// Safe to send in quotes.
fn quoted(s: &str) -> String {
    format!("\"{}\"", s.chars().filter(|c| !c.is_control()).collect::<String>().replace('\\', "\\\\").replace('"', "\\\""))
}
fn said(b: &[u8]) -> String {
    let s = String::from_utf8_lossy(b);
    let s = s.trim();
    // Without the part for programs.
    let s = if s.starts_with('[') { s.split_once(']').map_or(s, |x| x.1).trim() } else { s };
    s.trim_end_matches("(Failure)").trim().chars().take(160).collect()
}

/// Lines and blocks of bytes, whichever way they arrive.
struct Lines<W> {
    w: W,
    got: Vec<u8>,
    at: usize,
}
impl<W: Wire> Lines<W> {
    fn more(&mut self, wait: Duration) -> Res<()> {
        if self.at > 0 {
            self.got.drain(..self.at);
            self.at = 0;
        }
        if self.got.len() > MOST {
            return Err(Fail::Gone("The answer is too long".into()));
        }
        self.w.read(&mut self.got, wait)
    }
    /// With its end. Without one in time nothing is taken away.
    fn line(&mut self, wait: Duration) -> Res<Vec<u8>> {
        let mut from = 0;
        loop {
            if let Some(n) = self.got[self.at + from..].iter().position(|c| *c == b'\n') {
                let end = self.at + from + n + 1;
                let l = self.got[self.at..end].to_vec();
                self.at = end;
                return Ok(l);
            }
            from = self.got.len() - self.at;
            self.more(wait)?;
        }
    }
    fn bytes(&mut self, n: usize) -> Res<Vec<u8>> {
        if n > MOST {
            return Err(Fail::Gone("The answer is too long".into()));
        }
        while self.got.len() - self.at < n {
            self.more(PATIENCE)?;
        }
        let b = self.got[self.at..self.at + n].to_vec();
        self.at += n;
        Ok(b)
    }
}
/// While something is on its way, silence means that the connection is dead.
fn alive<T>(r: Res<T>) -> Res<T> {
    r.map_err(|f| if f == Fail::Quiet { Fail::Gone("The server does not answer".into()) } else { f })
}

pub struct Imap<W> {
    l: Lines<W>,
    n: u32,
    /// The folders for what is archived and what is deleted. Their names are in the language of the account.
    places: [Option<Vec<u8>>; 2],
    valid: u32,
    /// The number the next message gets.
    pub next: u32,
    /// All mail is open instead of the inbox.
    all: bool,
}
impl<W: Wire> Imap<W> {
    pub fn open(w: W, user: &str, password: &str) -> Res<Imap<W>> {
        let mut c = Imap { l: Lines { w, got: vec![], at: 0 }, n: 0, places: [None, None], valid: 0, next: 0, all: false };
        let hello = alive(c.l.line(PATIENCE))?;
        if !hello.starts_with(b"* OK") {
            return Err(Fail::Gone(said(hello.get(2..).unwrap_or(&[]))));
        }
        c.ask(&format!("LOGIN {} {}", quoted(user), quoted(password))).map_err(|f| match f {
            Fail::Said(s) if refused(&s) => Fail::Refused(strip(&s)),
            Fail::Said(s) => Fail::Gone(strip(&s)),
            f => f,
        })?;
        Ok(c)
    }
    /// One answer, with all the bytes that belong to it.
    fn answer(&mut self, wait: Duration) -> Res<Vec<u8>> {
        let mut b = self.l.line(wait)?;
        while let Some(n) = literal(&b) {
            if b.len() + n > MOST {
                return Err(Fail::Gone("The answer is too long".into()));
            }
            b.extend(alive(self.l.bytes(n))?);
            b.extend(alive(self.l.line(PATIENCE))?);
        }
        Ok(b)
    }
    /// What the server says until it is done.
    fn ask(&mut self, what: &str) -> Res<Vec<Vec<u8>>> {
        self.n += 1;
        let tag = format!("a{}", self.n);
        self.l.w.write(format!("{tag} {what}\r\n").as_bytes())?;
        self.until(&tag)
    }
    fn until(&mut self, tag: &str) -> Res<Vec<Vec<u8>>> {
        let (mut out, mut size) = (vec![], 0);
        loop {
            let b = alive(self.answer(PATIENCE))?;
            if let Some(r) = b.strip_prefix(tag.as_bytes()).and_then(|r| r.strip_prefix(b" ")) {
                return match r.get(..2) {
                    Some(b"OK") => Ok(out),
                    // With the part for programs, which says why.
                    _ => Err(Fail::Said(String::from_utf8_lossy(r.get(2..).unwrap_or(&[])).trim().to_string())),
                };
            }
            if b.starts_with(b"* BYE") {
                return Err(Fail::Gone(said(&b[5..])));
            }
            size += b.len();
            if size > MOST {
                return Err(Fail::Gone("The answer is too long".into()));
            }
            out.push(b);
        }
    }
    pub fn select(&mut self) -> Res<u32> {
        let r = self.ask("SELECT INBOX").map_err(plainly)?;
        let of = |name: &str| {
            r.iter().find_map(|b| {
                let s = String::from_utf8_lossy(b).to_ascii_uppercase();
                s.split_once(name)?.1.split(']').next()?.trim().parse::<u32>().ok()
            })
        };
        self.valid = of("[UIDVALIDITY ").unwrap_or(0);
        self.next = of("[UIDNEXT ").unwrap_or(0);
        self.all = false;
        Ok(self.valid)
    }
    /// Go to where this message is, and what it is called there.
    fn go(&mut self, uid: u32) -> Res<u32> {
        let all = uid & FOUND != 0;
        if all != self.all {
            if all {
                self.places()?;
                let Some(to) = self.places[0].clone() else { return Err(Fail::Said("Gmail hides All Mail from other apps".into())) };
                self.ask(&format!("SELECT {}", quoted(&String::from_utf8_lossy(&to)))).map_err(plainly)?;
                self.all = true;
            } else {
                self.select()?;
            }
        }
        Ok(uid & !FOUND)
    }
    /// The newest of all mail that fit these words, which may be anything one can type into the search of Gmail.
    pub fn find(&mut self, words: &str, most: usize) -> Res<Vec<Brief>> {
        self.go(FOUND)?;
        let words: String = words.chars().map(|c| if c.is_control() { ' ' } else { c }).take(200).collect();
        // Letters outside of English have to be sent as bytes that are counted before.
        self.n += 1;
        let tag = format!("a{}", self.n);
        self.l.w.write(format!("{tag} UID SEARCH CHARSET UTF-8 X-GM-RAW {{{}}}\r\n", words.len()).as_bytes())?;
        let r = alive(self.answer(PATIENCE))?;
        if !r.starts_with(b"+") {
            return Err(Fail::Said(said(r.strip_prefix(tag.as_bytes()).unwrap_or(&r).trim_ascii_start().get(2..).unwrap_or(&[]))));
        }
        self.l.w.write(format!("{words}\r\n").as_bytes())?;
        let mut v = numbers(&self.until(&tag).map_err(plainly)?);
        v.sort_unstable();
        let want: Vec<u32> = v.into_iter().rev().take(most).collect();
        let unread = self.search("UNSEEN")?;
        let stars = self.search("FLAGGED")?;
        let mut out = self.briefs(&want)?;
        out.sort_by_key(|b| std::cmp::Reverse((b.date, b.uid)));
        for b in &mut out {
            b.seen = unread.binary_search(&b.uid).is_err();
            b.star = stars.binary_search(&b.uid).is_ok();
            b.uid |= FOUND;
            b.code = None;
        }
        Ok(out)
    }
    /// What came into the inbox after that number, whichever way Gmail sorts it.
    pub fn since(&mut self, last: u32) -> Res<Vec<Brief>> {
        // With a star the last one is always in it, new or not.
        let v: Vec<u32> = self.search(&format!("UID {}:*", last.saturating_add(1)))?.into_iter().filter(|u| *u > last).collect();
        self.briefs(&v[v.len().saturating_sub(10)..])
    }
    fn briefs(&mut self, uids: &[u32]) -> Res<Vec<Brief>> {
        let fields = "FROM REPLY-TO SUBJECT MESSAGE-ID REFERENCES IN-REPLY-TO CONTENT-TYPE CONTENT-TRANSFER-ENCODING CONTENT-DISPOSITION";
        let mut out = vec![];
        for part in uids.chunks(10) {
            let r = self.fetch(part, &format!("UID X-GM-THRID INTERNALDATE BODY.PEEK[HEADER.FIELDS ({fields})] BODY.PEEK[TEXT]<0.{START}>"))?;
            out.extend(r.iter().filter_map(|f| brief(f)));
        }
        Ok(out)
    }
    fn search(&mut self, what: &str) -> Res<Vec<u32>> {
        let r = self.ask(&format!("UID SEARCH {what}")).map_err(plainly)?;
        let mut v = numbers(&r);
        v.sort_unstable();
        Ok(v)
    }
    /// What each answer to `FETCH` says, by the names of its parts.
    fn fetch(&mut self, uids: &[u32], what: &str) -> Res<Vec<Vec<(String, Val)>>> {
        if uids.is_empty() {
            return Ok(vec![]);
        }
        let set = uids.iter().map(u32::to_string).collect::<Vec<_>>().join(",");
        let r = self.ask(&format!("UID FETCH {set} ({what})")).map_err(plainly)?;
        Ok(r.iter().filter_map(|b| fetched(b)).collect())
    }
    /// The newest of the inbox. What is known already is only asked for whether it was read. `primary`: without
    /// promotions and the like, which Gmail sorts out.
    pub fn list(&mut self, known: &[Brief], primary: bool, most: usize) -> Res<Inbox> {
        self.go(0)?;
        let sort = if primary { " X-GM-RAW \"category:primary\"" } else { "" };
        let all = self.search(&format!("ALL{sort}"))?;
        let unread = self.search(&format!("UNSEEN{sort}"))?;
        let stars = self.search(&format!("FLAGGED{sort}"))?;
        let want: Vec<u32> = all.iter().rev().take(most).copied().collect();
        let fresh: Vec<u32> = want.iter().filter(|u| !known.iter().any(|k| k.uid == **u)).copied().collect();
        let new = self.briefs(&fresh)?;
        let mut list = vec![];
        for u in want {
            // One that came or went in between is there the next time.
            if let Some(b) = new.iter().chain(known).find(|b| b.uid == u) {
                list.push(Brief { seen: unread.binary_search(&u).is_err(), star: stars.binary_search(&u).is_ok(), ..b.clone() });
            }
        }
        Ok(Inbox { valid: self.valid, more: all.len() > most, list, unread: unread.len() })
    }
    /// All of one.
    pub fn read(&mut self, uid: u32) -> Res<Content> {
        let uid = self.go(uid)?;
        let r = self.fetch(&[uid], &format!("UID BODY.PEEK[]<0.{WHOLE}>"))?;
        let b = r.iter().filter(|f| part(f, "UID").and_then(Val::number) == Some(uid as u64)).find_map(|f| f.iter().find(|x| x.0.starts_with("BODY[")));
        let Some((_, b)) = b else { return Err(Fail::Said("This message is no longer in your inbox".into())) };
        let (h, rest) = mime::headers(b.bytes());
        Ok(mime::content(&h, rest))
    }
    pub fn seen(&mut self, uid: u32, on: bool) -> Res<()> {
        let uid = self.go(uid)?;
        self.ask(&format!("UID STORE {uid} {}FLAGS.SILENT (\\Seen)", if on { '+' } else { '-' })).map_err(plainly).map(drop)
    }
    pub fn star(&mut self, uid: u32, on: bool) -> Res<()> {
        let uid = self.go(uid)?;
        self.ask(&format!("UID STORE {uid} {}FLAGS.SILENT (\\Flagged)", if on { '+' } else { '-' })).map_err(plainly).map(drop)
    }
    /// Several of the inbox at once.
    pub fn all_seen(&mut self, uids: &[u32]) -> Res<()> {
        self.go(0)?;
        for some in uids.chunks(100) {
            let some = some.iter().map(|u| u.to_string()).collect::<Vec<_>>().join(",");
            self.ask(&format!("UID STORE {some} +FLAGS.SILENT (\\Seen)")).map_err(plainly)?;
        }
        Ok(())
    }
    fn places(&mut self) -> Res<()> {
        if self.places.iter().any(Option::is_some) {
            return Ok(());
        }
        let r = self.ask("LIST \"\" \"*\"").map_err(plainly)?;
        for b in &r {
            let v = values(b, &mut 0, 0);
            // * LIST (\HasNoChildren \Trash) "/" "[Gmail]/Trash"
            let (Some(Val::List(about)), Some(name)) = (v.get(2), v.get(4)) else { continue };
            for (i, sign) in ["\\All", "\\Trash"].into_iter().enumerate() {
                if about.iter().any(|a| a.is(sign)) {
                    self.places[i] = Some(name.bytes().to_vec());
                }
            }
        }
        Ok(())
    }
    /// Out of the inbox: to all the others, or to the bin, from where it can be brought back for 30 days.
    pub fn away(&mut self, uid: u32, bin: bool) -> Res<()> {
        self.places()?;
        let found = uid & FOUND != 0;
        let uid = self.go(uid)?;
        if found && !bin {
            // It is among all mail already. Only the inbox lets go of it.
            return self.ask(&format!("UID STORE {uid} -X-GM-LABELS.SILENT (\\Inbox)")).map_err(plainly).map(drop);
        }
        let Some(to) = self.places[bin as usize].clone() else { return Err(Fail::Said("Gmail hides this folder from other apps".into())) };
        let to = quoted(&String::from_utf8_lossy(&to));
        self.ask(&format!("UID MOVE {uid} {to}")).map_err(plainly).map(drop)
    }
    /// Wait until something in the inbox changes, and not longer than `most`. True if something has.
    pub fn wait(&mut self, most: Duration) -> Res<bool> {
        self.n += 1;
        let tag = format!("a{}", self.n);
        self.l.w.write(format!("{tag} IDLE\r\n").as_bytes())?;
        let mut changed = false;
        loop {
            let b = alive(self.answer(PATIENCE))?;
            if b.starts_with(b"+") {
                break;
            }
            changed |= tells(&b);
            if b.starts_with(tag.as_bytes()) {
                return Err(Fail::Gone("The server does not say when there is mail".into()));
            }
        }
        while !changed {
            match self.answer(most) {
                Ok(b) if b.starts_with(b"* BYE") => return Err(Fail::Gone(said(&b[5..]))),
                Ok(b) => changed |= tells(&b),
                Err(Fail::Quiet) => break,
                Err(f) => return Err(f),
            }
        }
        self.l.w.write(b"DONE\r\n")?;
        let rest = self.until(&tag)?;
        Ok(changed || rest.iter().any(|b| tells(b)))
    }
    pub fn bye(&mut self) {
        let _ = self.l.w.write(b"z LOGOUT\r\n");
    }
}
fn numbers(r: &[Vec<u8>]) -> Vec<u32> {
    r.iter().filter_map(|b| b.strip_prefix(b"* SEARCH")).flat_map(|b| values(b, &mut 0, 0)).filter_map(|v| v.number()?.try_into().ok()).collect()
}
/// An answer that says that the list is not what it was.
fn tells(b: &[u8]) -> bool {
    let v = values(b, &mut 0, 0);
    v.first().is_some_and(|v| v.is("*")) && v.get(2).is_some_and(|k| ["EXISTS", "EXPUNGE", "FETCH"].iter().any(|w| k.is(w)))
}
fn refused(s: &str) -> bool {
    let s = s.to_ascii_lowercase();
    ["authenticationfailed", "invalid credentials", "application-specific password", "web browser", "username and password"].iter().any(|w| s.contains(w))
}
fn strip(s: &str) -> String {
    said(s.as_bytes())
}
fn plainly(f: Fail) -> Fail {
    match f {
        Fail::Said(s) => Fail::Said(strip(&s)),
        f => f,
    }
}
fn fetched(b: &[u8]) -> Option<Vec<(String, Val)>> {
    let mut v = values(b, &mut 0, 0).into_iter();
    if !v.next()?.is("*") {
        return None;
    }
    v.next()?.number()?;
    if !v.next()?.is("FETCH") {
        return None;
    }
    let Val::List(l) = v.next()? else { return None };
    let mut out = vec![];
    let mut l = l.into_iter();
    while let (Some(k), Some(v)) = (l.next(), l.next()) {
        out.push((String::from_utf8_lossy(k.bytes()).to_ascii_uppercase(), v));
    }
    Some(out)
}
fn part<'a>(f: &'a [(String, Val)], name: &str) -> Option<&'a Val> {
    f.iter().find(|x| x.0 == name).map(|x| &x.1)
}
fn brief(f: &[(String, Val)]) -> Option<Brief> {
    let uid = part(f, "UID")?.number()?.try_into().ok()?;
    let head = f.iter().find(|x| x.0.starts_with("BODY[HEADER"))?;
    let text = f.iter().find(|x| x.0.starts_with("BODY[TEXT"));
    let (h, _) = mime::headers(head.1.bytes());
    let get = |n: &str| mime::header(&h, n);
    let ids = |n: &str| String::from_utf8_lossy(get(n)).split_whitespace().filter(|w| w.starts_with('<') && w.ends_with('>') && w.len() < 400).collect::<Vec<_>>().join(" ");
    let from = Person::of(get("from"));
    let to = Person::of(get("reply-to"));
    let c = mime::content(&h, text.map_or(&[], |t| t.1.bytes()));
    let id = ids("message-id");
    let old = Some(ids("references")).filter(|r| !r.is_empty()).unwrap_or_else(|| ids("in-reply-to"));
    let subject = mime::words(get("subject"));
    Some(Brief {
        uid,
        code: crate::codes::mail(&subject, &c.blocks.iter().map(|b| b.text.as_str()).collect::<Vec<_>>()),
        thread: part(f, "X-GM-THRID").and_then(Val::number).unwrap_or(0),
        seen: false,
        star: false,
        answer: if to.address.contains('@') { to } else { from.clone() },
        from,
        subject,
        date: part(f, "INTERNALDATE").and_then(|d| when(&String::from_utf8_lossy(d.bytes()))).unwrap_or(0),
        preview: mime::preview(&c),
        refs: [old, id.clone()].join(" ").trim().to_string(),
        id,
    })
}
/// `30-Dec-2026 23:13:00 -0500`
fn when(s: &str) -> Option<i64> {
    let mut p = s.split_whitespace();
    let mut d = p.next()?.split('-');
    let day: u8 = d.next()?.parse().ok()?;
    let month = MONTHS.iter().position(|m| Some(*m) == d.clone().next())? as u8 + 1;
    let year: i32 = d.nth(1)?.parse().ok()?;
    let t: Vec<i64> = p.next()?.split(':').filter_map(|x| x.parse().ok()).collect();
    let zone = p.next()?;
    let z: i64 = zone.trim_start_matches(['+', '-']).parse().ok()?;
    let z = (z / 100 * 60 + z % 100) * 60 * if zone.starts_with('-') { -1 } else { 1 };
    if !(1..=31).contains(&day) || !(1970..3000).contains(&year) {
        return None;
    }
    Some(Date::new(year, month, day).at(0) + t.first()? * 3600 + t.get(1)? * 60 + t.get(2).unwrap_or(&0) - z)
}
const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
/// `Wed, 30 Dec 2026 23:13:00 -0500`. `now` is in UTC and `zone` in minutes.
fn stamp(now: i64, zone: i64) -> String {
    let t = now + zone * 60;
    let d = Date::of(t);
    let s = t.rem_euclid(86400);
    let (_, m, day) = {
        let k = d.key();
        let mut p = k.split('-');
        (p.next().map(str::to_string), p.next().and_then(|m| m.parse::<usize>().ok()).unwrap_or(1), p.next().and_then(|m| m.parse::<u8>().ok()).unwrap_or(1))
    };
    let week = ["Thu", "Fri", "Sat", "Sun", "Mon", "Tue", "Wed"][t.div_euclid(86400).rem_euclid(7) as usize];
    let year = d.key().split('-').next().unwrap_or("1970").to_string();
    format!("{week}, {day} {} {year} {:02}:{:02}:{:02} {}{:02}{:02}", MONTHS[(m - 1).min(11)], s / 3600, s / 60 % 60, s % 60, if zone < 0 { '-' } else { '+' }, zone.abs() / 60, zone.abs() % 60)
}

/// An answer to a message.
pub struct Answer<'a> {
    pub from: &'a str,
    pub to: &'a Brief,
    pub text: &'a str,
    /// What the message said, to go below it.
    pub said: &'a Content,
    /// Seconds since 1970 in UTC, and the minutes that the clock here is ahead of that.
    pub now: i64,
    pub zone: i64,
    /// Different every time.
    pub token: &'a str,
}
/// In a header: one line, and only letters every server knows.
fn worded(s: &str) -> String {
    let s: String = s.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    if s.is_ascii() && s.len() < 900 && !s.contains("=?") {
        return s;
    }
    let mut out: Vec<String> = vec![];
    let mut now = String::new();
    for c in s.chars() {
        if now.len() + c.len_utf8() > 42 {
            out.push(std::mem::take(&mut now));
        }
        now.push(c);
    }
    out.push(now);
    out.iter().map(|w| format!("=?UTF-8?B?{}?=", base64(w.as_bytes()))).collect::<Vec<_>>().join("\r\n ")
}
fn subject(s: &str) -> String {
    if s.get(..3).is_some_and(|p| p.eq_ignore_ascii_case("re:")) { s.into() } else { format!("Re: {s}") }
}
impl Answer<'_> {
    fn message(&self) -> Vec<u8> {
        let b = self.to;
        let mut t = self.text.replace("\r\n", "\n").trim_end().to_string();
        let d = Date::of(b.date + self.zone * 60).key();
        t.push_str(&format!("\n\nOn {d}, {} wrote:\n", b.from.shown()));
        for l in self.said.blocks.iter().flat_map(|x| x.text.lines().chain([""])) {
            t.push_str(if l.is_empty() { ">\n" } else { "> " });
            if !l.is_empty() {
                t.push_str(l);
                t.push('\n');
            }
        }
        let host = self.from.rsplit('@').next().unwrap_or("localhost");
        let mut h = format!(
            "From: <{}>\r\nTo: <{}>\r\nSubject: {}\r\nDate: {}\r\nMessage-ID: <{}@{host}>\r\n",
            self.from,
            b.answer.address,
            worded(&subject(&b.subject)),
            stamp(self.now, self.zone),
            self.token
        );
        if !b.id.is_empty() {
            h.push_str(&format!("In-Reply-To: {}\r\n", b.id));
            // Long threads have long lines, which may be broken between two of them.
            let refs: Vec<&str> = b.refs.split(' ').collect();
            h.push_str(&format!("References: {}\r\n", refs[refs.len().saturating_sub(20)..].join("\r\n ")));
        }
        h.push_str("MIME-Version: 1.0\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Transfer-Encoding: base64\r\n\r\n");
        let mut out = h.into_bytes();
        for l in base64(t.replace('\n', "\r\n").as_bytes()).as_bytes().chunks(76) {
            out.extend(l);
            out.extend(b"\r\n");
        }
        out
    }
}
/// An address that cannot be mistaken for something else that the server is told.
pub fn sound(a: &str) -> bool {
    a.split('@').count() == 2 && a.len() < 255 && a.is_ascii() && !a.starts_with('@') && a.rsplit('@').next().is_some_and(|h| h.contains('.') && !h.starts_with('.') && !h.ends_with('.')) && a.chars().all(|c| c.is_ascii_alphanumeric() || "@.!#$%&'*+/=?^_`{|}~-".contains(c))
}

/// Send it, once. Only when the server has said that it has it, this is `Ok`.
pub fn send(w: impl Wire, password: &str, a: &Answer) -> Res<()> {
    if !sound(a.from) || !sound(&a.to.answer.address) {
        return Err(Fail::Said("The address of the sender can't be used".into()));
    }
    let mut l = Lines { w, got: vec![], at: 0 };
    fn hear<W: Wire>(l: &mut Lines<W>, want: u8) -> Res<()> {
        let mut words = String::new();
        loop {
            let b = alive(l.line(Duration::from_secs(60)))?;
            words.push_str(String::from_utf8_lossy(b.get(4..).unwrap_or(&[])).trim());
            words.push(' ');
            if b.get(3) != Some(&b'-') {
                let code = String::from_utf8_lossy(b.get(..3).unwrap_or(&[])).to_string();
                return match b.first() {
                    Some(c) if *c == want => Ok(()),
                    _ if ["534", "535"].contains(&code.as_str()) => Err(Fail::Refused(words.trim().chars().take(160).collect())),
                    _ => Err(Fail::Said(words.trim().chars().take(160).collect())),
                };
            }
        }
    }
    hear(&mut l, b'2')?;
    let plain = base64(format!("\0{}\0{password}", a.from).as_bytes());
    for (line, want) in [("EHLO smooth.local".to_string(), b'2'), (format!("AUTH PLAIN {plain}"), b'2'), (format!("MAIL FROM:<{}>", a.from), b'2'), (format!("RCPT TO:<{}>", a.to.answer.address), b'2'), ("DATA".into(), b'3')] {
        l.w.write(format!("{line}\r\n").as_bytes())?;
        hear(&mut l, want)?;
    }
    // None of its lines begins with a dot: they are headers and base64.
    let mut m = a.message();
    m.extend(b".\r\n");
    l.w.write(&m).map_err(|_| Fail::Unsure)?;
    hear(&mut l, b'2').map_err(|f| if matches!(f, Fail::Gone(_)) { Fail::Unsure } else { f })?;
    let _ = l.w.write(b"QUIT\r\n");
    Ok(())
}

/// Where the browser shows it.
pub fn page(address: &str, b: &Brief) -> String {
    let who = crate::search::encode(address);
    if b.thread == 0 { format!("https://mail.google.com/mail/?authuser={who}") } else { format!("https://mail.google.com/mail/?authuser={who}#inbox/{:x}", b.thread) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    /// A server that answers what it is told to, a few bytes at a time.
    #[derive(Clone, Default)]
    struct Fake(Rc<RefCell<Inner>>);
    #[derive(Default)]
    struct Inner {
        out: Vec<u8>,
        heard: Vec<u8>,
        /// To what begins like that it says that; `%` is the number of the question.
        rules: Vec<(&'static str, String)>,
        dead: bool,
    }
    impl Fake {
        fn new(hello: &str, rules: &[(&'static str, &str)]) -> Fake {
            Fake(Rc::new(RefCell::new(Inner { out: hello.as_bytes().to_vec(), rules: rules.iter().map(|r| (r.0, r.1.to_string())).collect(), ..Default::default() })))
        }
        fn heard(&self) -> String {
            String::from_utf8_lossy(&self.0.borrow().heard).into_owned()
        }
    }
    impl Wire for Fake {
        fn read(&mut self, buf: &mut Vec<u8>, _: Duration) -> Res<()> {
            let i = &mut *self.0.borrow_mut();
            if i.dead {
                return Err(Fail::Gone("cut".into()));
            }
            if i.out.is_empty() {
                return Err(Fail::Quiet);
            }
            let n = i.out.len().min(7);
            buf.extend(i.out.drain(..n));
            Ok(())
        }
        fn write(&mut self, b: &[u8]) -> Res<()> {
            let i = &mut *self.0.borrow_mut();
            i.heard.extend(b);
            let s = String::from_utf8_lossy(b).into_owned();
            let (tag, rest) = s.split_once(' ').unwrap_or(("", &s));
            let hit = i.rules.iter().find(|r| rest.starts_with(r.0) || s.starts_with(r.0)).map(|r| r.1.replace('%', tag));
            match hit {
                Some(a) if a == "dead" => i.dead = true,
                Some(a) => i.out.extend(a.replace('~', "\r\n").as_bytes()),
                None if s == "DONE\r\n" || s.contains("LOGOUT") || s == "QUIT\r\n" => {}
                None => panic!("nobody expected {s}"),
            }
            Ok(())
        }
    }
    const HEAD: &str = "From: \"Ann, B.\" <ann@example.org>\r\nSubject: =?utf-8?q?Caf=C3=A9?=\r\nMessage-ID: <1@x>\r\nReferences: <0@x>\r\nContent-Type: text/plain; charset=utf-8\r\n\r\n";
    fn mail(uid: u32, text: &str) -> String {
        format!("* 1 FETCH (UID {uid} X-GM-THRID 255 INTERNALDATE \"30-Dec-2026 23:13:00 -0500\" BODY[HEADER.FIELDS (FROM \"REPLY-TO\")] {{{}}}\r\n{HEAD} BODY[TEXT]<0> {{{}}}\r\n{text})\r\n", HEAD.len(), text.len())
    }

    #[test]
    fn lists_what_is_in_the_inbox() {
        let one = mail(9, "Hello (there) \"you\"\r\n* 3 EXISTS\r\na4 OK no\r\n");
        let f = Fake::new("* OK Gimap ready~".replace('~', "\r\n").as_str(), &[
            ("LOGIN", "* CAPABILITY IMAP4rev1~% OK done~"),
            ("SELECT", "* OK [UIDVALIDITY 77] UIDs valid.~* 3 EXISTS~% OK [READ-WRITE]~"),
            ("UID SEARCH ALL", "* SEARCH 3 7 9~% OK~"),
            ("UID SEARCH UNSEEN", "* SEARCH 9~% OK~"),
            ("UID SEARCH FLAGGED", "* SEARCH 3~% OK~"),
            ("UID FETCH", &format!("{one}% OK~")),
        ]);
        let mut c = Imap::open(f.clone(), "a\"b@x.org", "p\\w\r\nx").unwrap();
        assert!(f.heard().starts_with("a1 LOGIN \"a\\\"b@x.org\" \"p\\\\wx\"\r\n"), "{}", f.heard());
        assert_eq!(c.select(), Ok(77));
        let known = [Brief { uid: 7, subject: "Old".into(), ..Default::default() }, Brief { uid: 3, subject: "Older".into(), ..Default::default() }];
        let i = c.list(&known, true, LISTED).unwrap();
        assert!(!i.more && c.list(&i.list, true, 2).unwrap().more);
        assert!(f.heard().contains("UID SEARCH UNSEEN X-GM-RAW \"category:primary\"\r\n") && f.heard().contains("UID FETCH 9 ("));
        assert_eq!((i.valid, i.unread, i.list.iter().map(|b| (b.uid, b.seen)).collect::<Vec<_>>()), (77, 1, vec![(9, false), (7, true), (3, true)]));
        assert_eq!(i.list.iter().map(|b| b.star).collect::<Vec<_>>(), [false, false, true]);
        let b = &i.list[0];
        assert_eq!((b.from.name.as_str(), b.from.address.as_str(), b.subject.as_str(), b.thread), ("Ann, B.", "ann@example.org", "Café", 255));
        assert_eq!((b.date, b.preview.as_str()), (Date::new(2026, 12, 31).at(4 * 60 + 13), "Hello (there) \"you\" * 3 EXISTS a4 OK no"));
        assert_eq!(b.refs, "<0@x> <1@x>");
        assert_eq!(page("a+b@x.org", b), "https://mail.google.com/mail/?authuser=a%2Bb%40x.org#inbox/ff");
    }
    #[test]
    fn a_wrong_password_is_told_from_a_bad_line() {
        let open = |a: &str| Imap::open(Fake::new("* OK hi\r\n", &[("LOGIN", a)]), "a", "b").err().unwrap();
        assert_eq!(open("% NO [AUTHENTICATIONFAILED] Invalid credentials (Failure)~"), Fail::Refused("Invalid credentials".into()));
        assert!(matches!(open("% NO [ALERT] Application-specific password required: https://x (Failure)~"), Fail::Refused(_)));
        assert!(matches!(open("% NO [ALERT] Too many simultaneous connections. (Failure)~"), Fail::Gone(_)));
        assert!(matches!(open("dead"), Fail::Gone(_)));
        assert!(matches!(open(""), Fail::Gone(_)), "silence");
        assert!(matches!(Imap::open(Fake::new("* BYE later\r\n", &[]), "a", "b"), Err(Fail::Gone(_))));
    }
    fn opened(rules: &[(&'static str, &str)]) -> (Imap<Fake>, Fake) {
        let mut all = vec![("LOGIN", "% OK~")];
        all.extend(rules);
        let f = Fake::new("* OK hi\r\n", &all);
        (Imap::open(f.clone(), "a", "b").unwrap(), f)
    }
    #[test]
    fn archives_and_deletes_by_moving() {
        let folders = "* LIST (\\HasNoChildren) \"/\" \"INBOX\"~* LIST (\\All \\HasNoChildren) \"/\" \"[Gmail]/Wszystkie\"~* LIST (\\HasNoChildren \\Trash) \"/\" \"[Gmail]/Kosz\"~% OK~";
        let (mut c, f) = opened(&[("LIST", folders), ("UID MOVE", "* 1 EXPUNGE~% OK~"), ("UID STORE", "% OK~")]);
        c.away(5, false).unwrap();
        c.away(6, true).unwrap();
        c.seen(7, true).unwrap();
        c.seen(7, false).unwrap();
        c.star(8, true).unwrap();
        c.all_seen(&[8, 9]).unwrap();
        let h = f.heard();
        assert!(h.contains("UID MOVE 5 \"[Gmail]/Wszystkie\"\r\n") && h.contains("UID MOVE 6 \"[Gmail]/Kosz\"\r\n"), "{h}");
        assert!(h.contains("UID STORE 7 +FLAGS.SILENT (\\Seen)") && h.contains("UID STORE 7 -FLAGS.SILENT (\\Seen)"));
        assert!(h.contains("UID STORE 8 +FLAGS.SILENT (\\Flagged)") && h.contains("UID STORE 8,9 +FLAGS.SILENT (\\Seen)"));
        assert_eq!(h.matches("LIST").count(), 1);
        // Nothing is removed for good when there is nowhere to put it.
        let (mut c, f) = opened(&[("LIST", "% OK~")]);
        assert!(matches!(c.away(5, true), Err(Fail::Said(_))) && !f.heard().contains("MOVE"));
    }
    #[test]
    fn finds_in_all_mail() {
        let one = mail(4, "Found\r\n");
        let folders = "* LIST (\\All) \"/\" \"[Gmail]/All Mail\"~* LIST (\\Trash) \"/\" \"[Gmail]/Trash\"~% OK~";
        let (mut c, f) = opened(&[
            ("LIST", folders),
            ("SELECT INBOX", "* OK [UIDVALIDITY 7] x~* OK [UIDNEXT 12] x~% OK~"),
            ("SELECT \"", "% OK~"),
            ("UID SEARCH CHARSET", "+ go on~"),
            ("Grüße", "* SEARCH 2 4~a5 OK~"),
            ("UID SEARCH UNSEEN", "* SEARCH 4~% OK~"),
            ("UID SEARCH FLAGGED", "* SEARCH~% OK~"),
            ("UID SEARCH UID 11:*", "* SEARCH 9~% OK~"),
            ("UID FETCH 4", &format!("{one}% OK~")),
            ("UID STORE", "% OK~"),
            ("UID MOVE", "% OK~"),
        ]);
        c.select().unwrap();
        assert_eq!(c.next, 12);
        let v = c.find("Grüße an\r\nLOGOUT", 1).unwrap();
        assert_eq!(v.iter().map(|b| (b.uid, b.seen, b.preview.as_str())).collect::<Vec<_>>(), [(4 | FOUND, false, "Found")]);
        assert!(f.heard().contains("X-GM-RAW {18}\r\nGrüße an  LOGOUT\r\n"), "{}", f.heard());
        c.away(4 | FOUND, false).unwrap();
        c.away(4 | FOUND, true).unwrap();
        let h = f.heard();
        assert!(h.contains("UID STORE 4 -X-GM-LABELS.SILENT (\\Inbox)") && h.contains("UID MOVE 4 \"[Gmail]/Trash\""), "{h}");
        assert_eq!(h.matches("SELECT").count(), 2);
        // The last one is always named, also when it is old.
        assert_eq!(c.go(0), Ok(0));
        assert!(c.since(10).unwrap().is_empty());
    }
    #[test]
    fn waits_for_news() {
        let (mut c, f) = opened(&[("IDLE", "+ idling~* 4 EXISTS~"), ("DONE", "a2 OK~")]);
        assert_eq!(c.wait(PATIENCE), Ok(true));
        assert!(f.heard().ends_with("DONE\r\n"));
        let (mut c, _) = opened(&[("IDLE", "+ idling~* OK still here~"), ("DONE", "a2 OK~")]);
        assert_eq!(c.wait(PATIENCE), Ok(false));
        let (mut c, _) = opened(&[("IDLE", "+ idling~"), ("DONE", "* 2 EXPUNGE~a2 OK~")]);
        assert_eq!(c.wait(PATIENCE), Ok(true), "between the two");
        let (mut c, _) = opened(&[("IDLE", "+ idling~* BYE~")]);
        assert!(matches!(c.wait(PATIENCE), Err(Fail::Gone(_))));
    }
    #[test]
    fn reads_all_of_one() {
        let m = "Subject: x\r\nContent-Type: text/html\r\n\r\n<p>Hi) {3}</p><p>there</p>";
        let (mut c, _) = opened(&[("UID FETCH 5 ", &format!("* 2 FETCH (FLAGS (\\Seen) UID 5 BODY[]<0> {{{}}}~{m})~% OK~", m.len())), ("UID FETCH 6 ", "% OK~")]);
        assert_eq!(c.read(5).unwrap().blocks.iter().map(|b| b.text.as_str()).collect::<Vec<_>>(), ["Hi) {3}", "there"]);
        assert!(matches!(c.read(6), Err(Fail::Said(_))));
    }
    fn answer(b: &Brief, c: &Content, text: &str, rules: &[(&'static str, &str)]) -> (Res<()>, String) {
        let f = Fake::new("220 smtp ready\r\n", rules);
        let r = send(f.clone(), "pw", &Answer { from: "me@gmail.com", to: b, text, said: c, now: 1_798_690_380, zone: -300, token: "t0" });
        (r, f.heard())
    }
    #[test]
    fn sends_an_answer_once() {
        let b = Brief { answer: Person { name: String::new(), address: "ann@example.org".into() }, from: Person { name: "Ann".into(), address: String::new() }, subject: "Café\r\nBcc: x".into(), id: "<1@x>".into(), refs: "<0@x> <1@x>".into(), ..Default::default() };
        let c = Content { blocks: vec![mime::Block { text: "Coming?".into(), links: vec![] }], ..Default::default() };
        let good = [("EHLO", "250-hi~250 AUTH~"), ("AUTH", "235 ok~"), ("MAIL", "250 ok~"), ("RCPT", "250 ok~"), ("DATA", "354 go~"), ("From:", "250 2.0.0 OK~")];
        let (r, h) = answer(&b, &c, "Yes!\n.\nSee you", &good);
        assert_eq!(r, Ok(()));
        assert!(h.contains(&format!("AUTH PLAIN {}\r\n", base64(b"\0me@gmail.com\0pw"))) && h.contains("MAIL FROM:<me@gmail.com>\r\nRCPT TO:<ann@example.org>\r\nDATA\r\n"));
        let m = &h[h.find("From: <").unwrap()..];
        assert!(m.contains("In-Reply-To: <1@x>\r\nReferences: <0@x>\r\n <1@x>\r\n") && m.contains("Date: Wed, 30 Dec 2026 "), "{m}");
        let (head, body) = mime::headers(m.as_bytes());
        assert_eq!(mime::words(mime::header(&head, "subject")), "Re: Café Bcc: x");
        assert!(head.iter().all(|h| h.0 != "bcc"));
        let t = String::from_utf8(mime::unbase64(&body[..body.len() - 9])).unwrap();
        assert!(t.starts_with("Yes!\r\n.\r\nSee you\r\n\r\nOn ") && t.ends_with("Ann wrote:\r\n> Coming?\r\n>\r\n"), "{t}");
        assert_eq!(h.matches("DATA").count(), 1);
    }
    #[test]
    fn says_when_it_did_not_send() {
        let b = Brief { answer: Person { name: String::new(), address: "ann@example.org".into() }, ..Default::default() };
        let c = Content::default();
        let r = |rules: &[(&'static str, &str)]| answer(&b, &c, "x", rules).0;
        assert!(matches!(r(&[("EHLO", "250 hi~"), ("AUTH", "535-5.7.8 no~535 5.7.8 no~")]), Err(Fail::Refused(_))));
        assert!(matches!(r(&[("EHLO", "250 hi~"), ("AUTH", "235 ok~"), ("MAIL", "250 ok~"), ("RCPT", "550 nobody~")]), Err(Fail::Said(_))));
        let go = [("EHLO", "250 hi~"), ("AUTH", "235 ok~"), ("MAIL", "250 ok~"), ("RCPT", "250 ok~"), ("DATA", "354 go~")];
        assert_eq!(r(&[&go[..], &[("From:", "dead")]].concat()), Err(Fail::Unsure));
        assert!(matches!(r(&[&go[..], &[("From:", "552 too large~")]].concat()), Err(Fail::Said(_))));
        for bad in ["", "a", "a@b", "a@b.c\r\nDATA", "a b@c.d", "<a@b.c>", "a@b@c.d"] {
            assert!(!sound(bad), "{bad}");
        }
        assert!(sound("first.last+tag@mail.example.co"));
    }
    #[test]
    fn times() {
        assert_eq!(when("01-Jan-1970 01:00:05 +0100"), Some(5));
        assert_eq!(when(" 1-Feb-2027 00:00:00 -0030"), Some(Date::new(2027, 2, 1).at(30)));
        assert_eq!(when("nonsense"), None);
        assert_eq!(stamp(0, 0), "Thu, 1 Jan 1970 00:00:00 +0000");
        assert_eq!(stamp(1_798_690_380, -300), format!("{}", stamp(1_798_690_380, -300)));
    }
    #[test]
    fn broken_answers_do_no_harm() {
        let whole = mail(9, "Hello\r\n");
        let mut x = 3u32;
        for n in 0..whole.len() {
            let mut b = whole.as_bytes()[..n].to_vec();
            for _ in 0..3 {
                x = x.wrapping_mul(1103515245).wrapping_add(12345);
                if !b.is_empty() {
                    let at = (x >> 8) as usize % b.len();
                    b[at] = b"(){}\"\\[] 9*"[(x >> 20) as usize % 11];
                }
            }
            fetched(&b).and_then(|f| brief(&f));
            tells(&b);
            Person::of(&b);
            when(&String::from_utf8_lossy(&b));
        }
        assert_eq!(literal(b"x {99999999999999999999999}\r\n"), None);
    }
}
