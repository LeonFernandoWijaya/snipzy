//! Ikon garis pada grid 24 x 24. Digambar sendiri sebagai vektor sehingga tajam di semua
//! DPI dan sama di Windows 10 maupun 11, tanpa menambah file font.

use snipzy_core::geometry::PointF;
use snipzy_win32::canvas::PathStep::{Close, Curve, Line, Move};
use snipzy_win32::canvas::{Canvas, Color, PathStep};

pub type Icon = &'static [PathStep];

/// Sudut bingkai bidik dengan tanda tambah.
pub const SNIP: Icon = &[
    Move(4.0, 8.5),
    Line(4.0, 6.0),
    Curve(4.0, 4.9, 4.9, 4.0, 6.0, 4.0),
    Line(8.5, 4.0),
    Move(15.5, 4.0),
    Line(18.0, 4.0),
    Curve(19.1, 4.0, 20.0, 4.9, 20.0, 6.0),
    Line(20.0, 8.5),
    Move(20.0, 15.5),
    Line(20.0, 18.0),
    Curve(20.0, 19.1, 19.1, 20.0, 18.0, 20.0),
    Line(15.5, 20.0),
    Move(8.5, 20.0),
    Line(6.0, 20.0),
    Curve(4.9, 20.0, 4.0, 19.1, 4.0, 18.0),
    Line(4.0, 15.5),
    Move(12.0, 8.5),
    Line(12.0, 15.5),
    Move(8.5, 12.0),
    Line(15.5, 12.0),
];

pub const TEXT: Icon = &[
    Move(5.0, 7.5),
    Line(5.0, 5.0),
    Line(19.0, 5.0),
    Line(19.0, 7.5),
    Move(12.0, 5.0),
    Line(12.0, 19.0),
    Move(9.0, 19.0),
    Line(15.0, 19.0),
];

pub const UNDO: Icon = &[
    Move(9.0, 14.0),
    Line(4.0, 9.0),
    Line(9.0, 4.0),
    Move(4.0, 9.0),
    Line(14.5, 9.0),
    Curve(17.54, 9.0, 20.0, 11.46, 20.0, 14.5),
    Curve(20.0, 17.54, 17.54, 20.0, 14.5, 20.0),
    Line(11.0, 20.0),
];

pub const REDO: Icon = &[
    Move(15.0, 14.0),
    Line(20.0, 9.0),
    Line(15.0, 4.0),
    Move(20.0, 9.0),
    Line(9.5, 9.0),
    Curve(6.46, 9.0, 4.0, 11.46, 4.0, 14.5),
    Curve(4.0, 17.54, 6.46, 20.0, 9.5, 20.0),
    Line(13.0, 20.0),
];

pub const COPY: Icon = &[
    Move(11.0, 9.0),
    Line(18.0, 9.0),
    Curve(19.1, 9.0, 20.0, 9.9, 20.0, 11.0),
    Line(20.0, 18.0),
    Curve(20.0, 19.1, 19.1, 20.0, 18.0, 20.0),
    Line(11.0, 20.0),
    Curve(9.9, 20.0, 9.0, 19.1, 9.0, 18.0),
    Line(9.0, 11.0),
    Curve(9.0, 9.9, 9.9, 9.0, 11.0, 9.0),
    Close,
    Move(6.0, 15.0),
    Curve(4.9, 15.0, 4.0, 14.1, 4.0, 13.0),
    Line(4.0, 6.0),
    Curve(4.0, 4.9, 4.9, 4.0, 6.0, 4.0),
    Line(13.0, 4.0),
    Curve(14.1, 4.0, 15.0, 4.9, 15.0, 6.0),
];

/// Panah turun ke dalam wadah.
pub const SAVE: Icon = &[
    Move(12.0, 4.0),
    Line(12.0, 15.0),
    Move(7.5, 10.5),
    Line(12.0, 15.0),
    Line(16.5, 10.5),
    Move(4.0, 16.0),
    Line(4.0, 18.0),
    Curve(4.0, 19.1, 4.9, 20.0, 6.0, 20.0),
    Line(18.0, 20.0),
    Curve(19.1, 20.0, 20.0, 19.1, 20.0, 18.0),
    Line(20.0, 16.0),
];

pub const MINUS: Icon = &[Move(6.0, 12.0), Line(18.0, 12.0)];

pub const PLUS: Icon = &[
    Move(6.0, 12.0),
    Line(18.0, 12.0),
    Move(12.0, 6.0),
    Line(12.0, 18.0),
];

pub const CHECK: Icon = &[Move(6.0, 12.5), Line(10.2, 16.5), Line(18.0, 8.0)];

/// Segitiga peringatan.
pub const WARNING: Icon = &[
    Move(12.0, 4.5),
    Line(20.5, 19.0),
    Line(3.5, 19.0),
    Close,
    Move(12.0, 10.0),
    Line(12.0, 13.8),
    Move(12.0, 16.4),
    Line(12.0, 16.5),
];

/// Panah pointer.
pub const SELECT: Icon = &[
    Move(6.5, 4.0),
    Line(6.5, 18.5),
    Line(10.2, 15.0),
    Line(12.8, 20.5),
    Line(15.2, 19.4),
    Line(12.6, 14.0),
    Line(17.5, 14.0),
    Close,
];

/// Pensil miring.
pub const PEN: Icon = &[
    Move(15.0, 5.0),
    Line(19.0, 9.0),
    Line(8.5, 19.5),
    Line(4.0, 20.0),
    Line(4.5, 15.5),
    Close,
    Move(12.5, 7.5),
    Line(16.5, 11.5),
];

/// Spidol stabilo dengan coretan di bawahnya.
pub const HIGHLIGHTER: Icon = &[
    Move(14.0, 3.5),
    Line(20.5, 10.0),
    Line(13.0, 17.5),
    Line(6.5, 11.0),
    Close,
    Move(6.5, 11.0),
    Line(4.5, 15.5),
    Line(8.5, 19.5),
    Line(13.0, 17.5),
    Move(3.5, 21.0),
    Line(9.0, 21.0),
];

/// Persegi dan lingkaran yang bertumpuk.
pub const SHAPES: Icon = &[
    Move(4.0, 10.0),
    Line(4.0, 20.0),
    Line(14.0, 20.0),
    Line(14.0, 10.0),
    Close,
    Move(10.0, 9.0),
    Curve(10.0, 6.24, 12.24, 4.0, 15.0, 4.0),
    Curve(17.76, 4.0, 20.0, 6.24, 20.0, 9.0),
    Curve(20.0, 11.76, 17.76, 14.0, 15.0, 14.0),
];

/// Panah diagonal.
pub const ARROW: Icon = &[
    Move(5.0, 19.0),
    Line(18.5, 5.5),
    Move(10.0, 5.5),
    Line(18.5, 5.5),
    Line(18.5, 14.0),
];

/// Lingkaran bernomor satu.
pub const STEP: Icon = &[
    Move(20.0, 12.0),
    Curve(20.0, 16.42, 16.42, 20.0, 12.0, 20.0),
    Curve(7.58, 20.0, 4.0, 16.42, 4.0, 12.0),
    Curve(4.0, 7.58, 7.58, 4.0, 12.0, 4.0),
    Curve(16.42, 4.0, 20.0, 7.58, 20.0, 12.0),
    Close,
    Move(10.5, 9.5),
    Line(12.5, 8.0),
    Line(12.5, 16.0),
];

/// Kotak-kotak sensor.
pub const PIXELATE: Icon = &[
    Move(4.0, 4.0),
    Line(20.0, 4.0),
    Line(20.0, 20.0),
    Line(4.0, 20.0),
    Close,
    Move(9.33, 4.0),
    Line(9.33, 20.0),
    Move(14.67, 4.0),
    Line(14.67, 20.0),
    Move(4.0, 9.33),
    Line(20.0, 9.33),
    Move(4.0, 14.67),
    Line(20.0, 14.67),
];

/// Penghapus miring.
pub const ERASER: Icon = &[
    Move(9.5, 20.0),
    Line(4.5, 15.0),
    Line(13.5, 6.0),
    Line(20.0, 12.5),
    Line(12.5, 20.0),
    Close,
    Move(8.5, 11.0),
    Line(15.0, 17.5),
    Move(12.5, 20.0),
    Line(20.0, 20.0),
];

/// Tanda menu turun.
pub const CHEVRON: Icon = &[Move(8.0, 10.0), Line(12.0, 14.0), Line(16.0, 10.0)];

pub const DASHED: Icon = &[
    Move(3.5, 12.0),
    Line(6.5, 12.0),
    Move(10.5, 12.0),
    Line(13.5, 12.0),
    Move(17.5, 12.0),
    Line(20.5, 12.0),
];

pub const LINE: Icon = &[Move(4.0, 12.0), Line(20.0, 12.0)];

pub const ARROW_RIGHT: Icon = &[
    Move(4.0, 12.0),
    Line(20.0, 12.0),
    Move(15.0, 7.0),
    Line(20.0, 12.0),
    Line(15.0, 17.0),
];

pub const ARROW_BOTH: Icon = &[
    Move(4.0, 12.0),
    Line(20.0, 12.0),
    Move(15.0, 7.0),
    Line(20.0, 12.0),
    Line(15.0, 17.0),
    Move(9.0, 7.0),
    Line(4.0, 12.0),
    Line(9.0, 17.0),
];

/// Menggambar ikon dengan pusat di `center` dan sisi `side`.
pub fn draw(canvas: &Canvas<'_>, icon: Icon, center: PointF, side: f32, stroke: f32, color: Color) {
    let origin = PointF::new(center.x - side / 2.0, center.y - side / 2.0);
    canvas.stroke_path(icon, origin, side / 24.0, stroke, color);
}
