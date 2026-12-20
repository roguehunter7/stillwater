//! Shared palette, type, and small drawing helpers for Stillwater.

use macroquad::prelude::*;

// Deep water, warm light. Everything else is an accent.
pub const WATER_DEEP: Color = Color::from_hex(0x0a2629);
pub const WATER_MID: Color = Color::from_hex(0x113a3b);
pub const WATER_LIGHT: Color = Color::from_hex(0x1b4e4c);
pub const INK: Color = Color::from_hex(0x081f21);

pub const CREAM: Color = Color::from_hex(0xf4ead7);
pub const CREAM_SOFT: Color = Color::from_hex(0xe7dcc7);
pub const MUTED: Color = Color::from_hex(0xa9c0b5);
pub const MUTED_DIM: Color = Color::from_hex(0x7f9a90);

pub const GOLD: Color = Color::from_hex(0xf0c87c);
pub const GOLD_BRIGHT: Color = Color::from_hex(0xf9dfa8);
pub const GOLD_DEEP: Color = Color::from_hex(0xb98f4b);
pub const CORAL: Color = Color::from_hex(0xf08b63);
pub const CORAL_SOFT: Color = Color::from_hex(0xf4a98a);
pub const SAGE: Color = Color::from_hex(0x8fbf9a);
pub const PINK: Color = Color::from_hex(0xf3b7ad);

pub const PANEL: Color = Color::from_hex(0x0b2a2c);
pub const PANEL_EDGE: Color = Color::from_hex(0x2c5550);
pub const CARD: Color = Color::from_hex(0x0f3032);
pub const CARD_HOVER: Color = Color::from_hex(0x173e3e);
pub const CARD_EDGE: Color = Color::from_hex(0x2b504b);
pub const CARD_EDGE_HOVER: Color = Color::from_hex(0x4d7a6c);
pub const SHADOW: Color = Color::from_hex(0x061b1d);

pub fn alpha(color: Color, a: f32) -> Color {
    Color::new(color.r, color.g, color.b, color.a * a.clamp(0.0, 1.0))
}

pub fn mix(a: Color, b: Color, t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    Color::new(
        a.r + (b.r - a.r) * t,
        a.g + (b.g - a.g) * t,
        a.b + (b.b - a.b) * t,
        a.a + (b.a - a.a) * t,
    )
}

pub fn ease_out_cubic(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

pub fn ease_out_back(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    let c1 = 1.70158;
    let c3 = c1 + 1.0;
    1.0 + c3 * (t - 1.0).powi(3) + c1 * (t - 1.0).powi(2)
}

// --- Type ------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Face {
    Regular,
    Bold,
    Italic,
}

pub struct Fonts {
    regular: Font,
    bold: Font,
    italic: Font,
}

impl Fonts {
    pub fn load() -> Self {
        let load = |bytes: &[u8]| {
            load_ttf_font_from_bytes(bytes).expect("bundled Caladea font failed to load")
        };
        Self {
            regular: load(include_bytes!("../assets/fonts/Caladea-Regular.ttf")),
            bold: load(include_bytes!("../assets/fonts/Caladea-Bold.ttf")),
            italic: load(include_bytes!("../assets/fonts/Caladea-Italic.ttf")),
        }
    }

    pub fn font(&self, face: Face) -> &Font {
        match face {
            Face::Regular => &self.regular,
            Face::Bold => &self.bold,
            Face::Italic => &self.italic,
        }
    }
}

pub fn text_width(fonts: &Fonts, face: Face, content: &str, size: f32) -> f32 {
    measure_text(content, Some(fonts.font(face)), size.round() as u16, 1.0).width
}

/// Draw text anchored on its baseline; returns the drawn width.
pub fn text(
    fonts: &Fonts,
    face: Face,
    content: &str,
    x: f32,
    baseline_y: f32,
    size: f32,
    color: Color,
) -> f32 {
    let params = TextParams {
        font: Some(fonts.font(face)),
        font_size: size.round() as u16,
        font_scale: 1.0,
        font_scale_aspect: 1.0,
        rotation: 0.0,
        color,
    };
    draw_text_ex(content, x, baseline_y, params).width
}

/// Draw text right-aligned to `right_x` on the same baseline; returns width.
pub fn text_right(
    fonts: &Fonts,
    face: Face,
    content: &str,
    right_x: f32,
    baseline_y: f32,
    size: f32,
    color: Color,
) -> f32 {
    let width = text_width(fonts, face, content, size);
    text(
        fonts,
        face,
        content,
        right_x - width,
        baseline_y,
        size,
        color,
    );
    width
}

/// Draw text horizontally centered on `center_x`; returns width.
pub fn text_center(
    fonts: &Fonts,
    face: Face,
    content: &str,
    center_x: f32,
    baseline_y: f32,
    size: f32,
    color: Color,
) -> f32 {
    let width = text_width(fonts, face, content, size);
    text(
        fonts,
        face,
        content,
        center_x - width * 0.5,
        baseline_y,
        size,
        color,
    );
    width
}

/// Text over open water gets a soft dark shadow for contrast.
pub fn text_shadowed(
    fonts: &Fonts,
    face: Face,
    content: &str,
    x: f32,
    baseline_y: f32,
    size: f32,
    color: Color,
) -> f32 {
    text(
        fonts,
        face,
        content,
        x,
        baseline_y + 2.0,
        size,
        alpha(INK, 0.55),
    );
    text(fonts, face, content, x, baseline_y, size, color)
}

// --- Smooth primitives --------------------------------------------------------

/// A high-sided filled circle. Macroquad's `draw_circle` is a 20-gon, which
/// starts to read as a polygon at icon and panel sizes.
pub fn disc(x: f32, y: f32, radius: f32, color: Color) {
    draw_poly(x, y, 48, radius, 0.0, color);
}

/// A thin circle outline, smoothed with 64 segments.
pub fn ring(x: f32, y: f32, radius: f32, thickness: f32, color: Color) {
    let inner = (radius - thickness * 0.5).max(0.0);
    draw_arc(x, y, 64, inner, 0.0, thickness, 360.0, color);
}

/// A filled ellipse with true semi-axes `rx`/`ry` and rotation in degrees.
/// Macroquad's `draw_ellipse` only uses 20 segments and takes semi-axes under a
/// misleading name; this mesh version is smooth enough for koi and lily pads.
pub fn oval(x: f32, y: f32, rx: f32, ry: f32, rotation_deg: f32, color: Color) {
    const SIDES: usize = 44;
    let mut vertices = Vec::with_capacity(SIDES + 1);
    let mut indices = Vec::with_capacity(SIDES * 3);
    vertices.push(Vertex::new(x, y, 0.0, 0.5, 0.5, color));
    let rot = rotation_deg.to_radians();
    let (rot_sin, rot_cos) = rot.sin_cos();
    for i in 0..SIDES {
        let angle = i as f32 / SIDES as f32 * std::f32::consts::TAU;
        let (sin, cos) = angle.sin_cos();
        let px = rx * cos;
        let py = ry * sin;
        let wx = x + px * rot_cos - py * rot_sin;
        let wy = y + px * rot_sin + py * rot_cos;
        vertices.push(Vertex::new(
            wx,
            wy,
            0.0,
            cos * 0.5 + 0.5,
            sin * 0.5 + 0.5,
            color,
        ));
    }
    for i in 0..SIDES {
        let next = (i + 1) % SIDES;
        indices.extend_from_slice(&[0, (i + 1) as u16, (next + 1) as u16]);
    }
    let mesh = Mesh {
        vertices,
        indices,
        texture: None,
    };
    draw_mesh(&mesh);
}

// --- Opaque rounded panels --------------------------------------------------

/// Filled rounded rectangle. Intended for opaque colors: the corner discs
/// and edge rectangles overlap, which is invisible for opaque fills.
pub fn fill_round_rect(x: f32, y: f32, w: f32, h: f32, radius: f32, color: Color) {
    let r = radius.clamp(0.0, w * 0.5).min(h * 0.5);
    if r <= 0.0 {
        draw_rectangle(x, y, w, h, color);
        return;
    }
    draw_rectangle(x + r, y, w - 2.0 * r, h, color);
    draw_rectangle(x, y + r, w, h - 2.0 * r, color);
    disc(x + r, y + r, r, color);
    disc(x + w - r, y + r, r, color);
    disc(x + r, y + h - r, r, color);
    disc(x + w - r, y + h - r, r, color);
}

/// Rounded panel with a border: border color underneath, fill inset on top.
#[allow(clippy::too_many_arguments)]
pub fn rounded_panel(
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    radius: f32,
    fill: Color,
    border: Color,
    thickness: f32,
) {
    fill_round_rect(x, y, w, h, radius, border);
    fill_round_rect(
        x + thickness,
        y + thickness,
        w - 2.0 * thickness,
        h - 2.0 * thickness,
        (radius - thickness).max(0.0),
        fill,
    );
}

pub fn rounded_shadow(x: f32, y: f32, w: f32, h: f32, radius: f32) {
    fill_round_rect(x, y + 5.0, w, h, radius, SHADOW);
}
