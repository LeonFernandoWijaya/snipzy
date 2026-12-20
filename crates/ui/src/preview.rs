//! Area preview: gambar, anotasi di atasnya, dan interaksi untuk mengeditnya.

use std::sync::Arc;

use snipzy_core::bitmap::Bitmap;
use snipzy_core::document::Document;
use snipzy_core::editor::{Editor, Pointer, Press, Tool, Vertical};
use snipzy_core::geometry::{Point, PointF, Rect, RectF, SizeF, round, to_f32};
use snipzy_core::style::{Rgb, Styles};
use snipzy_core::text_buffer::{Motion, Selection};
use snipzy_core::viewport::Viewport;
use snipzy_win32::Result;
use snipzy_win32::canvas::{Canvas, Color, Painter};
use snipzy_win32::surface::Surface;
use snipzy_win32::text::{Align, Font, TextEngine, Weight};
use snipzy_win32::window::{Cursor, Key, KeyPress, Modifiers, Window};

use crate::icons;
use crate::render::{self, Tiles};
use crate::strings::Strings;
use crate::theme::{Metrics, Theme, size};
use crate::toast::snap;

/// Kepekatan anotasi yang akan dihapus penghapus.
const ERASING_OPACITY: f32 = 0.3;

/// Dokumen yang sedang tampil.
#[derive(Debug)]
pub struct Preview {
    pub editor: Editor,
    viewport: Viewport,
    /// Gambar yang sudah diperkecil sesuai layar, `None` jika tampil ukuran asli.
    scaled: Option<Bitmap>,
    tiles: Tiles,
}

impl Preview {
    pub fn new(image: Bitmap, tool: Tool, styles: Styles, area: Rect, m: Metrics) -> Self {
        let image = Arc::new(image);
        let viewport = Viewport::fit(image.size(), area);
        let mut preview = Self {
            editor: Editor::new(Document::new(image), tool, styles),
            viewport,
            scaled: None,
            tiles: Tiles::default(),
        };
        preview.resize(area, m);
        preview
    }

    /// Menyesuaikan dengan ukuran view yang baru.
    pub fn resize(&mut self, area: Rect, m: Metrics) {
        let image = self.editor.document().image();
        let previous = self.viewport.frame().size();
        self.viewport = Viewport::fit(image.size(), area);
        let shown = self.viewport.frame().size();
        if shown == image.size() {
            self.scaled = None;
        } else if self.scaled.is_none() || shown != previous {
            self.scaled = Some(image.downscale(shown));
        }
        self.editor
            .set_handle(m.px(size::HANDLE) / self.viewport.scale());
    }

    // ----- Mouse -----

    pub fn pressed(&mut self, at: Point, clicks: u8, modifiers: Modifiers, engine: &TextEngine) {
        let press = Press {
            clicks,
            shift: modifiers.shift,
        };
        self.editor
            .pointer_pressed(self.viewport.to_image(at), press, engine);
    }

    pub fn dragged(&mut self, at: Point, shift: bool, engine: &TextEngine) {
        self.editor
            .pointer_dragged(self.viewport.to_image(at), shift, engine);
    }

    pub fn released(&mut self, at: Point, engine: &TextEngine) {
        self.editor
            .pointer_released(self.viewport.to_image(at), engine);
    }

    pub fn cursor(&self, at: Point, engine: &TextEngine) -> Cursor {
        match self.editor.pointer_at(self.viewport.to_image(at), engine) {
            // Di luar gambar tidak ada yang bisa dibuat.
            Pointer::Cross if !self.viewport.frame().contains(at) => Cursor::Arrow,
            Pointer::Arrow => Cursor::Arrow,
            Pointer::Cross => Cursor::Cross,
            Pointer::Text => Cursor::Text,
            Pointer::Move => Cursor::Move,
            Pointer::ResizeHorizontal => Cursor::ResizeHorizontal,
            Pointer::ResizeVertical => Cursor::ResizeVertical,
            Pointer::ResizeDiagonal => Cursor::ResizeDiagonal,
            Pointer::ResizeAntiDiagonal => Cursor::ResizeAntiDiagonal,
        }
    }

    // ----- Keyboard -----

    /// Tombol saat preview fokus. `false` jika tidak dipakai.
    pub fn key<M: Send + 'static>(
        &mut self,
        window: &Window<M>,
        press: KeyPress,
        engine: &TextEngine,
    ) -> bool {
        let Modifiers { shift, ctrl, .. } = press.modifiers;
        if self.editor.is_editing() {
            self.typing_key(window, press, engine)
        } else {
            let step = if shift { 10.0 } else { 1.0 };
            match press.key {
                Key::Escape => self.editor.escape(engine),
                Key::Enter | Key::F2 => self.editor.activate(engine),
                Key::Delete | Key::Backspace => self.editor.delete_selected(),
                Key::Left if !ctrl => self.editor.nudge(-step, 0.0, engine),
                Key::Right if !ctrl => self.editor.nudge(step, 0.0, engine),
                Key::Up => self.editor.nudge(0.0, -step, engine),
                Key::Down => self.editor.nudge(0.0, step, engine),
                _ => false,
            }
        }
    }

    fn typing_key<M: Send + 'static>(
        &mut self,
        window: &Window<M>,
        press: KeyPress,
        engine: &TextEngine,
    ) -> bool {
        let Modifiers { shift, ctrl, alt } = press.modifiers;
        let editor = &mut self.editor;
        let selection = if shift {
            Selection::Extend
        } else {
            Selection::Collapse
        };
        let pick = |plain: Motion, with_ctrl: Motion| if ctrl { with_ctrl } else { plain };
        match press.key {
            Key::Escape => editor.escape(engine),
            Key::Enter if ctrl => editor.escape(engine),
            Key::Enter => editor.insert("\n"),
            Key::Backspace => editor.delete_text(pick(Motion::Left, Motion::WordLeft)),
            Key::Delete => editor.delete_text(pick(Motion::Right, Motion::WordRight)),
            Key::Left => editor.move_caret(pick(Motion::Left, Motion::WordLeft), selection),
            Key::Right => editor.move_caret(pick(Motion::Right, Motion::WordRight), selection),
            Key::Home => editor.move_caret(pick(Motion::LineStart, Motion::Start), selection),
            Key::End => editor.move_caret(pick(Motion::LineEnd, Motion::End), selection),
            Key::Up => editor.move_caret_vertically(Vertical::Up, selection, engine),
            Key::Down => editor.move_caret_vertically(Vertical::Down, selection, engine),
            // Ctrl+Alt adalah AltGr di banyak keyboard, jadi bukan pintasan.
            Key::Letter('A') if ctrl && !alt => editor.select_all_text(),
            Key::Letter('V') if ctrl && !alt => {
                if let Some(text) = window.clipboard_text() {
                    editor.insert(&text);
                }
                true
            }
            Key::Letter(letter @ ('C' | 'X')) if ctrl && !alt => {
                let Some(text) = editor.selected_text() else {
                    return letter == 'X';
                };
                if let Err(error) = window.set_clipboard_text(text) {
                    tracing::warn!(
                        error = &error as &dyn std::error::Error,
                        "teks gagal disalin"
                    );
                } else if letter == 'X' {
                    editor.delete_text(Motion::Left);
                }
                true
            }
            _ => false,
        }
    }

    /// Posisi kursor ketik di layar, untuk menempatkan jendela IME.
    pub fn caret_position(&self, engine: &TextEngine) -> Option<Point> {
        let caret = self.viewport.rect_to_view(self.editor.scene(engine).caret?);
        Some(Point::new(round(caret.x), round(caret.y)))
    }

    // ----- Gambar -----

    /// Menggambar seluruh view ke `surface`.
    pub fn paint(
        &self,
        surface: &mut Surface,
        painter: &Painter,
        engine: &TextEngine,
        theme: &Theme,
        m: Metrics,
        caret_visible: bool,
    ) -> Result<()> {
        let frame = self.viewport.frame();
        let radius = m.px(size::RADIUS_FRAME);
        let document = self.editor.document();
        let image = self.scaled.as_ref().unwrap_or_else(|| document.image());
        let scene = self.editor.scene(engine);
        let prepared = scene
            .marks
            .iter()
            .map(|shown| render::prepare(engine, document, &shown.mark, &self.tiles))
            .collect::<Result<Vec<_>>>()?;
        self.tiles.sweep();
        let scale = self.viewport.scale();
        painter.draw(surface, Point::default(), |canvas| {
            canvas.clear(theme.base);
            canvas.shadow(frame.to_f32(), radius, m.px(14.0), theme.shadow);
            canvas.image(image, Point::new(frame.left, frame.top));
            canvas.clipped(frame.to_f32(), |canvas| {
                for rect in &scene.highlights {
                    let rect = self.viewport.rect_to_view(*rect);
                    canvas.fill_rect(rect, theme.accent.faded(0.4));
                }
                for (shown, prepared) in scene.marks.iter().zip(&prepared) {
                    let origin = self.viewport.to_view(shown.offset);
                    let opacity = if shown.faded { ERASING_OPACITY } else { 1.0 };
                    canvas.scaled(origin, scale, |canvas| {
                        render::draw_mark(canvas, &shown.mark, prepared, opacity);
                    });
                }
                if let Some(caret) = scene.caret.filter(|_| caret_visible) {
                    self.paint_caret(canvas, caret, theme, m);
                }
            });
            if let Some(rect) = scene.frame {
                self.paint_selection(canvas, rect, theme, m);
            }
            for handle in &scene.handles {
                paint_handle(canvas, self.viewport.to_view(*handle), theme, m);
            }
        })
    }

    /// Kursor berwarna aksen dengan tepi putih agar terlihat di atas gambar apa pun.
    fn paint_caret(&self, canvas: &Canvas<'_>, caret: RectF, theme: &Theme, m: Metrics) {
        let mut rect = self.viewport.rect_to_view(caret);
        rect.x = to_f32(round(rect.x));
        rect.width = m.px(2.0);
        canvas.fill_rect(rect.inflate(m.px(0.75)), HALO);
        canvas.fill_rect(rect, theme.accent);
    }

    fn paint_selection(&self, canvas: &Canvas<'_>, rect: RectF, theme: &Theme, m: Metrics) {
        let rect = self.viewport.rect_to_view(rect);
        let radius = m.px(6.0);
        canvas.stroke_round(rect.inflate(m.px(1.0)), radius, m.px(3.5), HALO.faded(0.8));
        canvas.stroke_round(rect, radius, m.px(1.5), theme.accent);
    }
}

/// Pegangan untuk mengubah ukuran: kotak putih bertepi aksen.
fn paint_handle(canvas: &Canvas<'_>, center: PointF, theme: &Theme, m: Metrics) {
    let side = m.px(size::HANDLE);
    let rect = RectF::new(center.x - side / 2.0, center.y - side / 2.0, side, side);
    let radius = m.px(2.0);
    canvas.fill_round(rect, radius, WHITE);
    canvas.stroke_round(rect, radius, m.px(1.5), theme.accent);
}

const WHITE: Color = Color::opaque(Rgb::hex(0xFF_FF_FF));
const HALO: Color = WHITE.faded(0.85);

/// Tampilan saat belum ada screenshot: kartu kaca dengan petunjuk singkat.
pub fn paint_empty(
    surface: &mut Surface,
    painter: &Painter,
    engine: &TextEngine,
    strings: Strings,
    theme: &Theme,
    m: Metrics,
) -> Result<()> {
    let view = Rect::from_size(surface.size()).to_f32();
    let width = m.font(360.0).min(view.width - m.px(size::MARGIN) * 2.0);
    let inner = width - m.px(48.0);
    let title_font = Font {
        size: m.font(size::FONT_TITLE),
        weight: Weight::SemiBold,
    };
    let body_font = Font {
        size: m.font(size::FONT_BODY),
        weight: Weight::Regular,
    };
    let title = engine.layout(strings.get("empty.title"), title_font, Align::Center, inner)?;
    let body = engine.layout(strings.get("empty.body"), body_font, Align::Center, inner)?;

    let icon = m.font(36.0);
    let (gap, padding) = (m.px(10.0), m.px(24.0));
    let height =
        padding * 2.0 + icon + gap * 1.5 + title.size().height + gap * 0.6 + body.size().height;
    let center = view.center();
    let origin = snap(PointF::new(center.x - width / 2.0, center.y - height / 2.0));
    let card = RectF::at(origin, SizeF::new(width, height));
    painter.draw(surface, Point::default(), |canvas| {
        canvas.clear(theme.base);
        if height > view.height {
            return;
        }
        let radius = m.px(size::RADIUS_PANEL);
        canvas.fill_round(card, radius, theme.panel);
        canvas.stroke_round(card, radius, m.px(1.0), theme.rim);
        let left = card.x + (width - inner) / 2.0;
        let mut y = card.y + padding;
        let icon_center = PointF::new(card.center().x, y + icon / 2.0);
        icons::draw(
            canvas,
            icons::SNIP,
            icon_center,
            icon,
            m.px(1.75),
            theme.text_muted,
        );
        y += icon + gap * 1.5;
        canvas.text(&title, snap(PointF::new(left, y)), theme.text);
        y += title.size().height + gap * 0.6;
        canvas.text(&body, snap(PointF::new(left, y)), theme.text_muted);
    })
}
