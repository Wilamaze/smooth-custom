//! The time of a song in Apple Music. It tells Windows that nobody else may move it, but there is a slider for it in its own
//! window, and that can be moved the way a screen reader does it. Nothing in Apple Music is changed, and of what its window
//! shows only the sliders are looked at.
use crate::discord::pattern;
use crate::util::{file_stem, process_path};
use std::time::Duration;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Whether this player needs it, by the name Windows has for it.
pub fn needed(app: &str) -> bool {
    app.to_lowercase().contains("applemusic")
}
const PROGRAM: &str = "AppleMusic";
/// What the slider is called in the window, and in the small player.
const NAMES: [&str; 2] = ["LCDScrubber", "Scrubber"];
/// How often the slider is looked at, how many times in a row it has to be where it was put, and how long it gets.
/// Some players take a second to put it back.
const PAUSE: Duration = Duration::from_millis(500);
const SURE: u32 = 4;
const LOOKS: u32 = 9;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Refused {
    /// There is no window with such a slider.
    Missing,
    /// It is there, but goes back to where it was.
    Back,
}

/// Where a slider stands for a time, from what it goes from and to. Some count seconds, others something else.
fn place(at: f64, duration: f64, (low, high): (f64, f64)) -> f64 {
    low + (at / duration).clamp(0.0, 1.0) * (high - low)
}
fn time(value: f64, duration: f64, (low, high): (f64, f64)) -> f64 {
    (value - low) / (high - low) * duration
}
/// It has stayed there, apart from what has been played meanwhile.
fn stayed(want: f64, is: f64, was: f64) -> bool {
    let off = is - want;
    // A short way is over quickly; then nearer to there than to where it was is enough.
    (-1.5..4.0).contains(&off) && (off.abs() < (is - was).abs() || (want - was).abs() < 3.0)
}

struct Search<'a>(&'a str, Vec<HWND>);
unsafe extern "system" fn each(h: HWND, l: LPARAM) -> BOOL {
    unsafe {
        let s = &mut *(l.0 as *mut Search);
        let mut pid = 0;
        GetWindowThreadProcessId(h, Some(&mut pid));
        if GetWindowTextLengthW(h) > 0 && process_path(pid).is_some_and(|p| file_stem(&p).eq_ignore_ascii_case(s.0)) {
            s.1.push(h);
        }
        true.into()
    }
}
fn windows_of(program: &str) -> Vec<HWND> {
    let mut s = Search(program, vec![]);
    unsafe {
        let _ = EnumWindows(Some(each), LPARAM(&mut s as *mut Search as isize));
    }
    s.1
}

fn slider(a: &IUIAutomation, window: HWND) -> Result<IUIAutomationRangeValuePattern> {
    unsafe {
        let root = a.ElementFromHandle(window)?;
        let named = |n: &str| a.CreatePropertyCondition(UIA_AutomationIdPropertyId, &VARIANT::from(BSTR::from(n)));
        let any = a.CreateOrCondition(&named(NAMES[0])?, &named(NAMES[1])?)?;
        let e = root.FindFirst(TreeScope_Descendants, &any)?;
        pattern(&e, UIA_RangeValuePatternId).ok_or(E_NOINTERFACE.into())
    }
}

/// Moves the song to `at` seconds of `duration`, and looks whether it stays there. Takes two seconds or so.
pub fn seek(at: f64, duration: f64) -> std::result::Result<(), Refused> {
    seek_in(PROGRAM, at, duration)
}
fn seek_in(program: &str, at: f64, duration: f64) -> std::result::Result<(), Refused> {
    let Ok(a) = (unsafe { CoCreateInstance::<_, IUIAutomation>(&CUIAutomation8, None, CLSCTX_INPROC_SERVER) }) else { return Err(Refused::Missing) };
    // A player that hangs does not hold this up for long.
    if let Ok(a) = a.cast::<IUIAutomation2>() {
        unsafe {
            let _ = a.SetConnectionTimeout(2000);
            let _ = a.SetTransactionTimeout(3000);
        }
    }
    let mut answer = Err(Refused::Missing);
    for w in windows_of(program) {
        let Ok(s) = slider(&a, w) else { continue };
        let moved = (|| -> Result<bool> {
            unsafe {
                let ends = (s.CurrentMinimum()?, s.CurrentMaximum()?);
                if ends.1 <= ends.0 || duration <= 0.0 {
                    return Err(E_FAIL.into());
                }
                let before = s.CurrentValue()?;
                s.SetValue(place(at, duration, ends))?;
                let mut now = before;
                let mut good = 0;
                for _ in 0..LOOKS {
                    std::thread::sleep(PAUSE);
                    now = s.CurrentValue()?;
                    if stayed(at, time(now, duration, ends), time(before, duration, ends)) {
                        good += 1;
                        if good == SURE {
                            return Ok(true);
                        }
                    } else if now != before || good > 0 {
                        // It went back.
                        return Ok(false);
                    }
                }
                // A window that is not on the screen may not say anything new. That is no refusal: Windows tells how it went.
                Ok(now == before && IsIconic(w).as_bool())
            }
        })();
        match moved {
            Ok(true) => return Ok(()),
            _ => answer = Err(Refused::Back),
        }
    }
    answer
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::page::Page;
    use std::time::Instant;
    #[test]
    fn a_slider_counts_as_it_likes() {
        assert_eq!(place(50.0, 200.0, (0.0, 200.0)), 50.0);
        assert_eq!(place(50.0, 200.0, (0.0, 1.0)), 0.25);
        assert_eq!(place(999.0, 200.0, (10.0, 20.0)), 20.0);
        assert_eq!(time(0.25, 200.0, (0.0, 1.0)), 50.0);
        assert!(needed("AppleInc.AppleMusicWin_nzyj5cx40ttqa!App") && !needed("Spotify.exe"));
    }
    #[test]
    fn going_back_is_noticed() {
        assert!(stayed(120.0, 120.8, 30.0) && stayed(120.0, 120.0, 200.0));
        assert!(!stayed(120.0, 30.7, 30.0) && !stayed(30.0, 200.7, 200.0));
        // Only a little way.
        assert!(stayed(31.0, 31.7, 30.0) && stayed(28.0, 28.7, 30.0));
        assert!(!stayed(20.0, 25.0, 24.3));
    }

    /// Needs Edge, whose sliders look the same from outside.
    #[test]
    #[ignore]
    fn moves_the_slider_of_a_player() {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        assert_eq!(seek_in("no such player", 60.0, 240.0), Err(Refused::Missing));
        for deaf in [false, true] {
            // A song that plays, and a slider that follows it. One of them does not listen. A page only tells of what a
            // script has done to a slider when something else about it changes, too.
            let html = r#"<!doctype html><title>Player</title><p>Song</p><input type=range id=Volume min=0 max=100 value=40>
                <input type=range id=LCDScrubber min=0 max=240 step=any value=30>
                <script>
                var at = 30, deaf = DEAF, s = document.getElementById('LCDScrubber');
                s.oninput = () => { if (!deaf) at = +s.value };
                setInterval(() => { at += 0.1; s.value = at; s.setAttribute('aria-valuetext', at.toFixed(1)); document.title = 'Player ' + Math.floor(at) }, 100)</script>"#.replace("DEAF", if deaf { "true" } else { "false" });
            let page = Page::open("Player", &html);
            // The page begins to describe itself once somebody asks.
            let end = Instant::now() + Duration::from_secs(30);
            let mut first = Err(Refused::Missing);
            while Instant::now() < end && first == Err(Refused::Missing) {
                first = seek_in("msedge", 120.0, 240.0);
                std::thread::sleep(Duration::from_millis(500));
            }
            assert_eq!(first, if deaf { Err(Refused::Back) } else { Ok(()) });
            if deaf {
                continue;
            }
            // Forward, back, and while it cannot be seen.
            for (to, small) in [(200.0, false), (15.0, false), (90.0, true)] {
                if small {
                    page.show(SW_SHOWMINNOACTIVE);
                    std::thread::sleep(Duration::from_millis(1500));
                }
                let start = Instant::now();
                assert_eq!(seek_in("msedge", to, 240.0), Ok(()), "{to} {small}");
                let took = start.elapsed();
                // The title of a page that is not seen changes only once a second.
                std::thread::sleep(Duration::from_millis(1200));
                let is: f64 = page.says().unwrap().parse().unwrap();
                println!("to {to}, minimized {small}: {is} after {took:?}");
                assert!((to - 1.5..to + 6.0).contains(&is), "{to}: {is}");
            }
        }
    }
}
