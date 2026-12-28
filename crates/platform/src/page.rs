//! A page in a window of its own, for tests that need another program. It needs Edge.
use crate::util::hwnd;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};
use windows::core::BOOL;
use windows::Win32::Foundation::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub struct Page {
    run: Child,
    dir: PathBuf,
    /// What its title begins with.
    name: String,
}
impl Page {
    /// The title of the page has to be `name` and then whatever it has to say.
    pub fn open(name: &str, html: &str) -> Page {
        let dir = std::env::temp_dir().join(format!("smooth-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("page.html");
        std::fs::write(&file, html).unwrap();
        let edge = [r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe", r"C:\Program Files\Microsoft\Edge\Application\msedge.exe"].into_iter().find(|p| std::path::Path::new(p).exists()).expect("no Edge");
        let run = Command::new(edge)
            .args([format!("--app=file:///{}", file.display().to_string().replace('\\', "/")), format!("--user-data-dir={}", dir.join("user").display()), "--no-first-run".into(), "--no-default-browser-check".into()])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let p = Page { run, dir, name: format!("{name} ") };
        let end = Instant::now() + Duration::from_secs(40);
        while p.says().is_none() {
            assert!(Instant::now() < end, "the page does not come");
            std::thread::sleep(Duration::from_millis(200));
        }
        p
    }
    fn look(&self) -> Option<(isize, String)> {
        struct Search<'a>(&'a str, Option<(isize, String)>);
        unsafe extern "system" fn each(h: HWND, l: LPARAM) -> BOOL {
            unsafe {
                let s = &mut *(l.0 as *mut Search);
                let mut b = [0u16; 300];
                let n = GetWindowTextW(h, &mut b) as usize;
                if let Some(t) = String::from_utf16_lossy(&b[..n]).strip_prefix(s.0) {
                    s.1 = Some((h.0 as isize, t.to_string()));
                }
                s.1.is_none().into()
            }
        }
        let mut s = Search(&self.name, None);
        unsafe {
            let _ = EnumWindows(Some(each), LPARAM(&mut s as *mut Search as isize));
        }
        s.1
    }
    pub fn says(&self) -> Option<String> {
        self.look().map(|x| x.1)
    }
    pub fn show(&self, how: SHOW_WINDOW_CMD) {
        unsafe {
            let _ = ShowWindow(hwnd(self.look().unwrap().0), how);
        }
    }
    pub fn front(&self) {
        crate::util::foreground(hwnd(self.look().unwrap().0));
    }
}
impl Page {
    pub fn in_front(&self) -> bool {
        self.look().is_some_and(|x| x.0 == crate::wins::foreground())
    }
    /// The title of what is in front.
    pub fn who(&self) -> String {
        let mut b = [0u16; 200];
        let n = unsafe { GetWindowTextW(GetForegroundWindow(), &mut b) } as usize;
        String::from_utf16_lossy(&b[..n])
    }
}
impl Drop for Page {
    fn drop(&mut self) {
        let _ = self.run.kill();
        let _ = self.run.wait();
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}
