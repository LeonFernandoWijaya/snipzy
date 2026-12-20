//! Dialog bawaan Windows.

use std::os::windows::ffi::OsStringExt;
use std::path::{Path, PathBuf};

use snipzy_core::style::Rgb;
use windows::Win32::Foundation::{COLORREF, ERROR_CANCELLED, HWND};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree};
use windows::Win32::UI::Controls::Dialogs::{
    CC_ANYCOLOR, CC_FULLOPEN, CC_RGBINIT, CHOOSECOLORW, ChooseColorW,
};
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::{
    FOS_FORCEFILESYSTEM, FOS_OVERWRITEPROMPT, FOS_STRICTFILETYPES, FileSaveDialog, IFileSaveDialog,
    IShellItem, SHCreateItemFromParsingName, SIGDN_FILESYSPATH,
};
use windows::Win32::UI::WindowsAndMessaging::{
    IDNO, IDYES, MB_ICONERROR, MB_ICONWARNING, MB_OK, MB_SETFOREGROUND, MB_YESNOCANCEL, MessageBoxW,
};
use windows::core::{HSTRING, PCWSTR, w};

use crate::Result;
use crate::error::Context;
use crate::system::size_u32;
use crate::window::Window;

/// Isi dialog simpan.
#[derive(Debug, Clone)]
pub struct SaveRequest {
    /// Judul dialog.
    pub title: String,
    /// Nama jenis file, misalnya "Gambar PNG".
    pub filter_name: String,
    /// Nama file awal.
    pub file_name: String,
    /// Folder awal. `None` memakai pilihan Windows.
    pub folder: Option<PathBuf>,
}

/// Meminta lokasi file PNG. `None` jika user membatalkan.
///
/// Windows sendiri yang meminta konfirmasi jika file sudah ada.
pub fn ask_save_path<M: Send + 'static>(
    owner: &Window<M>,
    request: &SaveRequest,
) -> Result<Option<PathBuf>> {
    const ACTION: &str = "menampilkan dialog simpan";
    let filter_name = HSTRING::from(&request.filter_name);
    let filters = [COMDLG_FILTERSPEC {
        pszName: PCWSTR(filter_name.as_ptr()),
        pszSpec: w!("*.png"),
    }];
    // SAFETY: COM sudah disiapkan `Runtime` di UI thread, dan semua string hidup selama
    // dialog terbuka.
    unsafe {
        let dialog: IFileSaveDialog =
            CoCreateInstance(&FileSaveDialog, None, CLSCTX_INPROC_SERVER).doing(ACTION)?;
        dialog
            .SetOptions(FOS_OVERWRITEPROMPT | FOS_FORCEFILESYSTEM | FOS_STRICTFILETYPES)
            .doing(ACTION)?;
        dialog.SetFileTypes(&filters).doing(ACTION)?;
        dialog.SetDefaultExtension(w!("png")).doing(ACTION)?;
        dialog
            .SetTitle(&HSTRING::from(&request.title))
            .doing(ACTION)?;
        dialog
            .SetFileName(&HSTRING::from(&request.file_name))
            .doing(ACTION)?;
        if let Some(folder) = request.folder.as_deref().and_then(shell_folder) {
            dialog.SetFolder(&folder).doing(ACTION)?;
        }
        match dialog.Show(Some(owner.raw())) {
            Ok(()) => {}
            Err(e) if e.code() == ERROR_CANCELLED.to_hresult() => return Ok(None),
            Err(e) => return Err(e).doing(ACTION),
        }
        let item = dialog.GetResult().doing(ACTION)?;
        let name = item.GetDisplayName(SIGDN_FILESYSPATH).doing(ACTION)?;
        let path = PathBuf::from(std::ffi::OsString::from_wide(name.as_wide()));
        CoTaskMemFree(Some(name.as_ptr().cast()));
        Ok(Some(path))
    }
}

/// Folder yang sudah dihapus atau drive yang dilepas diabaikan.
fn shell_folder(path: &Path) -> Option<IShellItem> {
    // SAFETY: string hidup selama panggilan; tipe hasil sesuai IID yang diminta.
    unsafe { SHCreateItemFromParsingName(&HSTRING::from(path), None) }.ok()
}

/// Jawaban atas pertanyaan simpan.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    /// Ya.
    Yes,
    /// Tidak.
    No,
    /// Batal, atau dialog ditutup.
    Cancel,
}

/// Pertanyaan ya/tidak/batal.
#[must_use]
pub fn ask<M: Send + 'static>(owner: &Window<M>, title: &str, text: &str) -> Answer {
    let (title, text) = (HSTRING::from(title), HSTRING::from(text));
    // SAFETY: kedua string hidup selama dialog terbuka.
    match unsafe {
        MessageBoxW(
            Some(owner.raw()),
            &text,
            &title,
            MB_YESNOCANCEL | MB_ICONWARNING,
        )
    } {
        IDYES => Answer::Yes,
        IDNO => Answer::No,
        _ => Answer::Cancel,
    }
}

/// Dialog warna Windows. `custom` adalah 16 warna kustom yang diingat dialog; isinya
/// diperbarui sesuai perubahan user. `None` jika dibatalkan.
#[must_use]
pub fn choose_color<M: Send + 'static>(
    owner: &Window<M>,
    initial: Rgb,
    custom: &mut [Rgb; 16],
) -> Option<Rgb> {
    let mut colors = custom.map(colorref);
    let mut request = CHOOSECOLORW {
        lStructSize: size_u32::<CHOOSECOLORW>(),
        hwndOwner: owner.raw(),
        rgbResult: colorref(initial),
        lpCustColors: colors.as_mut_ptr(),
        Flags: CC_RGBINIT | CC_FULLOPEN | CC_ANYCOLOR,
        ..Default::default()
    };
    // SAFETY: `request` dan `colors` (16 COLORREF sesuai kontrak) hidup selama dialog.
    let chosen = unsafe { ChooseColorW(&raw mut request) }.as_bool();
    *custom = colors.map(from_colorref);
    chosen.then(|| from_colorref(request.rgbResult))
}

const fn colorref(color: Rgb) -> COLORREF {
    COLORREF(u32::from_le_bytes([color.r, color.g, color.b, 0]))
}

const fn from_colorref(value: COLORREF) -> Rgb {
    let [r, g, b, _] = value.0.to_le_bytes();
    Rgb { r, g, b }
}

/// Pesan error fatal, dipakai saat window aplikasi tidak tersedia.
pub fn show_fatal(title: &str, text: &str) {
    let (title, text) = (HSTRING::from(title), HSTRING::from(text));
    // SAFETY: kedua string hidup selama dialog terbuka; tanpa window pemilik.
    unsafe {
        MessageBoxW(
            None::<HWND>,
            &text,
            &title,
            MB_OK | MB_ICONERROR | MB_SETFOREGROUND,
        );
    }
}
