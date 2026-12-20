//! Pure game rules and persistence for Stillwater.
//!
//! Nothing in this module touches rendering or macroquad, so the economy and
//! save/load behaviour can be tested headlessly with `cargo test`.

use serde::{Deserialize, Serialize};
use std::fmt;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::content::*;

// Balance constants, upgrade definitions, koi breeds/names, and chapters all
// live in `content.rs` so the game and the CLI share one source of truth.

// --- Game state ------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub struct Game {
    pub ripples: f64,
    pub koi: u32,
    pub lilies: u32,
    pub feed_level: u32,
    pub total_earned: f64,
    pub calm_motion: bool,
    /// Lifetime count of eaten treats; feeds the journal and treat chapters.
    pub treats_fed: u64,
    /// Seconds spent actively watching/playing the pond (not offline time).
    pub pond_seconds: f64,
    /// Stable chapter ids whose ripple rewards have been granted.
    pub claimed_chapters: Vec<String>,
}

impl Default for Game {
    fn default() -> Self {
        Self::new()
    }
}

/// Read-only view of one chapter for the journal and HUD.
#[derive(Debug, Clone, PartialEq)]
pub struct ChapterView {
    pub index: usize,
    pub id: &'static str,
    pub title: &'static str,
    pub blurb: &'static str,
    pub completion: &'static str,
    pub requirement_label: String,
    pub progress_label: String,
    pub hud_progress: String,
    pub fraction: f32,
    pub complete: bool,
    pub claimed: bool,
    pub reward: f64,
}

/// A chapter whose reward was just granted this call.
#[derive(Debug, Clone, PartialEq)]
pub struct ChapterClaim {
    pub id: &'static str,
    pub title: &'static str,
    pub reward: f64,
}

impl Game {
    pub fn new() -> Self {
        Self {
            ripples: START_RIPPLES,
            koi: START_KOI,
            lilies: START_LILIES,
            feed_level: 0,
            total_earned: 0.0,
            calm_motion: false,
            treats_fed: 0,
            pond_seconds: 0.0,
            claimed_chapters: Vec::new(),
        }
    }

    /// Current idle income, in ripples per second.
    pub fn rate(&self) -> f64 {
        BASE_KOI_RATE * self.koi as f64 * (1.0 + LILY_FLOW_BONUS * self.lilies as f64)
    }

    /// Idle income each koi adds at the current lily count.
    pub fn koi_rate_each(&self) -> f64 {
        BASE_KOI_RATE * (1.0 + LILY_FLOW_BONUS * self.lilies as f64)
    }

    /// Ripples awarded for one eaten treat at the current feed level.
    pub fn treat_value(&self) -> f64 {
        TREAT_BASE + TREAT_STEP * self.feed_level as f64
    }

    pub fn add_ripples(&mut self, amount: f64) {
        if amount.is_finite() && amount > 0.0 {
            self.ripples += amount;
            self.total_earned += amount;
        }
    }

    /// Record eaten treats and their ripples. Returns true if anything was added.
    pub fn add_treats(&mut self, count: u32, earned: f64) -> bool {
        if count == 0 {
            return false;
        }
        self.treats_fed = self.treats_fed.saturating_add(count as u64);
        self.add_ripples(earned);
        true
    }

    /// Advance idle income by `dt` seconds.
    pub fn tick(&mut self, dt: f64) {
        if dt.is_finite() && dt > 0.0 {
            let earned = self.rate() * dt;
            self.add_ripples(earned);
            self.pond_seconds += dt;
        }
    }

    pub fn cost(&self, upgrade: Upgrade) -> f64 {
        let def = upgrade.def();
        match upgrade {
            Upgrade::Koi => scaled_cost(
                def.base_cost,
                def.growth,
                self.koi.saturating_sub(START_KOI),
            ),
            Upgrade::Lily => scaled_cost(
                def.base_cost,
                def.growth,
                self.lilies.saturating_sub(START_LILIES),
            ),
            Upgrade::Treat => scaled_cost(def.base_cost, def.growth, self.feed_level),
        }
    }

    pub fn can_afford(&self, upgrade: Upgrade) -> bool {
        self.ripples >= self.cost(upgrade)
    }

    /// Buy an upgrade if affordable. Returns the price paid.
    pub fn buy(&mut self, upgrade: Upgrade) -> Option<f64> {
        let cost = self.cost(upgrade);
        if self.ripples < cost {
            return None;
        }
        self.ripples -= cost;
        match upgrade {
            Upgrade::Koi => self.koi += 1,
            Upgrade::Lily => self.lilies += 1,
            Upgrade::Treat => self.feed_level += 1,
        }
        Some(cost)
    }

    /// Every chapter with current progress and claim state, in order.
    pub fn chapter_views(&self) -> Vec<ChapterView> {
        CHAPTER_DEFS
            .iter()
            .enumerate()
            .map(|(index, def)| {
                let claimed = self.claimed_chapters.iter().any(|id| id == def.id);
                ChapterView {
                    index,
                    id: def.id,
                    title: def.title,
                    blurb: def.blurb,
                    completion: def.completion,
                    requirement_label: def.requirement.label(),
                    progress_label: def.requirement.progress_label(
                        self.koi,
                        self.lilies,
                        self.treats_fed,
                    ),
                    hud_progress: def.requirement.compact_progress_label(
                        self.koi,
                        self.lilies,
                        self.treats_fed,
                    ),
                    fraction: def
                        .requirement
                        .fraction(self.koi, self.lilies, self.treats_fed),
                    complete: def.requirement.met(self.koi, self.lilies, self.treats_fed),
                    claimed,
                    reward: def.reward,
                }
            })
            .collect()
    }

    /// The first chapter that has not been claimed yet, for the HUD.
    pub fn next_chapter(&self) -> Option<ChapterView> {
        self.chapter_views().into_iter().find(|view| !view.claimed)
    }

    /// Mark every newly met chapter as claimed and grant its ripple reward.
    /// Chapters never gate each other, so a single pass is enough.
    pub fn claim_chapters(&mut self) -> Vec<ChapterClaim> {
        let mut claims = Vec::new();
        for def in CHAPTER_DEFS.iter() {
            if self.claimed_chapters.iter().any(|id| id == def.id) {
                continue;
            }
            if def.requirement.met(self.koi, self.lilies, self.treats_fed) {
                self.claimed_chapters.push(def.id.to_string());
                self.add_ripples(def.reward);
                claims.push(ChapterClaim {
                    id: def.id,
                    title: def.title,
                    reward: def.reward,
                });
            }
        }
        claims
    }

    /// Ripples the pond would gather after being away for `elapsed_secs`.
    pub fn offline_earned(&self, elapsed_secs: f64) -> f64 {
        if !elapsed_secs.is_finite() || elapsed_secs <= 0.0 {
            return 0.0;
        }
        let secs = elapsed_secs.min(OFFLINE_CAP_SECS);
        self.rate() * secs * OFFLINE_EFFICIENCY
    }

    /// Grant offline earnings and return the amount added.
    pub fn grant_offline(&mut self, elapsed_secs: f64) -> f64 {
        let earned = self.offline_earned(elapsed_secs);
        self.add_ripples(earned);
        earned
    }

    pub fn save_data(&self, saved_at: u64) -> SaveData {
        SaveData {
            version: SAVE_VERSION,
            ripples: self.ripples,
            koi: self.koi,
            lilies: self.lilies,
            feed_level: self.feed_level,
            total_earned: self.total_earned,
            calm_motion: self.calm_motion,
            treats_fed: self.treats_fed,
            pond_seconds: self.pond_seconds,
            claimed_chapters: self.claimed_chapters.clone(),
            saved_at,
        }
    }

    /// Validate and convert persisted data into live state.
    pub fn from_save(mut data: SaveData) -> Result<Self, SaveError> {
        if data.version > SAVE_VERSION {
            return Err(SaveError::NewerVersion(data.version));
        }
        // v1 is the first schema. Future migrations run here, in order.
        if data.version < 1 {
            return Err(SaveError::Invalid(format!(
                "unknown save version {}",
                data.version
            )));
        }
        if !data.ripples.is_finite() || data.ripples < 0.0 {
            return Err(SaveError::Invalid("ripples out of range".into()));
        }
        if !data.total_earned.is_finite() || data.total_earned < 0.0 {
            return Err(SaveError::Invalid("total_earned out of range".into()));
        }
        // Caps are generous for real play but stop a corrupt save from asking
        // the pond to spawn an impossible number of fish or lilies.
        if data.koi == 0 || data.koi > MAX_KOI {
            return Err(SaveError::Invalid("koi count out of range".into()));
        }
        if data.lilies > MAX_LILIES {
            return Err(SaveError::Invalid("lily count out of range".into()));
        }
        if data.feed_level > MAX_FEED_LEVEL {
            return Err(SaveError::Invalid("feed level out of range".into()));
        }
        if !data.pond_seconds.is_finite() || data.pond_seconds < 0.0 {
            return Err(SaveError::Invalid("pond_seconds out of range".into()));
        }
        // v1 -> v2: stats and chapter claims were added. Serde defaults fill
        // them in for old saves, so the migration is just a version bump.
        if data.version < 2 {
            data.version = 2;
        }
        data.version = SAVE_VERSION;
        Ok(Self {
            ripples: data.ripples,
            koi: data.koi,
            lilies: data.lilies,
            feed_level: data.feed_level,
            total_earned: data.total_earned,
            calm_motion: data.calm_motion,
            treats_fed: data.treats_fed,
            pond_seconds: data.pond_seconds,
            claimed_chapters: data.claimed_chapters,
        })
    }
}

fn scaled_cost(base: f64, growth: f64, level: u32) -> f64 {
    // Clamped so an absurd level cannot overflow the price to infinity.
    let price = base * growth.powi(level.min(400) as i32);
    price.ceil().clamp(1.0, 1e15)
}

pub fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

// --- Number formatting -----------------------------------------------------

/// Whole-number display used for ripple counts, prices, and summaries.
pub fn format_amount(n: f64) -> String {
    if !n.is_finite() {
        return "∞".to_string();
    }
    let n = n.max(0.0);
    if n < 10_000.0 {
        group_thousands(n.floor() as u64)
    } else {
        compact(n)
    }
}

/// Compact per-second income display, e.g. `+1.5/sec`.
pub fn format_rate(rate: f64) -> String {
    if !rate.is_finite() {
        return "+∞/sec".to_string();
    }
    if rate >= 1_000.0 {
        format!("+{}/sec", format_amount(rate))
    } else {
        format!("+{rate:.1}/sec")
    }
}

/// Human-readable elapsed time for the journal, e.g. `12m`, `1h 04m`.
pub fn format_elapsed(seconds: f64) -> String {
    if !seconds.is_finite() || seconds < 60.0 {
        return "just now".to_string();
    }
    let total = seconds.floor() as u64;
    let days = total / 86_400;
    let hours = (total % 86_400) / 3_600;
    let minutes = (total % 3_600) / 60;
    if days > 0 {
        format!("{days}d {hours:02}h")
    } else if hours > 0 {
        format!("{hours}h {minutes:02}m")
    } else {
        format!("{minutes}m")
    }
}

fn compact(n: f64) -> String {
    const UNITS: [(f64, &str); 5] = [
        (1e15, "Qa"),
        (1e12, "T"),
        (1e9, "B"),
        (1e6, "M"),
        (1e3, "K"),
    ];
    for (index, (div, suffix)) in UNITS.iter().enumerate() {
        if n >= *div {
            let value = n / div;
            // 999,999 should read as 1.00M, not 1000K.
            if value >= 999.5 && index > 0 {
                let (next_div, next_suffix) = UNITS[index - 1];
                let next = n / next_div;
                return if next >= 100.0 {
                    format!("{next:.0}{next_suffix}")
                } else if next >= 10.0 {
                    format!("{next:.1}{next_suffix}")
                } else {
                    format!("{next:.2}{next_suffix}")
                };
            }
            let number = if value >= 100.0 {
                format!("{value:.0}")
            } else if value >= 10.0 {
                format!("{value:.1}")
            } else {
                format!("{value:.2}")
            };
            return format!("{number}{suffix}");
        }
    }
    group_thousands(n.floor() as u64)
}

fn group_thousands(value: u64) -> String {
    let digits = value.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

// --- Save file -------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SaveData {
    #[serde(default = "default_save_version")]
    pub version: u32,
    pub ripples: f64,
    pub koi: u32,
    pub lilies: u32,
    pub feed_level: u32,
    #[serde(default)]
    pub total_earned: f64,
    #[serde(default)]
    pub calm_motion: bool,
    #[serde(default)]
    pub treats_fed: u64,
    #[serde(default)]
    pub pond_seconds: f64,
    #[serde(default)]
    pub claimed_chapters: Vec<String>,
    pub saved_at: u64,
}

fn default_save_version() -> u32 {
    1
}

#[derive(Debug, Clone, PartialEq)]
pub enum SaveError {
    NewerVersion(u32),
    Invalid(String),
    Io(String),
    Parse(String),
}

impl fmt::Display for SaveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SaveError::NewerVersion(v) => write!(f, "save is from a newer version (v{v})"),
            SaveError::Invalid(msg) => write!(f, "invalid save: {msg}"),
            SaveError::Io(msg) => write!(f, "save I/O error: {msg}"),
            SaveError::Parse(msg) => write!(f, "save parse error: {msg}"),
        }
    }
}

impl std::error::Error for SaveError {}

/// Where the save lives. `STILLWATER_SAVE` overrides it for tests and dev.
pub fn default_save_path() -> PathBuf {
    if let Some(custom) = std::env::var_os("STILLWATER_SAVE").filter(|v| !v.is_empty()) {
        return PathBuf::from(custom);
    }
    let base = std::env::var_os("XDG_DATA_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME")
                .filter(|v| !v.is_empty())
                .map(|home| PathBuf::from(home).join(".local").join("share"))
        })
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("stillwater").join("save.json")
}

fn sibling(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_os_string();
    name.push(suffix);
    PathBuf::from(name)
}

fn io_error(error: std::io::Error) -> SaveError {
    SaveError::Io(error.to_string())
}

/// Write a save atomically: temp file, keep the previous save as `.bak`,
/// then rename into place. A crash leaves the old save, the new one, or the
/// `.bak`; the loader can recover from all three.
pub fn save_atomic(path: &Path, data: &SaveData) -> Result<(), SaveError> {
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent).map_err(io_error)?;
    }
    let tmp = sibling(path, ".tmp");
    let bak = sibling(path, ".bak");
    let json = serde_json::to_string_pretty(data).map_err(|e| SaveError::Parse(e.to_string()))?;

    let write_tmp = || -> Result<(), SaveError> {
        let mut file = File::create(&tmp).map_err(io_error)?;
        file.write_all(json.as_bytes()).map_err(io_error)?;
        file.sync_all().map_err(io_error)?;
        Ok(())
    };
    if let Err(error) = write_tmp() {
        let _ = fs::remove_file(&tmp);
        return Err(error);
    }

    if path.exists() {
        // Remove an older backup first so the rename also works on platforms
        // where rename refuses to replace an existing file.
        if bak.exists() {
            let _ = fs::remove_file(&bak);
        }
        fs::rename(path, &bak).map_err(|e| {
            let _ = fs::remove_file(&tmp);
            io_error(e)
        })?;
    }
    fs::rename(&tmp, path).map_err(io_error)?;
    Ok(())
}

/// Persist live state at `now`.
pub fn save_game(path: &Path, game: &Game, now: u64) -> Result<(), SaveError> {
    save_atomic(path, &game.save_data(now))
}

#[derive(Debug, Clone, PartialEq)]
pub enum LoadStatus {
    /// No save existed; a fresh pond was created.
    Fresh,
    /// The primary save loaded cleanly.
    Loaded,
    /// The primary save was missing or unusable; the `.bak` was used.
    RecoveredBackup,
    /// A crash left the newest completed save in `.tmp`; it was used.
    RecoveredInterrupted,
    /// A save from a newer build was found. Nothing was loaded or overwritten.
    Incompatible(String),
    /// Neither file could be used; a fresh pond was created.
    Unreadable(String),
}

#[derive(Debug, Clone)]
pub struct LoadedGame {
    pub game: Game,
    pub offline_earned: f64,
    pub status: LoadStatus,
    /// False for an incompatible newer save: do not autosave over it.
    pub can_save: bool,
}

fn parse_save_file(path: &Path) -> Result<SaveData, SaveError> {
    match fs::read_to_string(path) {
        Ok(raw) => {
            // Read the version before typed deserialization. A newer schema may
            // have fields we cannot parse, but it must still be recognized as a
            // newer save and refused instead of being mistaken for corruption.
            let value: serde_json::Value =
                serde_json::from_str(&raw).map_err(|e| SaveError::Parse(e.to_string()))?;
            let version = value
                .get("version")
                .and_then(serde_json::Value::as_u64)
                .unwrap_or(SAVE_VERSION as u64);
            if version > SAVE_VERSION as u64 {
                return Err(SaveError::NewerVersion(version.min(u32::MAX as u64) as u32));
            }
            let data: SaveData =
                serde_json::from_value(value).map_err(|e| SaveError::Parse(e.to_string()))?;
            Ok(data)
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            Err(SaveError::Io("not found".into()))
        }
        Err(error) => Err(io_error(error)),
    }
}

fn is_missing(error: &SaveError) -> bool {
    matches!(error, SaveError::Io(msg) if msg == "not found")
}

/// Parse a save file and validate it into live state. A missing file, bad
/// JSON, invalid values, or a newer version all come back as errors.
fn read_and_validate(path: &Path) -> Result<(SaveData, Game), SaveError> {
    let data = parse_save_file(path)?;
    let game = Game::from_save(data.clone())?;
    Ok((data, game))
}

fn finish_load(data: SaveData, mut game: Game, now: u64, loaded_from: LoadStatus) -> LoadedGame {
    let saved_at = if data.saved_at > 0 {
        data.saved_at
    } else {
        now
    };
    let elapsed = now.saturating_sub(saved_at) as f64;
    let offline_earned = game.grant_offline(elapsed);
    LoadedGame {
        game,
        offline_earned,
        status: loaded_from,
        can_save: true,
    }
}

fn fresh_game(status: LoadStatus) -> LoadedGame {
    LoadedGame {
        game: Game::new(),
        offline_earned: 0.0,
        status,
        can_save: true,
    }
}

/// Load the primary save, falling back to `.bak` when it is missing, corrupt,
/// invalid, or unreadable. A newer-version save is never replaced by an old
/// backup and must not be overwritten by autosave.
pub fn load_game(path: &Path, now: u64) -> LoadedGame {
    let backup_path = sibling(path, ".bak");
    let tmp_path = sibling(path, ".tmp");
    match read_and_validate(path) {
        Ok((data, game)) => finish_load(data, game, now, LoadStatus::Loaded),
        Err(SaveError::NewerVersion(version)) => incompatible(version),
        Err(primary_error) => {
            // A crash between moving the primary to `.bak` and moving `.tmp`
            // into place leaves the newest complete save in `.tmp`.
            match read_and_validate(&tmp_path) {
                Ok((data, game)) => {
                    return finish_load(data, game, now, LoadStatus::RecoveredInterrupted);
                }
                Err(SaveError::NewerVersion(version)) => return incompatible(version),
                Err(_) => {}
            }
            match read_and_validate(&backup_path) {
                Ok((data, game)) => finish_load(data, game, now, LoadStatus::RecoveredBackup),
                Err(SaveError::NewerVersion(version)) => incompatible(version),
                Err(backup_error) => {
                    if is_missing(&primary_error) && is_missing(&backup_error) {
                        fresh_game(LoadStatus::Fresh)
                    } else {
                        fresh_game(LoadStatus::Unreadable(primary_error.to_string()))
                    }
                }
            }
        }
    }
}

fn incompatible(version: u32) -> LoadedGame {
    LoadedGame {
        game: Game::new(),
        offline_earned: 0.0,
        status: LoadStatus::Incompatible(format!(
            "This save is from a newer version of Stillwater (v{version})."
        )),
        can_save: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT_ID: AtomicU64 = AtomicU64::new(0);

    fn temp_dir(tag: &str) -> PathBuf {
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!(
            "stillwater-test-{}-{}-{}-{}",
            tag,
            std::process::id(),
            nanos,
            id
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn cleanup(dir: &Path) {
        let _ = fs::remove_dir_all(dir);
    }

    fn approx(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-9, "expected {b}, got {a}");
    }

    #[test]
    fn fresh_pond_has_expected_starting_state() {
        let game = Game::new();
        assert_eq!(game.koi, START_KOI);
        assert_eq!(game.lilies, START_LILIES);
        approx(game.rate(), 3.0 * 0.4 * (1.0 + 0.12 * 2.0));
        approx(game.rate(), 1.488);
        approx(game.treat_value(), 2.0);
        assert_eq!(game.cost(Upgrade::Koi), 15.0);
        assert_eq!(game.cost(Upgrade::Lily), 25.0);
        assert_eq!(game.cost(Upgrade::Treat), 20.0);
        assert!(!game.can_afford(Upgrade::Koi), "12 ripples is below 15");
    }

    #[test]
    fn prices_round_up_and_grow() {
        let mut game = Game::new();
        game.ripples = 1_000_000.0;
        assert_eq!(game.buy(Upgrade::Koi), Some(15.0));
        assert_eq!(game.cost(Upgrade::Koi), 23.0); // ceil(15 * 1.5)
        assert_eq!(game.buy(Upgrade::Koi), Some(23.0));
        assert_eq!(game.cost(Upgrade::Koi), 34.0); // ceil(15 * 1.5^2)
        assert_eq!(game.buy(Upgrade::Lily), Some(25.0));
        assert_eq!(game.cost(Upgrade::Lily), 43.0); // ceil(25 * 1.7)
        assert_eq!(game.buy(Upgrade::Treat), Some(20.0));
        assert_eq!(game.cost(Upgrade::Treat), 36.0); // ceil(20 * 1.8)
        assert_eq!(game.koi, 5);
        assert_eq!(game.lilies, 3);
        assert_eq!(game.feed_level, 1);
    }

    #[test]
    fn buying_deducts_ripples_and_raises_flow() {
        let mut game = Game::new();
        game.ripples = 100.0;
        assert_eq!(game.buy(Upgrade::Koi), Some(15.0));
        approx(game.ripples, 85.0);
        approx(game.rate(), 4.0 * 0.4 * 1.24);
        assert_eq!(game.buy(Upgrade::Lily), Some(25.0));
        approx(game.ripples, 60.0);
        approx(game.rate(), 4.0 * 0.4 * 1.36);
        assert_eq!(game.buy(Upgrade::Treat), Some(20.0));
        approx(game.ripples, 40.0);
        approx(game.treat_value(), 4.0);
    }

    #[test]
    fn cannot_buy_when_short() {
        let mut game = Game::new();
        game.ripples = 14.99;
        let before = game.clone();
        assert_eq!(game.buy(Upgrade::Koi), None);
        assert_eq!(game, before);
        game.ripples = 15.0;
        assert_eq!(game.buy(Upgrade::Koi), Some(15.0));
        approx(game.ripples, 0.0);
    }

    #[test]
    fn tick_earns_at_current_rate() {
        let mut game = Game::new();
        game.tick(10.0);
        approx(game.ripples, 12.0 + 14.88);
        approx(game.total_earned, 14.88);
        game.tick(-5.0);
        game.tick(f64::NAN);
        approx(game.ripples, 26.88);
        game.add_ripples(f64::INFINITY);
        approx(game.ripples, 26.88);
    }

    #[test]
    fn offline_earnings_are_half_rate_and_capped() {
        let mut game = Game::new();
        approx(game.offline_earned(3600.0), 1.488 * 3600.0 * 0.5);
        approx(game.offline_earned(10.0 * 3600.0), 1.488 * 14400.0 * 0.5);
        approx(game.offline_earned(-10.0), 0.0);
        let before = game.ripples;
        let earned = game.grant_offline(3600.0);
        approx(earned, 1.488 * 1800.0);
        approx(game.ripples, before + earned);
        approx(game.total_earned, earned);
    }

    #[test]
    fn amounts_are_readable() {
        assert_eq!(format_amount(0.0), "0");
        assert_eq!(format_amount(12.9), "12");
        assert_eq!(format_amount(999.9), "999");
        assert_eq!(format_amount(1234.7), "1,234");
        assert_eq!(format_amount(9999.9), "9,999");
        assert_eq!(format_amount(10_000.0), "10.0K");
        assert_eq!(format_amount(12_345.0), "12.3K");
        assert_eq!(format_amount(123_456.0), "123K");
        assert_eq!(format_amount(1_234_567.0), "1.23M");
        assert_eq!(format_amount(2_000_000_000.0), "2.00B");
        assert_eq!(format_amount(999_499.0), "999K");
        assert_eq!(format_amount(999_999.0), "1.00M");
        assert_eq!(format_amount(999_999_999.0), "1.00B");
        assert_eq!(format_amount(-5.0), "0");
        assert_eq!(format_amount(f64::INFINITY), "∞");
    }

    #[test]
    fn rates_are_readable() {
        assert_eq!(format_rate(1.488), "+1.5/sec");
        assert_eq!(format_rate(12.34), "+12.3/sec");
        assert_eq!(format_rate(999.9), "+999.9/sec");
        assert_eq!(format_rate(1000.0), "+1,000/sec");
        assert_eq!(format_rate(f64::INFINITY), "+∞/sec");
    }

    #[test]
    fn save_roundtrip_keeps_data() {
        let dir = temp_dir("roundtrip");
        let path = dir.join("save.json");
        let mut game = Game::new();
        game.ripples = 42.5;
        game.koi = 5;
        game.lilies = 3;
        game.feed_level = 2;
        game.total_earned = 500.25;
        game.calm_motion = true;
        game.treats_fed = 7;
        game.pond_seconds = 123.5;
        game.claimed_chapters = vec!["first_ripples".to_string()];
        save_game(&path, &game, 1_000).unwrap();
        assert!(path.exists());
        assert!(!sibling(&path, ".tmp").exists());
        let loaded = load_game(&path, 1_000);
        assert_eq!(loaded.status, LoadStatus::Loaded);
        assert!(loaded.can_save);
        approx(loaded.offline_earned, 0.0);
        assert_eq!(loaded.game, game);
        cleanup(&dir);
    }

    #[test]
    fn missing_save_starts_fresh() {
        let dir = temp_dir("fresh");
        let path = dir.join("save.json");
        let loaded = load_game(&path, 1_000);
        assert_eq!(loaded.status, LoadStatus::Fresh);
        assert_eq!(loaded.game, Game::new());
        assert!(loaded.can_save);
        cleanup(&dir);
    }

    #[test]
    fn second_save_keeps_first_as_backup_and_recovers_it() {
        let dir = temp_dir("backup");
        let path = dir.join("save.json");
        let mut first = Game::new();
        first.ripples = 100.0;
        save_game(&path, &first, 1_000).unwrap();
        let mut second = first.clone();
        second.ripples = 250.0;
        save_game(&path, &second, 1_010).unwrap();
        assert!(sibling(&path, ".bak").exists());

        let loaded = load_game(&path, 1_010);
        assert_eq!(loaded.status, LoadStatus::Loaded);
        approx(loaded.game.ripples, 250.0);

        // Corrupt the primary, as a partial write or disk fault could.
        fs::write(&path, "{\"version\": 1, \"rip").unwrap();
        let recovered = load_game(&path, 1_010);
        assert_eq!(recovered.status, LoadStatus::RecoveredBackup);
        assert!(recovered.can_save);
        // 10s away at the first save's rate, half rate.
        approx(recovered.offline_earned, first.rate() * 10.0 * 0.5);
        approx(recovered.game.ripples, 100.0 + recovered.offline_earned);
        cleanup(&dir);
    }

    #[test]
    fn backup_recovers_when_primary_is_missing() {
        let dir = temp_dir("missing-primary");
        let path = dir.join("save.json");
        let mut first = Game::new();
        first.ripples = 90.0;
        save_game(&path, &first, 1_000).unwrap();
        let mut second = first.clone();
        second.ripples = 150.0;
        save_game(&path, &second, 1_010).unwrap();
        fs::remove_file(&path).unwrap();
        let loaded = load_game(&path, 1_010);
        assert_eq!(loaded.status, LoadStatus::RecoveredBackup);
        approx(loaded.offline_earned, first.rate() * 10.0 * 0.5);
        approx(loaded.game.ripples, 90.0 + loaded.offline_earned);
        cleanup(&dir);
    }

    #[test]
    fn invalid_primary_falls_back_to_backup() {
        let dir = temp_dir("invalid-primary");
        let path = dir.join("save.json");
        let mut first = Game::new();
        first.ripples = 80.0;
        save_game(&path, &first, 1_000).unwrap();
        let mut second = first.clone();
        second.ripples = 200.0;
        save_game(&path, &second, 1_010).unwrap();

        // Valid JSON and version, but an impossible koi count: validation
        // must reject the primary and recover the previous save.
        let mut bad = second.save_data(1_010);
        bad.koi = 0;
        fs::write(&path, serde_json::to_string(&bad).unwrap()).unwrap();

        let loaded = load_game(&path, 1_010);
        assert_eq!(loaded.status, LoadStatus::RecoveredBackup);
        approx(loaded.offline_earned, first.rate() * 10.0 * 0.5);
        approx(loaded.game.ripples, 80.0 + loaded.offline_earned);
        cleanup(&dir);
    }

    #[test]
    fn offline_is_granted_from_saved_at() {
        let dir = temp_dir("offline");
        let path = dir.join("save.json");
        let mut game = Game::new();
        game.koi = 5;
        let saved_at = 10_000;
        save_game(&path, &game, saved_at).unwrap();
        let loaded = load_game(&path, saved_at + 3600);
        let expected = game.rate() * 1800.0;
        approx(loaded.offline_earned, expected);
        approx(loaded.game.ripples, game.ripples + expected);
        cleanup(&dir);
    }

    #[test]
    fn interrupted_write_recovers_tmp_before_backup() {
        let dir = temp_dir("interrupted");
        let path = dir.join("save.json");
        let mut first = Game::new();
        first.ripples = 100.0;
        save_game(&path, &first, 1_000).unwrap();
        let mut second = first.clone();
        second.ripples = 250.0;
        // Crash between rename(primary -> .bak) and rename(.tmp -> primary):
        // primary is gone, .bak holds the old save, .tmp holds the new one.
        fs::write(
            sibling(&path, ".tmp"),
            serde_json::to_string(&second.save_data(1_010)).unwrap(),
        )
        .unwrap();
        fs::rename(&path, sibling(&path, ".bak")).unwrap();

        let loaded = load_game(&path, 1_010);
        assert_eq!(loaded.status, LoadStatus::RecoveredInterrupted);
        assert!(loaded.can_save);
        approx(loaded.offline_earned, second.rate() * 0.0);
        approx(loaded.game.ripples, 250.0);
        cleanup(&dir);
    }

    #[test]
    fn newer_save_is_refused_and_left_untouched() {
        let dir = temp_dir("newer");
        let path = dir.join("save.json");
        let json = r#"{
            "version": 99,
            "ripples": 500.0,
            "koi": 8,
            "lilies": 4,
            "feed_level": 3,
            "saved_at": 1000
        }"#;
        fs::write(&path, json).unwrap();
        let loaded = load_game(&path, 5_000);
        assert!(matches!(loaded.status, LoadStatus::Incompatible(_)));
        assert!(!loaded.can_save);
        assert_eq!(loaded.game, Game::new());
        assert_eq!(fs::read_to_string(&path).unwrap(), json);
        cleanup(&dir);
    }

    #[test]
    fn newer_schema_save_is_refused_even_with_a_valid_backup() {
        let dir = temp_dir("newer-schema");
        let path = dir.join("save.json");
        let mut old = Game::new();
        old.ripples = 40.0;
        save_game(&path, &old, 1_000).unwrap();
        let mut newer = old.clone();
        newer.ripples = 90.0;
        save_game(&path, &newer, 1_010).unwrap();
        // A future-shaped save whose fields no longer match v2: typed
        // deserialization would fail before seeing `version` without the probe.
        let future = r#"{
            "version": 3,
            "ripples": 500.0,
            "koi": 9,
            "lilies_renamed": 4,
            "saved_at": 1010
        }"#;
        fs::write(&path, future).unwrap();

        let loaded = load_game(&path, 1_010);
        assert!(matches!(loaded.status, LoadStatus::Incompatible(_)));
        assert!(!loaded.can_save);
        assert_eq!(loaded.game, Game::new());
        // The newer primary is untouched, and the old backup was not loaded.
        assert_eq!(fs::read_to_string(&path).unwrap(), future);
        cleanup(&dir);
    }

    #[test]
    fn v1_save_migrates_to_v2_with_defaults() {
        let dir = temp_dir("migrate-v1");
        let path = dir.join("save.json");
        let json = r#"{
            "version": 1,
            "ripples": 30.0,
            "koi": 4,
            "lilies": 3,
            "feed_level": 1,
            "total_earned": 100.0,
            "calm_motion": true,
            "saved_at": 1000
        }"#;
        fs::write(&path, json).unwrap();
        let loaded = load_game(&path, 1_000);
        assert_eq!(loaded.status, LoadStatus::Loaded);
        assert_eq!(loaded.game.koi, 4);
        assert_eq!(loaded.game.treats_fed, 0);
        approx(loaded.game.pond_seconds, 0.0);
        assert!(loaded.game.claimed_chapters.is_empty());

        // Saving again writes the current schema version.
        save_game(&path, &loaded.game, 1_000).unwrap();
        let raw: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(raw["version"], 2);
        cleanup(&dir);
    }

    #[test]
    fn chapters_claim_once_and_grant_rewards() {
        let mut game = Game::new();
        assert_eq!(game.next_chapter().unwrap().id, "first_ripples");
        assert!(game.claim_chapters().is_empty());

        let targets = [
            ("first_ripples", 4, 0, 5, 12.0),
            ("six_colours", 6, 4, 12, 35.0),
            ("lily_garden", 10, 6, 25, 80.0),
            ("names_in_the_water", 14, 8, 50, 220.0),
            ("long_afternoon", 18, 10, 80, 600.0),
            ("stillwater", 24, 12, 120, 2000.0),
        ];
        let mut expected_ripples = START_RIPPLES;
        for (id, koi, lilies, treats, reward) in targets {
            game.koi = koi;
            game.lilies = lilies;
            game.treats_fed = treats;
            let claims = game.claim_chapters();
            assert_eq!(claims.len(), 1, "expected exactly one claim at {id}");
            assert_eq!(claims[0].id, id);
            approx(claims[0].reward, reward);
            expected_ripples += reward;
            approx(game.ripples, expected_ripples);
            assert!(game.claim_chapters().is_empty(), "{id} must not re-claim");
        }
        assert_eq!(game.claimed_chapters.len(), CHAPTER_DEFS.len());
        assert!(game.next_chapter().is_none());
        assert!(
            game.chapter_views()
                .iter()
                .all(|view| view.complete && view.claimed)
        );
    }

    #[test]
    fn treats_and_watch_time_are_tracked() {
        let mut game = Game::new();
        assert!(!game.add_treats(0, 10.0));
        assert!(game.add_treats(3, 6.0));
        assert_eq!(game.treats_fed, 3);
        approx(game.ripples, START_RIPPLES + 6.0);
        approx(game.total_earned, 6.0);
        game.tick(2.0);
        approx(game.pond_seconds, 2.0);
        game.grant_offline(3600.0);
        approx(game.pond_seconds, 2.0); // offline time is not watched time.
    }

    #[test]
    fn elapsed_time_is_readable() {
        assert_eq!(format_elapsed(12.0), "just now");
        assert_eq!(format_elapsed(60.0), "1m");
        assert_eq!(format_elapsed(125.0), "2m");
        assert_eq!(format_elapsed(3_600.0), "1h 00m");
        assert_eq!(format_elapsed(3_900.0), "1h 05m");
        assert_eq!(format_elapsed(90_000.0), "1d 01h");
        assert_eq!(format_elapsed(f64::NAN), "just now");
    }

    #[test]
    fn koi_names_and_breeds_cycle() {
        assert_eq!(name_for_koi(0), "Mochi");
        assert_eq!(name_for_koi(24), name_for_koi(0));
        assert_eq!(breed_for_koi(0).name, "Kohaku");
        assert_eq!(breed_for_koi(5).name, "Asagi");
        assert_eq!(breed_for_koi(6).name, "Kohaku");
    }

    #[test]
    fn both_saves_bad_reports_unreadable() {
        let dir = temp_dir("unreadable");
        let path = dir.join("save.json");
        fs::write(&path, "not json at all").unwrap();
        fs::write(sibling(&path, ".bak"), "also not json").unwrap();
        let loaded = load_game(&path, 5_000);
        assert!(matches!(loaded.status, LoadStatus::Unreadable(_)));
        assert!(loaded.can_save);
        assert_eq!(loaded.game, Game::new());
        cleanup(&dir);
    }

    #[test]
    fn invalid_values_are_rejected() {
        let base = Game::new().save_data(1_000);

        let mut bad = base.clone();
        bad.koi = 0;
        assert!(matches!(Game::from_save(bad), Err(SaveError::Invalid(_))));

        let mut bad = base.clone();
        bad.ripples = -1.0;
        assert!(matches!(Game::from_save(bad), Err(SaveError::Invalid(_))));

        let mut bad = base.clone();
        bad.ripples = f64::NAN;
        assert!(matches!(Game::from_save(bad), Err(SaveError::Invalid(_))));

        let mut newer = base.clone();
        newer.version = SAVE_VERSION + 1;
        assert!(matches!(
            Game::from_save(newer),
            Err(SaveError::NewerVersion(_))
        ));

        let mut old = base;
        old.version = 0;
        assert!(matches!(Game::from_save(old), Err(SaveError::Invalid(_))));
    }
}
