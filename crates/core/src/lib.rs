//! Domain Snipzy: geometri, gambar, anotasi (teks, bentuk, coretan, dan lainnya), dan
//! pemilihan area layar.
//!
//! Crate ini tidak melakukan I/O dan tidak mengenal Win32, sehingga seluruh
//! perilaku editor bisa dites di OS mana pun.
#![warn(missing_docs)]

pub mod bitmap;
pub mod dib;
pub mod document;
pub mod editor;
pub mod file_name;
pub mod geometry;
pub mod mark;
pub mod path;
pub mod picker;
pub mod ports;
pub mod settings;
pub mod style;
pub mod text_buffer;
pub mod viewport;
