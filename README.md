# Stillwater

[![CI](https://github.com/roguehunter7/stillwater/actions/workflows/ci.yml/badge.svg)](https://github.com/roguehunter7/stillwater/actions/workflows/ci.yml)

*A quiet koi pond that lives on your desktop.*

Stillwater is a cozy, relaxing idle game written in Rust. Koi glide around a small pond and
gather **ripples** while you watch or while you are away. Drop treats, spend ripples to invite
more life into the water, complete gentle **chapters**, and leave whenever you like — there is
no fail state, no hunger meter, and nothing to lose.

![Stillwater — a calm koi pond with nine koi, five lily pads, the HUD, and the pond shop](docs/stillwater.png)

![The Pond Journal: chapters, koi collection, and lifetime pond notes](docs/journal.png)

![Feeding time: koi gathering around treats, with ripple rings and +6 pops](docs/feeding.png)

![Lily Garden completing: a soft ripple, petals, and +80 ripples at the centre of the pond](docs/chapter.png)

## Run it

Requires Rust 1.85+ (edition 2024; tested on 1.100.1) and a desktop with OpenGL.

```bash
cargo run --release
```

`cargo run` (debug) also works; the first build compiles macroquad, which takes a little while.
The game opens a resizable 1280×720 logical window (1600×900 on a 1.25× display; it fits 1366×768
laptops and 13" Retina screens) and creates its save file on first launch. The layout is designed for 980×640 and up; below that the
pond is replaced by a short “make the window larger” note (the simulation keeps running).

Stillwater builds on **Linux, macOS, and Windows** — see [Cross-platform](#cross-platform).

## Cross-platform

Stillwater is a desktop game built on [macroquad](https://github.com/not-fl3/macroquad), which
supports Linux, macOS, and Windows (and WASM/Android/iOS as future targets). CI runs formatting,
clippy, the full test suite, and a release build on **Ubuntu, Windows, and macOS** for every push.

| | Save file | F12 screenshots |
|---|---|---|
| **Linux/BSD** | `$XDG_DATA_HOME/stillwater/save.json` or `~/.local/share/stillwater/save.json` | `~/.local/share/stillwater/screenshots/` |
| **macOS** | `~/Library/Application Support/stillwater/save.json` | `~/Library/Application Support/stillwater/screenshots/` |
| **Windows** | `%APPDATA%\stillwater\save.json` | `%APPDATA%\stillwater\screenshots\` |

- `STILLWATER_SAVE` and `STILLWATER_SCREENSHOT_DIR` override those locations.
- No platform-specific code is needed for game logic, input, fonts, shaders, or save writes:
  macroquad handles the window/GL layer, the font is bundled, and saves use temp-file + rename
  semantics that work on all three systems. The only OS-specific code is the data path in
  `crates/stillwater-core/src/paths.rs`, covered by per-OS tests.
- **Downloads:** the CI workflow uploads an unsigned binary per OS as a build artifact. Cut a
  tag and attach those binaries (or build locally with `cargo build --release` / `cargo build
  --release --target x86_64-pc-windows-msvc` etc.) for a release.
- **Before a public release:** Windows SmartScreen will warn on unsigned executables; macOS
  Gatekeeper wants a signed/notarized `.app` bundle (or right-click → Open for unsigned builds);
  a Linux `.desktop` file / tarball is worth adding. A universal macOS binary needs both
  `x86_64-apple-darwin` and `aarch64-apple-darwin` builds combined with `lipo`.
- **Not yet:** signed installers, auto-update, an app icon, and the web/WASM build (parked).

## Controls

| Input | Action |
|---|---|
| **Click the water** | Drop a treat for the koi |
| **Click a shop card**, or **1 / 2 / 3** | Buy Koi / Lily pad / Koi treats |
| **Journal** button, or **J** | Open/close the Pond Journal |
| **Esc**, or click outside the journal | Close the journal first; with the journal closed, **Esc** saves and quits |
| **Calm motion** button, or **M** | Toggle gentler motion (slower koi and water, fewer ripples/particles, no card shake, softer pops) |
| **F12** | Save a screenshot to the platform's data folder (`…/stillwater/screenshots/stillwater-<unix>-<n>.png`) |
| Close the window | Save and quit |

Clicks on the HUD, top-right buttons, journal, and shop panel never drop treats. Treats can be
dropped anywhere else on the water; the koi nearest a treat will swim over and eat it. A short
cooldown (0.14 s) keeps click-spam from outrunning the pond, and at most 18 treats float at once.

## How it plays

- **Ripples** are the pond's currency. Every koi earns `0.4/sec`; each lily pad adds `+12%` to
  the whole pond's flow, compounding with more koi. The HUD shows your current rate.
- **Koi:** invite another companion. Each adds base flow and arrives with its own name and
  pattern (`Kohaku, Ogon, Showa, Sanke, Tancho, Asagi`, then cycling; twenty-four names cycle by
  koi index). Cost: `15 × 1.5ⁿ`, where `n` is the number of koi beyond the starting three.
- **Lily pad:** calms the water and lifts flow by 12%; a new pad blooms with a flower every
  other lily. Cost: `25 × 1.7ⁿ`, where `n` is the number of lilies beyond the starting two.
- **Koi treats:** better pellets. Each eaten treat is worth `2 + 2 × level` ripples; new treats
  use the new value. Cost: `20 × 1.8ˡ`.
- **Start:** 3 koi, 2 lily pads, 12 ripples — enough for a quick first purchase after a couple of
  treats or a few seconds of watching.
- **Leaving:** the pond keeps earning at 50% rate for up to 4 hours. On return it grants those
  ripples and shows a welcome-back note.
- **No pressure:** koi never get hungry, sick, or sad; nothing decays; there is no way to lose.

The pond is the progress bar: purchases show up as new koi, lily pads, and flowers, with a
small ripple, petals, and a floating note when they arrive.

### Chapters

Chapters are gentle, auto-completing goals. They never block upgrades or other chapters, never
expire, and have no timers, streaks, or failure states. The HUD shows one quiet line for the
next chapter; the journal lists them all with progress bars and rewards.

| Chapter | Requirement | Ripple reward |
|---|---|---|
| First Ripples | 4 koi · 5 treats fed | +12 |
| Six Colours | 6 koi · 4 lily pads · 12 treats fed | +35 |
| Lily Garden | 10 koi · 6 lily pads · 25 treats fed | +80 |
| Names in the Water | 14 koi · 8 lily pads · 50 treats fed | +220 |
| The Long Afternoon | 18 koi · 10 lily pads · 80 treats fed | +600 |
| Stillwater | 24 koi · 12 lily pads · 120 treats fed | +2,000 |

Requirements are cumulative counts and every chapter is “ANDed”: because koi, lilies, and treats
fed only ever rise, no chapter can be missed or locked out. Rewards are granted once, the moment
the requirement is met, with a soft ripple/petal celebration in the middle of the pond and a
short toast. The first four chapters are a first-sitting arc; The Long Afternoon is a second
visit; Stillwater is the full-pond finale. Everything keeps going afterwards — the pond does
not end or reset.

### The Pond Journal

Press `J` or click **Journal** to open a quiet record of your pond:

- **Chapters** with complete/claimed state, current progress, and rewards.
- **Koi** — the six breed cards (Kohaku, Ogon, Showa, Sanke, Tancho, Asagi), with unseen breeds
  marked “not yet met”, plus the full 24-name collection (met names in cream, unmet as `· · ·`).
- **Pond notes** — ripples gathered, treats fed, koi invited, lilies grown, time actively spent
  by the pond, and chapters completed.
- A header summary (`4 of 6 chapters · 18 of 24 names · 6 of 6 breeds`), which becomes
  “the pond is complete — keep tending whenever you like” after the finale.

Opening the journal pauses nothing — the pond keeps drifting and earning behind the dimmed
overlay. Clicks behind the modal are ignored; `J`, `Esc`, or a click outside closes it.

Koi are named by arrival order: the first three are Mochi (Kohaku), Sora (Ogon), and Peach
(Showa); every invited koi floats `<Name> · <Breed>` over the water on arrival, and the first koi
of each breed gets a quiet “A new breed joins the pond” toast. The 24 names cycle after the
first meetings, so the collection stays at 24.

## What's in v0.2

- **Pond Chapters + Pond Journal** (new): six non-blocking chapters with ripple rewards, a
  compact HUD progress line, completion copy, celebration, and a modal journal with chapters,
  the full koi/24-name collection, and lifetime stats.
- **Content as a single source of truth** (new): balance constants, upgrade titles/blurbs/costs,
  koi breeds/names, chapter definitions, and three-part requirements live in one content module
  shared by the game, journal, HUD, and CLI.
- **Workspace split** (new): a pure `stillwater-core` crate (no rendering), a headless
  `stillwater-cli` for balance simulation/chapter inspection, and the macroquad app.
- **Save v2 with migration** (new): `treats_fed`, `pond_seconds`, and `claimed_chapters`; v1
  saves load, fill sensible defaults, and re-save as v2.
- **Deterministic 0.25s balance CLI** (new): compare `smart`/`idle`/`passive` strategies, treat
  rates, chapter timing, and final states without opening a window.
- Carried from v0.1: procedural 2D pond with animated shader (plus layered fallback), six koi
  patterns with forked tails, lily pads and flowers, ripples, petals, sparkles, motes, popups;
  click-to-feed; HUD + three shop cards with hover/buy/deny feedback; calm-motion mode; first-visit
  hint; atomic versioned saves with `.tmp`/`.bak` recovery and newer-version refusal; offline
  earnings; save-on-quit / save-on-close with failure guard; F12 screenshots; scripted autopilot.
- **35 tests** across core rules/content/save/chapters/paths, UI layout/hitboxes, and CLI policy/clock.

### Deliberately not in v0.2

Audio, day/night and weather, extra critters, visual unlocks for chapters, a contentment/feeding
flow-bonus mechanic, a fully deterministic pond simulation with replay, title/settings screens,
gamepad support, and a web build. There is no chapter 7, reset, or prestige loop: the story
completes at Stillwater, and the pond stays open-ended. See [docs/SYSTEM_DESIGN.md](docs/SYSTEM_DESIGN.md)
for the next system steps.

## Saving

- Location (see [Cross-platform](#cross-platform)): `$XDG_DATA_HOME/stillwater/save.json` or
  `~/.local/share/stillwater/save.json` on Linux; `~/Library/Application Support/stillwater/save.json`
  on macOS; `%APPDATA%\stillwater\save.json` on Windows. Override for testing/dev with
  `STILLWATER_SAVE=/path/to/save.json` (and `STILLWATER_SCREENSHOT_DIR` for F12 screenshots).
- Saves are pretty-printed JSON with an integer `version` (currently `2`).
- **Migration:** v1 saves load automatically; serde defaults fill `treats_fed = 0`,
  `pond_seconds = 0`, and `claimed_chapters = []`. Every chapter needs treats fed, so a migrated
  pond begins at First Ripples and earns its chapters (and rewards) as treats are eaten; the
  file is re-saved as v2.
- Writes are atomic: state goes to `save.json.tmp`, the previous save is kept as `save.json.bak`,
  then the temp file is renamed into place. A crash leaves the old save, the new one, or the backup.
- Loading tries the primary save, then `.tmp` (a crash between renames leaves the newest complete
  save there), then `.bak` (missing, corrupt, or invalid primary). Recovery shows a small notice;
  if nothing is loadable you start fresh and are told.
- A save from a newer `version` is **refused and left untouched** — even when its schema no longer
  matches this build — and the old backup is not loaded over it. The game starts fresh for that
  session with autosave disabled rather than overwriting it.
- Autosave runs every 4 seconds, after each purchase, and on Esc or window close.
- If a save fails (for example a full disk or read-only folder), the game tells you and stays open;
  press Esc or close the window again to quit without saving. The error is also shown on autosave.
- No live objects, paths, or engine state are serialized — only numbers, counts, stats, and settings.

## Development

```bash
cargo test --workspace      # 35 tests: core rules/content/save/paths, UI layout, CLI policy
cargo clippy --workspace --all-targets -- -D warnings
cargo run                    # play

# headless balance tools
cargo run -p stillwater-cli -- chapters
cargo run -p stillwater-cli -- simulate --hours 2 --treats-per-min 90   # active, 1.5 treats/s
cargo run -p stillwater-cli -- simulate --hours 4 --strategy idle --treats-per-min 120
cargo run -p stillwater-cli -- simulate --hours 1 --strategy passive
```

### Workspace layout

| Path | Responsibility |
|---|---|
| `crates/stillwater-core/src/content.rs` | Single source for balance constants, upgrade defs, breeds, koi names, chapter defs/requirements. |
| `crates/stillwater-core/src/game.rs` | Pure `Game` state, rates/costs, chapters & claims, stats, formatting, save v2 + migration, tests. No rendering. |
| `crates/stillwater-cli/src/main.rs` | Headless `simulate` (smart/idle/passive policies) and `chapters` table. |
| `src/pond.rs` | Backdrop shader, koi/lily/treat simulation + drawing, ripples, particles, popups, celebrations. |
| `src/ui.rs` | Layout, HUD + next-chapter line, calm/journal buttons, shop cards + icons, journal modal, hint, toast. |
| `src/theme.rs` | Palette, fonts, text helpers, smooth `oval`/`disc`/`ring`, rounded panels. |
| `src/main.rs` | Window config, input routing, journal state, chapter claims, save/quit, autosave, F12, wiring. |
| `src/autopilot.rs` | Dev-only scripted self-play for screenshots and smoke checks. |
| `docs/SYSTEM_DESIGN.md` | Architecture, boundaries, save/migration, CLI, and next steps. |
| `docs/GAME_DESIGN.md` | Chapters, balance analysis, journal/collection, and design risks. |

### Scripted autopilot

Set `STILLWATER_AUTOPILOT` to an output directory to make the game play a short 6-second
scripted session through the same mouse/click/quit path as a player, saving screenshots
(`01-start.png` … `07-calm.png`, including `06-journal.png`) and quitting cleanly. Use a
throwaway save path:

```bash
STILLWATER_SAVE=/tmp/stillwater-demo/save.json \
STILLWATER_AUTOPILOT=/tmp/stillwater-demo/shots \
cargo run
```

The screenshots in `docs/` were captured with this at 1600×1000 (from seeded mid-game ponds; see
`docs/GAME_DESIGN.md` for the balance rationale). CI also runs `fmt`, `clippy`, tests, and a
release build on Linux, Windows, and macOS — see `.github/workflows/ci.yml`.

## Design notes

- **Relaxing first.** The loop is built around watching, a satisfying click, and visible growth;
  no notifications, no streak pressure, no fail states, no ads or accounts.
- **Chapters are signposts, not gates.** They auto-complete, never expire, and reward in ripples;
  no content or upgrade is locked behind them, and every requirement is a cumulative count, so
  nothing can be missed. Treat requirements are tiny (5 → 120 total) and ask for a few taps.
- **The pond is local and yours.** Everything is a local file; no network, no telemetry.
- **The idle twist is gentle.** Offline earnings are capped and halved so returning feels like
  a gift rather than a reason to optimize your life around the game.
- **Calm motion is a first-class setting**, not an afterthought: it slows koi and water, reduces
  wake ripples/particles, removes card shake/pop, and softens squashes while keeping every state
  readable.
- **One source of truth for content and rules.** The app and CLI read the same defs; a balance
  change is made once and checked with the simulator.

## Ideas for later

- Move the koi/lily/food simulation into the core on a fixed tick with commands, events, a seed,
  and replay; then the CLI can run real feeding scenarios and bugs can be replayed exactly.
- Maybe a soft cosmetic contentment glow for recently fed koi (no flow timer; see
  `docs/GAME_DESIGN.md` for why a decaying buff is deliberately avoided).
- Chapter visual unlocks: a frog, dragonflies, a stone lantern and fireflies at dusk.
- Ambient water + sparse chimes (synth or CC0), with a mute toggle; a slow day/dusk cycle.
- A finite pond or gentle “new pond” season loop, if the open-ended growth ever feels done.
- A WASM build and an itch.io page (deferred for now); title/settings screens.

## License

Stillwater's source code is available under the [MIT License](LICENSE).

The bundled Caladea typeface is **not** covered by the MIT license: it is used under the SIL
Open Font License 1.1 — see `assets/fonts/OFL.txt`. Dependencies (macroquad, serde, serde_json)
remain under their own licenses.

## Credits

- Typeface: [Caladea](https://github.com/huertatipografica/Caladea) by Huerta Tipográfica,
  SIL Open Font License 1.1 — see `assets/fonts/OFL.txt`.
- Engine: [macroquad](https://github.com/not-fl3/macroquad) 0.4.16 (MIT/Apache-2.0), with
  `serde`/`serde_json` for saves.
- All pond visuals are drawn procedurally in code; no external art assets.
