//! Window, tombol, dan antrean event.
//!
//! Setiap window punya satu [`Handler`]. Win32 bisa memanggil window procedure secara
//! bersarang (misalnya `SetWindowPos` langsung mengirim `WM_SIZE`), jadi event yang datang
//! saat handler sibuk diantrekan dan dijalankan setelahnya. Handler karena itu selalu
//! melihat state yang konsisten.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::Rc;
use std::sync::mpsc;
use std::time::Duration;

use snipzy_core::geometry::{Point, Rect, Size, round, to_f32, to_i32};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DWM_SYSTEMBACKDROP_TYPE, DWMSBT_NONE, DWMSBT_TRANSIENTWINDOW, DWMWA_SYSTEMBACKDROP_TYPE,
    DWMWA_TRANSITIONS_FORCEDISABLED, DWMWA_USE_IMMERSIVE_DARK_MODE, DwmExtendFrameIntoClientArea,
    DwmSetWindowAttribute,
};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, EndPaint, HDC, InvalidateRect, MONITOR_DEFAULTTONEAREST, MonitorFromWindow,
    PAINTSTRUCT, ScreenToClient,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{
    DRAWITEMSTRUCT, MARGINS, ODS_DISABLED, ODS_FLAGS, ODS_FOCUS, ODS_NOFOCUSRECT, ODS_SELECTED,
    TOOLTIPS_CLASSW, TTF_IDISHWND, TTF_SUBCLASS, TTM_ADDTOOLW, TTM_UPDATETIPTEXTW, TTS_ALWAYSTIP,
    TTS_NOPREFIX, TTTOOLINFOW, WM_MOUSELEAVE,
};
use windows::Win32::UI::HiDpi::{AdjustWindowRectExForDpi, GetDpiForWindow};
use windows::Win32::UI::Input::Ime::{
    CFS_POINT, COMPOSITIONFORM, ImmGetContext, ImmReleaseContext, ImmSetCompositionWindow,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    EnableWindow, GetFocus, GetKeyState, HOT_KEY_MODIFIERS, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT,
    MOD_SHIFT, RegisterHotKey, ReleaseCapture, SetCapture, SetFocus, TME_LEAVE, TRACKMOUSEEVENT,
    TrackMouseEvent, VIRTUAL_KEY, VK_BACK, VK_CONTROL, VK_DELETE, VK_DOWN, VK_END, VK_ESCAPE,
    VK_F2, VK_HOME, VK_LEFT, VK_MENU, VK_RETURN, VK_RIGHT, VK_SHIFT, VK_TAB, VK_UP,
};
use windows::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, BM_CLICK, BN_CLICKED, BN_DBLCLK, BS_OWNERDRAW, CREATESTRUCTW,
    CS_DBLCLKS, CW_USEDEFAULT, CreateWindowExW, DLGC_WANTARROWS, DLGC_WANTCHARS, DefWindowProcW,
    DestroyWindow, DispatchMessageW, FindWindowW, GA_ROOT, GWLP_USERDATA, GetAncestor,
    GetClientRect, GetDlgCtrlID, GetMessageW, GetNextDlgTabItem, GetWindowLongPtrW,
    GetWindowPlacement, GetWindowRect, GetWindowTextLengthW, GetWindowTextW,
    GetWindowThreadProcessId, HMENU, HTCLIENT, HWND_TOPMOST, IDC_ARROW, IDC_CROSS, IDC_IBEAM,
    IDC_SIZEALL, IDC_SIZENESW, IDC_SIZENS, IDC_SIZENWSE, IDC_SIZEWE, IsChild, IsDialogMessageW,
    IsIconic, IsWindowVisible, KillTimer, LoadCursorW, LoadIconW, MINMAXINFO, MSG, PostMessageW,
    PostQuitMessage, RegisterClassExW, SIZE_MINIMIZED, SW_HIDE, SW_RESTORE, SW_SHOW,
    SW_SHOWMAXIMIZED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SendMessageW,
    SetCursor, SetForegroundWindow, SetTimer, SetWindowLongPtrW, SetWindowPos, SetWindowTextW,
    ShowWindow, TranslateMessage, USER_DEFAULT_SCREEN_DPI, WA_INACTIVE, WINDOW_EX_STYLE,
    WINDOW_STYLE, WINDOWPLACEMENT, WM_ACTIVATE, WM_APP, WM_CAPTURECHANGED, WM_CHAR, WM_CLOSE,
    WM_COMMAND, WM_DESTROY, WM_DPICHANGED, WM_DRAWITEM, WM_DWMCOLORIZATIONCOLORCHANGED,
    WM_ENDSESSION, WM_ERASEBKGND, WM_GETDLGCODE, WM_GETMINMAXINFO, WM_HOTKEY,
    WM_IME_STARTCOMPOSITION, WM_KEYDOWN, WM_KILLFOCUS, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN,
    WM_LBUTTONUP, WM_MOUSEMOVE, WM_NCCREATE, WM_NCDESTROY, WM_PAINT, WM_RBUTTONUP, WM_SETCURSOR,
    WM_SETFOCUS, WM_SETTINGCHANGE, WM_SIZE, WM_SYSCOLORCHANGE, WM_SYSKEYDOWN, WM_TIMER,
    WNDCLASSEXW, WPF_RESTORETOMAXIMIZED, WS_CHILD, WS_CLIPCHILDREN, WS_CLIPSIBLINGS,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_OVERLAPPEDWINDOW, WS_POPUP, WS_TABSTOP, WS_VISIBLE,
};
use windows::core::{BOOL, HSTRING, PCWSTR, PWSTR, w};

use crate::error::Context;
use crate::menu::{self, Anchor, MenuItem};
use crate::surface::Surface;
use crate::system::{monitor_info, size_u32};
use crate::tray::{self, TrayEvent, TrayIcon};
use crate::{Error, Result, clipboard, from_rect, to_point, to_rect, wide};

const MAIN_CLASS: PCWSTR = w!("Snipzy.Main");
const PLAIN_CLASS: PCWSTR = w!("Snipzy.Plain");

/// Nomor resource ikon yang ditanam `build.rs` crate `snipzy`.
const ICON_RESOURCE: usize = 1;

/// Ada pesan baru dari thread lain di antrean.
const WM_WAKE: u32 = WM_APP + 1;
/// Tombol keyboard, dikirim message loop sebelum diproses Windows. Hasil 1 = sudah ditangani.
const WM_KEY: u32 = WM_APP + 2;
/// Pointer masuk (1) atau keluar (0) dari tombol.
const WM_HOVER: u32 = WM_APP + 3;
/// Perintah dari instance kedua.
const WM_REMOTE: u32 = WM_APP + 4;

/// Identitas kontrol di dalam window. Mulai dari 100 agar tidak bentrok dengan `IDOK` dkk.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ControlId(pub u16);

/// Identitas timer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimerId(pub usize);

/// Tempat event terjadi atau yang akan digambar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    /// Window utama di luar kontrol.
    Root,
    /// Salah satu kontrol.
    Control(ControlId),
}

/// Tombol modifier yang sedang ditekan.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Modifiers {
    /// Shift.
    pub shift: bool,
    /// Ctrl.
    pub ctrl: bool,
    /// Alt.
    pub alt: bool,
}

/// Tombol yang dikenali aplikasi.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum Key {
    Escape,
    Enter,
    Backspace,
    Delete,
    Tab,
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    F2,
    /// Huruf A sampai Z.
    Letter(char),
}

/// Satu penekanan tombol keyboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyPress {
    /// Tombolnya.
    pub key: Key,
    /// Modifier yang ikut ditekan.
    pub modifiers: Modifiers,
    /// Kontrol yang sedang fokus.
    pub focus: Option<ControlId>,
}

/// Perintah dari instance aplikasi lain.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RemoteCommand {
    /// Tampilkan window.
    Show,
    /// Langsung ambil screenshot.
    Snip,
}

/// Bentuk pointer mouse.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[allow(missing_docs)]
pub enum Cursor {
    #[default]
    Arrow,
    Cross,
    Text,
    Move,
    ResizeHorizontal,
    ResizeVertical,
    ResizeDiagonal,
    ResizeAntiDiagonal,
}

/// Kejadian yang diterima [`Handler`].
#[derive(Debug)]
pub enum Event<M> {
    /// Tombol diklik atau diaktifkan lewat keyboard.
    Clicked(ControlId),
    /// Pointer masuk atau keluar dari tombol.
    Hover {
        /// Tombolnya.
        id: ControlId,
        /// `true` saat masuk.
        inside: bool,
    },
    /// Fokus keyboard masuk atau keluar dari view.
    FocusChanged,
    /// Tombol kiri mouse ditekan.
    PointerPressed {
        /// Tempat kejadiannya.
        target: Target,
        /// Posisi relatif terhadap target.
        at: Point,
        /// 1 untuk klik tunggal, 2 untuk ganda.
        clicks: u8,
        /// Modifier.
        modifiers: Modifiers,
    },
    /// Mouse bergerak.
    PointerMoved {
        /// Tempat kejadiannya.
        target: Target,
        /// Posisi relatif terhadap target.
        at: Point,
        /// Apakah tombol kiri sedang ditahan.
        pressed: bool,
        /// Modifier.
        modifiers: Modifiers,
    },
    /// Tombol kiri mouse dilepas.
    PointerReleased {
        /// Tempat kejadiannya.
        target: Target,
        /// Posisi relatif terhadap target.
        at: Point,
    },
    /// Drag terputus, misalnya karena window lain mengambil alih mouse.
    PointerCancelled,
    /// Klik kanan.
    SecondaryClicked,
    /// Karakter hasil ketikan, termasuk dari IME.
    Char(char),
    /// Ukuran atau DPI berubah.
    Resized,
    /// Tema, aksen, atau pengaturan aksesibilitas berubah.
    AppearanceChanged,
    /// Timer berbunyi.
    Timer(TimerId),
    /// Hotkey global ditekan.
    Hotkey,
    /// User meminta window ditutup.
    CloseRequested,
    /// Instance kedua dijalankan.
    Remote(RemoteCommand),
    /// User memakai ikon tray.
    Tray(TrayEvent),
    /// Windows akan logoff atau dimatikan; simpan yang perlu disimpan sekarang.
    SessionEnding,
    /// Pesan dari [`Proxy`] atau [`Window::run_modal`].
    Message(M),
}

/// Keadaan kontrol saat digambar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ControlState {
    /// Sedang ditekan.
    pub pressed: bool,
    /// Tidak bisa dipakai.
    pub disabled: bool,
    /// Fokus keyboard perlu ditampilkan.
    pub focus_ring: bool,
}

/// Permintaan menggambar satu target.
#[derive(Debug)]
pub struct Paint<'a> {
    /// Yang digambar.
    pub target: Target,
    /// Bagian target yang dicakup `surface`.
    pub area: Rect,
    /// Ukuran penuh target.
    pub size: Size,
    /// Keadaan kontrol.
    pub state: ControlState,
    /// Buffer tujuan, sebesar `area`.
    pub surface: &'a mut Surface,
}

/// Logika satu window.
pub trait Handler<M> {
    /// Menangani event.
    fn event(&mut self, window: &Window<M>, event: Event<M>);
    /// Menangani tombol keyboard. `false` meneruskannya ke Windows.
    fn key(&mut self, window: &Window<M>, press: KeyPress) -> bool;
    /// Menggambar.
    fn paint(&mut self, window: &Window<M>, paint: &mut Paint<'_>);
}

/// Jenis window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Window aplikasi. Menutupnya mengakhiri message loop.
    Main {
        /// Ukuran minimum area client dalam pixel logis.
        min_size: Size,
    },
    /// Penutup layar tanpa bingkai, selalu paling depan.
    Overlay,
}

/// Posisi window untuk diingat.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Placement {
    /// Batas saat tidak dimaksimalkan, dalam koordinat layar.
    pub bounds: Rect,
    /// Apakah dimaksimalkan.
    pub maximized: bool,
}

type ModalTask<M> = Box<dyn FnOnce(&Window<M>) -> M>;

struct Child {
    id: ControlId,
    hwnd: HWND,
    button: bool,
    hot: Cell<bool>,
}

struct State<M> {
    hwnd: Cell<HWND>,
    kind: Kind,
    handler: RefCell<Option<Box<dyn Handler<M>>>>,
    events: RefCell<VecDeque<Event<M>>>,
    modals: RefCell<VecDeque<ModalTask<M>>>,
    sender: mpsc::Sender<M>,
    inbox: mpsc::Receiver<M>,
    children: RefCell<Vec<Child>>,
    tooltip: Cell<HWND>,
    last_focus: Cell<HWND>,
    cursor: Cell<Cursor>,
    pressed: Cell<bool>,
    ime_at: Cell<Point>,
    high_surrogate: Cell<Option<u16>>,
    tray: RefCell<Option<TrayIcon>>,
}

/// Pegangan ke sebuah window. Murah di-clone dan hanya untuk UI thread.
pub struct Window<M>(Rc<State<M>>);

impl<M> Clone for Window<M> {
    fn clone(&self) -> Self {
        Self(Rc::clone(&self.0))
    }
}

impl<M> std::fmt::Debug for Window<M> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("Window").field(&self.0.hwnd.get()).finish()
    }
}

/// Pengirim pesan ke window dari thread mana pun.
pub struct Proxy<M> {
    sender: mpsc::Sender<M>,
    hwnd: isize,
}

impl<M> Clone for Proxy<M> {
    fn clone(&self) -> Self {
        Self {
            sender: self.sender.clone(),
            hwnd: self.hwnd,
        }
    }
}

impl<M> std::fmt::Debug for Proxy<M> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Proxy")
            .field("hwnd", &self.hwnd)
            .finish_non_exhaustive()
    }
}

impl<M> Proxy<M> {
    /// Mengirim pesan. Diabaikan jika window sudah ditutup.
    pub fn send(&self, message: M) {
        if self.sender.send(message).is_ok() {
            let hwnd = HWND(self.hwnd as *mut _);
            // SAFETY: PostMessageW aman dari thread mana pun dan gagal dengan aman jika
            // window sudah tidak ada.
            unsafe { _ = PostMessageW(Some(hwnd), WM_WAKE, WPARAM(0), LPARAM(0)) };
        }
    }
}

impl<M: Send + 'static> Window<M> {
    /// Membuat window tersembunyi lalu memasang handler-nya.
    ///
    /// `bounds` adalah batas luar window dalam koordinat layar.
    pub fn create<H: Handler<M> + 'static>(
        title: &str,
        kind: Kind,
        bounds: Rect,
        build: impl FnOnce(&Self) -> Result<H>,
    ) -> Result<Self> {
        register_classes();
        let (sender, inbox) = mpsc::channel();
        let state = Rc::new(State {
            hwnd: Cell::new(HWND::default()),
            kind,
            handler: RefCell::new(None),
            events: RefCell::default(),
            modals: RefCell::default(),
            sender,
            inbox,
            children: RefCell::default(),
            tooltip: Cell::new(HWND::default()),
            last_focus: Cell::new(HWND::default()),
            cursor: Cell::default(),
            pressed: Cell::new(false),
            ime_at: Cell::default(),
            high_surrogate: Cell::new(None),
            tray: RefCell::new(None),
        });
        let (class, style, ex_style) = match kind {
            Kind::Main { .. } => (
                MAIN_CLASS,
                WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
                WINDOW_EX_STYLE(0),
            ),
            Kind::Overlay => (PLAIN_CLASS, WS_POPUP, WS_EX_TOPMOST | WS_EX_TOOLWINDOW),
        };
        create_raw(
            class,
            &HSTRING::from(title),
            style,
            ex_style,
            bounds,
            None,
            state.clone(),
        )?;
        let window = Self(state);
        match build(&window) {
            Ok(handler) => {
                window.0.handler.replace(Some(Box::new(handler)));
                Ok(window)
            }
            Err(error) => {
                window.destroy();
                Err(error)
            }
        }
    }

    pub(crate) fn raw(&self) -> HWND {
        self.0.hwnd.get()
    }

    /// Pengirim pesan untuk thread lain.
    #[must_use]
    pub fn proxy(&self) -> Proxy<M> {
        Proxy {
            sender: self.0.sender.clone(),
            hwnd: self.raw().0 as isize,
        }
    }

    /// Menjalankan dialog modal setelah handler selesai, lalu mengirim hasilnya sebagai
    /// [`Event::Message`]. Selama dialog terbuka, window tetap bisa digambar ulang.
    pub fn run_modal(&self, task: impl FnOnce(&Self) -> M + 'static) {
        self.0.modals.borrow_mut().push_back(Box::new(task));
    }

    // ----- Kontrol -----

    /// Menambah tombol yang digambar handler. Urutan penambahan adalah urutan Tab.
    pub fn add_button(&self, id: ControlId) -> Result<()> {
        let style = WS_CHILD | WS_VISIBLE | WS_TABSTOP | WINDOW_STYLE(BS_OWNERDRAW.cast_unsigned());
        // SAFETY: kelas "BUTTON" selalu tersedia; parent adalah window milik thread ini.
        let hwnd = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("BUTTON"),
                w!(""),
                style,
                0,
                0,
                0,
                0,
                Some(self.raw()),
                Some(menu_id(id)),
                Some(instance()),
                None,
            )
        }
        .doing("membuat tombol")?;
        // SAFETY: `button_proc` melepas dirinya sendiri saat tombol dihancurkan.
        unsafe { _ = SetWindowSubclass(hwnd, Some(button_proc), usize::from(id.0), 0) };
        self.add_tooltip(hwnd);
        self.remember_child(id, hwnd, true);
        Ok(())
    }

    /// Menambah area yang digambar handler dan menerima mouse serta keyboard.
    pub fn add_view(&self, id: ControlId) -> Result<()> {
        let style = WS_CHILD | WS_VISIBLE | WS_TABSTOP | WS_CLIPSIBLINGS;
        let parent = Some((self.raw(), id));
        let state = self.0.clone();
        let empty = HSTRING::new();
        let hwnd = create_raw(
            PLAIN_CLASS,
            &empty,
            style,
            WINDOW_EX_STYLE(0),
            Rect::default(),
            parent,
            state,
        )?;
        self.remember_child(id, hwnd, false);
        Ok(())
    }

    fn remember_child(&self, id: ControlId, hwnd: HWND, button: bool) {
        self.0.children.borrow_mut().push(Child {
            id,
            hwnd,
            button,
            hot: Cell::new(false),
        });
    }

    fn child(&self, id: ControlId) -> Option<HWND> {
        self.0
            .children
            .borrow()
            .iter()
            .find(|child| child.id == id)
            .map(|child| child.hwnd)
    }

    fn target_hwnd(&self, target: Target) -> Option<HWND> {
        match target {
            Target::Root => Some(self.raw()),
            Target::Control(id) => self.child(id),
        }
    }

    fn add_tooltip(&self, tool: HWND) {
        if self.0.tooltip.get().is_invalid() {
            let style = WS_POPUP | WINDOW_STYLE(TTS_ALWAYSTIP | TTS_NOPREFIX);
            // SAFETY: kelas tooltip didaftarkan `Runtime::start`. Tanpa itu pembuatan gagal
            // dan tombol hanya kehilangan tooltip.
            let created = unsafe {
                CreateWindowExW(
                    WS_EX_TOPMOST,
                    TOOLTIPS_CLASSW,
                    w!(""),
                    style,
                    CW_USEDEFAULT,
                    CW_USEDEFAULT,
                    CW_USEDEFAULT,
                    CW_USEDEFAULT,
                    Some(self.raw()),
                    None,
                    Some(instance()),
                    None,
                )
            };
            match created {
                Ok(hwnd) => self.0.tooltip.set(hwnd),
                Err(error) => tracing::warn!(%error, "tooltip tidak tersedia"),
            }
        }
        self.send_tooltip(TTM_ADDTOOLW, tool, "");
    }

    fn send_tooltip(&self, message: u32, tool: HWND, text: &str) {
        let mut text = wide(text);
        let info = TTTOOLINFOW {
            cbSize: size_u32::<TTTOOLINFOW>(),
            uFlags: TTF_IDISHWND | TTF_SUBCLASS,
            hwnd: self.raw(),
            uId: tool.0 as usize,
            lpszText: PWSTR(text.as_mut_ptr()),
            ..Default::default()
        };
        let pointer = LPARAM(&raw const info as isize);
        // SAFETY: tooltip menyalin teks selama panggilan; HWND kosong diabaikan Windows.
        unsafe { SendMessageW(self.0.tooltip.get(), message, None, Some(pointer)) };
    }

    /// Nama kontrol untuk screen reader, dan teks tooltip-nya.
    pub fn set_label(&self, id: ControlId, name: &str, tooltip: &str) {
        let Some(hwnd) = self.child(id) else { return };
        // Tombol menggambar ulang dirinya setiap kali teksnya diisi, dan pembaca layar
        // mengumumkannya, jadi teks yang sama tidak diisi lagi.
        if window_text(hwnd) != name {
            // SAFETY: string hidup selama panggilan. Kegagalan tidak memengaruhi fungsi tombol.
            unsafe { _ = SetWindowTextW(hwnd, &HSTRING::from(name)) };
        }
        if !tooltip.is_empty() {
            self.send_tooltip(TTM_UPDATETIPTEXTW, hwnd, tooltip);
        }
    }

    /// Memindahkan kontrol dan mengatur apakah terlihat.
    pub fn place(&self, id: ControlId, bounds: Option<Rect>) {
        let Some(hwnd) = self.child(id) else { return };
        // SAFETY: `hwnd` adalah kontrol milik window ini.
        unsafe {
            if let Some(r) = bounds {
                let (width, height) = (to_i32(r.width()), to_i32(r.height()));
                let flags = SWP_NOZORDER | SWP_NOACTIVATE;
                _ = SetWindowPos(hwnd, None, r.left, r.top, width, height, flags);
                _ = ShowWindow(hwnd, SW_SHOW);
            } else {
                self.leave_control(hwnd);
                _ = ShowWindow(hwnd, SW_HIDE);
            }
        }
    }

    /// Mengaktifkan atau menonaktifkan kontrol.
    pub fn set_enabled(&self, id: ControlId, enabled: bool) {
        let Some(hwnd) = self.child(id) else { return };
        if !enabled {
            self.leave_control(hwnd);
        }
        // SAFETY: `hwnd` adalah kontrol milik window ini.
        unsafe { _ = EnableWindow(hwnd, enabled) };
    }

    /// Memindahkan fokus dari kontrol yang akan hilang, agar keyboard tidak mati.
    fn leave_control(&self, hwnd: HWND) {
        // SAFETY: semua handle milik thread ini; GetNextDlgTabItem bisa gagal dengan aman.
        unsafe {
            if GetFocus() == hwnd
                && let Ok(next) = GetNextDlgTabItem(self.raw(), Some(hwnd), false)
            {
                _ = SetFocus(Some(next));
            }
        }
    }

    /// Memberi fokus keyboard ke kontrol.
    pub fn focus(&self, id: ControlId) {
        if let Some(hwnd) = self.child(id) {
            // SAFETY: `hwnd` adalah kontrol milik thread ini.
            unsafe { _ = SetFocus(Some(hwnd)) };
        }
    }

    /// Kontrol yang sedang fokus.
    #[must_use]
    pub fn focused(&self) -> Option<ControlId> {
        // SAFETY: fungsi tanpa prasyarat.
        let focus = unsafe { GetFocus() };
        self.0
            .children
            .borrow()
            .iter()
            .find(|child| child.hwnd == focus)
            .map(|child| child.id)
    }

    // ----- Tampilan -----

    /// Ukuran area client target.
    #[must_use]
    pub fn size(&self, target: Target) -> Size {
        self.target_hwnd(target)
            .map_or(Size::default(), client_size)
    }

    /// Pengali dari pixel logis ke pixel fisik.
    #[must_use]
    pub fn scale(&self) -> f32 {
        scale_of(self.raw())
    }

    /// Meminta target digambar ulang, seluruhnya atau hanya `area`.
    pub fn invalidate(&self, target: Target, area: Option<Rect>) {
        let Some(hwnd) = self.target_hwnd(target) else {
            return;
        };
        let area = area.map(from_rect);
        let pointer = area.as_ref().map(std::ptr::from_ref);
        // SAFETY: `area` hidup selama panggilan.
        unsafe { _ = InvalidateRect(Some(hwnd), pointer, false) };
    }

    /// Meminta window beserta seluruh kontrolnya digambar ulang.
    pub fn invalidate_all(&self) {
        self.invalidate(Target::Root, None);
        let ids: Vec<ControlId> = self
            .0
            .children
            .borrow()
            .iter()
            .map(|child| child.id)
            .collect();
        for id in ids {
            self.invalidate(Target::Control(id), None);
        }
    }

    /// Memasang backdrop Acrylic dan warna title bar.
    ///
    /// `false` jika Windows tidak mendukungnya (sebelum Windows 11 22H2); pemanggil
    /// harus menggambar latar opaque.
    #[must_use]
    pub fn set_backdrop(&self, dark: bool, glass: bool) -> bool {
        let hwnd = self.raw();
        let kind = if glass {
            DWMSBT_TRANSIENTWINDOW
        } else {
            DWMSBT_NONE
        };
        // SAFETY: setiap atribut menerima tipe dan ukuran yang sesuai dokumentasinya, dan DWM
        // mengembalikan error untuk atribut yang belum dikenal versi Windows ini.
        unsafe {
            let dark = BOOL::from(dark);
            _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_USE_IMMERSIVE_DARK_MODE,
                (&raw const dark).cast(),
                size_u32::<BOOL>(),
            );
            let supported = DwmSetWindowAttribute(
                hwnd,
                DWMWA_SYSTEMBACKDROP_TYPE,
                (&raw const kind).cast(),
                size_u32::<DWM_SYSTEMBACKDROP_TYPE>(),
            )
            .is_ok();
            let active = glass && supported;
            // Margin -1 membuat seluruh area client memakai alpha per pixel.
            let edge = if active { -1 } else { 0 };
            let margins = MARGINS {
                cxLeftWidth: edge,
                cxRightWidth: edge,
                cyTopHeight: edge,
                cyBottomHeight: edge,
            };
            active && DwmExtendFrameIntoClientArea(hwnd, &raw const margins).is_ok()
        }
    }

    /// Mematikan animasi buka/tutup DWM, agar window yang disembunyikan langsung hilang
    /// dari layar dan tidak ikut tertangkap screenshot.
    pub fn disable_transitions(&self) {
        let disabled = BOOL(1);
        // SAFETY: atribut ini menerima BOOL.
        unsafe {
            _ = DwmSetWindowAttribute(
                self.raw(),
                DWMWA_TRANSITIONS_FORCEDISABLED,
                (&raw const disabled).cast(),
                size_u32::<BOOL>(),
            );
        }
    }

    /// Mengganti bentuk pointer di atas window.
    pub fn set_cursor(&self, cursor: Cursor) {
        if self.0.cursor.replace(cursor) != cursor {
            apply_cursor(cursor);
        }
    }

    /// Posisi (relatif terhadap view yang fokus) tempat jendela komposisi IME muncul.
    pub fn set_ime_position(&self, at: Point) {
        self.0.ime_at.set(at);
    }

    // ----- Window -----

    /// Menampilkan window dan membawanya ke depan.
    pub fn show(&self, maximized: bool) {
        let hwnd = self.raw();
        // SAFETY: fungsi tanpa prasyarat.
        let minimized = unsafe { IsIconic(hwnd) }.as_bool();
        let command = match (maximized, minimized) {
            (true, _) => SW_SHOWMAXIMIZED,
            (false, true) => SW_RESTORE,
            (false, false) => SW_SHOW, // mempertahankan keadaan maximize sebelumnya
        };
        // SAFETY: `hwnd` milik thread ini.
        unsafe {
            _ = ShowWindow(hwnd, command);
            if self.0.kind == Kind::Overlay {
                let flags = SWP_NOMOVE | SWP_NOSIZE;
                _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, flags);
            }
            _ = SetForegroundWindow(hwnd);
            _ = SetFocus(Some(hwnd));
        }
    }

    /// Memindahkan window. `bounds` adalah batas luar dalam koordinat layar.
    pub fn set_bounds(&self, bounds: Rect) {
        let (width, height) = (to_i32(bounds.width()), to_i32(bounds.height()));
        let flags = SWP_NOZORDER | SWP_NOACTIVATE;
        // SAFETY: `hwnd` milik thread ini.
        unsafe {
            _ = SetWindowPos(
                self.raw(),
                None,
                bounds.left,
                bounds.top,
                width,
                height,
                flags,
            );
        }
    }

    /// Menyembunyikan window.
    pub fn hide(&self) {
        // SAFETY: `hwnd` milik thread ini.
        unsafe { _ = ShowWindow(self.raw(), SW_HIDE) };
    }

    /// Apakah window terlihat di layar (tidak disembunyikan dan tidak diminimalkan).
    #[must_use]
    pub fn is_on_screen(&self) -> bool {
        // SAFETY: fungsi tanpa prasyarat.
        unsafe { IsWindowVisible(self.raw()).as_bool() && !IsIconic(self.raw()).as_bool() }
    }

    /// Posisi window untuk disimpan.
    #[must_use]
    pub fn placement(&self) -> Option<Placement> {
        let mut raw = WINDOWPLACEMENT {
            length: size_u32::<WINDOWPLACEMENT>(),
            ..Default::default()
        };
        // SAFETY: `raw` valid untuk ditulis dan `length` sudah diisi.
        unsafe { GetWindowPlacement(self.raw(), &raw mut raw) }.ok()?;
        // SAFETY: flag NEAREST selalu memberi monitor yang sah.
        let monitor = unsafe { MonitorFromWindow(self.raw(), MONITOR_DEFAULTTONEAREST) };
        let info = monitor_info(monitor)?;
        // rcNormalPosition relatif terhadap area kerja, bukan layar.
        let dx = info.rcWork.left - info.rcMonitor.left;
        let dy = info.rcWork.top - info.rcMonitor.top;
        let maximized = raw.showCmd == u32::try_from(SW_SHOWMAXIMIZED.0).unwrap_or(0)
            || raw.flags.contains(WPF_RESTORETOMAXIMIZED);
        Some(Placement {
            bounds: to_rect(raw.rcNormalPosition).offset(dx, dy),
            maximized,
        })
    }

    /// Menghancurkan window.
    pub fn destroy(&self) {
        // SAFETY: `hwnd` milik thread ini; gagal dengan aman jika sudah dihancurkan.
        unsafe { _ = DestroyWindow(self.raw()) };
    }

    /// Memulai timer berulang.
    pub fn start_timer(&self, id: TimerId, every: Duration) {
        let millis = u32::try_from(every.as_millis()).unwrap_or(u32::MAX);
        // SAFETY: timer tanpa callback dikirim sebagai WM_TIMER ke window ini.
        unsafe { SetTimer(Some(self.raw()), id.0, millis, None) };
    }

    /// Menghentikan timer.
    pub fn stop_timer(&self, id: TimerId) {
        // SAFETY: gagal dengan aman jika timer tidak ada.
        unsafe { _ = KillTimer(Some(self.raw()), id.0) };
    }

    /// Mendaftarkan hotkey global `modifiers` + huruf.
    pub fn register_hotkey(&self, modifiers: Modifiers, letter: char) -> Result<()> {
        let mut flags: HOT_KEY_MODIFIERS = MOD_NOREPEAT;
        for (active, flag) in [
            (modifiers.ctrl, MOD_CONTROL),
            (modifiers.alt, MOD_ALT),
            (modifiers.shift, MOD_SHIFT),
        ] {
            if active {
                flags |= flag;
            }
        }
        let key = u32::from(letter.to_ascii_uppercase());
        // SAFETY: hotkey dilepas otomatis oleh Windows saat window dihancurkan.
        unsafe { RegisterHotKey(Some(self.raw()), 1, flags, key) }.doing("mendaftarkan hotkey")
    }

    // ----- Menu dan tray -----

    /// Menampilkan menu tepat di bawah kontrol lalu menunggu pilihan user. Panggil dari
    /// [`Window::run_modal`], karena menu menjalankan message loop sendiri. `None` jika
    /// menu ditutup tanpa memilih.
    #[must_use]
    pub fn popup_menu(&self, anchor: ControlId, items: &[MenuItem]) -> Option<usize> {
        let hwnd = self.child(anchor)?;
        let mut rect = RECT::default();
        // SAFETY: `rect` valid untuk ditulis dan `hwnd` adalah kontrol milik window ini.
        unsafe { GetWindowRect(hwnd, &raw mut rect) }.ok()?;
        menu::track(self.raw(), items, Anchor::Below(to_rect(rect)))
    }

    /// Menampilkan menu ikon tray di titik layar `at`. Panggil dari [`Window::run_modal`].
    #[must_use]
    pub fn tray_menu(&self, at: Point, items: &[MenuItem]) -> Option<usize> {
        menu::track(self.raw(), items, Anchor::Tray(at))
    }

    /// Menampilkan ikon tray yang mengirim [`Event::Tray`] ke window ini.
    pub fn add_tray_icon(&self, tooltip: &str) -> Result<()> {
        let icon = TrayIcon::new(ICON_RESOURCE, tooltip)?;
        icon.show(self.raw())?;
        if let Some(old) = self.0.tray.replace(Some(icon)) {
            old.hide(self.raw());
        }
        Ok(())
    }

    /// Pemberitahuan singkat dari ikon tray.
    pub fn tray_notify(&self, title: &str, text: &str) {
        if let Some(icon) = &*self.0.tray.borrow() {
            icon.notify(self.raw(), title, text);
        }
    }

    // ----- Clipboard -----

    /// Teks di clipboard.
    #[must_use]
    pub fn clipboard_text(&self) -> Option<String> {
        clipboard::text(self.raw())
    }

    /// Menyalin teks ke clipboard.
    pub fn set_clipboard_text(&self, text: &str) -> Result<()> {
        clipboard::set_text(self.raw(), text)
    }

    /// Menyalin gambar ke clipboard dalam format `CF_DIB`.
    pub fn set_clipboard_image(&self, dib: &[u8]) -> Result<()> {
        clipboard::set_image(self.raw(), dib)
    }

    // ----- Dispatch -----

    fn dispatch(&self, event: Event<M>) {
        self.0.events.borrow_mut().push_back(event);
        self.drain();
    }

    /// Menjalankan antrean. Tidak melakukan apa pun jika handler sedang sibuk; pemanggil
    /// terluar yang akan menghabiskan antreannya.
    fn drain(&self) {
        loop {
            let Ok(mut handler) = self.0.handler.try_borrow_mut() else {
                return;
            };
            let Some(active) = handler.as_mut() else {
                self.0.events.borrow_mut().clear(); // handler belum terpasang
                return;
            };
            let next = self.0.events.borrow_mut().pop_front();
            if let Some(event) = next {
                active.event(self, event);
                continue;
            }
            drop(handler);
            let modal = self.0.modals.borrow_mut().pop_front();
            let Some(task) = modal else { return };
            let result = task(self);
            self.0.events.borrow_mut().push_back(Event::Message(result));
        }
    }

    fn message(&self, hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> Option<LRESULT> {
        const DONE: Option<LRESULT> = Some(LRESULT(0));
        let root = hwnd == self.raw();
        if root && msg != 0 && msg == tray::taskbar_created() {
            // Explorer dimulai ulang dan semua ikon tray hilang.
            if let Some(icon) = &*self.0.tray.borrow() {
                _ = icon.show(hwnd);
            }
            return None;
        }
        match msg {
            WM_PAINT => {
                self.paint_window(hwnd);
                DONE
            }
            WM_DRAWITEM => {
                // SAFETY: untuk WM_DRAWITEM, lParam menunjuk DRAWITEMSTRUCT yang valid.
                let item = unsafe { &*(lparam.0 as *const DRAWITEMSTRUCT) };
                self.paint_button(item);
                Some(LRESULT(1))
            }
            WM_ERASEBKGND => Some(LRESULT(1)), // seluruh area selalu digambar di WM_PAINT
            WM_SIZE if root => {
                if wparam.0 != SIZE_MINIMIZED as usize {
                    self.dispatch(Event::Resized);
                }
                DONE
            }
            WM_DPICHANGED if root => {
                if let Kind::Main { .. } = self.0.kind {
                    // SAFETY: lParam menunjuk RECT saran dari Windows.
                    let r = to_rect(unsafe { *(lparam.0 as *const RECT) });
                    let (width, height) = (to_i32(r.width()), to_i32(r.height()));
                    let flags = SWP_NOZORDER | SWP_NOACTIVATE;
                    // SAFETY: `hwnd` milik thread ini.
                    unsafe { _ = SetWindowPos(hwnd, None, r.left, r.top, width, height, flags) };
                    self.dispatch(Event::Resized);
                }
                DONE
            }
            WM_GETMINMAXINFO if root => {
                let Kind::Main { min_size } = self.0.kind else {
                    return None;
                };
                // SAFETY: lParam menunjuk MINMAXINFO yang boleh diubah.
                let info = unsafe { &mut *(lparam.0 as *mut MINMAXINFO) };
                let outer = outer_size(hwnd, min_size);
                info.ptMinTrackSize = POINT {
                    x: to_i32(outer.width),
                    y: to_i32(outer.height),
                };
                DONE
            }
            WM_COMMAND if lparam.0 != 0 => {
                let code = high_word(wparam.0);
                if u32::from(code) == BN_CLICKED || u32::from(code) == BN_DBLCLK {
                    self.dispatch(Event::Clicked(ControlId(low_word(wparam.0))));
                }
                DONE
            }
            WM_TIMER => {
                self.dispatch(Event::Timer(TimerId(wparam.0)));
                DONE
            }
            WM_HOTKEY => {
                self.dispatch(Event::Hotkey);
                DONE
            }
            WM_CLOSE if root => {
                self.dispatch(Event::CloseRequested);
                DONE
            }
            WM_DESTROY if root => {
                if let Some(icon) = self.0.tray.take() {
                    icon.hide(hwnd);
                }
                if let Kind::Main { .. } = self.0.kind {
                    // SAFETY: fungsi tanpa prasyarat.
                    unsafe { PostQuitMessage(0) };
                }
                DONE
            }
            WM_SETTINGCHANGE | WM_SYSCOLORCHANGE | WM_DWMCOLORIZATIONCOLORCHANGED if root => {
                self.dispatch(Event::AppearanceChanged);
                None
            }
            WM_WAKE => {
                while let Ok(message) = self.0.inbox.try_recv() {
                    self.dispatch(Event::Message(message));
                }
                DONE
            }
            WM_KEY => Some(LRESULT(isize::from(self.key_pressed(wparam, lparam)))),
            WM_HOVER => {
                self.hover(ControlId(low_word(wparam.0)), lparam.0 != 0);
                DONE
            }
            _ => self
                .shell_message(root, msg, wparam, lparam)
                .or_else(|| self.input_message(hwnd, msg, wparam, lparam)),
        }
    }

    /// Pesan dari shell, instance lain, dan Windows yang bukan input.
    fn shell_message(
        &self,
        root: bool,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> Option<LRESULT> {
        const DONE: Option<LRESULT> = Some(LRESULT(0));
        match msg {
            tray::WM_TRAY if root => {
                if let Some(event) = tray::decode(wparam, lparam) {
                    self.dispatch(Event::Tray(event));
                }
                DONE
            }
            WM_ENDSESSION if root && wparam.0 != 0 => {
                self.dispatch(Event::SessionEnding);
                DONE
            }
            WM_REMOTE => {
                let command = if wparam.0 == 1 {
                    RemoteCommand::Snip
                } else {
                    RemoteCommand::Show
                };
                self.dispatch(Event::Remote(command));
                DONE
            }
            _ => None,
        }
    }

    fn input_message(
        &self,
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> Option<LRESULT> {
        const DONE: Option<LRESULT> = Some(LRESULT(0));
        let root = hwnd == self.raw();
        let target = self.target_of(hwnd);
        let at = Point::new(signed_low_word(lparam.0), signed_high_word(lparam.0));
        match msg {
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                self.0.pressed.set(true);
                // SAFETY: `hwnd` milik thread ini.
                unsafe {
                    _ = SetFocus(Some(hwnd));
                    SetCapture(hwnd);
                }
                let clicks = if msg == WM_LBUTTONDBLCLK { 2 } else { 1 };
                self.dispatch(Event::PointerPressed {
                    target,
                    at,
                    clicks,
                    modifiers: modifiers(),
                });
                DONE
            }
            WM_MOUSEMOVE => {
                self.dispatch(Event::PointerMoved {
                    target,
                    at,
                    pressed: self.0.pressed.get(),
                    modifiers: modifiers(),
                });
                DONE
            }
            WM_LBUTTONUP => {
                if self.0.pressed.replace(false) {
                    // SAFETY: capture dipasang saat tombol ditekan.
                    unsafe { _ = ReleaseCapture() };
                    self.dispatch(Event::PointerReleased { target, at });
                }
                DONE
            }
            WM_CAPTURECHANGED => {
                if self.0.pressed.replace(false) {
                    self.dispatch(Event::PointerCancelled);
                }
                DONE
            }
            WM_RBUTTONUP => {
                self.dispatch(Event::SecondaryClicked);
                DONE
            }
            // Area kosong di window utama selalu memakai panah dari kelas window.
            WM_SETCURSOR if root && matches!(self.0.kind, Kind::Main { .. }) => None,
            WM_SETCURSOR if wparam.0 == hwnd.0 as usize => {
                if u32::from(low_word(lparam.0.cast_unsigned())) != HTCLIENT {
                    return None;
                }
                apply_cursor(self.0.cursor.get());
                Some(LRESULT(1))
            }
            WM_CHAR => {
                if let Some(c) = self.decode_char(low_word(wparam.0)) {
                    self.dispatch(Event::Char(c));
                }
                DONE
            }
            WM_IME_STARTCOMPOSITION => {
                place_ime(hwnd, self.0.ime_at.get());
                None
            }
            WM_GETDLGCODE => Some(LRESULT(
                (DLGC_WANTARROWS | DLGC_WANTCHARS).cast_signed() as isize
            )),
            WM_ACTIVATE if root => {
                if u32::from(low_word(wparam.0)) == WA_INACTIVE {
                    // SAFETY: fungsi tanpa prasyarat.
                    self.0.last_focus.set(unsafe { GetFocus() });
                }
                None
            }
            WM_SETFOCUS if root => {
                self.restore_focus();
                DONE
            }
            WM_SETFOCUS | WM_KILLFOCUS => {
                self.dispatch(Event::FocusChanged);
                DONE
            }
            _ => None,
        }
    }

    /// Window utama sendiri tidak memakai keyboard, jadi fokusnya diteruskan ke kontrol.
    fn restore_focus(&self) {
        let previous = self.0.last_focus.get();
        let view = self
            .0
            .children
            .borrow()
            .iter()
            .find(|child| !child.button)
            .map(|c| c.hwnd);
        // SAFETY: semua handle milik thread ini dan IsChild memastikan `previous` masih ada.
        unsafe {
            let restorable =
                IsChild(self.raw(), previous).as_bool() && IsWindowVisible(previous).as_bool();
            if let Some(target) = if restorable { Some(previous) } else { view } {
                _ = SetFocus(Some(target));
            }
        }
    }

    fn decode_char(&self, unit: u16) -> Option<char> {
        if (0xD800..0xDC00).contains(&unit) {
            self.0.high_surrogate.set(Some(unit));
            return None;
        }
        let high = self.0.high_surrogate.take();
        let units = high.into_iter().chain([unit]);
        let c = char::decode_utf16(units).next()?.ok()?;
        (!c.is_control()).then_some(c)
    }

    fn key_pressed(&self, wparam: WPARAM, lparam: LPARAM) -> bool {
        let Some(key) = decode_key(wparam.0) else {
            return false;
        };
        let bits = lparam.0;
        let modifiers = Modifiers {
            shift: bits & 1 != 0,
            ctrl: bits & 2 != 0,
            alt: bits & 4 != 0,
        };
        let press = KeyPress {
            key,
            modifiers,
            focus: self.focused(),
        };
        let handled = match self.0.handler.try_borrow_mut() {
            Ok(mut handler) => handler
                .as_mut()
                .is_some_and(|handler| handler.key(self, press)),
            Err(_) => false,
        };
        self.drain();
        if handled {
            return true;
        }
        // Tombol owner-draw tidak merespons Enter dengan sendirinya.
        if key == Key::Enter && press.focus.is_some() {
            // SAFETY: BM_CLICK diabaikan window yang bukan tombol.
            unsafe { SendMessageW(GetFocus(), BM_CLICK, None, None) };
            return true;
        }
        false
    }

    fn hover(&self, id: ControlId, inside: bool) {
        let changed = self
            .0
            .children
            .borrow()
            .iter()
            .any(|child| child.id == id && child.hot.replace(inside) != inside);
        if changed {
            self.dispatch(Event::Hover { id, inside });
        }
    }

    fn target_of(&self, hwnd: HWND) -> Target {
        if hwnd == self.raw() {
            return Target::Root;
        }
        // SAFETY: fungsi tanpa prasyarat.
        let id = unsafe { GetDlgCtrlID(hwnd) };
        Target::Control(ControlId(u16::try_from(id).unwrap_or(0)))
    }

    fn paint_window(&self, hwnd: HWND) {
        let mut info = PAINTSTRUCT::default();
        // SAFETY: `info` valid; EndPaint selalu dipanggil di bawah.
        let dc = unsafe { BeginPaint(hwnd, &raw mut info) };
        let target = self.target_of(hwnd);
        // SAFETY: fungsi tanpa prasyarat.
        let focus_ring = unsafe { GetFocus() } == hwnd;
        let state = ControlState {
            focus_ring,
            ..ControlState::default()
        };
        let area = to_rect(info.rcPaint);
        if !area.is_empty() {
            self.paint_target(dc, target, area, client_size(hwnd), state);
        }
        // SAFETY: pasangan dari BeginPaint di atas.
        unsafe { _ = EndPaint(hwnd, &raw const info) };
    }

    fn paint_button(&self, item: &DRAWITEMSTRUCT) {
        let has = |flag: ODS_FLAGS| item.itemState.0 & flag.0 != 0;
        let state = ControlState {
            pressed: has(ODS_SELECTED),
            disabled: has(ODS_DISABLED),
            focus_ring: has(ODS_FOCUS) && !has(ODS_NOFOCUSRECT),
        };
        let area = to_rect(item.rcItem);
        let id = ControlId(u16::try_from(item.CtlID).unwrap_or(0));
        if !area.is_empty() {
            self.paint_target(item.hDC, Target::Control(id), area, area.size(), state);
        }
    }

    fn paint_target(&self, dc: HDC, target: Target, area: Rect, size: Size, state: ControlState) {
        let Ok(mut handler) = self.0.handler.try_borrow_mut() else {
            // Windows meminta gambar ulang seketika saat handler mengubah kontrol. Dijadwalkan
            // setelah handler selesai, ketika keadaannya sudah lengkap.
            self.invalidate(target, None);
            return;
        };
        let Some(handler) = handler.as_mut() else {
            return;
        };
        let result = Surface::new(area.size()).and_then(|mut surface| {
            let surface_ref = &mut surface;
            handler.paint(
                self,
                &mut Paint {
                    target,
                    area,
                    size,
                    state,
                    surface: surface_ref,
                },
            );
            surface.present(dc, Point::new(area.left, area.top))
        });
        if let Err(error) = result {
            tracing::error!(error = &error as &dyn std::error::Error, "gagal menggambar");
        }
    }
}

/// Jenis pesan `M` dihapus agar window procedure cukup satu fungsi.
trait Procedure {
    fn attach(&self, hwnd: HWND);
    fn message(self: Rc<Self>, hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT>;
}

impl<M: Send + 'static> Procedure for State<M> {
    fn attach(&self, hwnd: HWND) {
        if self.hwnd.get().is_invalid() {
            self.hwnd.set(hwnd);
        }
    }

    fn message(self: Rc<Self>, hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
        Window(self).message(hwnd, msg, w, l)
    }
}

fn create_raw(
    class: PCWSTR,
    title: &HSTRING,
    style: WINDOW_STYLE,
    ex_style: WINDOW_EX_STYLE,
    bounds: Rect,
    parent: Option<(HWND, ControlId)>,
    state: Rc<dyn Procedure>,
) -> Result<HWND> {
    // Pointer tebal `Rc<dyn _>` dibungkus Box agar muat di GWLP_USERDATA. Dibebaskan saat
    // WM_NCDESTROY.
    let state: *mut Rc<dyn Procedure> = Box::into_raw(Box::new(state));
    let (width, height) = (to_i32(bounds.width()), to_i32(bounds.height()));
    // SAFETY: kelas sudah terdaftar dan `state` diterima `window_proc` lewat WM_NCCREATE.
    // Jika pembuatan gagal sebelum pesan itu, beberapa byte bocor; aplikasi tetap berhenti
    // karena window-nya tidak ada.
    unsafe {
        CreateWindowExW(
            ex_style,
            class,
            title,
            style,
            bounds.left,
            bounds.top,
            width,
            height,
            parent.map(|(hwnd, _)| hwnd),
            parent.map(|(_, id)| menu_id(id)),
            Some(instance()),
            Some(state.cast_const().cast()),
        )
    }
    .doing("membuat window")
}

unsafe extern "system" fn window_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // SAFETY: GWLP_USERDATA hanya pernah berisi nol atau pointer dari `create_raw`. Pointer
    // itu valid sejak WM_NCCREATE sampai WM_NCDESTROY, dan semua pesan satu window tiba di
    // thread pembuatnya. `Rc` di-clone lebih dulu sehingga state tetap hidup walau window
    // dihancurkan di tengah penanganan pesan.
    unsafe {
        if msg == WM_NCCREATE {
            let create = &*(lparam.0 as *const CREATESTRUCTW);
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, create.lpCreateParams as isize);
        }
        let pointer = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut Rc<dyn Procedure>;
        if pointer.is_null() {
            return DefWindowProcW(hwnd, msg, wparam, lparam);
        }
        let state = Rc::clone(&*pointer);
        match msg {
            WM_NCCREATE => state.attach(hwnd),
            WM_NCDESTROY => {
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                drop(Box::from_raw(pointer));
            }
            _ => {}
        }
        state
            .message(hwnd, msg, wparam, lparam)
            .unwrap_or_else(|| DefWindowProcW(hwnd, msg, wparam, lparam))
    }
}

unsafe extern "system" fn button_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    id: usize,
    _: usize,
) -> LRESULT {
    // SAFETY: dipanggil Windows dengan handle tombol yang valid.
    unsafe {
        let notify = |inside: isize| {
            let root = GetAncestor(hwnd, GA_ROOT);
            SendMessageW(root, WM_HOVER, Some(WPARAM(id)), Some(LPARAM(inside)));
        };
        match msg {
            WM_MOUSEMOVE => {
                let mut track = TRACKMOUSEEVENT {
                    cbSize: size_u32::<TRACKMOUSEEVENT>(),
                    dwFlags: TME_LEAVE,
                    hwndTrack: hwnd,
                    dwHoverTime: 0,
                };
                _ = TrackMouseEvent(&raw mut track);
                notify(1);
            }
            WM_MOUSELEAVE => notify(0),
            WM_ERASEBKGND => return LRESULT(1),
            WM_NCDESTROY => _ = RemoveWindowSubclass(hwnd, Some(button_proc), id),
            _ => {}
        }
        DefSubclassProc(hwnd, msg, wparam, lparam)
    }
}

/// Menjalankan message loop sampai window utama dihancurkan.
pub fn run() -> Result<()> {
    let mut msg = MSG::default();
    loop {
        // SAFETY: `msg` valid selama loop, dan semua handle di dalamnya berasal dari Windows.
        unsafe {
            match GetMessageW(&raw mut msg, None, 0, 0).0 {
                0 => return Ok(()),
                -1 => return Err(Error::last("membaca antrean pesan")),
                _ => {}
            }
            let root = GetAncestor(msg.hwnd, GA_ROOT);
            if !root.is_invalid() {
                let key_down = msg.message == WM_KEYDOWN || msg.message == WM_SYSKEYDOWN;
                if key_down {
                    let state = LPARAM(modifier_bits());
                    if SendMessageW(root, WM_KEY, Some(msg.wParam), Some(state)).0 == 1 {
                        continue;
                    }
                }
                if IsDialogMessageW(root, &raw const msg).as_bool() {
                    continue;
                }
            }
            _ = TranslateMessage(&raw const msg);
            DispatchMessageW(&raw const msg);
        }
    }
}

/// Meneruskan perintah ke instance yang sudah berjalan.
#[must_use]
pub fn notify_existing(command: RemoteCommand) -> bool {
    // SAFETY: FindWindowW dan fungsi lain gagal dengan aman jika window tidak ada.
    unsafe {
        let Ok(hwnd) = FindWindowW(MAIN_CLASS, None) else {
            return false;
        };
        let mut process = 0;
        GetWindowThreadProcessId(hwnd, Some(&raw mut process));
        _ = AllowSetForegroundWindow(process); // agar window itu boleh maju ke depan
        let value = WPARAM(usize::from(command == RemoteCommand::Snip));
        PostMessageW(Some(hwnd), WM_REMOTE, value, LPARAM(0)).is_ok()
    }
}

fn register_classes() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        for name in [MAIN_CLASS, PLAIN_CLASS] {
            // SAFETY: LoadIconW menerima nomor resource sebagai pointer; tanpa ikon, ikon default
            // dipakai. Struktur hidup selama panggilan dan nama kelas bersifat statis.
            let atom = unsafe {
                let icon = LoadIconW(
                    Some(instance()),
                    PCWSTR(std::ptr::without_provenance(ICON_RESOURCE)),
                )
                .unwrap_or_default();
                let class = WNDCLASSEXW {
                    cbSize: size_u32::<WNDCLASSEXW>(),
                    style: CS_DBLCLKS,
                    lpfnWndProc: Some(window_proc),
                    hInstance: instance(),
                    hIcon: icon,
                    hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
                    lpszClassName: name,
                    ..Default::default()
                };
                RegisterClassExW(&raw const class)
            };
            if atom == 0 {
                tracing::error!("kelas window gagal didaftarkan");
            }
        }
    });
}

pub(crate) fn instance() -> HINSTANCE {
    // SAFETY: `None` meminta handle program ini sendiri, yang selalu ada.
    unsafe { GetModuleHandleW(None) }.map_or_default(Into::into)
}

fn menu_id(id: ControlId) -> HMENU {
    HMENU(usize::from(id.0) as *mut _)
}

fn client_size(hwnd: HWND) -> Size {
    let mut rect = RECT::default();
    // SAFETY: `rect` valid untuk ditulis; jika gagal hasilnya persegi kosong.
    unsafe { _ = GetClientRect(hwnd, &raw mut rect) };
    to_rect(rect).size()
}

fn scale_of(hwnd: HWND) -> f32 {
    // SAFETY: mengembalikan 0 untuk handle yang tidak valid.
    let dpi = unsafe { GetDpiForWindow(hwnd) };
    to_f32(to_i32(if dpi == 0 {
        USER_DEFAULT_SCREEN_DPI
    } else {
        dpi
    })) / 96.0
}

/// Ukuran luar window agar area client-nya `client` pixel logis.
fn outer_size(hwnd: HWND, client: Size) -> Size {
    let scale = scale_of(hwnd);
    let scaled = |side: u32| round(to_f32(to_i32(side)) * scale);
    let mut rect = RECT {
        right: scaled(client.width),
        bottom: scaled(client.height),
        ..Default::default()
    };
    let dpi = u32::try_from(round(scale * 96.0)).unwrap_or(96);
    // SAFETY: `rect` valid; jika gagal ukuran client dipakai apa adanya.
    unsafe {
        _ = AdjustWindowRectExForDpi(
            &raw mut rect,
            WS_OVERLAPPEDWINDOW,
            false,
            WINDOW_EX_STYLE(0),
            dpi,
        );
    }
    to_rect(rect).size()
}

fn apply_cursor(cursor: Cursor) {
    let name = match cursor {
        Cursor::Arrow => IDC_ARROW,
        Cursor::Cross => IDC_CROSS,
        Cursor::Text => IDC_IBEAM,
        Cursor::Move => IDC_SIZEALL,
        Cursor::ResizeHorizontal => IDC_SIZEWE,
        Cursor::ResizeVertical => IDC_SIZENS,
        Cursor::ResizeDiagonal => IDC_SIZENWSE,
        Cursor::ResizeAntiDiagonal => IDC_SIZENESW,
    };
    // SAFETY: cursor sistem dipakai bersama dan tidak perlu dilepas.
    unsafe { SetCursor(LoadCursorW(None, name).ok()) };
}

fn window_text(hwnd: HWND) -> String {
    // SAFETY: fungsi tanpa prasyarat.
    let length = unsafe { GetWindowTextLengthW(hwnd) };
    let mut buffer = vec![0; usize::try_from(length).unwrap_or(0) + 1];
    // SAFETY: panjang buffer ikut dikirim lewat slice.
    let written = unsafe { GetWindowTextW(hwnd, &mut buffer) };
    String::from_utf16_lossy(&buffer[..usize::try_from(written).unwrap_or(0)])
}

fn place_ime(hwnd: HWND, at: Point) {
    let form = COMPOSITIONFORM {
        dwStyle: CFS_POINT,
        ptCurrentPos: POINT { x: at.x, y: at.y },
        ..Default::default()
    };
    // SAFETY: context dilepas lagi setelah dipakai; HIMC kosong berarti tidak ada IME.
    unsafe {
        let context = ImmGetContext(hwnd);
        if !context.is_invalid() {
            _ = ImmSetCompositionWindow(context, &raw const form);
            _ = ImmReleaseContext(hwnd, context);
        }
    }
}

/// Posisi pointer relatif terhadap target.
impl<M: Send + 'static> Window<M> {
    /// Posisi pointer saat ini relatif terhadap target.
    #[must_use]
    pub fn pointer(&self, target: Target) -> Point {
        let screen = crate::system::pointer_position();
        let mut p = POINT {
            x: screen.x,
            y: screen.y,
        };
        if let Some(hwnd) = self.target_hwnd(target) {
            // SAFETY: `p` valid untuk ditulis.
            unsafe { _ = ScreenToClient(hwnd, &raw mut p) };
        }
        to_point(p)
    }
}

fn is_down(key: VIRTUAL_KEY) -> bool {
    // SAFETY: fungsi tanpa prasyarat. Bit tertinggi menandakan tombol sedang ditekan.
    unsafe { GetKeyState(key.0.into()) < 0 }
}

fn modifiers() -> Modifiers {
    Modifiers {
        shift: is_down(VK_SHIFT),
        ctrl: is_down(VK_CONTROL),
        alt: is_down(VK_MENU),
    }
}

fn modifier_bits() -> isize {
    let Modifiers { shift, ctrl, alt } = modifiers();
    isize::from(shift) | isize::from(ctrl) << 1 | isize::from(alt) << 2
}

fn decode_key(code: usize) -> Option<Key> {
    let code = u16::try_from(code).ok()?;
    if let Ok(letter @ b'A'..=b'Z') = u8::try_from(code) {
        return Some(Key::Letter(letter.into()));
    }
    Some(match VIRTUAL_KEY(code) {
        VK_ESCAPE => Key::Escape,
        VK_RETURN => Key::Enter,
        VK_BACK => Key::Backspace,
        VK_DELETE => Key::Delete,
        VK_TAB => Key::Tab,
        VK_LEFT => Key::Left,
        VK_RIGHT => Key::Right,
        VK_UP => Key::Up,
        VK_DOWN => Key::Down,
        VK_HOME => Key::Home,
        VK_END => Key::End,
        VK_F2 => Key::F2,
        _ => return None,
    })
}

// Win32 mengemas dua nilai 16-bit ke dalam satu parameter.
pub(crate) const fn low_word(value: usize) -> u16 {
    let [low, high, ..] = value.to_le_bytes();
    u16::from_le_bytes([low, high])
}

const fn high_word(value: usize) -> u16 {
    low_word(value >> 16)
}

pub(crate) fn signed_low_word(value: isize) -> i32 {
    low_word(value.cast_unsigned()).cast_signed().into()
}

pub(crate) fn signed_high_word(value: isize) -> i32 {
    high_word(value.cast_unsigned()).cast_signed().into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::Graphics::Gdi::{RDW_ALLCHILDREN, RDW_UPDATENOW, RedrawWindow};

    #[test]
    fn packed_coordinates_keep_their_sign() {
        let packed = isize::try_from(0xFFF6_0014_u32).unwrap(); // y = -10, x = 20
        assert_eq!(
            (signed_low_word(packed), signed_high_word(packed)),
            (20, -10)
        );
    }

    #[derive(Debug, Default)]
    struct Log(Rc<RefCell<Vec<String>>>);

    impl Handler<u32> for Log {
        fn event(&mut self, window: &Window<u32>, event: Event<u32>) {
            let Event::Message(number) = event else {
                return;
            };
            self.0.borrow_mut().push(format!("mulai {number}"));
            match number {
                // Mengirim pesan dari dalam handler tidak boleh menjalankan handler bersarang.
                1 => window.dispatch(Event::Message(2)),
                2 => window.run_modal(|window| {
                    window.dispatch(Event::Message(3));
                    4
                }),
                _ => {}
            }
            self.0.borrow_mut().push(format!("selesai {number}"));
        }
        fn key(&mut self, _: &Window<u32>, _: KeyPress) -> bool {
            false
        }
        fn paint(&mut self, _: &Window<u32>, _: &mut Paint<'_>) {}
    }

    #[test]
    fn nested_events_are_queued_and_modals_run_after_the_handler() {
        let log = Rc::new(RefCell::new(Vec::new()));
        let handler = Log(Rc::clone(&log));
        let bounds = Rect::new(0, 0, 50, 50);
        let window = Window::create("uji", Kind::Overlay, bounds, |_| Ok(handler)).unwrap();
        window.dispatch(Event::Message(1));
        let expected = [
            "mulai 1",
            "selesai 1",
            "mulai 2",
            "selesai 2",
            "mulai 3",
            "selesai 3",
            "mulai 4",
            "selesai 4",
        ];
        assert_eq!(*log.borrow(), expected);
        window.destroy();
        assert_eq!(
            Rc::strong_count(&window.0),
            1,
            "state harus dilepas saat window hancur"
        );
    }

    const BUTTON: ControlId = ControlId(7);

    /// Mengganti teks tombol saat menerima pesan, dan mencatat setiap permintaan gambar.
    struct Relabel(Rc<RefCell<Vec<Target>>>);

    impl Handler<u32> for Relabel {
        fn event(&mut self, window: &Window<u32>, event: Event<u32>) {
            if let Event::Message(_) = event {
                window.set_label(BUTTON, "baru", "");
                assert_eq!(
                    *self.0.borrow(),
                    [],
                    "tidak boleh menggambar di dalam handler"
                );
            }
        }
        fn key(&mut self, _: &Window<u32>, _: KeyPress) -> bool {
            false
        }
        fn paint(&mut self, _: &Window<u32>, paint: &mut Paint<'_>) {
            self.0.borrow_mut().push(paint.target);
        }
    }

    #[test]
    fn repaint_requested_inside_the_handler_is_done_afterwards() {
        let painted = Rc::new(RefCell::new(Vec::new()));
        let handler = Relabel(Rc::clone(&painted));
        let bounds = Rect::new(0, 0, 80, 40);
        let window = Window::create("uji", Kind::Overlay, bounds, |window| {
            window.add_button(BUTTON)?;
            window.place(BUTTON, Some(Rect::new(0, 0, 40, 20)));
            Ok(handler)
        })
        .unwrap();
        window.show(false);
        // SAFETY: `window` milik thread ini.
        let update = || unsafe {
            RedrawWindow(
                Some(window.raw()),
                None,
                None,
                RDW_UPDATENOW | RDW_ALLCHILDREN,
            )
        };
        _ = update();
        painted.borrow_mut().clear();

        window.dispatch(Event::Message(1));
        _ = update();
        assert!(painted.borrow().contains(&Target::Control(BUTTON)));

        // Teks yang sama tidak memicu gambar ulang sama sekali.
        painted.borrow_mut().clear();
        window.dispatch(Event::Message(2));
        _ = update();
        assert_eq!(*painted.borrow(), []);
        window.destroy();
    }

    #[test]
    fn surrogate_pairs_become_one_character() {
        let handler = Log::default();
        let window =
            Window::create("uji", Kind::Overlay, Rect::new(0, 0, 9, 9), |_| Ok(handler)).unwrap();
        assert_eq!(window.decode_char(0xD83D), None);
        assert_eq!(window.decode_char(0xDC4D), Some('👍'));
        assert_eq!(window.decode_char(0x1B), None);
        assert_eq!(window.decode_char(u16::from(b'a')), Some('a'));
        window.destroy();
    }
}
