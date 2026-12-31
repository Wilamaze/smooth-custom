//! What Phone Link says about an iPhone: in its notifications, and in the names that its window gives to screen readers.
//! It has no other language for this, so everything here is careful to find nothing rather than something wrong.

/// The app that Windows calls Phone Link.
pub const APP: &str = "Microsoft.YourPhone_8wekyb3d8bbwe!App";
pub const PROGRAM: &str = "PhoneExperienceHost.exe";
pub fn is(aumid: &str) -> bool {
    aumid.split('!').next().is_some_and(|p| p.eq_ignore_ascii_case("Microsoft.YourPhone_8wekyb3d8bbwe"))
}

/// A field in a notification: its name, and what it says while it is empty.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Input {
    pub id: String,
    pub hint: String,
}
/// A button in a notification, and the words its program is told when it is pressed.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Button {
    pub label: String,
    pub words: String,
    /// It sends what is in this field.
    pub input: Option<String>,
    /// Green or red, if it says so.
    pub good: Option<bool>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Offer {
    pub input: Option<Input>,
    pub buttons: Vec<Button>,
    /// Somebody is calling.
    pub call: bool,
}
impl Offer {
    /// The button that sends what was typed.
    pub fn send(&self) -> Option<&Button> {
        let id = &self.input.as_ref()?.id;
        // Without a link between the two only one thing can be meant.
        self.buttons.iter().find(|b| b.input.as_ref() == Some(id)).or_else(|| Some(&self.buttons[0]).filter(|_| self.buttons.len() == 1))
    }
    /// The others.
    pub fn plain(&self) -> impl Iterator<Item = &Button> {
        let send = self.send().cloned();
        self.buttons.iter().filter(move |b| Some(*b) != send.as_ref())
    }
}

/// The tags of a piece of XML with what they say, in their order. Closing tags are left out.
fn tags(xml: &str) -> Vec<(String, Vec<(String, String)>)> {
    let mut out = vec![];
    let mut rest = xml;
    while let Some(i) = rest.find('<') {
        rest = &rest[i + 1..];
        if let Some((body, end)) = [("!--", "-->"), ("?", "?>"), ("![CDATA[", "]]>")].iter().find_map(|(s, e)| Some((rest.strip_prefix(s)?, e))) {
            let Some((_, tail)) = body.split_once(end) else { break };
            rest = tail;
            continue;
        }
        if rest.starts_with('/') {
            continue;
        }
        let mut q = None;
        let end = rest.char_indices().find_map(|(i, c)| {
            match (q, c) {
                (None, '>') => return Some(i),
                (None, '"' | '\'') => q = Some(c),
                (Some(x), c) if x == c => q = None,
                _ => {}
            }
            None
        });
        let Some(end) = end else { break };
        let tag = rest[..end].trim_end_matches('/');
        rest = &rest[end + 1..];
        let n = tag.find(char::is_whitespace).unwrap_or(tag.len());
        let (name, mut about) = (tag[..n].to_string(), tag[n..].trim_start());
        let mut all = vec![];
        while let Some((k, v)) = about.split_once('=') {
            let v = v.trim_start();
            let Some(q) = v.chars().next().filter(|c| matches!(c, '"' | '\'')) else { break };
            let Some(e) = v[1..].find(q) else { break };
            all.push((k.trim().to_string(), crate::mime::entities(&v[1..1 + e])));
            about = v[e + 2..].trim_start();
        }
        out.push((name, all));
    }
    out
}
fn get<'a>(about: &'a [(String, String)], name: &str) -> &'a str {
    about.iter().find(|a| a.0.eq_ignore_ascii_case(name)).map_or("", |a| &a.1)
}

/// What one can do with a notification without its program.
pub fn offer(xml: &str) -> Offer {
    let mut o = Offer::default();
    for (name, about) in tags(xml) {
        match name.as_str() {
            "toast" => o.call = get(&about, "scenario").eq_ignore_ascii_case("incomingCall"),
            "input" if get(&about, "type").eq_ignore_ascii_case("text") && o.input.is_none() => {
                o.input = Some(Input { id: get(&about, "id").into(), hint: get(&about, "placeHolderContent").into() }).filter(|i| !i.id.is_empty());
            }
            "action" => {
                let kind = get(&about, "activationType").to_ascii_lowercase();
                let words = get(&about, "arguments");
                // The others open an address, or are for Windows itself.
                if !matches!(kind.as_str(), "" | "foreground" | "background") || words.is_empty() || !get(&about, "placement").is_empty() {
                    continue;
                }
                let good = match get(&about, "hint-buttonStyle") {
                    s if s.eq_ignore_ascii_case("Success") => Some(true),
                    s if s.eq_ignore_ascii_case("Critical") => Some(false),
                    _ => None,
                };
                let label = [get(&about, "content"), get(&about, "hint-toolTip")].into_iter().find(|l| !l.trim().is_empty()).unwrap_or("");
                o.buttons.push(Button { label: label.trim().into(), words: words.into(), input: Some(get(&about, "hint-inputId").to_string()).filter(|i| !i.is_empty()), good });
            }
            _ => {}
        }
    }
    o
}

/// How a notification is built, without a single word that somebody wrote: for finding out why something does not work.
pub fn shape(xml: &str) -> String {
    const TELLS: [&str; 9] = ["scenario", "activationType", "placement", "type", "template", "hint-inputId", "hint-buttonStyle", "id", "hint-crop"];
    let mut out = vec![];
    for (name, about) in tags(xml) {
        let known: Vec<String> = about
            .iter()
            .map(|(k, v)| {
                let short = v.len() <= 24 && v.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'));
                if TELLS.contains(&k.as_str()) && short { format!("{k}={v}") } else { format!("{k}:{}", v.chars().count()) }
            })
            .collect();
        out.push(if known.is_empty() { name } else { format!("{name}[{}]", known.join(" ")) });
    }
    out.join(" ")
}

/// Letters that nobody sees, which Phone Link puts around names and times.
pub fn clean(s: &str) -> String {
    let unseen = |c: char| matches!(c, '\u{ad}' | '\u{61c}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}');
    s.chars().filter(|c| !unseen(*c)).map(|c| if c == '\u{202f}' || c == '\u{a0}' { ' ' } else { c }).collect::<String>().trim().to_string()
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Thread {
    pub who: String,
    pub unread: bool,
    pub preview: String,
}
/// A line in the list of chats. `None` when it reads differently, such as in another language.
pub fn thread(name: &str) -> Option<Thread> {
    let s = clean(name);
    let rest = s.strip_prefix("Conversation with ")?;
    let (who, preview, unread) = match rest.split_once(". Unread messages.") {
        Some((w, p)) => (w, p, true),
        None => {
            let (w, p) = rest.split_once(". ").unwrap_or((rest.trim_end_matches('.'), ""));
            (w, p, false)
        }
    };
    let who = who.trim();
    (!who.is_empty()).then(|| Thread { who: who.into(), unread, preview: preview.trim().into() })
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Said {
    pub mine: bool,
    pub who: String,
    pub text: String,
    /// As Phone Link writes it.
    pub when: String,
    /// It is in the chat, and nothing says that it did not get out.
    pub sent: bool,
}
/// A message in a chat, from the name of its line and its text.
pub fn message(name: &str, body: &str) -> Option<Said> {
    let (s, body) = (clean(name), clean(body));
    let rest = s.strip_prefix("Message from ")?;
    let (who, after) = match rest.split_once(&format!(". {body}")).filter(|_| !body.is_empty()) {
        Some(x) => x,
        None => rest.split_once(". ")?,
    };
    // `. Dec 30, 2026 4:21 PM - Sent. 12/30/2026 at 4:21 PM.` Not all of it is always there.
    let after = after.trim_start_matches(['.', ' ']);
    let (when, state) = after.split_once(" - ").map_or((after, ""), |(w, s)| (w, s));
    let when = when.rsplit(". ").next().unwrap_or(when).trim_end_matches('.').trim();
    let state = state.trim_matches(['.', ' ']);
    let sent = state.is_empty() || ["Sent", "Delivered", "Read"].iter().any(|s| state.starts_with(s));
    let mine = who.trim().eq_ignore_ascii_case("you");
    Some(Said { mine, who: who.trim().into(), text: body, when: when.chars().take(40).collect(), sent })
}
/// The same words. Lines may end differently, or not at all, where they are read again.
pub fn same(a: &str, b: &str) -> bool {
    clean(a).split_whitespace().eq(clean(b).split_whitespace())
}
/// Whether the box one writes into is that of this chat.
pub fn addressed(label: &str, who: &str) -> bool {
    let (l, w) = (clean(label), clean(who));
    // The end counts, too: "Ann" is not "Ann and Tom".
    !w.is_empty() && l.split_once(&format!("Conversation with {w}")).is_some_and(|(_, r)| r.is_empty() || r.starts_with('.'))
}

/// A number to call: only what belongs into one.
pub fn number(s: &str) -> Option<String> {
    let s = s.trim();
    let plus = s.starts_with('+');
    if s.chars().any(|c| !(c.is_ascii_digit() || matches!(c, '+' | '-' | ' ' | '(' | ')' | '.' | '/' | '*' | '#'))) {
        return None;
    }
    let d: String = s.chars().filter(|c| c.is_ascii_digit() || matches!(c, '*' | '#')).collect();
    // The signs are for the network, and some of them change how the phone is set up.
    (3..=16).contains(&d.len()).then(|| format!("{}{d}", if plus { "+" } else { "" })).filter(|n| !n.contains(['*', '#']))
}

/// Something in the window of Phone Link that can be pressed or written into, as far as it has to do with calls.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// Where a name or a number is typed.
    Search,
    Dial,
    End,
    Mute,
    Unmute,
    /// The call goes on at the phone.
    Move,
    Keypad,
    Answer,
    Decline,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sort {
    Edit,
    Button,
}
/// What a control is for. Its name for programs comes first, for it does not depend on the language. Anything that is not
/// surely one of these is `None`.
pub fn part(sort: Sort, id: &str, name: &str) -> Option<Part> {
    let id: String = id.to_lowercase().chars().filter(char::is_ascii_alphabetic).collect();
    let name = clean(name).to_lowercase();
    let name = name.trim_end_matches(['.', '\u{2026}']).trim();
    let is = |all: &[&str]| all.contains(&name);
    // Two of them that say the opposite must never be mixed up, so whole words only.
    let called = |all: &[&str]| all.iter().any(|w| id == format!("{w}button") || id == *w || id == format!("{w}togglebutton") || id == format!("{w}btn"));
    if sort == Sort::Edit {
        let fits = is(&["search contacts", "search your contacts", "search contacts or dial", "phone number", "enter a phone number", "enter a name or number", "search for a contact", "name or number"]);
        return (fits || ["contactsearch", "searchcontact", "dialpadinput", "phonenumber", "dialertextbox", "callsearch"].iter().any(|w| id.contains(w))).then_some(Part::Search);
    }
    Some(match () {
        _ if called(&["dial", "call", "placecall", "makecall", "startcall", "dialpadcall"]) || is(&["dial", "call", "place call", "make a call", "start call", "make call"]) => Part::Dial,
        _ if called(&["endcall", "hangup", "hangupcall", "end"]) || is(&["end call", "hang up", "end", "end the call"]) => Part::End,
        _ if called(&["unmute", "unmutecall"]) || is(&["unmute", "unmute call", "unmute microphone", "turn on microphone"]) => Part::Unmute,
        // One button for both says in its name what it would do.
        _ if is(&["mute", "mute call", "mute microphone", "turn off microphone"]) => Part::Mute,
        _ if called(&["mute", "mutecall"]) => Part::Mute,
        _ if called(&["transfercall", "transfer", "usemobiledevice", "transfertophone"]) || is(&["use mobile device", "use phone", "use iphone", "transfer to phone", "transfer to mobile device", "transfer to iphone", "transfer call", "transfer to mobile", "switch to phone"]) => Part::Move,
        _ if called(&["dialpad", "keypad", "showdialpad", "showkeypad"]) || is(&["dial pad", "keypad", "dialpad", "show dial pad", "show keypad", "open dial pad"]) => Part::Keypad,
        _ if called(&["answer", "accept", "answercall", "acceptcall"]) || is(&["answer", "accept", "answer call", "accept call"]) => Part::Answer,
        _ if called(&["decline", "reject", "declinecall", "rejectcall"]) || is(&["decline", "reject", "decline call", "reject call", "ignore"]) => Part::Decline,
        _ => return None,
    })
}
/// How long a call has lasted, from `0:05` or `1:02:33`. As long as nobody has answered there is no such thing.
pub fn lasted(s: &str) -> Option<u32> {
    let s = clean(s);
    let v: Vec<&str> = s.split(':').collect();
    let ok = (2..=3).contains(&v.len()) && v.iter().enumerate().all(|(i, p)| !p.is_empty() && p.len() <= 2 && (i == 0 || p.len() == 2) && p.chars().all(|c| c.is_ascii_digit()));
    ok.then(|| v.iter().fold(0, |a, p| a * 60 + p.parse::<u32>().unwrap_or(0)))
}
/// `(301) 555-0134 (Mobile)` below a name in a list: the number and what kind it is.
pub fn kind(s: &str) -> Option<(String, String)> {
    let s = clean(s);
    let (n, k) = match s.rsplit_once('(') {
        Some((n, k)) if s.ends_with(')') && k.chars().any(char::is_alphabetic) => (n.trim(), k.trim_end_matches(')').trim()),
        _ => (s.as_str(), ""),
    };
    Some((number(n)?, k.to_lowercase()))
}

/// A name and a number that are read out as one: `Ann Miller (301) 555-0134 (Mobile)`.
pub fn both(s: &str) -> Option<(String, String, String)> {
    let s = clean(s);
    // A bracket or a plus is where a number begins. A digit could still be part of the name.
    let begins: [fn(char) -> bool; 2] = [|c| matches!(c, '+' | '('), |c| c.is_ascii_digit()];
    begins.iter().find_map(|begin| {
        let at = s.char_indices().filter(|(i, c)| *i > 0 && begin(*c) && s[..*i].ends_with([' ', ',']));
        at.map(|(i, _)| (s[..i].trim().trim_end_matches(',').trim(), &s[i..])).filter(|x| x.0.chars().any(char::is_alphabetic)).find_map(|(who, rest)| {
            let (n, k) = kind(rest)?;
            Some((who.to_string(), n, k))
        })
    })
}

/// What is in the way, in words that help.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Problem {
    /// Windows does not let apps make calls.
    Privacy,
    Bluetooth,
    Away,
    /// Windows wants an update first.
    Update,
    Contacts,
    Alerts,
    /// Another program has the phone for calls.
    Taken,
    /// There is no phone yet, or it has to be set up again.
    Pair,
    SignIn,
}
impl Problem {
    pub fn title(self) -> &'static str {
        match self {
            Problem::Privacy => "Windows is blocking phone calls",
            Problem::Bluetooth => "Bluetooth is off",
            Problem::Away => "Your iPhone is out of reach",
            Problem::Update => "Windows needs an update",
            Problem::Contacts => "Your contacts aren\u{2019}t shared",
            Problem::Alerts => "Notifications aren\u{2019}t shared",
            Problem::Taken => "Another app uses your iPhone for calls",
            Problem::Pair => "Your iPhone isn\u{2019}t paired",
            Problem::SignIn => "Sign in is needed",
        }
    }
    pub fn help(self) -> &'static str {
        match self {
            Problem::Privacy => "Turn on Phone call access and Let apps make phone calls.",
            Problem::Bluetooth => "Turn on Bluetooth on this PC.",
            Problem::Away => "Bring it closer and check that Bluetooth is on.",
            Problem::Update => "Calls work again after the update. Messages may keep working.",
            Problem::Contacts => "On your iPhone, open Settings, Bluetooth, tap the info button next to this PC, and turn on Sync Contacts.",
            Problem::Alerts => "On your iPhone, open Settings, Bluetooth, tap the info button next to this PC, and turn on Show Notifications.",
            Problem::Taken => "Remove other apps that connect to your iPhone, then refresh.",
            Problem::Pair => "Pair it once. After that everything happens here.",
            Problem::SignIn => "Sign in once with your Microsoft account.",
        }
    }
    /// What the button says, and the page of Windows it opens. Nothing: only Phone Link itself can help.
    pub fn fix(self) -> Option<(&'static str, &'static str)> {
        match self {
            Problem::Privacy => Some(("Open privacy settings", "ms-settings:privacy-phonecalls")),
            Problem::Bluetooth | Problem::Away | Problem::Contacts | Problem::Alerts | Problem::Taken => Some(("Open Bluetooth settings", "ms-settings:bluetooth")),
            Problem::Update => Some(("Open Windows Update", "ms-settings:windowsupdate")),
            Problem::Pair | Problem::SignIn => None,
        }
    }
}
/// What a text in the window of Phone Link means. `None`: nothing that is known.
pub fn problem(s: &str) -> Option<Problem> {
    let s = clean(s).to_lowercase();
    let has = |w: &str| s.contains(w);
    Some(match () {
        _ if has("windows version needs an update") || has("windows needs an update") || has("update windows") => Problem::Update,
        _ if has("already set") && has("another app") => Problem::Taken,
        _ if has("sync contacts") || has("access to your contacts") || has("contacts permission") => Problem::Contacts,
        _ if has("show notifications") => Problem::Alerts,
        _ if has("phone call access") || has("let apps make phone calls") => Problem::Privacy,
        _ if has("bluetooth is turned on") || has("turn on bluetooth") || has("bluetooth is off") => Problem::Bluetooth,
        _ if has("use your mobile device from your pc") || has("pair your") || has("link your mobile device") || has("add a new device") => Problem::Pair,
        _ if has("sign in") && s.len() < 80 => Problem::SignIn,
        _ if has("able to connect to your mobile device") || has("unable to connect") || has("not connected to your") || s == "disconnected" => Problem::Away,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_name_and_a_number_in_one() {
        let is = |s: &str| both(s).map(|(a, b, c)| format!("{a}|{b}|{c}"));
        assert_eq!(is("Ann Miller (301) 555-0134 (Mobile)").as_deref(), Some("Ann Miller|3015550134|mobile"));
        assert_eq!(is("Ann Miller, +1 301 555 0134").as_deref(), Some("Ann Miller|+13015550134|"));
        assert_eq!(is("Pizza 24 (301) 555-0134 (Work)").as_deref(), Some("Pizza 24|3015550134|work"));
        assert_eq!((is("Ann Miller"), is("(301) 555-0134"), is("")), (None, None, None));
    }
    #[test]
    fn words_that_come_back() {
        assert!(same("At one.\nBring Ann ", "At one. Bring Ann") && same("a\r\nb", "a\rb") && !same("ab", "a b") && !same("", "a"));
    }
    #[test]
    fn what_a_notification_offers() {
        let o = offer(r#"<?xml version="1.0"?><toast launch="a=1" activationType="background"><visual><binding template="ToastGeneric"><text>Ann &lt;3</text></binding></visual>
            <actions><input id="reply" type="text" placeHolderContent="Reply to Ann"/><action content="Send" hint-inputId="reply" activationType="background" arguments="send&amp;id=7"/>
            <action content="Mark as read" arguments='read'/><action content="Open" activationType="protocol" arguments="https://x"/><action content="" activationType="system" arguments="dismiss"/></actions></toast>"#);
        assert_eq!(o.input, Some(Input { id: "reply".into(), hint: "Reply to Ann".into() }));
        assert_eq!(o.send().map(|b| b.words.as_str()), Some("send&id=7"));
        assert_eq!(o.plain().map(|b| b.label.as_str()).collect::<Vec<_>>(), ["Mark as read"]);
        assert!(!o.call);
        let o = offer(r#"<toast scenario="incomingCall"><actions><action content="Accept" hint-buttonStyle="Success" arguments="y"/><action content="Decline" hint-buttonStyle="Critical" arguments="n"/></actions></toast>"#);
        assert!(o.call && o.send().is_none());
        assert_eq!(o.buttons.iter().map(|b| (b.words.as_str(), b.good)).collect::<Vec<_>>(), [("y", Some(true)), ("n", Some(false))]);
        for bad in ["", "<toast", "<toast><actions><action", "<input id='x' type='text'", "<action arguments=\"a"] {
            assert_eq!(offer(bad).buttons, []);
        }
    }
    #[test]
    fn a_report_says_nothing_private() {
        let s = shape(r#"<toast launch="chat=Ann Miller" scenario="reminder"><visual><binding template="ToastGeneric"><text>Ann Miller</text><text placement="attribution">Messages</text></binding></visual><actions><input id="tb" type="text" placeHolderContent="Reply to Ann"/><action content="Send" arguments="secret 5551234" id="Ann Miller"/></actions></toast>"#);
        assert_eq!(s, "toast[launch:15 scenario=reminder] visual binding[template=ToastGeneric] text text[placement=attribution] actions input[id=tb type=text placeHolderContent:12] action[content:4 arguments:14 id:10]");
    }
    #[test]
    fn lines_of_the_window() {
        assert_eq!(thread("Conversation with \u{2068}Ann Miller\u{2069}. Unread messages. See you. Bye"), Some(Thread { who: "Ann Miller".into(), unread: true, preview: "See you. Bye".into() }));
        assert_eq!(thread("Conversation with Ann, Tom. Ok"), Some(Thread { who: "Ann, Tom".into(), unread: false, preview: "Ok".into() }));
        assert_eq!(thread("Conversation with Ann."), Some(Thread { who: "Ann".into(), ..Default::default() }));
        assert_eq!(thread("Unterhaltung mit Ann. Ok"), None);
        let m = message("Message from you. On my way. Really. Dec 30, 2026 4:21\u{202f}PM - Sent. 12/30/2026 at 4:21 PM.", "On my way. Really").unwrap();
        assert_eq!((m.mine, m.sent, m.text.as_str(), m.when.as_str()), (true, true, "On my way. Really", "Dec 30, 2026 4:21 PM"));
        let m = message("Message from Ann. Hi. Dec 30, 2026 4:20 PM - Received.", "Hi").unwrap();
        assert_eq!((m.mine, m.sent, m.who.as_str(), m.when.as_str()), (false, false, "Ann", "Dec 30, 2026 4:20 PM"));
        assert!(!message("Message from you. Hi. Dec 30, 2026 4:20 PM - Failed.", "Hi").unwrap().sent);
        assert_eq!(message("Something else", "Hi"), None);
    }
    #[test]
    fn the_right_chat_and_no_other() {
        let l = "Send a message from Home, Conversation with \u{2068}Ann\u{2069}. 1 attachment";
        assert!(addressed(l, "Ann") && !addressed(l, "An") && !addressed(l, "Ann, Tom") && !addressed(l, "") && !addressed("Send a message", "Ann"));
        assert!(!addressed("Conversation with Ann, Tom.", "Ann"));
    }
    #[test]
    fn numbers_to_call() {
        assert_eq!(number(" +1 (555) 010-9999 ").as_deref(), Some("+15550109999"));
        assert_eq!(number("911").as_deref(), Some("911"));
        for bad in ["", "12", "Ann", "*#06#", "555;ext=1", "tel:555"] {
            assert_eq!(number(bad), None, "{bad}");
        }
    }
    #[test]
    fn controls_of_a_call() {
        use super::{part, Part, Sort};
        let b = |id: &str, n: &str| part(Sort::Button, id, n);
        for (id, n, is) in [
            ("DialButton", "", Part::Dial), ("", "Call", Part::Dial), ("EndCallButton", "", Part::End), ("", "Hang up", Part::End), ("HangUpButton", "End call", Part::End),
            ("MuteButton", "Mute", Part::Mute), ("MuteButton", "Unmute", Part::Unmute), ("", "Use mobile device", Part::Move), ("", "Keypad", Part::Keypad), ("AnswerButton", "", Part::Answer), ("", "Decline", Part::Decline),
        ] {
            assert_eq!(b(id, n), Some(is), "{id} {n}");
        }
        // Close, but not it.
        for (id, n) in [("CallsNavButton", "Calls (Ctrl+2). No unread items"), ("", "Call Ann Miller"), ("", "Calls"), ("VideoCallButton", "Video call"), ("", "Muted chats"), ("CallHistoryButton", ""), ("SendMessageButton", "Send"), ("", ""), ("", "Endless")] {
            assert_eq!(b(id, n), None, "{id} {n}");
        }
        assert_eq!(part(Sort::Edit, "", "Search contacts"), Some(Part::Search));
        assert_eq!(part(Sort::Edit, "InputTextBox", "Send a message"), None);
        assert_eq!((lasted("0:05"), lasted("1:02:33"), lasted("4:21 PM"), lasted("Calling\u{2026}"), lasted("0:5")), (Some(5), Some(3753), None, None, None));
        assert_eq!(kind("(301) 555-0134 (Mobile)"), Some(("3015550134".into(), "mobile".into())));
        assert_eq!(kind("+49 30 5550134"), Some(("+49305550134".into(), "".into())));
        assert_eq!((kind("(301) 555-0134"), kind("Ann")), (Some(("3015550134".into(), "".into())), None));
    }
    #[test]
    fn errors_in_words_that_help() {
        use super::{problem, Problem};
        for (s, is) in [
            ("Have you already set a mobile device up with another app?", Problem::Taken),
            ("We weren't able to connect to your mobile device. Your Windows version needs an update.", Problem::Update),
            ("Disconnected. Check that Bluetooth is turned on and click Refresh", Problem::Bluetooth),
            ("Use your mobile device from your PC", Problem::Pair),
            ("Disconnected", Problem::Away),
            ("Turn on Sync Contacts on your iPhone", Problem::Contacts),
        ] {
            assert_eq!(problem(s), Some(is), "{s}");
        }
        assert_eq!((problem("Connected"), problem("Ann: can you sign in for me at the front desk of the building that we talked about yesterday evening?"), problem("")), (None, None, None));
        assert!([Problem::Privacy, Problem::Update, Problem::Contacts].iter().all(|p| p.fix().is_some_and(|f| f.1.starts_with("ms-settings:")) && p.help().ends_with('.')));
    }
}
