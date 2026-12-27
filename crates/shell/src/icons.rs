//! Where pictures come from. A key is an app id, a path, or one of these prefixes.
use smooth_platform::image::Pixels;
use smooth_platform::{apps, image, wins};
use std::collections::HashMap;
use std::sync::atomic::{AtomicI32, Ordering::Relaxed};
use std::sync::{Arc, Mutex};

/// Pixels of an app icon; depends on how fine the screens are.
pub static SIZE: AtomicI32 = AtomicI32::new(64);

/// Pictures that came with notifications.
pub const FACE: &str = "face:";

/// Pictures to look at closely: only a few of them are kept.
pub const BIG: &str = "big:";

/// Small GIFs to choose from. They are kept as they came until the panel closes, never on the disk.
pub const GIF: &str = "gif:";
static GIFS: Mutex<Option<HashMap<String, Arc<Vec<u8>>>>> = Mutex::new(None);
/// How large one of those may be.
const SMALL: usize = 6 << 20;

pub fn forget_gifs() {
    *GIFS.lock().unwrap() = None;
}
pub fn gif(url: &str) -> Option<Arc<Vec<u8>>> {
    if let Some(b) = GIFS.lock().unwrap().as_ref().and_then(|g| g.get(url).cloned()) {
        return Some(b);
    }
    let b = Arc::new(smooth_platform::web::klipy(url, SMALL).ok()?);
    GIFS.lock().unwrap().get_or_insert_default().insert(url.into(), b.clone());
    Some(b)
}

/// Slow; runs on a worker thread. `window` is one of the app's, if it has any.
pub fn load(key: &str, window: Option<isize>) -> Option<Pixels> {
    if let Some(p) = key.strip_prefix("preview:") {
        return apps::preview(p, 256);
    }
    if let Some(url) = key.strip_prefix(GIF) {
        let f = smooth_core::gif::film(&gif(url)?, 1, 24 << 20)?;
        return Some(Pixels { w: f.w, h: f.h, bgra: f.frames.into_iter().next()?.bgra });
    }
    if let Some(p) = key.strip_prefix(BIG) {
        return image::load(p, crate::jobs::BIG).ok().or_else(|| apps::preview(p, 256));
    }
    if let Some(p) = key.strip_prefix("wall:") {
        return image::load(p, 280).ok();
    }
    if let Some(p) = key.strip_prefix(FACE) {
        return image::load(p, 128).ok();
    }
    if key.starts_with("tray:") || key.is_empty() {
        return None;
    }
    let ext = std::path::Path::new(key).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    // An icon chosen by the user.
    if key.contains(":\\") && ["png", "jpg", "jpeg", "ico", "webp", "bmp"].contains(&ext.as_str()) {
        return image::load(key, 96).ok();
    }
    // Without an icon in the program Windows would only give a blank one.
    let own = window.filter(|_| ext == "exe" && !apps::has_icon(key)).and_then(wins::icon);
    own.or_else(|| apps::icon(key, SIZE.load(Relaxed))).or_else(|| apps::sender_icon(key))
}
