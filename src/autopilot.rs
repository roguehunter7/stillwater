//! A small scripted self-play used for development screenshots and smoke tests.
//! It is only active when `STILLWATER_AUTOPILOT` points at an output directory.
//! It drives the same mouse/click/quit input path as a real player.

use crate::ui::Layout;
use macroquad::prelude::*;
use std::path::PathBuf;
use stillwater_core::Upgrade;

pub struct FrameInput {
    pub mouse: Vec2,
    pub click: bool,
    pub quit: bool,
    pub shots: Vec<String>,
}

enum Step {
    MoveCard(Upgrade),
    ClickCard(Upgrade),
    ClickWater(f32, f32),
    ClickCalm,
    ClickJournal,
    Shot(&'static str),
    Quit,
}

struct Action {
    at: f32,
    step: Step,
}

pub struct Autopilot {
    pub dir: PathBuf,
    elapsed: f32,
    cursor: Vec2,
    next: usize,
    actions: Vec<Action>,
}

impl Autopilot {
    pub fn from_env(layout: &Layout) -> Option<Self> {
        let dir = PathBuf::from(std::env::var_os("STILLWATER_AUTOPILOT")?);
        if let Err(error) = std::fs::create_dir_all(&dir) {
            eprintln!("autopilot: couldn't create {}: {error}", dir.display());
            return None;
        }
        let action = |at: f32, step: Step| Action { at, step };
        let actions = vec![
            action(0.35, Step::MoveCard(Upgrade::Koi)),
            action(0.65, Step::Shot("01-start.png")),
            action(0.95, Step::ClickCard(Upgrade::Koi)),
            action(1.20, Step::Shot("02-koi.png")),
            action(1.50, Step::ClickWater(0.46, 0.48)),
            action(1.75, Step::ClickWater(0.56, 0.55)),
            action(2.00, Step::ClickWater(0.64, 0.62)),
            action(2.60, Step::Shot("03-feeding.png")),
            action(2.95, Step::ClickCard(Upgrade::Lily)),
            action(3.25, Step::Shot("04-lily.png")),
            action(3.60, Step::ClickCard(Upgrade::Treat)),
            action(3.90, Step::Shot("05-treats.png")),
            action(4.35, Step::ClickJournal),
            action(4.65, Step::Shot("06-journal.png")),
            action(4.95, Step::ClickJournal),
            action(5.25, Step::ClickCalm),
            action(5.55, Step::Shot("07-calm.png")),
            action(5.85, Step::Quit),
        ];
        let cursor = card_center(layout, Upgrade::Koi);
        Some(Self {
            dir,
            elapsed: 0.0,
            cursor,
            next: 0,
            actions,
        })
    }

    pub fn frame(&mut self, dt: f32, layout: &Layout) -> FrameInput {
        self.elapsed += dt;
        let mut input = FrameInput {
            mouse: self.cursor,
            click: false,
            quit: false,
            shots: Vec::new(),
        };
        while self.next < self.actions.len() && self.actions[self.next].at <= self.elapsed {
            match self.actions[self.next].step {
                Step::MoveCard(upgrade) => {
                    self.cursor = card_center(layout, upgrade);
                }
                Step::ClickCard(upgrade) => {
                    self.cursor = card_center(layout, upgrade);
                    input.click = true;
                }
                Step::ClickWater(fx, fy) => {
                    self.cursor = water_pos(layout, fx, fy);
                    input.click = true;
                }
                Step::ClickCalm => {
                    self.cursor = vec2(
                        layout.calm.x + layout.calm.w * 0.5,
                        layout.calm.y + layout.calm.h * 0.5,
                    );
                    input.click = true;
                }
                Step::ClickJournal => {
                    let button = layout.journal_button;
                    self.cursor = vec2(button.x + button.w * 0.5, button.y + button.h * 0.5);
                    input.click = true;
                }
                Step::Shot(name) => input.shots.push(name.to_string()),
                Step::Quit => input.quit = true,
            }
            self.next += 1;
        }
        input.mouse = self.cursor;
        input
    }
}

fn card_center(layout: &Layout, upgrade: Upgrade) -> Vec2 {
    let card = layout.cards[upgrade.index()];
    vec2(card.x + card.w * 0.5, card.y + card.h * 0.5)
}

fn water_pos(layout: &Layout, fx: f32, fy: f32) -> Vec2 {
    let play = layout.play;
    vec2(play.x + play.w * fx, play.y + play.h * fy)
}
