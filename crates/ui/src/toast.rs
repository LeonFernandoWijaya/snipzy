//! Pesan singkat di atas preview, dengan latar kaca buram dari gambar di belakangnya.

use std::time::{Duration, Instant};

use snipzy_core::geometry::{Point, PointF, Rect, Size, round, to_f32};
use snipzy_win32::Result;
use snipzy_win32::canvas::Painter;
use snipzy_win32::surface::Surface;
use snipzy_win32::text::{Align, Font, TextEngine, Weight};

use crate::icons;
use crate::theme::{FROST_ALPHA, Metrics, TOAST_ERROR, TOAST_INFO, TRANSITION, Theme, size};

/// Jenis pesan.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Info,
    Error,
}

#[derive(Debug)]
pub struct Toast {
    text: String,
    tone: Tone,
    shown_at: Instant,
}

impl Toast {
    pub fn new(text: String, tone: Tone) -> Self {
        Self {
            text,
            tone,
            shown_at: Instant::now(),
        }
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    fn lifetime(&self) -> Duration {
        match self.tone {
            Tone::Info => TOAST_INFO,
            Tone::Error => TOAST_ERROR,
        }
    }

    /// Waktu sampai toast mulai memudar.
    pub fn until_fade(&self, now: Instant) -> Duration {
        (self.shown_at + self.lifetime()).saturating_duration_since(now)
    }

    pub fn is_over(&self, now: Instant) -> bool {
        now.duration_since(self.shown_at) >= self.lifetime() + TRANSITION
    }

    /// Apakah toast sedang muncul atau memudar, sehingga butuh gambar ulang tiap frame.
    pub fn is_animating(&self, now: Instant) -> bool {
        now.duration_since(self.shown_at) < TRANSITION || self.until_fade(now).is_zero()
    }

    fn opacity(&self, now: Instant) -> f32 {
        let age = now.duration_since(self.shown_at);
        let length = TRANSITION.as_secs_f32();
        let appearing = age.as_secs_f32() / length;
        let leaving = age.saturating_sub(self.lifetime()).as_secs_f32() / length;
        appearing.min(1.0 - leaving).clamp(0.0, 1.0)
    }

    /// Menggambar di bagian bawah tengah `surface`, yang sudah berisi preview.
    pub fn paint(
        &self,
        surface: &mut Surface,
        painter: &Painter,
        engine: &TextEngine,
        theme: &Theme,
        m: Metrics,
        animate: bool,
    ) -> Result<()> {
        let view = Rect::from_size(surface.size());
        let opacity = if animate {
            self.opacity(Instant::now())
        } else {
            1.0
        };
        let font = Font {
            size: m.font(size::FONT_BODY),
            weight: Weight::Regular,
        };
        let icon_side = m.font(size::ICON);
        let padding = m.px(14.0);
        let gap = m.px(8.0);
        let room = view.to_f32().width - m.px(48.0) - padding * 2.0 - icon_side - gap;
        let layout = engine.layout(&self.text, font, Align::Start, room)?;
        let text = layout.size();

        let width = padding * 2.0 + icon_side + gap + text.width;
        let height = (text.height + m.px(18.0)).max(m.px(36.0));
        let pill = Size::new(
            u32::try_from(round(width)).unwrap_or(1),
            u32::try_from(round(height)).unwrap_or(1),
        );
        let left = (view.right - round(width)) / 2;
        let top = view.bottom - round(height) - m.whole(20.0);
        let area = Rect::from_size(pill).offset(left, top);
        if area.intersect(view) != Some(area) {
            return Ok(()); // window terlalu kecil
        }

        let blur = u32::try_from(m.whole(9.0)).unwrap_or(1);
        let tint = [theme.frost.b, theme.frost.g, theme.frost.r];
        let glass = surface
            .crop(area)
            .and_then(|below| below.frosted(Rect::from_size(pill), blur, tint, FROST_ALPHA));
        painter.draw_over(surface, Point::default(), |canvas| {
            let rect = area.to_f32();
            let radius = m.px(18.0).min(rect.height / 2.0);
            canvas.shadow(rect, radius, m.px(10.0), theme.shadow.faded(opacity));
            if let Some(glass) = &glass {
                canvas.fill_round_bitmap(rect, radius, glass, opacity);
            }
            canvas.stroke_round(rect, radius, m.px(1.0), theme.rim.faded(opacity));

            let color = theme.text.faded(opacity);
            let center = PointF::new(rect.x + padding + icon_side / 2.0, rect.center().y);
            let icon = match self.tone {
                Tone::Info => icons::CHECK,
                Tone::Error => icons::WARNING,
            };
            icons::draw(
                canvas,
                icon,
                center,
                icon_side,
                m.px(size::ICON_STROKE),
                color,
            );
            let origin = PointF::new(
                rect.x + padding + icon_side + gap,
                rect.y + (rect.height - text.height) / 2.0,
            );
            canvas.text(&layout, snap(origin), color);
        })
    }
}

/// Membulatkan posisi teks ke pixel agar hurufnya tajam.
pub fn snap(p: PointF) -> PointF {
    PointF::new(to_f32(round(p.x)), to_f32(round(p.y)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toast_fades_in_stays_then_fades_out() {
        let toast = Toast::new("x".into(), Tone::Info);
        let at = |offset: Duration| toast.shown_at + offset;
        assert!(toast.opacity(at(Duration::ZERO)) < 0.01);
        assert!((toast.opacity(at(TRANSITION)) - 1.0).abs() < 0.01);
        assert!(!toast.is_animating(at(TRANSITION)));
        assert!(toast.is_animating(at(TOAST_INFO)));
        assert!(!toast.is_over(at(TOAST_INFO)));
        assert!(toast.is_over(at(TOAST_INFO + TRANSITION)));
        assert!(toast.opacity(at(TOAST_INFO + TRANSITION)) < 0.01);
    }
}
