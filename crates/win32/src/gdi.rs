//! Guard untuk handle GDI agar selalu dilepas.

use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, DeleteDC, GetDC, HBITMAP, HDC, HGDIOBJ, ReleaseDC, SelectObject,
};

use crate::{Error, Result};

/// DC memori dengan satu bitmap terpilih.
pub struct MemoryDc {
    dc: HDC,
    previous: HGDIOBJ,
}

impl MemoryDc {
    pub fn new(bitmap: HBITMAP) -> Result<Self> {
        // SAFETY: `None` meminta DC yang kompatibel dengan layar.
        let dc = unsafe { CreateCompatibleDC(None) };
        if dc.is_invalid() {
            return Err(Error::last("membuat DC memori"));
        }
        // SAFETY: `dc` baru dibuat dan `bitmap` valid selama pemiliknya (`Surface`) dipinjam.
        let previous = unsafe { SelectObject(dc, bitmap.into()) };
        Ok(Self { dc, previous })
    }

    pub const fn raw(&self) -> HDC {
        self.dc
    }
}

impl Drop for MemoryDc {
    fn drop(&mut self) {
        // SAFETY: kedua handle berasal dari konstruktor dan hanya dilepas sekali di sini.
        unsafe {
            SelectObject(self.dc, self.previous);
            _ = DeleteDC(self.dc);
        }
    }
}

/// DC seluruh layar.
pub struct ScreenDc(HDC);

impl ScreenDc {
    pub fn new() -> Result<Self> {
        // SAFETY: `None` berarti DC untuk seluruh layar.
        let dc = unsafe { GetDC(None::<HWND>) };
        if dc.is_invalid() {
            Err(Error::last("membuka DC layar"))
        } else {
            Ok(Self(dc))
        }
    }

    pub const fn raw(&self) -> HDC {
        self.0
    }
}

impl Drop for ScreenDc {
    fn drop(&mut self) {
        // SAFETY: handle berasal dari `GetDC(None)` di thread yang sama.
        unsafe { ReleaseDC(None, self.0) };
    }
}
