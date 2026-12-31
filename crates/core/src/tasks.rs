//! Which app buttons the bar shows, and matching windows to apps.

/// The app that is also the desktop.
pub const EXPLORER: &str = "Microsoft.Windows.Explorer";

/// What stands among the apps without being one. Each has an id like an app, so it is pinned, moved and taken off the same way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Extra<'a> {
    /// The Recycle Bin.
    Bin,
    /// A thin line between two groups of apps.
    Line,
    /// Room between two groups of apps, with nothing in it.
    Space,
    Folder(&'a str),
}
pub const BIN: &str = "smooth:bin";
const LINE: &str = "smooth:line:";
const SPACE: &str = "smooth:space:";
/// The lines that are there by themselves when the apps are in groups: after the pins, and before the folders.
pub const AFTER_PINS: &str = "smooth:line:after-pins";
pub const BEFORE_FOLDERS: &str = "smooth:line:before-folders";
const FOLDER: &str = "folder:";
pub fn extra(id: &str) -> Option<Extra<'_>> {
    match id.strip_prefix(FOLDER) {
        Some(p) if !p.is_empty() => Some(Extra::Folder(p)),
        _ if id == BIN => Some(Extra::Bin),
        _ if id.starts_with(LINE) => Some(Extra::Line),
        _ if id.starts_with(SPACE) => Some(Extra::Space),
        _ => None,
    }
}
pub fn folder_id(path: &str) -> String {
    format!("{FOLDER}{path}")
}
/// A line that is not among these yet.
pub fn new_line(pins: &[String]) -> String {
    (1..).map(|i| format!("{LINE}{i}")).find(|l| !pins.contains(l)).unwrap_or_default()
}
/// The same for an empty space.
pub fn new_space(pins: &[String]) -> String {
    (1..).map(|i| format!("{SPACE}{i}")).find(|l| !pins.contains(l)).unwrap_or_default()
}

/// The group something is in, from the start of the bar: pinned apps, others that are open, folders, the Recycle Bin.
pub fn group(id: &str, pinned: bool) -> u8 {
    match extra(id) {
        Some(Extra::Bin) => 3,
        Some(Extra::Folder(_)) => 2,
        _ => !pinned as u8,
    }
}
/// Everything in its group. Within one the order stays.
pub fn sort_groups(order: &mut [String], pins: &[String]) {
    order.sort_by_key(|id| group(id, pins.contains(id)));
}
/// With the lines between the groups. `room`: there is a line after the pins also when nothing follows them, so that
/// something can be dragged over it.
pub fn with_lines(tasks: Vec<Task>, room: bool) -> Vec<Task> {
    let line = |id: &str| Task { id: id.into(), ..Default::default() };
    let of = |t: &Task| group(&t.id, t.pinned);
    let drawn = |out: &Vec<Task>| out.last().is_none_or(|t| extra(&t.id) == Some(Extra::Line));
    // It takes the place of a line that somebody has put there.
    let after_pins = |out: &mut Vec<Task>| {
        out.pop_if(|t| extra(&t.id) == Some(Extra::Line));
        if !out.is_empty() {
            out.push(line(AFTER_PINS));
        }
    };
    let mut out: Vec<Task> = vec![];
    let open = tasks.iter().any(|t| of(t) == 1);
    let mut before = 0;
    for t in tasks {
        let now = of(&t);
        if before == 0 && now > 0 && (open || room) {
            after_pins(&mut out);
        }
        if before < 2 && now >= 2 && !drawn(&out) {
            out.push(line(BEFORE_FOLDERS));
        }
        before = now;
        out.push(t);
    }
    if room && before == 0 {
        after_pins(&mut out);
    }
    out
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Task {
    pub id: String,
    pub windows: Vec<isize>,
    pub pinned: bool,
}

/// `order` is the user's arrangement and survives between calls; new apps go to its end.
/// `windows` are `(window, app id)`, front to back.
pub fn arrange(order: &mut Vec<String>, pins: &[String], windows: &[(isize, String)], hidden: &[String]) -> Vec<Task> {
    let mut seen = std::collections::HashSet::new();
    order.retain(|id| (pins.contains(id) || windows.iter().any(|w| w.1 == *id)) && seen.insert(id.clone()));
    for p in pins {
        if !order.contains(p) {
            // After the pin before it, so that pins keep their order when nothing was moved.
            let i = pins.iter().position(|x| x == p).unwrap_or(0);
            let at = pins[..i].iter().rev().find_map(|q| order.iter().position(|o| o == q)).map_or(0, |x| x + 1);
            order.insert(at, p.clone());
        }
    }
    // Older windows are at the back.
    for (_, id) in windows.iter().rev() {
        if !order.contains(id) {
            order.push(id.clone());
        }
    }
    order.iter().filter(|id| !hidden.contains(id)).map(|id| Task { id: id.clone(), windows: windows.iter().filter(|w| w.1 == *id).map(|w| w.0).collect(), pinned: pins.contains(id) }).collect()
}

/// Apps that had no window and have one now.
pub fn opened<'a>(before: &'a [Task], now: &'a [Task]) -> impl Iterator<Item = &'a Task> {
    now.iter().filter(|t| !t.windows.is_empty() && !before.iter().any(|b| b.id == t.id && !b.windows.is_empty()))
}

/// Window `h` is in use now. `recent` are the windows by when they were used, the last one first.
pub fn used(recent: &mut Vec<isize>, h: isize) {
    if recent.first() != Some(&h) {
        recent.retain(|w| *w != h);
        recent.insert(0, h);
    }
}

/// The windows for Alt+Tab, the last used first. Stacking alone does not tell: a window that stays on top, such as a
/// video in a small window, is in front of the ones in use. `windows` are front to back, and those that were never used
/// keep that order at the end.
pub fn by_use(windows: &[isize], recent: &[isize]) -> Vec<isize> {
    let mut out = windows.to_vec();
    out.sort_by_key(|w| recent.iter().position(|r| r == w).unwrap_or(recent.len()));
    out
}

/// Which of the windows of `by_use` Alt+Tab begins with: the one that was in use before this one. The last one itself
/// if it is not what is in front, because it was minimized or something without a place in the list is there, such as
/// the desktop.
pub fn begin(windows: &[isize], recent: &[isize], minimized: bool, back: bool) -> usize {
    let n = windows.len().max(1);
    let away = minimized || windows.first() != recent.first();
    match (back, away) {
        (true, _) => n - 1,
        (false, true) => 0,
        (false, false) => 1 % n,
    }
}

/// The window of an app to bring forward when one of its messages is clicked: the one in use, or else the
/// one that was used last. `windows` are front to back.
pub fn to_show(windows: &[isize], active: isize) -> Option<isize> {
    windows.iter().find(|w| **w == active).or(windows.first()).copied()
}

/// What is left of `tasks` for a screen that shows only its own windows. `pins`: whether pinned apps stay without one.
pub fn only(tasks: &[Task], pins: bool, here: impl Fn(isize) -> bool) -> Vec<Task> {
    let own = tasks.iter().map(|t| Task { id: t.id.clone(), windows: t.windows.iter().copied().filter(|w| here(*w)).collect(), pinned: t.pinned });
    own.filter(|t| !t.windows.is_empty() || pins && t.pinned).collect()
}

/// Pins first and in their order, then the rest as it was. For when the pins become known after the open windows.
pub fn pins_first(order: &mut [String], pins: &[String]) {
    order.sort_by_key(|id| pins.iter().position(|p| p == id).unwrap_or(pins.len()));
}

/// Whether a Start shortcut already lists a game found in a Steam library.
pub fn same_steam_game(id: &str, name: &str, game_id: &str, game_name: &str) -> bool {
    // The shortcut and the manifest can differ in punctuation or trailing spaces.
    if id.starts_with("steam://rungameid/") {
        id == game_id
    } else {
        name == game_name
    }
}

/// Finds the installed app a window belongs to. `apps` are `(id, program behind the shortcut)`.
pub fn match_app(aumid: &str, exe: &str, apps: &[(&str, &str)]) -> Option<usize> {
    let same = |a: &str, b: &str| a.eq_ignore_ascii_case(b);
    if !aumid.is_empty() {
        if let Some(i) = apps.iter().position(|a| same(a.0, aumid)) {
            return Some(i);
        }
    }
    if exe.is_empty() {
        return None;
    }
    // Folder windows do not say whose they are.
    if exe.to_lowercase().ends_with("\\explorer.exe") {
        if let Some(i) = apps.iter().position(|a| same(a.0, EXPLORER)) {
            return Some(i);
        }
    }
    if let Some(i) = apps.iter().position(|a| same(a.1, exe)) {
        return Some(i);
    }
    // Launchers that update themselves: `…\Name\Update.exe` or `…\Name\Name.exe` starts `…\Name\app-1.2\Name.exe`.
    let split = |p: &str| p.rfind('\\').map(|i| (p[..=i].to_lowercase(), p[i + 1..].to_lowercase()));
    let (dir, name) = split(exe)?;
    let same_name = apps.iter().position(|a| split(a.1).is_some_and(|(d, n)| (n == "update.exe" || n == name) && dir.starts_with(&d)));
    // Games are below the folder of Steam, but they are not Steam.
    if same_name.is_some() || dir.contains("\\steamapps\\") {
        return same_name;
    }
    // Programs that leave their windows to a helper further down: `…\Steam.exe` to `…\bin\steamwebhelper.exe`,
    // `…\Name.Launcher.exe` to `…\v1.2\Name.Client.exe`.
    apps.iter().position(|a| {
        split(a.1).is_some_and(|(d, n)| {
            let own = n.trim_end_matches(".exe").trim_end_matches("launcher").trim_end_matches(['.', '-', '_', ' ']);
            own.len() > 2 && name.starts_with(own) && dir.len() > d.len() && dir.starts_with(&d)
        })
    })
}

/// Which task owns a media session? Each window supplies (task, app id, executable).
/// Some players publish only a file name. Two browser profiles can share that file.
pub fn media_owner<'a>(source: &str, windows: impl Iterator<Item = (&'a str, &'a str, &'a str)> + Clone) -> Option<&'a str> {
    if source.is_empty() {
        return None;
    }
    let same = |s: &str| source.eq_ignore_ascii_case(s);
    let mut exact = windows.clone().filter_map(|(task, app, _)| (same(app) || same(task)).then_some(task));
    if let Some(first) = exact.next() {
        return exact.all(|id| id == first).then_some(first);
    }
    let file = source.rsplit_once('.').is_some_and(|(_, ext)| ext.eq_ignore_ascii_case("exe"));
    let mut by_exe = windows.filter_map(|(task, _, exe)| (same(exe) || file && exe.rsplit('\\').next().is_some_and(same)).then_some(task));
    let first = by_exe.next()?;
    by_exe.all(|id| id == first).then_some(first)
}

/// Something pinned to the Windows taskbar.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shortcut {
    pub id: String,
    /// What it starts, if that is all it does. With arguments it can be anything the program does, such as a web
    /// page in a window of its own or one profile of a browser.
    pub program: String,
    /// The file of the shortcut.
    pub file: String,
}

/// The folder a program lives in, with all that belongs to it. Nothing for folders that many programs share.
fn home(exe: &str) -> Option<String> {
    let dir = &exe[..exe.rfind('\\')?];
    let last = dir.rsplit('\\').next().unwrap_or("");
    let shared = ["program files", "program files (x86)", "windowsapps", "programs", "local", "roaming", "common", "desktop", "downloads", "documents", "games", "bin", "system32", "syswow64", "windows"];
    let own = dir.matches('\\').count() >= 2 && !shared.contains(&last) && !dir.starts_with("c:\\windows\\");
    own.then(|| format!("{dir}\\"))
}
/// Which of the programs that make a sound belong to an app: the one that has the window, or else a helper from the same
/// folder or package, or one that is called the same. `exes`: whatever is known to be part of the app.
pub fn sounds_of(id: &str, name: &str, exes: &[&str], playing: &[&str]) -> Vec<usize> {
    let low = |s: &str| s.to_lowercase().replace('/', "\\");
    let (exes, playing): (Vec<_>, Vec<_>) = (exes.iter().filter(|e| !e.is_empty()).map(|e| low(e)).collect(), playing.iter().map(|e| low(e)).collect());
    let found = |f: &dyn Fn(&str) -> bool| playing.iter().enumerate().filter(|p| !p.1.is_empty() && f(p.1)).map(|p| p.0).collect::<Vec<_>>();
    let same = found(&|p| exes.iter().any(|e| e == p));
    if !same.is_empty() {
        return same;
    }
    // The games in the folder of a shop are not the shop.
    let game = |p: &str| p.contains("\\steamapps\\");
    let near = found(&|p| exes.iter().any(|e| game(e) == game(p) && (home(e).is_some_and(|h| p.starts_with(&h)) || home(p).is_some_and(|h| e.starts_with(&h)))));
    if !near.is_empty() {
        return near;
    }
    let own = if id.contains('!') { found(&|p| packaged(id, p)) } else { vec![] };
    if !own.is_empty() {
        return own;
    }
    let plain = |s: &str| s.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase();
    let name = plain(name);
    let stem = |p: &str| plain(p.rsplit('\\').next().unwrap_or(p).trim_end_matches(".exe"));
    found(&|p| name.len() > 2 && stem(p) == name)
}
/// Whether a program that uses the microphone is Discord, in any of its versions.
pub fn discord(exe: &str) -> bool {
    let low = exe.to_lowercase();
    let stem = low.rsplit(['\\', '/']).next().unwrap_or("").trim_end_matches(".exe");
    ["discord", "discordptb", "discordcanary", "discorddevelopment", "vesktop"].contains(&stem)
}
/// The programs behind what the media controls call `source`.
pub fn sounds_from(source: &str, playing: &[&str]) -> Vec<usize> {
    let stem = |p: &str| p.to_lowercase().rsplit(['\\', '/']).next().unwrap_or("").trim_end_matches(".exe").to_string();
    let low = source.to_lowercase();
    let same: Vec<usize> = playing.iter().enumerate().filter(|p| stem(p.1).len() > 2 && low.contains(&stem(p.1))).map(|p| p.0).collect();
    if !same.is_empty() {
        return same;
    }
    // Some leave the playing to a helper: Apple Music has its AMPLibraryAgent.
    playing.iter().enumerate().filter(|p| packaged(source, p.1)).map(|p| p.0).collect()
}
/// Whether a program was installed with the app from the shop that has this id, `Maker.App_hash!Name`.
pub fn packaged(id: &str, exe: &str) -> bool {
    let id = id.to_lowercase();
    let Some((package, _)) = id.split('!').next().and_then(|family| family.rsplit_once('_')) else { return false };
    !package.is_empty() && exe.to_lowercase().replace('/', "\\").contains(&format!("\\windowsapps\\{package}_"))
}

/// The pins, with those that cannot be started exchanged for the app they stand for. That is a helper pinned
/// from its window, or a name that only the shortcut on the taskbar uses. If the program is in no list of apps, it
/// goes by its path, and if there is more to it than the program, by the shortcut. A pin that nobody recognises
/// stays as it is.
pub fn mend(pins: &[String], shortcuts: &[Shortcut], apps: &[(&str, &str)]) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for p in pins {
        // They stand for themselves.
        if extra(p).is_some() {
            out.push(p.clone());
            continue;
        }
        let known = apps.iter().any(|a| a.0 == p);
        let shortcut = shortcuts.iter().find(|s| s.id == *p);
        let exe = if p.contains(":\\") { p } else { shortcut.map_or("", |s| &s.program) };
        let app = if known { None } else { match_app("", exe, apps) };
        let id = match app {
            Some(i) => apps[i].0,
            None if known || apps.is_empty() => p,
            None if exe.is_empty() => shortcut.map_or(p, |s| &s.file),
            None => exe,
        };
        let id = id.to_string();
        if !out.contains(&id) {
            out.push(id);
        }
    }
    out
}

/// A window that names itself like a shortcut on the taskbar belongs to that one: it is how the profiles of a browser
/// stay apart. Apps in the list keep their own names.
pub fn own_shortcut<'a>(aumid: &str, shortcuts: &'a [Shortcut], apps: &[(&str, &str)]) -> Option<&'a str> {
    let s = shortcuts.iter().find(|s| !aumid.is_empty() && s.id.eq_ignore_ascii_case(aumid))?;
    (s.program.is_empty() && !s.file.is_empty() && !apps.iter().any(|a| a.0.eq_ignore_ascii_case(aumid))).then_some(&s.file)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }
    fn ids(t: &[Task]) -> String {
        t.iter().map(|t| t.id.as_str()).collect()
    }
    #[test]
    fn alt_tab_goes_back_to_a_window_that_is_out_of_sight() {
        let windows = [1, 2, 3];
        let first = |recent: &[isize], minimized| windows[begin(&windows, recent, minimized, false)];
        assert_eq!(first(&[1, 2, 3], false), 2, "the one before");
        assert_eq!(first(&[1, 2, 3], true), 1, "it was minimized, and nothing else is in front");
        assert_eq!(first(&[9, 1, 2, 3], false), 1, "the desktop is in front");
        assert_eq!(windows[begin(&windows, &[1], false, true)], 3, "backwards");
        assert_eq!((begin(&[1], &[1], false, false), begin(&[], &[], false, false)), (0, 0));
    }
    #[test]
    fn a_window_on_top_does_not_take_the_place_of_the_last_used_one() {
        let (video, browser, game, notes) = (1, 2, 3, 4);
        let mut recent = vec![];
        for h in [notes, game, browser] {
            used(&mut recent, h);
        }
        // The video stays in front of everything, but nobody went to it.
        assert_eq!(by_use(&[video, browser, game, notes], &recent), [browser, game, notes, video]);
        // Back and forth between two windows.
        used(&mut recent, game);
        assert_eq!(by_use(&[video, game, browser, notes], &recent), [game, browser, notes, video]);
        // Once it was clicked it counts like any other.
        used(&mut recent, video);
        used(&mut recent, game);
        assert_eq!(by_use(&[video, game, browser, notes], &recent), [game, video, browser, notes]);
    }
    #[test]
    fn windows_that_were_never_used_keep_their_order() {
        assert_eq!(by_use(&[5, 6, 7], &[]), [5, 6, 7]);
        // One that is not in the list, such as the desktop, or a window on another virtual desktop, changes nothing.
        assert_eq!(by_use(&[5, 6, 7], &[9, 7]), [7, 5, 6]);
        assert_eq!(by_use(&[], &[9]), [0; 0]);
    }
    #[test]
    fn what_is_no_app_is_told_apart() {
        assert_eq!((extra(BIN), extra(&folder_id(r"C:\Users\a\Downloads"))), (Some(Extra::Bin), Some(Extra::Folder(r"C:\Users\a\Downloads"))));
        for app in ["Notes", r"C:\x\a.exe", "folder:", "steam://rungameid/1", "smooth"] {
            assert_eq!(extra(app), None, "{app}");
        }
        let mut pins = vec!["a".to_string()];
        for _ in 0..3 {
            pins.push(new_line(&pins));
        }
        assert!(pins[1..].iter().all(|p| extra(p) == Some(Extra::Line)) && pins[1] != pins[2] && pins[2] != pins[3]);
        pins.remove(1);
        assert!(!pins.contains(&new_line(&pins)));
    }
    #[test]
    fn finds_who_makes_the_sound() {
        let all = [
            r"C:\Users\me\AppData\Local\Discord\app-1.0.9\Discord.exe",
            r"C:\Program Files (x86)\Steam\steamwebhelper.exe",
            r"C:\Program Files (x86)\Steam\steamapps\common\Hades\x64\Hades.exe",
            r"C:\Program Files\WindowsApps\SpotifyAB.SpotifyMusic_1.2_x64__zpdnekdrzrea0\Spotify.exe",
            r"C:\Windows\System32\svchost.exe",
            "",
        ];
        let of = |id: &str, name: &str, exe: &str| sounds_of(id, name, &[exe], &all);
        assert_eq!(of("discord", "Discord", r"c:\users\me\appdata\local\discord\app-1.0.9\discord.exe"), [0]);
        assert_eq!(of("steam", "Steam", r"C:\Program Files (x86)\Steam\bin\cef\win64\steamwebhelper.exe"), [1]);
        assert_eq!(of("steam:1", "Hades", r"C:\Program Files (x86)\Steam\steamapps\common\Hades\Launcher.exe"), [2]);
        assert_eq!(of("SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify", "Spotify", ""), [3]);
        assert_eq!(of("x", "Discord", ""), [0]);
        // Being next to each other in Program Files or Windows says nothing.
        assert!(of("n", "Notepad", r"C:\Windows\System32\notepad.exe").is_empty());
        assert!(of("e", "File Explorer", r"C:\Windows\explorer.exe").is_empty());
        assert!(of("t", "Tool", r"C:\Program Files (x86)\tool.exe").is_empty());
        assert_eq!(sounds_from("SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify", &all), [3]);
        assert_eq!(sounds_from("Discord.exe", &all), [0]);
        assert!(sounds_from("Chrome", &all).is_empty());
        // The helper of Apple Music, not that of Apple TV.
        let apple = [r"C:\Program Files\WindowsApps\AppleInc.AppleTVWin_1.5_x64__nzyj5cx40ttqa\AMPLibraryAgent.exe", r"C:\Program Files\WindowsApps\AppleInc.AppleMusicWin_1.7_x64__nzyj5cx40ttqa\AMPLibraryAgent.exe"];
        assert_eq!(sounds_from("AppleInc.AppleMusicWin_nzyj5cx40ttqa!App", &apple), [1]);
        assert!(!packaged("AppleInc", apple[1]) && !packaged("", apple[1]) && !packaged("_x!App", apple[1]));
    }
    #[test]
    fn steam_shortcuts_can_have_different_titles() {
        let id = "steam://rungameid/10";
        assert!(same_steam_game(id, "Game", id, "Game "));
        assert!(same_steam_game(id, "Game Edition", id, "Game: Edition"));
    }
    #[test]
    fn steam_games_can_share_a_title() {
        assert!(!same_steam_game("steam://rungameid/10", "Game", "steam://rungameid/20", "Game"));
    }
    #[test]
    fn shortcuts_without_a_steam_id_still_match_by_name() {
        let id = "steam://rungameid/10";
        assert!(same_steam_game("Shortcut", "Game", id, "Game"));
        assert!(!same_steam_game("Shortcut", "Other", id, "Game"));
    }
    #[test]
    fn a_message_shows_the_window_in_use() {
        assert_eq!(to_show(&[], 7), None);
        assert_eq!(to_show(&[1, 2], 7), Some(1));
        // Already in front: that one stays, instead of the next one coming or it being put away.
        assert_eq!(to_show(&[1], 1), Some(1));
        assert_eq!(to_show(&[1, 2], 2), Some(2));
    }
    #[test]
    fn apps_that_were_opened() {
        let t = |id: &str, windows: &[isize]| Task { id: id.into(), windows: windows.to_vec(), pinned: false };
        let before = [t("a", &[]), t("b", &[1]), t("c", &[2])];
        let now = [t("a", &[3]), t("b", &[1, 4]), t("c", &[]), t("d", &[5]), t("e", &[])];
        assert_eq!(opened(&before, &now).map(|t| t.id.as_str()).collect::<String>(), "ad");
        assert_eq!(opened(&now, &now).count(), 0);
    }
    #[test]
    fn pins_first_then_open_ones() {
        let mut o = vec![];
        let w = [(1, "x".to_string()), (2, "b".into()), (3, "y".into()), (4, "x".into())];
        let t = arrange(&mut o, &s(&["a", "b"]), &w, &[]);
        assert_eq!(ids(&t), "abxy");
        assert_eq!((t[2].windows.as_slice(), t[2].pinned, t[0].windows.len()), (&[1, 4][..], false, 0));
        // Moved by the user: the arrangement holds, a closed app leaves, a new pin finds its place.
        o = s(&["x", "a", "b", "y"]);
        let t = arrange(&mut o, &s(&["a", "c", "b"]), &w[..2], &[]);
        assert_eq!(ids(&t), "xacb");
        assert_eq!(ids(&arrange(&mut o, &s(&["a"]), &w, &s(&["x"]))), "aby");
    }
    #[test]
    fn a_screen_with_only_its_own_windows() {
        let w = [(1, "x".to_string()), (2, "b".into()), (3, "y".into()), (4, "x".into())];
        let all = arrange(&mut vec![], &s(&["a", "b"]), &w, &[]);
        let there = only(&all, false, |h| h == 3 || h == 4);
        assert_eq!(ids(&there), "xy");
        assert_eq!(there[0].windows, [4], "not the one on the other screen");
        let main = only(&all, true, |h| h == 1);
        assert_eq!((ids(&main).as_str(), main[1].windows.len()), ("abx", 0), "pins stay, without a mark");
    }
    #[test]
    fn a_helper_belongs_to_its_app() {
        let apps = [("Steam", r"C:\Steam\steam.exe"), ("Vpn", r"C:\P\Vpn\Vpn.Launcher.exe"), ("Go", r"C:\P\go.exe")];
        assert_eq!(match_app("", r"C:\Steam\bin\cef\steamwebhelper.exe", &apps), Some(0));
        assert_eq!(match_app("", r"C:\P\Vpn\v5.1\Vpn.Client.exe", &apps), Some(1));
        assert_eq!(match_app("", r"C:\Steam\steamapps\common\World\steamworld.exe", &apps), None, "a game is not Steam");
        assert_eq!(match_app("", r"C:\Steam\steamreport.exe", &apps), None, "next to the app, not below it");
        assert_eq!(match_app("", r"C:\P\Other\gopher.exe", &apps), None, "too short a name to go by");
    }
    #[test]
    fn pins_that_cannot_be_started_are_exchanged() {
        let apps = [("Edge", r"C:\Edge\msedge.exe"), ("Steam", r"C:\Steam\steam.exe"), ("Vpn", r"C:\P\Vpn\Vpn.Launcher.exe")];
        let shortcuts = [("Vpn.Taskbar", r"C:\P\Vpn\Vpn.Launcher.exe"), ("Only.Pinned", r"D:\only.exe"), ("Edge", r"C:\old.exe")];
        let shortcuts = shortcuts.map(|(id, exe)| Shortcut { id: id.into(), program: exe.into(), file: format!(r"C:\Pins\{id}.lnk") });
        let pins = s(&["Edge", r"C:\Steam\bin\cef\steamwebhelper.exe", "Vpn.Taskbar", "Gone", r"C:\other.exe", "Steam", "Only.Pinned"]);
        let good = mend(&pins, &shortcuts, &apps);
        assert_eq!(good, s(&["Edge", "Steam", "Vpn", "Gone", r"C:\other.exe", r"D:\only.exe"]));
        assert_eq!(mend(&good, &shortcuts, &apps), good);
        assert_eq!(mend(&pins, &shortcuts, &[]), pins, "before the apps are known");
    }
    #[test]
    fn profiles_of_a_browser_stay_apart() {
        let apps = [("Browser", r"C:\B\browser.exe")];
        let own = |n: u8| Shortcut { id: format!("Browser.UserData.Profile{n}"), program: String::new(), file: format!(r"C:\Pins\{n}\Browser.lnk") };
        let shortcuts = [own(1), own(2), Shortcut { id: "Browser".into(), program: String::new(), file: r"C:\Pins\Browser.lnk".into() }];
        let pins = s(&["Browser.UserData.Profile1", "Browser", "Browser.UserData.Profile2"]);
        assert_eq!(mend(&pins, &shortcuts, &apps), s(&[r"C:\Pins\1\Browser.lnk", "Browser", r"C:\Pins\2\Browser.lnk"]));
        assert_eq!(own_shortcut("Browser.UserData.Profile2", &shortcuts, &apps), Some(r"C:\Pins\2\Browser.lnk"));
        assert_eq!(own_shortcut("Browser", &shortcuts, &apps), None, "an app of its own");
        assert_eq!(own_shortcut("", &shortcuts, &apps), None);
        assert_eq!(own_shortcut("Browser.UserData.Profile3", &shortcuts, &apps), None);
    }
    #[test]
    fn pins_that_come_late_still_lead() {
        let w = [(1, "c".to_string()), (2, "x".into()), (3, "a".into())];
        let mut o = vec![];
        arrange(&mut o, &[], &w, &[]);
        let pins = s(&["a", "b", "c"]);
        pins_first(&mut o, &pins);
        assert_eq!(ids(&arrange(&mut o, &pins, &w, &[])), "abcx");
    }
    #[test]
    fn media_owner_needs_one_task_even_with_several_windows() {
        let work = ("work.lnk", "Browser.Work", r"C:\Apps\Browser.exe");
        let home = ("home.lnk", "Browser.Home", work.2);
        let windows = [work, home, work];
        assert_eq!(media_owner("browser.WORK", windows.into_iter()), Some("work.lnk"));
        assert_eq!(media_owner("browser.exe", windows.into_iter()), None);
        assert_eq!(media_owner(work.2, windows.into_iter()), None);
        assert_eq!(media_owner("BROWSER.exe", [work, work].into_iter()), Some("work.lnk"));
        assert_eq!(media_owner("", [("task", "", "")].into_iter()), None);
    }

    #[test]
    fn whose_window() {
        let apps = [
            ("Brave", r"C:\Brave\brave.exe"),
            ("Discord.Discord", r"C:\L\Discord\Update.exe"),
            ("Edge", r"C:\Edge\msedge.exe"),
            ("Kit", r"C:\Windows\explorer.exe"),
            ("Microsoft.Windows.Explorer", ""),
        ];
        assert_eq!(match_app("", r"C:\Windows\Explorer.EXE", &apps), Some(4));
        assert_eq!(match_app("brave", r"C:\other.exe", &apps), Some(0));
        assert_eq!(match_app("", r"c:\edge\MSEDGE.exe", &apps), Some(2));
        assert_eq!(match_app("", r"C:\L\Discord\app-1.0\Discord.exe", &apps), Some(1));
        let apps = [("Discord.Discord", r"C:\L\Discord\Discord.exe")];
        assert_eq!(match_app("", r"C:\L\discord\app-1.0\Discord.exe", &apps), Some(0));
        assert_eq!(match_app("", r"C:\L\Discord\app-1.0\Tool.exe", &apps), None);
        assert_eq!(match_app("Unknown", r"C:\L\tool.exe", &apps), None);
        assert_eq!(match_app("", "", &[("a", "")]), None);
    }
    #[test]
    fn apps_stand_in_groups() {
        let t = |id: &str, open: bool, pinned| Task { id: id.into(), windows: if open { vec![1] } else { vec![] }, pinned };
        let pins = s(&["a", BIN, "b", "folder:C:\\x", "smooth:space:1", "c"]);
        let mut order = s(&["a", BIN, "x", "b", "folder:C:\\x", "y", "smooth:space:1", "c"]);
        sort_groups(&mut order, &pins);
        assert_eq!(order, s(&["a", "b", "smooth:space:1", "c", "x", "y", "folder:C:\\x", BIN]));
        let all = |v: Vec<Task>, room| with_lines(v, room).iter().map(|t| t.id.clone()).collect::<Vec<_>>().join(" ");
        let (l, f) = (AFTER_PINS, BEFORE_FOLDERS);
        assert_eq!(all(vec![t("a", true, true), t("x", true, false), t(BIN, false, true)], false), format!("a {l} x {f} {BIN}"));
        // No line without something on both sides of it, unless somebody is about to put something there.
        assert_eq!(all(vec![t("a", true, true)], false), "a");
        assert_eq!(all(vec![t("a", true, true)], true), format!("a {l}"));
        assert_eq!(all(vec![t("x", true, false)], false), "x");
        assert_eq!(all(vec![t("a", true, true), t(BIN, false, true)], false), format!("a {f} {BIN}"));
        assert_eq!(all(vec![t("a", true, true), t(BIN, false, true)], true), format!("a {l} {BIN}"));
        // Nor two next to each other.
        assert_eq!(all(vec![t("a", true, true), t("smooth:line:1", false, true), t("x", true, false)], false), format!("a {l} x"));
        assert_eq!(all(vec![], true), "");
    }
}
