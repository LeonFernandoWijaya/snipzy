//! Clipboard Windows.

use std::time::Duration;

use windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL, HWND};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard, SetClipboardData,
};
use windows::Win32::System::Memory::{
    GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock,
};
use windows::Win32::System::Ole::{CF_DIB, CF_UNICODETEXT, CLIPBOARD_FORMAT};

use crate::error::Context;
use crate::{Error, Result, wide};

/// Aplikasi lain sering memegang clipboard beberapa milidetik.
const ATTEMPTS: u32 = 6;
const RETRY_DELAY: Duration = Duration::from_millis(10);
/// Batas teks yang dibaca, dalam unit UTF-16.
const MAX_TEXT_UNITS: usize = 64 * 1024;

struct OpenedClipboard;

impl OpenedClipboard {
    fn new(owner: HWND) -> Result<Self> {
        let mut attempt = 1;
        loop {
            // SAFETY: `owner` adalah window milik thread ini; ditutup di `Drop`.
            match unsafe { OpenClipboard(Some(owner)) } {
                Ok(()) => return Ok(Self),
                Err(_) if attempt < ATTEMPTS => {
                    attempt += 1;
                    std::thread::sleep(RETRY_DELAY);
                }
                Err(error) => return Err(error).doing("membuka clipboard"),
            }
        }
    }
}

impl Drop for OpenedClipboard {
    fn drop(&mut self) {
        // SAFETY: clipboard dibuka oleh konstruktor di thread yang sama.
        unsafe { _ = CloseClipboard() };
    }
}

pub fn set_image(owner: HWND, dib: &[u8]) -> Result<()> {
    set(owner, CF_DIB, dib)
}

pub fn set_text(owner: HWND, text: &str) -> Result<()> {
    let text = text.replace('\n', "\r\n");
    let bytes: Vec<u8> = wide(&text).into_iter().flat_map(u16::to_le_bytes).collect();
    set(owner, CF_UNICODETEXT, &bytes)
}

fn set(owner: HWND, format: CLIPBOARD_FORMAT, bytes: &[u8]) -> Result<()> {
    let memory = global_copy(bytes)?;
    let result = OpenedClipboard::new(owner).and_then(|_clipboard| {
        // SAFETY: clipboard terbuka selama `_clipboard` hidup. Setelah SetClipboardData
        // berhasil, `memory` menjadi milik sistem dan tidak boleh disentuh lagi.
        unsafe {
            EmptyClipboard().doing("mengosongkan clipboard")?;
            SetClipboardData(format.0.into(), Some(HANDLE(memory.0))).doing("mengisi clipboard")?;
        }
        Ok(())
    });
    if result.is_err() {
        // SAFETY: kepemilikan belum berpindah ke sistem karena SetClipboardData belum berhasil.
        unsafe { _ = GlobalFree(Some(memory)) };
    }
    result
}

fn global_copy(bytes: &[u8]) -> Result<HGLOBAL> {
    // SAFETY: blok baru sebesar `bytes`, dikunci selama penyalinan lalu dibuka kembali.
    unsafe {
        let memory =
            GlobalAlloc(GMEM_MOVEABLE, bytes.len()).doing("menyiapkan memori clipboard")?;
        let target = GlobalLock(memory);
        if target.is_null() {
            let error = Error::last("mengunci memori clipboard");
            _ = GlobalFree(Some(memory));
            return Err(error);
        }
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), target.cast(), bytes.len());
        _ = GlobalUnlock(memory); // "gagal" dengan NO_ERROR saat kunci terakhir dilepas
        Ok(memory)
    }
}

/// Teks di clipboard, `None` jika tidak ada atau isinya bukan teks.
pub fn text(owner: HWND) -> Option<String> {
    let _clipboard = OpenedClipboard::new(owner).ok()?;
    // SAFETY: clipboard terbuka selama `_clipboard` hidup sehingga handle tetap valid.
    // Panjang dibatasi ukuran blok sebenarnya, jadi data tanpa nol di akhir pun aman.
    unsafe {
        let memory = HGLOBAL(GetClipboardData(CF_UNICODETEXT.0.into()).ok()?.0);
        let source = GlobalLock(memory).cast::<u16>();
        if source.is_null() {
            return None;
        }
        let available = (GlobalSize(memory) / size_of::<u16>()).min(MAX_TEXT_UNITS);
        let units = std::slice::from_raw_parts(source, available);
        let len = units
            .iter()
            .position(|unit| *unit == 0)
            .unwrap_or(available);
        let text = String::from_utf16_lossy(&units[..len]);
        _ = GlobalUnlock(memory);
        Some(text)
    }
}
