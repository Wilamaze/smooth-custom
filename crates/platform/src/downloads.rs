//! Looks at the Downloads folder for files a browser is still writing, and at the games Steam is loading. Only names and
//! sizes; no file is read, apart from Steam's own notes about a game.
use crate::Post;
use smooth_core::downloads::{shown, steam, unfinished, Download, Found, Tracker};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};
use windows::Win32::UI::Shell::FOLDERID_Downloads;

fn files(dir: &Path, out: &mut Vec<Found>) {
    for f in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let Some(name) = f.file_name().to_str().and_then(unfinished) else { continue };
        // What the folder knows about a file that is still open can be old.
        let Ok(m) = std::fs::metadata(f.path()) else { continue };
        if m.is_file() {
            out.push(Found {
                key: f.path().to_string_lossy().into_owned(),
                name: shown(&name),
                have: m.len(),
                total: None,
                place: dir.to_string_lossy().into_owned(),
                result: dir.join(&name).to_string_lossy().into_owned(),
            });
        }
    }
}
fn games(lib: &Path, out: &mut Vec<Found>) {
    // Steam has a folder there for every game it is loading.
    for f in std::fs::read_dir(lib.join("downloading")).into_iter().flatten().flatten() {
        let Some(id) = f.file_name().to_str().filter(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())).map(str::to_string) else { continue };
        let notes = lib.join(format!("appmanifest_{id}.acf"));
        if let Some((name, have, total)) = std::fs::read_to_string(&notes).ok().and_then(|t| steam(&t)) {
            out.push(Found { key: format!("steam:{id}"), name, have, total: Some(total), place: "steam://open/downloads".into(), result: notes.to_string_lossy().into_owned() });
        }
    }
}

/// Runs until the sender is dropped, and looks only after `true` was sent.
pub fn start(post: Post<Vec<Download>>) -> Sender<bool> {
    let (tx, rx) = channel();
    crate::util::thread("downloads", move || {
        let (began, mut on) = (Instant::now(), false);
        let (mut tracker, mut last) = (Tracker::default(), vec![]);
        let mut libs: (Option<Instant>, Vec<PathBuf>) = (None, vec![]);
        loop {
            let wait = if last.is_empty() { 4 } else { 1 };
            let told = if on { rx.recv_timeout(Duration::from_secs(wait)) } else { rx.recv().map_err(|_| RecvTimeoutError::Disconnected) };
            match told {
                Ok(v) => on = v,
                Err(RecvTimeoutError::Timeout) => {}
                Err(_) => return,
            }
            let mut seen = vec![];
            if on {
                if libs.0.is_none_or(|t| t.elapsed() > Duration::from_secs(300)) {
                    libs = (Some(Instant::now()), crate::apps::steam_dirs());
                }
                if let Some(d) = crate::apps::known_dir(&FOLDERID_Downloads) {
                    files(&d, &mut seen);
                }
                libs.1.iter().for_each(|l| games(l, &mut seen));
            } else {
                tracker = Tracker::default();
            }
            let now = tracker.look(seen, began.elapsed().as_secs_f64(), |p| Path::new(p).exists());
            if now != last {
                last = now.clone();
                post(now);
            }
        }
    });
    tx
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn finds_files_and_games() {
        let dir = std::env::temp_dir().join(format!("smooth-downloads-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("downloading/123")).unwrap();
        std::fs::create_dir_all(dir.join("folder.part")).unwrap();
        std::fs::write(dir.join("film.mp4.crdownload"), [0; 9]).unwrap();
        std::fs::write(dir.join("film.mp4"), [0; 3]).unwrap();
        std::fs::write(dir.join("appmanifest_123.acf"), "\"name\"\t\"Hades\"\n\"BytesToDownload\"\t\"10\"\n\"BytesDownloaded\"\t\"4\"\n").unwrap();
        let (mut a, mut b) = (vec![], vec![]);
        files(&dir, &mut a);
        games(&dir, &mut b);
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!((a.len(), a[0].name.as_str(), a[0].have, a[0].total), (1, "film.mp4", 9, None));
        assert_eq!((b.len(), b[0].name.as_str(), b[0].have, b[0].total), (1, "Hades", 4, Some(10)));
    }
}
