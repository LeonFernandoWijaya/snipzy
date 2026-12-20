//! Mengambil isi layar dan daftar window yang terlihat.

use snipzy_core::geometry::{Rect, Size, to_i32};
use windows::Win32::Foundation::{HWND, LPARAM, RECT};
use windows::Win32::Graphics::Dwm::{
    DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DWMWINDOWATTRIBUTE, DwmGetWindowAttribute,
};
use windows::Win32::Graphics::Gdi::{
    BitBlt, CAPTUREBLT, EnumDisplayMonitors, HDC, HMONITOR, SRCCOPY,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GWL_EXSTYLE, GetShellWindow, GetSystemMetrics, GetWindowLongW, GetWindowRect,
    IsIconic, IsWindowVisible, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN,
    SM_YVIRTUALSCREEN, WS_EX_TRANSPARENT,
};
use windows::core::BOOL;

use crate::error::Context;
use crate::gdi::{MemoryDc, ScreenDc};
use crate::surface::Surface;
use crate::system::size_u32;
use crate::{Result, to_rect};

/// Isi seluruh layar pada satu waktu. Semua persegi relatif terhadap pojok kiri atas
/// `bounds`, jadi langsung cocok dengan koordinat `surface`.
#[derive(Debug)]
pub struct Shot {
    /// Gambar layar.
    pub surface: Surface,
    /// Letak virtual screen. Bisa negatif jika ada monitor di kiri atau atas monitor utama.
    pub bounds: Rect,
    /// Window yang terlihat, dari yang paling depan.
    pub windows: Vec<Rect>,
    /// Area tiap monitor.
    pub monitors: Vec<Rect>,
}

/// Mengambil gambar seluruh layar. Aman dipanggil dari thread mana pun.
pub fn capture_screen() -> Result<Shot> {
    let bounds = virtual_screen();
    let mut surface = Surface::new(bounds.size())?;
    {
        let screen = ScreenDc::new()?;
        let memory = MemoryDc::new(surface.raw())?;
        let (width, height) = (to_i32(bounds.width()), to_i32(bounds.height()));
        // CAPTUREBLT menyertakan window transparan (layered) seperti menu dan tooltip.
        let mode = SRCCOPY | CAPTUREBLT;
        // SAFETY: kedua DC valid sampai akhir blok ini.
        unsafe {
            BitBlt(
                memory.raw(),
                0,
                0,
                width,
                height,
                Some(screen.raw()),
                bounds.left,
                bounds.top,
                mode,
            )
        }
        .doing("mengambil gambar layar")?;
    }
    surface.make_opaque();
    let to_local = |rect: Rect| rect.offset(-bounds.left, -bounds.top);
    Ok(Shot {
        surface,
        bounds,
        windows: visible_windows().into_iter().map(to_local).collect(),
        monitors: monitors().into_iter().map(to_local).collect(),
    })
}

fn virtual_screen() -> Rect {
    // SAFETY: GetSystemMetrics tidak punya prasyarat.
    let metric = |index| unsafe { GetSystemMetrics(index) };
    let (left, top) = (metric(SM_XVIRTUALSCREEN), metric(SM_YVIRTUALSCREEN));
    let size = |index| u32::try_from(metric(index)).unwrap_or(0);
    let size = Size::new(size(SM_CXVIRTUALSCREEN), size(SM_CYVIRTUALSCREEN));
    Rect::from_size(size).offset(left, top)
}

fn monitors() -> Vec<Rect> {
    unsafe extern "system" fn collect(_: HMONITOR, _: HDC, rect: *mut RECT, list: LPARAM) -> BOOL {
        // SAFETY: `list` adalah pointer ke Vec milik fungsi luar, yang menunggu sampai
        // enumerasi selesai. `rect` valid selama callback.
        unsafe { (*(list.0 as *mut Vec<Rect>)).push(to_rect(*rect)) };
        BOOL(1)
    }
    let mut list: Vec<Rect> = Vec::new();
    // SAFETY: callback hanya dipanggil selama panggilan ini, saat `list` masih hidup.
    unsafe {
        _ = EnumDisplayMonitors(None, None, Some(collect), LPARAM(&raw mut list as isize));
    }
    list
}

fn visible_windows() -> Vec<Rect> {
    unsafe extern "system" fn collect(hwnd: HWND, list: LPARAM) -> BOOL {
        if let Some(rect) = window_bounds(hwnd) {
            // SAFETY: `list` adalah pointer ke Vec milik fungsi luar, yang menunggu sampai
            // enumerasi selesai.
            unsafe { (*(list.0 as *mut Vec<Rect>)).push(rect) };
        }
        BOOL(1)
    }
    let mut list: Vec<Rect> = Vec::new();
    // SAFETY: callback hanya dipanggil selama panggilan ini, saat `list` masih hidup.
    unsafe { _ = EnumWindows(Some(collect), LPARAM(&raw mut list as isize)) };
    list
}

/// Batas window yang benar-benar terlihat user, `None` jika tidak layak dipilih.
fn window_bounds(hwnd: HWND) -> Option<Rect> {
    // SAFETY: semua fungsi ini menerima HWND apa pun dan gagal dengan aman jika window
    // sudah ditutup.
    unsafe {
        if !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() || hwnd == GetShellWindow()
        {
            return None;
        }
        // Window tembus klik (misalnya overlay FPS) tidak bisa menjadi tujuan klik.
        let style = GetWindowLongW(hwnd, GWL_EXSTYLE).cast_unsigned();
        if style & WS_EX_TRANSPARENT.0 != 0 {
            return None;
        }
    }
    // Window "cloaked" ada tetapi tidak tampil, misalnya di virtual desktop lain.
    if dwm_attribute::<u32>(hwnd, DWMWA_CLOAKED).is_some_and(|cloaked| cloaked != 0) {
        return None;
    }
    // GetWindowRect menyertakan bayangan; batas dari DWM tidak.
    let rect = dwm_attribute::<RECT>(hwnd, DWMWA_EXTENDED_FRAME_BOUNDS).or_else(|| {
        let mut rect = RECT::default();
        // SAFETY: `rect` valid untuk ditulis.
        unsafe { GetWindowRect(hwnd, &raw mut rect) }
            .ok()
            .map(|()| rect)
    })?;
    let rect = to_rect(rect);
    (!rect.is_empty()).then_some(rect)
}

fn dwm_attribute<T: Default>(hwnd: HWND, attribute: DWMWINDOWATTRIBUTE) -> Option<T> {
    let mut value = T::default();
    // SAFETY: DWM menolak panggilan jika ukuran `T` tidak sesuai dengan atribut yang diminta.
    unsafe { DwmGetWindowAttribute(hwnd, attribute, (&raw mut value).cast(), size_u32::<T>()) }
        .ok()
        .map(|()| value)
}
