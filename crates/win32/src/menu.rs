//! Menu popup bawaan Windows.

use snipzy_core::geometry::{Point, Rect};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CheckMenuRadioItem, CreatePopupMenu, DestroyMenu, MENU_ITEM_FLAGS, MF_BYCOMMAND,
    MF_CHECKED, MF_SEPARATOR, MF_STRING, MF_UNCHECKED, PostMessageW, SetForegroundWindow,
    SetMenuDefaultItem, TPM_LEFTALIGN, TPM_NONOTIFY, TPM_RETURNCMD, TPM_TOPALIGN, TPM_VERTICAL,
    TPMPARAMS, TrackPopupMenuEx, WM_NULL,
};
use windows::core::HSTRING;

use crate::from_rect;
use crate::system::size_u32;

/// Satu baris menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MenuItem {
    /// Perintah biasa.
    Action(String),
    /// Perintah utama, ditulis tebal. Paling banyak satu per menu.
    Default(String),
    /// Pilihan yang bisa dicentang.
    Check(String, bool),
    /// Salah satu dari beberapa pilihan; yang aktif diberi titik.
    Radio(String, bool),
    /// Garis pemisah.
    Separator,
}

/// Dari mana menu dibuka.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Anchor {
    /// Di bawah persegi ini (koordinat layar), tanpa menutupinya.
    Below(Rect),
    /// Dari ikon tray, di titik ini.
    Tray(Point),
}

/// Menampilkan menu dan menunggu pilihan. Mengembalikan indeks item yang dipilih.
pub(crate) fn track(owner: HWND, items: &[MenuItem], anchor: Anchor) -> Option<usize> {
    // SAFETY: menu dibuat, dipakai, dan dihancurkan di dalam blok ini; semua string hidup
    // sampai item ditambahkan (Windows menyalinnya); `owner` milik thread ini.
    unsafe {
        let menu = CreatePopupMenu().ok()?;
        for (index, item) in items.iter().enumerate() {
            let id = index + 1;
            let (flags, label): (MENU_ITEM_FLAGS, Option<&str>) = match item {
                MenuItem::Separator => (MF_SEPARATOR, None),
                MenuItem::Action(label) | MenuItem::Default(label) | MenuItem::Radio(label, _) => {
                    (MF_STRING, Some(label))
                }
                MenuItem::Check(label, on) => {
                    let check = if *on { MF_CHECKED } else { MF_UNCHECKED };
                    (MF_STRING | check, Some(label))
                }
            };
            let text = HSTRING::from(label.map_or_else(String::new, escape));
            if AppendMenuW(menu, flags, id, &text).is_err() {
                tracing::warn!("item menu gagal ditambahkan");
            }
            let id = u32::try_from(id).unwrap_or(0);
            match item {
                MenuItem::Radio(_, true) => {
                    _ = CheckMenuRadioItem(menu, id, id, id, MF_BYCOMMAND.0);
                }
                MenuItem::Default(_) => _ = SetMenuDefaultItem(menu, id, 0),
                _ => {}
            }
        }
        let flags = TPM_RETURNCMD | TPM_NONOTIFY | TPM_LEFTALIGN | TPM_TOPALIGN | TPM_VERTICAL;
        let chosen = match anchor {
            Anchor::Below(rect) => {
                let params = TPMPARAMS {
                    cbSize: size_u32::<TPMPARAMS>(),
                    rcExclude: from_rect(rect),
                };
                TrackPopupMenuEx(
                    menu,
                    flags.0,
                    rect.left,
                    rect.bottom,
                    owner,
                    Some(&raw const params),
                )
            }
            Anchor::Tray(at) => {
                // Tanpa ini menu tray tidak tertutup saat user mengklik di tempat lain.
                _ = SetForegroundWindow(owner);
                let chosen = TrackPopupMenuEx(menu, flags.0, at.x, at.y, owner, None);
                _ = PostMessageW(Some(owner), WM_NULL, WPARAM::default(), LPARAM::default());
                chosen
            }
        };
        _ = DestroyMenu(menu);
        usize::try_from(chosen.0).ok()?.checked_sub(1)
    }
}

/// `&` di menu menandai huruf pintas, jadi ditulis ganda agar tampil apa adanya.
fn escape(label: &str) -> String {
    label.replace('&', "&&")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ampersands_are_shown_literally() {
        assert_eq!(escape("Salin & simpan"), "Salin && simpan");
    }
}
