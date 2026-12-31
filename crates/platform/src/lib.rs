//! Everything the shell asks of Windows, one module per feature.
//!
//! Slow or blocking calls run on worker threads and report back through a `Post` closure.
//! Nothing here knows about the interface.
pub mod agents;
pub mod apps;
pub mod audio;
pub mod badges;
pub mod clipboard;
pub mod cursors;
pub mod desk;
pub mod discord;
pub mod downloads;
pub mod files;
pub mod hotspot;
pub mod image;
pub mod jumps;
pub mod keys;
pub mod mail;
pub mod media;
pub mod mouse;
pub mod net;
pub mod night;
pub mod notify;
pub mod ocr;
pub mod phone;
pub mod power;
pub mod privacy;
pub mod shelf;
pub mod sqlite;
pub mod stats;
pub mod tabs;
pub mod taskbar;
pub mod tray;
pub mod util;
pub mod vpn;
pub mod wallpaper;
pub mod web;
pub mod wins;

use std::sync::Arc;

/// How a worker thread reports back.
pub type Post<T> = Arc<dyn Fn(T) + Send + Sync>;

pub use windows::core::{Error, Result};
