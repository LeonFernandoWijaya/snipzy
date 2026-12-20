//! Pemilihan area layar: drag untuk area bebas, klik untuk satu window.

use crate::geometry::{Point, Rect};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    /// Menunggu. `highlight` adalah window yang akan diambil jika user mengklik.
    Hovering {
        highlight: Option<usize>,
    },
    Dragging {
        start: Point,
        current: Point,
    },
}

/// State pemilihan area di atas screenshot yang dibekukan.
#[derive(Debug, Clone)]
pub struct Picker {
    bounds: Rect,
    windows: Vec<Rect>,
    click_slop: u32,
    state: State,
}

impl Picker {
    /// `windows` berurutan dari yang paling depan. `click_slop` adalah jarak gerak
    /// (pixel) yang masih dianggap klik, bukan drag.
    #[must_use]
    pub fn new(bounds: Rect, windows: &[Rect], click_slop: u32) -> Self {
        let windows = windows
            .iter()
            .filter_map(|window| window.intersect(bounds))
            .collect();
        Self {
            bounds,
            windows,
            click_slop,
            state: State::Hovering { highlight: None },
        }
    }

    /// Area yang sedang disorot, jika ada.
    #[must_use]
    pub fn highlight(&self) -> Option<Rect> {
        match self.state {
            State::Hovering { highlight } => highlight.and_then(|i| self.windows.get(i)).copied(),
            State::Dragging { start, current } => self.region(start, current),
        }
    }

    /// `true` selama user menarik area.
    #[must_use]
    pub const fn is_dragging(&self) -> bool {
        matches!(self.state, State::Dragging { .. })
    }

    /// Pointer bergerak.
    pub fn pointer_moved(&mut self, p: Point) {
        match &mut self.state {
            State::Hovering { highlight } => {
                *highlight = self.windows.iter().position(|window| window.contains(p));
            }
            State::Dragging { current, .. } => *current = p,
        }
    }

    /// Tombol mouse ditekan.
    pub fn pointer_pressed(&mut self, p: Point) {
        self.state = State::Dragging {
            start: p,
            current: p,
        };
    }

    /// Tombol mouse dilepas. Mengembalikan area terpilih, `None` jika tidak ada.
    pub fn pointer_released(&mut self, p: Point) -> Option<Rect> {
        let State::Dragging { start, .. } = self.state else {
            return None;
        };
        self.state = State::Hovering { highlight: None };
        let moved = start.x.abs_diff(p.x).max(start.y.abs_diff(p.y));
        if moved > self.click_slop {
            return self.region(start, p);
        }
        self.pointer_moved(p);
        self.highlight()
    }

    /// Membatalkan drag tanpa menutup pemilihan, misalnya saat capture mouse hilang.
    pub fn cancel_drag(&mut self) {
        self.state = State::Hovering { highlight: None };
    }

    /// Menyorot window berikutnya, agar pemilihan bisa dilakukan dari keyboard.
    pub fn highlight_next(&mut self) {
        if let State::Hovering { highlight } = &mut self.state
            && !self.windows.is_empty()
        {
            *highlight = Some(highlight.map_or(0, |i| (i + 1) % self.windows.len()));
        }
    }

    fn region(&self, a: Point, b: Point) -> Option<Rect> {
        Rect::spanning(a, b).intersect(self.bounds)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BOUNDS: Rect = Rect::new(0, 0, 1000, 800);

    fn picker() -> Picker {
        let front = Rect::new(100, 100, 300, 300);
        let back = Rect::new(50, 50, 600, 600);
        Picker::new(BOUNDS, &[front, back], 4)
    }

    #[test]
    fn drag_selects_region_in_any_direction() {
        let mut p = picker();
        p.pointer_pressed(Point::new(500, 400));
        p.pointer_moved(Point::new(450, 380));
        assert!(p.is_dragging());
        assert_eq!(
            p.pointer_released(Point::new(200, 100)),
            Some(Rect::new(200, 100, 501, 401))
        );
    }

    #[test]
    fn click_selects_frontmost_window() {
        let mut p = picker();
        p.pointer_pressed(Point::new(150, 150));
        assert_eq!(
            p.pointer_released(Point::new(152, 151)),
            Some(Rect::new(100, 100, 300, 300))
        );
        p.pointer_pressed(Point::new(500, 500));
        assert_eq!(
            p.pointer_released(Point::new(500, 500)),
            Some(Rect::new(50, 50, 600, 600))
        );
    }

    #[test]
    fn click_on_bare_desktop_selects_nothing() {
        let mut p = picker();
        p.pointer_pressed(Point::new(900, 700));
        assert_eq!(p.pointer_released(Point::new(900, 700)), None);
        assert!(!p.is_dragging());
    }

    #[test]
    fn release_without_press_is_ignored() {
        assert_eq!(picker().pointer_released(Point::new(150, 150)), None);
    }

    #[test]
    fn region_is_clamped_to_the_screen() {
        let mut p = picker();
        p.pointer_pressed(Point::new(990, 790));
        assert_eq!(
            p.pointer_released(Point::new(5000, 5000)),
            Some(Rect::new(990, 790, 1000, 800))
        );
    }

    #[test]
    fn keyboard_cycles_through_windows() {
        let mut p = picker();
        p.highlight_next();
        assert_eq!(p.highlight(), Some(Rect::new(100, 100, 300, 300)));
        p.highlight_next();
        p.highlight_next();
        assert_eq!(p.highlight(), Some(Rect::new(100, 100, 300, 300)));
    }
}
