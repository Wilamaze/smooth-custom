//! The night light of Windows. There is no official way to switch it from another program: it is on when the note about it in
//! the registry says so, and Windows looks at that note whenever it changes.
use crate::util::{now, reg_bytes, reg_set_bytes};
use smooth_core::night::Night;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use windows::Win32::System::Registry::HKEY_CURRENT_USER;

const NOTE: &str = r"Software\Microsoft\Windows\CurrentVersion\CloudStore\Store\DefaultAccount\Current\default$windows.data.bluelightreduction.bluelightreductionstate\windows.data.bluelightreduction.bluelightreductionstate";
/// The time in the last note that we wrote.
static LAST: AtomicU64 = AtomicU64::new(0);

fn read() -> Option<Night> {
    Night::read(&reg_bytes(HKEY_CURRENT_USER, NOTE, "Data")?).filter(|n| !n.useless)
}
/// Whether it is on. `None`: it was never used, cannot be, or Windows writes it down in a way we do not know.
pub fn on() -> Option<bool> {
    read().map(|n| n.on)
}
/// Whether the note was written. Windows follows a moment later.
pub fn switch(on: bool) -> bool {
    let Some(n) = read() else { return false };
    let n = n.switched(on, now().max(0) as u64, LAST.load(Relaxed));
    LAST.store(n.written, Relaxed);
    reg_set_bytes(HKEY_CURRENT_USER, NOTE, "Data", &n.bytes()).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bytes_come_back_from_the_registry() {
        let key = format!(r"Software\Smooth test night {}", std::process::id());
        let n = [0x43u8, 0x42, 1, 0, 0, 255];
        reg_set_bytes(HKEY_CURRENT_USER, &key, "Data", &n).unwrap();
        assert_eq!(reg_bytes(HKEY_CURRENT_USER, &key, "Data").as_deref(), Some(&n[..]));
        crate::util::reg_delete_tree(HKEY_CURRENT_USER, &key);
        // Whatever this computer has, looking at it does no harm.
        let _ = on();
    }
}
