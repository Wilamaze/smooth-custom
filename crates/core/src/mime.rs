//! What is in an e-mail: headers, encodings, and its text without anything that could load or run. Everything here comes
//! from strangers, so nothing may panic, and nothing is followed.
use std::sync::OnceLock;

/// Turns bytes in one of the older encodings into text. Windows knows them; it is set at the start.
pub static OLD: OnceLock<fn(&str, &[u8]) -> Option<String>> = OnceLock::new();

/// How deep parts may lie in each other, and how many there may be.
const DEEP: usize = 12;
const MANY: usize = 200;

pub fn unbase64(s: &[u8]) -> Vec<u8> {
    let (mut out, mut acc, mut bits) = (vec![], 0u32, 0);
    for b in s {
        let v = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            b'=' => break,
            _ => continue,
        };
        acc = acc << 6 | v as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
            acc &= (1 << bits) - 1;
        }
    }
    out
}
pub fn base64(b: &[u8]) -> String {
    const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for c in b.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            out.push(if i <= c.len() { ABC[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' });
        }
    }
    out
}
fn hex(a: u8, b: u8) -> Option<u8> {
    Some(((a as char).to_digit(16)? * 16 + (b as char).to_digit(16)?) as u8)
}
/// `header`: in the words of a header `_` is a space.
pub fn unquote(s: &[u8], header: bool) -> Vec<u8> {
    let (mut out, mut i) = (vec![], 0);
    while i < s.len() {
        match s[i] {
            b'=' => {
                if let (Some(a), Some(b)) = (s.get(i + 1), s.get(i + 2)) {
                    if let Some(h) = hex(*a, *b) {
                        out.push(h);
                        i += 3;
                        continue;
                    }
                }
                // A line that goes on.
                let rest = &s[i + 1..];
                let blank = rest.iter().take_while(|b| matches!(b, b' ' | b'\t')).count();
                let end = &rest[blank..];
                if end.starts_with(b"\r\n") {
                    i += blank + 3;
                } else if end.starts_with(b"\n") {
                    i += blank + 2;
                } else {
                    if !end.is_empty() {
                        out.push(b'=');
                    }
                    i += 1;
                }
                continue;
            }
            b'_' if header => out.push(b' '),
            b => out.push(b),
        }
        i += 1;
    }
    out
}

/// Bytes as text. What is not known is read as UTF-8, or else as Western European.
pub fn text(charset: &str, b: &[u8]) -> String {
    let c = charset.trim().trim_matches('"').to_ascii_lowercase();
    match c.as_str() {
        "iso-8859-1" | "latin1" | "windows-1252" | "cp1252" | "iso-8859-15" => return western(b),
        "" | "utf-8" | "utf8" | "us-ascii" | "ascii" | "unknown-8bit" => {}
        _ => {
            if let Some(s) = OLD.get().and_then(|f| f(&c, b)) {
                return s;
            }
        }
    }
    match std::str::from_utf8(b) {
        Ok(s) => s.into(),
        // The end may be cut off in the middle of a letter.
        Err(e) if e.valid_up_to() + 4 > b.len() => String::from_utf8_lossy(&b[..e.valid_up_to()]).into_owned(),
        Err(_) if c.starts_with("utf") => String::from_utf8_lossy(b).into_owned(),
        Err(_) => western(b),
    }
}
fn western(b: &[u8]) -> String {
    const HIGH: [char; 32] = [
        '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž', '\u{8f}', '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9d}', 'ž', 'Ÿ',
    ];
    b.iter().map(|b| if (0x80..0xa0).contains(b) { HIGH[*b as usize - 0x80] } else { *b as char }).collect()
}

/// `=?utf-8?B?…?=` and its like in a header.
pub fn words(b: &[u8]) -> String {
    let mut out = String::new();
    let mut raw: Vec<u8> = vec![];
    // The bytes of encoded words next to each other belong together: a letter may be cut in two.
    let mut held: Option<(String, Vec<u8>)> = None;
    let mut i = 0;
    while i < b.len() {
        if b[i..].starts_with(b"=?") {
            let rest = &b[i + 2..];
            let mut p = rest.splitn(4, |c| *c == b'?');
            if let (Some(cs), Some(how), Some(data), Some(after)) = (p.next(), p.next(), p.next(), p.next()) {
                let bytes = match how {
                    b"B" | b"b" => Some(unbase64(data)),
                    b"Q" | b"q" => Some(unquote(data, true)),
                    _ => None,
                };
                if let (Some(bytes), true) = (bytes, after.starts_with(b"=")) {
                    let cs = String::from_utf8_lossy(cs).split('*').next().unwrap_or("").to_lowercase();
                    // White space between two of them is not part of the text.
                    if held.is_none() || raw.iter().any(|c| !c.is_ascii_whitespace()) {
                        if let Some((c, h)) = held.take() {
                            out.push_str(&text(&c, &h));
                        }
                        out.push_str(&text("", &raw));
                    }
                    raw.clear();
                    held = match held.take() {
                        Some((c, mut h)) if c == cs => {
                            h.extend(bytes);
                            Some((c, h))
                        }
                        Some((c, h)) => {
                            out.push_str(&text(&c, &h));
                            Some((cs, bytes))
                        }
                        None => Some((cs, bytes)),
                    };
                    i = b.len() - after.len() + 1;
                    continue;
                }
            }
        }
        raw.push(b[i]);
        i += 1;
    }
    if let Some((c, h)) = held {
        out.push_str(&text(&c, &h));
    }
    out.push_str(&text("", &raw));
    line(&out)
}
/// In one line, without anything that cannot be seen.
fn line(s: &str) -> String {
    s.chars().filter(|c| !unseen(*c)).map(|c| if c.is_control() { ' ' } else { c }).collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ")
}
/// Fillers, and what turns the direction of the text around so that an address looks like another one.
fn unseen(c: char) -> bool {
    matches!(c, '\u{ad}' | '\u{34f}' | '\u{61c}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}')
}

/// The headers, with lines that go on put together, and what comes after them.
pub fn headers(b: &[u8]) -> (Vec<(String, Vec<u8>)>, &[u8]) {
    let mut out: Vec<(String, Vec<u8>)> = vec![];
    let mut at = 0;
    while at < b.len() {
        let end = b[at..].iter().position(|c| *c == b'\n').map_or(b.len(), |n| at + n + 1);
        let l = b[at..end].strip_suffix(b"\n").unwrap_or(&b[at..end]);
        let l = l.strip_suffix(b"\r").unwrap_or(l);
        at = end;
        if l.is_empty() {
            break;
        }
        if matches!(l[0], b' ' | b'\t') {
            if let Some(h) = out.last_mut() {
                h.1.push(b' ');
                h.1.extend(l.trim_ascii());
            }
        } else if let Some(n) = l.iter().position(|c| *c == b':') {
            out.push((String::from_utf8_lossy(&l[..n]).trim().to_ascii_lowercase(), l[n + 1..].trim_ascii().to_vec()));
        }
    }
    (out, &b[at..])
}
pub fn header<'a>(h: &'a [(String, Vec<u8>)], name: &str) -> &'a [u8] {
    h.iter().find(|h| h.0 == name).map_or(&[], |h| &h.1)
}
/// `text/plain; charset="utf-8"` in its parts.
fn kind(h: &[u8]) -> (String, Vec<(String, String)>) {
    let s = String::from_utf8_lossy(h);
    let (mut parts, mut now, mut quoted, mut skip) = (vec![], String::new(), false, false);
    for c in s.chars() {
        match c {
            _ if skip => {
                now.push(c);
                skip = false;
            }
            '\\' if quoted => skip = true,
            '"' => quoted ^= true,
            ';' if !quoted => parts.push(std::mem::take(&mut now)),
            c => now.push(c),
        }
    }
    parts.push(now);
    let mut parts = parts.into_iter();
    let name = parts.next().unwrap_or_default().trim().to_ascii_lowercase();
    (name, parts.filter_map(|p| p.split_once('=').map(|(k, v)| (k.trim().to_ascii_lowercase(), v.trim().to_string()))).collect())
}
fn param<'a>(p: &'a [(String, String)], name: &str) -> &'a str {
    p.iter().find(|x| x.0 == name).map_or("", |x| &x.1)
}
fn filename(p: &[(String, String)], name: &str) -> String {
    let plain = param(p, name);
    if !plain.is_empty() {
        return words(plain.as_bytes());
    }
    // `filename*=utf-8''na%C3%AFve.txt`, or in numbered pieces.
    let (mut cs, mut raw) = (String::new(), vec![]);
    for (k, v) in p.iter().filter(|x| x.0.starts_with(&format!("{name}*"))) {
        let mut v = v.as_str();
        if k.ends_with('*') && raw.is_empty() {
            let mut q = v.splitn(3, '\'');
            if let (Some(c), Some(_), Some(rest)) = (q.next(), q.next(), q.next()) {
                (cs, v) = (c.into(), rest);
            }
        }
        let b = v.as_bytes();
        let mut i = 0;
        while i < b.len() {
            match (b[i], b.get(i + 1), b.get(i + 2)) {
                (b'%', Some(x), Some(y)) if hex(*x, *y).is_some() => {
                    raw.extend(hex(*x, *y));
                    i += 3;
                }
                (c, ..) => {
                    raw.push(c);
                    i += 1;
                }
            }
        }
    }
    line(&text(&cs, &raw))
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Block {
    pub text: String,
    /// What the links in it are called, and where they lead.
    pub links: Vec<(String, String)>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Content {
    pub blocks: Vec<Block>,
    /// The names of what is attached.
    pub files: Vec<String>,
    /// There are pictures that were not loaded.
    pub pictures: bool,
}
#[derive(Default)]
struct Found {
    plain: Vec<String>,
    html: Vec<String>,
    files: Vec<String>,
    parts: usize,
}
fn walk(kind_h: &[u8], enc: &[u8], disp: &[u8], body: &[u8], deep: usize, f: &mut Found) {
    f.parts += 1;
    if deep > DEEP || f.parts > MANY {
        return;
    }
    let (name, p) = kind(kind_h);
    if name.starts_with("multipart/") {
        let mark = format!("--{}", param(&p, "boundary"));
        if mark.len() == 2 {
            return;
        }
        for part in split(body, mark.as_bytes()) {
            let (h, b) = headers(part);
            walk(header(&h, "content-type"), header(&h, "content-transfer-encoding"), header(&h, "content-disposition"), b, deep + 1, f);
        }
        return;
    }
    let (how, dp) = kind(disp);
    let file = [filename(&dp, "filename"), filename(&p, "name")].into_iter().find(|n| !n.is_empty());
    let words = name.is_empty() || name == "text/plain" || name == "text/html";
    if how == "attachment" || !words {
        // Pictures inside of the text have a name, too, but they are no attachment to anybody.
        if how == "attachment" || !name.starts_with("image/") {
            f.files.extend(file.or_else(|| (how == "attachment").then(|| "Attachment".to_string())));
        }
        return;
    }
    let raw = match String::from_utf8_lossy(enc).trim().to_ascii_lowercase().as_str() {
        "base64" => unbase64(body),
        "quoted-printable" => unquote(body, false),
        _ => body.to_vec(),
    };
    let t = text(param(&p, "charset"), &raw);
    if name == "text/html" { f.html.push(t) } else { f.plain.push(t) }
}
/// What is between the marks.
fn split<'a>(b: &'a [u8], mark: &[u8]) -> Vec<&'a [u8]> {
    let (mut out, mut from, mut at) = (vec![], None::<usize>, 0);
    while at < b.len() {
        let end = b[at..].iter().position(|c| *c == b'\n').map_or(b.len(), |n| at + n + 1);
        if b[at..end].starts_with(mark) {
            if let Some(f) = from {
                out.push(&b[f..at]);
            }
            from = Some(end);
            if b[at + mark.len()..end].starts_with(b"--") {
                return out;
            }
        }
        at = end;
    }
    // The end may not have come.
    out.extend(from.map(|f| &b[f..]));
    out
}
/// Of a body and the headers that say what it is.
pub fn content(h: &[(String, Vec<u8>)], body: &[u8]) -> Content {
    let mut f = Found::default();
    walk(header(h, "content-type"), header(h, "content-transfer-encoding"), header(h, "content-disposition"), body, 0, &mut f);
    let (mut blocks, mut pictures) = (vec![], false);
    for t in &f.html {
        let (b, p) = html(t);
        blocks.extend(b);
        pictures |= p;
    }
    if blocks.iter().map(|b| b.text.len()).sum::<usize>() < 3 {
        let old = f.plain.iter().flat_map(|t| plain(t)).collect::<Vec<_>>();
        if !old.is_empty() {
            blocks = old;
        }
    }
    Content { blocks, files: f.files, pictures }
}
/// The beginning, for the list.
pub fn preview(c: &Content) -> String {
    let mut s = String::new();
    for b in &c.blocks {
        for w in b.text.split_whitespace().filter(|w| !w.contains("://")) {
            if !s.is_empty() {
                s.push(' ');
            }
            s.push_str(w);
            if s.len() > 160 {
                return s;
            }
        }
    }
    s
}

fn address(w: &str) -> Option<String> {
    let w = w.trim_matches(|c: char| matches!(c, '<' | '>' | '(' | ')' | '[' | ']' | ',' | '.' | '"' | '\'' | ';'));
    (web(w) && w.len() > 10).then(|| w.to_string())
}
/// Only what opens in a browser. Other kinds of links can start programs.
pub fn web(u: &str) -> bool {
    let l = u.get(..8).unwrap_or(u).to_ascii_lowercase();
    (l.starts_with("https://") || l.starts_with("http://")) && !u.chars().any(|c| c.is_control() || c.is_whitespace())
}
/// The computer a link leads to. What stands before an `@` is no address, though it may look like one.
pub fn host(u: &str) -> &str {
    let rest = u.split_once("://").map_or(u, |r| r.1);
    let h = rest.split(['/', '?', '#', '\\']).next().unwrap_or("");
    let h = h.rsplit('@').next().unwrap_or(h);
    h.strip_prefix("www.").unwrap_or(h)
}
fn plain(t: &str) -> Vec<Block> {
    let mut out = vec![];
    let mut now: Vec<String> = vec![];
    for l in t.lines().chain([""]) {
        let l: String = l.trim_end().chars().filter(|c| !unseen(*c)).map(|c| if c == '\t' { ' ' } else { c }).filter(|c| !c.is_control()).collect();
        if !l.is_empty() {
            now.push(l);
        } else if !now.is_empty() {
            let text = std::mem::take(&mut now).join("\n");
            let links = text.split_whitespace().filter_map(address).map(|u| (host(&u).to_string(), u)).collect();
            out.push(Block { text, links });
        }
    }
    out
}

fn entity(s: &str) -> Option<char> {
    if let Some(n) = s.strip_prefix('#') {
        let n = match n.strip_prefix(['x', 'X']) {
            Some(h) => u32::from_str_radix(h, 16).ok()?,
            None => n.parse().ok()?,
        };
        return if (0x80..0xa0).contains(&n) { western(&[n as u8]).chars().next() } else { char::from_u32(n) };
    }
    Some(match s {
        "amp" => '&',
        "lt" => '<',
        "gt" => '>',
        "quot" => '"',
        "apos" => '\'',
        "nbsp" | "ensp" | "emsp" | "thinsp" => ' ',
        "copy" => '©',
        "reg" => '®',
        "trade" => '™',
        "hellip" => '…',
        "mdash" => '—',
        "ndash" => '–',
        "lsquo" => '‘',
        "rsquo" => '’',
        "ldquo" => '“',
        "rdquo" => '”',
        "sbquo" => '‚',
        "bdquo" => '„',
        "laquo" => '«',
        "raquo" => '»',
        "bull" => '•',
        "middot" => '·',
        "euro" => '€',
        "pound" => '£',
        "yen" => '¥',
        "cent" => '¢',
        "deg" => '°',
        "times" => '×',
        "rarr" => '→',
        "larr" => '←',
        "check" => '✓',
        "aacute" => 'á',
        "eacute" => 'é',
        "iacute" => 'í',
        "oacute" => 'ó',
        "uacute" => 'ú',
        "ntilde" => 'ñ',
        "Ntilde" => 'Ñ',
        "Eacute" => 'É',
        "egrave" => 'è',
        "agrave" => 'à',
        "ccedil" => 'ç',
        "auml" => 'ä',
        "ouml" => 'ö',
        "uuml" => 'ü',
        "Auml" => 'Ä',
        "Ouml" => 'Ö',
        "Uuml" => 'Ü',
        "szlig" => 'ß',
        "iexcl" => '¡',
        "iquest" => '¿',
        "zwnj" | "zwj" | "shy" => '\u{200b}',
        _ => return None,
    })
}
pub fn entities(s: &str) -> String {
    let (mut out, mut rest) = (String::new(), s);
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let end = rest.char_indices().take(12).find(|c| c.1 == ';').map(|c| c.0);
        match end.and_then(|e| Some((entity(&rest[1..e])?, e))) {
            Some((c, e)) => {
                out.push(c);
                rest = &rest[e + 1..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}
/// The name of a tag, whether it closes, and what it says.
fn tag(t: &str) -> (String, bool, Vec<(String, String)>) {
    let closes = t.starts_with('/');
    let t = t.trim_start_matches('/');
    let n = t.find(|c: char| c.is_whitespace() || c == '/').unwrap_or(t.len());
    let (name, mut rest) = (t[..n].to_ascii_lowercase(), &t[n..]);
    let mut out = vec![];
    while !closes && out.len() < 40 {
        rest = rest.trim_start_matches(|c: char| c.is_whitespace() || c == '/');
        if rest.is_empty() {
            break;
        }
        let e = rest.find(|c: char| c.is_whitespace() || c == '=').unwrap_or(rest.len());
        let key = rest[..e].to_ascii_lowercase();
        rest = rest[e..].trim_start();
        let mut v = "";
        if let Some(r) = rest.strip_prefix('=') {
            let r = r.trim_start();
            let q = r.chars().next().filter(|c| matches!(c, '"' | '\''));
            match q {
                Some(q) => {
                    let e = r[1..].find(q).map_or(r.len(), |e| e + 1);
                    v = &r[1..e];
                    rest = r.get(e + 1..).unwrap_or("");
                }
                None => {
                    let e = r.find(char::is_whitespace).unwrap_or(r.len());
                    v = &r[..e];
                    rest = &r[e..];
                }
            }
        } else if e == 0 {
            // Something that is no name at all.
            rest = rest.get(rest.chars().next().map_or(0, char::len_utf8)..).unwrap_or("");
        }
        out.push((key, entities(v)));
    }
    (name, closes, out)
}
/// The end of a tag: a `>` that is not within quotes.
fn tag_end(s: &str) -> Option<usize> {
    let mut q = None;
    // No tag is longer than that. Without an end every one of them would be looked for through all of the page.
    let s = &s[..s.char_indices().nth(20_000).map_or(s.len(), |c| c.0)];
    for (i, c) in s.char_indices() {
        match (q, c) {
            (None, '>') => return Some(i),
            (None, '"' | '\'') if s[..i].trim_end().ends_with('=') => q = Some(c),
            (Some(x), c) if x == c => q = None,
            _ => {}
        }
    }
    // Quotes that never end would swallow the rest.
    s.find('>')
}

#[derive(Default)]
struct Page {
    out: Vec<Block>,
    now: String,
    links: Vec<(String, String)>,
    /// The link that is open: where it leads, and where its text begins.
    link: Option<(String, usize)>,
}
impl Page {
    fn put(&mut self, t: &str) {
        for c in entities(t).chars().filter(|c| !unseen(*c)) {
            if c.is_whitespace() || c.is_control() {
                if !self.now.is_empty() && !self.now.ends_with([' ', '\n']) {
                    self.now.push(' ');
                }
            } else {
                self.now.push(c);
            }
        }
    }
    fn close_link(&mut self) {
        if let Some((u, from)) = self.link.take() {
            let label = line(self.now.get(from..).unwrap_or(""));
            if !label.is_empty() && web(&u) {
                self.links.push((label, u));
            }
        }
    }
    fn end(&mut self) {
        let open = self.link.as_ref().map(|l| l.0.clone());
        self.close_link();
        let text = std::mem::take(&mut self.now).trim().to_string();
        let links = std::mem::take(&mut self.links);
        if !text.is_empty() {
            self.out.push(Block { text, links });
        }
        self.link = open.map(|u| (u, 0));
    }
}
/// The text of a page and its links, and whether it has pictures. Styles, scripts and whatever is hidden are left out.
pub fn html(s: &str) -> (Vec<Block>, bool) {
    let mut p = Page::default();
    let mut pictures = false;
    let mut rest = s;
    // The element that hides everything in it, and how many of the same name are open in there.
    let mut hidden: Option<(String, usize)> = None;
    while let Some(i) = rest.find('<') {
        if hidden.is_none() {
            p.put(&rest[..i]);
        }
        rest = &rest[i..];
        if rest.starts_with("<!--") {
            rest = rest.find("-->").map_or("", |e| &rest[e + 3..]);
            continue;
        }
        let real = rest[1..].starts_with(|c: char| c.is_ascii_alphabetic() || matches!(c, '/' | '!' | '?'));
        let Some(e) = tag_end(&rest[1..]).filter(|_| real) else {
            if hidden.is_none() {
                p.put("<");
            }
            rest = &rest[1..];
            continue;
        };
        let (name, closes, about) = tag(&rest[1..1 + e]);
        let empty = rest[..e + 1].ends_with('/');
        rest = &rest[e + 2..];
        if let Some((h, n)) = &mut hidden {
            if *h == name {
                match (closes, *n) {
                    (true, 0) => hidden = None,
                    (true, _) => *n -= 1,
                    _ => *n += !empty as usize,
                }
            }
            continue;
        }
        let get = |k: &str| about.iter().find(|a| a.0 == k).map_or("", |a| a.1.as_str());
        let style: String = get("style").to_ascii_lowercase().chars().filter(|c| !c.is_whitespace()).collect();
        let single = matches!(name.as_str(), "br" | "img" | "hr" | "meta" | "link" | "input" | "wbr" | "col" | "area" | "base" | "source");
        if !closes && !empty && !single && (matches!(name.as_str(), "style" | "script" | "head" | "title" | "select" | "svg" | "noscript" | "template" | "object" | "iframe") || style.contains("display:none") || style.contains("visibility:hidden") || style.contains("mso-hide:all")) {
            hidden = Some((name, 0));
            continue;
        }
        match name.as_str() {
            "a" => {
                p.close_link();
                if !closes && !get("href").is_empty() {
                    p.link = Some((get("href").trim().to_string(), p.now.len()));
                }
            }
            "img" => {
                pictures |= !get("src").starts_with("cid:") && get("width") != "1" && get("height") != "1";
                // A button that is only a picture has at least its name.
                if p.link.is_some() && !get("alt").trim().is_empty() {
                    p.put(get("alt"));
                }
            }
            "br" => {
                while p.now.ends_with(' ') {
                    p.now.pop();
                }
                if !p.now.is_empty() && !p.now.ends_with("\n\n") {
                    p.now.push('\n');
                }
            }
            "td" | "th" => p.put(" "),
            "li" if !closes => {
                p.end();
                p.put("\u{2022} ");
            }
            "p" | "div" | "tr" | "table" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "ul" | "ol" | "li" | "blockquote" | "hr" | "section" | "article" | "header" | "footer" | "pre" | "body" | "center" | "address" => p.end(),
            _ => {}
        }
    }
    if hidden.is_none() {
        p.put(rest);
    }
    p.end();
    p.out.retain(|b| b.text != "\u{2022}");
    (p.out, pictures)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn texts(c: &Content) -> Vec<&str> {
        c.blocks.iter().map(|b| b.text.as_str()).collect()
    }
    #[test]
    fn encodings_come_back() {
        for t in ["", "a", "ab", "abc", "Grüße, 世界"] {
            assert_eq!(unbase64(base64(t.as_bytes()).as_bytes()), t.as_bytes());
        }
        assert_eq!(unquote(b"caf=C3=A9 =\r\nau lait=", false), "café au lait".as_bytes());
        assert_eq!(unquote(b"1=1 a_b", false), b"1=1 a_b");
        assert_eq!(text("windows-1252", b"\x93Hi\x94 \x80"), "“Hi” €");
        assert_eq!(text("utf-8", b"na\xc3\xafve\xc3"), "naïve");
    }
    #[test]
    fn encoded_words_in_a_subject() {
        assert_eq!(words(b"=?UTF-8?B?R3LDvMOfZQ==?= from =?utf-8?q?M=C3=BCnchen_now?="), "Grüße from München now");
        // One letter cut in two, and white space between two words that is none.
        assert_eq!(words(b"=?utf-8?q?caf=C3?= =?utf-8?q?=A9!?="), "café!");
        assert_eq!(words(b"50% off =? really ?="), "50% off =? really ?=");
        // Nothing that turns the text around, or that goes on in another line.
        assert_eq!(words("evil\u{202e}gpj.exe\r\n x".as_bytes()), "evilgpj.exe x");
    }
    #[test]
    fn finds_the_text_among_the_parts() {
        let m = b"Subject: x\r\nContent-Type: multipart/mixed; boundary=\"a;b\"\r\n\r\nnobody reads this\r\n--a;b\r\nContent-Type: multipart/alternative; boundary=in\r\n\r\n--in\r\nContent-Type: text/plain; charset=utf-8\r\n\r\nplain\r\n--in\r\nContent-Type: text/html; charset=utf-8\r\nContent-Transfer-Encoding: quoted-printable\r\n\r\n<p>Hello <b>Ann</b></p><p>See=20<a href=3D\"https://x.org/1?a=3D1&amp;b=3D2\">the page</a></p>\r\n--in--\r\n--a;b\r\nContent-Type: application/pdf; name=\"plan.pdf\"\r\nContent-Disposition: attachment; filename*=utf-8''pl%C3%A4n.pdf\r\n\r\nxx\r\n--a;b--\r\n";
        let (h, b) = headers(m);
        let c = content(&h, b);
        assert_eq!(texts(&c), ["Hello Ann", "See the page"]);
        assert_eq!(c.blocks[1].links, [("the page".to_string(), "https://x.org/1?a=1&b=2".to_string())]);
        assert_eq!(c.files, ["plän.pdf"]);
        assert_eq!(preview(&c), "Hello Ann See the page");
        // Cut off somewhere, it is still what there is of it.
        for n in 0..m.len() {
            let (h, b) = headers(&m[..n]);
            content(&h, b);
        }
    }
    #[test]
    fn a_page_without_what_nobody_sees() {
        let (b, pictures) = html("<html><head><title>T</title><style>p{color:red}</style></head><body><div style=\"DISPLAY: none; x\">pre<div>header</div></div><!-- <p>no</p> --><table><tr><td>Total</td><td>&#36;5&nbsp;&hellip;</td></tr></table>a &lt; b<br>next &zwnj;&#847; line<ul><li>one<li>two</ul><script>alert('<p>x</p>')</script><img src='http://t/x.png'><a href='javascript:x()'>bad</a> <a href=\"https://e.org\"><img alt='Shop now'></a>1 < 2</body>");
        assert!(pictures);
        assert_eq!(b.iter().map(|b| b.text.as_str()).collect::<Vec<_>>(), ["Total $5 …", "a < b\nnext line", "• one", "• two", "bad Shop now1 < 2"]);
        assert_eq!(b[4].links, [("Shop now".to_string(), "https://e.org".to_string())]);
    }
    #[test]
    fn links_say_where_they_really_lead() {
        assert_eq!(host("https://www.example.com/a?b"), "example.com");
        assert_eq!(host("https://bank.com@evil.org/x"), "evil.org");
        assert!(web("https://a.b") && !web("javascript:alert(1)") && !web("file:///c:/x") && !web("ms-settings:x") && !web("https://a b"));
        assert_eq!(plain("Look: https://a.org/x.\n\nBye")[0].links, [("a.org".to_string(), "https://a.org/x".to_string())]);
    }
    #[test]
    fn nonsense_does_no_harm() {
        let mut x = 7u32;
        for n in 0..3000 {
            let b: Vec<u8> = (0..n % 90)
                .map(|_| {
                    x = x.wrapping_mul(1103515245).wrapping_add(12345);
                    {
                        let all = b"<>&;=?\"'/- \r\nabx#1:\xc3\xa9";
                        all[(x >> 16) as usize % all.len()]
                    }
                })
                .collect();
            let (h, r) = headers(&b);
            content(&h, r);
            words(&b);
            html(&String::from_utf8_lossy(&b));
            kind(&b);
        }
    }
}
