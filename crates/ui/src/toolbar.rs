//! Toolbar kaca di bagian atas window: tata letak, keadaan, dan tampilannya.
//!
//! Baris atas berisi perintah dan alat. Baris bawah berisi pilihan gaya untuk alat atau
//! anotasi yang sedang dipilih, dan selalu ada selama ada gambar agar preview tidak
//! melompat saat alat diganti.

use std::time::Duration;

use snipzy_core::editor::{Panel, Tool};
use snipzy_core::geometry::{Point, PointF, Rect, RectF, Size, round, to_i32};
use snipzy_core::mark::{Family, shape_path};
use snipzy_core::style::{Fill, FontSize, Heads, Rgb, ShapeKind, Swatch, Thickness};
use snipzy_win32::Result;
use snipzy_win32::canvas::{Canvas, Color, Painter, Pen};
use snipzy_win32::text::{Align, Font, TextEngine, TextLayout, Weight};
use snipzy_win32::window::{ControlId, ControlState, Paint, Target, Window};

use crate::icons::{self, Icon};
use crate::strings::Strings;
use crate::theme::{Metrics, TRANSITION, Theme, size};
use crate::toast::snap;

pub const NEW: ControlId = ControlId(100);
pub const UNDO: ControlId = ControlId(102);
pub const REDO: ControlId = ControlId(103);
const FIRST_SWATCH: u16 = 110;
pub const CUSTOM: ControlId = ControlId(118);
pub const SMALLER: ControlId = ControlId(120);
pub const LARGER: ControlId = ControlId(121);
pub const SHAPE: ControlId = ControlId(122);
pub const FILL: ControlId = ControlId(123);
pub const WIDTH: ControlId = ControlId(124);
pub const HEADS: ControlId = ControlId(125);
pub const DASHED: ControlId = ControlId(126);
pub const COPY: ControlId = ControlId(130);
pub const SAVE: ControlId = ControlId(131);
const FIRST_TOOL: u16 = 150;

/// Alat yang diwakili sebuah tombol, jika ada.
pub fn tool_of(id: ControlId) -> Option<Tool> {
    let index = id.0.checked_sub(FIRST_TOOL)?;
    Tool::ALL.get(usize::from(index)).copied()
}

fn tool_buttons() -> impl Iterator<Item = (ControlId, Tool)> {
    (FIRST_TOOL..).map(ControlId).zip(Tool::ALL)
}

/// Warna yang diwakili sebuah tombol, jika ada.
pub fn swatch_of(id: ControlId) -> Option<Swatch> {
    let index = id.0.checked_sub(FIRST_SWATCH)?;
    Swatch::ALL.get(usize::from(index)).copied()
}

fn swatch_buttons() -> impl Iterator<Item = (ControlId, Swatch)> {
    (FIRST_SWATCH..).map(ControlId).zip(Swatch::ALL)
}

/// Keadaan aplikasi yang memengaruhi toolbar.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Model {
    pub has_image: bool,
    pub tool: Tool,
    /// Pilihan gaya yang relevan, `None` jika tidak ada.
    pub panel: Option<Panel>,
    pub can_undo: bool,
    pub can_redo: bool,
}

/// Lebar teks tombol dalam pixel fisik.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct Labels {
    new: i32,
    copy: i32,
    save: i32,
    size: i32,
}

/// Satu tempat di baris bawah.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Slot {
    Control(ControlId),
    Swatches,
    SizeLabel,
    Gap,
    Hint(&'static str),
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
struct Arrangement {
    panel: Rect,
    /// Baris bawah, `None` jika belum ada gambar.
    strip: Option<Rect>,
    /// Sisa area di bawah toolbar.
    canvas: Rect,
    controls: Vec<(ControlId, Option<Rect>)>,
    size_label: Option<Rect>,
    hint: Option<(Rect, &'static str)>,
    /// Hanya ikon, karena window terlalu sempit untuk teks.
    compact: bool,
}

/// Transisi hover satu tombol.
#[derive(Debug, Clone, Copy)]
struct Fade {
    id: ControlId,
    value: f32,
    inside: bool,
}

#[derive(Debug)]
pub struct Toolbar {
    strings: Strings,
    model: Model,
    arrangement: Arrangement,
    fades: Vec<Fade>,
}

/// Semua tombol sesuai urutan Tab.
fn all_controls() -> Vec<ControlId> {
    let mut ids = vec![NEW];
    ids.extend(tool_buttons().map(|(id, _)| id));
    ids.extend([UNDO, REDO, SHAPE, FILL, HEADS]);
    ids.extend(swatch_buttons().map(|(id, _)| id));
    ids.extend([CUSTOM, WIDTH, DASHED, SMALLER, LARGER, COPY, SAVE]);
    ids
}

impl Toolbar {
    /// Membuat semua tombol. Urutannya menjadi urutan Tab.
    pub fn new<M: Send + 'static>(window: &Window<M>, strings: Strings) -> Result<Self> {
        for id in all_controls() {
            window.add_button(id)?;
        }
        let text = |key| strings.get(key);
        window.set_label(NEW, text("new.label"), text("new.tip"));
        window.set_label(UNDO, text("undo.label"), text("undo.tip"));
        window.set_label(REDO, text("redo.label"), text("redo.tip"));
        window.set_label(COPY, text("copy.label"), text("copy.tip"));
        window.set_label(SAVE, text("save.label"), text("save.tip"));
        let toolbar = Self {
            strings,
            model: Model::default(),
            arrangement: Arrangement::default(),
            fades: Vec::new(),
        };
        toolbar.sync_controls(window);
        Ok(toolbar)
    }

    /// Area untuk preview.
    pub const fn canvas_area(&self) -> Rect {
        self.arrangement.canvas
    }

    /// Menerapkan keadaan baru. Tidak melakukan apa pun jika tidak ada yang berubah.
    pub fn update<M: Send + 'static>(
        &mut self,
        window: &Window<M>,
        model: Model,
        engine: &TextEngine,
        m: Metrics,
    ) {
        if model == self.model {
            return;
        }
        let moved = row(&model) != row(&self.model);
        self.model = model;
        self.sync_controls(window);
        if moved {
            self.arrange(window, engine, m);
        }
        window.invalidate_all();
    }

    fn sync_controls<M: Send + 'static>(&self, window: &Window<M>) {
        let Model {
            has_image,
            tool,
            panel,
            can_undo,
            can_redo,
        } = self.model;
        let strings = self.strings;
        let size = panel.map(|p| p.size);
        for (id, enabled) in [
            (COPY, has_image),
            (SAVE, has_image),
            (UNDO, can_undo),
            (REDO, can_redo),
            (SMALLER, size.is_some_and(|s| s.smaller().is_some())),
            (LARGER, size.is_some_and(|s| s.larger().is_some())),
        ] {
            window.set_enabled(id, enabled);
        }
        for (id, button) in tool_buttons() {
            window.set_enabled(id, has_image);
            let (name, tip) = tool_text(button);
            let (name, tip) = (strings.get(name), strings.get(tip));
            let label = if button == tool && has_image {
                strings.with("tool.active", &[("name", name)])
            } else {
                name.to_owned()
            };
            window.set_label(id, &label, tip);
        }

        let panel = panel.unwrap_or_else(|| default_panel(Family::Text));
        let px = panel.size.px().to_string();
        let smaller = strings.with("smaller.label", &[("size", &px)]);
        let larger = strings.with("larger.label", &[("size", &px)]);
        window.set_label(SMALLER, &smaller, strings.get("smaller.tip"));
        window.set_label(LARGER, &larger, strings.get("larger.tip"));
        for (id, swatch) in swatch_buttons() {
            let color = strings.get(color_name(swatch));
            let key = if panel.color == swatch.rgb() {
                "color.selected"
            } else {
                "color.label"
            };
            window.set_label(id, &strings.with(key, &[("color", color)]), color);
        }
        let custom = if Swatch::of(panel.color).is_none() {
            "custom.selected"
        } else {
            "custom.label"
        };
        window.set_label(CUSTOM, strings.get(custom), strings.get("custom.tip"));
        let menus = [
            (
                SHAPE,
                "shape_menu.label",
                "shape_menu.tip",
                shape_name(panel.shape),
            ),
            (
                FILL,
                "fill_menu.label",
                "fill_menu.tip",
                fill_name(panel.fill),
            ),
            (
                WIDTH,
                "width_menu.label",
                "width_menu.tip",
                width_name(panel.width),
            ),
            (
                HEADS,
                "heads_menu.label",
                "heads_menu.tip",
                heads_name(panel.heads),
            ),
        ];
        for (id, key, tip, value) in menus {
            let label = strings.with(key, &[("name", strings.get(value))]);
            window.set_label(id, &label, strings.get(tip));
        }
        let dashed = if panel.dashed {
            "dashed.active"
        } else {
            "dashed.label"
        };
        window.set_label(DASHED, strings.get(dashed), strings.get("dashed.tip"));
    }

    /// Menghitung ulang tata letak dan memindahkan tombol.
    pub fn arrange<M: Send + 'static>(
        &mut self,
        window: &Window<M>,
        engine: &TextEngine,
        m: Metrics,
    ) {
        let width = |text: &str| {
            let layout = engine.layout(text, button_font(m), Align::Start, f32::MAX);
            layout.map_or(0, |layout| round(layout.size().width.ceil()))
        };
        let labels = Labels {
            new: width(self.strings.get("new.label")),
            copy: width(self.strings.get("copy.label")),
            save: width(self.strings.get("save.label")),
            size: width("000"),
        };
        let client = window.size(Target::Root);
        let row = row(&self.model);
        self.arrangement = arrange(client, m, labels, row.as_deref());
        for (id, bounds) in &self.arrangement.controls {
            window.place(*id, *bounds);
        }
    }

    // ----- Hover -----

    /// Pointer masuk atau keluar dari tombol. `true` jika transisi perlu dijalankan.
    pub fn hover(&mut self, id: ControlId, inside: bool, animate: bool) -> bool {
        let index = self
            .fades
            .iter()
            .position(|fade| fade.id == id)
            .unwrap_or_else(|| {
                self.fades.push(Fade {
                    id,
                    value: 0.0,
                    inside,
                });
                self.fades.len() - 1
            });
        self.fades[index].inside = inside;
        if !animate {
            self.fades[index].value = if inside { 1.0 } else { 0.0 };
        }
        animate
    }

    /// Memajukan transisi. Mengembalikan tombol yang perlu digambar ulang.
    pub fn advance(&mut self, elapsed: Duration) -> Vec<ControlId> {
        let step = elapsed.as_secs_f32() / TRANSITION.as_secs_f32();
        let mut changed = Vec::new();
        for fade in &mut self.fades {
            let target = if fade.inside { 1.0 } else { 0.0 };
            if (fade.value - target).abs() > f32::EPSILON {
                let direction = if fade.inside { step } else { -step };
                fade.value = (fade.value + direction).clamp(0.0, 1.0);
                changed.push(fade.id);
            }
        }
        self.fades.retain(|fade| fade.inside || fade.value > 0.0);
        changed
    }

    fn hover_amount(&self, id: ControlId) -> f32 {
        self.fades
            .iter()
            .find(|fade| fade.id == id)
            .map_or(0.0, |fade| fade.value)
    }

    // ----- Gambar -----

    /// Latar window: kaca toolbar, angka ukuran, dan petunjuk.
    pub fn paint_background(
        &self,
        paint: &mut Paint<'_>,
        painter: &Painter,
        engine: &TextEngine,
        theme: &Theme,
        m: Metrics,
    ) -> Result<()> {
        let size_text = self.model.panel.map(|panel| panel.size);
        let label = match (size_text, self.arrangement.size_label) {
            (Some(size), Some(area)) => Some((size_layout(engine, size, area, m)?, area)),
            _ => None,
        };
        let hint = self
            .arrangement
            .hint
            .map(|(area, key)| {
                let font = button_font(m);
                let width = area.to_f32().width;
                engine
                    .layout(self.strings.get(key), font, Align::Start, width)
                    .map(|layout| (layout, area))
            })
            .transpose()?;
        painter.draw(
            paint.surface,
            Point::new(paint.area.left, paint.area.top),
            |canvas| {
                canvas.clear(theme.base);
                let radius = m.px(size::RADIUS_PANEL);
                let panels = [Some(self.arrangement.panel), self.arrangement.strip];
                for panel in panels.into_iter().flatten() {
                    let panel = panel.to_f32();
                    canvas.fill_round(panel, radius, theme.panel);
                    canvas.stroke_round(panel, radius, m.px(1.0), theme.rim);
                }
                if let Some((layout, area)) = &label {
                    let area = area.to_f32();
                    let y = area.y + (area.height - layout.size().height) / 2.0;
                    canvas.text(layout, snap(PointF::new(area.x, y)), theme.text);
                }
                if let Some((layout, area)) = &hint {
                    let area = area.to_f32();
                    let y = area.y + (area.height - layout.size().height).max(0.0) / 2.0;
                    canvas.clipped(area, |canvas| {
                        canvas.text(layout, snap(PointF::new(area.x, y)), theme.text_muted);
                    });
                }
            },
        )
    }

    /// Satu tombol.
    pub fn paint_control(
        &self,
        id: ControlId,
        paint: &mut Paint<'_>,
        painter: &Painter,
        engine: &TextEngine,
        theme: &Theme,
        m: Metrics,
    ) -> Result<()> {
        let (icon, label) = face(id);
        let label = label.filter(|_| id == NEW || !self.arrangement.compact);
        let layout = label
            .map(|key| {
                engine.layout(
                    self.strings.get(key),
                    button_font(m),
                    Align::Start,
                    f32::MAX,
                )
            })
            .transpose()?;
        let state = paint.state;
        let rect = Rect::from_size(paint.size).to_f32();
        let hover = self.hover_amount(id);
        let panel = self
            .model
            .panel
            .unwrap_or_else(|| default_panel(Family::Text));
        painter.draw(paint.surface, Point::default(), |canvas| {
            // Sama persis dengan yang ada di belakang tombol, karena isi buffer menggantikan
            // (bukan melapisi) pixel window.
            canvas.clear(theme.base);
            canvas.fill_rect(rect, theme.panel);

            let radius = m.px(size::RADIUS_CONTROL);
            let mut color = theme.text;
            if let Some(swatch) = swatch_of(id) {
                let selected = panel.color == swatch.rgb();
                paint_swatch(canvas, rect, swatch.rgb(), selected, hover, theme, m);
            } else if id == CUSTOM && Swatch::of(panel.color).is_none() {
                paint_swatch(canvas, rect, panel.color, true, hover, theme, m);
            } else {
                if id == NEW {
                    canvas.fill_round(rect, radius, theme.accent);
                    color = theme.on_accent;
                }
                let active = self.model.has_image
                    && (tool_of(id).is_some_and(|tool| tool == self.model.tool)
                        || (id == DASHED && panel.dashed));
                if active {
                    // Aktif ditandai bentuk (garis bawah), bukan hanya warna.
                    canvas.fill_round(rect, radius, theme.hover);
                    let width = rect.width * 0.45;
                    let bar = RectF::new(
                        rect.center().x - width / 2.0,
                        rect.bottom() - m.px(4.0),
                        width,
                        m.px(2.5),
                    );
                    canvas.fill_round(bar, m.px(1.25), theme.accent);
                }
                let overlay = if state.pressed {
                    theme.pressed
                } else {
                    theme.hover.faded(hover)
                };
                canvas.fill_round(rect, radius, overlay);
                if state.disabled {
                    color = color.faded(0.38);
                }
                match id {
                    SHAPE | FILL | WIDTH | HEADS => {
                        paint_dropdown(canvas, rect, id, &panel, color, m);
                    }
                    CUSTOM => {
                        let center = rect.center();
                        let radius = m.px(8.0);
                        canvas.stroke_circle(center, radius, m.px(1.0), color.faded(0.7));
                        icons::draw(canvas, icons::PLUS, center, m.px(13.0), m.px(1.5), color);
                    }
                    _ => {
                        if let Some(icon) = icon {
                            paint_face(canvas, rect, icon, layout.as_ref(), color, m);
                        }
                    }
                }
            }
            paint_focus(canvas, rect, state, theme, id == NEW, m);
        })
    }
}

/// Lingkaran warna; yang dipilih diberi cincin dan tanda centang.
fn paint_swatch(
    canvas: &Canvas<'_>,
    rect: RectF,
    rgb: Rgb,
    selected: bool,
    hover: f32,
    theme: &Theme,
    m: Metrics,
) {
    let center = rect.center();
    let radius = m.px(8.0) + m.px(1.0) * hover;
    canvas.fill_circle(center, radius, Color::opaque(rgb));
    // Garis tepi menjaga warna putih dan hitam tetap terlihat di kaca terang dan gelap.
    canvas.stroke_circle(center, radius, m.px(1.0), theme.text.faded(0.45));
    if selected {
        canvas.stroke_circle(center, radius + m.px(2.5), m.px(1.75), theme.text);
        let check = Color::opaque(rgb.readable_text());
        icons::draw(canvas, icons::CHECK, center, m.px(12.0), m.px(1.75), check);
    }
}

/// Tombol menu: contoh pilihan sekarang di kiri, tanda menu di kanan.
fn paint_dropdown(
    canvas: &Canvas<'_>,
    rect: RectF,
    id: ControlId,
    panel: &Panel,
    color: Color,
    m: Metrics,
) {
    let chevron = m.px(size::CHEVRON);
    let side = m.font(size::ICON);
    let stroke = m.px(size::ICON_STROKE);
    let left = rect.x + (rect.width - side - chevron) / 2.0;
    let icon = RectF::new(left, rect.center().y - side / 2.0, side, side);
    let center = icon.center();
    match id {
        SHAPE => {
            let area = icon.inflate(-m.px(2.0));
            let pen = Pen {
                width: stroke,
                color,
                dashed: false,
            };
            canvas.path(&shape_path(panel.shape, area), None, Some(pen));
        }
        FILL => {
            let area = icon.inflate(-m.px(2.5));
            let radius = m.px(3.0);
            match panel.fill {
                Fill::Outline => {}
                Fill::Tinted => canvas.fill_round(area, radius, color.faded(0.35)),
                Fill::Solid => canvas.fill_round(area, radius, color),
            }
            canvas.stroke_round(area, radius, stroke, color);
        }
        WIDTH => {
            let index = Thickness::ALL
                .iter()
                .position(|w| *w == panel.width)
                .unwrap_or(2);
            let thickness = m.px([1.0, 2.0, 3.0, 4.5, 6.5][index]);
            let bar = RectF::new(icon.x, center.y - thickness / 2.0, side, thickness);
            canvas.fill_round(bar, thickness / 2.0, color);
        }
        _ => {
            let glyph = match panel.heads {
                Heads::None => icons::LINE,
                Heads::End => icons::ARROW_RIGHT,
                Heads::Both => icons::ARROW_BOTH,
            };
            icons::draw(canvas, glyph, center, side, stroke, color);
        }
    }
    let at = PointF::new(icon.right() + chevron / 2.0, rect.center().y);
    icons::draw(canvas, icons::CHEVRON, at, chevron, stroke, color);
}

fn size_layout(engine: &TextEngine, size: FontSize, area: Rect, m: Metrics) -> Result<TextLayout> {
    let width = area.to_f32().width;
    engine.layout(&size.px().to_string(), button_font(m), Align::Center, width)
}

fn face(id: ControlId) -> (Option<Icon>, Option<&'static str>) {
    if let Some(tool) = tool_of(id) {
        return (Some(tool_icon(tool)), None);
    }
    match id {
        NEW => (Some(icons::SNIP), Some("new.label")),
        UNDO => (Some(icons::UNDO), None),
        REDO => (Some(icons::REDO), None),
        SMALLER => (Some(icons::MINUS), None),
        LARGER => (Some(icons::PLUS), None),
        DASHED => (Some(icons::DASHED), None),
        COPY => (Some(icons::COPY), Some("copy.label")),
        SAVE => (Some(icons::SAVE), Some("save.label")),
        _ => (None, None),
    }
}

const fn tool_icon(tool: Tool) -> Icon {
    match tool {
        Tool::Select => icons::SELECT,
        Tool::Pen => icons::PEN,
        Tool::Highlighter => icons::HIGHLIGHTER,
        Tool::Text => icons::TEXT,
        Tool::Shape => icons::SHAPES,
        Tool::Line => icons::ARROW,
        Tool::Step => icons::STEP,
        Tool::Pixelate => icons::PIXELATE,
        Tool::Eraser => icons::ERASER,
    }
}

/// Nama dan tooltip alat.
pub const fn tool_text(tool: Tool) -> (&'static str, &'static str) {
    match tool {
        Tool::Select => ("select.label", "select.tip"),
        Tool::Pen => ("pen.label", "pen.tip"),
        Tool::Highlighter => ("highlighter.label", "highlighter.tip"),
        Tool::Text => ("text.label", "text.tip"),
        Tool::Shape => ("shape.label", "shape.tip"),
        Tool::Line => ("line.label", "line.tip"),
        Tool::Step => ("step.label", "step.tip"),
        Tool::Pixelate => ("pixelate.label", "pixelate.tip"),
        Tool::Eraser => ("eraser.label", "eraser.tip"),
    }
}

pub const fn shape_name(kind: ShapeKind) -> &'static str {
    match kind {
        ShapeKind::Rectangle => "kind.rectangle",
        ShapeKind::RoundedRectangle => "kind.rounded_rectangle",
        ShapeKind::Ellipse => "kind.ellipse",
        ShapeKind::Triangle => "kind.triangle",
        ShapeKind::RightTriangle => "kind.right_triangle",
        ShapeKind::Diamond => "kind.diamond",
        ShapeKind::Parallelogram => "kind.parallelogram",
        ShapeKind::Pentagon => "kind.pentagon",
        ShapeKind::Hexagon => "kind.hexagon",
        ShapeKind::Octagon => "kind.octagon",
        ShapeKind::Star => "kind.star",
        ShapeKind::Callout => "kind.callout",
    }
}

pub const fn fill_name(fill: Fill) -> &'static str {
    match fill {
        Fill::Outline => "fill.outline",
        Fill::Tinted => "fill.tinted",
        Fill::Solid => "fill.solid",
    }
}

pub const fn width_name(width: Thickness) -> &'static str {
    match width {
        Thickness::ExtraThin => "width.extra_thin",
        Thickness::Thin => "width.thin",
        Thickness::Medium => "width.medium",
        Thickness::Thick => "width.thick",
        Thickness::ExtraThick => "width.extra_thick",
    }
}

pub const fn heads_name(heads: Heads) -> &'static str {
    match heads {
        Heads::None => "heads.none",
        Heads::End => "heads.end",
        Heads::Both => "heads.both",
    }
}

const fn color_name(swatch: Swatch) -> &'static str {
    match swatch {
        Swatch::Red => "color.red",
        Swatch::Orange => "color.orange",
        Swatch::Yellow => "color.yellow",
        Swatch::Green => "color.green",
        Swatch::Blue => "color.blue",
        Swatch::Purple => "color.purple",
        Swatch::Black => "color.black",
        Swatch::White => "color.white",
    }
}

/// Gaya bawaan, hanya untuk label tombol yang sedang tersembunyi.
fn default_panel(family: Family) -> Panel {
    let styles = snipzy_core::style::Styles::default();
    Panel {
        family,
        color: styles.color,
        width: styles.width,
        size: styles.text_size,
        shape: styles.shape,
        fill: styles.fill,
        dashed: styles.dashed,
        heads: styles.heads,
    }
}

fn paint_face(
    canvas: &Canvas<'_>,
    rect: RectF,
    icon: Icon,
    label: Option<&TextLayout>,
    color: Color,
    m: Metrics,
) {
    let side = m.font(size::ICON);
    let stroke = m.px(size::ICON_STROKE);
    let Some(label) = label else {
        icons::draw(canvas, icon, rect.center(), side, stroke, color);
        return;
    };
    let left = rect.x + m.px(10.0);
    icons::draw(
        canvas,
        icon,
        PointF::new(left + side / 2.0, rect.center().y),
        side,
        stroke,
        color,
    );
    let y = rect.y + (rect.height - label.size().height) / 2.0;
    canvas.text(label, snap(PointF::new(left + side + m.px(6.0), y)), color);
}

fn paint_focus(
    canvas: &Canvas<'_>,
    rect: RectF,
    state: ControlState,
    theme: &Theme,
    on_accent: bool,
    m: Metrics,
) {
    if state.focus_ring {
        let color = if on_accent {
            theme.on_accent
        } else {
            theme.text
        };
        let inset = if on_accent { m.px(2.0) } else { 0.0 };
        let radius = m.px(size::RADIUS_CONTROL) - inset;
        canvas.stroke_round(rect.inflate(-inset), radius, m.px(size::FOCUS_RING), color);
    }
}

fn button_font(m: Metrics) -> Font {
    Font {
        size: m.font(size::FONT_BODY),
        weight: Weight::Regular,
    }
}

/// Baris bawah, `None` jika belum ada gambar.
fn row(model: &Model) -> Option<Vec<Slot>> {
    model.has_image.then(|| slots(model))
}

/// Isi baris bawah untuk keadaan ini.
fn slots(model: &Model) -> Vec<Slot> {
    use Slot::{Control, Gap, Hint, SizeLabel, Swatches};
    let Some(panel) = model.panel else {
        let hint = match model.tool {
            Tool::Eraser => "hint.eraser",
            _ => "hint.select",
        };
        return vec![Hint(hint)];
    };
    let colors = [Swatches, Control(CUSTOM)];
    let sizes = [Gap, Control(SMALLER), SizeLabel, Control(LARGER)];
    let lines = [Gap, Control(WIDTH), Control(DASHED)];
    let mut row = Vec::new();
    match panel.family {
        Family::Pixelate => row.push(Hint("hint.pixelate")),
        Family::Pen | Family::Highlighter => {
            row.extend(colors);
            row.extend([Gap, Control(WIDTH)]);
        }
        Family::Text | Family::Step => {
            row.extend(colors);
            row.extend(sizes);
        }
        Family::Shape => {
            row.extend([Control(SHAPE), Control(FILL), Gap]);
            row.extend(colors);
            row.extend(lines);
        }
        Family::Line => {
            row.extend([Control(HEADS), Gap]);
            row.extend(colors);
            row.extend(lines);
        }
    }
    row
}

/// Menyusun kedua baris. Jika teks tombol tidak muat, tombol menjadi ikon saja; jika itu
/// pun tidak muat, tidak ada yang ditampilkan daripada bertumpuk.
fn arrange(client: Size, m: Metrics, labels: Labels, row: Option<&[Slot]>) -> Arrangement {
    arrange_with(client, m, labels, row, false)
        .or_else(|| arrange_with(client, m, labels, row, true))
        .unwrap_or_else(|| Arrangement {
            controls: all_controls().into_iter().map(|id| (id, None)).collect(),
            ..Arrangement::default()
        })
}

/// `None` jika tombol tidak muat.
fn arrange_with(
    client: Size,
    m: Metrics,
    labels: Labels,
    row: Option<&[Slot]>,
    compact: bool,
) -> Option<Arrangement> {
    let margin = m.whole(size::MARGIN);
    let padding = m.whole(size::PANEL_PADDING);
    let gap = m.whole(size::GAP);
    let height = m.control_height();
    let (width, bottom) = (to_i32(client.width), to_i32(client.height));
    let panel = Rect::new(margin, gap, width - margin, gap + height + padding * 2);
    let top = panel.top + padding;

    let labelled = |text: i32| round(m.px(26.0) + m.font(size::ICON)) + text;
    let optional = |text: i32| if compact { height } else { labelled(text) };
    let mut placed: Vec<(ControlId, Rect)> = Vec::new();

    let mut left = panel.left + padding;
    let mut put = |id: ControlId, width: i32, after: i32, left: &mut i32| {
        placed.push((id, Rect::new(*left, top, *left + width, top + height)));
        *left += width + after;
    };
    put(NEW, labelled(labels.new), gap * 3, &mut left);
    for (id, _) in tool_buttons() {
        put(id, height, 0, &mut left);
    }
    left += gap * 3;
    put(UNDO, height, 0, &mut left);
    put(REDO, height, 0, &mut left);
    let mut right = panel.right - padding;
    for (id, width) in [(SAVE, optional(labels.save)), (COPY, optional(labels.copy))] {
        placed.push((id, Rect::new(right - width, top, right, top + height)));
        right -= width + gap;
    }
    if left + gap > right + gap {
        return None;
    }

    let mut strip = None;
    let mut size_label = None;
    let mut hint = None;
    let mut canvas_top = panel.bottom;
    if let Some(row) = row {
        let area = Rect::new(
            panel.left,
            panel.bottom + gap,
            panel.right,
            panel.bottom + gap + height + padding * 2,
        );
        let top = area.top + padding;
        let swatch = m.whole(size::SWATCH);
        let mut x = area.left + padding;
        let end = area.right - padding;
        let take = |x: &mut i32, width: i32| {
            let rect = Rect::new(*x, top, *x + width, top + height);
            *x += width;
            rect
        };
        for slot in row {
            match *slot {
                Slot::Control(id) => {
                    let width = match id {
                        SHAPE | FILL | WIDTH | HEADS => height + m.whole(size::CHEVRON),
                        CUSTOM => swatch,
                        _ => height,
                    };
                    placed.push((id, take(&mut x, width)));
                }
                Slot::Swatches => {
                    for (id, _) in swatch_buttons() {
                        placed.push((id, take(&mut x, swatch)));
                    }
                }
                Slot::SizeLabel => size_label = Some(take(&mut x, labels.size)),
                Slot::Gap => x += gap * 3,
                Slot::Hint(key) => {
                    let room = (end - x).max(0);
                    hint = Some((take(&mut x, room), key));
                }
            }
        }
        if x > end {
            return None;
        }
        strip = Some(area);
        canvas_top = area.bottom;
    }

    let controls = all_controls()
        .into_iter()
        .map(|id| {
            let rect = placed.iter().find(|(p, _)| *p == id).map(|(_, r)| *r);
            (id, rect)
        })
        .collect();
    let canvas = Rect::new(0, canvas_top, width, bottom.max(canvas_top + 1));
    Some(Arrangement {
        panel,
        strip,
        canvas,
        controls,
        size_label,
        hint,
        compact,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const LABELS: Labels = Labels {
        new: 30,
        copy: 32,
        save: 48,
        size: 24,
    };

    fn overlaps(arrangement: &Arrangement) -> bool {
        let mut rects: Vec<Rect> = arrangement
            .controls
            .iter()
            .filter_map(|(_, r)| *r)
            .collect();
        rects.extend(arrangement.size_label);
        rects
            .iter()
            .enumerate()
            .any(|(i, a)| rects[i + 1..].iter().any(|b| a.intersect(*b).is_some()))
    }

    fn models() -> Vec<Model> {
        let mut models = vec![
            Model::default(),
            Model {
                has_image: true,
                ..Model::default()
            },
        ];
        for family in [
            Family::Pen,
            Family::Highlighter,
            Family::Text,
            Family::Shape,
            Family::Line,
            Family::Step,
            Family::Pixelate,
        ] {
            models.push(Model {
                has_image: true,
                panel: Some(default_panel(family)),
                ..Model::default()
            });
        }
        models
    }

    #[test]
    fn controls_never_overlap_or_leave_their_row() {
        for width in (320..2400).step_by(7) {
            for (scale, text_scale) in [(1.0, 1.0), (1.5, 1.0), (2.0, 1.5), (1.0, 2.25)] {
                let m = Metrics::new(scale, text_scale);
                let client = Size::new(width, 700);
                for model in models() {
                    let row = model.has_image.then(|| slots(&model));
                    let result = arrange(client, m, LABELS, row.as_deref());
                    assert!(!overlaps(&result), "{width} {scale} {text_scale} {model:?}");
                    for rect in result.controls.iter().filter_map(|(_, r)| *r) {
                        let inside = [Some(result.panel), result.strip]
                            .into_iter()
                            .flatten()
                            .any(|panel| rect.intersect(panel) == Some(rect));
                        assert!(inside, "{width} {scale} {text_scale} {model:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn smallest_window_shows_every_tool_and_every_style_option() {
        // Ukuran minimum window utama di 100% dan dengan teks sistem diperbesar.
        for (width, text_scale) in [(640, 1.0), (1024, 2.25)] {
            let m = Metrics::new(1.0, text_scale);
            for model in models().into_iter().filter(|m| m.has_image) {
                let row = slots(&model);
                let result = arrange(Size::new(width, 600), m, LABELS, Some(&row));
                let shown = |id: ControlId| {
                    result
                        .controls
                        .iter()
                        .any(|(control, rect)| *control == id && rect.is_some())
                };
                assert!(tool_buttons().all(|(id, _)| shown(id)), "{model:?}");
                assert!(shown(UNDO) && shown(COPY) && shown(SAVE));
                for slot in &row {
                    if let Slot::Control(id) = slot {
                        assert!(shown(*id), "{id:?} {model:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn style_row_keeps_the_same_height_for_every_tool() {
        let m = Metrics::new(1.0, 1.0);
        let canvases: Vec<Rect> = models()
            .into_iter()
            .filter(|m| m.has_image)
            .map(|model| {
                let row = slots(&model);
                arrange(Size::new(1000, 600), m, LABELS, Some(&row)).canvas
            })
            .collect();
        assert!(canvases.windows(2).all(|pair| pair[0] == pair[1]));
    }

    #[test]
    fn narrow_window_drops_labels_before_hiding_anything() {
        let m = Metrics::new(1.0, 1.0);
        let text = models()
            .into_iter()
            .find(|model| model.panel.is_some_and(|p| p.family == Family::Text))
            .unwrap();
        let row = slots(&text);
        assert!(!arrange(Size::new(1100, 600), m, LABELS, Some(&row)).compact);
        let narrow = arrange(Size::new(640, 600), m, LABELS, Some(&row));
        assert!(narrow.compact);
        assert!(narrow.size_label.is_some());
    }

    #[test]
    fn style_row_appears_with_the_first_image_even_if_its_content_is_unchanged() {
        // Regresi: alat Pilih tanpa gambar dan dengan gambar sama-sama berisi petunjuk,
        // sehingga baris bawah dulu tidak pernah disusun saat screenshot pertama dibuka.
        let before = Model::default();
        let after = Model {
            has_image: true,
            ..before
        };
        assert_eq!(slots(&before), slots(&after));
        assert_ne!(row(&before), row(&after));
    }

    #[test]
    fn hover_fades_both_ways_and_settles() {
        let strings = Strings::new(snipzy_core::settings::Language::English);
        let mut toolbar = Toolbar {
            strings,
            model: Model::default(),
            arrangement: Arrangement::default(),
            fades: Vec::new(),
        };
        assert!(toolbar.hover(NEW, true, true));
        toolbar.advance(TRANSITION / 2);
        assert!((toolbar.hover_amount(NEW) - 0.5).abs() < 0.01);
        toolbar.advance(TRANSITION);
        assert_eq!(toolbar.advance(TRANSITION), Vec::new());
        toolbar.hover(NEW, false, true);
        toolbar.advance(TRANSITION);
        assert!(toolbar.hover_amount(NEW).abs() < f32::EPSILON);
        assert_eq!(toolbar.advance(TRANSITION), Vec::new());
    }

    #[test]
    fn each_button_maps_back_to_its_color_or_tool() {
        for (id, swatch) in swatch_buttons() {
            assert_eq!(swatch_of(id), Some(swatch));
            assert_eq!(tool_of(id), None);
        }
        for (id, tool) in tool_buttons() {
            assert_eq!(tool_of(id), Some(tool));
            assert_eq!(swatch_of(id), None);
        }
        assert_eq!(swatch_of(CUSTOM), None);
        assert_eq!(swatch_of(SMALLER), None);
        let ids = all_controls();
        let unique: std::collections::BTreeSet<u16> = ids.iter().map(|id| id.0).collect();
        assert_eq!(unique.len(), ids.len(), "id tombol tidak boleh kembar");
    }
}
