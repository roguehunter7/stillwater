//! Headless tools for Stillwater: balance simulation and content inspection.
//!
//! `stillwater-cli simulate` plays the economy with a simple policy at a fixed
//! step, so balance changes can be compared without opening the game.

use stillwater_core::{
    CHAPTER_DEFS, FEED_COOLDOWN, Game, LILY_FLOW_BONUS, TREAT_STEP, Upgrade, format_amount,
    format_rate,
};

const USAGE: &str = "\
stillwater-cli — headless tools for Stillwater

USAGE:
    stillwater-cli simulate [OPTIONS]
    stillwater-cli chapters

SIMULATE OPTIONS:
    --hours <N>              Simulated hours (default: 6)
    --strategy <smart|idle|passive>
                             smart: best-payback buys + treats; idle: best-payback koi/lily buys,
                             never buys treats; passive: never buys. Idle/smart feed at the chosen
                             rate; passive does not (default: smart)
    --treats-per-min <N>     Active feeding rate in treats per minute (default: 6)
    --help                   Show this help

EXAMPLES:
    stillwater-cli simulate
    stillwater-cli simulate --hours 24 --treats-per-min 12
    stillwater-cli simulate --strategy idle --treats-per-min 120
    stillwater-cli simulate --strategy passive --hours 1
";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Strategy {
    Smart,
    Idle,
    Passive,
}

struct SimOptions {
    hours: f64,
    strategy: Strategy,
    treats_per_min: f64,
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("chapters") => print_chapters(),
        Some("simulate") => match parse_options(&args[1..]) {
            Ok(options) => simulate(&options),
            Err(message) => {
                eprintln!("{message}\n\n{USAGE}");
                std::process::exit(2);
            }
        },
        Some("--help" | "-h" | "help") | None => println!("{USAGE}"),
        Some(other) => {
            eprintln!("unknown command: {other}\n\n{USAGE}");
            std::process::exit(2);
        }
    }
}

fn parse_options(args: &[String]) -> Result<SimOptions, String> {
    let mut options = SimOptions {
        hours: 6.0,
        strategy: Strategy::Smart,
        treats_per_min: 6.0,
    };
    let mut index = 0;
    while index < args.len() {
        let flag = args[index].as_str();
        let value = args
            .get(index + 1)
            .ok_or_else(|| format!("missing value for {flag}"))?;
        match flag {
            "--hours" => {
                options.hours = value.parse().map_err(|_| format!("bad --hours: {value}"))?;
                if !options.hours.is_finite() || options.hours <= 0.0 || options.hours > 720.0 {
                    return Err("--hours must be between 0 and 720".into());
                }
            }
            "--strategy" => {
                options.strategy = match value.as_str() {
                    "smart" => Strategy::Smart,
                    "idle" => Strategy::Idle,
                    "passive" => Strategy::Passive,
                    other => return Err(format!("unknown strategy: {other}")),
                };
            }
            "--treats-per-min" => {
                options.treats_per_min = value
                    .parse()
                    .map_err(|_| format!("bad --treats-per-min: {value}"))?;
                if !options.treats_per_min.is_finite() || options.treats_per_min < 0.0 {
                    return Err("--treats-per-min must be zero or positive".into());
                }
            }
            "--help" | "-h" => {
                println!("{USAGE}");
                std::process::exit(0);
            }
            other => return Err(format!("unknown option: {other}")),
        }
        index += 2;
    }
    Ok(options)
}

fn print_chapters() {
    println!("Stillwater chapters (auto-complete, no failure):");
    for def in CHAPTER_DEFS {
        println!(
            "  {:<16} {:<22} need {:<42} reward {}",
            def.id,
            def.title,
            def.requirement.label(),
            format_amount(def.reward)
        );
    }
}

fn simulate(options: &SimOptions) {
    let dt = 0.25;
    let total_seconds = options.hours * 3_600.0;
    let total_ticks = (total_seconds / dt).round() as u64;
    let feeding = options.strategy != Strategy::Passive && options.treats_per_min > 0.0;
    let treats_per_min = if feeding { options.treats_per_min } else { 0.0 };
    let treats_per_sec = treats_per_min / 60.0;
    // Only the smart policy buys treat upgrades; an idle feeder clicks but keeps
    // koi/lily upgrades first.
    let treat_buy_rate = if options.strategy == Strategy::Smart {
        treats_per_sec
    } else {
        0.0
    };
    let treat_interval = if feeding {
        60.0 / treats_per_min
    } else {
        f64::INFINITY
    };
    let mut game = Game::new();
    // First treat lands after half a second, not on the exact start frame.
    let mut next_treat = if feeding { 0.5 } else { f64::INFINITY };
    let mut chapter_times: Vec<(f64, String, f64)> = Vec::new();

    println!(
        "Stillwater balance — {:.1}h, strategy {}, {:.1} treats/min",
        options.hours,
        match options.strategy {
            Strategy::Smart => "smart",
            Strategy::Idle => "idle",
            Strategy::Passive => "passive",
        },
        treats_per_min
    );
    println!("Step: {dt:.2}s fixed | first treat at 0.5s | treat travel ignored\n");

    for tick in 0..=total_ticks {
        let t = tick as f64 * dt;
        // Feed at the chosen rate. FEED_COOLDOWN caps how fast clicks can land.
        let min_interval = FEED_COOLDOWN.max(0.0);
        while (t + 1e-9) >= next_treat && next_treat <= total_seconds + 1e-9 {
            game.add_treats(1, game.treat_value());
            next_treat += treat_interval.max(min_interval);
        }

        // Claim chapters and buy upgrades; keep buying while something is affordable.
        loop {
            for claim in game.claim_chapters() {
                chapter_times.push((t, claim.title.to_string(), claim.reward));
            }
            if options.strategy == Strategy::Passive {
                break;
            }
            let Some(upgrade) = best_upgrade(&game, treat_buy_rate) else {
                break;
            };
            if game.buy(upgrade).is_none() {
                break;
            }
        }
        // Claim after the last purchase of this tick.
        for claim in game.claim_chapters() {
            chapter_times.push((t, claim.title.to_string(), claim.reward));
        }

        if tick < total_ticks {
            game.tick(dt);
        }
    }

    println!("Chapters completed:");
    if chapter_times.is_empty() {
        println!("  (none)");
    }
    for (t, title, reward) in &chapter_times {
        println!(
            "  [{:>8}]  {:<22} +{} ripples",
            clock(*t),
            title,
            format_amount(*reward)
        );
    }
    let claimed = chapter_times.len();
    println!();
    println!(
        "Final after {:.1}h: {} ripples, {} income, {} koi, {} lilies, treat lvl {}",
        options.hours,
        format_amount(game.ripples),
        format_rate(game.rate()),
        game.koi,
        game.lilies,
        game.feed_level
    );
    println!(
        "Lifetime: {} earned, {} treats fed, {} chapters ({}/{})",
        format_amount(game.total_earned),
        game.treats_fed,
        claimed,
        claimed,
        CHAPTER_DEFS.len()
    );
}

/// Pick the affordable upgrade with the shortest simple payback time
/// (cost / ripples-per-second added). Treats are valued at the current click rate.
fn best_upgrade(game: &Game, treats_per_sec: f64) -> Option<Upgrade> {
    let mut best: Option<(Upgrade, f64)> = None;
    for upgrade in Upgrade::ALL {
        if !game.can_afford(upgrade) {
            continue;
        }
        let gain = match upgrade {
            Upgrade::Koi => game.koi_rate_each(),
            Upgrade::Lily => {
                game.rate() * LILY_FLOW_BONUS / (1.0 + LILY_FLOW_BONUS * game.lilies as f64)
            }
            Upgrade::Treat => TREAT_STEP * treats_per_sec,
        };
        if gain <= 0.0 {
            continue;
        }
        let payback = game.cost(upgrade) / gain;
        if best.is_none_or(|(_, current)| payback < current) {
            best = Some((upgrade, payback));
        }
    }
    best.map(|(upgrade, _)| upgrade)
}

fn clock(seconds: f64) -> String {
    let total = seconds.max(0.0).floor() as u64;
    let hours = total / 3_600;
    let minutes = (total % 3_600) / 60;
    let seconds = total % 60;
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes:02}:{seconds:02}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn payback_prefers_koi_at_low_click_rates_and_treats_at_high_ones() {
        let mut game = Game::new();
        game.ripples = 1_000.0;
        assert_eq!(best_upgrade(&game, 0.1), Some(Upgrade::Koi));
        assert_eq!(best_upgrade(&game, 10.0), Some(Upgrade::Treat));
        game.ripples = 0.0;
        assert_eq!(best_upgrade(&game, 0.1), None);
    }

    #[test]
    fn clock_formats_minutes_and_hours() {
        assert_eq!(clock(0.0), "00:00");
        assert_eq!(clock(75.0), "01:15");
        assert_eq!(clock(3_661.0), "1:01:01");
    }
}
