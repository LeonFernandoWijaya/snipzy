//! Jenis anotasi beserta geometrinya. Semua koordinat dalam pixel gambar.

use crate::geometry::{PointF, RectF, SizeF};
use crate::path::{self, KAPPA, PathStep, Polyline};
use crate::style::{Fill, FontSize, Heads, MARKER_ALPHA, Rgb, ShapeKind, Thickness};

/// Teks yang bisa diketik.
#[derive(Debug, Clone, PartialEq)]
pub struct Text {
    /// Pojok kiri atas.
    pub origin: PointF,
    /// Isi teks.
    pub text: String,
    /// Warna.
    pub color: Rgb,
    /// Ukuran huruf.
    pub size: FontSize,
}

/// Bentuk di dalam sebuah persegi.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shape {
    /// Jenis bentuk.
    pub kind: ShapeKind,
    /// Persegi yang memuat bentuk, termasuk garis tepinya.
    pub rect: RectF,
    /// Warna garis dan isi.
    pub color: Rgb,
    /// Ketebalan garis tepi.
    pub width: Thickness,
    /// Isi.
    pub fill: Fill,
    /// Garis tepi putus-putus.
    pub dashed: bool,
}

/// Garis lurus atau panah.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Line {
    /// Titik awal.
    pub from: PointF,
    /// Titik akhir.
    pub to: PointF,
    /// Warna.
    pub color: Rgb,
    /// Ketebalan.
    pub width: Thickness,
    /// Ujung panah.
    pub heads: Heads,
    /// Putus-putus.
    pub dashed: bool,
}

/// Coretan bebas dari pena atau stabilo.
#[derive(Debug, Clone, PartialEq)]
pub struct Stroke {
    /// Titik yang dilewati pointer.
    pub points: Vec<PointF>,
    /// Warna.
    pub color: Rgb,
    /// Ketebalan.
    pub width: Thickness,
    /// Stabilo: lebar dan transparan.
    pub marker: bool,
}

/// Lingkaran bernomor untuk menandai urutan langkah.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Step {
    /// Titik tengah.
    pub center: PointF,
    /// Nomor yang ditampilkan.
    pub number: u32,
    /// Warna lingkaran.
    pub color: Rgb,
    /// Ukuran.
    pub size: FontSize,
}

/// Area yang disamarkan menjadi kotak-kotak besar.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pixelate {
    /// Area yang disamarkan.
    pub rect: RectF,
}

/// Satu anotasi.
#[derive(Debug, Clone, PartialEq)]
pub enum Mark {
    /// Teks.
    Text(Text),
    /// Bentuk.
    Shape(Shape),
    /// Garis atau panah.
    Line(Line),
    /// Coretan pena atau stabilo.
    Stroke(Stroke),
    /// Nomor langkah.
    Step(Step),
    /// Sensor.
    Pixelate(Pixelate),
}

/// Kelompok anotasi yang berbagi pilihan gaya di toolbar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Family {
    /// Pena.
    Pen,
    /// Stabilo.
    Highlighter,
    /// Teks.
    Text,
    /// Bentuk.
    Shape,
    /// Garis dan panah.
    Line,
    /// Nomor langkah.
    Step,
    /// Sensor.
    Pixelate,
}

impl Mark {
    /// Kelompok gaya anotasi ini.
    #[must_use]
    pub const fn family(&self) -> Family {
        match self {
            Self::Text(_) => Family::Text,
            Self::Shape(_) => Family::Shape,
            Self::Line(_) => Family::Line,
            Self::Stroke(stroke) if stroke.marker => Family::Highlighter,
            Self::Stroke(_) => Family::Pen,
            Self::Step(_) => Family::Step,
            Self::Pixelate(_) => Family::Pixelate,
        }
    }

    /// Menggeser seluruh anotasi.
    pub fn translate(&mut self, d: PointF) {
        let shift = |p: &mut PointF| {
            p.x += d.x;
            p.y += d.y;
        };
        match self {
            Self::Text(text) => shift(&mut text.origin),
            Self::Shape(Shape { rect, .. }) | Self::Pixelate(Pixelate { rect }) => {
                rect.x += d.x;
                rect.y += d.y;
            }
            Self::Line(line) => {
                shift(&mut line.from);
                shift(&mut line.to);
            }
            Self::Stroke(stroke) => stroke.points.iter_mut().for_each(shift),
            Self::Step(step) => shift(&mut step.center),
        }
    }

    /// Batas geometrinya. Ukuran teks bergantung pada font, jadi diberikan pemanggil.
    #[must_use]
    pub fn bounds(&self, text_size: impl FnOnce(&Text) -> SizeF) -> RectF {
        match self {
            Self::Text(text) => RectF::at(text.origin, text_size(text)),
            Self::Shape(Shape { rect, .. }) | Self::Pixelate(Pixelate { rect }) => *rect,
            Self::Line(line) => span(&[line.from, line.to]),
            Self::Stroke(stroke) => span(&stroke.points),
            Self::Step(step) => {
                let r = step.radius();
                RectF::new(step.center.x - r, step.center.y - r, r * 2.0, r * 2.0)
            }
        }
    }

    /// Apakah titik mengenai anotasi, dengan kelonggaran `tolerance`.
    #[must_use]
    pub fn hit(&self, p: PointF, tolerance: f32, text_size: impl FnOnce(&Text) -> SizeF) -> bool {
        match self {
            Self::Text(_) => self.bounds(text_size).inflate(tolerance).contains(p),
            Self::Shape(shape) => shape.hit(p, tolerance),
            Self::Line(line) => {
                let reach = tolerance + line.width.px() / 2.0;
                path::distance_to_segment(p, line.from, line.to) <= reach
            }
            Self::Stroke(stroke) => stroke.hit(p, tolerance),
            Self::Step(step) => path::distance(p, step.center) <= step.radius() + tolerance,
            Self::Pixelate(Pixelate { rect }) => rect.inflate(tolerance).contains(p),
        }
    }

    /// Warna anotasi, jika punya.
    #[must_use]
    pub const fn color(&self) -> Option<Rgb> {
        match self {
            Self::Text(Text { color, .. })
            | Self::Shape(Shape { color, .. })
            | Self::Line(Line { color, .. })
            | Self::Stroke(Stroke { color, .. })
            | Self::Step(Step { color, .. }) => Some(*color),
            Self::Pixelate(_) => None,
        }
    }
}

/// Persegi terkecil yang memuat semua titik.
fn span(points: &[PointF]) -> RectF {
    let Some(&first) = points.first() else {
        return RectF::default();
    };
    let (mut left, mut top, mut right, mut bottom) = (first.x, first.y, first.x, first.y);
    for p in points {
        left = left.min(p.x);
        top = top.min(p.y);
        right = right.max(p.x);
        bottom = bottom.max(p.y);
    }
    RectF::new(left, top, right - left, bottom - top)
}

/// Persegi dari dua titik sudut, ke arah mana pun.
#[must_use]
pub fn rect_between(a: PointF, b: PointF) -> RectF {
    span(&[a, b])
}

// ----- Bentuk -----

impl Shape {
    /// Path bentuk. Garis tepi digambar di tengah path, dan path dibuat setengah tebal
    /// garis lebih kecil sehingga hasilnya pas di dalam `rect`.
    #[must_use]
    pub fn path(&self) -> Vec<PathStep> {
        let inset = self.width.px() / 2.0;
        let rect = if self.rect.width > inset * 2.0 && self.rect.height > inset * 2.0 {
            self.rect.inflate(-inset)
        } else {
            self.rect
        };
        shape_path(self.kind, rect)
    }

    fn hit(&self, p: PointF, tolerance: f32) -> bool {
        if !self.rect.inflate(tolerance + self.width.px()).contains(p) {
            return false;
        }
        let reach = tolerance + self.width.px() / 2.0;
        path::flatten(&self.path()).iter().any(|figure| {
            (self.fill != Fill::Outline && path::contains(figure, p))
                || path::distance_to_polyline(p, figure) <= reach
        })
    }
}

/// Path untuk bentuk yang mengisi `r`.
#[must_use]
pub fn shape_path(kind: ShapeKind, r: RectF) -> Vec<PathStep> {
    let point = |x: f32, y: f32| PointF::new(r.x + r.width * x, r.y + r.height * y);
    match kind {
        ShapeKind::Rectangle => polygon(&[
            point(0.0, 0.0),
            point(1.0, 0.0),
            point(1.0, 1.0),
            point(0.0, 1.0),
        ]),
        ShapeKind::RoundedRectangle => {
            let radius = (r.width.min(r.height) * 0.18).min(32.0);
            rounded(r, radius, None)
        }
        ShapeKind::Ellipse => ellipse(r),
        ShapeKind::Triangle => polygon(&[point(0.5, 0.0), point(1.0, 1.0), point(0.0, 1.0)]),
        ShapeKind::RightTriangle => polygon(&[point(0.0, 0.0), point(1.0, 1.0), point(0.0, 1.0)]),
        ShapeKind::Diamond => polygon(&[
            point(0.5, 0.0),
            point(1.0, 0.5),
            point(0.5, 1.0),
            point(0.0, 0.5),
        ]),
        ShapeKind::Parallelogram => polygon(&[
            point(0.25, 0.0),
            point(1.0, 0.0),
            point(0.75, 1.0),
            point(0.0, 1.0),
        ]),
        ShapeKind::Pentagon => polygon(&fit(&regular(5, -90.0, 1.0, 1.0), r)),
        ShapeKind::Hexagon => polygon(&fit(&regular(6, 0.0, 1.0, 1.0), r)),
        ShapeKind::Octagon => polygon(&fit(&regular(8, 22.5, 1.0, 1.0), r)),
        ShapeKind::Star => polygon(&fit(&regular(10, -90.0, 1.0, 0.42), r)),
        ShapeKind::Callout => {
            let body = RectF::new(r.x, r.y, r.width, r.height * 0.78);
            let radius = (r.width * 0.15).min(body.height * 0.3).min(32.0);
            let tail = [point(0.18, 0.78), point(0.12, 1.0), point(0.38, 0.78)];
            rounded(body, radius, Some(tail))
        }
    }
}

fn polygon(points: &[PointF]) -> Vec<PathStep> {
    let mut steps = Vec::with_capacity(points.len() + 1);
    for (i, p) in points.iter().enumerate() {
        steps.push(if i == 0 {
            PathStep::move_to(*p)
        } else {
            PathStep::line_to(*p)
        });
    }
    steps.push(PathStep::Close);
    steps
}

/// Titik-titik poligon beraturan. Untuk bintang, titik ganjil memakai jari-jari `inner`.
fn regular(count: u16, start_degrees: f32, outer: f32, inner: f32) -> Vec<PointF> {
    (0..count)
        .map(|i| {
            let angle = (start_degrees + 360.0 * f32::from(i) / f32::from(count)).to_radians();
            let radius = if i % 2 == 1 { inner } else { outer };
            PointF::new(angle.cos() * radius, angle.sin() * radius)
        })
        .collect()
}

/// Meregangkan titik agar batasnya tepat mengisi `r`.
fn fit(points: &[PointF], r: RectF) -> Vec<PointF> {
    let bounds = span(points);
    let scale = |value: f32, from: f32, size: f32, to: f32, target: f32| {
        if size > 0.0 {
            to + (value - from) / size * target
        } else {
            to + target / 2.0
        }
    };
    points
        .iter()
        .map(|p| {
            PointF::new(
                scale(p.x, bounds.x, bounds.width, r.x, r.width),
                scale(p.y, bounds.y, bounds.height, r.y, r.height),
            )
        })
        .collect()
}

fn ellipse(r: RectF) -> Vec<PathStep> {
    let c = r.center();
    let (rx, ry) = (r.width / 2.0, r.height / 2.0);
    let (kx, ky) = (rx * KAPPA, ry * KAPPA);
    let p = PointF::new;
    vec![
        PathStep::move_to(p(c.x + rx, c.y)),
        PathStep::curve_to(
            p(c.x + rx, c.y + ky),
            p(c.x + kx, c.y + ry),
            p(c.x, c.y + ry),
        ),
        PathStep::curve_to(
            p(c.x - kx, c.y + ry),
            p(c.x - rx, c.y + ky),
            p(c.x - rx, c.y),
        ),
        PathStep::curve_to(
            p(c.x - rx, c.y - ky),
            p(c.x - kx, c.y - ry),
            p(c.x, c.y - ry),
        ),
        PathStep::curve_to(
            p(c.x + kx, c.y - ry),
            p(c.x + rx, c.y - ky),
            p(c.x + rx, c.y),
        ),
        PathStep::Close,
    ]
}

/// Persegi bersudut bulat. `tail` (kiri, ujung, kanan) disisipkan di sisi bawah.
fn rounded(r: RectF, radius: f32, tail: Option<[PointF; 3]>) -> Vec<PathStep> {
    let radius = radius.clamp(0.0, r.width.min(r.height) / 2.0);
    let k = radius * (1.0 - KAPPA);
    let (left, top, right, bottom) = (r.x, r.y, r.right(), r.bottom());
    let p = PointF::new;
    let mut steps = vec![
        PathStep::move_to(p(left + radius, top)),
        PathStep::line_to(p(right - radius, top)),
        PathStep::curve_to(p(right - k, top), p(right, top + k), p(right, top + radius)),
        PathStep::line_to(p(right, bottom - radius)),
        PathStep::curve_to(
            p(right, bottom - k),
            p(right - k, bottom),
            p(right - radius, bottom),
        ),
    ];
    if let Some([start, tip, end]) = tail {
        steps.extend([
            PathStep::line_to(end),
            PathStep::line_to(tip),
            PathStep::line_to(start),
        ]);
    }
    steps.extend([
        PathStep::line_to(p(left + radius, bottom)),
        PathStep::curve_to(
            p(left + k, bottom),
            p(left, bottom - k),
            p(left, bottom - radius),
        ),
        PathStep::line_to(p(left, top + radius)),
        PathStep::curve_to(p(left, top + k), p(left + k, top), p(left + radius, top)),
        PathStep::Close,
    ]);
    steps
}

// ----- Garis -----

impl Line {
    /// Panjang dan setengah lebar kepala panah, menyusut untuk garis yang pendek.
    fn head_size(&self) -> (f32, f32) {
        let width = self.width.px();
        let (length, half) = (width * 3.0 + 9.0, width * 1.8 + 5.0);
        let room = path::distance(self.from, self.to) * 0.45;
        let shrink = if length > room { room / length } else { 1.0 };
        (length * shrink, half * shrink)
    }

    fn ends(&self) -> (bool, bool) {
        match self.heads {
            Heads::None => (false, false),
            Heads::End => (false, true),
            Heads::Both => (true, true),
        }
    }

    /// Batang garis, dipendekkan di ujung berpanah agar tidak menembus ujung panah.
    #[must_use]
    pub fn shaft(&self) -> (PointF, PointF) {
        let (start, end) = self.ends();
        let (length, _) = self.head_size();
        let pull = |tip: PointF, toward: PointF, on: bool| {
            let total = path::distance(tip, toward);
            if !on || total <= 0.0 {
                return tip;
            }
            let t = length * 0.6 / total;
            PointF::new(
                tip.x + (toward.x - tip.x) * t,
                tip.y + (toward.y - tip.y) * t,
            )
        };
        (
            pull(self.from, self.to, start),
            pull(self.to, self.from, end),
        )
    }

    /// Kepala panah sebagai segitiga terisi: ujung, lalu dua sudut belakang.
    #[must_use]
    pub fn heads(&self) -> Vec<[PointF; 3]> {
        let (start, end) = self.ends();
        let (length, half) = self.head_size();
        let total = path::distance(self.from, self.to);
        if total < 1.0 {
            return Vec::new();
        }
        let head = |tip: PointF, toward: PointF| {
            let (ux, uy) = ((toward.x - tip.x) / total, (toward.y - tip.y) / total);
            let base = PointF::new(tip.x + ux * length, tip.y + uy * length);
            [
                tip,
                PointF::new(base.x - uy * half, base.y + ux * half),
                PointF::new(base.x + uy * half, base.y - ux * half),
            ]
        };
        let mut heads = Vec::new();
        if start {
            heads.push(head(self.from, self.to));
        }
        if end {
            heads.push(head(self.to, self.from));
        }
        heads
    }
}

/// Mengunci arah garis ke kelipatan 45 derajat.
#[must_use]
pub fn snap_angle(from: PointF, to: PointF) -> PointF {
    let (dx, dy) = (to.x - from.x, to.y - from.y);
    let length = dx.hypot(dy);
    let step = std::f32::consts::FRAC_PI_4;
    let angle = (dy.atan2(dx) / step).round() * step;
    PointF::new(from.x + angle.cos() * length, from.y + angle.sin() * length)
}

/// Persegi dari `anchor` ke `to` yang dipaksa sama sisi.
#[must_use]
pub fn square_from(anchor: PointF, to: PointF) -> PointF {
    let (dx, dy) = (to.x - anchor.x, to.y - anchor.y);
    let side = dx.abs().max(dy.abs());
    PointF::new(anchor.x + side.copysign(dx), anchor.y + side.copysign(dy))
}

// ----- Coretan -----

impl Stroke {
    /// Tebal dalam pixel gambar.
    #[must_use]
    pub const fn px(&self) -> f32 {
        if self.marker {
            self.width.marker_px()
        } else {
            self.width.px()
        }
    }

    /// Kepekatan.
    #[must_use]
    pub const fn alpha(&self) -> f32 {
        if self.marker { MARKER_ALPHA } else { 1.0 }
    }

    /// Path halus: kurva melewati titik tengah antar titik, sehingga sudut tajam dari
    /// gerakan mouse yang patah-patah hilang.
    #[must_use]
    pub fn path(&self) -> Vec<PathStep> {
        let points = &self.points;
        let mut steps = Vec::with_capacity(points.len() + 2);
        let Some(&first) = points.first() else {
            return steps;
        };
        steps.push(PathStep::move_to(first));
        match points.len() {
            1 => {
                // Ruas yang sangat pendek agar ujung bulatnya tergambar sebagai titik.
                steps.push(PathStep::Line(first.x + 0.01, first.y));
            }
            2 => steps.push(PathStep::line_to(points[1])),
            _ => {
                let mid = |a: PointF, b: PointF| PointF::new(a.x.midpoint(b.x), a.y.midpoint(b.y));
                let mut current = mid(points[0], points[1]);
                steps.push(PathStep::line_to(current));
                for pair in points[1..].windows(2) {
                    let (control, end) = (pair[0], mid(pair[0], pair[1]));
                    let toward = |from: PointF| {
                        PointF::new(
                            from.x + (control.x - from.x) * 2.0 / 3.0,
                            from.y + (control.y - from.y) * 2.0 / 3.0,
                        )
                    };
                    steps.push(PathStep::curve_to(toward(current), toward(end), end));
                    current = end;
                }
                steps.push(PathStep::line_to(points[points.len() - 1]));
            }
        }
        steps
    }

    fn hit(&self, p: PointF, tolerance: f32) -> bool {
        let reach = tolerance + self.px() / 2.0;
        if !span(&self.points).inflate(reach).contains(p) {
            return false;
        }
        let figure = Polyline {
            points: self.points.clone(),
            closed: false,
        };
        path::distance_to_polyline(p, &figure) <= reach
    }
}

// ----- Nomor dan sensor -----

impl Step {
    /// Jari-jari lingkaran.
    #[must_use]
    pub fn radius(&self) -> f32 {
        f32::from(self.size.px()) * 0.8
    }
}

impl Pixelate {
    /// Sisi satu kotak dalam pixel gambar: cukup besar agar isi di bawahnya tidak bisa
    /// ditebak, tetapi tetap mengikuti ukuran area.
    #[must_use]
    pub fn block(&self) -> u32 {
        let side = (self.rect.width.min(self.rect.height) / 4.0).clamp(12.0, 48.0);
        u32::try_from(crate::geometry::round(side)).unwrap_or(12)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shape(kind: ShapeKind, fill: Fill) -> Shape {
        Shape {
            kind,
            rect: RectF::new(10.0, 10.0, 100.0, 60.0),
            color: Rgb::hex(0),
            width: Thickness::Medium,
            fill,
            dashed: false,
        }
    }

    fn no_text(_: &Text) -> SizeF {
        SizeF::default()
    }

    #[test]
    fn every_shape_stays_inside_its_rect() {
        for kind in ShapeKind::ALL {
            let s = shape(kind, Fill::Outline);
            let reach = s.width.px() / 2.0 + 0.01;
            for figure in path::flatten(&s.path()) {
                for p in figure.points {
                    let inside = s.rect.inflate(reach).contains(p);
                    assert!(inside, "{kind:?} keluar di {p:?}");
                }
            }
        }
    }

    #[test]
    fn every_shape_touches_all_four_sides() {
        for kind in ShapeKind::ALL {
            let s = shape(kind, Fill::Outline);
            let bounds = span(
                &path::flatten(&s.path())
                    .into_iter()
                    .flat_map(|f| f.points)
                    .collect::<Vec<_>>(),
            );
            let inner = s.rect.inflate(-s.width.px() / 2.0);
            for (a, b) in [
                (bounds.x, inner.x),
                (bounds.y, inner.y),
                (bounds.right(), inner.right()),
                (bounds.bottom(), inner.bottom()),
            ] {
                assert!((a - b).abs() < 0.5, "{kind:?}: {bounds:?} vs {inner:?}");
            }
        }
    }

    #[test]
    fn outline_shape_ignores_clicks_in_its_middle_but_filled_does_not() {
        let middle = PointF::new(60.0, 40.0);
        let edge = PointF::new(12.0, 40.0);
        let hollow = Mark::Shape(shape(ShapeKind::Rectangle, Fill::Outline));
        let filled = Mark::Shape(shape(ShapeKind::Ellipse, Fill::Solid));
        assert!(!hollow.hit(middle, 3.0, no_text));
        assert!(hollow.hit(edge, 3.0, no_text));
        assert!(filled.hit(middle, 3.0, no_text));
        assert!(!filled.hit(PointF::new(11.0, 11.0), 1.0, no_text));
    }

    #[test]
    fn arrow_head_points_at_the_end_and_shaft_stops_short() {
        let line = Line {
            from: PointF::new(0.0, 0.0),
            to: PointF::new(100.0, 0.0),
            color: Rgb::hex(0),
            width: Thickness::Medium,
            heads: Heads::End,
            dashed: false,
        };
        let heads = line.heads();
        assert_eq!(heads.len(), 1);
        assert_eq!(heads[0][0], PointF::new(100.0, 0.0));
        let [_, left, right] = heads[0];
        assert!(left.x < 100.0 && (left.x - right.x).abs() < 1e-4);
        assert!(left.y * right.y < 0.0, "sayap panah di kedua sisi garis");
        let (start, end) = line.shaft();
        assert_eq!(start, line.from);
        assert!(end.x < 100.0 && end.x > left.x);
        let both = Line {
            heads: Heads::Both,
            ..line
        };
        assert_eq!(both.heads().len(), 2);
        assert!(both.shaft().0.x > 0.0);
    }

    #[test]
    fn tiny_line_has_a_head_smaller_than_itself() {
        let line = Line {
            from: PointF::new(0.0, 0.0),
            to: PointF::new(10.0, 0.0),
            color: Rgb::hex(0),
            width: Thickness::ExtraThick,
            heads: Heads::End,
            dashed: false,
        };
        let [tip, left, _] = line.heads()[0];
        assert!(tip.x - left.x <= 4.5 + 1e-4);
    }

    #[test]
    fn snapping_keeps_length_and_uses_45_degrees() {
        let from = PointF::new(0.0, 0.0);
        let snapped = snap_angle(from, PointF::new(100.0, 10.0));
        assert!((snapped.y).abs() < 1e-3);
        assert!((snapped.x - 100.0_f32.hypot(10.0)).abs() < 1e-3);
        let diagonal = snap_angle(from, PointF::new(50.0, 40.0));
        assert!((diagonal.x - diagonal.y).abs() < 1e-3);
        assert_eq!(
            square_from(from, PointF::new(-30.0, 10.0)),
            PointF::new(-30.0, 30.0)
        );
    }

    #[test]
    fn smooth_stroke_starts_and_ends_on_the_pointer_path() {
        let stroke = Stroke {
            points: vec![
                PointF::new(0.0, 0.0),
                PointF::new(10.0, 10.0),
                PointF::new(20.0, 0.0),
                PointF::new(30.0, 10.0),
            ],
            color: Rgb::hex(0),
            width: Thickness::Thin,
            marker: false,
        };
        let figure = &path::flatten(&stroke.path())[0];
        assert_eq!(figure.points[0], PointF::new(0.0, 0.0));
        assert_eq!(*figure.points.last().unwrap(), PointF::new(30.0, 10.0));
        let mark = Mark::Stroke(stroke);
        assert!(mark.hit(PointF::new(5.0, 6.0), 2.0, no_text));
        assert!(!mark.hit(PointF::new(10.0, 0.0), 2.0, no_text));
        assert_eq!(mark.family(), Family::Pen);
    }

    #[test]
    fn single_point_stroke_is_still_visible() {
        let stroke = Stroke {
            points: vec![PointF::new(5.0, 5.0)],
            color: Rgb::hex(0),
            width: Thickness::Thin,
            marker: true,
        };
        assert_eq!(stroke.path().len(), 2);
        assert_eq!(Mark::Stroke(stroke).family(), Family::Highlighter);
    }

    #[test]
    fn translate_moves_every_point() {
        let mut mark = Mark::Line(Line {
            from: PointF::new(1.0, 2.0),
            to: PointF::new(3.0, 4.0),
            color: Rgb::hex(0),
            width: Thickness::Thin,
            heads: Heads::None,
            dashed: false,
        });
        mark.translate(PointF::new(10.0, -1.0));
        assert_eq!(mark.bounds(no_text), RectF::new(11.0, 1.0, 2.0, 2.0));
    }

    #[test]
    fn pixelate_blocks_are_never_tiny() {
        let small = Pixelate {
            rect: RectF::new(0.0, 0.0, 30.0, 10.0),
        };
        let large = Pixelate {
            rect: RectF::new(0.0, 0.0, 4000.0, 3000.0),
        };
        assert_eq!(small.block(), 12);
        assert_eq!(large.block(), 48);
    }
}
