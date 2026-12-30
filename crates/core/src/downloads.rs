//! What is being downloaded: files that browsers have not finished yet, and games in Steam. From what lies on the disk
//! now and what lay there a moment ago follows how fast it goes, and whether it goes at all.

/// Something unfinished, as it lies on the disk.
#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    /// The same for the same download, whenever one looks.
    pub key: String,
    pub name: String,
    pub have: u64,
    /// Steam says how much there is to come; a browser keeps that to itself.
    pub total: Option<u64>,
    /// What to open: the folder, or a page of Steam.
    pub place: String,
    /// The file that is there when it is done.
    pub result: String,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Download {
    pub name: String,
    pub have: u64,
    pub total: Option<u64>,
    /// Bytes per second.
    pub speed: f64,
    pub done: bool,
    pub place: String,
    /// The file, once it is there.
    pub file: Option<String>,
}
impl Download {
    pub fn part(&self) -> Option<f32> {
        if self.done {
            return Some(1.0);
        }
        self.total.filter(|t| *t > 0).map(|t| (self.have as f64 / t as f64).clamp(0.0, 1.0) as f32)
    }
}

struct Known {
    found: Found,
    speed: f64,
    /// When it last became more, and what it was then.
    grew: Option<f64>,
    at: f64,
    done: Option<f64>,
}
/// Seconds without anything new after which a download no longer counts as one. Steam writes less often.
const STILL: f64 = 12.0;
const STILL_STEAM: f64 = 60.0;
/// Seconds for which something finished is still shown.
const STAYS: f64 = 8.0;

#[derive(Default)]
pub struct Tracker(Vec<Known>);
impl Tracker {
    /// Look again at `now`, in seconds. `there`: whether a finished file exists.
    pub fn look(&mut self, seen: Vec<Found>, now: f64, there: impl Fn(&str) -> bool) -> Vec<Download> {
        for k in &mut self.0 {
            if k.done.is_none() && !seen.iter().any(|s| s.key == k.found.key) {
                // Given up, or finished. One that never moved while we looked is not news.
                k.done = Some(if k.grew.is_some() && there(&k.found.result) { now } else { f64::MIN });
            }
        }
        self.0.retain(|k| k.done.is_none_or(|t| now - t < STAYS));
        for s in seen {
            let Some(k) = self.0.iter_mut().find(|k| k.done.is_none() && k.found.key == s.key) else {
                self.0.push(Known { found: s, speed: 0.0, grew: None, at: now, done: None });
                continue;
            };
            if s.have > k.found.have {
                let since = (now - k.grew.unwrap_or(k.at)).max(0.2);
                let fresh = (s.have - k.found.have) as f64 / since;
                k.speed = if k.speed == 0.0 { fresh } else { k.speed * 0.6 + fresh * 0.4 };
                k.grew = Some(now);
            } else if k.grew.is_some_and(|t| now - t > 4.0) && k.found.total.is_none() {
                k.speed = 0.0;
            }
            k.at = now;
            k.found = s;
        }
        let going = |k: &&Known| k.done.is_some() || k.grew.is_some_and(|t| now - t < if k.found.total.is_some() { STILL_STEAM } else { STILL });
        self.0.iter().filter(going).map(|k| Download { name: k.found.name.clone(), have: k.found.have, total: k.found.total, speed: k.speed, done: k.done.is_some(), place: k.found.place.clone(), file: k.done.filter(|_| k.found.total.is_none()).map(|_| k.found.result.clone()) }).collect()
    }
}

/// The one that has become done since, with a file to show for it.
pub fn finished<'a>(was: &[Download], now: &'a [Download]) -> Option<&'a Download> {
    now.iter().find(|d| d.file.is_some() && !was.iter().any(|w| w.file == d.file))
}
/// Does opening it run something? Then it is only shown in its folder.
pub fn is_program(file: &str) -> bool {
    const RUNS: [&str; 22] =
        ["exe", "msi", "msix", "msixbundle", "appx", "appxbundle", "appinstaller", "bat", "cmd", "com", "scr", "pif", "ps1", "vbs", "js", "jse", "wsf", "hta", "jar", "reg", "lnk", "url"];
    file.rsplit_once('.').is_some_and(|(_, e)| RUNS.contains(&e.to_ascii_lowercase().as_str()))
}

/// The name of the file that this one will be, if a browser is still writing it.
pub fn unfinished(file: &str) -> Option<String> {
    let low = file.to_lowercase();
    let end = [".crdownload", ".opdownload", ".partial", ".part", ".download"].into_iter().find(|e| low.ends_with(e))?;
    let name = file.get(..file.len() - end.len()).filter(|n| !n.is_empty())?;
    let parts: Vec<&str> = name.split('.').collect();
    // Firefox puts something random before the ending: `film.a8Xb2k1Q.mp4`.
    if let (".part", [rest @ .., random, ext]) = (end, &parts[..]) {
        if !rest.is_empty() && random.len() == 8 && random.chars().all(|c| c.is_ascii_alphanumeric() || "-_".contains(c)) {
            return Some(format!("{}.{ext}", rest.join(".")));
        }
    }
    Some(name.into())
}
/// What to call it. Chrome and Edge give it its name only once somebody has said that it may be kept.
pub fn shown(name: &str) -> String {
    let nameless = name.rsplit_once(' ').is_some_and(|(_, n)| n.len() > 3 && n.chars().all(|c| c.is_ascii_digit())) && !name.contains('.');
    if nameless { "Download".into() } else { name.into() }
}

/// A game from its `appmanifest`: name, bytes there, bytes in all. Nothing when it is not being downloaded.
pub fn steam(text: &str) -> Option<(String, u64, u64)> {
    let get = |key: &str| {
        text.lines().find_map(|l| {
            let mut p = l.split('"');
            (p.nth(1)?.eq_ignore_ascii_case(key)).then(|| p.nth(1))?.map(str::to_string)
        })
    };
    let num = |key: &str| get(key).and_then(|v| v.parse::<u64>().ok());
    let (have, total) = (num("BytesDownloaded")?, num("BytesToDownload")?);
    (total > 0 && have < total).then(|| (get("name").unwrap_or_else(|| "Steam".into()), have, total))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn file(name: &str, have: u64) -> Found {
        Found { key: name.into(), name: name.into(), have, total: None, place: "d".into(), result: name.into() }
    }
    #[test]
    fn what_has_come_is_told_once() {
        let one = |file: Option<&str>| Download { name: "a".into(), have: 1, total: None, speed: 0.0, done: file.is_some(), place: String::new(), file: file.map(str::to_string) };
        let (going, done) = ([one(None)], [one(Some("C:\\a.pdf"))]);
        assert_eq!(finished(&going, &done), Some(&done[0]));
        assert_eq!((finished(&done, &done), finished(&[], &going)), (None, None));
        assert!(is_program("C:\\Setup.EXE") && is_program("x.msi") && !is_program("a.pdf") && !is_program("exe"));
    }
    #[test]
    fn only_what_grows_is_a_download() {
        let mut t = Tracker::default();
        // One left over from last year.
        let old = file("old.zip", 5);
        assert!(t.look(vec![old.clone()], 0.0, |_| false).is_empty());
        assert!(t.look(vec![old.clone(), file("a", 0)], 1.0, |_| false).is_empty());
        let v = t.look(vec![old.clone(), file("a", 2_000_000)], 2.0, |_| false);
        assert_eq!((v.len(), v[0].have, v[0].speed, v[0].part()), (1, 2_000_000, 2e6, None));
        // A pause of a few seconds does not matter; a long one does.
        assert_eq!(t.look(vec![old.clone(), file("a", 2_000_000)], 8.0, |_| false)[0].speed, 0.0);
        assert!(t.look(vec![old.clone(), file("a", 2_000_000)], 30.0, |_| false).is_empty());
        assert_eq!(t.look(vec![old.clone(), file("a", 3_000_000)], 31.0, |_| false).len(), 1);
        // Finished: it stays for a moment.
        let v = t.look(vec![old.clone()], 32.0, |n| n == "a");
        assert!(v[0].done && v[0].part() == Some(1.0));
        assert!(t.look(vec![old], 45.0, |_| true).is_empty());
        // Deleting the old one is not finishing it.
        assert!(t.look(vec![], 46.0, |_| true).is_empty());
    }
    #[test]
    fn cancelled_ones_just_go() {
        let mut t = Tracker::default();
        t.look(vec![file("a", 1)], 0.0, |_| false);
        assert_eq!(t.look(vec![file("a", 9)], 1.0, |_| false).len(), 1);
        assert!(t.look(vec![], 2.0, |_| false).is_empty());
        // The same name again is a new one.
        t.look(vec![file("a", 1)], 3.0, |_| false);
        assert_eq!(t.look(vec![file("a", 5)], 4.0, |_| false).len(), 1);
    }
    #[test]
    fn names() {
        assert_eq!(unfinished("film.mp4.crdownload").as_deref(), Some("film.mp4"));
        assert_eq!(unfinished("film.a8Xb2k1Q.mp4.part").as_deref(), Some("film.mp4"));
        assert_eq!(unfinished("a.b.zip.part").as_deref(), Some("a.b.zip"));
        assert_eq!(unfinished("Übung.PDF.CRDOWNLOAD").as_deref(), Some("Übung.PDF"));
        for n in ["film.mp4", ".part", "party", ""] {
            assert_eq!(unfinished(n), None, "{n}");
        }
        assert_eq!(shown("Unconfirmed 482913"), "Download");
        assert_eq!(shown("Season 2024.zip"), "Season 2024.zip");
    }
    #[test]
    fn reads_a_game() {
        let t = "\"AppState\"\n{\n\t\"appid\"\t\t\"1145360\"\n\t\"name\"\t\t\"Hades\"\n\t\"StateFlags\"\t\t\"1026\"\n\t\"BytesToDownload\"\t\t\"1000\"\n\t\"BytesDownloaded\"\t\t\"250\"\n}";
        assert_eq!(steam(t), Some(("Hades".into(), 250, 1000)));
        assert_eq!(steam(&t.replace("\"250\"", "\"1000\"")), None);
        assert_eq!(steam(&t.replace("\"1000\"", "\"0\"")), None);
        for t in ["", "\"", "\"name\"", "\"BytesToDownload\" \"x\""] {
            assert_eq!(steam(t), None);
        }
    }
}
