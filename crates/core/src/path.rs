//! Path vektor: dipakai untuk ikon, bentuk anotasi, dan uji klik.

use crate::geometry::PointF;

/// Satu perintah path.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PathStep {
    /// Pindah tanpa menggambar; memulai figur baru.
    Move(f32, f32),
    /// Garis lurus.
    Line(f32, f32),
    /// Kurva Bezier: dua titik kendali lalu titik akhir.
    Curve(f32, f32, f32, f32, f32, f32),
    /// Menutup figur.
    Close,
}

impl PathStep {
    /// `Move` ke sebuah titik.
    #[must_use]
    pub const fn move_to(p: PointF) -> Self {
        Self::Move(p.x, p.y)
    }

    /// `Line` ke sebuah titik.
    #[must_use]
    pub const fn line_to(p: PointF) -> Self {
        Self::Line(p.x, p.y)
    }

    /// `Curve` dari tiga titik.
    #[must_use]
    pub const fn curve_to(c1: PointF, c2: PointF, end: PointF) -> Self {
        Self::Curve(c1.x, c1.y, c2.x, c2.y, end.x, end.y)
    }
}

/// Konstanta kurva Bezier yang mendekati seperempat lingkaran.
pub const KAPPA: f32 = 0.552_284_8;

/// Satu figur yang sudah diubah menjadi garis lurus.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Polyline {
    /// Titik-titiknya.
    pub points: Vec<PointF>,
    /// Apakah titik terakhir tersambung kembali ke titik pertama.
    pub closed: bool,
}

/// Mengubah path menjadi garis-garis lurus untuk uji klik.
#[must_use]
pub fn flatten(steps: &[PathStep]) -> Vec<Polyline> {
    const SEGMENTS: u8 = 12;
    let mut figures: Vec<Polyline> = Vec::new();
    let mut current = Polyline::default();
    let mut finish = |figure: &mut Polyline| {
        if !figure.points.is_empty() {
            figures.push(std::mem::take(figure));
        }
    };
    for step in steps {
        match *step {
            PathStep::Move(x, y) => {
                finish(&mut current);
                current.points.push(PointF::new(x, y));
            }
            PathStep::Line(x, y) => current.points.push(PointF::new(x, y)),
            PathStep::Curve(x1, y1, x2, y2, x, y) => {
                let Some(&start) = current.points.last() else {
                    continue;
                };
                let (c1, c2, end) = (PointF::new(x1, y1), PointF::new(x2, y2), PointF::new(x, y));
                for i in 1..=SEGMENTS {
                    let t = f32::from(i) / f32::from(SEGMENTS);
                    current.points.push(cubic(start, c1, c2, end, t));
                }
            }
            PathStep::Close => {
                current.closed = true;
                finish(&mut current);
            }
        }
    }
    finish(&mut current);
    figures
}

fn cubic(start: PointF, c1: PointF, c2: PointF, end: PointF, t: f32) -> PointF {
    let rest = 1.0 - t;
    let weights = [
        rest * rest * rest,
        3.0 * rest * rest * t,
        3.0 * rest * t * t,
        t * t * t,
    ];
    let points = [start, c1, c2, end];
    let sum = |axis: fn(PointF) -> f32| {
        weights
            .iter()
            .zip(points)
            .map(|(weight, p)| weight * axis(p))
            .sum()
    };
    PointF::new(sum(|p| p.x), sum(|p| p.y))
}

/// Jarak titik ke ruas garis.
#[must_use]
pub fn distance_to_segment(p: PointF, a: PointF, b: PointF) -> f32 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let length = dx * dx + dy * dy;
    let t = if length > 0.0 {
        (((p.x - a.x) * dx + (p.y - a.y) * dy) / length).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let closest = PointF::new(a.x + t * dx, a.y + t * dy);
    distance(p, closest)
}

/// Jarak antara dua titik.
#[must_use]
pub fn distance(a: PointF, b: PointF) -> f32 {
    (a.x - b.x).hypot(a.y - b.y)
}

/// Jarak terdekat dari titik ke garis-garis figur.
#[must_use]
pub fn distance_to_polyline(p: PointF, figure: &Polyline) -> f32 {
    let points = &figure.points;
    let Some(&first) = points.first() else {
        return f32::INFINITY;
    };
    let closing = figure.closed.then(|| (points[points.len() - 1], first));
    points
        .windows(2)
        .map(|pair| (pair[0], pair[1]))
        .chain(closing)
        .map(|(a, b)| distance_to_segment(p, a, b))
        .fold(distance(p, first), f32::min)
}

/// Apakah titik berada di dalam figur tertutup (aturan even-odd).
#[must_use]
pub fn contains(figure: &Polyline, p: PointF) -> bool {
    let points = &figure.points;
    let mut inside = false;
    let Some(&last) = points.last() else {
        return false;
    };
    let mut previous = last;
    for &current in points {
        let crosses = (current.y > p.y) != (previous.y > p.y);
        if crosses {
            let x =
                (previous.x - current.x) * (p.y - current.y) / (previous.y - current.y) + current.x;
            if p.x < x {
                inside = !inside;
            }
        }
        previous = current;
    }
    inside
}

/// Memotong garis tepi path menjadi garis putus-putus: `on` digambar, `off` dilewati,
/// diukur sepanjang garis. Kurva diratakan lebih dulu. Dikerjakan sendiri, bukan oleh
/// gaya garis milik penggambar, agar hasilnya sama di mana pun.
#[must_use]
pub fn dash(steps: &[PathStep], on: f32, off: f32) -> Vec<PathStep> {
    if !(on > 0.0 && off > 0.0) {
        return steps.to_vec();
    }
    let mut out = Vec::new();
    for figure in flatten(steps) {
        let mut points = figure.points;
        if figure.closed
            && let Some(&first) = points.first()
        {
            points.push(first);
        }
        let Some(&start) = points.first() else {
            continue;
        };
        out.push(PathStep::move_to(start));
        let (mut drawing, mut left) = (true, on);
        for pair in points.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            let length = distance(a, b);
            if length <= 0.0 {
                continue;
            }
            let at = |d: f32| {
                let t = d / length;
                PointF::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t)
            };
            let mut done = 0.0;
            // Pergantian antara garis dan celah yang jatuh di dalam ruas ini.
            while length - done > left {
                done += left;
                let p = at(done);
                out.push(if drawing {
                    PathStep::line_to(p)
                } else {
                    PathStep::move_to(p)
                });
                drawing = !drawing;
                left = if drawing { on } else { off };
            }
            left -= length - done;
            if drawing {
                out.push(PathStep::line_to(b));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dashes_alternate_along_the_line_and_carry_over_corners() {
        let steps = [
            PathStep::Move(0.0, 0.0),
            PathStep::Line(10.0, 0.0),
            PathStep::Line(10.0, 10.0),
        ];
        let dashed = dash(&steps, 3.0, 1.0);
        let figures = flatten(&dashed);
        let ends: Vec<(PointF, PointF)> = figures
            .iter()
            .map(|figure| (figure.points[0], *figure.points.last().unwrap()))
            .collect();
        let p = PointF::new;
        assert_eq!(
            ends,
            [
                (p(0.0, 0.0), p(3.0, 0.0)),
                (p(4.0, 0.0), p(7.0, 0.0)),
                // Melewati sudut: 2 di ruas pertama, 1 di ruas kedua.
                (p(8.0, 0.0), p(10.0, 1.0)),
                (p(10.0, 2.0), p(10.0, 5.0)),
                (p(10.0, 6.0), p(10.0, 9.0)),
            ]
        );
        assert_eq!(figures[2].points[1], p(10.0, 0.0));
        let drawn: f32 = flatten(&dashed)
            .iter()
            .flat_map(|figure| figure.points.windows(2).map(|w| distance(w[0], w[1])))
            .sum();
        assert!((drawn - 15.0).abs() < 1e-4, "{drawn}");
    }

    #[test]
    fn closed_figures_are_dashed_along_the_closing_edge_too() {
        let square = [
            PathStep::Move(0.0, 0.0),
            PathStep::Line(10.0, 0.0),
            PathStep::Line(10.0, 10.0),
            PathStep::Line(0.0, 10.0),
            PathStep::Close,
        ];
        let dashed = dash(&square, 5.0, 5.0);
        let figures = flatten(&dashed);
        assert_eq!(figures.len(), 4);
        assert!(figures.iter().all(|figure| !figure.closed));
        assert_eq!(figures[3].points[0], PointF::new(0.0, 10.0));
    }

    #[test]
    fn invalid_pattern_keeps_the_path_solid() {
        let steps = [PathStep::Move(0.0, 0.0), PathStep::Line(5.0, 0.0)];
        assert_eq!(dash(&steps, 0.0, 2.0), steps);
        assert_eq!(dash(&steps, 2.0, f32::NAN), steps);
    }

    fn square() -> Vec<PathStep> {
        vec![
            PathStep::Move(0.0, 0.0),
            PathStep::Line(10.0, 0.0),
            PathStep::Line(10.0, 10.0),
            PathStep::Line(0.0, 10.0),
            PathStep::Close,
        ]
    }

    #[test]
    fn flatten_splits_figures_and_keeps_closing() {
        let mut steps = square();
        steps.extend([PathStep::Move(20.0, 0.0), PathStep::Line(30.0, 0.0)]);
        let figures = flatten(&steps);
        assert_eq!(figures.len(), 2);
        assert!(figures[0].closed && !figures[1].closed);
        assert_eq!(figures[1].points.len(), 2);
    }

    #[test]
    fn curves_end_exactly_at_their_end_point() {
        let figures = flatten(&[
            PathStep::Move(0.0, 0.0),
            PathStep::Curve(0.0, 10.0, 10.0, 10.0, 10.0, 0.0),
        ]);
        let last = *figures[0].points.last().unwrap();
        assert!(distance(last, PointF::new(10.0, 0.0)) < 1e-4);
    }

    #[test]
    fn point_inside_and_near_edges() {
        let figure = &flatten(&square())[0];
        assert!(contains(figure, PointF::new(5.0, 5.0)));
        assert!(!contains(figure, PointF::new(15.0, 5.0)));
        let d = distance_to_polyline(PointF::new(5.0, 13.0), figure);
        assert!((d - 3.0).abs() < 1e-4);
        // Sisi penutup (kiri) ikut dihitung.
        let d = distance_to_polyline(PointF::new(-2.0, 5.0), figure);
        assert!((d - 2.0).abs() < 1e-4);
    }

    #[test]
    fn degenerate_segment_is_a_point() {
        let a = PointF::new(1.0, 1.0);
        assert!((distance_to_segment(PointF::new(4.0, 5.0), a, a) - 5.0).abs() < 1e-4);
    }
}
