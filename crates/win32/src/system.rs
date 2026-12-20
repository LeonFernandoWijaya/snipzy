//! Pengaturan OS: tema, font, bahasa, waktu, monitor, dan instance tunggal.

use snipzy_core::file_name::LocalTime;
use snipzy_core::geometry::{Point, Rect};
use snipzy_core::style::Rgb;
use windows::Win32::Foundation::ERROR_FILE_NOT_FOUND;
use windows::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, POINT};
use windows::Win32::Globalization::GetUserDefaultUILanguage;
use windows::Win32::Graphics::Gdi::{
    COLOR_BTNTEXT, COLOR_GRAYTEXT, COLOR_HIGHLIGHT, COLOR_HIGHLIGHTTEXT, COLOR_WINDOW,
    COLOR_WINDOWTEXT, GetMonitorInfoW, GetSysColor, HMONITOR, MONITOR_DEFAULTTONEAREST,
    MONITORINFO, MonitorFromPoint, MonitorFromRect, SYS_COLOR_INDEX,
};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};
use windows::Win32::System::Registry::{
    HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_DWORD, RRF_RT_REG_SZ, RegDeleteKeyValueW, RegGetValueW,
    RegSetKeyValueW,
};
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW};
use windows::Win32::UI::Controls::{
    ICC_BAR_CLASSES, ICC_STANDARD_CLASSES, INITCOMMONCONTROLSEX, InitCommonControlsEx,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetCaretBlinkTime, GetCursorPos, NONCLIENTMETRICSW, SPI_GETCLIENTAREAANIMATION,
    SPI_GETHIGHCONTRAST, SPI_GETNONCLIENTMETRICS, SYSTEM_PARAMETERS_INFO_ACTION,
    SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW,
};
use windows::core::{BOOL, PCWSTR, w};

use crate::error::Context;
use crate::{Result, from_rect, to_point, to_rect, wide};

/// COM dan common controls untuk UI thread. Simpan selama aplikasi berjalan.
#[derive(Debug)]
pub struct Runtime(());

impl Runtime {
    /// Menyiapkan UI thread.
    pub fn start() -> Result<Self> {
        // SAFETY: dipasangkan dengan CoUninitialize di `Drop`, di thread yang sama karena
        // `Runtime` hanya dipegang `main`.
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }
            .ok()
            .doing("menyiapkan COM")?;
        let classes = INITCOMMONCONTROLSEX {
            dwSize: size_u32::<INITCOMMONCONTROLSEX>(),
            dwICC: ICC_STANDARD_CLASSES | ICC_BAR_CLASSES,
        };
        // SAFETY: `classes` valid selama panggilan. Kegagalan hanya menghilangkan tooltip.
        unsafe { _ = InitCommonControlsEx(&raw const classes) };
        Ok(Self(()))
    }
}

impl Drop for Runtime {
    fn drop(&mut self) {
        // SAFETY: pasangan dari CoInitializeEx yang berhasil di `start`.
        unsafe { CoUninitialize() };
    }
}

/// Warna wajib saat user mengaktifkan mode kontras tinggi.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HighContrast {
    /// Latar.
    pub background: Rgb,
    /// Teks.
    pub text: Rgb,
    /// Teks tombol.
    pub button_text: Rgb,
    /// Teks nonaktif.
    pub disabled: Rgb,
    /// Latar elemen terpilih.
    pub highlight: Rgb,
    /// Teks di atas `highlight`.
    pub highlight_text: Rgb,
}

/// Preferensi tampilan dari Windows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Appearance {
    /// Mode gelap aktif untuk aplikasi.
    pub dark: bool,
    /// Warna aksen.
    pub accent: Rgb,
    /// Warna kontras tinggi, jika mode itu aktif.
    pub high_contrast: Option<HighContrast>,
    /// Skala ukuran teks dari pengaturan Aksesibilitas (1 sampai 2,25).
    pub text_scale: f32,
    /// Apakah animasi diizinkan.
    pub animations: bool,
}

impl Appearance {
    /// Membaca pengaturan saat ini.
    #[must_use]
    pub fn current() -> Self {
        let personalize = w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize");
        let dark = registry_u32(personalize, w!("AppsUseLightTheme")) == Some(0);
        // Disimpan sebagai 0xAABBGGRR.
        let accent = registry_u32(w!(r"Software\Microsoft\Windows\DWM"), w!("AccentColor"))
            .map_or(Rgb::hex(0x00_67_C0), from_colorref);
        let scale = registry_u32(
            w!(r"Software\Microsoft\Accessibility"),
            w!("TextScaleFactor"),
        );
        let scale = u16::try_from(scale.unwrap_or(100).clamp(100, 225)).unwrap_or(100);
        Self {
            dark,
            accent,
            high_contrast: high_contrast(),
            text_scale: f32::from(scale) / 100.0,
            animations: animations_enabled(),
        }
    }
}

fn high_contrast() -> Option<HighContrast> {
    let mut info = HIGHCONTRASTW {
        cbSize: size_u32::<HIGHCONTRASTW>(),
        ..Default::default()
    };
    read_parameter(SPI_GETHIGHCONTRAST, info.cbSize, &mut info)?;
    info.dwFlags
        .contains(HCF_HIGHCONTRASTON)
        .then(|| HighContrast {
            background: system_color(COLOR_WINDOW),
            text: system_color(COLOR_WINDOWTEXT),
            button_text: system_color(COLOR_BTNTEXT),
            disabled: system_color(COLOR_GRAYTEXT),
            highlight: system_color(COLOR_HIGHLIGHT),
            highlight_text: system_color(COLOR_HIGHLIGHTTEXT),
        })
}

fn animations_enabled() -> bool {
    let mut enabled = BOOL(1);
    read_parameter(SPI_GETCLIENTAREAANIMATION, 0, &mut enabled);
    enabled.as_bool()
}

/// Nama font antarmuka Windows.
#[must_use]
pub fn ui_font() -> String {
    let mut metrics = NONCLIENTMETRICSW {
        cbSize: size_u32::<NONCLIENTMETRICSW>(),
        ..Default::default()
    };
    let name = read_parameter(SPI_GETNONCLIENTMETRICS, metrics.cbSize, &mut metrics).map(|()| {
        let face = metrics.lfMessageFont.lfFaceName;
        let len = face
            .iter()
            .position(|unit| *unit == 0)
            .unwrap_or(face.len());
        String::from_utf16_lossy(&face[..len])
    });
    name.filter(|name| !name.is_empty())
        .unwrap_or_else(|| "Segoe UI".to_owned())
}

/// Apakah bahasa Windows adalah bahasa Indonesia.
#[must_use]
pub fn is_indonesian() -> bool {
    const PRIMARY_LANGUAGE_MASK: u16 = 0x3FF;
    const LANG_INDONESIAN: u16 = 0x21;
    // SAFETY: fungsi tanpa argumen dan tanpa prasyarat.
    let language = unsafe { GetUserDefaultUILanguage() };
    language & PRIMARY_LANGUAGE_MASK == LANG_INDONESIAN
}

/// Waktu lokal saat ini.
#[must_use]
pub fn local_time() -> LocalTime {
    // SAFETY: fungsi tanpa argumen dan tanpa prasyarat.
    let now = unsafe { GetLocalTime() };
    LocalTime {
        year: now.wYear,
        month: now.wMonth,
        day: now.wDay,
        hour: now.wHour,
        minute: now.wMinute,
        second: now.wSecond,
    }
}

/// Interval kedip kursor ketik, `None` jika user mematikan kedipan.
#[must_use]
pub fn caret_blink() -> Option<std::time::Duration> {
    // SAFETY: fungsi tanpa argumen dan tanpa prasyarat.
    let millis = unsafe { GetCaretBlinkTime() };
    (millis != u32::MAX && millis > 0).then(|| std::time::Duration::from_millis(millis.into()))
}

/// Area kerja (tanpa taskbar) dari monitor yang paling dekat dengan `rect`.
#[must_use]
pub fn work_area_near(rect: Rect) -> Rect {
    let rect = from_rect(rect);
    // SAFETY: `rect` valid selama panggilan; flag NEAREST selalu memberi monitor yang sah.
    let monitor = unsafe { MonitorFromRect(&raw const rect, MONITOR_DEFAULTTONEAREST) };
    monitor_info(monitor).map_or(FALLBACK_AREA, |info| to_rect(info.rcWork))
}

/// Area kerja dari monitor tempat pointer berada.
#[must_use]
pub fn work_area_at_pointer() -> Rect {
    let p = pointer_position();
    let p = POINT { x: p.x, y: p.y };
    // SAFETY: tidak ada prasyarat; flag NEAREST selalu memberi monitor yang sah.
    let monitor = unsafe { MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST) };
    monitor_info(monitor).map_or(FALLBACK_AREA, |info| to_rect(info.rcWork))
}

const FALLBACK_AREA: Rect = Rect::new(0, 0, 1280, 720);

/// Posisi pointer di layar.
#[must_use]
pub fn pointer_position() -> Point {
    let mut p = POINT::default();
    // SAFETY: `p` valid untuk ditulis. Jika gagal, (0, 0) tetap posisi yang masuk akal.
    unsafe { _ = GetCursorPos(&raw mut p) };
    to_point(p)
}

pub(crate) fn monitor_info(monitor: HMONITOR) -> Option<MONITORINFO> {
    let mut info = MONITORINFO {
        cbSize: size_u32::<MONITORINFO>(),
        ..Default::default()
    };
    // SAFETY: `info` valid untuk ditulis dan `cbSize` sudah diisi.
    unsafe { GetMonitorInfoW(monitor, &raw mut info) }
        .as_bool()
        .then_some(info)
}

/// Penanda bahwa proses ini adalah satu-satunya instance aplikasi.
#[derive(Debug)]
pub struct SingleInstance(HANDLE);

impl SingleInstance {
    /// `None` jika instance lain sudah berjalan di sesi yang sama.
    pub fn acquire(name: &str) -> Result<Option<Self>> {
        let name = wide(&format!(r"Local\{name}"));
        // SAFETY: `name` berakhiran nol dan hidup selama panggilan. GetLastError dibaca
        // sebelum panggilan Win32 lain sehingga masih milik CreateMutexW.
        let (handle, existed) = unsafe {
            let handle = CreateMutexW(None, false, PCWSTR(name.as_ptr()));
            (handle, GetLastError() == ERROR_ALREADY_EXISTS)
        };
        let guard = Self(handle.doing("memeriksa instance lain")?);
        Ok((!existed).then_some(guard))
    }
}

impl Drop for SingleInstance {
    fn drop(&mut self) {
        // SAFETY: handle dimiliki struct ini dan hanya ditutup sekali.
        unsafe { _ = CloseHandle(self.0) };
    }
}

const RUN_KEY: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Run");
const RUN_VALUE: PCWSTR = w!("Snipzy");

/// Perintah yang ditulis ke Run key: path program ini dalam tanda kutip, lalu `argument`.
fn startup_command(argument: &str) -> Option<String> {
    let exe = std::env::current_exe().ok()?;
    Some(format!("\"{}\" {argument}", exe.to_str()?))
}

/// Apakah Windows menjalankan program ini (di lokasinya sekarang) saat user login.
#[must_use]
pub fn starts_with_windows(argument: &str) -> bool {
    let Some(expected) = startup_command(argument) else {
        return false;
    };
    let mut buffer = vec![0_u16; 1024];
    let mut len = u32::try_from(buffer.len() * 2).unwrap_or(u32::MAX);
    // SAFETY: `len` adalah ukuran `buffer` dalam byte; RegGetValueW menulis paling banyak
    // sebanyak itu dan menjamin string diakhiri nol untuk RRF_RT_REG_SZ.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            RUN_KEY,
            RUN_VALUE,
            RRF_RT_REG_SZ,
            None,
            Some(buffer.as_mut_ptr().cast()),
            Some(&raw mut len),
        )
    };
    if status.is_err() {
        return false;
    }
    let units = (len as usize / 2).min(buffer.len());
    let value = String::from_utf16_lossy(&buffer[..units]);
    value.trim_end_matches('\0').eq_ignore_ascii_case(&expected)
}

/// Menyalakan atau mematikan start otomatis saat user login. Hanya untuk user ini
/// (HKCU), tanpa hak administrator.
pub fn set_starts_with_windows(enabled: bool, argument: &str) -> Result<()> {
    const ACTION: &str = "mengubah start otomatis";
    if !enabled {
        // SAFETY: kedua string statis.
        let status = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN_KEY, RUN_VALUE) };
        if status == ERROR_FILE_NOT_FOUND {
            return Ok(());
        }
        return status.ok().doing(ACTION);
    }
    let command = startup_command(argument)
        .ok_or_else(|| windows::core::Error::from(ERROR_FILE_NOT_FOUND))
        .doing(ACTION)?;
    let data = wide(&command);
    let bytes = u32::try_from(data.len() * 2).unwrap_or(u32::MAX);
    // SAFETY: `data` berakhiran nol, hidup selama panggilan, dan `bytes` adalah ukurannya.
    let status = unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            RUN_KEY,
            RUN_VALUE,
            REG_SZ.0,
            Some(data.as_ptr().cast()),
            bytes,
        )
    };
    status.ok().doing(ACTION)
}

fn registry_u32(key: PCWSTR, value: PCWSTR) -> Option<u32> {
    let mut data = 0_u32;
    let mut len = size_u32::<u32>();
    // SAFETY: flag RRF_RT_REG_DWORD menjamin hanya 4 byte yang ditulis ke `data`.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key,
            value,
            RRF_RT_REG_DWORD,
            None,
            Some((&raw mut data).cast()),
            Some(&raw mut len),
        )
    };
    status.is_ok().then_some(data)
}

/// Membaca parameter sistem. `T` harus struct yang sesuai dengan `action`.
fn read_parameter<T>(action: SYSTEM_PARAMETERS_INFO_ACTION, size: u32, out: &mut T) -> Option<()> {
    // SAFETY: hanya dipanggil dari modul ini dengan pasangan action dan tipe yang cocok,
    // dan struct yang membutuhkannya sudah mengisi `cbSize`.
    unsafe {
        SystemParametersInfoW(
            action,
            size,
            Some((&raw mut *out).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS::default(),
        )
    }
    .ok()
}

fn system_color(index: SYS_COLOR_INDEX) -> Rgb {
    // SAFETY: fungsi tanpa prasyarat.
    from_colorref(unsafe { GetSysColor(index) })
}

const fn from_colorref(value: u32) -> Rgb {
    let [r, g, b, _] = value.to_le_bytes();
    Rgb { r, g, b }
}

/// Ukuran struct untuk field `cbSize`.
pub(crate) const fn size_u32<T>() -> u32 {
    // Semua struct Win32 jauh di bawah 4 GB.
    #[allow(clippy::cast_possible_truncation)]
    return size_of::<T>() as u32;
}
