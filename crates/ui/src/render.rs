//! Menggambar anotasi. Dipakai preview (diperkecil) dan hasil akhir (skala 1), sehingga
//! keduanya selalu cocok.

use std::cell::{Cell, RefCell};
use std::sync::Arc;

use snipzy_core::bitmap::Bitmap;
use snipzy_core::document::{Annotation, Document};
use snipzy_core::geometry::{Point, PointF, Rect, RectF, round, to_f32};
use snipzy_core::mark::{Line, Mark, Pixelate, Shape, Step, Stroke};
use snipzy_core::path::PathStep;
use snipzy_core::style::Fill;
use snipzy_win32::Result;
use snipzy_win32::canvas::{Canvas, Color, Painter, Pen};
use snipzy_win32::surface::Surface;
use snipzy_win32::text::{Align, Font, TextEngine, TextLayout, Weight};

/// Bagian anotasi yang perlu disiapkan di luar sesi gambar.
#[derive(Debug)]
pub enum Prepared {
    /// Tidak perlu apa-apa.
    Nothing,
    /// Layout teks anotasi.
    Text(TextLayout),
    /// Layout nomor langkah.
    Number(TextLayout),
    /// Kotak-kotak sensor.
    Tiles {
        tiles: Arc<Bitmap>,
        area: Rect,
        block: u32,
    },
}

/// Kotak-kotak sensor yang sudah dihitung, agar menggeser atau menggambar ulang tidak
/// menghitung ulang rata-rata pixel.
#[derive(Debug, Default)]
pub struct Tiles {
    entries: RefCell<Vec<Entry>>,
}

#[derive(Debug)]
struct Entry {
    area: Rect,
    block: u32,
    tiles: Arc<Bitmap>,
    used: Cell<bool>,
}

/// Batas isi cache; lebih dari ini berarti ada yang tidak wajar, jadi dikosongkan saja.
const MAX_TILES: usize = 64;

impl Tiles {
    fn get(&self, image: &Bitmap, area: Rect, block: u32) -> Option<Arc<Bitmap>> {
        let mut entries = self.entries.borrow_mut();
        if let Some(entry) = entries
            .iter()
            .find(|entry| entry.area == area && entry.block == block)
        {
            entry.used.set(true);
            return Some(Arc::clone(&entry.tiles));
        }
        let tiles = Arc::new(image.pixelate(area, block)?);
        if entries.len() >= MAX_TILES {
            entries.clear();
        }
        entries.push(Entry {
            area,
            block,
            tiles: Arc::clone(&tiles),
            used: Cell::new(true),
        });
        Some(tiles)
    }

    /// Membuang yang tidak dipakai sejak pemanggilan sebelumnya.
    pub fn sweep(&self) {
        let mut entries = self.entries.borrow_mut();
        entries.retain(|entry| entry.used.get());
        for entry in entries.iter() {
            entry.used.set(false);
        }
    }
}

/// Area pixel utuh yang disamarkan. Dibulatkan keluar agar tidak ada pixel asli yang
/// setengah tertutup di tepinya.
fn pixel_area(pixelate: &Pixelate, image: &Bitmap) -> Option<Rect> {
    let r = pixelate.rect;
    let area = Rect::new(
        round(r.x.floor()),
        round(r.y.floor()),
        round(r.right().ceil()),
        round(r.bottom().ceil()),
    );
    area.intersect(Rect::from_size(image.size()))
}

/// Menyiapkan satu anotasi.
pub fn prepare(
    engine: &TextEngine,
    document: &Document,
    mark: &Mark,
    tiles: &Tiles,
) -> Result<Prepared> {
    Ok(match mark {
        Mark::Text(text) => {
            Prepared::Text(engine.annotation(document.block(&text.text, text.size))?)
        }
        Mark::Step(step) => {
            let font = Font {
                size: number_size(step),
                weight: Weight::SemiBold,
            };
            let width = step.radius() * 4.0;
            let number = step.number.to_string();
            Prepared::Number(engine.layout(&number, font, Align::Center, width)?)
        }
        Mark::Pixelate(pixelate) => {
            let image = document.image();
            let block = pixelate.block();
            pixel_area(pixelate, image)
                .and_then(|area| {
                    let tiles = tiles.get(image, area, block)?;
                    Some(Prepared::Tiles { tiles, area, block })
                })
                .unwrap_or(Prepared::Nothing)
        }
        Mark::Shape(_) | Mark::Line(_) | Mark::Stroke(_) => Prepared::Nothing,
    })
}

/// Ukuran angka di dalam lingkaran: makin banyak digit, makin kecil.
fn number_size(step: &Step) -> f32 {
    let factor = match step.number {
        0..=9 => 1.1,
        10..=99 => 0.9,
        _ => 0.7,
    };
    step.radius() * factor
}

/// Menggambar satu anotasi dalam koordinat gambar. `opacity` di bawah 1 untuk anotasi
/// yang akan dihapus.
pub fn draw_mark(canvas: &Canvas<'_>, mark: &Mark, prepared: &Prepared, opacity: f32) {
    match (mark, prepared) {
        (Mark::Text(text), Prepared::Text(layout)) => {
            canvas.text(layout, text.origin, Color::new(text.color, opacity));
        }
        (Mark::Shape(shape), _) => draw_shape(canvas, shape, opacity),
        (Mark::Line(line), _) => draw_line(canvas, line, opacity),
        (Mark::Stroke(stroke), _) => draw_stroke(canvas, stroke, opacity),
        (Mark::Step(step), Prepared::Number(layout)) => draw_step(canvas, step, layout, opacity),
        (Mark::Pixelate(_), Prepared::Tiles { tiles, area, block }) => {
            let columns = to_f32(i32::try_from(tiles.size().width).unwrap_or(0));
            let rows = to_f32(i32::try_from(tiles.size().height).unwrap_or(0));
            let side = to_f32(i32::try_from(*block).unwrap_or(1));
            let left = to_f32(area.left);
            let top = to_f32(area.top);
            // Kotak terakhir boleh lebih kecil; potongannya menjaga tepi area tetap tegas.
            let grid = RectF::new(left, top, columns * side, rows * side);
            canvas.clipped(area.to_f32(), |canvas| {
                canvas.image_blocks(tiles, grid, opacity);
            });
        }
        _ => {}
    }
}

fn draw_shape(canvas: &Canvas<'_>, shape: &Shape, opacity: f32) {
    let fill = match shape.fill {
        Fill::Outline => None,
        fill => Some(Color::new(shape.color, fill.alpha() * opacity)),
    };
    let pen = Pen {
        width: shape.width.px(),
        color: Color::new(shape.color, opacity),
        dashed: shape.dashed,
    };
    canvas.path(&shape.path(), fill, Some(pen));
}

fn draw_line(canvas: &Canvas<'_>, line: &Line, opacity: f32) {
    let color = Color::new(line.color, opacity);
    let (from, to) = line.shaft();
    let pen = Pen {
        width: line.width.px(),
        color,
        dashed: line.dashed,
    };
    let shaft = [PathStep::move_to(from), PathStep::line_to(to)];
    canvas.path(&shaft, None, Some(pen));
    let soft = Pen {
        width: 1.0,
        color,
        dashed: false,
    };
    for [tip, left, right] in line.heads() {
        let head = [
            PathStep::move_to(tip),
            PathStep::line_to(left),
            PathStep::line_to(right),
            PathStep::Close,
        ];
        canvas.path(&head, Some(color), Some(soft));
    }
}

fn draw_stroke(canvas: &Canvas<'_>, stroke: &Stroke, opacity: f32) {
    let pen = Pen {
        width: stroke.px(),
        color: Color::new(stroke.color, stroke.alpha() * opacity),
        dashed: false,
    };
    canvas.path(&stroke.path(), None, Some(pen));
}

fn draw_step(canvas: &Canvas<'_>, step: &Step, number: &TextLayout, opacity: f32) {
    let radius = step.radius();
    let ink = step.color.readable_text();
    canvas.fill_circle(step.center, radius, Color::new(step.color, opacity));
    // Cincin tipis agar lingkaran tetap terlihat di atas latar yang warnanya sama.
    let ring = (radius * 0.08).max(1.0);
    canvas.stroke_circle(
        step.center,
        radius - ring / 2.0,
        ring,
        Color::new(ink, 0.9 * opacity),
    );
    let width = radius * 4.0;
    let origin = PointF::new(
        step.center.x - width / 2.0,
        step.center.y - number.size().height / 2.0,
    );
    canvas.text(number, origin, Color::new(ink, opacity));
}

/// Gambar akhir beresolusi penuh. Aman dijalankan di thread mana pun.
pub fn flatten(
    image: &Arc<Bitmap>,
    annotations: &[Arc<Annotation>],
    font_family: &str,
) -> Result<Arc<Bitmap>> {
    if annotations.is_empty() {
        return Ok(Arc::clone(image));
    }
    let engine = TextEngine::new(font_family)?;
    let document = Document::new(Arc::clone(image));
    let tiles = Tiles::default();
    let prepared = annotations
        .iter()
        .map(|a| prepare(&engine, &document, &a.mark, &tiles))
        .collect::<Result<Vec<_>>>()?;

    let mut surface = Surface::new(image.size())?;
    surface.draw_bitmap(image, Point::default());
    Painter::new()?.draw_over(&mut surface, Point::default(), |canvas| {
        for (annotation, prepared) in annotations.iter().zip(&prepared) {
            draw_mark(canvas, &annotation.mark, prepared, 1.0);
        }
    })?;
    surface.make_opaque();
    let whole = surface.crop(Rect::from_size(image.size()));
    Ok(whole.map_or_else(|| Arc::clone(image), Arc::new))
}

#[cfg(test)]
mod tests {
    use super::*;
    use snipzy_core::geometry::Size;
    use snipzy_core::mark::Text;
    use snipzy_core::style::{FontSize, Rgb, ShapeKind, Thickness};

    fn white(size: Size) -> Arc<Bitmap> {
        let len = size.width as usize * size.height as usize * 4;
        Arc::new(Bitmap::new(size, vec![255; len]).unwrap())
    }

    fn with(image: &Arc<Bitmap>, marks: Vec<Mark>) -> Arc<Bitmap> {
        let mut document = Document::new(Arc::clone(image));
        for mark in marks {
            document.add(mark);
        }
        let family = snipzy_win32::system::ui_font();
        flatten(image, document.annotations(), &family).unwrap()
    }

    fn count(image: &Bitmap, area: Rect, test: impl Fn(&[u8; 4]) -> bool) -> usize {
        let part = image.crop(area).unwrap();
        part.as_bytes()
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|p| test(p))
            .count()
    }

    #[test]
    fn text_is_drawn_inside_its_box_and_nowhere_else() {
        let image = white(Size::new(300, 120));
        let result = with(
            &image,
            vec![Mark::Text(Text {
                origin: PointF::new(100.0, 40.0),
                text: "HH".into(),
                color: Rgb::hex(0),
                size: FontSize::nearest(40),
            })],
        );
        let dark = |p: &[u8; 4]| p[0] < 100;
        assert!(count(&result, Rect::new(100, 40, 200, 110), dark) > 100);
        assert_eq!(count(&result, Rect::new(0, 0, 98, 120), dark), 0);
        assert!(
            result
                .as_bytes()
                .as_chunks::<4>()
                .0
                .iter()
                .all(|p| p[3] == 255)
        );
    }

    #[test]
    fn outline_shape_leaves_its_middle_untouched_and_solid_fills_it() {
        let image = white(Size::new(200, 200));
        let shape = |fill| Shape {
            kind: ShapeKind::Rectangle,
            rect: RectF::new(20.0, 20.0, 160.0, 160.0),
            color: Rgb::hex(0x00_00_FF),
            width: Thickness::Thick,
            fill,
            dashed: false,
        };
        // BGRA: biru murni berarti byte pertama 255 dan byte ketiga 0.
        let blue = |p: &[u8; 4]| p[0] > 200 && p[2] < 60;
        let middle = Rect::new(80, 80, 120, 120);
        let edge = Rect::new(20, 90, 26, 110);

        let outline = with(&image, vec![Mark::Shape(shape(Fill::Outline))]);
        assert_eq!(count(&outline, middle, blue), 0);
        assert!(count(&outline, edge, blue) > 60);

        let solid = with(&image, vec![Mark::Shape(shape(Fill::Solid))]);
        assert_eq!(count(&solid, middle, blue), 40 * 40);
        assert_eq!(count(&solid, Rect::new(0, 0, 18, 200), blue), 0);
    }

    #[test]
    fn dashed_line_has_gaps_and_a_solid_line_does_not() {
        let image = white(Size::new(300, 40));
        let line = |dashed| Line {
            from: PointF::new(10.0, 20.0),
            to: PointF::new(290.0, 20.0),
            color: Rgb::hex(0),
            width: Thickness::Medium,
            heads: snipzy_core::style::Heads::None,
            dashed,
        };
        let row = Rect::new(20, 20, 280, 21);
        let dark = |p: &[u8; 4]| p[0] < 128;
        let solid = with(&image, vec![Mark::Line(line(false))]);
        assert_eq!(count(&solid, row, dark), 260);
        let dashed = with(&image, vec![Mark::Line(line(true))]);
        let shown = count(&dashed, row, dark);
        assert!(shown > 60 && shown < 220, "{shown}");
    }

    #[test]
    fn pixelate_hides_the_pattern_and_leaves_the_outside_exact() {
        // Kotak-kotak hitam putih selebar 1 pixel: setelah disamarkan, rata-ratanya abu-abu.
        let size = Size::new(96, 96);
        let mut data = Vec::with_capacity(96 * 96 * 4);
        for y in 0..96 {
            for x in 0..96 {
                let v = if (x + y) % 2 == 0 { 0 } else { 255 };
                data.extend([v, v, v, 255]);
            }
        }
        let image = Arc::new(Bitmap::new(size, data).unwrap());
        let mark = Mark::Pixelate(Pixelate {
            rect: RectF::new(16.0, 16.0, 64.0, 64.0),
        });
        let result = with(&image, vec![mark]);
        let gray = |p: &[u8; 4]| (110..=145).contains(&p[0]);
        assert_eq!(count(&result, Rect::new(16, 16, 80, 80), gray), 64 * 64);
        // Tidak ada pixel asli yang bocor atau berubah di luar area.
        for area in [
            Rect::new(0, 0, 96, 16),
            Rect::new(0, 80, 96, 96),
            Rect::new(0, 16, 16, 80),
            Rect::new(80, 16, 96, 80),
        ] {
            assert_eq!(
                result.crop(area).unwrap().as_bytes(),
                image.crop(area).unwrap().as_bytes()
            );
        }
    }

    #[test]
    fn step_number_uses_a_readable_color_inside_the_circle() {
        let image = white(Size::new(120, 120));
        let step = Mark::Step(Step {
            center: PointF::new(60.0, 60.0),
            number: 1,
            color: Rgb::hex(0x11_11_11),
            size: FontSize::nearest(40),
        });
        let result = with(&image, vec![step]);
        let light = |p: &[u8; 4]| p[0] > 200;
        let dark = |p: &[u8; 4]| p[0] < 60;
        // Angka putih di tengah, lingkaran gelap di sekitarnya.
        assert!(count(&result, Rect::new(50, 45, 70, 75), light) > 20);
        assert!(count(&result, Rect::new(33, 55, 43, 65), dark) > 80);
    }

    #[test]
    fn image_without_annotations_is_not_copied() {
        let image = white(Size::new(1, 1));
        assert!(Arc::ptr_eq(
            &flatten(&image, &[], "Segoe UI").unwrap(),
            &image
        ));
    }

    #[test]
    fn tiles_are_reused_and_dropped_once_unused() {
        let image = white(Size::new(64, 64));
        let tiles = Tiles::default();
        let area = Rect::new(0, 0, 32, 32);
        let first = tiles.get(&image, area, 12).unwrap();
        let again = tiles.get(&image, area, 12).unwrap();
        assert!(Arc::ptr_eq(&first, &again));
        tiles.sweep();
        tiles.sweep();
        let fresh = tiles.get(&image, area, 12).unwrap();
        assert!(!Arc::ptr_eq(&first, &fresh));
    }
}
