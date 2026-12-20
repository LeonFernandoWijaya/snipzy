//! Ikon di notification area (system tray).

use std::sync::OnceLock;

use snipzy_core::geometry::Point;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::Controls::{LIM_SMALL, LoadIconMetric};
use windows::Win32::UI::Shell::{
    NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_SHOWTIP, NIF_TIP, NIIF_INFO, NIM_ADD, NIM_DELETE,
    NIM_MODIFY, NIM_SETVERSION, NIN_SELECT, NOTIFYICON_VERSION_4, NOTIFYICONDATAW,
    NOTIFYICONDATAW_0, Shell_NotifyIconW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    DestroyIcon, HICON, RegisterWindowMessageW, WM_APP, WM_CONTEXTMENU,
};
use windows::core::{PCWSTR, w};

use crate::error::Context;
use crate::system::size_u32;
use crate::{Error, Result};

/// Pesan dari ikon tray ke window pemiliknya.
pub(crate) const WM_TRAY: u32 = WM_APP + 5;
const ICON_ID: u32 = 1;
const NIN_KEYSELECT: u32 = NIN_SELECT | 1;

/// Yang dilakukan user pada ikon tray.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayEvent {
    /// Klik kiri, atau Enter/Spasi saat ikon terpilih dengan keyboard.
    Activate,
    /// Klik kanan atau tombol menu; titiknya dalam koordinat layar.
    Menu(Point),
}

/// Ikon tray milik satu window. Ditambahkan lagi jika Explorer dimulai ulang.
#[derive(Debug)]
pub(crate) struct TrayIcon {
    icon: HICON,
    tooltip: String,
}

impl TrayIcon {
    pub(crate) fn new(resource: usize, tooltip: &str) -> Result<Self> {
        // SAFETY: nomor resource dikirim sebagai pointer sesuai konvensi MAKEINTRESOURCE;
        // ikon hasilnya milik kita dan dilepas di `Drop`.
        let icon = unsafe {
            LoadIconMetric(
                Some(crate::window::instance()),
                PCWSTR(std::ptr::without_provenance(resource)),
                LIM_SMALL,
            )
        }
        .doing("memuat ikon tray")?;
        Ok(Self {
            icon,
            tooltip: tooltip.to_owned(),
        })
    }

    fn data(&self, owner: HWND) -> NOTIFYICONDATAW {
        let mut data = NOTIFYICONDATAW {
            cbSize: size_u32::<NOTIFYICONDATAW>(),
            hWnd: owner,
            uID: ICON_ID,
            uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP,
            uCallbackMessage: WM_TRAY,
            hIcon: self.icon,
            Anonymous: NOTIFYICONDATAW_0 {
                uVersion: NOTIFYICON_VERSION_4,
            },
            ..Default::default()
        };
        copy_into(&mut data.szTip, &self.tooltip);
        data
    }

    /// Menampilkan ikon.
    pub(crate) fn show(&self, owner: HWND) -> Result<()> {
        let data = self.data(owner);
        // SAFETY: `data` valid selama panggilan dan `owner` milik thread ini.
        unsafe {
            if !Shell_NotifyIconW(NIM_ADD, &raw const data).as_bool() {
                return Err(Error::last("menampilkan ikon tray"));
            }
            _ = Shell_NotifyIconW(NIM_SETVERSION, &raw const data);
        }
        Ok(())
    }

    /// Menghapus ikon.
    pub(crate) fn hide(&self, owner: HWND) {
        let data = self.data(owner);
        // SAFETY: `data` valid selama panggilan; gagal dengan aman jika ikon sudah tidak ada.
        unsafe { _ = Shell_NotifyIconW(NIM_DELETE, &raw const data) };
    }

    /// Pemberitahuan singkat dari ikon tray.
    pub(crate) fn notify(&self, owner: HWND, title: &str, text: &str) {
        let mut data = self.data(owner);
        data.uFlags |= NIF_INFO;
        data.dwInfoFlags = NIIF_INFO;
        copy_into(&mut data.szInfoTitle, title);
        copy_into(&mut data.szInfo, text);
        // SAFETY: `data` valid selama panggilan.
        unsafe { _ = Shell_NotifyIconW(NIM_MODIFY, &raw const data) };
    }
}

impl Drop for TrayIcon {
    fn drop(&mut self) {
        // SAFETY: ikon dibuat `LoadIconMetric` dan hanya dipakai struct ini.
        unsafe { _ = DestroyIcon(self.icon) };
    }
}

/// Pesan yang disiarkan Explorer setelah taskbar dibuat ulang.
pub(crate) fn taskbar_created() -> u32 {
    static MESSAGE: OnceLock<u32> = OnceLock::new();
    // SAFETY: string statis; nilai nol berarti gagal dan tidak pernah cocok dengan pesan.
    *MESSAGE.get_or_init(|| unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) })
}

/// Menerjemahkan pesan `WM_TRAY` (format `NOTIFYICON_VERSION_4`).
pub(crate) fn decode(wparam: WPARAM, lparam: LPARAM) -> Option<TrayEvent> {
    let event = u32::from(crate::window::low_word(lparam.0.cast_unsigned()));
    let at = Point::new(
        crate::window::signed_low_word(wparam.0.cast_signed()),
        crate::window::signed_high_word(wparam.0.cast_signed()),
    );
    match event {
        NIN_SELECT | NIN_KEYSELECT => Some(TrayEvent::Activate),
        WM_CONTEXTMENU => Some(TrayEvent::Menu(at)),
        _ => None,
    }
}

/// Menyalin teks ke buffer UTF-16 berukuran tetap, terpotong dan selalu diakhiri nol.
fn copy_into(target: &mut [u16], text: &str) {
    let room = target.len().saturating_sub(1);
    let mut length = 0;
    for (slot, unit) in target.iter_mut().zip(text.encode_utf16().take(room)) {
        *slot = unit;
        length += 1;
    }
    // Jangan memotong di tengah pasangan surrogate.
    if length > 0 && (0xD800..0xDC00).contains(&target[length - 1]) {
        length -= 1;
    }
    target[length..].fill(0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_text_is_cut_and_terminated() {
        let mut buffer = [7_u16; 4];
        copy_into(&mut buffer, "abcdef");
        assert_eq!(buffer, [97, 98, 99, 0]);
    }

    #[test]
    fn emoji_is_never_cut_in_half() {
        let mut buffer = [7_u16; 3];
        copy_into(&mut buffer, "a😀");
        assert_eq!(buffer, [97, 0, 0]);
    }

    #[test]
    fn decodes_version_four_messages() {
        let at = WPARAM(0x0014_000A);
        assert_eq!(
            decode(at, LPARAM(isize::try_from(WM_CONTEXTMENU).unwrap())),
            Some(TrayEvent::Menu(Point::new(10, 20)))
        );
        assert_eq!(
            decode(at, LPARAM(isize::try_from(NIN_SELECT).unwrap())),
            Some(TrayEvent::Activate)
        );
        assert_eq!(decode(at, LPARAM(0x200)), None);
    }
}
