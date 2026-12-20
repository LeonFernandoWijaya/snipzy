//! Overlay pemilihan area di atas layar yang dibekukan.

use snipzy_core::bitmap::Bitmap;
use snipzy_core::geometry::{Point, PointF, Rect, Size, SizeF, round, to_i32};
use snipzy_core::picker::Picker;
use snipzy_win32::Result;
use snipzy_win32::canvas::{Color, Painter};
use snipzy_win32::capture::Shot;
use snipzy_win32::text::{Align, Font, TextEngine, TextLayout, Weight};
use snipzy_win32::window::{
    Cursor, Event, Handler, Key, KeyPress, Kind, Paint, Proxy, Target, Window,
};

use crate::main_window::Message;
use crate::strings::Strings;
use crate::theme::{Metrics, OVERLAY_FROST, OVERLAY_FROST_ALPHA, OVERLAY_TEXT, size};
use crate::toast::snap;

const WHITE: Color = OVERLAY_TEXT;

/// Petunjuk di bagian atas layar.
struct Hint {
    glass: Bitmap,
    area: Rect,
    text: TextLayout,
}

pub struct Overlay {
    shot: Shot,
    picker: Picker,
    main: Proxy<Message>,
    painter: Painter,
    engine: TextEngine,
    strings: Strings,
    accent: Color,
    metrics: Metrics,
    hint: Option<Hint>,
    /// Area yang terakhir digambar berbeda dari latar, untuk dihapus di frame berikutnya.
    drawn: Rect,
    /// Sorotan terakhir dipilih lewat Tab, bukan karena pointer kebetulan di atasnya.
    chosen_by_key: bool,
    finished: bool,
}

impl Overlay {
    /// Menampilkan overlay. Hasilnya dikirim ke `main` sebagai [`Message::Picked`] atau
    /// [`Message::PickCancelled`].
    pub fn open(
        shot: Shot,
        main: Proxy<Message>,
        engine: &TextEngine,
        strings: Strings,
        accent: Color,
        metrics: Metrics,
    ) -> Result<Window<()>> {
        let bounds = shot.bounds;
        let engine = engine.clone();
        let window = Window::create("Snipzy", Kind::Overlay, bounds, |window: &Window<()>| {
            let slop = u32::try_from(metrics.whole(4.0)).unwrap_or(4);
            let picker = Picker::new(Rect::from_size(bounds.size()), &shot.windows, slop);
            let mut overlay = Self {
                shot,
                picker,
                main,
                painter: Painter::new()?,
                engine,
                strings,
                accent,
                metrics,
                hint: None,
                drawn: Rect::default(),
                chosen_by_key: false,
                finished: false,
            };
            overlay.hint = overlay.build_hint(window.pointer(Target::Root))?;
            overlay.picker.pointer_moved(window.pointer(Target::Root));
            overlay.drawn = overlay.dirty_area();
            window.disable_transitions();
            window.set_cursor(Cursor::Cross);
            Ok(overlay)
        })?;
        window.show(false);
        Ok(window)
    }

    fn monitor_at(&self, p: Point) -> Rect {
        let whole = Rect::from_size(self.shot.bounds.size());
        self.shot
            .monitors
            .iter()
            .copied()
            .find(|m| m.contains(p))
            .unwrap_or(whole)
    }

    fn build_hint(&self, pointer: Point) -> Result<Option<Hint>> {
        let m = self.metrics;
        let monitor = self.monitor_at(pointer);
        let font = Font {
            size: m.font(size::FONT_BODY),
            weight: Weight::Regular,
        };
        let room = monitor.to_f32().width - m.px(96.0);
        let text =
            self.engine
                .layout(self.strings.get("overlay.hint"), font, Align::Center, room)?;
        // Layout rata tengah selebar `room`; buat ulang selebar isinya agar kacanya pas.
        let SizeF { width, height } = text.size();
        let text = self.engine.layout(
            self.strings.get("overlay.hint"),
            font,
            Align::Center,
            width.ceil() + 1.0,
        )?;

        let (w, h) = (round(width + m.px(36.0)), round(height + m.px(20.0)));
        let left = monitor.left + (to_i32(monitor.width()) - w) / 2;
        let top = monitor.top + m.whole(28.0);
        let area = Rect::new(left, top, left + w, top + h);
        let tint = [OVERLAY_FROST.b, OVERLAY_FROST.g, OVERLAY_FROST.r];
        let blur = u32::try_from(m.whole(12.0)).unwrap_or(1);
        let glass = self.shot.surface.crop(area).and_then(|below| {
            below.frosted(
                Rect::from_size(below.size()),
                blur,
                tint,
                OVERLAY_FROST_ALPHA,
            )
        });
        Ok(glass.map(|glass| Hint { glass, area, text }))
    }

    /// Petunjuk disembunyikan saat drag agar tidak menutupi area yang dipilih.
    fn visible_hint(&self) -> Option<&Hint> {
        self.hint.as_ref().filter(|_| !self.picker.is_dragging())
    }

    /// Label ukuran, di dalam area jika di luar tidak ada ruang.
    fn label_area(&self, selection: Rect) -> Rect {
        let m = self.metrics;
        let size = Size::new(
            u32::try_from(round(m.font(104.0))).unwrap_or(1),
            u32::try_from(round(m.font(18.0) + m.px(8.0))).unwrap_or(1),
        );
        let gap = m.whole(8.0);
        let height = to_i32(size.height);
        let anchor = Point::new(selection.left, selection.top);
        let monitor = self.monitor_at(anchor);
        let above = selection.top - gap - height;
        let top = if above >= monitor.top {
            above
        } else {
            selection.top + gap
        };
        let inset = if above >= monitor.top { 0 } else { gap };
        Rect::from_size(size)
            .offset(selection.left + inset, top)
            .fit_inside(monitor)
    }

    /// Semua area yang tampil berbeda dari latar gelap.
    fn dirty_area(&self) -> Rect {
        let hint = self
            .visible_hint()
            .map_or(Rect::default(), |hint| hint.area.inflate(2));
        let selection = self
            .picker
            .highlight()
            .map_or(Rect::default(), |selection| {
                let border = selection.inflate(self.metrics.whole(4.0));
                border.union(self.label_area(selection).inflate(2))
            });
        hint.union(selection)
    }

    fn refresh(&mut self, window: &Window<()>) {
        let dirty = self.dirty_area();
        if dirty != self.drawn || self.picker.is_dragging() {
            window.invalidate(Target::Root, Some(dirty));
            window.invalidate(Target::Root, Some(self.drawn));
            self.drawn = dirty;
        }
    }

    fn finish(&mut self, area: Option<Rect>) {
        if std::mem::replace(&mut self.finished, true) {
            return;
        }
        let image = area.and_then(|area| self.shot.surface.crop(area));
        self.main
            .send(image.map_or(Message::PickCancelled, Message::Picked));
    }

    fn size_text(&self, selection: Rect, width: f32) -> Result<TextLayout> {
        let (w, h) = (
            selection.width().to_string(),
            selection.height().to_string(),
        );
        let text = self
            .strings
            .with("overlay.size", &[("width", &w), ("height", &h)]);
        let font = Font {
            size: self.metrics.font(size::FONT_BODY),
            weight: Weight::SemiBold,
        };
        self.engine.layout(&text, font, Align::Center, width)
    }

    fn try_paint(&self, paint: &mut Paint<'_>) -> Result<()> {
        let m = self.metrics;
        let origin = Point::new(paint.area.left, paint.area.top);
        let selection = self.picker.highlight();
        paint
            .surface
            .draw_surface_dimmed(&self.shot.surface, origin);
        if let Some(selection) = selection {
            paint
                .surface
                .draw_surface_area(&self.shot.surface, origin, selection);
        }
        let label = match selection {
            Some(selection) => {
                let area = self.label_area(selection).to_f32();
                Some((self.size_text(selection, area.width)?, area))
            }
            None => None,
        };
        self.painter.draw_over(paint.surface, origin, |canvas| {
            if let Some(selection) = selection {
                let border = selection.to_f32();
                canvas.stroke_round(border.inflate(m.px(3.0)), 0.0, m.px(1.0), WHITE.faded(0.9));
                canvas.stroke_round(border.inflate(m.px(2.0)), 0.0, m.px(2.0), self.accent);
            }
            if let Some((text, area)) = &label {
                let glass = Color::new(OVERLAY_FROST, 0.88);
                canvas.fill_round(*area, m.px(6.0), glass);
                let y = area.y + (area.height - text.size().height) / 2.0;
                canvas.text(text, snap(PointF::new(area.x, y)), WHITE);
            }
            if let Some(hint) = self.visible_hint() {
                let area = hint.area.to_f32();
                let radius = area.height.min(m.px(40.0)) / 2.0;
                canvas.fill_round_bitmap(area, radius, &hint.glass, 1.0);
                canvas.stroke_round(area, radius, m.px(1.0), WHITE.faded(0.22));
                let text = hint.text.size();
                let x = area.x + (area.width - text.width.ceil() - 1.0) / 2.0;
                let y = area.y + (area.height - text.height) / 2.0;
                canvas.text(&hint.text, snap(PointF::new(x, y)), WHITE);
            }
        })
    }
}

impl Handler<()> for Overlay {
    fn event(&mut self, window: &Window<()>, event: Event<()>) {
        match event {
            Event::PointerMoved { at, .. } => {
                self.chosen_by_key = false;
                self.picker.pointer_moved(at);
                self.refresh(window);
            }
            Event::PointerPressed { at, .. } => {
                self.picker.pointer_pressed(at);
                self.refresh(window);
            }
            Event::PointerReleased { at, .. } => {
                let picked = self.picker.pointer_released(at);
                self.refresh(window);
                if picked.is_some() {
                    self.finish(picked);
                }
            }
            Event::PointerCancelled => {
                self.picker.cancel_drag();
                self.refresh(window);
            }
            Event::SecondaryClicked | Event::CloseRequested => self.finish(None),
            _ => {}
        }
    }

    fn key(&mut self, window: &Window<()>, press: KeyPress) -> bool {
        match press.key {
            Key::Escape => self.finish(None),
            Key::Tab => {
                self.picker.highlight_next();
                self.chosen_by_key = true;
                self.refresh(window);
            }
            Key::Enter => {
                // Window yang dipilih lewat Tab, atau seluruh monitor tempat pointer berada.
                let monitor = self.monitor_at(window.pointer(Target::Root));
                let chosen = self.picker.highlight().filter(|_| self.chosen_by_key);
                self.finish(Some(chosen.unwrap_or(monitor)));
            }
            _ => return false,
        }
        true
    }

    fn paint(&mut self, _: &Window<()>, paint: &mut Paint<'_>) {
        if let Err(error) = self.try_paint(paint) {
            tracing::error!(
                error = &error as &dyn std::error::Error,
                "overlay gagal digambar"
            );
        }
    }
}
