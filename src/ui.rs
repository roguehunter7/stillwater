//! Layout, HUD, shop cards, and quiet overlays.

use crate::theme::*;
use stillwater_core::{
    BREED_DEFS, CHAPTER_DEFS, Game, KOI_NAMES, LILY_FLOW_BONUS, START_KOI, START_LILIES, Upgrade,
    format_amount, format_elapsed, format_rate,
};
// Explicit imports win over macroquad's built-in colors of the same name.
use crate::theme::{GOLD, PINK};
use macroquad::prelude::*;

const MARGIN: f32 = 28.0;
/// Below this logical canvas the HUD/shop no longer fit; main shows a resize note.
pub const MIN_W: f32 = 980.0;
pub const MIN_H: f32 = 640.0;
const PANEL_W: f32 = 316.0;
const CARD_H: f32 = 96.0;
const CARD_GAP: f32 = 10.0;
const PANEL_PAD: f32 = 16.0;
const HEADER_H: f32 = 36.0;
const CALM_W: f32 = 158.0;
const CALM_H: f32 = 34.0;
const JOURNAL_BTN_W: f32 = 108.0;

#[derive(Debug, Clone)]
pub struct Layout {
    pub w: f32,
    pub h: f32,
    pub panel: Rect,
    pub hud: Rect,
    pub calm: Rect,
    pub journal_button: Rect,
    /// The centred journal modal used when `Ui::journal_open` is true.
    pub journal: Rect,
    pub cards: [Rect; 3],
    /// Where koi and lily pads are free to roam (the open water).
    pub play: Rect,
    pub hint_y: f32,
    pub toast_y: f32,
}

impl Layout {
    pub fn new(w: f32, h: f32) -> Self {
        let panel_w = PANEL_W.min((w - 2.0 * MARGIN).max(260.0));
        let panel_h = PANEL_PAD + HEADER_H + 3.0 * CARD_H + 2.0 * CARD_GAP + PANEL_PAD;
        let panel_x = (w - MARGIN - panel_w).max(MARGIN);
        let panel_y = ((h - panel_h) * 0.5).max(92.0);
        let panel = Rect::new(panel_x, panel_y, panel_w, panel_h);
        let cards = std::array::from_fn(|i| {
            Rect::new(
                panel_x + PANEL_PAD,
                panel_y + PANEL_PAD + HEADER_H + i as f32 * (CARD_H + CARD_GAP),
                panel_w - 2.0 * PANEL_PAD,
                CARD_H,
            )
        });
        let hud = Rect::new(MARGIN, 22.0, 400.0, 184.0);
        let calm = Rect::new(w - MARGIN - CALM_W, 26.0, CALM_W, CALM_H);
        let journal_button = Rect::new(calm.x - 10.0 - JOURNAL_BTN_W, 26.0, JOURNAL_BTN_W, CALM_H);
        let journal_w = 920.0_f32.min((w - 80.0).max(560.0));
        let journal_h = 600.0_f32.min((h - 80.0).max(420.0));
        let journal = Rect::new(
            (w - journal_w) * 0.5,
            (h - journal_h) * 0.5,
            journal_w,
            journal_h,
        );
        let play_right = (panel_x - 36.0).max(280.0);
        let play = Rect::new(
            40.0,
            58.0,
            (play_right - 40.0).max(240.0),
            (h - 56.0 - 58.0).max(240.0),
        );
        Self {
            w,
            h,
            panel,
            hud,
            calm,
            journal_button,
            journal,
            cards,
            play,
            hint_y: h - 30.0,
            toast_y: 26.0,
        }
    }

    pub fn card_at(&self, pos: Vec2) -> Option<Upgrade> {
        self.cards
            .iter()
            .position(|rect| rect.contains(pos))
            .and_then(Upgrade::from_index)
    }

    /// Clicks on these regions belong to the UI, not to the water.
    pub fn over_ui(&self, pos: Vec2) -> bool {
        self.panel.contains(pos)
            || self.hud.contains(pos)
            || self.calm.contains(pos)
            || self.journal_button.contains(pos)
    }

    pub fn in_pond(&self, pos: Vec2) -> bool {
        self.play.contains(pos)
    }
}

#[derive(Debug, Clone)]
pub struct Toast {
    pub text: String,
    pub remaining: f32,
    pub total: f32,
}

pub struct Ui {
    pub hovered: Option<Upgrade>,
    pub calm_hover: bool,
    pub journal_hover: bool,
    pub journal_open: bool,
    pub card_pop: [f32; 3],
    pub card_deny: [f32; 3],
    pub toast: Option<Toast>,
    pub clicks: u32,
    pub time: f32,
}

impl Ui {
    pub fn new() -> Self {
        Self {
            hovered: None,
            calm_hover: false,
            journal_hover: false,
            journal_open: false,
            card_pop: [0.0; 3],
            card_deny: [0.0; 3],
            toast: None,
            clicks: 0,
            time: 0.0,
        }
    }

    pub fn update(&mut self, dt: f32, mouse: Vec2, layout: &Layout) {
        self.time += dt;
        self.hovered = layout.card_at(mouse);
        self.calm_hover = layout.calm.contains(mouse);
        self.journal_hover = layout.journal_button.contains(mouse);
        for value in &mut self.card_pop {
            *value = (*value - dt).max(0.0);
        }
        for value in &mut self.card_deny {
            *value = (*value - dt).max(0.0);
        }
        if let Some(toast) = &mut self.toast {
            toast.remaining -= dt;
            if toast.remaining <= 0.0 {
                self.toast = None;
            }
        }
    }

    pub fn notify(&mut self, message: impl Into<String>, seconds: f32) {
        self.toast = Some(Toast {
            text: message.into(),
            remaining: seconds,
            total: seconds,
        });
    }

    pub fn bought(&mut self, upgrade: Upgrade) {
        self.card_pop[upgrade.index()] = 0.38;
    }

    pub fn denied(&mut self, upgrade: Upgrade) {
        self.card_deny[upgrade.index()] = 0.45;
        self.notify("The pond needs a few more ripples for that.", 2.0);
    }

    pub fn fed(&mut self) {
        self.clicks = self.clicks.saturating_add(1);
    }
}

// --- HUD -------------------------------------------------------------------

pub fn draw_hud(fonts: &Fonts, game: &Game) {
    let x = 40.0;
    text_shadowed(fonts, Face::Regular, "Stillwater", x, 64.0, 40.0, CREAM);
    draw_text_shadowed(
        fonts,
        Face::Italic,
        "a quiet koi pond",
        x + 2.0,
        88.0,
        15.5,
        alpha(MUTED, 0.95),
    );

    text_tracked(
        fonts,
        Face::Bold,
        "RIPPLES",
        x + 2.0,
        124.0,
        11.5,
        alpha(MUTED, 0.9),
        2.0,
    );

    let amount = format_amount(game.ripples);
    let amount_w = text_shadowed(fonts, Face::Bold, &amount, x, 168.0, 46.0, CREAM);
    let rate = format_rate(game.rate());
    let rate_x = x + amount_w + 16.0;
    // A tiny ripple glyph beside the income rate.
    let ring_y = 161.0;
    ring(rate_x + 4.5, ring_y, 4.2, 1.1, alpha(GOLD, 0.9));
    ring(rate_x + 4.5, ring_y, 1.6, 0.9, alpha(GOLD, 0.55));
    text_shadowed(
        fonts,
        Face::Regular,
        &rate,
        rate_x + 14.0,
        166.5,
        15.0,
        GOLD,
    );

    // A gentle pointer to the next chapter; never a countdown or a warning.
    let (next_text, marker) = match game.next_chapter() {
        Some(chapter) => (
            format!("Next: {}  ·  {}", chapter.title, chapter.hud_progress),
            GOLD,
        ),
        None => (
            "Every chapter is complete — the pond is at peace.".to_string(),
            SAGE,
        ),
    };
    disc(x + 5.0, 191.0, 3.0, alpha(marker, 0.9));
    text_shadowed(
        fonts,
        Face::Regular,
        &next_text,
        x + 16.0,
        195.0,
        12.5,
        alpha(CREAM_SOFT, 0.9),
    );
}

fn draw_text_shadowed(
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
        baseline_y + 1.8,
        size,
        alpha(INK, 0.5),
    );
    text(fonts, face, content, x, baseline_y, size, color)
}

#[allow(clippy::too_many_arguments)]
fn text_tracked(
    fonts: &Fonts,
    face: Face,
    content: &str,
    x: f32,
    baseline_y: f32,
    size: f32,
    color: Color,
    tracking: f32,
) {
    let mut cursor = x;
    for ch in content.chars() {
        let mut buf = [0u8; 4];
        let glyph = ch.encode_utf8(&mut buf);
        cursor += text(fonts, face, glyph, cursor, baseline_y, size, color) + tracking;
    }
}

// --- Calm motion toggle -----------------------------------------------------

pub fn draw_calm_button(fonts: &Fonts, layout: &Layout, ui: &Ui, calm_on: bool) {
    let r = layout.calm;
    let fill = if ui.calm_hover { CARD_HOVER } else { PANEL };
    let border = if calm_on {
        GOLD_DEEP
    } else if ui.calm_hover {
        CARD_EDGE_HOVER
    } else {
        PANEL_EDGE
    };
    rounded_panel(r.x, r.y, r.w, r.h, 17.0, fill, border, 1.2);
    let label_color = if calm_on { GOLD_BRIGHT } else { MUTED };
    text(
        fonts,
        Face::Regular,
        "Calm motion",
        r.x + 16.0,
        r.y + 22.5,
        13.5,
        label_color,
    );
    let cx = r.x + r.w - 22.0;
    let cy = r.y + r.h * 0.5;
    if calm_on {
        disc(cx, cy, 6.0, alpha(GOLD, 0.25));
        disc(cx, cy, 4.2, GOLD);
    } else {
        ring(cx, cy, 5.4, 1.4, alpha(MUTED, 0.75));
    }
}

// --- Journal ----------------------------------------------------------------

pub fn draw_journal_button(fonts: &Fonts, layout: &Layout, ui: &Ui) {
    let r = layout.journal_button;
    let open = ui.journal_open;
    let fill = if ui.journal_hover || open {
        CARD_HOVER
    } else {
        PANEL
    };
    let border = if open {
        GOLD_DEEP
    } else if ui.journal_hover {
        CARD_EDGE_HOVER
    } else {
        PANEL_EDGE
    };
    rounded_panel(r.x, r.y, r.w, r.h, 17.0, fill, border, 1.2);
    let label_color = if open { GOLD_BRIGHT } else { MUTED };
    text(
        fonts,
        Face::Regular,
        "Journal",
        r.x + 14.0,
        r.y + 22.5,
        13.5,
        label_color,
    );
    let key_x = r.x + r.w - 30.0;
    let key_y = r.y + 8.0;
    rounded_panel(key_x, key_y, 18.0, 18.0, 5.0, PANEL, CARD_EDGE, 1.0);
    text_center(
        fonts,
        Face::Bold,
        "J",
        key_x + 9.0,
        key_y + 13.0,
        11.0,
        MUTED_DIM,
    );
}

/// The Pond Journal: chapters, full koi/name collection, and lifetime stats.
/// It is a modal overlay over the dimmed pond; no timers, no failure states.
pub fn draw_journal(fonts: &Fonts, game: &Game, layout: &Layout) {
    let p = layout.journal;
    // Dim the pond, HUD, and shop behind the modal.
    draw_rectangle(0.0, 0.0, layout.w, layout.h, alpha(INK, 0.64));
    rounded_shadow(p.x, p.y, p.w, p.h, 20.0);
    rounded_panel(p.x, p.y, p.w, p.h, 20.0, PANEL, PANEL_EDGE, 1.2);

    let pad = 30.0;
    let content_top = p.y + 100.0;
    let views = game.chapter_views();
    let claimed = views.iter().filter(|view| view.claimed).count();
    let met_names = (game.koi as usize).min(KOI_NAMES.len());
    let met_breeds = (game.koi as usize).min(BREED_DEFS.len());
    let all_claimed = claimed == CHAPTER_DEFS.len();

    text(
        fonts,
        Face::Regular,
        "Pond journal",
        p.x + pad,
        p.y + 46.0,
        28.0,
        CREAM,
    );
    if all_claimed {
        text(
            fonts,
            Face::Italic,
            "the pond is complete — keep tending whenever you like",
            p.x + pad + 1.0,
            p.y + 68.0,
            13.0,
            MUTED,
        );
    } else {
        text(
            fonts,
            Face::Italic,
            &format!(
                "small things, quietly gathered  ·  {claimed} of {} chapters  ·  {met_names} of {} names  ·  {met_breeds} of {} breeds",
                CHAPTER_DEFS.len(),
                KOI_NAMES.len(),
                BREED_DEFS.len()
            ),
            p.x + pad + 1.0,
            p.y + 68.0,
            12.5,
            MUTED,
        );
    }
    text_right(
        fonts,
        Face::Italic,
        "J or Esc to close",
        p.x + p.w - pad,
        p.y + 68.0,
        12.5,
        MUTED_DIM,
    );
    draw_line(
        p.x + pad,
        p.y + 82.0,
        p.x + p.w - pad,
        p.y + 82.0,
        1.0,
        alpha(CARD_EDGE, 0.7),
    );

    let left_x = p.x + pad;
    let left_w = (p.w * 0.50).floor();
    let right_w = (p.w * 0.40).floor().max(300.0);
    let right_x = p.x + p.w - pad - right_w;
    let sep_x = right_x - 24.0;
    draw_line(
        sep_x,
        content_top,
        sep_x,
        p.y + p.h - 26.0,
        1.0,
        alpha(CARD_EDGE, 0.45),
    );

    // --- Chapters
    text_tracked(
        fonts,
        Face::Bold,
        "CHAPTERS",
        left_x,
        content_top + 14.0,
        11.5,
        alpha(MUTED, 0.9),
        2.0,
    );
    text_right(
        fonts,
        Face::Italic,
        &format!("{claimed} / {}", CHAPTER_DEFS.len()),
        left_x + left_w - 4.0,
        content_top + 14.0,
        12.0,
        MUTED_DIM,
    );
    let row_h = 67.0;
    for view in &views {
        let row_y = content_top + 30.0 + view.index as f32 * row_h;
        let (marker, title_color) = if view.claimed {
            (GOLD, CREAM_SOFT)
        } else if view.complete {
            (SAGE, CREAM)
        } else {
            (MUTED_DIM, CREAM)
        };
        if view.claimed || view.complete {
            disc(left_x + 8.0, row_y + 13.0, 6.0, marker);
            disc(left_x + 8.0, row_y + 13.0, 2.2, INK);
        } else {
            ring(left_x + 8.0, row_y + 13.0, 5.4, 1.4, alpha(MUTED_DIM, 0.85));
        }
        text(
            fonts,
            Face::Bold,
            view.title,
            left_x + 24.0,
            row_y + 18.0,
            17.0,
            title_color,
        );
        text_right(
            fonts,
            Face::Regular,
            &format!("+{} ripples", format_amount(view.reward)),
            left_x + left_w - 4.0,
            row_y + 18.0,
            12.5,
            if view.claimed { GOLD } else { MUTED },
        );
        let copy = if view.claimed {
            view.completion
        } else {
            view.blurb
        };
        text(
            fonts,
            Face::Italic,
            copy,
            left_x + 24.0,
            row_y + 34.0,
            12.0,
            MUTED,
        );
        let progress = if view.claimed {
            "complete".to_string()
        } else {
            view.progress_label.clone()
        };
        text(
            fonts,
            Face::Regular,
            &progress,
            left_x + 24.0,
            row_y + 50.0,
            11.5,
            if view.claimed { MUTED_DIM } else { CREAM_SOFT },
        );
        let bar_x = left_x + 24.0;
        let bar_y = row_y + 57.0;
        let bar_w = left_w - 32.0;
        fill_round_rect(bar_x, bar_y, bar_w, 4.0, 2.0, CARD);
        let fraction = if view.claimed {
            1.0
        } else {
            view.fraction.clamp(0.0, 1.0)
        };
        if fraction > 0.0 {
            fill_round_rect(
                bar_x,
                bar_y,
                (bar_w * fraction).max(4.0),
                4.0,
                2.0,
                if view.claimed { GOLD } else { SAGE },
            );
        }
    }
    text(
        fonts,
        Face::Italic,
        "Chapters complete on their own — no timers, no streaks.",
        left_x,
        p.y + p.h - 26.0,
        12.0,
        MUTED_DIM,
    );

    // --- Koi collection
    text_tracked(
        fonts,
        Face::Bold,
        "KOI",
        right_x,
        content_top + 14.0,
        11.5,
        alpha(MUTED, 0.9),
        2.0,
    );
    text_right(
        fonts,
        Face::Italic,
        &format!("{met_breeds} / {} breeds", BREED_DEFS.len()),
        right_x + right_w,
        content_top + 14.0,
        12.0,
        MUTED_DIM,
    );
    let gap = 12.0;
    let cell_w = (right_w - gap) * 0.5;
    let cell_h = 42.0;
    for (i, breed) in BREED_DEFS.iter().enumerate() {
        let col = i % 2;
        let row = i / 2;
        let x = right_x + col as f32 * (cell_w + gap);
        let y = content_top + 28.0 + row as f32 * cell_h;
        let seen = i < game.koi as usize;
        text(
            fonts,
            Face::Bold,
            breed.name,
            x,
            y + 14.0,
            14.5,
            if seen { CREAM } else { MUTED_DIM },
        );
        text(
            fonts,
            Face::Italic,
            if seen { breed.blurb } else { "not yet met" },
            x,
            y + 28.0,
            11.0,
            if seen { MUTED } else { alpha(MUTED_DIM, 0.75) },
        );
    }

    // The full 24-name collection: first meetings are recorded, later names cycle.
    text_tracked(
        fonts,
        Face::Bold,
        "NAMES",
        right_x,
        content_top + 172.0,
        11.5,
        alpha(MUTED, 0.9),
        2.0,
    );
    text_right(
        fonts,
        Face::Italic,
        &format!("{met_names} / {} names", KOI_NAMES.len()),
        right_x + right_w,
        content_top + 172.0,
        12.0,
        MUTED_DIM,
    );
    let name_cols = 4.0;
    let name_col_w = right_w / name_cols;
    for (i, name) in KOI_NAMES.iter().enumerate() {
        let col = i as f32 % name_cols;
        let row = (i as f32 / name_cols).floor();
        let x = right_x + col * name_col_w;
        let y = content_top + 188.0 + row * 15.0;
        if i < met_names {
            text(fonts, Face::Regular, name, x, y + 11.0, 11.5, CREAM_SOFT);
        } else {
            text(
                fonts,
                Face::Regular,
                "· · ·",
                x,
                y + 11.0,
                11.0,
                alpha(MUTED_DIM, 0.6),
            );
        }
    }

    // --- Pond notes
    let stats_y = content_top + 298.0;
    text_tracked(
        fonts,
        Face::Bold,
        "POND NOTES",
        right_x,
        stats_y,
        11.5,
        alpha(MUTED, 0.9),
        2.0,
    );
    let rows = [
        ("Ripples gathered", format_amount(game.total_earned)),
        ("Treats fed", format_amount(game.treats_fed as f64)),
        (
            "Koi invited",
            format_amount(game.koi.saturating_sub(START_KOI) as f64),
        ),
        (
            "Lilies grown",
            format_amount(game.lilies.saturating_sub(START_LILIES) as f64),
        ),
        ("Time by the pond", format_elapsed(game.pond_seconds)),
        ("Chapters", format!("{claimed} / {}", CHAPTER_DEFS.len())),
    ];
    for (i, (label, value)) in rows.iter().enumerate() {
        let y = stats_y + 24.0 + i as f32 * 23.0;
        text(fonts, Face::Regular, label, right_x, y, 12.5, MUTED);
        text_right(
            fonts,
            Face::Regular,
            value,
            right_x + right_w,
            y,
            13.0,
            CREAM_SOFT,
        );
        if i + 1 < rows.len() {
            draw_line(
                right_x,
                y + 7.0,
                right_x + right_w,
                y + 7.0,
                1.0,
                alpha(CARD_EDGE, 0.28),
            );
        }
    }
}

// --- Shop -------------------------------------------------------------------

pub fn draw_shop(fonts: &Fonts, game: &Game, layout: &Layout, ui: &Ui) {
    let p = layout.panel;
    rounded_shadow(p.x, p.y, p.w, p.h, 18.0);
    rounded_panel(p.x, p.y, p.w, p.h, 18.0, PANEL, PANEL_EDGE, 1.2);

    let header_base = p.y + PANEL_PAD + 22.0;
    text(
        fonts,
        Face::Bold,
        "Pond shop",
        p.x + 18.0,
        header_base,
        22.0,
        CREAM,
    );
    text_right(
        fonts,
        Face::Italic,
        "spend to grow",
        p.x + p.w - 18.0,
        header_base - 2.0,
        12.5,
        MUTED_DIM,
    );
    draw_line(
        p.x + 16.0,
        p.y + PANEL_PAD + HEADER_H + 4.0,
        p.x + p.w - 16.0,
        p.y + PANEL_PAD + HEADER_H + 4.0,
        1.0,
        alpha(CARD_EDGE, 0.55),
    );

    for upgrade in Upgrade::ALL {
        draw_card(fonts, game, layout, ui, upgrade, game.calm_motion);
    }
}

fn draw_card(fonts: &Fonts, game: &Game, layout: &Layout, ui: &Ui, upgrade: Upgrade, calm: bool) {
    let index = upgrade.index();
    let base = layout.cards[index];
    let pop_t = (ui.card_pop[index] / 0.38).clamp(0.0, 1.0);
    let deny_t = (ui.card_deny[index] / 0.45).clamp(0.0, 1.0);
    let grow = if calm { 2.0 } else { 4.5 } * ease_out_cubic(pop_t);
    let shake = if calm {
        0.0
    } else {
        (ui.time * 54.0).sin() * 3.2 * deny_t
    };
    let x = base.x - grow + shake;
    let y = base.y - grow;
    let w = base.w + 2.0 * grow;
    let h = base.h + 2.0 * grow;

    let hovered = ui.hovered == Some(upgrade);
    let affordable = game.can_afford(upgrade);

    let mut fill = if hovered { CARD_HOVER } else { CARD };
    if hovered && affordable {
        fill = mix(CARD_HOVER, WATER_LIGHT, 0.12);
    }
    if deny_t > 0.0 {
        fill = mix(fill, CORAL, 0.14 * deny_t);
    }
    let border = if deny_t > 0.0 {
        mix(CARD_EDGE, CORAL, deny_t)
    } else if pop_t > 0.0 {
        mix(CARD_EDGE, GOLD, pop_t)
    } else if hovered && affordable {
        GOLD_DEEP
    } else if hovered {
        CARD_EDGE_HOVER
    } else {
        CARD_EDGE
    };
    rounded_panel(x, y, w, h, 14.0, fill, border, 1.2);

    // Icon.
    let icon_bg = mix(fill, WATER_LIGHT, 0.45);
    disc(x + 35.0, y + 37.0, 20.0, icon_bg);
    ring(x + 35.0, y + 37.0, 20.0, 1.0, alpha(CARD_EDGE_HOVER, 0.55));
    match upgrade {
        Upgrade::Koi => draw_koi_icon(x + 35.0, y + 37.0, ui.time),
        Upgrade::Lily => draw_lily_icon(x + 35.0, y + 37.0, ui.time),
        Upgrade::Treat => draw_treat_icon(x + 35.0, y + 37.0, ui.time),
    }

    // Title and owned/effect line.
    text(
        fonts,
        Face::Bold,
        upgrade.title(),
        x + 65.0,
        y + 32.0,
        20.5,
        CREAM,
    );
    let sub = match upgrade {
        Upgrade::Koi => format!("{} in pond  ·  +{:.1}/sec", game.koi, game.koi_rate_each()),
        Upgrade::Lily => format!(
            "{} lilies  ·  +{}% flow",
            game.lilies,
            (LILY_FLOW_BONUS * 100.0).round() as i32
        ),
        Upgrade::Treat => format!(
            "Level {}  ·  each treat +{}",
            game.feed_level,
            game.treat_value() as u32
        ),
    };
    text(fonts, Face::Regular, &sub, x + 65.0, y + 50.5, 12.5, MUTED);

    // Price pill + keycap.
    let price = format_amount(game.cost(upgrade));
    let price_w = text_width(fonts, Face::Bold, &price, 16.0);
    let pill_w = (price_w + 24.0).max(58.0);
    let pill_h = 30.0;
    let pill_x = x + w - 14.0 - pill_w;
    let pill_y = y + 20.0;
    let pill_cx = pill_x + pill_w * 0.5;
    let pill_base = pill_y + 20.6;
    if affordable {
        let pill_fill = if hovered { GOLD_BRIGHT } else { GOLD };
        rounded_panel(
            pill_x, pill_y, pill_w, pill_h, 15.0, pill_fill, pill_fill, 1.0,
        );
        text_center(fonts, Face::Bold, &price, pill_cx, pill_base, 16.0, INK);
    } else {
        rounded_panel(pill_x, pill_y, pill_w, pill_h, 15.0, PANEL, CARD_EDGE, 1.2);
        text_center(
            fonts,
            Face::Bold,
            &price,
            pill_cx,
            pill_base,
            16.0,
            MUTED_DIM,
        );
    }
    let key_x = pill_x - 26.0;
    let key_y = y + 26.0;
    rounded_panel(key_x, key_y, 18.0, 18.0, 5.0, PANEL, CARD_EDGE, 1.0);
    text_center(
        fonts,
        Face::Bold,
        upgrade.key(),
        key_x + 9.0,
        key_y + 13.0,
        11.0,
        MUTED_DIM,
    );

    // Blurb along the bottom.
    let blurb_color = if hovered { CREAM_SOFT } else { MUTED };
    text(
        fonts,
        Face::Italic,
        upgrade.blurb(),
        x + 16.0,
        y + h - 13.0,
        13.0,
        blurb_color,
    );
}

// --- Icons ------------------------------------------------------------------

fn draw_koi_icon(cx: f32, cy: f32, t: f32) {
    let wag = (t * 2.2).sin() * 2.0;
    oval(cx + 1.0, cy + 6.0, 14.5, 6.0, -10.0, alpha(INK, 0.35));
    oval(cx - 11.0, cy + 1.0, 7.5, 4.8, -26.0 + wag, CORAL_SOFT);
    oval(cx, cy - 6.0, 4.5, 2.3, -40.0, alpha(CREAM, 0.7));
    oval(cx + 1.0, cy, 12.0, 5.5, -10.0, CREAM);
    oval(cx + 4.5, cy - 0.6, 5.0, 3.0, -10.0, CORAL);
    oval(cx - 4.0, cy + 2.4, 3.3, 2.1, -10.0, alpha(CORAL, 0.9));
    draw_circle(cx + 10.2, cy - 2.0, 1.7, INK);
    draw_circle(cx + 10.7, cy - 2.5, 0.6, CREAM);
}

fn draw_lily_icon(cx: f32, cy: f32, t: f32) {
    let cy = cy + (t * 1.1).sin() * 1.2;
    oval(cx + 1.0, cy + 5.0, 17.5, 12.0, -12.0, alpha(INK, 0.35));
    oval(cx, cy, 17.0, 12.0, -12.0, Color::from_hex(0x679f80));
    oval(
        cx - 1.0,
        cy - 0.5,
        13.5,
        9.0,
        -12.0,
        Color::from_hex(0x86bd98),
    );
    draw_triangle(
        vec2(cx + 1.0, cy - 1.0),
        vec2(cx + 12.0, cy + 5.0),
        vec2(cx + 8.0, cy - 6.0),
        Color::from_hex(0x1a3c38),
    );
    for i in 0..6 {
        let angle = i as f32 * std::f32::consts::TAU / 6.0 - 0.35;
        let px = cx - 2.0 + angle.cos() * 5.6;
        let py = cy - 3.0 + angle.sin() * 4.6;
        oval(px, py, 4.2, 2.3, angle.to_degrees(), PINK);
    }
    draw_circle(cx - 2.0, cy - 3.0, 2.9, GOLD);
}

fn draw_treat_icon(cx: f32, cy: f32, t: f32) {
    let bob = (t * 1.7).sin() * 1.0;
    oval(cx + 1.0, cy + 6.0, 15.5, 7.5, 0.0, alpha(INK, 0.35));
    let pellets = [
        (cx - 8.0, cy + 3.0, 5.4, Color::from_hex(0xe5c184)),
        (cx + 1.5, cy - 2.5 + bob, 6.2, Color::from_hex(0xf0d39a)),
        (cx + 9.0, cy + 3.5, 5.0, Color::from_hex(0xe9c98d)),
    ];
    for (px, py, r, color) in pellets {
        draw_circle(px, py, r, color);
        draw_circle(
            px - r * 0.28,
            py - r * 0.32,
            r * 0.44,
            alpha(GOLD_BRIGHT, 0.9),
        );
    }
    // A couple of warm glints so a treat reads as a small reward.
    let sparkle = 0.55 + 0.45 * (t * 2.4).sin();
    let glint = alpha(GOLD_BRIGHT, 0.85 * sparkle);
    draw_line(cx + 12.0, cy - 10.0, cx + 12.0, cy - 4.0, 1.3, glint);
    draw_line(cx + 9.0, cy - 7.0, cx + 15.0, cy - 7.0, 1.3, glint);
}

// --- Hint + toast -----------------------------------------------------------

pub fn draw_hint(fonts: &Fonts, layout: &Layout, ui: &Ui, calm_on: bool) {
    let message = if ui.clicks == 0 {
        "Click the water to drop a treat for your koi.".to_string()
    } else if calm_on {
        "Click water to feed  ·  1 / 2 / 3 buy  ·  J journal  ·  M calm motion (on)  ·  Esc saves & quits"
            .to_string()
    } else {
        "Click water to feed  ·  1 / 2 / 3 buy  ·  J journal  ·  M calm motion  ·  Esc saves & quits"
            .to_string()
    };
    let pulse = if ui.clicks == 0 {
        0.82 + 0.14 * (ui.time * 1.6).sin()
    } else {
        0.8
    };
    let x = 40.0;
    let baseline = layout.hint_y;
    text(
        fonts,
        Face::Regular,
        &message,
        x,
        baseline + 1.8,
        14.0,
        alpha(INK, 0.5),
    );
    text(
        fonts,
        Face::Regular,
        &message,
        x,
        baseline,
        14.0,
        alpha(CREAM_SOFT, pulse),
    );
}

pub fn draw_toast(fonts: &Fonts, layout: &Layout, ui: &Ui) {
    let Some(toast) = &ui.toast else {
        return;
    };
    let fade = (toast.remaining / 0.55).clamp(0.0, 1.0);
    let enter = ((toast.total - toast.remaining) / 0.28).clamp(0.0, 1.0);
    let y = layout.toast_y - 8.0 + 8.0 * ease_out_cubic(enter);
    let width = text_width(fonts, Face::Regular, &toast.text, 14.5);
    let pill_w = width + 42.0;
    let pill_h = 38.0;
    let x = (layout.w - pill_w) * 0.5;
    rounded_panel(
        x,
        y,
        pill_w,
        pill_h,
        19.0,
        alpha(PANEL, fade),
        alpha(GOLD_DEEP, 0.85 * fade),
        1.2,
    );
    text_center(
        fonts,
        Face::Regular,
        &toast.text,
        layout.w * 0.5,
        y + 24.0,
        14.5,
        alpha(CREAM, fade),
    );
}

/// Shown instead of the pond when the window is too small to lay out the HUD
/// and shop without clipping.
pub fn draw_too_small(fonts: &Fonts, w: f32, h: f32) {
    let cx = w * 0.5;
    let cy = h * 0.5;
    let title = "Stillwater";
    let title_w = text_width(fonts, Face::Regular, title, 36.0);
    text_shadowed(
        fonts,
        Face::Regular,
        title,
        cx - title_w * 0.5,
        cy - 24.0,
        36.0,
        CREAM,
    );

    let subtitle = "a little more room, please";
    let subtitle_w = text_width(fonts, Face::Italic, subtitle, 16.5);
    text_shadowed(
        fonts,
        Face::Italic,
        subtitle,
        cx - subtitle_w * 0.5,
        cy + 8.0,
        16.5,
        MUTED,
    );

    let note = format!(
        "Resize the window to at least {} × {} to keep tending the pond.",
        MIN_W as i32, MIN_H as i32
    );
    let note_w = text_width(fonts, Face::Regular, &note, 14.0);
    text_shadowed(
        fonts,
        Face::Regular,
        &note,
        cx - note_w * 0.5,
        cy + 40.0,
        14.0,
        alpha(CREAM_SOFT, 0.85),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn center(rect: Rect) -> Vec2 {
        vec2(rect.x + rect.w * 0.5, rect.y + rect.h * 0.5)
    }

    #[test]
    fn default_layout_keeps_ui_clicks_out_of_the_water() {
        let layout = Layout::new(1280.0, 800.0);
        let hud_center = center(layout.hud);
        // The HUD overlaps the play rect; over_ui is what stops a treat landing there.
        assert!(layout.in_pond(hud_center));
        assert!(layout.over_ui(hud_center));

        let panel_center = center(layout.panel);
        assert!(layout.over_ui(panel_center));
        assert!(!layout.in_pond(panel_center));

        let calm_center = center(layout.calm);
        assert!(layout.over_ui(calm_center));
        assert!(!layout.in_pond(calm_center));

        let journal_center = center(layout.journal_button);
        assert!(layout.over_ui(journal_center));
        assert!(!layout.in_pond(journal_center));

        // Open water away from every panel is a valid feeding spot.
        let water = vec2(300.0, 420.0);
        assert!(layout.in_pond(water));
        assert!(!layout.over_ui(water));
        assert_eq!(layout.card_at(water), None);
    }

    #[test]
    fn journal_layout_fits_and_top_controls_do_not_overlap() {
        for (w, h) in [
            (1280.0, 800.0),
            (1600.0, 1000.0),
            (1024.0, 700.0),
            (980.0, 640.0),
        ] {
            let layout = Layout::new(w, h);
            assert!(layout.journal_button.x + layout.journal_button.w < layout.calm.x);
            assert!(layout.calm.x + layout.calm.w <= w - 20.0);
            assert!(layout.hud.x + layout.hud.w < layout.journal_button.x);
            assert!(layout.journal.x >= 0.0 && layout.journal.y >= 0.0);
            assert!(layout.journal.x + layout.journal.w <= w);
            assert!(layout.journal.y + layout.journal.h <= h);
            assert!(layout.journal.w >= 560.0 && layout.journal.h >= 420.0);
        }
    }

    #[test]
    fn shop_cards_are_inside_the_panel_and_do_not_overlap() {
        for (w, h) in [(1280.0, 800.0), (1600.0, 1000.0), (1024.0, 700.0)] {
            let layout = Layout::new(w, h);
            assert!(layout.cards.iter().all(|card| {
                card.x >= layout.panel.x
                    && card.y >= layout.panel.y
                    && card.x + card.w <= layout.panel.x + layout.panel.w
                    && card.y + card.h <= layout.panel.y + layout.panel.h
            }));
            for (i, card) in layout.cards.iter().enumerate() {
                let c = center(*card);
                assert_eq!(layout.card_at(c), Upgrade::from_index(i));
                for (j, other) in layout.cards.iter().enumerate() {
                    if i == j {
                        continue;
                    }
                    assert!(!card.contains(center(*other)));
                    assert!(!other.contains(c));
                }
            }
        }
    }
}
