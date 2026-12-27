//! Choosing an emoji, a kaomoji or a GIF, and putting it where the user was writing.
use crate::app::{App, Tick};
use crate::jobs;
use crate::state::*;
use crate::surface::Place;
use crate::views::topic;
use smooth_compose::Bitmap;
use smooth_core::edit::TextBox;
use smooth_core::emoji;
use smooth_core::i18n::tr;
use smooth_platform::image::Pixels;
use windows::Win32::UI::Input::KeyboardAndMouse::*;

/// How many are remembered.
const RECENT: usize = 27;

impl App {
    pub fn open_picker(&mut self) {
        self.st.drafts.insert(Field::Emoji, TextBox::default());
        self.st.drafts.remove(&Field::GifKey);
        self.st.picker = Picker::default();
        self.picker_list();
        self.set_field(Some(Field::Emoji));
    }
    /// Nothing of it is needed any more.
    pub fn close_picker(&mut self) {
        self.st.picker = Picker::default();
        self.st.drafts.remove(&Field::GifKey);
        self.cancel(Tick::Film);
        self.cancel(Tick::Gifs);
        if self.to.gifs.take().is_some() {
            self.st.icons.borrow_mut().retain(|k, _| !k.starts_with(crate::icons::GIF));
            crate::icons::forget_gifs();
        }
    }
    /// Look up what there is to choose from, from its beginning.
    pub fn picker_list(&mut self) {
        let q = self.st.draft(Field::Emoji).trim().to_string();
        let cfg = &self.st.cfg.emoji;
        let p = &mut self.st.picker;
        (p.split, p.selected, p.failed, p.film, p.moving) = (0, 0, None, None, None);
        match p.tab {
            Shelf::Emoji if q.is_empty() => {
                let recent: &[String] = if p.group == 0 { &cfg.recent } else { &[] };
                p.split = recent.len();
                let group = p.group.saturating_sub(1);
                p.found = recent.iter().cloned().chain(emoji::all().iter().filter(|e| e.group == group).map(|e| e.toned(cfg.tone))).collect();
            }
            Shelf::Emoji => p.found = emoji::find(&q).into_iter().map(|e| e.toned(cfg.tone)).collect(),
            Shelf::Faces => {
                p.found = emoji::faces(&q).into_iter().map(str::to_string).collect();
                if q.is_empty() {
                    // The ones that are used come first.
                    let mine = &cfg.faces;
                    p.found.sort_by_key(|f| mine.iter().position(|m| m == f).unwrap_or(usize::MAX));
                }
            }
            Shelf::Gifs => {
                // What is there stays until something else comes.
                p.waiting = true;
                // Not with every letter.
                self.later(Tick::Gifs, if q.is_empty() { 0 } else { 400 });
            }
        }
        self.reveal = true;
        self.dirty |= topic::LISTS | topic::VIEW;
    }
    pub fn pick_tab(&mut self, t: Shelf) {
        if self.st.picker.tab != t {
            let p = &mut self.st.picker;
            (p.tab, p.gifs, p.found) = (t, vec![], vec![]);
            self.picker_list();
        }
        let f = if t == Shelf::Gifs && !self.st.has_gif_key() { Field::GifKey } else { Field::Emoji };
        self.set_field(Some(f));
    }
    pub fn pick_group(&mut self, g: usize) {
        self.st.picker.group = g;
        self.picker_list();
    }
    pub fn pick_tone(&mut self) {
        self.set(|c| c.emoji.tone = (c.emoji.tone + 1) % emoji::TONES);
        let at = self.st.picker.selected;
        self.picker_list();
        self.st.picker.selected = at;
    }

    // GIFs.

    /// Ask KLIPY. Only while its page is open, and only for what was typed there.
    pub fn ask_gifs(&mut self) {
        let q = self.st.draft(Field::Emoji).trim().to_string();
        if self.panel() != Some(&What::Emoji) || self.st.picker.tab != Shelf::Gifs || !self.st.has_gif_key() {
            return;
        }
        if !self.run.hands_off {
            jobs::gifs(&self.link, self.st.gif_key(), q);
        }
    }
    pub fn gifs_here(&mut self, q: String, found: Result<Vec<smooth_core::gif::Gif>, String>) {
        // Somebody has typed on, or gone elsewhere.
        if self.st.picker.tab != Shelf::Gifs || q != self.st.draft(Field::Emoji).trim() {
            return;
        }
        let p = &mut self.st.picker;
        p.waiting = false;
        match found {
            Ok(v) => {
                p.found = v.iter().map(|g| g.name.clone()).collect();
                (p.gifs, p.selected, p.failed, p.film, p.moving) = (v, 0, None, None, None);
            }
            Err(e) => p.failed = Some(e),
        }
        self.play_gif();
        self.reveal = true;
        self.dirty |= topic::LISTS;
    }
    /// The one that is chosen moves; the others wait.
    fn play_gif(&mut self) {
        let p = &mut self.st.picker;
        let url = p.gifs.get(p.selected).filter(|_| p.tab == Shelf::Gifs).map(|g| g.small.clone());
        // The pointer moves on it all the time.
        if p.moving == url {
            return;
        }
        (p.film, p.moving) = (None, url.clone());
        if let Some(url) = url.filter(|_| !self.motion.flight().is_zero()) {
            jobs::film(&self.link, url);
        }
    }
    pub fn film_here(&mut self, url: String, frames: Vec<(Pixels, u32)>) {
        let p = &mut self.st.picker;
        if frames.len() < 2 || p.gifs.get(p.selected).is_none_or(|g| g.small != url) {
            return;
        }
        let frames: Vec<_> = frames.into_iter().map(|(p, ms)| (Bitmap::new(p.w, p.h, p.bgra), ms)).collect();
        p.film = Some(Film { url, frames, at: 0 });
        self.after(Tick::Film, 0);
    }
    pub fn film_goes_on(&mut self) {
        let Some(f) = &mut self.st.picker.film else { return };
        f.at = (f.at + 1) % f.frames.len();
        let ms = f.frames[f.at].1.max(30);
        self.dirty |= topic::VIEW;
        self.after(Tick::Film, ms as u64);
    }
    /// The file to send is here.
    pub fn gif_here(&mut self, file: Option<String>) {
        if !std::mem::take(&mut self.st.picker.fetching) || self.panel() != Some(&What::Emoji) {
            return;
        }
        self.dirty |= topic::VIEW;
        match file {
            Some(f) => self.deliver(crate::clips::Give::Kind(smooth_core::stash::StashKind::Files(vec![f]))),
            None => self.say("That GIF did not come", "KLIPY did not answer. Try again in a moment"),
        }
    }

    // Choosing.

    fn choose_picked(&mut self, i: usize) {
        if i < self.st.picker.found.len() && i != self.st.picker.selected {
            self.st.picker.selected = i;
            self.dirty |= topic::VIEW;
        }
        self.play_gif();
    }
    /// The pointer has moved: what it is on is selected.
    pub fn point_picked(&mut self) {
        if self.panel() != Some(&What::Emoji) || self.shown.menu.is_some() {
            return;
        }
        let Some((h, slot, Some(place @ Place::Body(_)))) = self.hover else { return };
        if let Some(Act::Pick(i)) = self.screens.iter().find(|s| s.input == h).and_then(|s| s.spot(slot, place)).map(|(s, _)| s.act.clone()) {
            self.choose_picked(i);
        }
    }
    /// The keyboard in the list; `false` when the key means nothing there.
    pub fn picker_key(&mut self, k: VIRTUAL_KEY, ctrl: bool, shift: bool) -> bool {
        if self.panel() != Some(&What::Emoji) || self.focus.is_some() || self.shown.menu.is_some() {
            return false;
        }
        let p = &self.st.picker;
        if k == VK_TAB && ctrl {
            self.pick_tab([Shelf::Faces, Shelf::Gifs, Shelf::Emoji][p.tab as usize]);
            return true;
        }
        let (n, cols, at) = (p.found.len(), p.cols(), p.selected);
        if n == 0 {
            return false;
        }
        let to = match k {
            VK_LEFT if !ctrl && !shift => at.saturating_sub(1),
            VK_RIGHT if !ctrl && !shift => (at + 1).min(n - 1),
            VK_UP => up(at, cols, p.split),
            VK_DOWN => down(at, cols, p.split, n),
            VK_PRIOR => (0..5).fold(at, |at, _| up(at, cols, p.split)),
            VK_NEXT => (0..5).fold(at, |at, _| down(at, cols, p.split, n)),
            VK_HOME if ctrl => 0,
            VK_END if ctrl => n - 1,
            VK_RETURN => {
                self.act(if shift { Act::PickMore(at) } else { Act::Pick(at) }, self.keyboard());
                return true;
            }
            _ => return false,
        };
        self.choose_picked(to);
        self.reveal = true;
        true
    }
    pub fn pick_one(&mut self, i: usize) {
        self.choose_picked(i);
        if self.st.picker.tab == Shelf::Gifs {
            if let Some(g) = self.st.picker.gifs.get(i).filter(|_| !self.st.picker.fetching) {
                jobs::gif(&self.link, g.full.clone());
                self.st.picker.fetching = true;
                self.dirty |= topic::VIEW;
            }
            return;
        }
        self.gather(i);
        self.pick_done();
    }
    /// One more of several, or the address of a GIF.
    pub fn pick_more(&mut self, i: usize) {
        self.choose_picked(i);
        if self.st.picker.tab == Shelf::Gifs {
            if let Some(url) = self.st.picker.gifs.get(i).map(|g| g.full.clone()) {
                if self.copy(&url) {
                    self.say(tr("Copied"), "");
                }
            }
            return;
        }
        self.gather(i);
        self.dirty |= topic::VIEW;
    }
    fn gather(&mut self, i: usize) {
        let p = &mut self.st.picker;
        let Some(e) = p.found.get(i).cloned() else { return };
        // Enough for anybody, and not enough to flood a window.
        if p.gathered.chars().count() < 400 {
            if p.tab == Shelf::Faces && !p.gathered.is_empty() {
                p.gathered.push(' ');
            }
            p.gathered.push_str(&e);
        }
        p.used.retain(|u| u.1 != e);
        p.used.insert(0, (p.tab == Shelf::Faces, e));
    }
    pub fn pick_done(&mut self) {
        let p = &mut self.st.picker;
        let (text, used) = (std::mem::take(&mut p.gathered), std::mem::take(&mut p.used));
        if text.is_empty() {
            return;
        }
        self.set(|c| {
            for (face, e) in used.into_iter().rev() {
                let list = if face { &mut c.emoji.faces } else { &mut c.emoji.recent };
                list.retain(|x| *x != e);
                list.insert(0, e);
                list.truncate(RECENT);
            }
        });
        self.deliver(crate::clips::Give::Letters(text));
    }
    pub fn pick_clear(&mut self) {
        (self.st.picker.gathered, self.st.picker.used) = Default::default();
        self.dirty |= topic::VIEW;
    }
}

/// The one above, in a list whose first `split` stand for themselves.
fn up(at: usize, cols: usize, split: usize) -> usize {
    let (begin, col) = if at < split { (0, at % cols) } else { (split, (at - split) % cols) };
    if at >= begin + cols {
        at - cols
    } else if begin > 0 {
        // The last row of those before may be a short one.
        ((split - 1) / cols * cols + col).min(split - 1)
    } else {
        at
    }
}
fn down(at: usize, cols: usize, split: usize, n: usize) -> usize {
    let (begin, end) = if at < split { (0, split) } else { (split, n) };
    let col = (at - begin) % cols;
    if (at - begin) / cols < (end - begin - 1) / cols {
        (at + cols).min(end - 1)
    } else if end < n {
        (end + col).min(n - 1)
    } else {
        at
    }
}

impl Film {
    pub fn now(&self) -> std::rc::Rc<Bitmap> {
        self.frames[self.at.min(self.frames.len() - 1)].0.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn up_and_down_over_the_short_row() {
        // 0 1 2 / 3 | 4 5 6 / 7 8
        let d: Vec<_> = (0..9).map(|i| down(i, 3, 4, 9)).collect();
        assert_eq!(d, [3, 3, 3, 4, 7, 8, 8, 7, 8]);
        let u: Vec<_> = (0..9).map(|i| up(i, 3, 4)).collect();
        assert_eq!(u, [0, 1, 2, 0, 3, 3, 3, 4, 5]);
        let d: Vec<_> = (0..5).map(|i| down(i, 3, 0, 5)).collect();
        assert_eq!(d, [3, 4, 4, 3, 4]);
    }
}
