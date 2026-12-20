//! Posisi karakter yang dihitung dari metrik cluster dan baris.
//!
//! Cadangan untuk Wine, yang belum mengimplementasikan hit testing DirectWrite. Windows
//! selalu memakai hit testing asli karena modul ini tidak mengenal teks kanan-ke-kiri.

use std::ops::Range;

use snipzy_core::geometry::{PointF, RectF};

/// Satu cluster: satu atau beberapa unit UTF-16 yang tampil sebagai satu bentuk.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cluster {
    pub units: u32,
    pub width: f32,
}

/// Satu baris hasil pelipatan.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Line {
    /// Jumlah unit, termasuk karakter baris baru di akhir.
    pub units: u32,
    /// Jumlah unit karakter baris baru.
    pub newline: u32,
    pub height: f32,
}

#[derive(Debug, Clone, Copy)]
struct Placed {
    start: u32,
    /// Akhir teks yang terlihat, tidak termasuk baris baru.
    end: u32,
    top: f32,
    height: f32,
}

#[derive(Debug, Clone)]
pub struct Grid {
    clusters: Vec<Cluster>,
    lines: Vec<Placed>,
}

impl Grid {
    pub fn new(clusters: Vec<Cluster>, lines: &[Line]) -> Self {
        let (mut start, mut top) = (0, 0.0);
        let lines = lines
            .iter()
            .map(|line| {
                let end = start + line.units.saturating_sub(line.newline);
                let placed = Placed {
                    start,
                    end,
                    top,
                    height: line.height,
                };
                start += line.units;
                top += line.height;
                placed
            })
            .collect();
        Self { clusters, lines }
    }

    pub fn caret(&self, unit: u32) -> RectF {
        let Some(line) = self.lines.iter().rev().find(|line| line.start <= unit) else {
            return RectF::default();
        };
        RectF::new(self.width(line.start..unit), line.top, 0.0, line.height)
    }

    pub fn unit_at(&self, p: PointF) -> u32 {
        let below = self.lines.iter().find(|line| p.y < line.top + line.height);
        let Some(line) = below.or(self.lines.last()) else {
            return 0;
        };
        let (mut unit, mut x) = (0, 0.0);
        for cluster in &self.clusters {
            if unit >= line.end {
                break;
            }
            if unit >= line.start {
                if p.x < x + cluster.width / 2.0 {
                    return unit;
                }
                x += cluster.width;
            }
            unit += cluster.units;
        }
        line.end
    }

    pub fn highlights(&self, range: Range<u32>) -> Vec<RectF> {
        self.lines
            .iter()
            .filter(|line| line.start < range.end && line.end >= range.start)
            .map(|line| {
                let from = range.start.max(line.start);
                let to = range.end.min(line.end);
                let x = self.width(line.start..from);
                RectF::new(x, line.top, self.width(from..to), line.height)
            })
            .filter(|rect| rect.width > 0.0)
            .collect()
    }

    fn width(&self, range: Range<u32>) -> f32 {
        let mut unit = 0;
        let mut width = 0.0;
        for cluster in &self.clusters {
            if range.contains(&unit) {
                width += cluster.width;
            }
            unit += cluster.units;
        }
        width
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// "ab👍\ncd" dengan lebar 10 per cluster.
    fn grid() -> Grid {
        let cluster = |units, width| Cluster { units, width };
        let clusters = vec![
            cluster(1, 10.0),
            cluster(1, 10.0),
            cluster(2, 10.0),
            cluster(1, 0.0),
            cluster(1, 10.0),
            cluster(1, 10.0),
        ];
        let lines = [
            Line {
                units: 5,
                newline: 1,
                height: 20.0,
            },
            Line {
                units: 2,
                newline: 0,
                height: 20.0,
            },
        ];
        Grid::new(clusters, &lines)
    }

    #[test]
    fn caret_moves_to_the_next_line_after_newline() {
        assert_eq!(grid().caret(4), RectF::new(30.0, 0.0, 0.0, 20.0));
        assert_eq!(grid().caret(5), RectF::new(0.0, 20.0, 0.0, 20.0));
        assert_eq!(grid().caret(7), RectF::new(20.0, 20.0, 0.0, 20.0));
    }

    #[test]
    fn clicks_snap_to_the_nearest_edge() {
        assert_eq!(grid().unit_at(PointF::new(4.0, 5.0)), 0);
        assert_eq!(grid().unit_at(PointF::new(6.0, 5.0)), 1);
        assert_eq!(grid().unit_at(PointF::new(900.0, 5.0)), 4);
        assert_eq!(grid().unit_at(PointF::new(900.0, 900.0)), 7);
        assert_eq!(grid().unit_at(PointF::new(-5.0, -5.0)), 0);
    }

    #[test]
    fn highlight_is_split_per_line() {
        let rects = grid().highlights(1..6);
        assert_eq!(
            rects,
            [
                RectF::new(10.0, 0.0, 20.0, 20.0),
                RectF::new(0.0, 20.0, 10.0, 20.0)
            ]
        );
    }
}
