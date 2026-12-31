//! What each version brought, in a few words and pictures, for the settings. The full list is in CHANGELOG.md.
use std::sync::OnceLock;

/// The pictures are asked for like icons, under this.
pub const PICTURE: &str = "story:";
/// All of them are twice as wide as high.
pub const SHAPE: f32 = 0.5;

/// One change: what it is called, what it does, and where it is found.
pub struct Change {
    pub title: &'static str,
    pub text: &'static str,
    pub place: &'static str,
}
pub enum Line {
    /// What the changes below it have in common, such as being new.
    Head(&'static str),
    Change(Change),
}
pub struct Version {
    /// `?` is no version, but what all of this is.
    pub number: &'static str,
    pub title: &'static str,
    pub date: &'static str,
    pub picture: Option<&'static str>,
    /// All of it in a sentence or two.
    pub about: &'static str,
    pub lines: Vec<Line>,
}

/// First what Smooth is, then the versions from the newest on.
pub fn all() -> &'static [Version] {
    static ALL: OnceLock<Vec<Version>> = OnceLock::new();
    ALL.get_or_init(|| {
        let mut v: Vec<Version> = vec![];
        for l in include_str!("story/notes.txt").lines().map(str::trim) {
            let three = |l: &'static str| {
                let mut p = l.splitn(3, '|').map(str::trim);
                std::array::from_fn::<_, 3, _>(|_| p.next().unwrap_or(""))
            };
            if let Some(l) = l.strip_prefix("# ") {
                let [number, title, date] = three(l);
                v.push(Version { number, title, date, picture: None, about: "", lines: vec![] });
            } else if let Some(x) = v.last_mut() {
                if let Some(p) = l.strip_prefix("> ") {
                    x.picture = Some(p);
                } else if let Some(t) = l.strip_prefix("= ") {
                    x.about = t;
                } else if let Some(t) = l.strip_prefix("@ ") {
                    x.lines.push(Line::Head(t));
                } else if let Some(l) = l.strip_prefix("- ") {
                    let [title, text, place] = three(l);
                    x.lines.push(Line::Change(Change { title, text, place }));
                }
            }
        }
        v
    })
}

pub fn picture(name: &str) -> Option<&'static [u8]> {
    Some(match name {
        "tour" => include_bytes!("story/tour.jpg"),
        "night" => include_bytes!("story/night.jpg"),
        "player" => include_bytes!("story/player.jpg"),
        "styles" => include_bytes!("story/styles.jpg"),
        "colours" => include_bytes!("story/colours.jpg"),
        "call" => include_bytes!("story/call.jpg"),
        "tools" => include_bytes!("story/tools.jpg"),
        "arrange" => include_bytes!("story/arrange.jpg"),
        "tiles" => include_bytes!("story/tiles.jpg"),
        "music" => include_bytes!("story/music.jpg"),
        "edges" => include_bytes!("story/edges.jpg"),
        "map" => include_bytes!("story/map.jpg"),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_version_is_there() {
        // A new version needs a few words here, too. Those of the original stand together.
        let changes = include_str!("../../../CHANGELOG.md");
        let known: Vec<&str> = changes.lines().filter_map(|l| l.strip_prefix("## ")).map(str::trim).filter(|v| !v.starts_with("0.") || *v == "0.6.0").collect();
        let told: Vec<&str> = all().iter().map(|v| v.number).collect();
        assert_eq!(told[0], "?");
        assert_eq!(told[1..], known[..]);
        assert_eq!(told[1], env!("CARGO_PKG_VERSION"));
    }
    #[test]
    fn each_says_something() {
        for v in all() {
            assert!(!v.title.is_empty() && (!v.lines.is_empty() || !v.about.is_empty()), "{}", v.number);
            for l in &v.lines {
                match l {
                    Line::Head(h) => assert!(["New", "Improved", "Fixed", "Removed"].contains(h), "{}: {h}", v.number),
                    // A whole sentence each, and not too long to be read.
                    Line::Change(c) => assert!(!c.title.is_empty() && c.title.len() < 50 && c.text.ends_with('.') && c.text.len() < 240, "{}: {}", v.number, c.title),
                }
            }
            if let Some(p) = v.picture {
                let b = picture(p).unwrap_or_else(|| panic!("no picture {p}"));
                assert!(b.starts_with(&[0xFF, 0xD8]) && b.len() < 150_000, "{p}");
            }
        }
        assert!(picture("nothing").is_none());
    }
}
