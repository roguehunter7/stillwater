# Stillwater — system design (v0.2)

This document describes how the current build is put together and why. It is a
working note for the hobby project, not a frozen spec; update it when the
boundaries move.

## Shape

Stillwater is a single-player desktop game with a pure Rust core, a macroquad
front end, and a headless CLI. The workspace separates the things that change
for different reasons:

```
stillwater (root binary: macroquad app)
  ├── crates/stillwater-core   pure rules, content, chapters, save/load, per-OS paths
  │     ├── content.rs         balance constants, upgrades, breeds, names, chapters
  │     ├── game.rs            Game state, costs/rates, chapters, save v1→v2, formatting
  │     └── paths.rs           per-OS data dir (save + screenshot locations)
  ├── crates/stillwater-cli    headless balance simulator + chapter table
  └── src/                     app
        ├── main.rs            frame loop, input, save/quit, chapter claims, wiring
        ├── pond.rs            koi/lily/food simulation + backdrop shader + rendering
        ├── ui.rs              layout, HUD, shop, journal, journal button, toasts
        ├── theme.rs           palette, fonts, text, smooth oval/disc/ring primitives
        └── autopilot.rs       dev-only scripted mouse/click/quit for screenshots
```

Dependency direction is one-way:

- `stillwater-core` depends only on `std`, `serde`, `serde_json`. No macroquad,
  no windowing, no filesystem assumptions beyond save helpers. It can be tested
  headlessly and reused by CLI/tools.
- `stillwater-cli` depends on `stillwater-core` and nothing else.
- The app depends on `stillwater-core`, macroquad, and its own presentation
  modules. `pond.rs` borrows only `Layout` (play/HUD rects) and content constants
  from the app side; `ui.rs` reads content/definitions from the core.
- `autopilot.rs` drives the same mouse/click/quit path as a real player when
  `STILLWATER_AUTOPILOT` is set; it is compiled into the binary but inert otherwise.

## What is durable, what is transient

- **`Game` (core)** is the single source of truth for everything that persists:
  ripples, koi count, lilies, feed level, total earned, calm-motion setting,
  `treats_fed`, `pond_seconds`, and `claimed_chapters`.
- **Derived values** are methods, not fields: income rate, next cost, treat value,
  offline earnings, chapter progress/claim state, breeds and names by koi index.
- **`Pond` (app)** owns transient simulation and visuals: koi positions/headings,
  lily placements, floating treats, ripples, sparkles, petals, popups, motes, RNG.
  `Pond::sync(game, layout, announce)` reconciles the pond to `Game` counts;
  purchases call `game.buy` then `pond.sync`. Loading rebuilds the pond from counts.
- **`Ui` / `Layout` (app)** hold geometry derived from window size and tiny
  transient UI state (hover, card pop/deny timers, toast, journal open, click count).

Only `Game` is serialized. Koi positions, visible effects, and UI state are not
saved, so art/AI/layout refactors never invalidate saves, and each visit starts with
a freshly placed pond.

## Content as data

`crates/stillwater-core/src/content.rs` is the single source for tunables and copy:

- balance constants (starting state, base rate, lily bonus, treat value, cost
  curves, offline cap/efficiency);
- `UPGRADE_DEFS`: title, blurb, hotkey, base cost, growth per upgrade;
- `BREED_DEFS` (six koi breeds, matching renderer palette order) and `KOI_NAMES`
  (24 names, cycled by koi index so names survive restarts without being saved);
- `CHAPTER_DEFS`: stable ids, titles, copy, requirements, ripple rewards.

The game, journal, HUD, autopilot and CLI all read these definitions. Adding a
chapter or changing a price is a content edit plus tests, not a hunt through
match arms. `Requirements { koi, lilies, treats }` are ANDed monotonic counts
(zero = not required), with `met`, `progress`, `fraction`, `label`,
`progress_label` and `compact_progress_label` helpers shared by the journal and
HUD. Six chapters cover a first-sitting arc (First Ripples, Six Colours, Lily
Garden, Names in the Water), a second visit (The Long Afternoon), and the
full-pond finale (Stillwater: 24 koi, 12 lilies, 120 treats).

## Chapters and journal

- Chapters are independent, non-blocking goals. `Game::claim_chapters()` scans
  `CHAPTER_DEFS` in order, grants the reward for any unclaimed met requirement,
  records the id in `claimed_chapters`, and returns `ChapterClaim`s. Nothing gates
  upgrades or later chapters; no timers or streaks exist.
- `Game::chapter_views()` produces read-only views (progress labels, fraction,
  complete/claimed) for the journal and HUD; `next_chapter()` is the first
  unclaimed chapter, shown as one quiet line under the HUD.
- The app calls `claim_chapters` after input/simulation and once at startup (so a
  migrated or edited save settles immediately). Claims trigger a soft pond-centre
  celebration and a toast; the journal updates on the next draw.
- The journal is a modal overlay (`J`, the Journal button, or click-outside/Esc to
  close) showing chapters (blurb while in progress, completion line once claimed),
  six breed cards, the full 24-name collection (met names vs `· · ·`), a header
  summary (`4 of 6 chapters · 18 of 24 names · 6 of 6 breeds`), and lifetime stats.
  While it is open, pond/shop/keyboard-buy input is swallowed; Esc closes the
  journal first and only quits when it is already closed.
- Arriving koi float `<Name> · <Breed>` over the water; the first koi of a breed
  raises a short “A new breed joins the pond” toast. Names and breeds are derived
  from the koi index, so the collection survives restarts without extra save state.

## Save format v2 and migration

- Saves stay versioned JSON in the platform's user-data directory: XDG on Linux
  (`$XDG_DATA_HOME/stillwater` or `~/.local/share/stillwater`), Application Support
  on macOS, `%APPDATA%` on Windows. `STILLWATER_SAVE` overrides for dev; screenshots
  go to `<data dir>/screenshots` (`STILLWATER_SCREENSHOT_DIR` overrides) so F12 works
  even when a desktop launcher starts the game outside a writable working directory.
- v2 adds `treats_fed`, `pond_seconds`, and `claimed_chapters`; all are
  `#[serde(default)]`, so a v1 save migrates by filling defaults and bumping the
  version. `from_save` validates ranges (including new stats), refuses newer
  versions, and runs migrations in order.
- Atomic write/load logic is unchanged: `.tmp` + fsync → rotate old primary to
  `.bak` → rename `.tmp` into place; loader tries primary → `.tmp` → `.bak`, with
  version probing before typed deserialization and no overwrite of newer saves.
- A v1 fixture test loads, migrates, and re-saves as v2; chapter tests verify
  claim-once semantics and reward accounting.

## Balance CLI

`stillwater-cli` runs the same rules headlessly:

```
cargo run -p stillwater-cli -- chapters
cargo run -p stillwater-cli -- simulate --hours 6 --treats-per-min 6
cargo run -p stillwater-cli -- simulate --hours 4 --strategy idle --treats-per-min 120
cargo run -p stillwater-cli -- simulate --hours 1 --strategy passive
```

- `smart`: buys the affordable upgrade with the shortest simple payback
  (cost ÷ added ripples/sec), and feeds at the chosen rate; treats are valued at
  `TREAT_STEP × clicks/sec`.
- `idle`: buys the best-payback koi/lily, never buys treat upgrades, and feeds at
  the chosen rate (models an idle player tapping for the small treat thresholds).
  `passive`: never buys or feeds.
- Fixed 0.25s step; chapter claims are printed with timestamps. Travel time for
  treats and visual simulation are ignored — this is an economy model, not a
  physics replay. It is meant for comparing balance changes, not for verifying
  frame-level behaviour.

## App loop (current)

Per frame, in order: measure real dt and resize layout; advance the calm-scaled
backdrop clock; resolve input (autopilot override, real mouse/keys, F-key
screenshots); update UI timers; route clicks (Journal button → calm button →
journal modal → shop card → open water) and keys; tick idle income; update the
pond and add `(earned, treats_eaten)` via `Game::add_treats`; claim chapters;
save on timer/quit with the failure guard; render pond → HUD → shop → hint →
journal modal (if open) → top-right buttons → toast; capture requested screenshots;
swap frames.

Two time domains remain separate: economy/idle uses wall-clock deltas (and
`saved_at` offline gaps), while pond visuals use dt clamped to 0.1s.

## What is deliberately not done yet

1. **Deterministic pond simulation + replay.** Koi/lily/food simulation still lives
   in `pond.rs` on variable dt and screen-derived play rects, and treats resolve
   when a fish reaches them. The next system step is to move the simulation into
   the core on a fixed tick with a fixed world size, commands (`DropTreat`, `Buy`,
   `SetCalm`), typed events, a seeded RNG and a state hash — then replay is
   `save + seed + input log`, and the CLI can run real feeding scenarios.
2. **Event pipeline for feedback/audio.** Effects are still triggered by direct
   calls and chapter claims. A typed `SimEvent` stream would let renderer, HUD,
   audio and journal subscribe once; chapters/claims are the first events.
3. **Visual unlocks for chapters.** Chapters currently reward ripples and journal
   credit; lanterns/fireflies/frog/dusk palettes are natural later rewards.
4. **Feeding's late-game role.** Treats currently give instant ripples; a
   contentment/flow-bonus mechanic is being evaluated for a later pass.
5. **Audio, day cycle, web target.** None are built; the workspace/core split
   keeps the door open for a WASM adapter and a fixed-tick core later.
6. **Desktop packaging.** CI produces unsigned release binaries per OS. Signed
   Windows/macOS builds, a macOS `.app`/notarization, Linux `.desktop`/tarball, an
   icon, and auto-update are still to do. The app layer intentionally uses no
   OS-specific I/O except `paths.rs`; window sizing was chosen to fit 1366×768
   laptops and 13" Retina screens (1280×720 default, resizable, layout down to
   980×640).

## Verification

- `cargo test --workspace` (35 tests): core rules/content/save/chapter/path tests, UI
  layout hitbox/journal-fit tests, CLI policy/clock tests.
- `cargo clippy --workspace --all-targets -- -D warnings`.
- `.github/workflows/ci.yml`: fmt, clippy, tests, and a release build on Ubuntu,
  Windows, and macOS; each job uploads its release binary as an artifact. The path
  tests exercise the host OS's data-dir convention, so all three branches are
  covered on CI.
- `STILLWATER_AUTOPILOT=<dir>` captures a scripted desktop playthrough
  (01-start … 07-calm, including the journal) through the real click path.
- Manual/desktop checks: save-on-close via `WM_DELETE_WINDOW`, read-only save
  folder quit guard, resize/too-small note, v1 save migration + offline grant.

## Trade-offs to keep an eye on

- `pond.rs` still mixes simulation and rendering (~1,400 lines); moving the
  simulation into the core is the next split.
- `Pond` imports `ui::Layout` for play/HUD rects; a small world/bounds type would
  decouple them further.
- Chapters and koi names are compile-time constants; a RON/TOML content pack
  would allow tuning without recompiling, at the cost of a validation/loader layer.
- `Game` mixes durable state with content lookup; chapter views allocate a small
  Vec per call (HUD calls `next_chapter` each frame). Cheap at this scale; cache
  if profiling says otherwise.
