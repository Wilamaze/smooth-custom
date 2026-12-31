//! Everything the shell decides without asking Windows. All of it is unit-tested.
pub mod agents;
pub mod banner;
pub mod bubble;
pub mod calc;
pub mod codes;
pub mod config;
pub mod date;
pub mod design;
pub mod downloads;
pub mod edit;
pub mod feeds;
pub mod hush;
pub mod i18n;
pub mod ics;
pub mod jumps;
pub mod layout;
pub mod looks;
pub mod map;
pub mod night;
pub mod book;
pub mod mail;
pub mod mark;
pub mod mime;
pub mod notes;
pub mod phone;
pub mod pointer;
pub mod quickadd;
pub mod release;
pub mod removal;
pub mod search;
pub mod share;
pub mod spaces;
pub mod stash;
pub mod store;
pub mod tasks;
pub mod toast;
pub mod tray_menu;
pub mod usage;

pub use smooth_shapes::{color, geom, rect, Rect};

/// The one place the product name lives.
pub const APP: &str = "Gumdrop";
/// What it was called before. Folders, entries in the registry and what one version tells another keep this name: it is how
/// a copy from before finds its settings, and how it knows the new version for what it is.
pub const ID: &str = "Smooth";
