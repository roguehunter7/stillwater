//! The living pond: water, koi, lily pads, treats, ripples, and small joys.

use crate::theme::*;
use stillwater_core::{
    Game, LILY_FLOW_BONUS, PELLET_LIFETIME, breed_for_koi, format_amount, name_for_koi,
};
// Explicit imports win over macroquad's built-in colors of the same name.
use crate::theme::{GOLD, PINK};
use crate::ui::Layout;
use macroquad::prelude::*;
use std::f32::consts::{PI, TAU};

const KOI_VARIANTS: usize = 6;
const MOTE_COUNT: usize = 26;
const MAX_FOOD: usize = 18;
const FOOD_NOTICE_DELAY: f32 = 0.16;
// Generous, so a treat dropped almost anywhere gets noticed by a koi.
const FOOD_NOTICE_RADIUS: f32 = 720.0;

// --- Backdrop ---------------------------------------------------------------

const BG_VERTEX: &str = r#"#version 100
attribute vec3 position;
attribute vec2 texcoord;
varying vec2 uv;
uniform mat4 Model;
uniform mat4 Projection;
void main() {
    gl_Position = Projection * Model * vec4(position, 1.0);
    uv = texcoord;
}
"#;

const BG_FRAGMENT: &str = r#"#version 100
precision highp float;
varying vec2 uv;
uniform vec2 u_res;
uniform float u_time;

float hash(vec2 p) {
    return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453123);
}

float noise(vec2 p) {
    vec2 i = floor(p);
    vec2 f = fract(p);
    vec2 u = f * f * (3.0 - 2.0 * f);
    return mix(
        mix(hash(i), hash(i + vec2(1.0, 0.0)), u.x),
        mix(hash(i + vec2(0.0, 1.0)), hash(i + vec2(1.0, 1.0)), u.x),
        u.y
    );
}

float fbm(vec2 p) {
    float value = 0.0;
    float amp = 0.5;
    for (int i = 0; i < 4; i++) {
        value += amp * noise(p);
        p = p * 2.03 + vec2(17.1, 9.2);
        amp *= 0.5;
    }
    return value;
}

void main() {
    vec2 p = (uv - 0.5) * vec2(u_res.x / u_res.y, 1.0);
    float t = u_time;

    // Deep jade water, darker toward the edges.
    float depth = smoothstep(-0.15, 0.9, length(p - vec2(0.05, 0.1)));
    vec3 deep = vec3(0.027, 0.118, 0.133);
    vec3 mid = vec3(0.063, 0.216, 0.220);
    vec3 col = mix(mid, deep, depth * 0.92);

    // Late-afternoon warmth spilling in from the upper left.
    float warm = smoothstep(1.0, 0.0, length(p - vec2(-0.62, -0.42)));
    col += vec3(0.22, 0.15, 0.065) * warm * 0.6;

    // Slow, warped caustic light on the water.
    vec2 q = p * 2.3;
    float warp = fbm(q * 0.75 + vec2(t * 0.032, -t * 0.024));
    vec2 cq = q + vec2(warp * 1.5, fbm(q * 0.65 - t * 0.028) * 1.25);
    float c1 = fbm(cq + vec2(t * 0.040, t * 0.028));
    float c2 = fbm(cq * 1.9 - vec2(t * 0.030, t * 0.018));
    float caustic = pow(smoothstep(0.40, 0.82, c1 * 0.64 + c2 * 0.36), 2.2);
    col += vec3(0.40, 0.60, 0.46) * caustic * (0.09 + 0.11 * warm);

    // A broad, soft pool of light drifting near the warm corner.
    vec2 light_pos = vec2(-0.28 + sin(t * 0.05) * 0.12, -0.22 + cos(t * 0.04) * 0.07);
    float pool = smoothstep(0.62, 0.0, length(p - light_pos));
    col += vec3(0.11, 0.18, 0.13) * pool * 0.5;

    // Faint shimmer lines near the top of the water.
    float ripple = sin((p.x * 6.0 + sin(p.y * 7.0 + t * 0.22) * 0.55 + t * 0.10) * 2.0);
    col += vec3(0.34, 0.5, 0.42) * smoothstep(0.94, 1.0, ripple) * 0.03 * smoothstep(0.35, -0.55, p.y);

    // Vignette and a whisper of grain to stop banding.
    float vig = smoothstep(1.08, 0.28, length(p) * 1.04);
    col *= mix(0.60, 1.0, vig);
    float grain = (hash(gl_FragCoord.xy + floor(t * 24.0)) - 0.5) / 255.0;
    col += grain * 2.4;

    gl_FragColor = vec4(clamp(col, 0.0, 1.0), 1.0);
}
"#;

pub struct Backdrop {
    material: Option<Material>,
}

impl Backdrop {
    pub fn load() -> Self {
        let material = load_material(
            ShaderSource::Glsl {
                vertex: BG_VERTEX,
                fragment: BG_FRAGMENT,
            },
            MaterialParams {
                uniforms: vec![
                    UniformDesc::new("u_res", UniformType::Float2),
                    UniformDesc::new("u_time", UniformType::Float1),
                ],
                ..Default::default()
            },
        )
        .ok();
        Self { material }
    }

    /// `time` is the already-calm-scaled backdrop clock from the caller, so
    /// toggling calm motion slows the water without snapping its phase.
    pub fn draw(&self, w: f32, h: f32, time: f32) {
        if let Some(material) = &self.material {
            material.set_uniform("u_res", vec2(w, h));
            material.set_uniform("u_time", time);
            gl_use_material(material);
            draw_rectangle(0.0, 0.0, w, h, WHITE);
            gl_use_default_material();
            return;
        }
        // Fallback if the shader cannot be compiled on this GPU: layered
        // translucent washes still give a calm, deep-water mood.
        draw_rectangle(0.0, 0.0, w, h, WATER_DEEP);
        let drift = (time * 0.05).sin();
        disc(w * 0.22, h * 0.18, h * 0.72, alpha(WATER_LIGHT, 0.22));
        disc(
            w * 0.70 + drift * 20.0,
            h * 0.55,
            h * 0.62,
            alpha(WATER_MID, 0.4),
        );
        disc(w * 0.48, h * 0.86, h * 0.5, alpha(WATER_LIGHT, 0.10));
        oval(
            w * 0.2,
            h * 0.12,
            w * 0.275,
            h * 0.14,
            18.0,
            alpha(GOLD, 0.05),
        );
    }
}

// --- Small deterministic RNG ------------------------------------------------

struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed.max(1))
    }

    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn unit(&mut self) -> f32 {
        (self.next_u64() >> 40) as f32 / (1u64 << 24) as f32
    }

    fn range(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * self.unit()
    }
}

// --- Entities ----------------------------------------------------------------

#[derive(Clone, Copy)]
struct Koi {
    pos: Vec2,
    heading: f32,
    speed: f32,
    cruise: f32,
    size: f32,
    variant: usize,
    phase: f32,
    wander: f32,
    spawn_age: f32,
    happy: f32,
    ripple_timer: f32,
}

#[derive(Clone, Copy)]
struct Lily {
    norm: Vec2,
    radius: f32,
    rotation: f32,
    phase: f32,
    shade: usize,
    has_flower: bool,
    flower_tint: usize,
    spawn_age: f32,
}

#[derive(Clone, Copy)]
struct Food {
    pos: Vec2,
    value: f64,
    age: f32,
    phase: f32,
}

#[derive(Clone, Copy)]
struct Ripple {
    pos: Vec2,
    age: f32,
    delay: f32,
    life: f32,
    from: f32,
    to: f32,
    width: f32,
    strength: f32,
}

#[derive(Clone, Copy)]
struct Sparkle {
    pos: Vec2,
    vel: Vec2,
    age: f32,
    life: f32,
    size: f32,
    color: Color,
}

#[derive(Clone, Copy)]
struct Petal {
    pos: Vec2,
    vel: Vec2,
    rotation: f32,
    spin: f32,
    age: f32,
    life: f32,
    size: f32,
    color: Color,
}

#[derive(Clone)]
struct Popup {
    pos: Vec2,
    text: String,
    age: f32,
    life: f32,
    size: f32,
    color: Color,
}

#[derive(Clone, Copy)]
struct Mote {
    pos: Vec2,
    vel: Vec2,
    phase: f32,
    size: f32,
}

// --- Koi palettes ------------------------------------------------------------

struct KoiPalette {
    body: Color,
    patch: Color,
    patch2: Color,
    fin: Color,
}

const KOI_PALETTES: [KoiPalette; KOI_VARIANTS] = [
    // Kohaku: ivory with vermilion patches.
    KoiPalette {
        body: Color::from_hex(0xf7efe2),
        patch: Color::from_hex(0xee7a4c),
        patch2: Color::from_hex(0xe4653a),
        fin: Color::from_hex(0xf3c6ae),
    },
    // Ogon: warm gold.
    KoiPalette {
        body: Color::from_hex(0xf1c36c),
        patch: Color::from_hex(0xffe3aa),
        patch2: Color::from_hex(0xe6ac54),
        fin: Color::from_hex(0xf6dba6),
    },
    // Showa: ivory, ink, and coral.
    KoiPalette {
        body: Color::from_hex(0xf3ead9),
        patch: Color::from_hex(0x243c3c),
        patch2: Color::from_hex(0xea693f),
        fin: Color::from_hex(0xdbcbb8),
    },
    // Sanke: ivory, coral, and a little ink.
    KoiPalette {
        body: Color::from_hex(0xf6eee2),
        patch: Color::from_hex(0xef7c50),
        patch2: Color::from_hex(0x2c4645),
        fin: Color::from_hex(0xf2d5c2),
    },
    // Tancho: ivory with a single coral crown.
    KoiPalette {
        body: Color::from_hex(0xf8f1e5),
        patch: Color::from_hex(0xe95f3b),
        patch2: Color::from_hex(0xf4b28e),
        fin: Color::from_hex(0xf3d5c4),
    },
    // Asagi: pale blue-grey with a touch of coral.
    KoiPalette {
        body: Color::from_hex(0xbdd9d5),
        patch: Color::from_hex(0xf0936c),
        patch2: Color::from_hex(0x94bdbb),
        fin: Color::from_hex(0xd9ede8),
    },
];

#[derive(Clone, Copy)]
struct Patch {
    lx: f32,
    ly: f32,
    rx: f32,
    ry: f32,
    rot: f32,
}

const fn patch(lx: f32, ly: f32, rx: f32, ry: f32, rot: f32) -> Patch {
    Patch {
        lx,
        ly,
        rx,
        ry,
        rot,
    }
}

const KOHALU_PATCHES: &[Patch] = &[
    patch(-0.30, 0.02, 0.42, 0.30, 0.15),
    patch(0.36, -0.08, 0.22, 0.20, -0.20),
    patch(-0.02, -0.26, 0.18, 0.11, 0.10),
];
const OGON_PATCHES: &[Patch] = &[
    patch(-0.12, -0.14, 0.52, 0.22, 0.06),
    patch(0.42, 0.12, 0.22, 0.16, -0.25),
];
const SHOWA_PATCHES: &[Patch] = &[
    patch(-0.34, 0.00, 0.36, 0.30, 0.20),
    patch(0.28, -0.06, 0.26, 0.22, -0.15),
    patch(0.00, -0.27, 0.20, 0.11, 0.10),
];
const SANKE_PATCHES: &[Patch] = &[
    patch(-0.30, 0.04, 0.40, 0.29, 0.15),
    patch(0.34, -0.10, 0.20, 0.18, -0.20),
    patch(-0.02, -0.26, 0.16, 0.10, 0.10),
];
const TANCHO_PATCHES: &[Patch] = &[patch(0.60, 0.00, 0.16, 0.21, 0.0)];
const ASAGI_PATCHES: &[Patch] = &[
    patch(0.15, 0.16, 0.32, 0.18, 0.08),
    patch(-0.30, -0.08, 0.36, 0.24, -0.10),
];

fn patches_for(variant: usize) -> &'static [Patch] {
    match variant % KOI_VARIANTS {
        0 => KOHALU_PATCHES,
        1 => OGON_PATCHES,
        2 => SHOWA_PATCHES,
        3 => SANKE_PATCHES,
        4 => TANCHO_PATCHES,
        _ => ASAGI_PATCHES,
    }
}

// --- Geometry helpers --------------------------------------------------------

fn wrap_angle(angle: f32) -> f32 {
    let mut a = angle;
    while a > PI {
        a -= TAU;
    }
    while a < -PI {
        a += TAU;
    }
    a
}

fn to_world(origin: Vec2, heading: f32, lx: f32, ly: f32) -> Vec2 {
    let (sin, cos) = heading.sin_cos();
    origin + vec2(lx * cos - ly * sin, lx * sin + ly * cos)
}

fn lily_pos(norm: Vec2, play: Rect) -> Vec2 {
    vec2(play.x + norm.x * play.w, play.y + norm.y * play.h)
}

fn outside_hud(pos: Vec2, hud: Rect, pad: f32) -> bool {
    pos.x > hud.x + hud.w + pad || pos.y > hud.y + hud.h + pad
}

// --- Effects helpers ---------------------------------------------------------

impl Pond {
    fn ripple_burst(&mut self, pos: Vec2, strength: f32, calm: bool, wide: bool) {
        let rings = if calm { 1 } else { 2 };
        for i in 0..rings {
            self.ripples.push(Ripple {
                pos,
                age: 0.0,
                delay: i as f32 * 0.10,
                life: 1.0 + i as f32 * 0.35,
                from: 7.0 + i as f32 * 3.0,
                to: if wide {
                    48.0 + i as f32 * 16.0
                } else {
                    30.0 + i as f32 * 8.0
                },
                width: 1.8 - i as f32 * 0.5,
                strength: strength * (0.82 - i as f32 * 0.24),
            });
        }
    }

    fn spawn_sparkles(&mut self, pos: Vec2, count: usize, calm: bool) {
        let n = if calm { (count / 2).max(2) } else { count };
        for _ in 0..n {
            let angle = self.rng.range(0.0, TAU);
            let speed = self.rng.range(10.0, 36.0);
            self.sparkles.push(Sparkle {
                pos: pos + vec2(self.rng.range(-6.0, 6.0), self.rng.range(-6.0, 6.0)),
                vel: vec2(angle.cos() * speed, angle.sin() * speed - 9.0),
                age: 0.0,
                life: self.rng.range(0.55, 1.05),
                size: self.rng.range(2.0, 4.2),
                color: if self.rng.unit() < 0.7 {
                    GOLD_BRIGHT
                } else {
                    CREAM
                },
            });
        }
    }

    fn spawn_petals(&mut self, pos: Vec2, count: usize, calm: bool) {
        let n = if calm { (count / 2).max(1) } else { count };
        for _ in 0..n {
            self.petals.push(Petal {
                pos: pos + vec2(self.rng.range(-8.0, 8.0), self.rng.range(-8.0, 8.0)),
                vel: vec2(self.rng.range(-16.0, 16.0), self.rng.range(-34.0, -14.0)),
                rotation: self.rng.range(0.0, TAU),
                spin: self.rng.range(-1.6, 1.6),
                age: 0.0,
                life: self.rng.range(1.9, 3.2),
                size: self.rng.range(3.2, 5.2),
                color: match self.rng.next_u64() % 3 {
                    0 => PINK,
                    1 => CREAM_SOFT,
                    _ => CORAL_SOFT,
                },
            });
        }
    }

    fn spawn_popup(&mut self, pos: Vec2, text: impl Into<String>, color: Color, size: f32) {
        self.popups.push(Popup {
            pos,
            text: text.into(),
            age: 0.0,
            life: 1.25,
            size,
            color,
        });
    }

    fn spawn_koi(&mut self, index: usize, play: Rect, hud: Rect) -> Koi {
        let (pos, heading) = if index < 3 {
            let spots = [
                (0.36, 0.46, 0.25_f32),
                (0.64, 0.60, 2.55_f32),
                (0.47, 0.77, -0.75_f32),
            ];
            let (nx, ny, heading) = spots[index];
            (lily_pos(vec2(nx, ny), play), heading)
        } else {
            let mut chosen = vec2(play.x + play.w * 0.5, play.y + play.h * 0.5);
            let lily_centers: Vec<Vec2> = self
                .lilies
                .iter()
                .map(|lily| lily_pos(lily.norm, play))
                .collect();
            let fish_centers: Vec<Vec2> = self.koi.iter().map(|koi| koi.pos).collect();
            for _ in 0..50 {
                let candidate = vec2(
                    self.rng.range(play.x + 76.0, play.x + play.w - 76.0),
                    self.rng.range(play.y + 76.0, play.y + play.h - 76.0),
                );
                let clear_hud = outside_hud(candidate, hud, 44.0);
                let clear_lilies = lily_centers
                    .iter()
                    .all(|lily| lily.distance(candidate) > 102.0);
                let clear_fish = fish_centers
                    .iter()
                    .all(|fish| fish.distance(candidate) > 64.0);
                if clear_hud && clear_lilies && clear_fish {
                    chosen = candidate;
                    break;
                }
            }
            (chosen, self.rng.range(-PI, PI))
        };
        let cruise = self.rng.range(20.0, 33.0);
        Koi {
            pos,
            heading,
            speed: cruise * 0.6,
            cruise,
            size: self.rng.range(25.0, 33.0),
            variant: index % KOI_VARIANTS,
            phase: self.rng.range(0.0, TAU),
            wander: heading,
            spawn_age: 0.0,
            happy: 0.0,
            ripple_timer: self.rng.range(0.8, 2.2),
        }
    }

    fn choose_lily_norm(&mut self, play: Rect, hud: Rect) -> Vec2 {
        let existing: Vec<Vec2> = self
            .lilies
            .iter()
            .map(|lily| lily_pos(lily.norm, play))
            .collect();
        let mut chosen = vec2(0.5, 0.58);
        for _ in 0..80 {
            let norm = vec2(self.rng.range(0.10, 0.90), self.rng.range(0.12, 0.90));
            let pos = lily_pos(norm, play);
            let clear_hud = outside_hud(pos, hud, 52.0);
            let clear_others = existing.iter().all(|other| other.distance(pos) > 118.0);
            if clear_hud && clear_others {
                chosen = norm;
                break;
            }
        }
        chosen
    }

    fn spawn_lily(&mut self, index: usize, play: Rect, hud: Rect) -> Lily {
        let norm = match index {
            0 => vec2(0.16, 0.80),
            1 => vec2(0.80, 0.70),
            _ => self.choose_lily_norm(play, hud),
        };
        Lily {
            norm,
            radius: match index {
                0 => 44.0,
                1 => 36.0,
                _ => self.rng.range(28.0, 43.0),
            },
            rotation: self.rng.range(-0.45, 0.45),
            phase: self.rng.range(0.0, TAU),
            shade: index % 3,
            has_flower: index % 2 == 1,
            flower_tint: index % 2,
            spawn_age: 0.0,
        }
    }
}

// --- Pond --------------------------------------------------------------------

pub struct Pond {
    koi: Vec<Koi>,
    lilies: Vec<Lily>,
    foods: Vec<Food>,
    ripples: Vec<Ripple>,
    sparkles: Vec<Sparkle>,
    petals: Vec<Petal>,
    popups: Vec<Popup>,
    motes: Vec<Mote>,
    rng: Rng,
    time: f32,
}

impl Pond {
    pub fn new(play: Rect) -> Self {
        let mut rng = Rng::new(0x5717_3A9D_2C4B_11F3);
        let motes = (0..MOTE_COUNT)
            .map(|_| Mote {
                pos: vec2(
                    rng.range(play.x, play.x + play.w),
                    rng.range(play.y, play.y + play.h),
                ),
                vel: vec2(rng.range(-6.0, 9.0), rng.range(-9.0, -1.5)),
                phase: rng.range(0.0, TAU),
                size: rng.range(0.9, 2.4),
            })
            .collect();
        Self {
            koi: Vec::new(),
            lilies: Vec::new(),
            foods: Vec::new(),
            ripples: Vec::new(),
            sparkles: Vec::new(),
            petals: Vec::new(),
            popups: Vec::new(),
            motes,
            rng,
            time: 0.0,
        }
    }

    /// Bring the pond in line with the saved/current koi and lily counts.
    /// New koi and lilies arrive with a ripple, petals, and a small note.
    pub fn sync(&mut self, game: &Game, layout: &Layout, announce: bool) {
        let play = layout.play;
        let hud = layout.hud;
        let calm = game.calm_motion;

        // Lilies first, so newly spawned koi can steer clear of them.
        while self.lilies.len() < game.lilies as usize {
            let index = self.lilies.len();
            let lily = self.spawn_lily(index, play, hud);
            let pos = lily_pos(lily.norm, play);
            let radius = lily.radius;
            self.lilies.push(lily);
            if announce {
                self.ripple_burst(pos, 0.72, calm, true);
                self.spawn_petals(pos, 7, calm);
                self.spawn_sparkles(pos, 5, calm);
                self.spawn_popup(
                    pos + vec2(0.0, -radius - 16.0),
                    format!("+{}% flow", (LILY_FLOW_BONUS * 100.0).round() as i32),
                    SAGE,
                    18.0,
                );
            }
        }
        self.lilies.truncate(game.lilies as usize);

        while self.koi.len() < game.koi as usize {
            let index = self.koi.len();
            let koi = self.spawn_koi(index, play, hud);
            let pos = koi.pos;
            self.koi.push(koi);
            if announce {
                self.ripple_burst(pos, 0.85, calm, true);
                self.spawn_sparkles(pos, 10, calm);
                self.spawn_petals(pos, 4, calm);
                self.spawn_popup(
                    pos + vec2(0.0, -koi.size - 14.0),
                    format!("{} · {}", name_for_koi(index), breed_for_koi(index).name),
                    GOLD_BRIGHT,
                    18.0,
                );
            }
        }
        self.koi.truncate(game.koi as usize);
    }

    /// Drop a treat at `pos`; returns false if the pond is full of treats.
    pub fn drop_food(&mut self, pos: Vec2, value: f64, play: Rect) -> bool {
        if self.foods.len() >= MAX_FOOD {
            return false;
        }
        let pos = vec2(
            pos.x.clamp(play.x + 8.0, play.x + play.w - 8.0),
            pos.y.clamp(play.y + 8.0, play.y + play.h - 8.0),
        );
        self.foods.push(Food {
            pos,
            value,
            age: 0.0,
            phase: self.rng.range(0.0, TAU),
        });
        self.ripples.push(Ripple {
            pos,
            age: 0.0,
            delay: 0.0,
            life: 0.85,
            from: 6.0,
            to: 34.0,
            width: 1.8,
            strength: 0.72,
        });
        self.ripples.push(Ripple {
            pos,
            age: 0.0,
            delay: 0.10,
            life: 1.15,
            from: 4.0,
            to: 52.0,
            width: 1.2,
            strength: 0.38,
        });
        true
    }

    /// Advance the pond. Returns the ripples earned from eaten treats this step.
    /// Returns `(ripples, treats_eaten)` so the caller can update both the
    /// economy and the lifetime treat count in one place.
    pub fn update(&mut self, dt: f32, layout: &Layout, calm: bool) -> (f64, u32) {
        let dt = dt.clamp(0.0, 0.1);
        if dt <= 0.0 {
            return (0.0, 0);
        }
        self.time += dt;
        let play = layout.play;
        let hud = layout.hud;

        for food in &mut self.foods {
            food.age += dt;
        }
        self.foods.retain(|food| food.age < PELLET_LIFETIME);

        let positions: Vec<Vec2> = self.koi.iter().map(|koi| koi.pos).collect();
        let mut claimed = vec![false; self.foods.len()];
        let mut eats: Vec<(usize, Vec2, f64)> = Vec::new();
        // Calm motion lets the koi themselves drift a little slower too.
        let motion = if calm { 0.62 } else { 1.0 };

        for i in 0..self.koi.len() {
            let mut koi = self.koi[i];
            let pos = koi.pos;
            // Pick the nearest ready treat, if one is within noticing distance.
            let mut target: Option<usize> = None;
            let mut best = FOOD_NOTICE_RADIUS;
            for (fi, food) in self.foods.iter().enumerate() {
                if claimed[fi] || food.age < FOOD_NOTICE_DELAY {
                    continue;
                }
                let distance = pos.distance(food.pos);
                if distance < best {
                    best = distance;
                    target = Some(fi);
                }
            }

            koi.wander += dt
                * motion
                * (0.42 * (self.time * 0.27 + koi.phase).sin()
                    + 0.20 * (self.time * 0.11 + koi.phase * 1.9).sin());
            let mut desired = vec2(koi.wander.cos(), koi.wander.sin());

            // Soft steering away from the edges, the HUD, and other koi.
            let margin = 74.0;
            let mut push = Vec2::ZERO;
            if pos.x < play.x + margin {
                push.x += (play.x + margin - pos.x) / margin;
            }
            if pos.x > play.x + play.w - margin {
                push.x -= (pos.x - (play.x + play.w - margin)) / margin;
            }
            if pos.y < play.y + margin {
                push.y += (play.y + margin - pos.y) / margin;
            }
            if pos.y > play.y + play.h - margin {
                push.y -= (pos.y - (play.y + play.h - margin)) / margin;
            }
            let hx0 = hud.x - 26.0;
            let hy0 = hud.y - 20.0;
            let hx1 = hud.x + hud.w + 26.0;
            let hy1 = hud.y + hud.h + 26.0;
            if pos.x > hx0 && pos.x < hx1 && pos.y > hy0 && pos.y < hy1 {
                let center = vec2((hx0 + hx1) * 0.5, (hy0 + hy1) * 0.5);
                push += (pos - center).normalize_or_zero() * 2.6;
            }
            for (j, other) in positions.iter().enumerate() {
                if i == j {
                    continue;
                }
                let offset = pos - *other;
                let distance = offset.length();
                if distance > 0.01 && distance < 64.0 {
                    push += offset / distance * (1.0 - distance / 64.0) * 1.5;
                }
            }

            let chasing = target.is_some();
            if let Some(fi) = target {
                let to_food = self.foods[fi].pos - pos;
                let distance = to_food.length().max(0.01);
                desired = to_food / distance * 1.7 + push;
            } else {
                desired += push;
            }
            let desired_angle = if desired.length_squared() > 0.0001 {
                desired.y.atan2(desired.x)
            } else {
                koi.heading
            };
            let turn_rate = if chasing { 3.1 } else { 1.35 } * motion;
            let turn =
                wrap_angle(desired_angle - koi.heading).clamp(-turn_rate * dt, turn_rate * dt);
            koi.heading = wrap_angle(koi.heading + turn);

            let target_speed = (if chasing {
                koi.cruise * 2.0
            } else {
                koi.cruise
            } * if koi.happy > 0.0 { 1.15 } else { 1.0 })
                * motion;
            let follow = if chasing { 2.8 } else { 1.4 };
            koi.speed += (target_speed - koi.speed) * (1.0 - (-follow * dt).exp());
            let ease_in = (koi.spawn_age / 0.35).clamp(0.0, 1.0);
            koi.pos += vec2(koi.heading.cos(), koi.heading.sin()) * koi.speed * ease_in * dt;
            koi.pos.x = koi.pos.x.clamp(play.x + 18.0, play.x + play.w - 18.0);
            koi.pos.y = koi.pos.y.clamp(play.y + 18.0, play.y + play.h - 18.0);

            if let Some(fi) = target {
                let food = self.foods[fi];
                if !claimed[fi] && koi.pos.distance(food.pos) < 8.0 + koi.size * 0.66 {
                    claimed[fi] = true;
                    koi.happy = 1.0;
                    eats.push((fi, food.pos, food.value));
                }
            }
            self.koi[i] = koi;
        }

        let mut earned = 0.0;
        for (fi, pos, value) in &eats {
            let _ = fi;
            earned += *value;
            self.ripple_burst(*pos, 0.95, calm, false);
            self.ripples.push(Ripple {
                pos: *pos,
                age: 0.0,
                delay: 0.16,
                life: 1.25,
                from: 8.0,
                to: 58.0,
                width: 1.3,
                strength: 0.42,
            });
            self.spawn_sparkles(*pos, 8, calm);
            self.spawn_petals(*pos, 3, calm);
            self.spawn_popup(
                *pos + vec2(0.0, -18.0),
                format!("+{}", value.round() as i64),
                GOLD_BRIGHT,
                20.0,
            );
        }
        if !eats.is_empty() {
            let mut indices: Vec<usize> = eats.iter().map(|(fi, _, _)| *fi).collect();
            indices.sort_unstable();
            indices.dedup();
            for index in indices.into_iter().rev() {
                if index < self.foods.len() {
                    self.foods.remove(index);
                }
            }
        }

        // Timers, wake ripples, and gentle decay.
        for i in 0..self.koi.len() {
            let mut koi = self.koi[i];
            koi.spawn_age += dt;
            koi.happy = (koi.happy - dt).max(0.0);
            koi.ripple_timer -= dt;
            if koi.ripple_timer <= 0.0 && koi.spawn_age > 0.45 && koi.speed > 6.0 {
                let tail = to_world(koi.pos, koi.heading, -koi.size * 0.95, 0.0);
                self.ripples.push(Ripple {
                    pos: tail,
                    age: 0.0,
                    delay: 0.0,
                    life: if calm { 2.0 } else { 1.6 },
                    from: 8.0,
                    to: if calm { 20.0 } else { 27.0 },
                    width: 1.2,
                    strength: if calm { 0.10 } else { 0.16 },
                });
                koi.ripple_timer = if calm {
                    self.rng.range(2.8, 4.4)
                } else {
                    self.rng.range(1.5, 2.9)
                };
            }
            self.koi[i] = koi;
        }

        for lily in &mut self.lilies {
            lily.spawn_age += dt;
        }

        self.ripples.retain_mut(|ripple| {
            ripple.age += dt;
            ripple.age < ripple.delay + ripple.life
        });
        self.sparkles.retain_mut(|sparkle| {
            sparkle.age += dt;
            sparkle.pos += sparkle.vel * dt;
            sparkle.vel *= (1.0 - 1.8 * dt).max(0.0);
            sparkle.age < sparkle.life
        });
        self.petals.retain_mut(|petal| {
            petal.age += dt;
            petal.pos += petal.vel * dt;
            petal.vel *= (1.0 - 0.9 * dt).max(0.0);
            petal.vel.x += (self.time * 1.8 + petal.rotation).sin() * 6.0 * dt;
            petal.rotation += petal.spin * dt;
            petal.age < petal.life
        });
        self.popups.retain_mut(|popup| {
            popup.age += dt;
            popup.age < popup.life
        });

        let speed_scale = if calm { 0.5 } else { 1.0 };
        for mote in &mut self.motes {
            mote.pos += mote.vel * speed_scale * dt;
            if mote.pos.x > play.x + play.w + 24.0 {
                mote.pos.x = play.x - 24.0;
            }
            if mote.pos.x < play.x - 24.0 {
                mote.pos.x = play.x + play.w + 24.0;
            }
            if mote.pos.y > play.y + play.h + 24.0 {
                mote.pos.y = play.y - 24.0;
            }
            if mote.pos.y < play.y - 24.0 {
                mote.pos.y = play.y + play.h + 24.0;
            }
        }

        (earned, eats.len() as u32)
    }

    /// A soft celebration at the pond's centre when a chapter is completed.
    pub fn celebrate(&mut self, play: Rect, calm: bool, reward: f64) {
        let center = vec2(play.x + play.w * 0.5, play.y + play.h * 0.5);
        self.ripple_burst(center, 0.9, calm, true);
        self.spawn_sparkles(center, 16, calm);
        self.spawn_petals(center, 9, calm);
        if reward > 0.0 {
            self.spawn_popup(
                center + vec2(0.0, -22.0),
                format!("+{} ripples", format_amount(reward)),
                GOLD_BRIGHT,
                21.0,
            );
        }
    }

    // --- Drawing ------------------------------------------------------------

    pub fn draw(&self, fonts: &Fonts, layout: &Layout, calm: bool) {
        let play = layout.play;
        let time = self.time;

        // Lily pads sit on the surface, under the fish.
        for lily in &self.lilies {
            draw_lily(lily, play, time);
        }

        for ripple in &self.ripples {
            draw_ripple(ripple);
        }

        for food in &self.foods {
            draw_food(food, time);
        }

        // Shadows first, then bodies, smaller fish to the back.
        let mut order: Vec<usize> = (0..self.koi.len()).collect();
        order.sort_by(|a, b| {
            self.koi[*a]
                .size
                .partial_cmp(&self.koi[*b].size)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        for index in &order {
            draw_koi_shadow(&self.koi[*index]);
        }
        for index in &order {
            draw_koi(&self.koi[*index], time, calm);
        }

        for sparkle in &self.sparkles {
            draw_sparkle(sparkle);
        }
        for petal in &self.petals {
            draw_petal(petal);
        }
        for popup in &self.popups {
            draw_popup(fonts, popup);
        }
        draw_motes(&self.motes, time, calm);
    }
}

// --- Drawing: koi -------------------------------------------------------------

fn draw_koi_shadow(koi: &Koi) {
    let grow = (koi.spawn_age / 0.55).clamp(0.0, 1.0);
    let scale = 0.55 + 0.45 * ease_out_cubic(grow);
    let alpha_fade = grow;
    oval(
        koi.pos.x + 4.0 * scale,
        koi.pos.y + 6.5 * scale,
        koi.size * 1.06 * scale,
        koi.size * 0.42 * 1.15 * scale,
        koi.heading.to_degrees(),
        alpha(INK, 0.32 * alpha_fade),
    );
}

fn draw_koi(koi: &Koi, time: f32, calm: bool) {
    let grow = (koi.spawn_age / 0.55).clamp(0.0, 1.0);
    let scale = 0.55 + 0.45 * ease_out_back(grow);
    let fade = (koi.spawn_age / 0.4).clamp(0.0, 1.0);
    let palette = &KOI_PALETTES[koi.variant % KOI_VARIANTS];

    let happy = koi.happy.clamp(0.0, 1.0);
    let squash = if calm {
        1.0
    } else {
        1.0 + 0.09 * (happy * PI).sin()
    };
    let length = koi.size * scale * squash;
    let width = koi.size * 0.42 * scale / squash;
    let pos = koi.pos;
    let heading = koi.heading;
    let heading_deg = heading.to_degrees();

    let sway_speed = 4.2 + happy * 3.2;
    let sway = (time * sway_speed + koi.phase).sin();
    let wag = if calm { sway * 0.7 } else { sway };

    // Tail: a soft forked fan trailing and swaying behind the body.
    for side in [-1.0_f32, 1.0_f32] {
        let lobe = to_world(
            pos,
            heading,
            -length * 1.04,
            wag * length * 0.16 + side * width * 0.22,
        );
        oval(
            lobe.x,
            lobe.y,
            length * 0.50,
            width * 0.50,
            (heading + wag * 0.50 + side * 0.34).to_degrees(),
            alpha(palette.fin, 0.80 * fade),
        );
    }
    let tail_tip = to_world(pos, heading, -length * 1.28, wag * length * 0.28);
    oval(
        tail_tip.x,
        tail_tip.y,
        length * 0.40,
        width * 0.40,
        (heading + wag * 0.8).to_degrees(),
        alpha(palette.fin, 0.45 * fade),
    );

    // Pectoral fins.
    for side in [-1.0_f32, 1.0_f32] {
        let fin_center = to_world(pos, heading, length * 0.26, width * 0.78 * side);
        oval(
            fin_center.x,
            fin_center.y,
            length * 0.31,
            width * 0.28,
            heading_deg + side * 58.0 + wag * 9.0,
            alpha(palette.fin, 0.70 * fade),
        );
    }

    // Body with a soft dark rim so it reads against the water.
    oval(
        pos.x,
        pos.y,
        length * 1.06,
        width * 1.17,
        heading_deg,
        alpha(INK, 0.42 * fade),
    );
    oval(
        pos.x,
        pos.y,
        length,
        width,
        heading_deg,
        alpha(palette.body, fade),
    );

    // Pattern patches, clipped visually by keeping them inside the body shape.
    for (index, patch) in patches_for(koi.variant).iter().enumerate() {
        let center = to_world(pos, heading, patch.lx * length, patch.ly * length);
        let color = if index % 2 == 0 {
            palette.patch
        } else {
            palette.patch2
        };
        oval(
            center.x,
            center.y,
            patch.rx * length,
            patch.ry * length,
            (heading + patch.rot).to_degrees(),
            alpha(color, 0.94 * fade),
        );
    }

    // A soft highlight along the back.
    let sheen = to_world(pos, heading, length * 0.06, -width * 0.46);
    oval(
        sheen.x,
        sheen.y,
        length * 0.575,
        width * 0.22,
        heading_deg,
        alpha(CREAM, 0.16 * fade),
    );

    // Eyes near the head, with a tiny glint.
    for side in [-1.0_f32, 1.0_f32] {
        let eye = to_world(pos, heading, length * 0.72, width * 0.50 * side);
        let radius = (length * 0.075).clamp(1.4, 2.4);
        draw_circle(eye.x, eye.y, radius, alpha(INK, 0.92 * fade));
        draw_circle(
            eye.x - radius * 0.28,
            eye.y - radius * 0.32,
            radius * 0.38,
            alpha(CREAM, 0.9 * fade),
        );
    }
}

// --- Drawing: lilies ----------------------------------------------------------

const LILY_SHADES: [(Color, Color); 3] = [
    (Color::from_hex(0x5f9879), Color::from_hex(0x7db391)),
    (Color::from_hex(0x568e72), Color::from_hex(0x70a686)),
    (Color::from_hex(0x679f80), Color::from_hex(0x8abd9b)),
];

fn draw_lily(lily: &Lily, play: Rect, time: f32) {
    let base = lily_pos(lily.norm, play);
    let bob = (time * 0.72 + lily.phase).sin() * 2.2;
    let pos = vec2(base.x, base.y + bob);
    let grow = (lily.spawn_age / 0.65).clamp(0.0, 1.0);
    let scale = 0.5 + 0.5 * ease_out_back(grow);
    let fade = (lily.spawn_age / 0.4).clamp(0.0, 1.0);
    let radius = lily.radius * scale;
    let rotation = lily.rotation + (time * 0.26 + lily.phase).sin() * 0.035;
    let rotation_deg = rotation.to_degrees();
    let (shade, light) = LILY_SHADES[lily.shade % LILY_SHADES.len()];

    // Shadow and pad.
    oval(
        pos.x + 4.0,
        pos.y + 6.5,
        radius,
        radius * 0.73,
        rotation_deg,
        alpha(INK, 0.30 * fade),
    );
    oval(
        pos.x,
        pos.y,
        radius,
        radius * 0.73,
        rotation_deg,
        alpha(shade, fade),
    );
    oval(
        pos.x - radius * 0.10,
        pos.y - radius * 0.12,
        radius * 0.78,
        radius * 0.73 * 0.72,
        rotation_deg,
        alpha(light, 0.72 * fade),
    );

    // The notch that makes it read as a lily pad.
    let a = to_world(pos, rotation, radius * 0.06, 0.0);
    let b = to_world(pos, rotation, radius * 0.92, radius * 0.34);
    let c = to_world(pos, rotation, radius * 0.96, -radius * 0.10);
    draw_triangle(a, b, c, alpha(INK, 0.62 * fade));

    // Veins.
    for i in 0..5 {
        let angle = rotation + (i as f32 - 2.0) * 0.55;
        let from = to_world(pos, angle, radius * 0.16, 0.0);
        let to = to_world(pos, angle, radius * 0.78, 0.0);
        draw_line(from.x, from.y, to.x, to.y, 1.1, alpha(light, 0.30 * fade));
    }

    if lily.has_flower {
        let flower_center = vec2(pos.x - radius * 0.12, pos.y - radius * 0.18);
        let bloom = if lily.spawn_age < 0.9 {
            ((lily.spawn_age - 0.25) / 0.65).clamp(0.0, 1.0)
        } else {
            1.0
        };
        let petal_scale = 0.55 + 0.45 * ease_out_back(bloom);
        let petal_color = if lily.flower_tint == 0 {
            PINK
        } else {
            CREAM_SOFT
        };
        let petal_inner = if lily.flower_tint == 0 {
            CREAM_SOFT
        } else {
            PINK
        };
        let spin = (time * 0.18 + lily.phase).sin() * 0.10;
        for i in 0..7 {
            let angle = i as f32 * TAU / 7.0 + spin;
            let orbit = radius * 0.20 * petal_scale;
            let px = flower_center.x + angle.cos() * orbit;
            let py = flower_center.y + angle.sin() * orbit * 0.8;
            oval(
                px,
                py,
                radius * 0.24 * petal_scale,
                radius * 0.12 * petal_scale,
                angle.to_degrees(),
                alpha(if i % 2 == 0 { petal_color } else { petal_inner }, fade),
            );
        }
        disc(
            flower_center.x,
            flower_center.y,
            radius * 0.10 * petal_scale,
            alpha(GOLD, fade),
        );
        disc(
            flower_center.x - radius * 0.02,
            flower_center.y - radius * 0.03,
            radius * 0.045 * petal_scale,
            alpha(GOLD_BRIGHT, fade),
        );
    }
}

// --- Drawing: food, ripples, glints -------------------------------------------

fn draw_food(food: &Food, time: f32) {
    let fade = ((PELLET_LIFETIME - food.age) / 2.2).clamp(0.0, 1.0);
    let bob = (time * 2.6 + food.phase).sin() * 1.4;
    let y = food.pos.y + bob;
    oval(
        food.pos.x + 1.5,
        food.pos.y + 4.0,
        5.0,
        3.0,
        0.0,
        alpha(INK, 0.38 * fade),
    );
    if food.age < 2.2 {
        let ring_t = (food.age / 2.2).clamp(0.0, 1.0);
        ring(
            food.pos.x,
            food.pos.y,
            9.0 + ring_t * 16.0,
            1.1,
            alpha(CREAM, (1.0 - ring_t) * 0.36 * fade),
        );
    }
    draw_circle(food.pos.x, y, 5.0, alpha(Color::from_hex(0xf0d39a), fade));
    draw_circle(
        food.pos.x - 1.4,
        y - 1.5,
        1.9,
        alpha(GOLD_BRIGHT, 0.95 * fade),
    );
    draw_circle(food.pos.x + 1.8, y + 1.4, 1.1, alpha(GOLD_DEEP, 0.6 * fade));
}

fn draw_ripple(ripple: &Ripple) {
    if ripple.age < ripple.delay {
        return;
    }
    let t = ((ripple.age - ripple.delay) / ripple.life).clamp(0.0, 1.0);
    let radius = ripple.from + (ripple.to - ripple.from) * ease_out_cubic(t);
    let fade = (1.0 - t).powf(1.5);
    if fade <= 0.005 {
        return;
    }
    ring(
        ripple.pos.x,
        ripple.pos.y,
        radius,
        (ripple.width * (1.0 - 0.45 * t)).max(0.7),
        alpha(Color::from_hex(0xc9e6da), ripple.strength * fade),
    );
}

fn draw_sparkle(sparkle: &Sparkle) {
    let t = (sparkle.age / sparkle.life).clamp(0.0, 1.0);
    let alpha_value = (1.0 - t).powf(1.4) * 0.95;
    let arm = sparkle.size * (0.65 + 0.55 * ease_out_cubic(t));
    let color = alpha(sparkle.color, alpha_value);
    draw_line(
        sparkle.pos.x - arm,
        sparkle.pos.y,
        sparkle.pos.x + arm,
        sparkle.pos.y,
        1.4,
        color,
    );
    draw_line(
        sparkle.pos.x,
        sparkle.pos.y - arm,
        sparkle.pos.x,
        sparkle.pos.y + arm,
        1.4,
        color,
    );
    draw_circle(
        sparkle.pos.x,
        sparkle.pos.y,
        sparkle.size * 0.42,
        alpha(sparkle.color, alpha_value),
    );
}

fn draw_petal(petal: &Petal) {
    let t = (petal.age / petal.life).clamp(0.0, 1.0);
    let fade = (1.0 - t).powf(1.2);
    oval(
        petal.pos.x,
        petal.pos.y,
        petal.size,
        petal.size * 0.52,
        petal.rotation.to_degrees(),
        alpha(petal.color, 0.82 * fade),
    );
}

fn draw_popup(fonts: &Fonts, popup: &Popup) {
    let t = (popup.age / popup.life).clamp(0.0, 1.0);
    let rise = 28.0 * ease_out_cubic(t);
    let fade = if t < 0.62 {
        1.0
    } else {
        1.0 - ((t - 0.62) / 0.38).powf(1.2)
    };
    let y = popup.pos.y - rise;
    text_center(
        fonts,
        Face::Bold,
        &popup.text,
        popup.pos.x,
        y + 2.0,
        popup.size,
        alpha(INK, 0.5 * fade),
    );
    text_center(
        fonts,
        Face::Bold,
        &popup.text,
        popup.pos.x,
        y,
        popup.size,
        alpha(popup.color, fade),
    );
}

fn draw_motes(motes: &[Mote], time: f32, calm: bool) {
    let dim = if calm { 0.65 } else { 1.0 };
    for mote in motes {
        let twinkle = 0.5 + 0.5 * (time * 0.8 + mote.phase).sin();
        if twinkle < 0.18 {
            continue;
        }
        draw_circle(
            mote.pos.x,
            mote.pos.y,
            mote.size * 3.4,
            alpha(GOLD_BRIGHT, 0.055 * twinkle * dim),
        );
        draw_circle(
            mote.pos.x,
            mote.pos.y,
            mote.size * 0.8,
            alpha(GOLD_BRIGHT, 0.34 * twinkle * dim),
        );
    }
}
