//! Antarmuka Snipzy di atas `snipzy-win32`. Tidak ada `unsafe` di sini.
#![cfg(windows)]
#![warn(missing_docs)]

mod icons;
mod main_window;
mod overlay;
mod preview;
mod render;
mod strings;
mod theme;
mod toast;
mod toolbar;

pub use main_window::{AUTOSTART_ARGUMENT, Launch, Services, run};
