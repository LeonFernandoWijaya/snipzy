//! Perilaku preview: menggambar, menulis, memilih, memindah, mengubah ukuran, dan menghapus
//! anotasi.
//!
//! Semua titik dalam koordinat gambar. Editor tidak tahu apa pun tentang window,
//! sehingga seluruh alur interaksi bisa dites dengan pengukur teks tiruan.

use std::borrow::Cow;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::document::{Annotation, AnnotationId, Document};
use crate::geometry::{PointF, RectF, SizeF, to_f32, to_i32};
use crate::mark::{self, Family, Line, Mark, Pixelate, Shape, Step, Stroke, Text};
use crate::path;
use crate::ports::TextMetrics;
use crate::style::{Fill, FontSize, Heads, Rgb, ShapeKind, Styles, Thickness};
use crate::text_buffer::{Motion, Selection, TextBuffer};

/// Batas titik satu coretan, agar satu drag sangat panjang tidak menghabiskan memori.
const MAX_STROKE_POINTS: usize = 20_000;

/// Alat yang aktif di preview.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Tool {
    /// Memilih, memindah, dan mengubah ukuran anotasi.
    #[default]
    Select,
    /// Coretan bebas.
    Pen,
    /// Stabilo transparan.
    Highlighter,
    /// Klik di gambar membuat teks baru.
    Text,
    /// Bentuk.
    Shape,
    /// Garis dan panah.
    Line,
    /// Nomor langkah.
    Step,
    /// Menyamarkan area.
    Pixelate,
    /// Menghapus anotasi yang disentuh.
    Eraser,
}

impl Tool {
    /// Semua alat sesuai urutan di toolbar.
    pub const ALL: [Self; 9] = [
        Self::Select,
        Self::Pen,
        Self::Highlighter,
        Self::Text,
        Self::Shape,
        Self::Line,
        Self::Step,
        Self::Pixelate,
        Self::Eraser,
    ];

    /// Kelompok gaya untuk anotasi yang dibuat alat ini.
    #[must_use]
    pub const fn family(self) -> Option<Family> {
        match self {
            Self::Select | Self::Eraser => None,
            Self::Pen => Some(Family::Pen),
            Self::Highlighter => Some(Family::Highlighter),
            Self::Text => Some(Family::Text),
            Self::Shape => Some(Family::Shape),
            Self::Line => Some(Family::Line),
            Self::Step => Some(Family::Step),
            Self::Pixelate => Some(Family::Pixelate),
        }
    }
}

/// Satu penekanan tombol mouse.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Press {
    /// Jumlah klik beruntun (1 = tunggal, 2 = ganda).
    pub clicks: u8,
    /// Shift ditahan: memperpanjang seleksi teks.
    pub shift: bool,
}

/// Gerak vertikal kursor, yang bergantung pada layout teks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Vertical {
    /// Satu baris ke atas.
    Up,
    /// Satu baris ke bawah.
    Down,
}

/// Bentuk pointer yang sesuai untuk posisi tertentu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pointer {
    /// Panah biasa.
    Arrow,
    /// Siap menggambar atau menaruh sesuatu.
    Cross,
    /// Di atas teks yang sedang diketik.
    Text,
    /// Siap memindah.
    Move,
    /// Mengubah lebar.
    ResizeHorizontal,
    /// Mengubah tinggi.
    ResizeVertical,
    /// Sudut kiri atas atau kanan bawah.
    ResizeDiagonal,
    /// Sudut kanan atas atau kiri bawah.
    ResizeAntiDiagonal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Side {
    Start,
    Middle,
    End,
}

/// Pegangan anotasi terpilih.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Grip {
    Box(Side, Side),
    From,
    To,
}

#[derive(Debug, Clone)]
enum Mode {
    Idle,
    Selected(AnnotationId),
    Moving {
        id: AnnotationId,
        /// Titik yang ditekan.
        start: PointF,
        delta: PointF,
        moved: bool,
        was_selected: bool,
    },
    Resizing {
        id: AnnotationId,
        grip: Grip,
        original: Mark,
        mark: Mark,
    },
    Drawing {
        anchor: PointF,
        mark: Mark,
    },
    Erasing(Vec<AnnotationId>),
    Editing(Editing),
}

#[derive(Debug, Clone)]
struct Editing {
    /// `None` untuk teks baru yang belum masuk dokumen.
    id: Option<AnnotationId>,
    /// Posisi yang diinginkan user. Posisi sebenarnya digeser agar teks tetap di dalam gambar.
    anchor: PointF,
    color: Rgb,
    size: FontSize,
    buffer: TextBuffer,
    drag: Option<EditDrag>,
    /// Kolom yang dipertahankan saat kursor naik/turun melewati baris pendek.
    goal_x: Option<f32>,
}

#[derive(Debug, Clone, Copy)]
enum EditDrag {
    Selecting,
    Moving { grab: PointF },
}

/// Anotasi yang siap digambar.
#[derive(Debug, Clone, PartialEq)]
pub struct Shown<'a> {
    /// Isinya.
    pub mark: Cow<'a, Mark>,
    /// Geseran sementara selama dipindah.
    pub offset: PointF,
    /// Akan dihapus penghapus: digambar samar.
    pub faded: bool,
}

/// Isi preview untuk satu frame.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Scene<'a> {
    /// Semua anotasi dari yang paling belakang, termasuk yang sedang dibuat.
    pub marks: Vec<Shown<'a>>,
    /// Bingkai anotasi yang dipilih.
    pub frame: Option<RectF>,
    /// Titik pegangan untuk mengubah ukuran.
    pub handles: Vec<PointF>,
    /// Sorotan seleksi teks.
    pub highlights: Vec<RectF>,
    /// Kursor ketik.
    pub caret: Option<RectF>,
}

/// Pilihan gaya yang relevan saat ini: milik anotasi terpilih, atau untuk anotasi baru.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Panel {
    /// Jenis anotasi.
    pub family: Family,
    /// Warna.
    pub color: Rgb,
    /// Ketebalan garis.
    pub width: Thickness,
    /// Ukuran teks atau nomor.
    pub size: FontSize,
    /// Jenis bentuk.
    pub shape: ShapeKind,
    /// Isi bentuk.
    pub fill: Fill,
    /// Putus-putus.
    pub dashed: bool,
    /// Ujung garis.
    pub heads: Heads,
}

/// Perubahan gaya dari toolbar.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Change {
    /// Warna.
    Color(Rgb),
    /// Ketebalan.
    Width(Thickness),
    /// Ukuran teks atau nomor.
    Size(FontSize),
    /// Jenis bentuk.
    Shape(ShapeKind),
    /// Isi bentuk.
    Fill(Fill),
    /// Putus-putus.
    Dashed(bool),
    /// Ujung garis.
    Heads(Heads),
}

/// State editor untuk satu dokumen.
#[derive(Debug, Clone)]
pub struct Editor {
    document: Document,
    tool: Tool,
    mode: Mode,
    styles: Styles,
    handle: f32,
}

impl Editor {
    /// Membuka dokumen dengan alat dan gaya terakhir yang dipakai user.
    #[must_use]
    pub const fn new(document: Document, tool: Tool, styles: Styles) -> Self {
        Self {
            document,
            tool,
            mode: Mode::Idle,
            styles,
            handle: 8.0,
        }
    }

    /// Dokumen yang diedit.
    #[must_use]
    pub const fn document(&self) -> &Document {
        &self.document
    }

    /// Menandai isi yang sudah tersimpan. Lihat [`Document::mark_saved`].
    pub fn mark_saved(&mut self, saved: &[Arc<Annotation>]) {
        self.document.mark_saved(saved);
    }

    /// Anotasi seperti yang terlihat sekarang, termasuk teks yang sedang diketik, tanpa
    /// mengganggu ketikan.
    #[must_use]
    pub fn snapshot(&self, metrics: &dyn TextMetrics) -> Vec<Arc<Annotation>> {
        let mut copy = self.clone();
        copy.finish(metrics);
        copy.document.annotations().to_vec()
    }

    /// Alat yang aktif.
    #[must_use]
    pub const fn tool(&self) -> Tool {
        self.tool
    }

    /// Mengganti alat. Teks yang sedang diketik diselesaikan lebih dulu.
    pub fn set_tool(&mut self, tool: Tool, metrics: &dyn TextMetrics) {
        self.finish(metrics);
        self.mode = Mode::Idle;
        self.tool = tool;
    }

    /// Lebar area pegangan dalam pixel gambar.
    pub const fn set_handle(&mut self, handle: f32) {
        self.handle = handle;
    }

    /// Gaya untuk anotasi berikutnya.
    #[must_use]
    pub const fn styles(&self) -> Styles {
        self.styles
    }

    /// Apakah user sedang mengetik.
    #[must_use]
    pub const fn is_editing(&self) -> bool {
        matches!(self.mode, Mode::Editing(_))
    }

    /// Apakah ada perubahan yang belum disimpan, termasuk teks yang sedang diketik.
    #[must_use]
    pub fn is_modified(&self) -> bool {
        let pending = match &self.mode {
            Mode::Editing(editing) => {
                let before = match editing.id.and_then(|id| self.document.get(id)) {
                    Some(Mark::Text(text)) => text.text.as_str(),
                    _ => "",
                };
                before != editing.buffer.text()
            }
            _ => false,
        };
        pending || self.document.is_modified()
    }

    // ----- Gaya -----

    /// Pilihan gaya yang ditampilkan toolbar. `None` jika tidak ada yang relevan.
    #[must_use]
    pub fn panel(&self) -> Option<Panel> {
        let defaults = |family: Family| {
            let s = &self.styles;
            let marker = family == Family::Highlighter;
            Panel {
                family,
                color: if marker { s.marker_color } else { s.color },
                width: if marker { s.marker_width } else { s.width },
                size: if family == Family::Step {
                    s.step_size
                } else {
                    s.text_size
                },
                shape: s.shape,
                fill: s.fill,
                dashed: s.dashed,
                heads: s.heads,
            }
        };
        if let Mode::Editing(editing) = &self.mode {
            return Some(Panel {
                color: editing.color,
                size: editing.size,
                ..defaults(Family::Text)
            });
        }
        let Some(mark) = self.target().and_then(|id| self.document.get(id)) else {
            return self.tool.family().map(defaults);
        };
        let mut panel = defaults(mark.family());
        match mark {
            Mark::Text(text) => (panel.color, panel.size) = (text.color, text.size),
            Mark::Shape(shape) => {
                panel.color = shape.color;
                panel.width = shape.width;
                panel.shape = shape.kind;
                panel.fill = shape.fill;
                panel.dashed = shape.dashed;
            }
            Mark::Line(line) => {
                panel.color = line.color;
                panel.width = line.width;
                panel.heads = line.heads;
                panel.dashed = line.dashed;
            }
            Mark::Stroke(stroke) => (panel.color, panel.width) = (stroke.color, stroke.width),
            Mark::Step(step) => (panel.color, panel.size) = (step.color, step.size),
            Mark::Pixelate(_) => {}
        }
        Some(panel)
    }

    /// Mengubah gaya anotasi terpilih sekaligus gaya anotasi berikutnya.
    pub fn restyle(&mut self, change: Change, metrics: &dyn TextMetrics) {
        let Some(Panel { family, .. }) = self.panel() else {
            return;
        };
        let (s, marker) = (&mut self.styles, family == Family::Highlighter);
        match change {
            Change::Color(color) if marker => s.marker_color = color,
            Change::Color(color) => s.color = color,
            Change::Width(width) if marker => s.marker_width = width,
            Change::Width(width) => s.width = width,
            Change::Size(size) if family == Family::Step => s.step_size = size,
            Change::Size(size) => s.text_size = size,
            Change::Shape(kind) => s.shape = kind,
            Change::Fill(fill) => s.fill = fill,
            Change::Dashed(dashed) => s.dashed = dashed,
            Change::Heads(heads) => s.heads = heads,
        }
        match &mut self.mode {
            Mode::Editing(editing) => match change {
                Change::Color(color) => editing.color = color,
                Change::Size(size) => editing.size = size,
                _ => {}
            },
            Mode::Selected(id) => {
                let id = *id;
                let Some(mut changed) = self.document.get(id).cloned() else {
                    return;
                };
                apply(&mut changed, change);
                if let Mark::Text(text) = &mut changed {
                    let size = measure(&self.document, metrics, text);
                    text.origin = keep_inside(&self.document, text.origin, size);
                }
                self.document.update(id, |mark| *mark = changed);
            }
            _ => {}
        }
    }

    // ----- Mouse -----

    /// Tombol mouse ditekan.
    pub fn pointer_pressed(&mut self, p: PointF, press: Press, metrics: &dyn TextMetrics) {
        if let Mode::Editing(editing) = &mut self.mode {
            let rect = editing_rect(&self.document, editing, metrics);
            if rect.contains(p) {
                let block = self.document.block(editing.buffer.text(), editing.size);
                let local = PointF::new(p.x - rect.x, p.y - rect.y);
                let index = metrics.index_at(block, local);
                if press.clicks >= 2 {
                    editing.buffer.select_word_at(index);
                } else {
                    let selection = if press.shift {
                        Selection::Extend
                    } else {
                        Selection::Collapse
                    };
                    editing.buffer.set_caret(index, selection);
                }
                editing.drag = Some(EditDrag::Selecting);
                editing.goal_x = None;
                return;
            }
            if rect.inflate(self.handle).contains(p) {
                let grab = PointF::new(p.x - rect.x, p.y - rect.y);
                editing.drag = Some(EditDrag::Moving { grab });
                return;
            }
            // Klik di luar hanya menyelesaikan teks, tidak langsung membuat teks baru.
            self.finish(metrics);
            self.mode = Mode::Idle;
            if let Some(id) = self.grabbable_at(p, metrics) {
                self.grab(id, p, false);
            }
            return;
        }

        if let Some((id, grip)) = self.grip_at(p) {
            if let Some(original) = self.document.get(id).cloned() {
                self.mode = Mode::Resizing {
                    id,
                    grip,
                    mark: original.clone(),
                    original,
                };
            }
            return;
        }
        if let Some(id) = self.grabbable_at(p, metrics) {
            let is_text = matches!(self.document.get(id), Some(Mark::Text(_)));
            if press.clicks >= 2 && is_text {
                self.edit_existing(id, Some(p), metrics);
            } else {
                let was_selected = self.selected() == Some(id);
                self.grab(id, p, was_selected);
            }
            return;
        }

        let p = self.clamp(p);
        match self.tool {
            Tool::Select => self.mode = Mode::Idle,
            Tool::Text => self.edit_new(p),
            Tool::Eraser => {
                self.mode = Mode::Erasing(Vec::new());
                self.erase_at(p, metrics);
            }
            tool => {
                self.mode = self
                    .new_mark(tool, p)
                    .map_or(Mode::Idle, |mark| Mode::Drawing { anchor: p, mark });
            }
        }
    }

    /// Pointer bergerak selama tombol ditekan. `shift` mengunci bentuk menjadi sama sisi
    /// dan garis ke kelipatan 45 derajat.
    pub fn pointer_dragged(&mut self, p: PointF, shift: bool, metrics: &dyn TextMetrics) {
        if matches!(self.mode, Mode::Erasing(_)) {
            self.erase_at(p, metrics);
            return;
        }
        let clamped = self.clamp(p);
        let (handle, document) = (self.handle, &self.document);
        match &mut self.mode {
            Mode::Moving {
                id,
                start,
                delta,
                moved,
                ..
            } => {
                let Some(mark) = document.get(*id) else {
                    return;
                };
                let wanted = PointF::new(p.x - start.x, p.y - start.y);
                // Sedikit gerakan saat klik tidak boleh menggeser apa pun.
                if *moved || wanted.x.abs().max(wanted.y.abs()) > handle / 2.0 {
                    *moved = true;
                    let bounds = mark.bounds(|text| measure(document, metrics, text));
                    *delta = keep_delta_inside(document, bounds, wanted);
                }
            }
            Mode::Resizing {
                grip,
                original,
                mark,
                ..
            } => *mark = resized(original, *grip, clamped, shift),
            Mode::Drawing { anchor, mark } => draw_to(mark, *anchor, clamped, shift, handle),
            Mode::Editing(editing) => match editing.drag {
                Some(EditDrag::Selecting) => {
                    let rect = editing_rect(document, editing, metrics);
                    let block = document.block(editing.buffer.text(), editing.size);
                    let local = PointF::new(p.x - rect.x, p.y - rect.y);
                    let index = metrics.index_at(block, local);
                    editing.buffer.set_caret(index, Selection::Extend);
                }
                Some(EditDrag::Moving { grab }) => {
                    let rect = editing_rect(document, editing, metrics);
                    let size = SizeF::new(rect.width, rect.height);
                    let target = PointF::new(p.x - grab.x, p.y - grab.y);
                    editing.anchor = keep_inside(document, target, size);
                }
                None => {}
            },
            // Penghapus ditangani di atas.
            Mode::Idle | Mode::Selected(_) | Mode::Erasing(_) => {}
        }
    }

    /// Tombol mouse dilepas.
    pub fn pointer_released(&mut self, p: PointF, metrics: &dyn TextMetrics) {
        match std::mem::replace(&mut self.mode, Mode::Idle) {
            Mode::Moving {
                id,
                delta,
                moved,
                was_selected,
                ..
            } => {
                self.mode = Mode::Selected(id);
                if moved {
                    self.document.update(id, |mark| mark.translate(delta));
                } else if was_selected && matches!(self.document.get(id), Some(Mark::Text(_))) {
                    self.edit_existing(id, Some(p), metrics);
                }
            }
            Mode::Resizing { id, mark, .. } => {
                self.document.update(id, |current| *current = mark);
                self.mode = Mode::Selected(id);
            }
            Mode::Drawing { mark, .. } => {
                if self.big_enough(&mark) {
                    let select = matches!(mark, Mark::Shape(_) | Mark::Line(_) | Mark::Pixelate(_));
                    let id = self.document.add(mark);
                    if select {
                        self.mode = Mode::Selected(id);
                    }
                }
            }
            Mode::Erasing(ids) => self.document.remove_all(&ids),
            Mode::Editing(mut editing) => {
                editing.drag = None;
                self.mode = Mode::Editing(editing);
            }
            mode @ (Mode::Idle | Mode::Selected(_)) => self.mode = mode,
        }
    }

    /// Membatalkan drag yang sedang berjalan, misalnya saat window kehilangan mouse.
    pub fn pointer_cancelled(&mut self) {
        match &mut self.mode {
            Mode::Moving { id, .. } | Mode::Resizing { id, .. } => self.mode = Mode::Selected(*id),
            Mode::Drawing { .. } | Mode::Erasing(_) => self.mode = Mode::Idle,
            Mode::Editing(editing) => editing.drag = None,
            Mode::Idle | Mode::Selected(_) => {}
        }
    }

    /// Bentuk pointer untuk posisi tertentu.
    #[must_use]
    pub fn pointer_at(&self, p: PointF, metrics: &dyn TextMetrics) -> Pointer {
        match &self.mode {
            Mode::Editing(editing) => {
                let rect = editing_rect(&self.document, editing, metrics);
                if matches!(editing.drag, Some(EditDrag::Moving { .. })) {
                    return Pointer::Move;
                }
                if rect.contains(p) {
                    return Pointer::Text;
                }
                if rect.inflate(self.handle).contains(p) {
                    return Pointer::Move;
                }
            }
            Mode::Moving { .. } => return Pointer::Move,
            Mode::Resizing { grip, .. } => return grip_pointer(*grip),
            Mode::Drawing { .. } | Mode::Erasing(_) => return Pointer::Cross,
            Mode::Idle | Mode::Selected(_) => {}
        }
        if let Some((_, grip)) = self.grip_at(p) {
            return grip_pointer(grip);
        }
        if self.grabbable_at(p, metrics).is_some() {
            return Pointer::Move;
        }
        match self.tool {
            Tool::Select => Pointer::Arrow,
            _ => Pointer::Cross,
        }
    }

    // ----- Keyboard -----

    /// Menyisipkan ketikan atau hasil paste. `false` jika tidak sedang mengetik.
    pub fn insert(&mut self, text: &str) -> bool {
        self.with_buffer(|buffer| buffer.insert(text))
    }

    /// Menghapus karakter atau kata saat mengetik.
    pub fn delete_text(&mut self, motion: Motion) -> bool {
        self.with_buffer(|buffer| buffer.delete(motion))
    }

    /// Menggerakkan kursor ketik.
    pub fn move_caret(&mut self, motion: Motion, selection: Selection) -> bool {
        self.with_buffer(|buffer| buffer.move_caret(motion, selection))
    }

    /// Menyeleksi semua teks yang sedang diketik.
    pub fn select_all_text(&mut self) -> bool {
        self.with_buffer(TextBuffer::select_all)
    }

    /// Menggerakkan kursor ke baris atas atau bawah.
    pub fn move_caret_vertically(
        &mut self,
        direction: Vertical,
        selection: Selection,
        metrics: &dyn TextMetrics,
    ) -> bool {
        let Mode::Editing(editing) = &mut self.mode else {
            return false;
        };
        let block = self.document.block(editing.buffer.text(), editing.size);
        let caret = metrics.caret(block, editing.buffer.caret());
        let x = editing.goal_x.unwrap_or(caret.x);
        let y = match direction {
            Vertical::Up => caret.y - caret.height / 2.0,
            Vertical::Down => caret.bottom() + caret.height / 2.0,
        };
        let height = metrics.measure(block).height;
        let index = if y < 0.0 {
            0
        } else if y >= height {
            editing.buffer.text().len()
        } else {
            metrics.index_at(block, PointF::new(x, y))
        };
        editing.buffer.set_caret(index, selection);
        editing.goal_x = Some(x);
        true
    }

    /// Teks yang sedang diseleksi.
    #[must_use]
    pub fn selected_text(&self) -> Option<&str> {
        match &self.mode {
            Mode::Editing(editing) => editing.buffer.selected_text(),
            _ => None,
        }
    }

    /// Mulai mengetik dari keyboard: edit teks terpilih, atau buat teks baru di tengah gambar.
    pub fn activate(&mut self, metrics: &dyn TextMetrics) -> bool {
        match self.mode {
            Mode::Selected(id) => self.edit_existing(id, None, metrics),
            Mode::Idle if self.tool == Tool::Text => {
                let size = self.document.image().size();
                let block = self.document.block("", self.styles.text_size);
                let line = metrics.measure(block).height;
                self.edit_new(PointF::new(
                    to_f32(to_i32(size.width / 3)),
                    to_f32(to_i32(size.height / 2)) - line / 2.0,
                ));
                true
            }
            _ => false,
        }
    }

    /// Esc: selesai mengetik atau batal menggambar, lalu lepas pilihan, lalu kembali ke
    /// alat pilih.
    ///
    /// `false` jika tidak ada lagi yang bisa dilepas.
    pub fn escape(&mut self, metrics: &dyn TextMetrics) -> bool {
        match self.mode {
            Mode::Editing(_) => self.finish(metrics),
            Mode::Selected(_) | Mode::Drawing { .. } | Mode::Erasing(_) => self.mode = Mode::Idle,
            Mode::Moving { id, .. } | Mode::Resizing { id, .. } => self.mode = Mode::Selected(id),
            Mode::Idle if self.tool != Tool::Select => self.tool = Tool::Select,
            Mode::Idle => return false,
        }
        true
    }

    /// Menghapus anotasi yang dipilih.
    pub fn delete_selected(&mut self) -> bool {
        let Mode::Selected(id) = self.mode else {
            return false;
        };
        self.document.remove(id);
        self.mode = Mode::Idle;
        true
    }

    /// Menggeser anotasi terpilih dengan tombol panah.
    pub fn nudge(&mut self, dx: f32, dy: f32, metrics: &dyn TextMetrics) -> bool {
        let Mode::Selected(id) = self.mode else {
            return false;
        };
        let Some(mark) = self.document.get(id) else {
            return false;
        };
        let bounds = mark.bounds(|text| measure(&self.document, metrics, text));
        let delta = keep_delta_inside(&self.document, bounds, PointF::new(dx, dy));
        self.document.update(id, |mark| mark.translate(delta));
        true
    }

    // ----- Riwayat -----

    /// Apakah tombol undo aktif. Saat mengetik, undo berlaku untuk ketikan.
    #[must_use]
    pub fn can_undo(&self) -> bool {
        match &self.mode {
            Mode::Editing(editing) => editing.buffer.can_undo(),
            _ => self.document.can_undo(),
        }
    }

    /// Apakah tombol redo aktif.
    #[must_use]
    pub fn can_redo(&self) -> bool {
        match &self.mode {
            Mode::Editing(editing) => editing.buffer.can_redo(),
            _ => self.document.can_redo(),
        }
    }

    /// Membatalkan ketikan terakhir, atau perubahan dokumen terakhir.
    pub fn undo(&mut self) {
        if !self.with_buffer(|buffer| _ = buffer.undo()) && self.document.undo() {
            self.mode = Mode::Idle;
        }
    }

    /// Mengulang yang dibatalkan.
    pub fn redo(&mut self) {
        if !self.with_buffer(|buffer| _ = buffer.redo()) && self.document.redo() {
            self.mode = Mode::Idle;
        }
    }

    /// Memasukkan teks yang sedang diketik ke dokumen. Teks kosong dibuang.
    pub fn finish(&mut self, metrics: &dyn TextMetrics) {
        let Mode::Editing(editing) = &self.mode else {
            return;
        };
        let rect = editing_rect(&self.document, editing, metrics);
        let origin = PointF::new(rect.x, rect.y);
        let Mode::Editing(editing) = std::mem::replace(&mut self.mode, Mode::Idle) else {
            return;
        };
        let text = editing.buffer.text().trim_end();
        let committed = Text {
            origin,
            text: text.to_owned(),
            color: editing.color,
            size: editing.size,
        };
        match (editing.id, text.trim().is_empty()) {
            (Some(id), true) => self.document.remove(id),
            (None, true) => {}
            (Some(id), false) => {
                self.document
                    .update(id, |mark| *mark = Mark::Text(committed));
                self.mode = Mode::Selected(id);
            }
            (None, false) => {
                let id = self.document.add(Mark::Text(committed));
                self.mode = Mode::Selected(id);
            }
        }
    }

    // ----- Tampilan -----

    /// Isi preview saat ini.
    #[must_use]
    pub fn scene(&self, metrics: &dyn TextMetrics) -> Scene<'_> {
        let mut scene = Scene::default();
        let editing = match &self.mode {
            Mode::Editing(editing) => Some(editing),
            _ => None,
        };
        let edited = editing.map(|editing| {
            let rect = editing_rect(&self.document, editing, metrics);
            let block = self.document.block(editing.buffer.text(), editing.size);
            let shift = |r: RectF| RectF::new(r.x + rect.x, r.y + rect.y, r.width, r.height);
            scene.frame = Some(rect.inflate(self.handle));
            scene.caret = Some(shift(metrics.caret(block, editing.buffer.caret())));
            let selection = editing.buffer.selection();
            if !selection.is_empty() {
                scene.highlights = metrics
                    .highlights(block, selection)
                    .into_iter()
                    .map(shift)
                    .collect();
            }
            Mark::Text(Text {
                origin: PointF::new(rect.x, rect.y),
                text: editing.buffer.text().to_owned(),
                color: editing.color,
                size: editing.size,
            })
        });
        let erased: &[AnnotationId] = match &self.mode {
            Mode::Erasing(ids) => ids,
            _ => &[],
        };
        let target = self.target();

        for annotation in self.document.annotations() {
            let id = annotation.id;
            if let (Some(editing), Some(edited)) = (editing, &edited)
                && editing.id == Some(id)
            {
                scene.marks.push(still(Cow::Owned(edited.clone())));
                continue;
            }
            let mut shown = still(Cow::Borrowed(&annotation.mark));
            shown.faded = erased.contains(&id);
            match &self.mode {
                Mode::Moving {
                    id: moving, delta, ..
                } if *moving == id => shown.offset = *delta,
                Mode::Resizing {
                    id: resizing, mark, ..
                } if *resizing == id => shown.mark = Cow::Borrowed(mark),
                _ => {}
            }
            if editing.is_none() && target == Some(id) {
                self.decorate(&mut scene, &shown, metrics);
            }
            scene.marks.push(shown);
        }
        if let (Some(editing), Some(edited)) = (editing, edited)
            && editing.id.is_none()
        {
            scene.marks.push(still(Cow::Owned(edited)));
        }
        if let Mode::Drawing { mark, .. } = &self.mode {
            scene.marks.push(still(Cow::Borrowed(mark)));
        }
        scene
    }

    /// Bingkai dan pegangan untuk anotasi terpilih.
    fn decorate(&self, scene: &mut Scene<'_>, shown: &Shown<'_>, metrics: &dyn TextMetrics) {
        let mut bounds = shown
            .mark
            .bounds(|text| measure(&self.document, metrics, text));
        bounds.x += shown.offset.x;
        bounds.y += shown.offset.y;
        let shift = |p: PointF| PointF::new(p.x + shown.offset.x, p.y + shown.offset.y);
        match &*shown.mark {
            Mark::Shape(_) | Mark::Pixelate(_) => {
                scene.frame = Some(bounds);
                scene.handles = box_grips(bounds).into_iter().map(|(_, p)| p).collect();
            }
            Mark::Line(line) => scene.handles = vec![shift(line.from), shift(line.to)],
            Mark::Stroke(stroke) => {
                scene.frame = Some(bounds.inflate(stroke.px() / 2.0 + self.handle / 2.0));
            }
            Mark::Step(_) => scene.frame = Some(bounds.inflate(self.handle / 2.0)),
            Mark::Text(_) => scene.frame = Some(bounds.inflate(self.handle)),
        }
    }

    // ----- Internal -----

    fn with_buffer(&mut self, change: impl FnOnce(&mut TextBuffer)) -> bool {
        let Mode::Editing(editing) = &mut self.mode else {
            return false;
        };
        change(&mut editing.buffer);
        editing.goal_x = None;
        true
    }

    const fn selected(&self) -> Option<AnnotationId> {
        match self.mode {
            Mode::Selected(id) => Some(id),
            _ => None,
        }
    }

    /// Anotasi yang gayanya ditampilkan dan yang diberi bingkai.
    fn target(&self) -> Option<AnnotationId> {
        match &self.mode {
            Mode::Selected(id) | Mode::Moving { id, .. } | Mode::Resizing { id, .. } => Some(*id),
            Mode::Editing(editing) => editing.id,
            Mode::Idle | Mode::Drawing { .. } | Mode::Erasing(_) => None,
        }
    }

    /// Titik di dalam gambar yang paling dekat.
    fn clamp(&self, p: PointF) -> PointF {
        let size = self.document.image().size();
        let (width, height) = (to_f32(to_i32(size.width)), to_f32(to_i32(size.height)));
        PointF::new(p.x.clamp(0.0, width), p.y.clamp(0.0, height))
    }

    /// Anotasi teratas di titik ini yang boleh dipegang dengan alat sekarang.
    ///
    /// Alat gambar tetap menggambar di atas anotasi lain, kecuali di atas anotasi yang
    /// baru saja dipilih, agar bisa langsung dipindah.
    fn grabbable_at(&self, p: PointF, metrics: &dyn TextMetrics) -> Option<AnnotationId> {
        let selected = self.selected();
        self.hit(p, metrics, |id, mark| match self.tool {
            Tool::Select => true,
            Tool::Text => matches!(mark, Mark::Text(_)),
            Tool::Step => matches!(mark, Mark::Step(_)) || selected == Some(id),
            Tool::Shape | Tool::Line | Tool::Pixelate => selected == Some(id),
            Tool::Pen | Tool::Highlighter | Tool::Eraser => false,
        })
    }

    fn hit(
        &self,
        p: PointF,
        metrics: &dyn TextMetrics,
        accept: impl Fn(AnnotationId, &Mark) -> bool,
    ) -> Option<AnnotationId> {
        self.document
            .annotations()
            .iter()
            .rev()
            .find(|a| {
                accept(a.id, &a.mark)
                    && a.mark.hit(p, self.handle, |text| {
                        measure(&self.document, metrics, text)
                    })
            })
            .map(|a| a.id)
    }

    /// Pegangan anotasi terpilih di titik ini.
    fn grip_at(&self, p: PointF) -> Option<(AnnotationId, Grip)> {
        if matches!(self.tool, Tool::Pen | Tool::Highlighter | Tool::Eraser) {
            return None;
        }
        let id = self.selected()?;
        let grips = match self.document.get(id)? {
            Mark::Shape(Shape { rect, .. }) | Mark::Pixelate(Pixelate { rect }) => box_grips(*rect),
            Mark::Line(line) => vec![(Grip::From, line.from), (Grip::To, line.to)],
            Mark::Text(_) | Mark::Stroke(_) | Mark::Step(_) => Vec::new(),
        };
        grips
            .into_iter()
            .filter(|(_, at)| path::distance(*at, p) <= self.handle)
            .min_by(|a, b| path::distance(a.1, p).total_cmp(&path::distance(b.1, p)))
            .map(|(grip, _)| (id, grip))
    }

    fn grab(&mut self, id: AnnotationId, p: PointF, was_selected: bool) {
        self.mode = Mode::Moving {
            id,
            start: p,
            delta: PointF::default(),
            moved: false,
            was_selected,
        };
    }

    fn erase_at(&mut self, p: PointF, metrics: &dyn TextMetrics) {
        let Mode::Erasing(erased) = &self.mode else {
            return;
        };
        let hit = self.hit(p, metrics, |id, _| !erased.contains(&id));
        if let (Some(id), Mode::Erasing(erased)) = (hit, &mut self.mode) {
            erased.push(id);
        }
    }

    fn new_mark(&self, tool: Tool, p: PointF) -> Option<Mark> {
        let s = &self.styles;
        let empty = RectF::at(p, SizeF::default());
        Some(match tool {
            Tool::Pen | Tool::Highlighter => {
                let marker = tool == Tool::Highlighter;
                Mark::Stroke(Stroke {
                    points: vec![p],
                    color: if marker { s.marker_color } else { s.color },
                    width: if marker { s.marker_width } else { s.width },
                    marker,
                })
            }
            Tool::Shape => Mark::Shape(Shape {
                kind: s.shape,
                rect: empty,
                color: s.color,
                width: s.width,
                fill: s.fill,
                dashed: s.dashed,
            }),
            Tool::Line => Mark::Line(Line {
                from: p,
                to: p,
                color: s.color,
                width: s.width,
                heads: s.heads,
                dashed: s.dashed,
            }),
            Tool::Step => Mark::Step(Step {
                center: p,
                number: self.document.next_step_number(),
                color: s.color,
                size: s.step_size,
            }),
            Tool::Pixelate => Mark::Pixelate(Pixelate { rect: empty }),
            Tool::Select | Tool::Text | Tool::Eraser => return None,
        })
    }

    /// Bentuk dari klik tanpa drag terlalu kecil untuk dilihat, jadi dibuang.
    fn big_enough(&self, mark: &Mark) -> bool {
        let least = self.handle / 2.0;
        match mark {
            Mark::Shape(Shape { rect, .. }) | Mark::Pixelate(Pixelate { rect }) => {
                rect.width >= least && rect.height >= least
            }
            Mark::Line(line) => path::distance(line.from, line.to) >= self.handle,
            Mark::Text(_) | Mark::Stroke(_) | Mark::Step(_) => true,
        }
    }

    fn edit_new(&mut self, anchor: PointF) {
        self.mode = Mode::Editing(Editing {
            id: None,
            anchor,
            color: self.styles.color,
            size: self.styles.text_size,
            buffer: TextBuffer::new(""),
            drag: None,
            goal_x: None,
        });
    }

    fn edit_existing(
        &mut self,
        id: AnnotationId,
        at: Option<PointF>,
        metrics: &dyn TextMetrics,
    ) -> bool {
        let Some(Mark::Text(text)) = self.document.get(id) else {
            return false;
        };
        let mut buffer = TextBuffer::new(&text.text);
        if let Some(p) = at {
            let block = self.document.block(&text.text, text.size);
            let local = PointF::new(p.x - text.origin.x, p.y - text.origin.y);
            buffer.set_caret(metrics.index_at(block, local), Selection::Collapse);
        }
        self.mode = Mode::Editing(Editing {
            id: Some(id),
            anchor: text.origin,
            color: text.color,
            size: text.size,
            buffer,
            drag: None,
            goal_x: None,
        });
        true
    }
}

const fn still(mark: Cow<'_, Mark>) -> Shown<'_> {
    Shown {
        mark,
        offset: PointF::new(0.0, 0.0),
        faded: false,
    }
}

fn measure(document: &Document, metrics: &dyn TextMetrics, text: &Text) -> SizeF {
    metrics.measure(document.block(&text.text, text.size))
}

fn apply(mark: &mut Mark, change: Change) {
    match change {
        Change::Color(new) => {
            if let Mark::Text(Text { color, .. })
            | Mark::Shape(Shape { color, .. })
            | Mark::Line(Line { color, .. })
            | Mark::Stroke(Stroke { color, .. })
            | Mark::Step(Step { color, .. }) = mark
            {
                *color = new;
            }
        }
        Change::Width(new) => {
            if let Mark::Shape(Shape { width, .. })
            | Mark::Line(Line { width, .. })
            | Mark::Stroke(Stroke { width, .. }) = mark
            {
                *width = new;
            }
        }
        Change::Size(new) => {
            if let Mark::Text(Text { size, .. }) | Mark::Step(Step { size, .. }) = mark {
                *size = new;
            }
        }
        Change::Dashed(new) => {
            if let Mark::Shape(Shape { dashed, .. }) | Mark::Line(Line { dashed, .. }) = mark {
                *dashed = new;
            }
        }
        Change::Shape(kind) => {
            if let Mark::Shape(shape) = mark {
                shape.kind = kind;
            }
        }
        Change::Fill(fill) => {
            if let Mark::Shape(shape) = mark {
                shape.fill = fill;
            }
        }
        Change::Heads(heads) => {
            if let Mark::Line(line) = mark {
                line.heads = heads;
            }
        }
    }
}

fn draw_to(mark: &mut Mark, anchor: PointF, p: PointF, shift: bool, handle: f32) {
    match mark {
        Mark::Shape(Shape { rect, .. }) | Mark::Pixelate(Pixelate { rect }) => {
            let end = if shift {
                mark::square_from(anchor, p)
            } else {
                p
            };
            *rect = mark::rect_between(anchor, end);
        }
        Mark::Line(line) => {
            line.to = if shift {
                mark::snap_angle(line.from, p)
            } else {
                p
            };
        }
        Mark::Stroke(stroke) => {
            // Titik yang terlalu rapat tidak menambah detail, hanya memori.
            let far = stroke
                .points
                .last()
                .is_none_or(|last| path::distance(*last, p) >= handle / 4.0);
            if far && stroke.points.len() < MAX_STROKE_POINTS {
                stroke.points.push(p);
            }
        }
        Mark::Step(step) => step.center = p,
        Mark::Text(_) => {}
    }
}

fn resized(original: &Mark, grip: Grip, p: PointF, shift: bool) -> Mark {
    let mut mark = original.clone();
    match (&mut mark, grip) {
        (Mark::Shape(Shape { rect, .. }) | Mark::Pixelate(Pixelate { rect }), Grip::Box(x, y)) => {
            let (mut left, mut top, mut right, mut bottom) =
                (rect.x, rect.y, rect.right(), rect.bottom());
            match x {
                Side::Start => left = p.x,
                Side::End => right = p.x,
                Side::Middle => {}
            }
            match y {
                Side::Start => top = p.y,
                Side::End => bottom = p.y,
                Side::Middle => {}
            }
            *rect = mark::rect_between(PointF::new(left, top), PointF::new(right, bottom));
        }
        (Mark::Line(line), Grip::From) => {
            line.from = if shift {
                mark::snap_angle(line.to, p)
            } else {
                p
            };
        }
        (Mark::Line(line), Grip::To) => {
            line.to = if shift {
                mark::snap_angle(line.from, p)
            } else {
                p
            };
        }
        _ => {}
    }
    mark
}

fn box_grips(r: RectF) -> Vec<(Grip, PointF)> {
    let at = |side: Side, start: f32, size: f32| match side {
        Side::Start => start,
        Side::Middle => start + size / 2.0,
        Side::End => start + size,
    };
    let sides = [Side::Start, Side::Middle, Side::End];
    sides
        .into_iter()
        .flat_map(|y| sides.into_iter().map(move |x| (x, y)))
        .filter(|&(x, y)| (x, y) != (Side::Middle, Side::Middle))
        .map(|(x, y)| {
            let p = PointF::new(at(x, r.x, r.width), at(y, r.y, r.height));
            (Grip::Box(x, y), p)
        })
        .collect()
}

const fn grip_pointer(grip: Grip) -> Pointer {
    match grip {
        Grip::Box(Side::Start, Side::Start) | Grip::Box(Side::End, Side::End) => {
            Pointer::ResizeDiagonal
        }
        Grip::Box(Side::End, Side::Start) | Grip::Box(Side::Start, Side::End) => {
            Pointer::ResizeAntiDiagonal
        }
        Grip::Box(Side::Middle, _) => Pointer::ResizeVertical,
        Grip::Box(_, Side::Middle) => Pointer::ResizeHorizontal,
        Grip::From | Grip::To => Pointer::Move,
    }
}

fn editing_rect(document: &Document, editing: &Editing, metrics: &dyn TextMetrics) -> RectF {
    let size = metrics.measure(document.block(editing.buffer.text(), editing.size));
    RectF::at(keep_inside(document, editing.anchor, size), size)
}

/// Menggeser secukupnya agar seluruhnya berada di dalam gambar.
fn keep_inside(document: &Document, origin: PointF, size: SizeF) -> PointF {
    let image = document.image().size();
    let (width, height) = (to_f32(to_i32(image.width)), to_f32(to_i32(image.height)));
    PointF::new(
        origin.x.min(width - size.width).max(0.0),
        origin.y.min(height - size.height).max(0.0),
    )
}

fn keep_delta_inside(document: &Document, bounds: RectF, delta: PointF) -> PointF {
    let wanted = PointF::new(bounds.x + delta.x, bounds.y + delta.y);
    let size = SizeF::new(bounds.width, bounds.height);
    let target = keep_inside(document, wanted, size);
    PointF::new(target.x - bounds.x, target.y - bounds.y)
}

#[cfg(test)]
mod tests {
    use std::ops::Range;

    use super::*;
    use crate::bitmap::Bitmap;
    use crate::geometry::Size;
    use crate::ports::TextBlock;
    use crate::style::Swatch;

    /// Font tiruan: tiap karakter ASCII selebar 10 dan tiap baris setinggi 20.
    struct Grid;

    impl Grid {
        fn locate(text: &str, index: usize) -> (usize, usize) {
            let before = &text[..index];
            let line = before.matches('\n').count();
            (line, index - before.rfind('\n').map_or(0, |i| i + 1))
        }
    }

    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss
    )]
    impl TextMetrics for Grid {
        fn measure(&self, block: TextBlock<'_>) -> SizeF {
            let widest = block.text.split('\n').map(str::len).max().unwrap_or(0);
            let lines = block.text.split('\n').count();
            SizeF::new(widest as f32 * 10.0, lines as f32 * 20.0)
        }
        fn index_at(&self, block: TextBlock<'_>, point: PointF) -> usize {
            let lines: Vec<&str> = block.text.split('\n').collect();
            let line = ((point.y / 20.0).max(0.0) as usize).min(lines.len() - 1);
            let start: usize = lines[..line].iter().map(|l| l.len() + 1).sum();
            start + ((point.x / 10.0).round().max(0.0) as usize).min(lines[line].len())
        }
        fn caret(&self, block: TextBlock<'_>, index: usize) -> RectF {
            let (line, column) = Self::locate(block.text, index);
            RectF::new(column as f32 * 10.0, line as f32 * 20.0, 1.0, 20.0)
        }
        fn highlights(&self, block: TextBlock<'_>, range: Range<usize>) -> Vec<RectF> {
            let (line, column) = Self::locate(block.text, range.start);
            let width = range.len() as f32 * 10.0;
            vec![RectF::new(
                column as f32 * 10.0,
                line as f32 * 20.0,
                width,
                20.0,
            )]
        }
    }

    const ONE: Press = Press {
        clicks: 1,
        shift: false,
    };
    const TWO: Press = Press {
        clicks: 2,
        shift: false,
    };

    const NONE: [&Mark; 0] = [];

    fn at(x: f32, y: f32) -> PointF {
        PointF::new(x, y)
    }

    fn editor() -> Editor {
        let image = Bitmap::new(Size::new(400, 300), vec![0; 400 * 300 * 4]).unwrap();
        Editor::new(
            Document::new(Arc::new(image)),
            Tool::Select,
            Styles::default(),
        )
    }

    fn click(editor: &mut Editor, p: PointF) {
        editor.pointer_pressed(p, ONE, &Grid);
        editor.pointer_released(p, &Grid);
    }

    fn drag(editor: &mut Editor, from: PointF, to: PointF, shift: bool) {
        editor.pointer_pressed(from, ONE, &Grid);
        editor.pointer_dragged(
            at(from.x.midpoint(to.x), from.y.midpoint(to.y)),
            shift,
            &Grid,
        );
        editor.pointer_dragged(to, shift, &Grid);
        editor.pointer_released(to, &Grid);
    }

    fn marks(editor: &Editor) -> Vec<&Mark> {
        editor
            .document()
            .annotations()
            .iter()
            .map(|a| &a.mark)
            .collect()
    }

    fn text_of(mark: &Mark) -> &Text {
        match mark {
            Mark::Text(text) => text,
            other => panic!("bukan teks: {other:?}"),
        }
    }

    fn shape_of(mark: &Mark) -> &Shape {
        match mark {
            Mark::Shape(shape) => shape,
            other => panic!("bukan bentuk: {other:?}"),
        }
    }

    fn first_text(editor: &Editor) -> &Text {
        text_of(marks(editor)[0])
    }

    fn shown_text_origin(scene: &Scene<'_>) -> PointF {
        text_of(&scene.marks[0].mark).origin
    }

    /// Editor dengan satu teks "halo" di (50, 60), tidak ada yang terpilih.
    fn with_text() -> Editor {
        let mut e = editor();
        e.set_tool(Tool::Text, &Grid);
        click(&mut e, at(50.0, 60.0));
        e.insert("halo");
        e.set_tool(Tool::Select, &Grid);
        e
    }

    // ----- Teks -----

    #[test]
    fn click_then_type_adds_text_where_clicked() {
        let e = with_text();
        let text = first_text(&e);
        assert_eq!((text.text.as_str(), text.origin), ("halo", at(50.0, 60.0)));
        assert!(e.is_modified());
    }

    #[test]
    fn select_tool_does_not_create_anything() {
        let mut e = editor();
        click(&mut e, at(50.0, 60.0));
        drag(&mut e, at(10.0, 10.0), at(90.0, 90.0), false);
        assert!(!e.is_editing());
        assert!(!e.insert("x"));
        assert_eq!(marks(&e), NONE);
    }

    #[test]
    fn empty_text_is_discarded_without_history() {
        let mut e = editor();
        e.set_tool(Tool::Text, &Grid);
        click(&mut e, at(50.0, 60.0));
        e.insert("  \n ");
        e.finish(&Grid);
        assert_eq!(marks(&e), NONE);
        assert!(!e.can_undo());
        assert!(!e.is_modified());
    }

    #[test]
    fn undo_buttons_follow_typing_then_the_document() {
        let mut e = editor();
        e.set_tool(Tool::Text, &Grid);
        click(&mut e, at(50.0, 60.0));
        assert!(!e.can_undo() && !e.can_redo());
        e.insert("halo");
        assert!(e.can_undo() && !e.can_redo());
        e.undo();
        assert!(!e.can_undo() && e.can_redo());
        e.redo();
        e.finish(&Grid);
        assert!(e.can_undo() && !e.can_redo());
    }

    #[test]
    fn click_outside_commits_and_only_the_next_click_creates() {
        let mut e = editor();
        e.set_tool(Tool::Text, &Grid);
        click(&mut e, at(50.0, 60.0));
        e.insert("satu");
        click(&mut e, at(300.0, 200.0));
        assert!(!e.is_editing());
        assert_eq!(marks(&e).len(), 1);
        click(&mut e, at(300.0, 200.0));
        assert!(e.is_editing());
    }

    #[test]
    fn text_near_the_edge_is_shifted_to_stay_visible() {
        let mut e = editor();
        e.set_tool(Tool::Text, &Grid);
        click(&mut e, at(390.0, 295.0));
        e.insert("panjang");
        assert_eq!(shown_text_origin(&e.scene(&Grid)), at(330.0, 280.0));
        // Menghapus huruf mengembalikan teks ke titik yang diklik.
        for _ in 0..6 {
            e.delete_text(Motion::Left);
        }
        assert_eq!(shown_text_origin(&e.scene(&Grid)), at(390.0, 280.0));
    }

    #[test]
    fn drag_moves_text_as_one_undo_step() {
        let mut e = with_text();
        e.pointer_pressed(at(60.0, 70.0), ONE, &Grid);
        for step in 1_u8..=10 {
            e.pointer_dragged(at(60.0 + f32::from(step) * 10.0, 70.0), false, &Grid);
        }
        e.pointer_released(at(160.0, 70.0), &Grid);
        assert_eq!(first_text(&e).origin, at(150.0, 60.0));
        e.undo();
        assert_eq!(first_text(&e).origin, at(50.0, 60.0));
    }

    #[test]
    fn tiny_movement_while_clicking_does_not_move_text() {
        let mut e = with_text();
        e.pointer_pressed(at(60.0, 70.0), ONE, &Grid);
        e.pointer_dragged(at(62.0, 71.0), false, &Grid);
        e.pointer_released(at(62.0, 71.0), &Grid);
        assert_eq!(first_text(&e).origin, at(50.0, 60.0));
        assert!(e.scene(&Grid).frame.is_some());
    }

    #[test]
    fn dragging_cannot_push_text_out_of_the_image() {
        let mut e = with_text();
        e.pointer_pressed(at(60.0, 70.0), ONE, &Grid);
        e.pointer_dragged(at(9000.0, -9000.0), false, &Grid);
        e.pointer_released(at(9000.0, -9000.0), &Grid);
        assert_eq!(first_text(&e).origin, at(360.0, 0.0));
    }

    #[test]
    fn double_click_edits_at_the_clicked_character() {
        let mut e = with_text();
        e.pointer_pressed(at(70.0, 70.0), ONE, &Grid);
        e.pointer_released(at(70.0, 70.0), &Grid);
        e.pointer_pressed(at(70.0, 70.0), TWO, &Grid);
        e.pointer_released(at(70.0, 70.0), &Grid);
        assert!(e.is_editing());
        e.insert("_");
        e.finish(&Grid);
        assert_eq!(first_text(&e).text, "ha_lo");
    }

    #[test]
    fn second_click_on_selected_text_edits_it() {
        let mut e = with_text();
        click(&mut e, at(60.0, 70.0));
        assert!(!e.is_editing());
        click(&mut e, at(60.0, 70.0));
        assert!(e.is_editing());
    }

    #[test]
    fn clearing_existing_text_deletes_it_and_undo_restores_it() {
        let mut e = with_text();
        click(&mut e, at(60.0, 70.0));
        e.activate(&Grid);
        e.select_all_text();
        e.delete_text(Motion::Left);
        e.finish(&Grid);
        assert_eq!(marks(&e), NONE);
        e.undo();
        assert_eq!(first_text(&e).text, "halo");
    }

    #[test]
    fn style_changes_apply_to_selected_text_and_become_default() {
        let mut e = with_text();
        click(&mut e, at(60.0, 70.0));
        e.restyle(Change::Color(Swatch::Blue.rgb()), &Grid);
        assert_eq!(first_text(&e).color, Swatch::Blue.rgb());
        e.escape(&Grid);
        assert_eq!(e.styles().color, Swatch::Blue.rgb());
    }

    #[test]
    fn style_change_while_typing_keeps_typing() {
        let mut e = editor();
        e.set_tool(Tool::Text, &Grid);
        click(&mut e, at(50.0, 60.0));
        e.insert("a");
        e.restyle(Change::Size(FontSize::nearest(64)), &Grid);
        assert!(e.insert("b"));
        e.finish(&Grid);
        let text = first_text(&e);
        assert_eq!((text.text.as_str(), text.size.px()), ("ab", 64));
    }

    #[test]
    fn escape_steps_out_one_level_at_a_time() {
        let mut e = editor();
        e.set_tool(Tool::Text, &Grid);
        click(&mut e, at(50.0, 60.0));
        e.insert("a");
        assert!(e.escape(&Grid) && !e.is_editing());
        assert!(e.scene(&Grid).frame.is_some());
        assert!(e.escape(&Grid));
        assert!(e.scene(&Grid).frame.is_none());
        assert!(e.escape(&Grid));
        assert_eq!(e.tool(), Tool::Select);
        assert!(!e.escape(&Grid));
    }

    #[test]
    fn whole_flow_works_from_the_keyboard() {
        let mut e = editor();
        e.set_tool(Tool::Text, &Grid);
        assert!(e.activate(&Grid));
        e.insert("halo");
        e.escape(&Grid);
        let before = first_text(&e).origin;
        assert!(e.nudge(10.0, 0.0, &Grid));
        assert_eq!(first_text(&e).origin, at(before.x + 10.0, before.y));
        assert!(e.delete_selected());
        assert_eq!(marks(&e), NONE);
    }

    #[test]
    fn vertical_motion_remembers_the_column() {
        let mut e = editor();
        e.set_tool(Tool::Text, &Grid);
        click(&mut e, at(0.0, 0.0));
        e.insert("abcdef\nx\nabcdef");
        e.move_caret_vertically(Vertical::Up, Selection::Collapse, &Grid);
        assert_eq!(e.scene(&Grid).caret.unwrap().x, 10.0);
        e.move_caret_vertically(Vertical::Up, Selection::Collapse, &Grid);
        assert_eq!(e.scene(&Grid).caret.unwrap().x, 60.0);
        e.move_caret_vertically(Vertical::Up, Selection::Collapse, &Grid);
        assert_eq!(
            e.scene(&Grid).caret.unwrap(),
            RectF::new(0.0, 0.0, 1.0, 20.0)
        );
    }

    #[test]
    fn dragging_inside_text_selects_characters() {
        let mut e = editor();
        e.set_tool(Tool::Text, &Grid);
        click(&mut e, at(50.0, 60.0));
        e.insert("halo dunia");
        e.pointer_pressed(at(50.0, 70.0), ONE, &Grid);
        e.pointer_dragged(at(90.0, 70.0), false, &Grid);
        e.pointer_released(at(90.0, 70.0), &Grid);
        assert_eq!(e.selected_text(), Some("halo"));
    }

    #[test]
    fn undo_while_typing_affects_typing_only() {
        let mut e = with_text();
        e.set_tool(Tool::Text, &Grid);
        click(&mut e, at(200.0, 200.0));
        e.insert("dua");
        e.undo();
        assert!(e.is_editing());
        assert_eq!(marks(&e).len(), 1);
    }

    #[test]
    fn text_in_progress_counts_as_modified() {
        let mut e = editor();
        e.set_tool(Tool::Text, &Grid);
        click(&mut e, at(50.0, 60.0));
        assert!(!e.is_modified());
        e.insert("a");
        assert!(e.is_modified());
    }

    #[test]
    fn snapshot_includes_typing_and_matches_the_later_commit() {
        let mut e = with_text();
        e.set_tool(Tool::Text, &Grid);
        click(&mut e, at(200.0, 200.0));
        e.insert("dua");
        let saved = e.snapshot(&Grid);
        assert_eq!(saved.len(), 2);
        assert!(e.is_editing());
        e.mark_saved(&saved);
        e.finish(&Grid);
        assert!(!e.is_modified());
    }

    #[test]
    fn pointer_shape_explains_what_a_click_does() {
        let mut e = with_text();
        assert_eq!(e.pointer_at(at(60.0, 70.0), &Grid), Pointer::Move);
        assert_eq!(e.pointer_at(at(300.0, 200.0), &Grid), Pointer::Arrow);
        e.set_tool(Tool::Text, &Grid);
        assert_eq!(e.pointer_at(at(300.0, 200.0), &Grid), Pointer::Cross);
        click(&mut e, at(200.0, 200.0));
        e.insert("abc");
        assert_eq!(e.pointer_at(at(210.0, 210.0), &Grid), Pointer::Text);
        assert_eq!(e.pointer_at(at(197.0, 210.0), &Grid), Pointer::Move);
    }

    #[test]
    fn text_tool_types_inside_a_shape_instead_of_grabbing_it() {
        let mut e = editor();
        e.set_tool(Tool::Shape, &Grid);
        let mut styles = e.styles();
        styles.fill = Fill::Solid;
        e.styles = styles;
        drag(&mut e, at(10.0, 10.0), at(200.0, 150.0), false);
        e.set_tool(Tool::Text, &Grid);
        click(&mut e, at(50.0, 50.0));
        assert!(e.is_editing());
    }

    // ----- Bentuk -----

    #[test]
    fn drawing_a_shape_uses_current_style_and_selects_it() {
        let mut e = editor();
        e.set_tool(Tool::Shape, &Grid);
        e.restyle(Change::Shape(ShapeKind::Ellipse), &Grid);
        e.restyle(Change::Fill(Fill::Tinted), &Grid);
        drag(&mut e, at(60.0, 40.0), at(10.0, 10.0), false);
        let shape = shape_of(marks(&e)[0]);
        assert_eq!(shape.rect, RectF::new(10.0, 10.0, 50.0, 30.0));
        assert_eq!((shape.kind, shape.fill), (ShapeKind::Ellipse, Fill::Tinted));
        let scene = e.scene(&Grid);
        assert_eq!(scene.handles.len(), 8);
        assert_eq!(scene.frame, Some(shape.rect));
        assert_eq!(
            e.tool(),
            Tool::Shape,
            "alat tetap aktif untuk bentuk berikutnya"
        );
    }

    #[test]
    fn shift_draws_a_square_and_snaps_lines() {
        let mut e = editor();
        e.set_tool(Tool::Shape, &Grid);
        drag(&mut e, at(10.0, 10.0), at(60.0, 30.0), true);
        assert_eq!(
            shape_of(marks(&e)[0]).rect,
            RectF::new(10.0, 10.0, 50.0, 50.0)
        );
        e.set_tool(Tool::Line, &Grid);
        drag(&mut e, at(100.0, 100.0), at(200.0, 104.0), true);
        let Mark::Line(line) = marks(&e)[1] else {
            panic!("harus garis")
        };
        assert!((line.to.y - 100.0).abs() < 1e-3);
    }

    #[test]
    fn click_without_drag_creates_no_shape_line_or_blur() {
        let mut e = editor();
        for tool in [Tool::Shape, Tool::Line, Tool::Pixelate] {
            e.set_tool(tool, &Grid);
            drag(&mut e, at(50.0, 50.0), at(52.0, 51.0), false);
        }
        assert_eq!(marks(&e), NONE);
        assert!(!e.can_undo());
    }

    #[test]
    fn drawing_is_kept_inside_the_image() {
        let mut e = editor();
        e.set_tool(Tool::Shape, &Grid);
        drag(&mut e, at(-50.0, -50.0), at(900.0, 900.0), false);
        assert_eq!(
            shape_of(marks(&e)[0]).rect,
            RectF::new(0.0, 0.0, 400.0, 300.0)
        );
    }

    #[test]
    fn corner_handle_resizes_as_one_undo_step() {
        let mut e = editor();
        e.set_tool(Tool::Shape, &Grid);
        drag(&mut e, at(10.0, 10.0), at(60.0, 40.0), false);
        assert_eq!(e.pointer_at(at(60.0, 40.0), &Grid), Pointer::ResizeDiagonal);
        drag(&mut e, at(61.0, 41.0), at(100.0, 80.0), false);
        assert_eq!(marks(&e).len(), 1, "pegangan tidak membuat bentuk baru");
        assert_eq!(
            shape_of(marks(&e)[0]).rect,
            RectF::new(10.0, 10.0, 90.0, 70.0)
        );
        e.undo();
        assert_eq!(
            shape_of(marks(&e)[0]).rect,
            RectF::new(10.0, 10.0, 50.0, 30.0)
        );
    }

    #[test]
    fn dragging_an_edge_past_the_other_flips_the_shape() {
        let mut e = editor();
        e.set_tool(Tool::Pixelate, &Grid);
        drag(&mut e, at(100.0, 100.0), at(200.0, 150.0), false);
        e.set_tool(Tool::Select, &Grid);
        click(&mut e, at(150.0, 125.0));
        drag(&mut e, at(200.0, 125.0), at(50.0, 125.0), false);
        let Mark::Pixelate(pixelate) = marks(&e)[0] else {
            panic!("harus sensor")
        };
        assert_eq!(pixelate.rect, RectF::new(50.0, 100.0, 50.0, 50.0));
    }

    #[test]
    fn shape_tool_moves_the_selected_shape_but_draws_elsewhere() {
        let mut e = editor();
        e.set_tool(Tool::Shape, &Grid);
        e.restyle(Change::Fill(Fill::Solid), &Grid);
        drag(&mut e, at(10.0, 10.0), at(60.0, 40.0), false);
        drag(&mut e, at(30.0, 25.0), at(130.0, 25.0), false);
        assert_eq!(marks(&e).len(), 1);
        assert_eq!(shape_of(marks(&e)[0]).rect.x, 110.0);
        e.escape(&Grid);
        drag(&mut e, at(120.0, 20.0), at(170.0, 60.0), false);
        assert_eq!(
            marks(&e).len(),
            2,
            "bentuk yang tidak dipilih tidak menghalangi"
        );
    }

    #[test]
    fn restyling_selected_shape_changes_it_and_the_default() {
        let mut e = editor();
        e.set_tool(Tool::Shape, &Grid);
        drag(&mut e, at(10.0, 10.0), at(60.0, 40.0), false);
        e.restyle(Change::Width(Thickness::ExtraThick), &Grid);
        e.restyle(Change::Dashed(true), &Grid);
        e.restyle(Change::Shape(ShapeKind::Star), &Grid);
        let shape = shape_of(marks(&e)[0]);
        assert_eq!(
            (shape.width, shape.dashed, shape.kind),
            (Thickness::ExtraThick, true, ShapeKind::Star)
        );
        assert_eq!(e.styles().width, Thickness::ExtraThick);
        let panel = e.panel().unwrap();
        assert_eq!(
            (panel.family, panel.shape),
            (Family::Shape, ShapeKind::Star)
        );
        // Gaya yang tidak berlaku untuk bentuk tidak mengubah apa pun.
        let before = marks(&e)[0].clone();
        e.restyle(Change::Heads(Heads::Both), &Grid);
        assert_eq!(*marks(&e)[0], before);
    }

    // ----- Pena, stabilo, garis -----

    #[test]
    fn pen_strokes_skip_tiny_moves_and_stay_unselected() {
        let mut e = editor();
        e.set_tool(Tool::Pen, &Grid);
        e.pointer_pressed(at(10.0, 10.0), ONE, &Grid);
        for i in 1_u8..=20 {
            e.pointer_dragged(at(10.0 + f32::from(i) * 0.5, 10.0), false, &Grid);
        }
        e.pointer_dragged(at(40.0, 10.0), false, &Grid);
        e.pointer_released(at(40.0, 10.0), &Grid);
        let Mark::Stroke(stroke) = marks(&e)[0] else {
            panic!("harus coretan")
        };
        assert!(stroke.points.len() < 12, "{}", stroke.points.len());
        assert_eq!(*stroke.points.last().unwrap(), at(40.0, 10.0));
        assert!(e.scene(&Grid).frame.is_none());
        // Pena berikutnya tetap menggambar di atas coretan yang ada.
        drag(&mut e, at(20.0, 10.0), at(20.0, 60.0), false);
        assert_eq!(marks(&e).len(), 2);
    }

    #[test]
    fn single_click_with_pen_leaves_a_dot() {
        let mut e = editor();
        e.set_tool(Tool::Pen, &Grid);
        click(&mut e, at(30.0, 30.0));
        assert_eq!(marks(&e).len(), 1);
    }

    #[test]
    fn highlighter_has_its_own_color_and_width() {
        let mut e = editor();
        e.set_tool(Tool::Highlighter, &Grid);
        e.restyle(Change::Color(Swatch::Green.rgb()), &Grid);
        e.restyle(Change::Width(Thickness::ExtraThick), &Grid);
        drag(&mut e, at(10.0, 10.0), at(100.0, 10.0), false);
        e.set_tool(Tool::Pen, &Grid);
        let panel = e.panel().unwrap();
        assert_eq!(panel.color, Swatch::Red.rgb());
        assert_eq!(panel.width, Thickness::Medium);
        let Mark::Stroke(stroke) = marks(&e)[0] else {
            panic!("harus coretan")
        };
        assert!(stroke.marker);
        assert_eq!(stroke.color, Swatch::Green.rgb());
    }

    #[test]
    fn line_endpoints_can_be_moved_with_their_handles() {
        let mut e = editor();
        e.set_tool(Tool::Line, &Grid);
        drag(&mut e, at(10.0, 10.0), at(100.0, 10.0), false);
        assert_eq!(
            e.scene(&Grid).handles,
            vec![at(10.0, 10.0), at(100.0, 10.0)]
        );
        drag(&mut e, at(100.0, 10.0), at(100.0, 90.0), false);
        let Mark::Line(line) = marks(&e)[0] else {
            panic!("harus garis")
        };
        assert_eq!((line.from, line.to), (at(10.0, 10.0), at(100.0, 90.0)));
        assert_eq!(line.heads, Heads::End);
    }

    // ----- Nomor, sensor, penghapus -----

    #[test]
    fn steps_count_up_and_follow_the_pointer_until_released() {
        let mut e = editor();
        e.set_tool(Tool::Step, &Grid);
        click(&mut e, at(50.0, 50.0));
        e.pointer_pressed(at(150.0, 50.0), ONE, &Grid);
        e.pointer_dragged(at(160.0, 70.0), false, &Grid);
        assert_eq!(marks(&e).len(), 1, "belum masuk dokumen sebelum dilepas");
        e.pointer_released(at(160.0, 70.0), &Grid);
        let numbers: Vec<(u32, PointF)> = marks(&e)
            .into_iter()
            .map(|m| match m {
                Mark::Step(step) => (step.number, step.center),
                other => panic!("bukan nomor: {other:?}"),
            })
            .collect();
        assert_eq!(numbers, [(1, at(50.0, 50.0)), (2, at(160.0, 70.0))]);
        // Nomor yang sudah ada bisa dipindah tanpa membuat nomor baru.
        drag(&mut e, at(50.0, 50.0), at(80.0, 80.0), false);
        assert_eq!(marks(&e).len(), 2);
    }

    #[test]
    fn pixelate_area_has_no_color_options() {
        let mut e = editor();
        e.set_tool(Tool::Pixelate, &Grid);
        drag(&mut e, at(10.0, 10.0), at(100.0, 60.0), false);
        assert!(matches!(marks(&e)[0], Mark::Pixelate(_)));
        assert_eq!(e.panel().map(|p| p.family), Some(Family::Pixelate));
        assert_eq!(marks(&e)[0].color(), None);
    }

    #[test]
    fn eraser_removes_everything_it_touches_in_one_step() {
        let mut e = editor();
        e.set_tool(Tool::Pen, &Grid);
        drag(&mut e, at(50.0, 0.0), at(50.0, 300.0), false);
        drag(&mut e, at(150.0, 0.0), at(150.0, 300.0), false);
        drag(&mut e, at(350.0, 0.0), at(350.0, 300.0), false);
        e.set_tool(Tool::Eraser, &Grid);
        e.pointer_pressed(at(10.0, 100.0), ONE, &Grid);
        e.pointer_dragged(at(50.0, 100.0), false, &Grid);
        e.pointer_dragged(at(150.0, 100.0), false, &Grid);
        let faded = e.scene(&Grid).marks.iter().filter(|m| m.faded).count();
        assert_eq!(faded, 2);
        e.pointer_released(at(150.0, 100.0), &Grid);
        assert_eq!(marks(&e).len(), 1);
        e.undo();
        assert_eq!(marks(&e).len(), 3);
    }

    #[test]
    fn escape_cancels_a_drawing_in_progress() {
        let mut e = editor();
        e.set_tool(Tool::Shape, &Grid);
        e.pointer_pressed(at(10.0, 10.0), ONE, &Grid);
        e.pointer_dragged(at(90.0, 90.0), false, &Grid);
        assert_eq!(e.scene(&Grid).marks.len(), 1);
        assert!(e.escape(&Grid));
        e.pointer_released(at(90.0, 90.0), &Grid);
        assert_eq!(marks(&e), NONE);
        assert_eq!(e.tool(), Tool::Shape);
    }

    #[test]
    fn moving_any_kind_shows_live_then_commits_once() {
        let mut e = editor();
        e.set_tool(Tool::Pen, &Grid);
        drag(&mut e, at(10.0, 10.0), at(60.0, 10.0), false);
        e.set_tool(Tool::Select, &Grid);
        e.pointer_pressed(at(30.0, 10.0), ONE, &Grid);
        e.pointer_dragged(at(30.0, 50.0), false, &Grid);
        assert_eq!(e.scene(&Grid).marks[0].offset, at(0.0, 40.0));
        e.pointer_released(at(30.0, 50.0), &Grid);
        let Mark::Stroke(stroke) = marks(&e)[0] else {
            panic!("harus coretan")
        };
        assert_eq!(stroke.points[0], at(10.0, 50.0));
        e.undo();
        e.undo();
        assert_eq!(marks(&e), NONE);
    }

    #[test]
    fn panel_follows_selection_then_tool() {
        let mut e = editor();
        assert_eq!(e.panel(), None);
        e.set_tool(Tool::Line, &Grid);
        assert_eq!(e.panel().map(|p| p.family), Some(Family::Line));
        e.set_tool(Tool::Step, &Grid);
        assert_eq!(e.panel().map(|p| p.size), Some(FontSize::nearest(24)));
        e.set_tool(Tool::Eraser, &Grid);
        assert_eq!(e.panel(), None);
    }

    #[test]
    fn cancelled_pointer_never_leaves_half_made_marks() {
        let mut e = editor();
        e.set_tool(Tool::Pen, &Grid);
        e.pointer_pressed(at(10.0, 10.0), ONE, &Grid);
        e.pointer_dragged(at(60.0, 60.0), false, &Grid);
        e.pointer_cancelled();
        e.pointer_released(at(60.0, 60.0), &Grid);
        assert_eq!(marks(&e), NONE);
        assert_eq!(e.scene(&Grid).marks, []);
    }
}
