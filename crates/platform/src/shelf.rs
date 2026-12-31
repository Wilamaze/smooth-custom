//! What stands on the bar without being an app: the Recycle Bin and folders. And files that are dropped on something there.
use crate::util::thread;
use crate::Post;
use std::os::windows::fs::MetadataExt;
use std::time::SystemTime;
use windows::core::*;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Shell::*;

/// How many things are in the Recycle Bin, and how large they are together.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Bin {
    pub items: u64,
    pub bytes: u64,
}
pub fn bin() -> Option<Bin> {
    let mut i = SHQUERYRBINFO { cbSize: size_of::<SHQUERYRBINFO>() as u32, ..Default::default() };
    unsafe { SHQueryRecycleBinW(None, &mut i) }.ok()?;
    Some(Bin { items: i.i64NumItems.max(0) as u64, bytes: i.i64Size.max(0) as u64 })
}
/// The place of it for Explorer.
pub const BIN: &str = "shell:RecycleBinFolder";

/// Windows asks before it empties it, and tells how it goes. Returns when that is over.
pub fn empty_bin(done: Post<()>) {
    alone("empty", move || {
        unsafe {
            let _ = SHEmptyRecycleBinW(None, None, 0);
        }
        done(());
    });
}

/// What Windows shows while it works needs a thread of its own kind.
fn alone(name: &str, f: impl FnOnce() + Send + 'static) {
    thread(name, move || unsafe {
        CoUninitialize();
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        f();
    });
}
/// Paths the way the shell wants them: each with an end, and one more at the end of all.
fn list(files: &[String]) -> Vec<u16> {
    files.iter().flat_map(|f| f.replace('/', "\\").encode_utf16().chain([0]).collect::<Vec<_>>()).chain([0]).collect()
}
fn operate(what: u32, files: &[String], to: Option<&str>, flags: u16) -> bool {
    let from = list(files);
    let to = to.map(|t| list(&[t.to_string()]));
    let mut op = SHFILEOPSTRUCTW { wFunc: what, pFrom: PCWSTR(from.as_ptr()), pTo: to.as_ref().map_or(PCWSTR::null(), |t| PCWSTR(t.as_ptr())), fFlags: flags, ..Default::default() };
    unsafe { SHFileOperationW(&mut op) == 0 && !op.fAnyOperationsAborted.as_bool() }
}
/// Into the Recycle Bin. Windows only asks about what would be gone for good.
pub fn throw_away(files: Vec<String>, done: Post<()>) {
    alone("bin", move || {
        operate(FO_DELETE, &files, None, (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_WANTNUKEWARNING).0 as u16);
        done(());
    });
}
/// Copy files into a folder. Windows shows how it goes and asks when something of that name is there. Ctrl+Z in Explorer
/// takes it back.
pub fn copy_into(files: Vec<String>, folder: String, done: Post<()>) {
    alone("copy", move || {
        operate(FO_COPY, &files, Some(&folder), FOF_ALLOWUNDO.0 as u16);
        done(());
    });
}

/// Something in a folder.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub name: String,
    pub path: String,
    pub folder: bool,
}
/// The newest things in a folder that are not hidden, and how many there are; `None` when it cannot be read.
pub fn newest(folder: &str, most: usize) -> Option<(Vec<Entry>, usize)> {
    const HIDDEN: u32 = 0x2 | 0x4;
    let mut v: Vec<(SystemTime, Entry)> = std::fs::read_dir(folder)
        .ok()?
        .flatten()
        .filter_map(|e| {
            let m = e.metadata().ok()?;
            let name = e.file_name().to_string_lossy().into_owned();
            let path = e.path().to_string_lossy().into_owned();
            // What is copied keeps the day it was made on; it is new here since it was put there.
            let when = m.modified().ok()?.max(m.created().unwrap_or(SystemTime::UNIX_EPOCH));
            (m.file_attributes() & HIDDEN == 0 && !name.starts_with('.')).then_some((when, Entry { name, path, folder: m.is_dir() }))
        })
        .collect();
    v.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.name.cmp(&b.1.name)));
    let all = v.len();
    v.truncate(most);
    Some((v.into_iter().map(|e| e.1).collect(), all))
}

/// Between quotes, for a command line. A path cannot have quotes in it, but the last backslash of `C:\` would hide one.
fn quoted(f: &str) -> String {
    format!("\"{f}{}\"", if f.ends_with('\\') { "\\" } else { "" })
}
/// Open files with an app. `exe` is its program, as far as that is known from its windows.
pub fn open_with(id: &str, exe: &str, files: &[String]) -> bool {
    if id.contains('!') {
        return store_app(id, files).is_ok();
    }
    let (target, args) = if id.contains(":\\") { (id.to_string(), String::new()) } else { crate::apps::behind(id) };
    let (target, args) = if target.to_lowercase().ends_with(".exe") { (target, args) } else { (exe.to_string(), String::new()) };
    if target.is_empty() {
        return false;
    }
    let all: Vec<String> = Some(args).filter(|a| !a.is_empty()).into_iter().chain(files.iter().map(|f| quoted(f))).collect();
    crate::util::run(&target, &all.join(" "), false)
}
/// An app from the store takes files only from Windows.
fn store_app(id: &str, files: &[String]) -> Result<()> {
    unsafe {
        let ids: Vec<_> = files.iter().map(|p| ILCreateFromPathW(&HSTRING::from(p.replace('/', "\\"))) as *const Common::ITEMIDLIST).filter(|p| !p.is_null()).collect();
        if ids.is_empty() {
            return Err(windows::Win32::Foundation::E_FAIL.into());
        }
        let all = SHCreateShellItemArrayFromIDLists(&ids);
        ids.iter().for_each(|p| ILFree(Some(*p)));
        let m: IApplicationActivationManager = CoCreateInstance(&ApplicationActivationManager, None, CLSCTX_ALL)?;
        m.ActivateForFile(&HSTRING::from(id), &all?, w!("open")).map(|_| ())
    }
}

/// The icon of the Recycle Bin, as it is when something is in it or not.
pub fn bin_icon(full: bool, px: i32) -> Option<crate::image::Pixels> {
    use windows::Win32::UI::WindowsAndMessaging::{DestroyIcon, HICON};
    unsafe {
        let mut i = SHSTOCKICONINFO { cbSize: size_of::<SHSTOCKICONINFO>() as u32, ..Default::default() };
        SHGetStockIconInfo(if full { SIID_RECYCLERFULL } else { SIID_RECYCLER }, SHGSI_ICONLOCATION, &mut i).ok()?;
        let mut h = HICON::default();
        SHDefExtractIconW(PCWSTR(i.szPath.as_ptr()), i.iIcon, 0, Some(&mut h), None, px as u32).ok().ok()?;
        let p = crate::image::from_hicon(h);
        let _ = DestroyIcon(h);
        p.map(crate::image::trim)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_newest_things_come_first_and_hidden_ones_never() {
        let dir = std::env::temp_dir().join(format!("smooth-shelf-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        for f in ["a.txt", "b.txt", ".git"] {
            std::fs::write(dir.join(f), f).unwrap();
        }
        let old = SystemTime::now() + std::time::Duration::from_secs(3600);
        std::fs::File::options().write(true).open(dir.join("a.txt")).unwrap().set_modified(old).unwrap();
        let (v, all) = newest(&dir.to_string_lossy(), 2).unwrap();
        assert_eq!((v.len(), all, v[0].name.as_str(), v[0].folder), (2, 3, "a.txt", false));
        assert!(newest(&dir.join("nowhere").to_string_lossy(), 2).is_none());
        let _ = std::fs::remove_dir_all(dir);
    }
    #[test]
    fn paths_survive_the_command_line() {
        assert_eq!((quoted(r"C:\a b\c.txt"), quoted(r"C:\")), (r#""C:\a b\c.txt""#.into(), r#""C:\\""#.into()));
        assert_eq!(list(&["a/b".into(), "c".into()]), "a\\b\0c\0\0".encode_utf16().collect::<Vec<_>>());
    }
}
