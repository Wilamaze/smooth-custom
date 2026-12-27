//! Notes. Each is a text file that can be read without this program: the first line is its title, `[ ]` begins
//! something to tick off, `- ` a point and `# ` a heading. A folder is a notebook.
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    #[default]
    Text,
    Todo(bool),
    Point,
    Head,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Line {
    pub kind: Kind,
    pub text: String,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    /// The name of its file, without the ending.
    pub id: String,
    pub book: String,
    pub title: String,
    pub lines: Vec<Line>,
    /// Seconds since 1970, UTC.
    pub changed: i64,
}

/// What a line begins with, and the rest of it.
pub fn line(s: &str) -> Line {
    let t = s.trim_end_matches(['\r', '\n']);
    for (mark, kind) in [("[ ] ", Kind::Todo(false)), ("[] ", Kind::Todo(false)), ("[x] ", Kind::Todo(true)), ("[X] ", Kind::Todo(true)), ("- ", Kind::Point), ("* ", Kind::Point), ("# ", Kind::Head)] {
        if let Some(rest) = t.strip_prefix(mark) {
            return Line { kind, text: rest.into() };
        }
        // Without anything after it the space at its end is gone in some editors.
        if t == mark.trim_end() && mark.len() > 2 {
            return Line { kind, text: String::new() };
        }
    }
    Line { kind: Kind::Text, text: t.into() }
}
impl Line {
    pub fn plain(&self) -> String {
        let mark = match self.kind {
            Kind::Text => "",
            Kind::Todo(false) => "[ ] ",
            Kind::Todo(true) => "[x] ",
            Kind::Point => "- ",
            Kind::Head => "# ",
        };
        format!("{mark}{}", self.text)
    }
}

impl Note {
    pub fn new(utc: i64, book: &str) -> Note {
        Note { id: utc.to_string(), book: book.into(), title: String::new(), lines: vec![Line::default()], changed: utc }
    }
    pub fn read(id: &str, book: &str, text: &str, changed: i64) -> Note {
        let text = text.trim_start_matches('\u{feff}');
        let mut l = text.lines();
        let title = l.next().unwrap_or("").trim_start_matches("# ").to_string();
        let mut lines: Vec<Line> = l.map(line).collect();
        // The empty line below the title is only there to be looked at.
        if lines.len() > 1 && lines[0] == Line::default() {
            lines.remove(0);
        }
        if lines.is_empty() {
            lines.push(Line::default());
        }
        Note { id: id.into(), book: book.into(), title, lines, changed }
    }
    pub fn text(&self) -> String {
        let body: Vec<String> = self.lines.iter().map(Line::plain).collect();
        format!("{}\n\n{}\n", self.title, body.join("\n").trim_end())
    }
    pub fn is_empty(&self) -> bool {
        self.title.trim().is_empty() && self.lines.iter().all(|l| l.text.trim().is_empty())
    }
    /// Done and all, of what can be ticked off.
    pub fn done(&self) -> (usize, usize) {
        let n = |want: fn(&Kind) -> bool| self.lines.iter().filter(|l| want(&l.kind)).count();
        (n(|k| *k == Kind::Todo(true)), n(|k| matches!(k, Kind::Todo(_))))
    }
    /// The first words below the title.
    pub fn glance(&self) -> &str {
        self.lines.iter().map(|l| l.text.trim()).find(|t| !t.is_empty()).unwrap_or("")
    }
    pub fn has(&self, words: &[String]) -> bool {
        let all = format!("{}\n{}\n{}", self.title, self.book, self.lines.iter().map(|l| l.text.as_str()).collect::<Vec<_>>().join("\n")).to_lowercase();
        words.iter().all(|w| all.contains(w.as_str()))
    }
    /// Enter was pressed in line `i`, with that much of it before the caret. Returns the line to go on in.
    pub fn split(&mut self, i: usize, before: &str, after: &str) -> usize {
        let kind = self.lines[i].kind;
        if before.is_empty() && after.is_empty() && kind != Kind::Text {
            // Twice Enter ends a list.
            self.lines[i].kind = Kind::Text;
            return i;
        }
        self.lines[i].text = before.into();
        let kind = match kind {
            Kind::Todo(_) => Kind::Todo(false),
            Kind::Point => Kind::Point,
            _ => Kind::Text,
        };
        self.lines.insert(i + 1, Line { kind, text: after.into() });
        i + 1
    }
    /// Backspace at the start of line `i`. Returns the line and the place in it to go on at.
    pub fn join(&mut self, i: usize) -> (usize, usize) {
        if self.lines[i].kind != Kind::Text {
            self.lines[i].kind = Kind::Text;
            return (i, 0);
        }
        if i == 0 {
            return (0, 0);
        }
        let l = self.lines.remove(i);
        let at = self.lines[i - 1].text.chars().count();
        self.lines[i - 1].text.push_str(&l.text);
        (i - 1, at)
    }
}

/// A name that can be a folder.
pub fn book_name(s: &str) -> String {
    let s: String = s.chars().map(|c| if c.is_control() || r#"<>:"/\|?*"#.contains(c) { ' ' } else { c }).collect();
    s.split_whitespace().collect::<Vec<_>>().join(" ").trim_matches(['.', ' ', '_']).chars().take(40).collect()
}
fn path(dir: &Path, n: &Note) -> PathBuf {
    let d = if n.book.is_empty() { dir.to_path_buf() } else { dir.join(&n.book) };
    d.join(format!("{}.txt", n.id))
}
/// All notes, the last changed one first.
pub fn load(dir: &Path) -> Vec<Note> {
    let mut out = vec![];
    let mut read = |d: &Path, book: &str| {
        for f in fs::read_dir(d).into_iter().flatten().flatten() {
            let p = f.path();
            if !p.extension().is_some_and(|e| e.eq_ignore_ascii_case("txt")) || f.metadata().map_or(true, |m| m.len() > 1 << 20) {
                continue;
            }
            let Ok(b) = fs::read(&p) else { continue };
            let at = f.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs() as i64);
            out.push(Note::read(&p.file_stem().unwrap_or_default().to_string_lossy(), book, &String::from_utf8_lossy(&b), at));
        }
    };
    read(dir, "");
    for d in fs::read_dir(dir).into_iter().flatten().flatten().filter(|d| d.path().is_dir()) {
        let name = d.file_name().to_string_lossy().into_owned();
        if !name.starts_with('_') {
            read(&d.path(), &name);
        }
    }
    out.sort_by_key(|n| std::cmp::Reverse(n.changed));
    out
}
pub fn save(dir: &Path, n: &Note) -> std::io::Result<()> {
    let p = path(dir, n);
    fs::create_dir_all(p.parent().unwrap_or(dir))?;
    crate::store::write_atomic(&p, n.text().replace('\n', "\r\n").as_bytes())
}
/// Put it into another notebook, on the disk as well.
pub fn shift(dir: &Path, n: &mut Note, book: &str) -> std::io::Result<()> {
    let old = path(dir, n);
    n.book = book.into();
    save(dir, n)?;
    if old != path(dir, n) && old.exists() {
        fs::remove_file(old)?;
    }
    Ok(())
}
/// Out of the way, but not gone: `_deleted` can be looked through by hand.
pub fn delete(dir: &Path, n: &Note) -> std::io::Result<()> {
    let old = path(dir, n);
    if !old.exists() {
        return Ok(());
    }
    let bin = dir.join("_deleted");
    fs::create_dir_all(&bin)?;
    fs::rename(old, bin.join(format!("{}.txt", n.id)))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_note_is_the_text_people_see() {
        let t = "Trip\n\nTrain at 8\n[x] tickets\n[ ] charger\n- a book\n# Later\n";
        let n = Note::read("1", "", t, 5);
        assert_eq!(n.title, "Trip");
        assert_eq!(n.lines.iter().map(|l| l.kind).collect::<Vec<_>>(), [Kind::Text, Kind::Todo(true), Kind::Todo(false), Kind::Point, Kind::Head]);
        assert_eq!((n.text().as_str(), n.done(), n.glance()), (t, (1, 2), "Train at 8"));
        assert!(n.has(&["book".into(), "trip".into()]) && !n.has(&["boat".into()]));
        for bad in ["", "\n", "\n\n\n", "x"] {
            assert!(!Note::read("1", "", bad, 0).lines.is_empty());
        }
    }
    #[test]
    fn enter_and_backspace() {
        let mut n = Note::read("1", "", "T\n\n[x] milk and eggs", 0);
        assert_eq!(n.split(0, "milk", " and eggs"), 1);
        assert_eq!(n.lines[1], Line { kind: Kind::Todo(false), text: " and eggs".into() });
        n.lines[1].text.clear();
        assert_eq!((n.split(1, "", ""), n.lines.len(), n.lines[1].kind), (1, 2, Kind::Text));
        n.lines[1].text = "!".into();
        assert_eq!(n.join(1), (0, 4));
        assert_eq!(n.lines[0].text, "milk!");
        assert_eq!((n.join(0), n.lines[0].kind, n.join(0)), ((0, 0), Kind::Text, (0, 0)));
    }
    #[test]
    fn on_the_disk() {
        let dir = std::env::temp_dir().join(format!("smooth-notes-{}", std::process::id()));
        let mut a = Note::new(100, "");
        (a.title, a.lines[0].text) = ("Żółw".into(), "one".into());
        save(&dir, &a).unwrap();
        shift(&dir, &mut a, &book_name(" Work: 2/3. ")).unwrap();
        let all = load(&dir);
        assert_eq!((all.len(), all[0].book.as_str(), all[0].title.as_str(), all[0].lines[0].text.as_str()), (1, "Work 2 3", "Żółw", "one"));
        delete(&dir, &a).unwrap();
        assert!(load(&dir).is_empty() && dir.join("_deleted/100.txt").exists());
        assert_eq!(book_name("_.."), "");
        fs::remove_dir_all(dir).unwrap();
    }
}
