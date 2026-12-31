//! A single-line text field without the drawing. Positions count characters, not bytes.

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Preedit {
    /// Text being composed by an input method, shown inline at the caret.
    pub text: String,
    /// Caret position inside `text`, in characters.
    pub cursor: usize,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct TextBox {
    pub text: String,
    pub caret: usize,
    /// The other end of the selection.
    pub anchor: usize,
    /// Active input-method composition, not yet committed to `text`.
    pub preedit: Option<Preedit>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Move {
    Left,
    Right,
    WordLeft,
    WordRight,
    Start,
    End,
}

impl TextBox {
    pub fn new(text: &str) -> Self {
        let n = text.chars().count();
        Self { text: text.into(), caret: n, anchor: n, preedit: None }
    }
    pub fn len(&self) -> usize {
        self.text.chars().count()
    }
    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
    }
    pub fn composing(&self) -> bool {
        self.preedit.as_ref().is_some_and(|p| !p.text.is_empty())
    }
    pub fn set(&mut self, text: &str) {
        *self = Self::new(text);
    }
    pub fn selection(&self) -> (usize, usize) {
        (self.caret.min(self.anchor), self.caret.max(self.anchor))
    }
    pub fn selected(&self) -> String {
        let (a, b) = self.selection();
        self.text.chars().skip(a).take(b - a).collect()
    }
    /// The text before a position, for measuring.
    pub fn before(&self, at: usize) -> String {
        self.text.chars().take(at).collect()
    }
    /// Text as it should be drawn, with any active composition inserted at the caret.
    pub fn display_text(&self) -> String {
        let Some(p) = self.preedit.as_ref().filter(|p| !p.text.is_empty()) else {
            return self.text.clone();
        };
        let tail: String = self.text.chars().skip(self.caret).collect();
        self.before(self.caret) + &p.text + &tail
    }
    /// Caret position inside `display_text()`, in characters.
    pub fn display_caret(&self) -> usize {
        match self.preedit.as_ref().filter(|p| !p.text.is_empty()) {
            Some(p) => self.caret + p.cursor.min(p.text.chars().count()),
            None => self.caret,
        }
    }
    /// Character range of the active composition inside `display_text()`.
    pub fn preedit_range(&self) -> Option<(usize, usize)> {
        let p = self.preedit.as_ref().filter(|p| !p.text.is_empty())?;
        Some((self.caret, self.caret + p.text.chars().count()))
    }
    fn clean_line(s: &str) -> String {
        s.trim_end_matches(['\r', '\n']).replace("\r\n", " ").chars().map(|c| if c.is_control() { ' ' } else { c }).collect()
    }
    /// Update the inline input-method composition. An empty string clears it.
    pub fn set_preedit(&mut self, s: &str, cursor: usize) {
        let clean = Self::clean_line(s);
        if clean.is_empty() {
            self.preedit = None;
            return;
        }
        let (a, b) = self.selection();
        if a != b {
            self.replace(a, b, "");
        }
        let n = clean.chars().count();
        self.preedit = Some(Preedit { text: clean, cursor: cursor.min(n) });
    }
    /// Commit composed text from an input method and end the composition.
    pub fn commit_preedit(&mut self, s: &str) {
        self.preedit = None;
        if !s.is_empty() {
            self.insert(s);
        }
    }
    pub fn end_preedit(&mut self) {
        self.preedit = None;
    }
    fn replace(&mut self, a: usize, b: usize, with: &str) {
        let tail: String = self.text.chars().skip(b).collect();
        self.text = self.before(a) + with + &tail;
        self.caret = a + with.chars().count();
        self.anchor = self.caret;
        self.preedit = None;
    }
    pub fn insert(&mut self, s: &str) {
        // One line only: pasted line breaks become spaces.
        let clean = Self::clean_line(s);
        let (a, b) = self.selection();
        // Nothing that is typed here is longer; a whole log pasted by mistake is.
        const MOST: usize = 2000;
        let clean: String = clean.chars().take(MOST.saturating_sub(self.len() - (b - a))).collect();
        self.replace(a, b, &clean);
    }
    /// The same with its line breaks, for a field with more than one line.
    pub fn insert_lines(&mut self, s: &str) {
        const MOST: usize = 20_000;
        let (a, b) = self.selection();
        let clean: String = s.replace("\r\n", "\n").chars().filter(|c| *c == '\n' || !c.is_control()).take(MOST.saturating_sub(self.len() - (b - a))).collect();
        self.replace(a, b, &clean);
    }
    fn to(&self, m: Move) -> usize {
        let c: Vec<char> = self.text.chars().collect();
        let mut i = self.caret;
        match m {
            Move::Left => i.saturating_sub(1),
            Move::Right => (i + 1).min(c.len()),
            Move::Start => 0,
            Move::End => c.len(),
            Move::WordLeft => {
                while i > 0 && c[i - 1].is_whitespace() {
                    i -= 1;
                }
                while i > 0 && !c[i - 1].is_whitespace() {
                    i -= 1;
                }
                i
            }
            Move::WordRight => {
                while i < c.len() && !c[i].is_whitespace() {
                    i += 1;
                }
                while i < c.len() && c[i].is_whitespace() {
                    i += 1;
                }
                i
            }
        }
    }
    pub fn go(&mut self, m: Move, select: bool) {
        self.preedit = None;
        let (a, b) = self.selection();
        self.caret = match m {
            // Arrow keys drop a selection at its edge.
            Move::Left if !select && a != b => a,
            Move::Right if !select && a != b => b,
            _ => self.to(m),
        };
        if !select {
            self.anchor = self.caret;
        }
    }
    pub fn place(&mut self, at: usize, select: bool) {
        self.preedit = None;
        self.caret = at.min(self.len());
        if !select {
            self.anchor = self.caret;
        }
    }
    pub fn select_all(&mut self) {
        self.preedit = None;
        (self.anchor, self.caret) = (0, self.len());
    }
    /// Delete the selection, or what `m` jumps over.
    pub fn delete(&mut self, m: Move) {
        self.preedit = None;
        let (a, b) = self.selection();
        if a != b {
            return self.replace(a, b, "");
        }
        let t = self.to(m);
        self.replace(t.min(self.caret), t.max(self.caret), "");
    }
}

/// Where the lines of a text begin and end when it is this wide, counted in letters. A line break belongs to no line, and
/// the space at the end of one that goes on does.
pub fn wrap(text: &str, width: f32, measure: impl Fn(&str) -> f32) -> Vec<(usize, usize)> {
    let mut out = vec![];
    let mut at = 0;
    for l in text.split('\n') {
        let (mut from, mut now) = (at, 0.0);
        for w in l.split_inclusive(' ') {
            let k = w.chars().count();
            let word = measure(w.trim_end());
            if now > 0.0 && now + word > width {
                out.push((from, at));
                (from, now) = (at, 0.0);
            }
            if word > width {
                // Longer than a line, such as an address: wherever it has to be.
                let mut b = [0; 4];
                for c in w.chars() {
                    let x = measure(c.encode_utf8(&mut b));
                    if now > 0.0 && now + x > width {
                        out.push((from, at));
                        (from, now) = (at, 0.0);
                    }
                    now += x;
                    at += 1;
                }
                continue;
            }
            // Spaces are measured with the word, for alone they have no width.
            now += measure(&format!("{}.", w)) - measure(".");
            at += k;
        }
        out.push((from, at));
        at += 1;
    }
    out
}
/// The line a place is in. At the seam of two it is the later one.
pub fn line_of(lines: &[(usize, usize)], at: usize) -> usize {
    lines.iter().rposition(|l| l.0 <= at).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn long_text_goes_on_in_the_next_line() {
        let w = |t: &str, k: f32| wrap(t, k, |s| s.chars().count() as f32);
        assert_eq!(w("", 5.0), [(0, 0)]);
        assert_eq!(w("ab cd ef", 5.0), [(0, 6), (6, 8)]);
        assert_eq!(w("ab\n\ncd", 5.0), [(0, 2), (3, 3), (4, 6)]);
        assert_eq!(w("a abcdefg", 3.0), [(0, 2), (2, 5), (5, 8), (8, 9)]);
        for t in ["ab cd  ef gh\nżółw i coś", "   ", "abcdefghij kl"] {
            let l = w(t, 4.0);
            // Every letter is in one line, and none in two.
            let all: usize = l.iter().map(|l| l.1 - l.0).sum();
            assert_eq!(all + t.matches('\n').count(), t.chars().count(), "{t}");
        }
        let l = [(0, 6), (6, 8), (9, 9)];
        assert_eq!([0, 5, 6, 8, 9].map(|i| line_of(&l, i)), [0, 0, 1, 1, 2]);
        let mut t = TextBox::default();
        t.insert_lines("a\r\nb\u{7}");
        assert_eq!(t.text, "a\nb");
    }
    #[test]
    fn typing_and_deleting_polish() {
        let mut t = TextBox::default();
        for s in ["ż", "ó", "ł", "w", "\n"] {
            t.insert(s);
        }
        assert_eq!((t.text.as_str(), t.caret), ("żółw", 4));
        t.delete(Move::Left);
        t.go(Move::Start, false);
        t.delete(Move::Right);
        assert_eq!((t.text.as_str(), t.caret), ("ół", 0));
    }
    #[test]
    fn selections() {
        let mut t = TextBox::new("one two three");
        t.go(Move::WordLeft, true);
        assert_eq!(t.selected(), "three");
        t.insert("3");
        assert_eq!(t.text, "one two 3");
        t.select_all();
        t.go(Move::Left, false);
        assert_eq!((t.caret, t.selected().as_str()), (0, ""));
        t.go(Move::WordRight, false);
        assert_eq!(t.caret, 4);
        t.delete(Move::WordRight);
        assert_eq!(t.text, "one 3");
        t.insert("a\r\nb");
        assert_eq!(t.text, "one a b3");
    }
    #[test]
    fn ime_composition_and_commit() {
        let mut t = TextBox::new("明天看牙");
        t.place(2, false);
        t.set_preedit("xia'wu", 6);
        assert!(t.composing());
        assert_eq!(t.text, "明天看牙");
        assert_eq!(t.display_text(), "明天xia'wu看牙");
        assert_eq!(t.display_caret(), 8);
        assert_eq!(t.preedit_range(), Some((2, 8)));

        t.commit_preedit("下午");
        assert!(!t.composing());
        assert_eq!(t.text, "明天下午看牙");
        assert_eq!(t.display_text(), "明天下午看牙");
        assert_eq!(t.caret, 4);
        assert_eq!(t.preedit_range(), None);
    }
    #[test]
    fn ime_replaces_selection_and_clears_on_cancel() {
        let mut t = TextBox::new("hello world");
        t.go(Move::WordLeft, true);
        t.set_preedit("shi'jie", 3);
        assert_eq!(t.text, "hello ");
        assert_eq!(t.display_text(), "hello shi'jie");
        assert_eq!(t.display_caret(), 9);
        t.end_preedit();
        assert!(!t.composing());
        assert_eq!(t.display_text(), "hello ");
        t.set_preedit("", 0);
        assert!(!t.composing());
    }
}
