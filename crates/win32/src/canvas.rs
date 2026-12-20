//! Menggambar bentuk, ikon, dan teks ke [`Surface`] dengan Direct2D.

use std::cell::RefCell;

use snipzy_core::bitmap::Bitmap;
use snipzy_core::geometry::{Point, PointF, Rect, RectF, Size, to_f32};
use snipzy_core::style::Rgb;
use windows::Win32::Foundation::E_INVALIDARG;
use windows::Win32::Graphics::Direct2D::Common::{
    D2D_RECT_F, D2D_SIZE_U, D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_BEZIER_SEGMENT, D2D1_COLOR_F,
    D2D1_FIGURE_BEGIN_FILLED, D2D1_FIGURE_BEGIN_HOLLOW, D2D1_FIGURE_END_CLOSED,
    D2D1_FIGURE_END_OPEN, D2D1_PIXEL_FORMAT,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, D2D1_BITMAP_INTERPOLATION_MODE_NEAREST_NEIGHBOR,
    D2D1_BITMAP_PROPERTIES, D2D1_CAP_STYLE_ROUND, D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT,
    D2D1_ELLIPSE, D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_LINE_JOIN_ROUND,
    D2D1_RENDER_TARGET_PROPERTIES, D2D1_RENDER_TARGET_TYPE_SOFTWARE, D2D1_ROUNDED_RECT,
    D2D1_STROKE_STYLE_PROPERTIES, D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE, D2D1CreateFactory,
    ID2D1Bitmap, ID2D1DCRenderTarget, ID2D1Factory, ID2D1SolidColorBrush, ID2D1StrokeStyle,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows_numerics::{Matrix3x2, Vector2};

use crate::error::Context;
use crate::gdi::MemoryDc;
use crate::surface::Surface;
use crate::text::TextLayout;
use crate::{Result, from_rect};

/// Warna dengan transparansi.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Color {
    /// Warna dasar.
    pub rgb: Rgb,
    /// 0 transparan, 1 opaque.
    pub alpha: f32,
}

impl Color {
    /// Transparan penuh.
    pub const TRANSPARENT: Self = Self::new(Rgb::hex(0), 0.0);

    /// Warna dengan transparansi tertentu.
    #[must_use]
    pub const fn new(rgb: Rgb, alpha: f32) -> Self {
        Self { rgb, alpha }
    }

    /// Warna opaque.
    #[must_use]
    pub const fn opaque(rgb: Rgb) -> Self {
        Self::new(rgb, 1.0)
    }

    /// Warna yang sama dengan transparansi dikalikan `factor`.
    #[must_use]
    pub const fn faded(self, factor: f32) -> Self {
        Self::new(self.rgb, self.alpha * factor)
    }
}

use snipzy_core::path;
pub use snipzy_core::path::PathStep;

/// Garis untuk [`Canvas::path`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pen {
    /// Tebal dalam koordinat gambar.
    pub width: f32,
    /// Warna.
    pub color: Color,
    /// Putus-putus.
    pub dashed: bool,
}

/// Penggambar Direct2D. Satu instance per thread.
#[derive(Debug)]
pub struct Painter {
    factory: ID2D1Factory,
    round: ID2D1StrokeStyle,
    target: RefCell<Option<ID2D1DCRenderTarget>>,
}

impl Painter {
    /// Menyiapkan Direct2D.
    pub fn new() -> Result<Self> {
        // SAFETY: tidak ada prasyarat; `Painter` tidak `Send`, sesuai factory single-threaded.
        let factory: ID2D1Factory =
            unsafe { D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None) }
                .doing("menyiapkan Direct2D")?;
        let style = D2D1_STROKE_STYLE_PROPERTIES {
            startCap: D2D1_CAP_STYLE_ROUND,
            endCap: D2D1_CAP_STYLE_ROUND,
            dashCap: D2D1_CAP_STYLE_ROUND,
            lineJoin: D2D1_LINE_JOIN_ROUND,
            miterLimit: 1.0,
            ..Default::default()
        };
        // SAFETY: `style` valid selama panggilan.
        let round = unsafe { factory.CreateStrokeStyle(&raw const style, None) }
            .doing("menyiapkan gaya garis")?;
        Ok(Self {
            factory,
            round,
            target: RefCell::new(None),
        })
    }

    /// Menggambar ke `surface`, dimulai dari kosong (transparan). `origin` adalah koordinat
    /// view yang jatuh di pojok kiri atas surface, sehingga pemanggil selalu memakai
    /// koordinat view.
    pub fn draw(
        &self,
        surface: &mut Surface,
        origin: Point,
        paint: impl FnOnce(&Canvas<'_>),
    ) -> Result<()> {
        self.session(surface, origin, |canvas| {
            canvas.clear(Color::TRANSPARENT);
            paint(canvas);
        })
    }

    /// Seperti [`Painter::draw`], tetapi di atas isi `surface` yang sudah ada.
    pub fn draw_over(
        &self,
        surface: &mut Surface,
        origin: Point,
        paint: impl FnOnce(&Canvas<'_>),
    ) -> Result<()> {
        // Direct2D tidak menjamin isi DC ikut terbawa ke sesi gambar, jadi dimuat sendiri.
        let size = surface.size();
        let below = surface.pixels().to_vec();
        self.session(surface, origin, |canvas| {
            canvas.clear(Color::TRANSPARENT);
            canvas.pixels(&below, size, origin);
            paint(canvas);
        })
    }

    /// Melepas render target. Dibuat lagi otomatis saat dipakai berikutnya; berguna
    /// selama aplikasi lama menunggu di tray.
    pub fn release(&self) {
        self.target.take();
    }

    fn session(
        &self,
        surface: &mut Surface,
        origin: Point,
        paint: impl FnOnce(&Canvas<'_>),
    ) -> Result<()> {
        let target = self.target()?;
        let dc = MemoryDc::new(surface.raw())?;
        let area = from_rect(Rect::from_size(surface.size()));
        // SAFETY: `dc` hidup sampai setelah EndDraw, dan BeginDraw/EndDraw selalu berpasangan.
        let result = unsafe {
            target
                .BindDC(dc.raw(), &raw const area)
                .doing("menyiapkan area gambar")?;
            target.BeginDraw();
            target.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            let base = Matrix3x2::translation(-to_f32(origin.x), -to_f32(origin.y));
            target.SetTransform(&raw const base);
            paint(&Canvas {
                painter: self,
                target: &target,
                base,
            });
            target.EndDraw(None, None)
        };
        if result.is_err() {
            // Render target yang gagal tidak bisa dipakai lagi; buat baru di frame berikutnya.
            self.target.take();
        }
        result.doing("menggambar")
    }

    fn target(&self) -> Result<ID2D1DCRenderTarget> {
        if let Some(target) = &*self.target.borrow() {
            return Ok(target.clone());
        }
        let properties = D2D1_RENDER_TARGET_PROPERTIES {
            // Tanpa GPU: UI ini hampir selalu diam, sedangkan driver GPU menambah memori
            // dan waktu start yang tidak sebanding.
            r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
            pixelFormat: PIXEL_FORMAT,
            dpiX: 96.0,
            dpiY: 96.0,
            ..Default::default()
        };
        // SAFETY: `properties` valid selama panggilan.
        let target = unsafe { self.factory.CreateDCRenderTarget(&raw const properties) }
            .doing("membuat render target")?;
        self.target.replace(Some(target.clone()));
        Ok(target)
    }
}

const PIXEL_FORMAT: D2D1_PIXEL_FORMAT = D2D1_PIXEL_FORMAT {
    format: DXGI_FORMAT_B8G8R8A8_UNORM,
    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
};

/// Satu sesi menggambar. Hanya ada di dalam [`Painter::draw`].
#[derive(Debug)]
pub struct Canvas<'a> {
    painter: &'a Painter,
    target: &'a ID2D1DCRenderTarget,
    base: Matrix3x2,
}

// Direct2D menunda semua error gambar sampai EndDraw, yang dicek di `Painter::draw`.
// Karena itu fungsi di bawah tidak mengembalikan `Result`.
impl Canvas<'_> {
    /// Mengganti seluruh isi dengan satu warna.
    pub fn clear(&self, color: Color) {
        let color = d2d_color(color);
        // SAFETY: di antara BeginDraw dan EndDraw; `color` hidup selama panggilan.
        unsafe { self.target.Clear(Some(&raw const color)) };
    }

    /// Persegi terisi.
    pub fn fill_rect(&self, rect: RectF, color: Color) {
        let Some(brush) = self.brush(color) else {
            return;
        };
        let rect = d2d_rect(rect);
        // SAFETY: di antara BeginDraw dan EndDraw; `rect` hidup selama panggilan.
        unsafe { self.target.FillRectangle(&raw const rect, &brush) };
    }

    /// Persegi bersudut bulat terisi.
    pub fn fill_round(&self, rect: RectF, radius: f32, color: Color) {
        let Some(brush) = self.brush(color) else {
            return;
        };
        let shape = D2D1_ROUNDED_RECT {
            rect: d2d_rect(rect),
            radiusX: radius,
            radiusY: radius,
        };
        // SAFETY: di antara BeginDraw dan EndDraw; `shape` hidup selama panggilan.
        unsafe { self.target.FillRoundedRectangle(&raw const shape, &brush) };
    }

    /// Garis tepi persegi bersudut bulat, seluruhnya di dalam `rect`.
    pub fn stroke_round(&self, rect: RectF, radius: f32, width: f32, color: Color) {
        let Some(brush) = self.brush(color) else {
            return;
        };
        let radius = (radius - width / 2.0).max(0.0);
        let rect = d2d_rect(rect.inflate(-width / 2.0));
        let shape = D2D1_ROUNDED_RECT {
            rect,
            radiusX: radius,
            radiusY: radius,
        };
        // SAFETY: di antara BeginDraw dan EndDraw; `shape` hidup selama panggilan.
        unsafe {
            self.target
                .DrawRoundedRectangle(&raw const shape, &brush, width, None);
        };
    }

    /// Lingkaran terisi.
    pub fn fill_circle(&self, center: PointF, radius: f32, color: Color) {
        let Some(brush) = self.brush(color) else {
            return;
        };
        let shape = D2D1_ELLIPSE {
            point: vector(center),
            radiusX: radius,
            radiusY: radius,
        };
        // SAFETY: di antara BeginDraw dan EndDraw; `shape` hidup selama panggilan.
        unsafe { self.target.FillEllipse(&raw const shape, &brush) };
    }

    /// Garis tepi lingkaran.
    pub fn stroke_circle(&self, center: PointF, radius: f32, width: f32, color: Color) {
        let Some(brush) = self.brush(color) else {
            return;
        };
        let shape = D2D1_ELLIPSE {
            point: vector(center),
            radiusX: radius,
            radiusY: radius,
        };
        // SAFETY: di antara BeginDraw dan EndDraw; `shape` hidup selama panggilan.
        unsafe {
            self.target
                .DrawEllipse(&raw const shape, &brush, width, None);
        };
    }

    /// Bayangan lembut di bawah persegi bersudut bulat.
    pub fn shadow(&self, rect: RectF, radius: f32, spread: f32, color: Color) {
        const LAYERS: u8 = 8;
        let layer_color = color.faded(1.0 / f32::from(LAYERS));
        for layer in 1..=LAYERS {
            let grow = spread * f32::from(layer) / f32::from(LAYERS);
            let mut shape = rect.inflate(grow);
            shape.y += spread * 0.3;
            self.fill_round(shape, radius + grow, layer_color);
        }
    }

    /// Ikon garis. `steps` digambar dari `origin` dengan skala `scale`.
    pub fn stroke_path(
        &self,
        steps: &[PathStep],
        origin: PointF,
        scale: f32,
        width: f32,
        color: Color,
    ) {
        let at = |x: f32, y: f32| Vector2 {
            x: origin.x + x * scale,
            y: origin.y + y * scale,
        };
        let pen = Pen {
            width,
            color,
            dashed: false,
        };
        self.draw_geometry(steps, at, None, Some(pen));
    }

    /// Path dengan isi dan garis tepi. Figur yang tidak ditutup tetap diisi seolah-olah
    /// tertutup.
    pub fn path(&self, steps: &[PathStep], fill: Option<Color>, pen: Option<Pen>) {
        let at = |x: f32, y: f32| Vector2 { x, y };
        match pen {
            Some(pen) if pen.dashed => {
                // Isi tetap utuh; hanya garis tepinya yang dipotong. Dengan ujung bulat,
                // garis terlihat sepanjang 2 kali tebalnya dan jaraknya 1,5 kali.
                self.draw_geometry(steps, at, fill, None);
                let dashes = path::dash(steps, pen.width, pen.width * 2.5);
                self.draw_geometry(&dashes, at, None, Some(pen));
            }
            _ => self.draw_geometry(steps, at, fill, pen),
        }
    }

    fn draw_geometry(
        &self,
        steps: &[PathStep],
        at: impl Fn(f32, f32) -> Vector2,
        fill: Option<Color>,
        pen: Option<Pen>,
    ) {
        let fill = fill.and_then(|color| self.brush(color));
        let stroke = pen.and_then(|pen| Some((pen, self.brush(pen.color)?)));
        if fill.is_none() && stroke.is_none() {
            return;
        }
        let begin = if fill.is_some() {
            D2D1_FIGURE_BEGIN_FILLED
        } else {
            D2D1_FIGURE_BEGIN_HOLLOW
        };
        // SAFETY: setiap BeginFigure ditutup EndFigure sebelum figure berikutnya dan sebelum
        // Close, sesuai kontrak ID2D1GeometrySink. Penggambaran berada di antara BeginDraw
        // dan EndDraw.
        let result = unsafe {
            (|| -> windows::core::Result<()> {
                let geometry = self.painter.factory.CreatePathGeometry()?;
                let sink = geometry.Open()?;
                let mut open = false;
                for step in steps {
                    match *step {
                        PathStep::Move(x, y) => {
                            if open {
                                sink.EndFigure(D2D1_FIGURE_END_OPEN);
                            }
                            sink.BeginFigure(at(x, y), begin);
                            open = true;
                        }
                        PathStep::Line(x, y) if open => sink.AddLine(at(x, y)),
                        PathStep::Curve(x1, y1, x2, y2, x, y) if open => {
                            let segment = D2D1_BEZIER_SEGMENT {
                                point1: at(x1, y1),
                                point2: at(x2, y2),
                                point3: at(x, y),
                            };
                            sink.AddBezier(&raw const segment);
                        }
                        PathStep::Close if open => {
                            sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                            open = false;
                        }
                        _ => {}
                    }
                }
                if open {
                    sink.EndFigure(D2D1_FIGURE_END_OPEN);
                }
                sink.Close()?;
                if let Some(brush) = &fill {
                    self.target.FillGeometry(&geometry, brush, None);
                }
                if let Some((pen, brush)) = &stroke {
                    let style = &self.painter.round;
                    self.target.DrawGeometry(&geometry, brush, pen.width, style);
                }
                Ok(())
            })()
        };
        if let Err(error) = result {
            tracing::warn!(%error, "path gagal digambar");
        }
    }

    /// Gambar yang dipotong mengikuti persegi bersudut bulat. Pojok kiri atas gambar
    /// menempel di pojok `rect`.
    pub fn fill_round_bitmap(&self, rect: RectF, radius: f32, image: &Bitmap, opacity: f32) {
        let shape = D2D1_ROUNDED_RECT {
            rect: d2d_rect(rect),
            radiusX: radius,
            radiusY: radius,
        };
        let result = self
            .upload(image.as_bytes(), image.size())
            .and_then(|bitmap| {
                let offset = Matrix3x2::translation(rect.x, rect.y);
                // SAFETY: di antara BeginDraw dan EndDraw; semua pointer hidup selama panggilan.
                unsafe {
                    let brush = self.target.CreateBitmapBrush(&bitmap, None, None)?;
                    brush.SetTransform(&raw const offset);
                    brush.SetOpacity(opacity);
                    self.target.FillRoundedRectangle(&raw const shape, &brush);
                }
                Ok(())
            });
        if let Err(error) = result {
            tracing::warn!(%error, "gambar latar gagal digambar");
        }
    }

    /// Teks dengan warna tertentu. Emoji tetap berwarna.
    pub fn text(&self, layout: &TextLayout, origin: PointF, color: Color) {
        let Some(brush) = self.brush(color) else {
            return;
        };
        // SAFETY: di antara BeginDraw dan EndDraw; `layout` hidup selama panggilan.
        unsafe {
            self.target.DrawTextLayout(
                vector(origin),
                layout.raw(),
                &brush,
                D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT,
            );
        }
    }

    /// Gambar yang direntangkan memenuhi `rect` tanpa penghalusan, sehingga tiap pixel
    /// menjadi kotak tegas.
    pub fn image_blocks(&self, image: &Bitmap, rect: RectF, opacity: f32) {
        let destination = d2d_rect(rect);
        let result = self.upload(image.as_bytes(), image.size()).map(|bitmap| {
            // SAFETY: di antara BeginDraw dan EndDraw; `bitmap` dan `destination` hidup
            // selama panggilan.
            unsafe {
                self.target.DrawBitmap(
                    &bitmap,
                    Some(&raw const destination),
                    opacity,
                    D2D1_BITMAP_INTERPOLATION_MODE_NEAREST_NEIGHBOR,
                    None,
                );
            }
        });
        if let Err(error) = result {
            tracing::warn!(%error, "gambar gagal digambar");
        }
    }

    /// Gambar ukuran asli dengan pojok kiri atas di `at`.
    pub fn image(&self, image: &Bitmap, at: Point) {
        self.pixels(image.as_bytes(), image.size(), at);
    }

    fn pixels(&self, bytes: &[u8], size: Size, at: Point) {
        let rect = d2d_rect(Rect::from_size(size).offset(at.x, at.y).to_f32());
        let result = self.upload(bytes, size).map(|bitmap| {
            // SAFETY: di antara BeginDraw dan EndDraw; `bitmap` dan `rect` hidup selama panggilan.
            unsafe {
                self.target.DrawBitmap(
                    &bitmap,
                    Some(&raw const rect),
                    1.0,
                    D2D1_BITMAP_INTERPOLATION_MODE_NEAREST_NEIGHBOR,
                    None,
                );
            }
        });
        if let Err(error) = result {
            tracing::warn!(%error, "gambar gagal digambar");
        }
    }

    /// Menyalin pixel ke bitmap Direct2D.
    fn upload(&self, bytes: &[u8], size: Size) -> windows::core::Result<ID2D1Bitmap> {
        let properties = D2D1_BITMAP_PROPERTIES {
            pixelFormat: PIXEL_FORMAT,
            dpiX: 96.0,
            dpiY: 96.0,
        };
        let pitch = size.width.saturating_mul(4);
        if u64::try_from(bytes.len()).unwrap_or(0) < u64::from(pitch) * u64::from(size.height) {
            return Err(E_INVALIDARG.into());
        }
        // SAFETY: `bytes` berisi paling sedikit `pitch * height` byte (dicek di atas) dan
        // disalin Direct2D saat itu juga.
        unsafe {
            self.target.CreateBitmap(
                D2D_SIZE_U {
                    width: size.width,
                    height: size.height,
                },
                Some(bytes.as_ptr().cast()),
                pitch,
                &raw const properties,
            )
        }
    }

    /// Menggambar hanya di dalam `rect`.
    pub fn clipped(&self, rect: RectF, paint: impl FnOnce(&Self)) {
        let rect = d2d_rect(rect);
        // SAFETY: Push dan Pop berpasangan dan berada di antara BeginDraw dan EndDraw.
        unsafe {
            self.target
                .PushAxisAlignedClip(&raw const rect, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
            paint(self);
            self.target.PopAxisAlignedClip();
        }
    }

    /// Menggambar dengan koordinat yang diskalakan lalu digeser ke `origin`.
    pub fn scaled(&self, origin: PointF, scale: f32, paint: impl FnOnce(&Self)) {
        let local = Matrix3x2 {
            m11: scale,
            m12: 0.0,
            m21: 0.0,
            m22: scale,
            m31: origin.x,
            m32: origin.y,
        };
        let nested = Self {
            painter: self.painter,
            target: self.target,
            base: local * self.base,
        };
        // SAFETY: di antara BeginDraw dan EndDraw; transform semula selalu dikembalikan.
        unsafe {
            self.target.SetTransform(&raw const nested.base);
            paint(&nested);
            self.target.SetTransform(&raw const self.base);
        }
    }

    fn brush(&self, color: Color) -> Option<ID2D1SolidColorBrush> {
        if color.alpha <= 0.0 {
            return None;
        }
        let color = d2d_color(color);
        // SAFETY: `color` hidup selama panggilan.
        unsafe { self.target.CreateSolidColorBrush(&raw const color, None) }
            .inspect_err(|error| tracing::warn!(%error, "brush gagal dibuat"))
            .ok()
    }
}

fn d2d_color(color: Color) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: f32::from(color.rgb.r) / 255.0,
        g: f32::from(color.rgb.g) / 255.0,
        b: f32::from(color.rgb.b) / 255.0,
        a: color.alpha.clamp(0.0, 1.0),
    }
}

fn d2d_rect(r: RectF) -> D2D_RECT_F {
    D2D_RECT_F {
        left: r.x,
        top: r.y,
        right: r.right(),
        bottom: r.bottom(),
    }
}

const fn vector(p: PointF) -> Vector2 {
    Vector2 { x: p.x, y: p.y }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pixel(surface: &Surface, x: usize, y: usize) -> [u8; 4] {
        surface.pixels().as_chunks::<4>().0[y * surface.size().width as usize + x]
    }

    #[test]
    fn translucent_fill_is_premultiplied() {
        let painter = Painter::new().unwrap();
        let mut surface = Surface::new(Size::new(8, 8)).unwrap();
        painter
            .draw(&mut surface, Point::default(), |canvas| {
                canvas.clear(Color::TRANSPARENT);
                let half = Color::new(Rgb::hex(0xFF_FF_FF), 0.5);
                canvas.fill_rect(RectF::new(0.0, 0.0, 4.0, 8.0), half);
            })
            .unwrap();
        let [b, g, r, a] = pixel(&surface, 1, 4);
        assert!((126..=129).contains(&a), "alpha {a}");
        assert!([b, g, r].iter().all(|c| c.abs_diff(a) <= 1));
        assert_eq!(pixel(&surface, 6, 4), [0; 4]);
    }

    #[test]
    fn draw_over_keeps_existing_pixels_and_draw_starts_empty() {
        let painter = Painter::new().unwrap();
        let mut surface = Surface::new(Size::new(4, 1)).unwrap();
        let old = [7, 80, 200, 255].repeat(4);
        surface.pixels_mut().copy_from_slice(&old);
        let white = Color::opaque(Rgb::hex(0xFF_FF_FF));
        let left = RectF::new(50.0, 9.0, 1.0, 1.0);
        let origin = Point::new(50, 9);
        painter
            .draw_over(&mut surface, origin, |canvas| canvas.fill_rect(left, white))
            .unwrap();
        assert_eq!(pixel(&surface, 0, 0), [255; 4]);
        assert_eq!(pixel(&surface, 3, 0), [7, 80, 200, 255]);

        painter
            .draw(&mut surface, origin, |canvas| canvas.fill_rect(left, white))
            .unwrap();
        assert_eq!(pixel(&surface, 3, 0), [0; 4]);
    }

    #[test]
    fn origin_shifts_view_coordinates() {
        let painter = Painter::new().unwrap();
        let mut surface = Surface::new(Size::new(4, 4)).unwrap();
        painter
            .draw(&mut surface, Point::new(100, 50), |canvas| {
                let red = Color::opaque(Rgb::hex(0xFF_00_00));
                canvas.fill_rect(RectF::new(102.0, 50.0, 2.0, 4.0), red);
            })
            .unwrap();
        assert_eq!(pixel(&surface, 0, 0), [0; 4]);
        assert_eq!(pixel(&surface, 3, 0), [0, 0, 255, 255]);
    }

    #[test]
    fn nested_scale_restores_the_transform() {
        let painter = Painter::new().unwrap();
        let mut surface = Surface::new(Size::new(8, 1)).unwrap();
        painter
            .draw(&mut surface, Point::default(), |canvas| {
                let white = Color::opaque(Rgb::hex(0xFF_FF_FF));
                canvas.scaled(PointF::new(2.0, 0.0), 2.0, |canvas| {
                    canvas.fill_rect(RectF::new(0.0, 0.0, 1.0, 1.0), white);
                });
                canvas.fill_rect(RectF::new(7.0, 0.0, 1.0, 1.0), white);
            })
            .unwrap();
        let lit: Vec<bool> = (0..8).map(|x| pixel(&surface, x, 0)[3] == 255).collect();
        assert_eq!(lit, [false, false, true, true, false, false, false, true]);
    }

    #[test]
    fn filled_path_covers_its_inside_only() {
        let painter = Painter::new().unwrap();
        let mut surface = Surface::new(Size::new(20, 20)).unwrap();
        let triangle = [
            PathStep::Move(0.0, 0.0),
            PathStep::Line(20.0, 0.0),
            PathStep::Line(0.0, 20.0),
            PathStep::Close,
        ];
        painter
            .draw(&mut surface, Point::default(), |canvas| {
                let white = Color::opaque(Rgb::hex(0xFF_FF_FF));
                canvas.path(&triangle, Some(white), None);
            })
            .unwrap();
        assert_eq!(pixel(&surface, 3, 3), [255; 4]);
        assert_eq!(pixel(&surface, 16, 16), [0; 4]);
    }

    #[test]
    fn dashed_pen_leaves_gaps_but_keeps_the_fill_whole() {
        let painter = Painter::new().unwrap();
        let mut surface = Surface::new(Size::new(60, 10)).unwrap();
        let line = [PathStep::Move(0.0, 5.0), PathStep::Line(60.0, 5.0)];
        let pen = Pen {
            width: 2.0,
            color: Color::opaque(Rgb::hex(0xFF_FF_FF)),
            dashed: true,
        };
        painter
            .draw(&mut surface, Point::default(), |canvas| {
                canvas.path(&line, None, Some(pen));
            })
            .unwrap();
        let lit = (0..60).filter(|&x| pixel(&surface, x, 5)[3] > 128).count();
        assert!(lit > 10 && lit < 50, "{lit}");
    }

    #[test]
    fn image_blocks_are_stretched_without_smoothing() {
        let painter = Painter::new().unwrap();
        let mut surface = Surface::new(Size::new(8, 2)).unwrap();
        let blocks = Bitmap::new(Size::new(2, 1), vec![0, 0, 0, 255, 255, 255, 255, 255]).unwrap();
        painter
            .draw(&mut surface, Point::default(), |canvas| {
                canvas.image_blocks(&blocks, RectF::new(0.0, 0.0, 8.0, 2.0), 1.0);
            })
            .unwrap();
        let row: Vec<u8> = (0..8).map(|x| pixel(&surface, x, 1)[0]).collect();
        assert_eq!(row, [0, 0, 0, 0, 255, 255, 255, 255]);
    }
}
