//! Pembungkus aman untuk bagian Win32 yang dipakai Snipzy.
//!
//! Semua `unsafe` di proyek ini ada di crate ini. API publiknya sepenuhnya safe:
//! pemanggil tidak pernah memegang handle mentah atau pointer.
#![cfg(windows)]
#![warn(missing_docs)]

pub mod canvas;
pub mod capture;
mod clipboard;
pub mod dialog;
mod error;
mod gdi;
pub mod menu;
pub mod surface;
pub mod system;
pub mod text;
pub mod tray;
pub mod window;

pub use error::{Error, Result};

use snipzy_core::geometry::{Point, Rect};
use windows::Win32::Foundation::{POINT, RECT};

const fn to_rect(r: RECT) -> Rect {
    Rect::new(r.left, r.top, r.right, r.bottom)
}

const fn from_rect(r: Rect) -> RECT {
    RECT {
        left: r.left,
        top: r.top,
        right: r.right,
        bottom: r.bottom,
    }
}

const fn to_point(p: POINT) -> Point {
    Point::new(p.x, p.y)
}

/// String UTF-16 berakhiran nol untuk API Win32.
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16()
        .filter(|unit| *unit != 0)
        .chain([0])
        .collect()
}
