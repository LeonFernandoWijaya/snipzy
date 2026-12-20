//! Window utama: merangkai toolbar, preview, pengambilan layar, salin, dan simpan.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use snipzy_core::bitmap::Bitmap;
use snipzy_core::dib;
use snipzy_core::document::Annotation;
use snipzy_core::editor::{Change, Panel, Tool};
use snipzy_core::file_name;
use snipzy_core::geometry::{Point, Rect, Size, round, to_f32, to_i32};
use snipzy_core::ports::{ImageStore, LoadedSettings, SettingsStore, StoreError};
use snipzy_core::settings::{CUSTOM_COLORS, Settings, WindowPlacement};
use snipzy_core::style::{Fill, FontSize, Heads, Rgb, ShapeKind, Thickness};
use snipzy_win32::canvas::{Color, Painter};
use snipzy_win32::capture::{Shot, capture_screen};
use snipzy_win32::dialog::{self, Answer, SaveRequest};
use snipzy_win32::menu::MenuItem;
use snipzy_win32::surface::Surface;
use snipzy_win32::system::{self, Appearance};
use snipzy_win32::text::TextEngine;
use snipzy_win32::tray::TrayEvent;
use snipzy_win32::window::{
    self, ControlId, Cursor, Event, Handler, Key, KeyPress, Kind, Modifiers, Paint, RemoteCommand,
    Target, TimerId, Window,
};
use snipzy_win32::{Error, Result};

use crate::overlay::Overlay;
use crate::preview::{self, Preview};
use crate::render;
use crate::strings::Strings;
use crate::theme::{Metrics, Theme};
use crate::toast::{Toast, Tone};
use crate::toolbar::{self, Model, Toolbar};

const CANVAS: ControlId = ControlId(140);

/// Menunggu window benar-benar hilang dari layar sebelum layar diambil.
const TIMER_HIDE: TimerId = TimerId(1);
/// Frame animasi; hanya hidup selama ada yang bergerak.
const TIMER_FRAME: TimerId = TimerId(2);
/// Saat toast mulai memudar.
const TIMER_TOAST: TimerId = TimerId(3);
const TIMER_CARET: TimerId = TimerId(4);

const HIDE_DELAY: Duration = Duration::from_millis(90);
/// Menunggu menu tray selesai memudar sebelum layar diambil.
const MENU_DELAY: Duration = Duration::from_millis(250);
const FRAME: Duration = Duration::from_millis(16);

const DEFAULT_SIZE: Size = Size::new(900, 600);
const MIN_SIZE: Size = Size::new(640, 400);
const HOTKEY: (Modifiers, char) = (
    Modifiers {
        ctrl: true,
        alt: true,
        shift: false,
    },
    'S',
);
/// Argumen yang ditulis ke registry agar Snipzy mulai diam-diam di tray saat Windows mulai.
pub const AUTOSTART_ARGUMENT: &str = "--tray";

/// Layanan yang disediakan crate `app`.
#[derive(Clone)]
pub struct Services {
    /// Penyimpan pengaturan.
    pub settings: Arc<dyn SettingsStore>,
    /// Penyimpan gambar.
    pub images: Arc<dyn ImageStore>,
}

impl std::fmt::Debug for Services {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Services").finish_non_exhaustive()
    }
}

/// Yang dilakukan saat aplikasi dibuka.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Launch {
    /// Menampilkan window.
    Window,
    /// Langsung mengambil screenshot.
    Snip,
    /// Hanya ikon tray, misalnya saat Windows mulai.
    Tray,
}

/// Menu pilihan gaya di toolbar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Menu {
    Shape,
    Fill,
    Width,
    Heads,
}

/// Pesan dari thread lain, dialog, dan overlay.
#[derive(Debug)]
pub enum Message {
    Snip,
    Captured(Result<Shot>),
    Picked(Bitmap),
    PickCancelled,
    ClipboardReady {
        document: u32,
        saved: Vec<Arc<Annotation>>,
        dib: Result<Vec<u8>>,
    },
    Answered(Answer),
    SavePath(Result<Option<PathBuf>>),
    Saved {
        document: u32,
        saved: Vec<Arc<Annotation>>,
        path: PathBuf,
        result: SaveResult,
    },
    /// Dibuka dengan `--tray`.
    StartedInTray,
    Menu(Menu, Option<usize>),
    ColorPicked {
        color: Option<Rgb>,
        custom: [Rgb; CUSTOM_COLORS],
    },
    TrayMenu(Option<usize>),
}

type SaveResult = std::result::Result<(), SaveError>;

#[derive(Debug, thiserror::Error)]
pub enum SaveError {
    #[error("gambar hasil gagal dibuat")]
    Render(#[source] Error),
    #[error(transparent)]
    Store(StoreError),
}

/// Tahap pengambilan layar. `restore`: window terlihat sebelumnya, sehingga dikembalikan
/// jika user membatalkan.
#[derive(Debug)]
enum Phase {
    Ready,
    /// Window sedang disembunyikan atau layar sedang diambil.
    Capturing {
        restore: bool,
    },
    Picking {
        overlay: Window<()>,
        restore: bool,
    },
}

/// Yang dilanjutkan setelah perubahan disimpan atau dibuang.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Next {
    Snip,
    /// Dari menu tray: menunggu menu selesai memudar.
    SnipAfterMenu,
    Quit,
}

struct MainWindow {
    services: Services,
    strings: Strings,
    settings: Settings,
    font_family: String,
    painter: Painter,
    engine: TextEngine,
    appearance: Appearance,
    theme: Theme,
    toolbar: Toolbar,
    preview: Option<Preview>,
    /// Nomor dokumen, agar hasil kerja background untuk dokumen lama tidak salah alamat.
    document: u32,
    phase: Phase,
    /// Ikon tray tersedia; tanpa itu menutup window berarti keluar.
    tray: bool,
    saving: bool,
    next: Option<Next>,
    toast: Option<Toast>,
    last_frame: Option<Instant>,
    caret_visible: bool,
}

/// Menjalankan aplikasi sampai window utama ditutup.
pub fn run(services: Services, launch: Launch) -> Result<()> {
    let (settings, recovered) = match services.settings.load() {
        LoadedSettings::Ready(settings) => (settings, false),
        LoadedSettings::Recovered(settings) => (settings, true),
    };
    let saved = settings.window;
    // Window dibuat di monitor tujuan lebih dulu agar DPI-nya benar, baru diberi ukuran.
    let start = saved.map_or_else(system::work_area_at_pointer, |w| {
        Rect::new(w.x, w.y, w.x, w.y)
    });
    let text_scale = Appearance::current().text_scale;
    let scaled = |side: u32| round(to_f32(to_i32(side)) * text_scale.min(1.6)).unsigned_abs();
    let kind = Kind::Main {
        min_size: Size::new(scaled(MIN_SIZE.width), MIN_SIZE.height),
    };
    let initial = Rect::new(start.left, start.top, start.left + 1, start.top + 1);
    let window = Window::create("Snipzy", kind, initial, |window| {
        MainWindow::new(window, services, settings, recovered)
    })?;
    window.set_bounds(starting_bounds(saved, window.scale()));
    match launch {
        Launch::Window => window.show(saved.is_some_and(|w| w.maximized)),
        Launch::Snip => window.proxy().send(Message::Snip),
        Launch::Tray => window.proxy().send(Message::StartedInTray),
    }
    window::run()
}

/// Posisi terakhir jika masih terlihat di monitor yang ada, atau tengah layar.
fn starting_bounds(saved: Option<WindowPlacement>, scale: f32) -> Rect {
    let physical = |side: u32| round(to_f32(to_i32(side)) * scale);
    let Some(w) = saved else {
        let area = system::work_area_at_pointer();
        let (width, height) = (physical(DEFAULT_SIZE.width), physical(DEFAULT_SIZE.height));
        let left = area.left + (to_i32(area.width()) - width) / 2;
        let top = area.top + (to_i32(area.height()) - height) / 2;
        return Rect::new(left, top, left + width, top + height).fit_inside(area);
    };
    let bounds = Rect::new(w.x, w.y, w.x + physical(w.width), w.y + physical(w.height));
    bounds.fit_inside(system::work_area_near(bounds))
}

impl MainWindow {
    fn new(
        window: &Window<Message>,
        services: Services,
        settings: Settings,
        recovered: bool,
    ) -> Result<Self> {
        let strings = Strings::new(settings.language);
        let font_family = system::ui_font();
        let appearance = Appearance::current();
        let toolbar = Toolbar::new(window, strings)?;
        window.add_view(CANVAS)?;
        window.disable_transitions();
        let glass = window.set_backdrop(appearance.dark, appearance.high_contrast.is_none());
        let mut main = Self {
            services,
            strings,
            settings,
            painter: Painter::new()?,
            engine: TextEngine::new(&font_family)?,
            font_family,
            appearance,
            theme: Theme::new(&appearance, glass),
            toolbar,
            preview: None,
            document: 0,
            phase: Phase::Ready,
            tray: false,
            saving: false,
            next: None,
            toast: None,
            last_frame: None,
            caret_visible: true,
        };
        main.relayout(window);
        main.describe_canvas(window);
        match window.add_tray_icon(strings.get("tray.tip")) {
            Ok(()) => main.tray = true,
            Err(error) => tracing::warn!(
                error = &error as &dyn std::error::Error,
                "ikon tray tidak tersedia"
            ),
        }
        if let Err(error) = window.register_hotkey(HOTKEY.0, HOTKEY.1) {
            tracing::warn!(
                error = &error as &dyn std::error::Error,
                "hotkey tidak tersedia"
            );
            main.notify(window, "notice.hotkey_taken", Tone::Error);
        }
        if recovered {
            main.notify(window, "notice.settings_reset", Tone::Error);
        }
        Ok(main)
    }

    fn metrics(&self, window: &Window<Message>) -> Metrics {
        Metrics::new(window.scale(), self.appearance.text_scale)
    }

    // ----- Tampilan -----

    fn relayout(&mut self, window: &Window<Message>) {
        let m = self.metrics(window);
        self.toolbar.arrange(window, &self.engine, m);
        self.place_canvas(window, m);
    }

    /// Menaruh preview di bawah toolbar, yang tingginya berubah saat baris gaya muncul.
    fn place_canvas(&mut self, window: &Window<Message>, m: Metrics) {
        window.place(CANVAS, Some(self.toolbar.canvas_area()));
        if let Some(preview) = &mut self.preview {
            preview.resize(image_area(window, m), m);
        }
        window.invalidate_all();
    }

    fn refresh_appearance(&mut self, window: &Window<Message>) {
        let appearance = Appearance::current();
        if appearance != self.appearance {
            self.appearance = appearance;
            let glass = window.set_backdrop(appearance.dark, appearance.high_contrast.is_none());
            self.theme = Theme::new(&appearance, glass);
            self.relayout(window);
        }
    }

    /// Menyesuaikan toolbar dan preview setelah isi dokumen atau pilihan berubah.
    fn sync(&mut self, window: &Window<Message>) {
        let model = self
            .preview
            .as_ref()
            .map_or_else(Model::default, |preview| {
                let editor = &preview.editor;
                Model {
                    has_image: true,
                    tool: editor.tool(),
                    panel: editor.panel(),
                    can_undo: editor.can_undo(),
                    can_redo: editor.can_redo(),
                }
            });
        // Gaya dan alat terakhir dipakai lagi untuk screenshot berikutnya.
        if let Some(preview) = &self.preview {
            self.settings.styles = preview.editor.styles();
            self.settings.tool = preview.editor.tool();
        }
        let m = self.metrics(window);
        let area = self.toolbar.canvas_area();
        self.toolbar.update(window, model, &self.engine, m);
        if self.toolbar.canvas_area() != area {
            self.place_canvas(window, m);
        }
        self.restart_caret(window);
        window.invalidate(Target::Control(CANVAS), None);
    }

    fn restart_caret(&mut self, window: &Window<Message>) {
        self.caret_visible = true;
        let position = self
            .preview
            .as_ref()
            .and_then(|p| p.caret_position(&self.engine));
        let blink = system::caret_blink().filter(|_| position.is_some());
        match blink {
            Some(interval) => window.start_timer(TIMER_CARET, interval),
            None => window.stop_timer(TIMER_CARET),
        }
        if let Some(position) = position {
            window.set_ime_position(position);
        }
    }

    fn notify(&mut self, window: &Window<Message>, key: &'static str, tone: Tone) {
        self.show_toast(window, self.strings.get(key).to_owned(), tone);
    }

    fn show_toast(&mut self, window: &Window<Message>, text: String, tone: Tone) {
        let toast = Toast::new(text, tone);
        window.start_timer(TIMER_TOAST, toast.until_fade(Instant::now()));
        self.toast = Some(toast);
        self.describe_canvas(window);
        self.start_animation(window);
        window.invalidate(Target::Control(CANVAS), None);
    }

    /// Nama preview untuk screen reader, termasuk toast yang sedang tampil.
    fn describe_canvas(&self, window: &Window<Message>) {
        let key = if self.preview.is_some() {
            "canvas.image"
        } else {
            "canvas.empty"
        };
        let name = self.strings.get(key);
        let name = match &self.toast {
            Some(toast) => format!("{}. {name}", toast.text()),
            None => name.to_owned(),
        };
        window.set_label(CANVAS, &name, "");
    }

    fn start_animation(&mut self, window: &Window<Message>) {
        if self.appearance.animations && self.last_frame.is_none() {
            self.last_frame = Some(Instant::now());
            window.start_timer(TIMER_FRAME, FRAME);
        }
    }

    fn next_frame(&mut self, window: &Window<Message>) {
        let now = Instant::now();
        let elapsed = self
            .last_frame
            .map_or(FRAME, |last| now.duration_since(last));
        self.last_frame = Some(now);
        let changed = self.toolbar.advance(elapsed);
        for id in &changed {
            window.invalidate(Target::Control(*id), None);
        }
        let fading = self
            .toast
            .as_ref()
            .is_some_and(|toast| toast.is_animating(now));
        if fading {
            window.invalidate(Target::Control(CANVAS), None);
        }
        if self.toast.as_ref().is_some_and(|toast| toast.is_over(now)) {
            self.dismiss_toast(window);
        }
        if changed.is_empty() && !fading {
            self.last_frame = None;
            window.stop_timer(TIMER_FRAME);
            window.invalidate(Target::Control(CANVAS), None); // frame terakhir yang utuh
        }
    }

    fn dismiss_toast(&mut self, window: &Window<Message>) {
        self.toast = None;
        self.describe_canvas(window);
        window.invalidate(Target::Control(CANVAS), None);
    }

    fn toast_expired(&mut self, window: &Window<Message>) {
        window.stop_timer(TIMER_TOAST);
        if self.appearance.animations {
            self.start_animation(window);
        } else {
            self.dismiss_toast(window);
        }
    }

    // ----- Mengambil layar -----

    fn request(&mut self, window: &Window<Message>, next: Next) {
        if !matches!(self.phase, Phase::Ready) || self.next.is_some() {
            return;
        }
        if self.saving {
            self.next = Some(next); // dilanjutkan setelah penyimpanan selesai
            return;
        }
        let modified = self
            .preview
            .as_ref()
            .is_some_and(|p| p.editor.is_modified());
        if !modified {
            self.proceed(window, next);
            return;
        }
        self.next = Some(next);
        self.reveal(window);
        let strings = self.strings;
        window.run_modal(move |owner| {
            let (title, body) = (strings.get("confirm.title"), strings.get("confirm.body"));
            Message::Answered(dialog::ask(owner, title, body))
        });
    }

    fn proceed(&mut self, window: &Window<Message>, next: Next) {
        match next {
            Next::Snip => self.begin_capture(window, None),
            Next::SnipAfterMenu => self.begin_capture(window, Some(MENU_DELAY)),
            Next::Quit => self.quit(window),
        }
    }

    fn begin_capture(&mut self, window: &Window<Message>, wait: Option<Duration>) {
        let restore = window.is_on_screen();
        self.phase = Phase::Capturing { restore };
        let delay = if restore {
            window.hide();
            window.stop_timer(TIMER_CARET);
            Some(HIDE_DELAY.max(wait.unwrap_or_default()))
        } else {
            wait
        };
        match delay {
            Some(delay) => window.start_timer(TIMER_HIDE, delay),
            None => capture_in_background(window),
        }
    }

    fn captured(&mut self, window: &Window<Message>, result: Result<Shot>) {
        let opened = result.and_then(|shot| {
            let accent = Color::opaque(self.appearance.accent);
            let m = self.metrics(window);
            Overlay::open(shot, window.proxy(), &self.engine, self.strings, accent, m)
        });
        let restore = matches!(self.phase, Phase::Capturing { restore: true });
        match opened {
            Ok(overlay) => self.phase = Phase::Picking { overlay, restore },
            Err(error) => {
                tracing::error!(
                    error = &error as &dyn std::error::Error,
                    "gagal mengambil layar"
                );
                self.phase = Phase::Ready;
                self.reveal(window);
                self.notify(window, "error.capture", Tone::Error);
            }
        }
    }

    /// Menutup overlay. `true` jika window terlihat sebelum layar diambil.
    fn close_overlay(&mut self) -> bool {
        match std::mem::replace(&mut self.phase, Phase::Ready) {
            Phase::Picking { overlay, restore } => {
                overlay.destroy();
                restore
            }
            Phase::Capturing { restore } => restore,
            Phase::Ready => false,
        }
    }

    fn open_document(&mut self, window: &Window<Message>, image: Bitmap) {
        self.close_overlay();
        self.document = self.document.wrapping_add(1);
        let m = self.metrics(window);
        // Screenshot baru belum berisi apa pun untuk dihapus.
        let tool = match self.settings.tool {
            Tool::Eraser => Tool::Select,
            tool => tool,
        };
        let (styles, area) = (self.settings.styles, image_area(window, m));
        self.preview = Some(Preview::new(image, tool, styles, area, m));
        self.toast = None;
        self.describe_canvas(window);
        self.sync(window);
        self.reveal(window);
        window.focus(CANVAS);
        self.copy_image(window);
    }

    fn reveal(&mut self, window: &Window<Message>) {
        window.show(false);
        self.restart_caret(window);
    }

    /// Menampilkan window jika tidak sedang mengambil layar.
    fn show_main(&mut self, window: &Window<Message>) {
        if matches!(self.phase, Phase::Ready) {
            self.reveal(window);
        }
    }

    // ----- Salin dan simpan -----

    /// Data untuk kerja background: gambar, teks saat ini, dan nomor dokumen.
    fn job(&self) -> Option<Job> {
        let preview = self.preview.as_ref()?;
        Some(Job {
            document: self.document,
            image: Arc::clone(preview.editor.document().image()),
            annotations: preview.editor.snapshot(&self.engine),
            font_family: self.font_family.clone(),
        })
    }

    fn copy_image(&mut self, window: &Window<Message>) {
        let Some(job) = self.job() else { return };
        let proxy = window.proxy();
        std::thread::spawn(move || {
            let dib = job.flatten().map(|image| dib::encode(&image));
            let (document, saved) = (job.document, job.annotations);
            proxy.send(Message::ClipboardReady {
                document,
                saved,
                dib,
            });
        });
    }

    fn clipboard_ready(
        &mut self,
        window: &Window<Message>,
        document: u32,
        saved: &[Arc<Annotation>],
        dib: Result<Vec<u8>>,
    ) {
        if document != self.document {
            return; // sudah ada screenshot yang lebih baru
        }
        match dib.and_then(|dib| window.set_clipboard_image(&dib)) {
            Ok(()) => {
                self.mark_saved(saved);
                self.notify(window, "toast.copied", Tone::Info);
            }
            Err(error) => {
                tracing::error!(
                    error = &error as &dyn std::error::Error,
                    "gagal menyalin gambar"
                );
                self.notify(window, "error.copy", Tone::Error);
            }
        }
    }

    fn mark_saved(&mut self, saved: &[Arc<Annotation>]) {
        if let Some(preview) = &mut self.preview {
            preview.editor.mark_saved(saved);
        }
    }

    fn ask_save_path(&self, window: &Window<Message>) {
        if self.preview.is_none() || self.saving {
            return;
        }
        let request = SaveRequest {
            title: self.strings.get("save.title").to_owned(),
            filter_name: self.strings.get("save.filter").to_owned(),
            file_name: file_name::default_name(system::local_time()),
            folder: self.settings.last_save_dir.clone(),
        };
        window.run_modal(move |owner| Message::SavePath(dialog::ask_save_path(owner, &request)));
    }

    fn save_to(&mut self, window: &Window<Message>, path: PathBuf) {
        let Some(job) = self.job() else { return };
        self.saving = true;
        self.settings.last_save_dir = path.parent().map(Path::to_path_buf);
        self.notify(window, "toast.saving", Tone::Info);
        let (proxy, images) = (window.proxy(), Arc::clone(&self.services.images));
        std::thread::spawn(move || {
            let result = job
                .flatten()
                .map_err(SaveError::Render)
                .and_then(|image| images.save_png(&path, &image).map_err(SaveError::Store));
            let (document, saved) = (job.document, job.annotations);
            proxy.send(Message::Saved {
                document,
                saved,
                path,
                result,
            });
        });
    }

    fn saved(
        &mut self,
        window: &Window<Message>,
        document: u32,
        saved: &[Arc<Annotation>],
        path: &Path,
        result: SaveResult,
    ) {
        self.saving = false;
        let next = self.next.take();
        match result {
            Ok(()) => {
                if document == self.document {
                    self.mark_saved(saved);
                }
                let name = path
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned());
                let name = name.unwrap_or_default();
                let text = self.strings.with("toast.saved", &[("name", &name)]);
                self.show_toast(window, text, Tone::Info);
                if let Some(next) = next {
                    self.request(window, next);
                }
            }
            Err(error) => {
                // Aksi berikutnya dibatalkan agar hasil user tidak hilang.
                let key = match &error {
                    SaveError::Store(StoreError::PermissionDenied(_)) => "error.save_denied",
                    SaveError::Store(StoreError::DiskFull(_)) => "error.save_full",
                    SaveError::Store(StoreError::Other(_)) | SaveError::Render(_) => {
                        "error.save_other"
                    }
                };
                tracing::error!(
                    error = &error as &dyn std::error::Error,
                    "gagal menyimpan gambar"
                );
                self.notify(window, key, Tone::Error);
            }
        }
    }

    fn save_path_chosen(&mut self, window: &Window<Message>, result: Result<Option<PathBuf>>) {
        match result {
            Ok(Some(path)) => self.save_to(window, path),
            Ok(None) => self.next = None,
            Err(error) => {
                self.next = None;
                tracing::error!(
                    error = &error as &dyn std::error::Error,
                    "dialog simpan gagal"
                );
                self.notify(window, "error.save_other", Tone::Error);
            }
        }
        window.focus(CANVAS);
    }

    fn answered(&mut self, window: &Window<Message>, answer: Answer) {
        match answer {
            Answer::Yes => self.ask_save_path(window), // `next` dilanjutkan di `saved`
            Answer::No => {
                if let Some(next) = self.next.take() {
                    self.proceed(window, next);
                }
            }
            Answer::Cancel => {
                self.next = None;
                window.focus(CANVAS);
            }
        }
    }

    // ----- Window, tray, dan keluar -----

    fn remember_window(&mut self, window: &Window<Message>) {
        if let Some(placement) = window.placement() {
            let scale = window.scale();
            let logical = |side: u32| round(to_f32(to_i32(side)) / scale).unsigned_abs();
            self.settings.window = Some(WindowPlacement {
                x: placement.bounds.left,
                y: placement.bounds.top,
                width: logical(placement.bounds.width()),
                height: logical(placement.bounds.height()),
                maximized: placement.maximized,
            });
        }
    }

    fn save_settings(&self) {
        if let Err(error) = self.services.settings.save(&self.settings) {
            tracing::error!(
                error = &error as &dyn std::error::Error,
                "pengaturan gagal disimpan"
            );
        }
    }

    /// Tombol tutup: window hilang, tetapi hotkey dan ikon tray tetap ada.
    fn hide_to_tray(&mut self, window: &Window<Message>) {
        if !self.tray {
            self.request(window, Next::Quit);
            return;
        }
        self.remember_window(window);
        let first_time = !self.settings.tray_notice_shown;
        self.settings.tray_notice_shown = true;
        self.save_settings();
        window.hide();
        if first_time {
            let strings = self.strings;
            let title = strings.get("tray.notice_title");
            window.tray_notify(title, strings.get("tray.notice_body"));
        }
        // Tanpa perubahan yang belum tersimpan, tidak ada yang hilang jika gambar dilepas,
        // dan memorinya kembali ke sistem selama aplikasi menunggu di tray.
        let modified = self
            .preview
            .as_ref()
            .is_some_and(|p| p.editor.is_modified());
        if !modified {
            self.preview = None;
            self.toast = None;
            window.stop_timer(TIMER_TOAST);
            self.describe_canvas(window);
            self.sync(window);
            self.painter.release();
        }
        window.stop_timer(TIMER_CARET);
    }

    fn quit(&mut self, window: &Window<Message>) {
        self.remember_window(window);
        self.save_settings();
        window.destroy();
    }

    fn open_tray_menu(&self, window: &Window<Message>, at: Point) {
        let strings = self.strings;
        let text = |key| strings.get(key).to_owned();
        let starts = system::starts_with_windows(AUTOSTART_ARGUMENT);
        let items = vec![
            MenuItem::Default(format!("{}\tCtrl+Alt+S", strings.get("tray.snip"))),
            MenuItem::Action(text("tray.open")),
            MenuItem::Separator,
            MenuItem::Check(text("tray.autostart"), starts),
            MenuItem::Separator,
            MenuItem::Action(text("tray.quit")),
        ];
        window.run_modal(move |owner| Message::TrayMenu(owner.tray_menu(at, &items)));
    }

    fn tray_menu_chosen(&mut self, window: &Window<Message>, choice: Option<usize>) {
        match choice {
            Some(0) => {
                self.request(window, Next::SnipAfterMenu);
            }
            Some(1) => self.show_main(window),
            Some(3) => {
                let enable = !system::starts_with_windows(AUTOSTART_ARGUMENT);
                if let Err(error) = system::set_starts_with_windows(enable, AUTOSTART_ARGUMENT) {
                    tracing::error!(
                        error = &error as &dyn std::error::Error,
                        "start otomatis gagal diubah"
                    );
                    self.alert(window, "error.autostart");
                }
            }
            Some(5) => self.request(window, Next::Quit),
            _ => {}
        }
    }

    /// Error yang tetap terlihat walaupun window sedang tersembunyi.
    fn alert(&mut self, window: &Window<Message>, key: &'static str) {
        if window.is_on_screen() {
            self.notify(window, key, Tone::Error);
        } else {
            window.tray_notify("Snipzy", self.strings.get(key));
        }
    }

    // ----- Perintah -----

    fn clicked(&mut self, window: &Window<Message>, id: ControlId) {
        if let Some(tool) = toolbar::tool_of(id) {
            self.set_tool(window, tool);
            return;
        }
        if let Some(swatch) = toolbar::swatch_of(id) {
            self.restyle(window, Change::Color(swatch.rgb()));
        }
        match id {
            toolbar::NEW => self.request(window, Next::Snip),
            toolbar::COPY => self.copy_image(window),
            toolbar::SAVE => self.ask_save_path(window),
            toolbar::UNDO => self.edit(window, |preview, _| preview.editor.undo()),
            toolbar::REDO => self.edit(window, |preview, _| preview.editor.redo()),
            toolbar::SMALLER => self.step_size(window, FontSize::smaller),
            toolbar::LARGER => self.step_size(window, FontSize::larger),
            toolbar::CUSTOM => self.pick_color(window),
            toolbar::SHAPE => self.open_menu(window, Menu::Shape),
            toolbar::FILL => self.open_menu(window, Menu::Fill),
            toolbar::WIDTH => self.open_menu(window, Menu::Width),
            toolbar::HEADS => self.open_menu(window, Menu::Heads),
            toolbar::DASHED => {
                if let Some(panel) = self.panel() {
                    self.restyle(window, Change::Dashed(!panel.dashed));
                }
            }
            _ => {}
        }
        self.focus_typing(window);
    }

    /// Setelah mengganti gaya, user bisa langsung melanjutkan mengetik.
    fn focus_typing(&self, window: &Window<Message>) {
        if self.preview.as_ref().is_some_and(|p| p.editor.is_editing()) {
            window.focus(CANVAS);
        }
    }

    fn edit(&mut self, window: &Window<Message>, change: impl FnOnce(&mut Preview, &TextEngine)) {
        if let Some(preview) = &mut self.preview {
            change(preview, &self.engine);
            self.sync(window);
        }
    }

    fn panel(&self) -> Option<Panel> {
        self.preview.as_ref().and_then(|p| p.editor.panel())
    }

    fn set_tool(&mut self, window: &Window<Message>, tool: Tool) {
        self.edit(window, |preview, engine| {
            preview.editor.set_tool(tool, engine);
        });
        window.focus(CANVAS);
        self.update_cursor(window);
    }

    fn toggle_text_tool(&mut self, window: &Window<Message>) {
        let Some(preview) = &self.preview else { return };
        let tool = if preview.editor.tool() == Tool::Text {
            Tool::Select
        } else {
            Tool::Text
        };
        self.set_tool(window, tool);
    }

    fn restyle(&mut self, window: &Window<Message>, change: Change) {
        self.edit(window, |preview, engine| {
            preview.editor.restyle(change, engine);
        });
    }

    fn step_size(&mut self, window: &Window<Message>, step: fn(FontSize) -> Option<FontSize>) {
        if let Some(size) = self.panel().and_then(|panel| step(panel.size)) {
            self.restyle(window, Change::Size(size));
        }
    }

    fn open_menu(&self, window: &Window<Message>, menu: Menu) {
        let Some(panel) = self.panel() else { return };
        let strings = self.strings;
        let radio = |key: &'static str, on: bool| MenuItem::Radio(strings.get(key).to_owned(), on);
        let (anchor, items): (ControlId, Vec<MenuItem>) = match menu {
            Menu::Shape => (
                toolbar::SHAPE,
                ShapeKind::ALL
                    .iter()
                    .map(|&kind| radio(toolbar::shape_name(kind), kind == panel.shape))
                    .collect(),
            ),
            Menu::Fill => (
                toolbar::FILL,
                Fill::ALL
                    .iter()
                    .map(|&fill| radio(toolbar::fill_name(fill), fill == panel.fill))
                    .collect(),
            ),
            Menu::Width => (
                toolbar::WIDTH,
                Thickness::ALL
                    .iter()
                    .map(|&width| radio(toolbar::width_name(width), width == panel.width))
                    .collect(),
            ),
            Menu::Heads => (
                toolbar::HEADS,
                Heads::ALL
                    .iter()
                    .map(|&heads| radio(toolbar::heads_name(heads), heads == panel.heads))
                    .collect(),
            ),
        };
        window.run_modal(move |owner| Message::Menu(menu, owner.popup_menu(anchor, &items)));
    }

    fn menu_chosen(&mut self, window: &Window<Message>, menu: Menu, choice: Option<usize>) {
        let change = choice.and_then(|index| match menu {
            Menu::Shape => ShapeKind::ALL.get(index).copied().map(Change::Shape),
            Menu::Fill => Fill::ALL.get(index).copied().map(Change::Fill),
            Menu::Width => Thickness::ALL.get(index).copied().map(Change::Width),
            Menu::Heads => Heads::ALL.get(index).copied().map(Change::Heads),
        });
        if let Some(change) = change {
            self.restyle(window, change);
        }
        self.focus_typing(window);
    }

    fn pick_color(&self, window: &Window<Message>) {
        let Some(panel) = self.panel() else { return };
        let mut custom = [Rgb::hex(0xFF_FF_FF); CUSTOM_COLORS];
        for (slot, color) in custom.iter_mut().zip(&self.settings.custom_colors) {
            *slot = *color;
        }
        window.run_modal(move |owner| {
            let mut custom = custom;
            let color = dialog::choose_color(owner, panel.color, &mut custom);
            Message::ColorPicked { color, custom }
        });
    }

    fn color_picked(
        &mut self,
        window: &Window<Message>,
        color: Option<Rgb>,
        custom: [Rgb; CUSTOM_COLORS],
    ) {
        self.settings.custom_colors = custom.to_vec();
        if let Some(color) = color {
            self.restyle(window, Change::Color(color));
        }
        self.focus_typing(window);
    }

    fn update_cursor(&self, window: &Window<Message>) {
        let at = window.pointer(Target::Control(CANVAS));
        let cursor = self
            .preview
            .as_ref()
            .map_or(Cursor::Arrow, |p| p.cursor(at, &self.engine));
        window.set_cursor(cursor);
    }

    fn message(&mut self, window: &Window<Message>, message: Message) {
        match message {
            Message::Snip => self.request(window, Next::Snip),
            Message::Captured(result) => self.captured(window, result),
            Message::Picked(image) => self.open_document(window, image),
            Message::PickCancelled => {
                // Dari tray, membatalkan berarti kembali diam di tray.
                if self.close_overlay() || !self.tray {
                    self.reveal(window);
                }
            }
            Message::ClipboardReady {
                document,
                saved,
                dib,
            } => {
                self.clipboard_ready(window, document, &saved, dib);
            }
            Message::Answered(answer) => self.answered(window, answer),
            Message::SavePath(result) => self.save_path_chosen(window, result),
            Message::Saved {
                document,
                saved,
                path,
                result,
            } => {
                self.saved(window, document, &saved, &path, result);
            }
            Message::StartedInTray => {
                if !self.tray {
                    self.reveal(window);
                }
            }
            Message::Menu(menu, choice) => self.menu_chosen(window, menu, choice),
            Message::ColorPicked { color, custom } => self.color_picked(window, color, custom),
            Message::TrayMenu(choice) => self.tray_menu_chosen(window, choice),
        }
    }

    fn timer(&mut self, window: &Window<Message>, id: TimerId) {
        match id {
            TIMER_HIDE => {
                window.stop_timer(TIMER_HIDE);
                capture_in_background(window);
            }
            TIMER_FRAME => self.next_frame(window),
            TIMER_TOAST => self.toast_expired(window),
            TIMER_CARET => {
                self.caret_visible = !self.caret_visible;
                window.invalidate(Target::Control(CANVAS), None);
            }
            _ => {}
        }
    }
}

impl Handler<Message> for MainWindow {
    fn event(&mut self, window: &Window<Message>, event: Event<Message>) {
        match event {
            Event::Clicked(id) => self.clicked(window, id),
            Event::Hover { id, inside } => {
                if self.toolbar.hover(id, inside, self.appearance.animations) {
                    self.start_animation(window);
                }
                window.invalidate(Target::Control(id), None);
            }
            Event::PointerPressed {
                target: Target::Control(_),
                at,
                clicks,
                modifiers,
            } => {
                self.edit(window, |p, engine| p.pressed(at, clicks, modifiers, engine));
                self.update_cursor(window);
            }
            Event::PointerMoved {
                target: Target::Control(_),
                at,
                pressed,
                modifiers,
            } => {
                if pressed {
                    let shift = modifiers.shift;
                    self.edit(window, |preview, engine| preview.dragged(at, shift, engine));
                }
                self.update_cursor(window);
            }
            Event::PointerReleased {
                target: Target::Control(_),
                at,
            } => {
                self.edit(window, |preview, engine| preview.released(at, engine));
                self.update_cursor(window);
            }
            Event::PointerCancelled => {
                self.edit(window, |preview, _| preview.editor.pointer_cancelled());
            }
            Event::Char(c) => {
                self.edit(window, |preview, _| {
                    preview.editor.insert(c.encode_utf8(&mut [0; 4]));
                });
            }
            Event::FocusChanged => window.invalidate(Target::Control(CANVAS), None),
            Event::Resized => self.relayout(window),
            Event::AppearanceChanged => self.refresh_appearance(window),
            Event::Timer(id) => self.timer(window, id),
            Event::Hotkey | Event::Remote(RemoteCommand::Snip) => self.request(window, Next::Snip),
            Event::Remote(RemoteCommand::Show) | Event::Tray(TrayEvent::Activate) => {
                self.show_main(window);
            }
            Event::Tray(TrayEvent::Menu(at)) => self.open_tray_menu(window, at),
            Event::CloseRequested => self.hide_to_tray(window),
            Event::SessionEnding => {
                self.remember_window(window);
                self.save_settings();
            }
            Event::Message(message) => self.message(window, message),
            Event::PointerPressed { .. }
            | Event::PointerMoved { .. }
            | Event::PointerReleased { .. }
            | Event::SecondaryClicked => {}
        }
    }

    fn key(&mut self, window: &Window<Message>, press: KeyPress) -> bool {
        // Preview lebih dulu: Ctrl+C dengan teks terseleksi menyalin teks, bukan gambar.
        if press.focus == Some(CANVAS)
            && let Some(preview) = &mut self.preview
            && preview.key(window, press, &self.engine)
        {
            self.sync(window);
            return true;
        }
        let Modifiers { shift, ctrl, alt } = press.modifiers;
        let Key::Letter(letter) = press.key else {
            return false;
        };
        if alt {
            return false;
        }
        if !ctrl {
            let typing = self.preview.as_ref().is_none_or(|p| p.editor.is_editing());
            let Some(tool) = tool_for_letter(letter).filter(|_| !typing && !shift) else {
                return false;
            };
            self.set_tool(window, tool);
            return true;
        }
        match letter {
            'N' => self.request(window, Next::Snip),
            'S' => self.ask_save_path(window),
            'C' => self.copy_image(window),
            'T' => self.toggle_text_tool(window),
            'Z' if shift => self.edit(window, |preview, _| preview.editor.redo()),
            'Z' => self.edit(window, |preview, _| preview.editor.undo()),
            'Y' => self.edit(window, |preview, _| preview.editor.redo()),
            _ => return false,
        }
        true
    }

    fn paint(&mut self, window: &Window<Message>, paint: &mut Paint<'_>) {
        let m = self.metrics(window);
        let (painter, engine, theme) = (&self.painter, &self.engine, &self.theme);
        let result = match paint.target {
            Target::Root => self
                .toolbar
                .paint_background(paint, painter, engine, theme, m),
            Target::Control(CANVAS) => self.paint_canvas(paint, m),
            Target::Control(id) => self
                .toolbar
                .paint_control(id, paint, painter, engine, theme, m),
        };
        if let Err(error) = result {
            tracing::error!(error = &error as &dyn std::error::Error, "gagal menggambar");
        }
    }
}

impl MainWindow {
    fn paint_canvas(&self, paint: &mut Paint<'_>, m: Metrics) -> Result<()> {
        if paint.area == Rect::from_size(paint.size) {
            return self.paint_whole_canvas(paint.surface, paint.state.focus_ring, m);
        }
        // Windows hanya meminta sebagian: gambar utuh lalu ambil bagian itu.
        let mut whole = Surface::new(paint.size)?;
        self.paint_whole_canvas(&mut whole, paint.state.focus_ring, m)?;
        paint
            .surface
            .draw_surface(&whole, Point::new(paint.area.left, paint.area.top));
        Ok(())
    }

    fn paint_whole_canvas(&self, surface: &mut Surface, focused: bool, m: Metrics) -> Result<()> {
        let (painter, engine, theme) = (&self.painter, &self.engine, &self.theme);
        match &self.preview {
            Some(preview) => {
                preview.paint(
                    surface,
                    painter,
                    engine,
                    theme,
                    m,
                    self.caret_visible && focused,
                )?;
            }
            None => preview::paint_empty(surface, painter, engine, self.strings, theme, m)?,
        }
        if let Some(toast) = &self.toast {
            toast.paint(
                surface,
                painter,
                engine,
                theme,
                m,
                self.appearance.animations,
            )?;
        }
        Ok(())
    }
}

/// Pintasan satu huruf untuk alat, seperti di aplikasi gambar pada umumnya.
const fn tool_for_letter(letter: char) -> Option<Tool> {
    Some(match letter {
        'V' => Tool::Select,
        'P' => Tool::Pen,
        'H' => Tool::Highlighter,
        'T' => Tool::Text,
        'R' => Tool::Shape,
        'A' => Tool::Line,
        'N' => Tool::Step,
        'B' => Tool::Pixelate,
        'E' => Tool::Eraser,
        _ => return None,
    })
}

struct Job {
    document: u32,
    image: Arc<Bitmap>,
    annotations: Vec<Arc<Annotation>>,
    font_family: String,
}

impl Job {
    fn flatten(&self) -> Result<Arc<Bitmap>> {
        render::flatten(&self.image, &self.annotations, &self.font_family)
    }
}

/// Area gambar di dalam view, dengan jarak untuk bayangan.
fn image_area(window: &Window<Message>, m: Metrics) -> Rect {
    Rect::from_size(window.size(Target::Control(CANVAS))).inflate(-m.whole(18.0))
}

fn capture_in_background(window: &Window<Message>) {
    let proxy = window.proxy();
    std::thread::spawn(move || proxy.send(Message::Captured(capture_screen())));
}
