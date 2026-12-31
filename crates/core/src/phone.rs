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

#[cfg(test)]
mod tests {
    use super::*;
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
}
