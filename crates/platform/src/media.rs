//! What is playing, from whichever app plays it.
use crate::image::{self, Pixels};
use crate::Post;
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Foundation::TypedEventHandler;
use windows::Media::Control::*;
use windows::Storage::Streams::*;

type Session = GlobalSystemMediaTransportControlsSession;
type Manager = GlobalSystemMediaTransportControlsSessionManager;

#[derive(Clone, Debug)]
pub struct Track {
    pub app: String,
    pub title: String,
    pub artist: String,
    pub cover: Option<Arc<Pixels>>,
    pub playing: bool,
    /// Seconds at the moment `at`.
    pub position: f64,
    pub duration: f64,
    pub at: Instant,
    pub can_next: bool,
    pub can_prev: bool,
    /// The player says that its position can be set. Some can do it without saying so.
    pub can_seek: bool,
    /// Where its time begins, for those that do not begin at zero.
    pub start: f64,
    /// It was told to go somewhere and has not, for so many times in a row.
    pub refused: u32,
    /// How many apps offer something to play.
    pub sources: usize,
    /// Everything else that plays or waits.
    pub others: Vec<Source>,
}
/// Something that plays, or waits to go on.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Source {
    pub key: u64,
    pub app: String,
    pub title: String,
    pub artist: String,
    pub playing: bool,
    /// It can be started and stopped from here. A tab cannot, when Windows knows only the last one of a browser.
    pub can: bool,
    pub can_prev: bool,
    pub can_next: bool,
}
impl Track {
    pub fn now(&self) -> f64 {
        let p = self.position + if self.playing { self.at.elapsed().as_secs_f64() } else { 0.0 };
        if self.duration > 0.0 {
            p.min(self.duration)
        } else {
            p
        }
    }
}
impl PartialEq for Track {
    fn eq(&self, o: &Self) -> bool {
        let same_cover = match (&self.cover, &o.cover) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (a, b) => a.is_none() && b.is_none(),
        };
        same_cover
            && (&self.app, &self.title, &self.artist, self.playing, self.duration, self.can_next, self.can_prev, self.can_seek, self.sources, self.refused)
                == (&o.app, &o.title, &o.artist, o.playing, o.duration, o.can_next, o.can_prev, o.can_seek, o.sources, o.refused)
            && self.others == o.others
            && (self.now() - o.now()).abs() < 1.5
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cmd {
    /// Sessions came or went; look again.
    Sessions,
    /// Something about the current one changed.
    Changed,
    /// Title or cover changed.
    Song,
    Toggle,
    Next,
    Prev,
    Seek(f64),
    /// Follow the next app that has something to play.
    Other,
    Players,
    /// The title of any of them changed.
    Titles,
    /// Somebody looks at the list: are the tabs from before still there?
    Look,
    Tab(u64, bool),
    /// Whether the slider of the player has moved the song.
    Moved(bool),
    Preview(u64, Button),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Button {
    Previous,
    Play,
    Pause,
    Next,
}

/// Window previews need only the transport state, even for players that are not current.
#[derive(Clone, Debug, PartialEq)]
pub struct Player {
    pub key: u64,
    pub app: String,
    pub playing: bool,
    pub can_play_pause: bool,
    pub can_prev: bool,
    pub can_next: bool,
}

struct Transport {
    key: u64,
    app: String,
    session: Session,
    token: i64,
    titles: i64,
}
impl Transport {
    fn new(key: u64, session: Session, tx: &Sender<Cmd>) -> Result<Self> {
        let app = session.SourceAppUserModelId()?.to_string();
        let (tx, tx2) = (tx.clone(), tx.clone());
        let titles = session.MediaPropertiesChanged(&TypedEventHandler::new(move |_, _| {
            let _ = tx2.send(Cmd::Titles);
            Ok(())
        }))?;
        let token = session.PlaybackInfoChanged(&TypedEventHandler::new(move |_, _| {
            let _ = tx.send(Cmd::Players);
            Ok(())
        }))?;
        Ok(Self { key, app, session, token, titles })
    }
    fn title(&self) -> (String, String) {
        let p = self.session.TryGetMediaPropertiesAsync().and_then(|a| a.join());
        p.map(|p| (p.Title().map(|t| t.to_string()).unwrap_or_default(), p.Artist().map(|t| t.to_string()).unwrap_or_default())).unwrap_or_default()
    }

    fn state(&self) -> Result<Player> {
        let info = self.session.GetPlaybackInfo()?;
        let c = info.Controls()?;
        let playing = info.PlaybackStatus()? == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing;
        Ok(Player {
            key: self.key,
            app: self.app.clone(),
            playing,
            can_play_pause: c.IsPlayPauseToggleEnabled()? || if playing { c.IsPauseEnabled()? } else { c.IsPlayEnabled()? },
            can_prev: c.IsPreviousEnabled()?,
            can_next: c.IsNextEnabled()?,
        })
    }

    fn press(&self, button: Button) -> Result<()> {
        let s = &self.session;
        let info = s.GetPlaybackInfo()?;
        let c = info.Controls()?;
        let playing = info.PlaybackStatus()? == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing;
        match button {
            Button::Previous if c.IsPreviousEnabled()? => {
                s.TrySkipPreviousAsync()?;
            }
            Button::Next if c.IsNextEnabled()? => {
                s.TrySkipNextAsync()?;
            }
            Button::Pause if playing && c.IsPauseEnabled()? => {
                s.TryPauseAsync()?;
            }
            Button::Play if !playing && c.IsPlayEnabled()? => {
                s.TryPlayAsync()?;
            }
            Button::Play | Button::Pause if playing == (button == Button::Pause) && c.IsPlayPauseToggleEnabled()? => {
                s.TryTogglePlayPauseAsync()?;
            }
            _ => {}
        }
        Ok(())
    }
}
impl Drop for Transport {
    fn drop(&mut self) {
        let _ = self.session.RemovePlaybackInfoChanged(self.token);
        let _ = self.session.RemoveMediaPropertiesChanged(self.titles);
    }
}

/// Windows knows only one player of each browser: the tab that was started last. This remembers the ones before.
#[derive(Default)]
struct Before {
    now: Vec<Source>,
    tabs: Vec<(Source, bool, Instant)>,
    next: u64,
}
impl Before {
    const KEPT: usize = 5;
    fn update(&mut self, new: Vec<Source>) {
        for was in &self.now {
            let gone = !new.iter().any(|n| n.app == was.app && n.title == was.title);
            // Without the browser there are no tabs.
            if gone && was.playing && !was.title.is_empty() && crate::tabs::browser(&was.app) && new.iter().any(|n| n.app == was.app) {
                self.next += 1;
                self.tabs.push((Source { key: self.next | 1 << 63, playing: false, can: false, can_prev: false, can_next: false, ..was.clone() }, false, Instant::now()));
            }
        }
        let known = |t: &Source| new.iter().any(|n| n.app == t.app) && !new.iter().any(|n| n.app == t.app && n.title == t.title);
        self.tabs.retain(|t| known(&t.0) && t.2.elapsed() < Duration::from_secs(6 * 3600));
        let mut i = 0;
        while i < self.tabs.len() {
            // The same one twice: the later one counts.
            let (a, b) = (self.tabs[i].0.app.clone(), self.tabs[i].0.title.clone());
            if self.tabs[i + 1..].iter().any(|t| t.0.app == a && t.0.title == b) || self.tabs.len() > Self::KEPT && i == 0 {
                self.tabs.remove(i);
            } else {
                i += 1;
            }
        }
        self.now = new;
    }
    fn found(&mut self, key: u64, there: bool) {
        if there {
            self.tabs.iter_mut().filter(|t| t.0.key == key).for_each(|t| t.1 = true);
        } else {
            self.tabs.retain(|t| t.0.key != key);
        }
    }
    /// All but the one that is shown large: of that app, with that title.
    fn others(&self, app: &str, title: &str) -> Vec<Source> {
        let tabs = self.tabs.iter().rev().filter(|t| t.1).map(|t| t.0.clone());
        self.now.iter().filter(|s| !s.title.is_empty()).cloned().chain(tabs).filter(|s| s.app != app || s.title != title).collect()
    }
}

const TICKS: f64 = 1e7;

fn cover(r: &IRandomAccessStreamReference) -> Option<Pixels> {
    let s = r.OpenReadAsync().ok()?.join().ok()?;
    let n = s.Size().ok()?;
    if n == 0 || n > 20_000_000 {
        return None;
    }
    let rd = DataReader::CreateDataReader(&s.GetInputStreamAt(0).ok()?).ok()?;
    rd.LoadAsync(n as u32).ok()?.join().ok()?;
    let mut b = vec![0u8; n as usize];
    rd.ReadBytes(&mut b).ok()?;
    image::decode(&b, 400).ok()
}

struct Watch {
    session: Session,
    tokens: [i64; 3],
}
impl Watch {
    fn new(session: Session, tx: &Sender<Cmd>) -> Result<Watch> {
        let send = |c: Cmd| {
            let tx = tx.clone();
            move || {
                let _ = tx.send(c);
                Ok(())
            }
        };
        let (a, b, c) = (send(Cmd::Song), send(Cmd::Changed), send(Cmd::Changed));
        let tokens = [
            session.MediaPropertiesChanged(&TypedEventHandler::new(move |_, _| a()))?,
            session.PlaybackInfoChanged(&TypedEventHandler::new(move |_, _| b()))?,
            session.TimelinePropertiesChanged(&TypedEventHandler::new(move |_, _| c()))?,
        ];
        Ok(Watch { session, tokens })
    }
}
impl Drop for Watch {
    fn drop(&mut self) {
        let _ = self.session.RemoveMediaPropertiesChanged(self.tokens[0]);
        let _ = self.session.RemovePlaybackInfoChanged(self.tokens[1]);
        let _ = self.session.RemoveTimelinePropertiesChanged(self.tokens[2]);
    }
}

fn read(s: &Session, song: &(String, String, Option<Arc<Pixels>>), sources: usize, others: Vec<Source>) -> Result<Track> {
    let i = s.GetPlaybackInfo()?;
    let c = i.Controls()?;
    let t = s.GetTimelineProperties()?;
    let playing = i.PlaybackStatus()? == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing;
    let start = t.StartTime()?.Duration as f64 / TICKS;
    let end = t.EndTime()?.Duration as f64 / TICKS - start;
    // The position is as old as its timestamp says.
    let stamp = t.LastUpdatedTime()?.UniversalTime as f64 / TICKS - 11_644_473_600.0;
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64());
    let age = if playing && stamp > 1e9 { (now - stamp).clamp(0.0, 6.0 * 3600.0) } else { 0.0 };
    Ok(Track {
        app: s.SourceAppUserModelId()?.to_string(),
        title: song.0.clone(),
        artist: song.1.clone(),
        cover: song.2.clone(),
        playing,
        position: (t.Position()?.Duration as f64 / TICKS - start + age).max(0.0),
        duration: end.max(0.0),
        at: Instant::now(),
        can_next: c.IsNextEnabled()?,
        can_prev: c.IsPreviousEnabled()?,
        can_seek: c.IsPlaybackPositionEnabled()? && end > 0.0,
        start,
        refused: 0,
        sources,
        others,
    })
}

/// A song that is moved with the slider of its player. Windows hears of it late, and until then what it says is old.
#[derive(Default)]
struct Pull {
    to: Option<(f64, Instant, String)>,
    /// How many are on their way.
    open: u32,
    refused: u32,
}
impl Pull {
    /// Nobody holds on to it for longer.
    const LONGEST: Duration = Duration::from_secs(12);
    fn begin(&mut self, to: f64, song: String) {
        self.to = Some((to, Instant::now(), song));
        self.open += 1;
    }
    fn end(&mut self, moved: bool) {
        self.open = self.open.saturating_sub(1);
        if moved {
            self.refused = 0;
        } else if self.open == 0 {
            (self.to, self.refused) = (None, self.refused + 1);
        }
    }
    fn apply(&mut self, t: &mut Track) {
        t.refused = self.refused;
        let Some((to, since, song)) = &self.to else { return };
        let now = to + if t.playing { since.elapsed().as_secs_f64() } else { 0.0 };
        let known = self.open == 0 && (t.now() - now).abs() < 3.0;
        if known || *song != t.title || since.elapsed() > Pull::LONGEST {
            self.to = None;
        } else {
            (t.position, t.at) = (now, Instant::now());
        }
    }
}

pub fn start(post: Post<Option<Track>>, post_players: Post<Vec<Player>>) -> Sender<Cmd> {
    let (tx, rx) = channel();
    let own = tx.clone();
    crate::util::thread("media", move || {
        let Ok(m) = Manager::RequestAsync().and_then(|a| a.join()) else { return };
        let send = own.clone();
        let _ = m.CurrentSessionChanged(&TypedEventHandler::new(move |_, _| {
            let _ = send.send(Cmd::Sessions);
            Ok(())
        }));
        let send = own.clone();
        let _ = m.SessionsChanged(&TypedEventHandler::new(move |_, _| {
            let _ = send.send(Cmd::Sessions);
            Ok(())
        }));
        let mut watch: Option<Watch> = None;
        let mut picked: Option<String> = None;
        let mut song = (String::new(), String::new(), None);
        let mut last: Option<Track> = None;
        let mut cmd = Cmd::Sessions;
        let mut transports = Vec::new();
        let mut players = Vec::new();
        let mut sequence = 0;
        let mut all: Vec<Session> = vec![];
        let mut check: Option<Instant> = None;
        let mut before = Before::default();
        let mut pull = Pull::default();
        loop {
            if check.is_some_and(|t| Instant::now() >= t) {
                (check, last) = (None, None);
            }
            if cmd == Cmd::Sessions {
                all = m.GetSessions().map(|v| v.into_iter().collect()).unwrap_or_default();
                // A stale preview click must never control a replacement session.
                transports = all
                    .iter()
                    .filter_map(|s| {
                        sequence += 1;
                        Transport::new(sequence, s.clone(), &own).ok()
                    })
                    .collect();
            }
            if let Cmd::Preview(key, button) = cmd {
                if let Some(p) = transports.iter().find(|p| p.key == key) {
                    let _ = p.press(button);
                }
            }
            if matches!(cmd, Cmd::Sessions | Cmd::Players) {
                let next: Vec<_> = transports.iter().filter_map(|p| p.state().ok()).collect();
                if players != next {
                    players = next;
                    post_players(players.clone());
                }
            }
            match cmd {
                Cmd::Look => {
                    let ask: Vec<Source> = before.tabs.iter().map(|t| t.0.clone()).collect();
                    let tx = own.clone();
                    if !ask.is_empty() {
                        crate::util::thread("tabs", move || {
                            for s in ask {
                                let _ = tx.send(Cmd::Tab(s.key, crate::tabs::there(&s.app, &s.title)));
                            }
                        });
                    }
                }
                Cmd::Tab(key, there) => before.found(key, there),
                Cmd::Sessions | Cmd::Players | Cmd::Titles | Cmd::Song => {
                    let new = transports.iter().map(|p| {
                        let ((title, artist), state) = (p.title(), p.state().ok());
                        Source { key: p.key, app: p.app.clone(), title, artist, playing: state.as_ref().is_some_and(|s| s.playing), can: state.as_ref().is_some_and(|s| s.can_play_pause), can_prev: state.as_ref().is_some_and(|s| s.can_prev), can_next: state.is_some_and(|s| s.can_next) }
                    });
                    before.update(new.collect());
                }
                _ => {}
            }
            let name = |s: &Session| s.SourceAppUserModelId().map(|h| h.to_string()).unwrap_or_default();
            if cmd == Cmd::Other && all.len() > 1 {
                let at = watch.as_ref().and_then(|w| all.iter().position(|s| name(s) == name(&w.session))).unwrap_or(0);
                picked = Some(name(&all[(at + 1) % all.len()]));
            }
            if matches!(cmd, Cmd::Sessions | Cmd::Other) || watch.is_none() {
                let chosen = picked.as_ref().and_then(|p| all.iter().find(|s| name(s) == *p).cloned()).or_else(|| m.GetCurrentSession().ok());
                let same = matches!((&watch, &chosen), (Some(w), Some(c)) if w.session == *c);
                if !same {
                    watch = chosen.and_then(|c| Watch::new(c, &own).ok());
                    cmd = Cmd::Song;
                }
            }
            if let Some(w) = &watch {
                let s = &w.session;
                let _ = match cmd {
                    Cmd::Toggle => s.TryTogglePlayPauseAsync().map(|_| ()),
                    Cmd::Next => s.TrySkipNextAsync().map(|_| ()),
                    Cmd::Prev => s.TrySkipPreviousAsync().map(|_| ()),
                    Cmd::Seek(t) if crate::scrub::needed(&name(s)) => {
                        let duration = last.as_ref().map_or(0.0, |l| l.duration);
                        pull.begin(t, song.0.clone());
                        let tx = own.clone();
                        crate::util::thread("scrub", move || {
                            let _ = tx.send(Cmd::Moved(crate::scrub::seek(t, duration).is_ok()));
                        });
                        Ok(())
                    }
                    Cmd::Moved(yes) => {
                        pull.end(yes);
                        last = None;
                        Ok(())
                    }
                    Cmd::Seek(t) => {
                        // Whatever comes of it is told a moment later: not every player says that it has moved.
                        check = Some(Instant::now() + Duration::from_millis(900));
                        let start = last.as_ref().map_or(0.0, |l| l.start);
                        s.TryChangePlaybackPositionAsync(((t + start) * TICKS) as i64).map(|_| ())
                    }
                    _ => Ok(()),
                };
                if cmd == Cmd::Song {
                    if let Ok(p) = s.TryGetMediaPropertiesAsync().and_then(|a| a.join()) {
                        let title = p.Title().map(|t| t.to_string()).unwrap_or_default();
                        let artist = p.Artist().map(|t| t.to_string()).unwrap_or_default();
                        let new = p.Thumbnail().ok().and_then(|t| cover(&t));
                        // Keep the same picture object when nothing changed, so nothing is redrawn.
                        let keep = song.0 == title && song.1 == artist && song.2.as_deref() == new.as_ref();
                        if !keep {
                            song = (title, artist, new.map(Arc::new));
                        }
                    }
                }
            } else {
                song = Default::default();
            }
            let now = watch.as_ref().and_then(|w| {
                // Windows gives another object for the same player every time one asks, so they cannot be compared.
                let mut t = read(&w.session, &song, all.len(), before.others(&name(&w.session), &song.0)).ok()?;
                if crate::scrub::needed(&t.app) {
                    pull.apply(&mut t);
                }
                Some(t)
            }).filter(|t| !t.title.is_empty());
            if now != last {
                last = now.clone();
                post(now);
            }
            let next = match check {
                Some(t) => rx.recv_timeout(t.saturating_duration_since(Instant::now())),
                None => rx.recv().map_err(|_| RecvTimeoutError::Disconnected),
            };
            cmd = match next {
                Ok(c) => c,
                Err(RecvTimeoutError::Timeout) => Cmd::Changed,
                Err(_) => break,
            };
            // Players announce every change several times over.
            while cmd == Cmd::Changed {
                match rx.try_recv() {
                    Ok(c) => cmd = c,
                    Err(_) => break,
                }
            }
        }
    });
    tx
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn holds_a_song_where_it_was_pulled() {
        let track = |position: f64, title: &str| Track {
            app: "AppleMusic".into(), title: title.into(), artist: String::new(), cover: None, playing: false, position, duration: 200.0, at: Instant::now(),
            can_next: true, can_prev: true, can_seek: false, start: 0.0, refused: 0, sources: 1, others: vec![],
        };
        let after = |p: &mut Pull, position, title| {
            let mut t = track(position, title);
            p.apply(&mut t);
            (t.position, t.refused)
        };
        let mut p = Pull::default();
        assert_eq!(after(&mut p, 10.0, "A"), (10.0, 0));
        p.begin(100.0, "A".into());
        assert_eq!(after(&mut p, 10.0, "A"), (100.0, 0));
        p.end(true);
        // It is there, only Windows does not know yet.
        assert_eq!(after(&mut p, 10.0, "A"), (100.0, 0));
        assert_eq!(after(&mut p, 101.0, "A"), (101.0, 0));
        assert_eq!(after(&mut p, 10.0, "A"), (10.0, 0));
        // It does not want to.
        p.begin(100.0, "A".into());
        p.end(false);
        assert_eq!(after(&mut p, 10.0, "A"), (10.0, 1));
        // Two in a hurry: the last one counts.
        p.begin(50.0, "A".into());
        p.begin(100.0, "A".into());
        p.end(false);
        assert_eq!(after(&mut p, 10.0, "A"), (100.0, 1));
        p.end(true);
        assert_eq!(after(&mut p, 100.0, "A"), (100.0, 0));
        // Another song begins at its beginning.
        p.begin(100.0, "A".into());
        assert_eq!(after(&mut p, 0.0, "B"), (0.0, 0));
    }
    #[test]
    fn remembers_the_tabs_before() {
        let s = |key, app: &str, title: &str, playing| Source { key, app: app.into(), title: title.into(), artist: String::new(), playing, can: true, ..Default::default() };
        let titles = |b: &Before, k: u64| b.others(if k % 2 == 1 { "Apple" } else { "MSEdge" }, b.now.iter().find(|s| s.key == k).map_or("", |s| s.title.as_str())).into_iter().map(|s| s.title).collect::<Vec<_>>();
        let mut b = Before::default();
        b.update(vec![s(1, "Apple", "Song", true), s(2, "MSEdge", "Video", true)]);
        assert_eq!(titles(&b, 1), ["Video"]);
        // Something is started in another tab. The first one is there once it was looked for.
        b.update(vec![s(1, "Apple", "Song", true), s(2, "MSEdge", "Stream", true)]);
        assert_eq!(titles(&b, 1), ["Stream"]);
        let key = b.tabs[0].0.key;
        b.found(key, true);
        assert_eq!(titles(&b, 1), ["Stream", "Video"]);
        assert_eq!(titles(&b, 2), ["Song", "Video"]);
        // The next song of a player that is no browser is not another player.
        b.update(vec![s(3, "Apple", "Next song", true), s(4, "MSEdge", "Stream", true)]);
        assert_eq!(titles(&b, 3), ["Stream", "Video"]);
        // Back to the first: then it is not a second time in the list, and the other one takes its place.
        b.update(vec![s(4, "MSEdge", "Video", true)]);
        let key = b.tabs[0].0.key;
        assert!(titles(&b, 4).is_empty());
        b.found(key, true);
        assert_eq!(titles(&b, 4), ["Stream"]);
        // It was closed; the browser was closed.
        b.found(key, false);
        assert!(titles(&b, 4).is_empty());
        b.update(vec![s(4, "MSEdge", "A", true)]);
        b.update(vec![]);
        assert!(b.tabs.is_empty());
        for i in 0..20 {
            b.update(vec![s(4, "MSEdge", &i.to_string(), true)]);
        }
        assert!(b.tabs.len() <= Before::KEPT + 1);
    }
}
