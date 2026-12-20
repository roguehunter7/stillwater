//! Stillwater — a quiet koi pond idle game.

mod autopilot;
mod pond;
mod theme;
mod ui;

use autopilot::Autopilot;
use macroquad::prelude::*;
use pond::{Backdrop, Pond};
use std::path::{Path, PathBuf};
use stillwater_core::{
    AUTOSAVE_SECS, BREED_DEFS, FEED_COOLDOWN, Game, LoadStatus, Upgrade, breed_for_koi,
    default_save_path, default_screenshot_dir, format_amount, load_game, now_unix, save_game,
};
use theme::Fonts;
use ui::{
    Layout, MIN_H, MIN_W, Ui, draw_calm_button, draw_hint, draw_hud, draw_journal,
    draw_journal_button, draw_shop, draw_toast, draw_too_small,
};

fn window_conf() -> Conf {
    Conf {
        window_title: "Stillwater".to_owned(),
        // Initial raw size only; `main` requests a logical 1280x720 canvas once
        // the DPI scale is known, so the layout fits laptops (1366x768, 13" Retina)
        // and high-DPI desktops alike.
        window_width: 1280,
        window_height: 720,
        window_resizable: true,
        sample_count: 4,
        ..Default::default()
    }
}

#[macroquad::main(window_conf)]
async fn main() {
    // We handle the window-close button ourselves, so progress is saved
    // before the process exits.
    prevent_quit();

    // `window_conf` sets a raw pixel size before the DPI scale is known. Ask for
    // a fixed *logical* 1280x720 canvas so the layout is the same on 1x, 1.25x,
    // and Retina desktops. On a 1.25x display this opens a 1600x900 window; on a
    // 1x display it stays 1280x720. Layout supports down to 980x640.
    for _ in 0..4 {
        if (screen_width() - 1280.0).abs() <= 0.5 && (screen_height() - 720.0).abs() <= 0.5 {
            break;
        }
        request_new_screen_size(1280.0, 720.0);
        next_frame().await;
    }

    let save_path = default_save_path();
    let loaded = load_game(&save_path, now_unix());
    let mut game = loaded.game;
    let can_save = loaded.can_save;
    println!("Stillwater — pond saved at {}", save_path.display());

    let mut layout = Layout::new(screen_width(), screen_height());
    let mut pond = Pond::new(layout.play);
    pond.sync(&game, &layout, false);
    let mut ui = Ui::new();
    let fonts = Fonts::load();
    let backdrop = Backdrop::load();
    let mut autopilot = Autopilot::from_env(&layout);
    // A migrated or hand-edited save might already satisfy chapters; claim them
    // once before showing load notices (welcome-back takes priority over this).
    claim_chapters(&mut game, &mut pond, &mut ui, &layout);

    match &loaded.status {
        LoadStatus::Fresh | LoadStatus::Loaded => {}
        LoadStatus::RecoveredBackup => ui.notify("Save restored from backup.", 4.5),
        LoadStatus::RecoveredInterrupted => {
            ui.notify("Save recovered from an interrupted write.", 4.5)
        }
        LoadStatus::Unreadable(_) => {
            ui.notify("Couldn't read the old save — starting a fresh pond.", 7.0)
        }
        LoadStatus::Incompatible(message) => ui.notify(message.clone(), 12.0),
    }
    if loaded.offline_earned >= 1.0 {
        ui.notify(
            format!(
                "Welcome back — the pond gathered {} ripples while you were away.",
                format_amount(loaded.offline_earned)
            ),
            7.0,
        );
    }

    let mut autosave_timer = AUTOSAVE_SECS;
    let mut feed_cooldown = 0.0_f64;
    let mut last_save_error: Option<String> = None;
    let mut confirm_unsaved_quit = false;
    let mut backdrop_time = 0.0_f32;
    let mut shot_seq: u32 = 0;
    let mut last_time = get_time();

    loop {
        let now_seconds = get_time();
        let real_dt = (now_seconds - last_time).max(0.0);
        last_time = now_seconds;
        let dt = real_dt.min(0.1) as f32;

        let w = screen_width();
        let h = screen_height();
        if (w - layout.w).abs() > 0.5 || (h - layout.h).abs() > 0.5 {
            layout = Layout::new(w, h);
        }
        let too_small = w < MIN_W || h < MIN_H;
        backdrop_time += dt * if game.calm_motion { 0.45 } else { 1.0 };

        // Real input, optionally overridden by the scripted autopilot.
        let mut mouse = vec2(mouse_position().0, mouse_position().1);
        let mut click = is_mouse_button_pressed(MouseButton::Left);
        let escape = is_key_pressed(KeyCode::Escape);
        let mut quit = is_quit_requested();
        let mut shot_requests: Vec<PathBuf> = Vec::new();
        if let Some(auto) = autopilot.as_mut() {
            let input = auto.frame(dt, &layout);
            mouse = input.mouse;
            click = input.click;
            quit = input.quit;
            for name in input.shots {
                shot_requests.push(auto.dir.join(name));
            }
        }
        if is_key_pressed(KeyCode::F12) {
            shot_seq = shot_seq.wrapping_add(1);
            shot_requests.push(
                default_screenshot_dir().join(format!("stillwater-{}-{shot_seq}.png", now_unix())),
            );
        }

        ui.update(dt, mouse, &layout);
        feed_cooldown = (feed_cooldown - real_dt).max(0.0);
        autosave_timer -= real_dt;

        // --- Input ----------------------------------------------------------
        if !too_small {
            // Esc closes the journal first; with the journal closed it quits.
            if escape {
                if ui.journal_open {
                    ui.journal_open = false;
                } else {
                    quit = true;
                }
            }
            if is_key_pressed(KeyCode::J) {
                ui.journal_open = !ui.journal_open;
            }
            if click {
                if layout.journal_button.contains(mouse) {
                    ui.journal_open = !ui.journal_open;
                } else if layout.calm.contains(mouse) {
                    toggle_calm(&mut game, &mut ui);
                } else if ui.journal_open {
                    // Clicking outside the journal closes it; clicks on the
                    // panel are swallowed so the pond cannot be fed through it.
                    if !layout.journal.contains(mouse) {
                        ui.journal_open = false;
                    }
                } else if let Some(upgrade) = layout.card_at(mouse) {
                    try_buy(
                        upgrade, &mut game, &mut pond, &mut ui, &layout, can_save, &save_path,
                    );
                } else if layout.in_pond(mouse) && !layout.over_ui(mouse) && feed_cooldown <= 0.0 {
                    if pond.drop_food(mouse, game.treat_value(), layout.play) {
                        feed_cooldown = FEED_COOLDOWN;
                        ui.fed();
                    } else {
                        ui.notify("The koi have plenty of treats for now.", 2.0);
                    }
                }
            }
            if !ui.journal_open {
                for (key, upgrade) in [
                    (KeyCode::Key1, Upgrade::Koi),
                    (KeyCode::Key2, Upgrade::Lily),
                    (KeyCode::Key3, Upgrade::Treat),
                ] {
                    if is_key_pressed(key) {
                        try_buy(
                            upgrade, &mut game, &mut pond, &mut ui, &layout, can_save, &save_path,
                        );
                    }
                }
                if is_key_pressed(KeyCode::M) {
                    toggle_calm(&mut game, &mut ui);
                }
            }
        } else if escape {
            quit = true;
        }

        // --- Simulate -------------------------------------------------------
        game.tick(real_dt.min(1.0));
        if !too_small {
            let (earned, treats) = pond.update(dt, &layout, game.calm_motion);
            if treats > 0 || earned > 0.0 {
                game.add_treats(treats, earned);
            }
            claim_chapters(&mut game, &mut pond, &mut ui, &layout);
        }

        // --- Save / quit (after input and simulation, so nothing is dropped) --
        if quit || autosave_timer <= 0.0 {
            let mut save_failed = false;
            if can_save {
                match save_game(&save_path, &game, now_unix()) {
                    Ok(()) => {
                        last_save_error = None;
                        confirm_unsaved_quit = false;
                    }
                    Err(error) => {
                        save_failed = true;
                        let message = error.to_string();
                        if last_save_error.as_deref() != Some(message.as_str()) {
                            ui.notify(format!("Couldn't save the pond: {message}"), 4.5);
                            last_save_error = Some(message);
                        }
                    }
                }
            }
            autosave_timer = AUTOSAVE_SECS;
            if quit {
                if !save_failed || !can_save || confirm_unsaved_quit {
                    break;
                }
                // Stay open so the player can fix the problem; a second quit
                // request exits without saving.
                confirm_unsaved_quit = true;
                ui.notify(
                    "Couldn't save the pond. Press Esc or close the window again to quit without saving.",
                    7.0,
                );
                autosave_timer = 1.0;
            }
        }

        // --- Render ---------------------------------------------------------
        clear_background(theme::WATER_DEEP);
        backdrop.draw(w, h, backdrop_time);
        if too_small {
            draw_too_small(&fonts, w, h);
        } else {
            pond.draw(&fonts, &layout, game.calm_motion);
            draw_hud(&fonts, &game);
            draw_shop(&fonts, &game, &layout, &ui);
            draw_hint(&fonts, &layout, &ui, game.calm_motion);
            if ui.journal_open {
                draw_journal(&fonts, &game, &layout);
            }
            draw_calm_button(&fonts, &layout, &ui, game.calm_motion);
            draw_journal_button(&fonts, &layout, &ui);
            draw_toast(&fonts, &layout, &ui);
        }

        // Flush this frame's geometry and read it back before the swap.
        for path in shot_requests {
            if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
                let _ = std::fs::create_dir_all(parent);
            }
            let image = get_screen_data();
            let shown = path.to_string_lossy();
            // macroquad's export_png panics on failure; keep a bad path or full
            // disk from taking the pond down.
            let written = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                image.export_png(&shown);
            }))
            .is_ok();
            if written {
                if autopilot.is_none() {
                    ui.notify(format!("Screenshot saved to {}.", path.display()), 3.0);
                }
            } else {
                eprintln!("screenshot failed: {}", path.display());
                if autopilot.is_none() {
                    ui.notify(
                        format!("Couldn't save a screenshot to {}.", path.display()),
                        3.5,
                    );
                }
            }
        }

        next_frame().await;
    }
}

fn toggle_calm(game: &mut Game, ui: &mut Ui) {
    game.calm_motion = !game.calm_motion;
    ui.notify(
        if game.calm_motion {
            "Calm motion on — the pond moves more gently."
        } else {
            "Calm motion off."
        },
        2.2,
    );
}

/// Claim any newly completed chapters, celebrate in the pond, and tell the
/// player in one quiet toast.
fn claim_chapters(game: &mut Game, pond: &mut Pond, ui: &mut Ui, layout: &Layout) {
    let claims = game.claim_chapters();
    if claims.is_empty() {
        return;
    }
    let total: f64 = claims.iter().map(|claim| claim.reward).sum();
    pond.celebrate(layout.play, game.calm_motion, total);
    if claims.len() == 1 {
        ui.notify(
            format!(
                "Chapter complete — {} · +{} ripples",
                claims[0].title,
                format_amount(claims[0].reward)
            ),
            4.5,
        );
    } else {
        ui.notify(
            format!(
                "{} chapters complete — +{} ripples",
                claims.len(),
                format_amount(total)
            ),
            5.0,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn try_buy(
    upgrade: Upgrade,
    game: &mut Game,
    pond: &mut Pond,
    ui: &mut Ui,
    layout: &Layout,
    can_save: bool,
    save_path: &Path,
) {
    if let Some(_cost) = game.buy(upgrade) {
        pond.sync(game, layout, true);
        ui.bought(upgrade);
        if upgrade == Upgrade::Koi {
            let index = game.koi.saturating_sub(1) as usize;
            if index < BREED_DEFS.len() {
                ui.notify(
                    format!("A new breed joins the pond: {}.", breed_for_koi(index).name),
                    2.8,
                );
            }
        }
        if can_save && let Err(error) = save_game(save_path, game, now_unix()) {
            ui.notify(format!("Couldn't save the pond: {error}"), 4.0);
        }
    } else {
        ui.denied(upgrade);
    }
}
