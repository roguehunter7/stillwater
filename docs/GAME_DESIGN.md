# Stillwater v2 — Pond Chapters, Journal & Balance Design

*Design note for the “Pond Chapters” + Pond Journal layer. Numbers are modelled against the v2 code (`crates/stillwater-core/src/content.rs`).*

**Implementation status (v0.2 shipped):** the six-chapter table below is implemented with ANDed three-part requirements, `KOI_COST_GROWTH = 1.50`, completion copy, the full 24-name journal grid, header summary, compact HUD progress, name-arrival popups, and first-of-breed toasts. Contentment is deliberately not implemented as a flow timer (existing happy wiggle/squash unchanged). The earlier five-chapter scaffold has been removed.

## 1. Current balance read

**Starting state.** 12 ripples, 3 koi (Mochi the Kohaku, Sora the Ogon, Peach the Showa), 2 lilies. Flow = `0.4 × koi × (1 + 0.12 × lilies)` = **1.49 ripples/s**. First prices: koi 15, lily 25, treat level 1 = 20; a treat is worth `2 + 2 × level`.

**Model assumptions** (Python, 0.05 s step, treat travel ignored, integer ceil prices):
- Buys: best simple payback (`cost ÷ added ripples/s`), saving for the best option. Treats are only bought while feeding.
- **Idle-only:** never feeds or buys treats except clicking the treats needed for chapters at ~2 clicks/s; treat level stays 0.
- **Active feeder:** 1.5 eaten treats/s (~one every 0.7 s; under the 0.14 s cooldown), feeding continuously; treat upgrades bought while payback is good, capped at level 6 (see below).
- **Return:** 5-minute visits, feeding at 1.5/s during the visit, 4 h away between visits; offline = 50% × flow × 4 h.

**What the numbers say** (koi growth 1.50; current 1.55 in parentheses):
- **Early pacing is healthy.** 4th koi at **2.1 s**, 6th koi ~29 s, 3rd lily ~25–35 s; 10 koi + 6 lilies in under 3 min idle; 14 koi + 8 lilies ~8.5 min idle (10 min at 1.55).
- Flow checks: 10 koi / 6 lilies = 6.9/s; 14/8 = 11.0/s; 18/10 = 15.8/s; 24/12 = 23.4/s.
- **The stall is the koi tail.** Koi payback grows exponentially while the gain is linear: at 14/8 the next koi is 1,298 for +0.78/s (~28 min payback); at 18/10 it is 6,569 for +0.88/s (~2.1 h); the 24th koi is 49,879. Idle reaches 18 koi at ~27 min, 20 at ~53 min, 22 at ~91 min, **24 at ~3.1 h**. With today’s 1.55: ~40 min / ~70 min / ~2.4 h / **~5.2 h**. This tail is the only real stall — and where the gentle multi-session arc belongs.
- **Treats stay relevant, but the upgrade has a sweet spot.** At level 6 a treat is 14; at 1.5 treats/s that is **+21/s** on top of idle flow — about 2× the starting idle rate and still 50–90% of idle flow at 18–24 koi. Upgrade paybacks at 1.5/s: 6.7 s (L1), 12 s (L2), 22 s (L3), 39 s (L4), 70 s (L5), 126 s (L6), 227 s (L7). **Levels 1–6 are strong for any feeder; 7+ are a luxury/trap** (and an optimizer that keeps buying them reaches the finale ~10% slower). At 1/s those paybacks are 1.5× longer; at 0.5/s, 3×. Idle-only gets nothing from treats, so buying a treat level without clicking is a trap — that is fine (the card says “each treat is worth more”), and treat chapters now give a reason to click.
- **Active feeding helps early, then runs parallel to idle:** 18 koi at ~11 min, 24 koi at ~1.5 h (1.55: ~16 min / ~2.7 h). Sensitivity at 0.5 / 1 / 1.5 / 2 treats/s: finale at ~2.4 h / ~1.9 h / ~1.6 h / ~1.4 h; chapters 1–4 barely move (2–8 min).
- **The earlier 5-chapter scaffold ended at 12 koi / 10 lilies:** ~12 min idle, ~4 min active, and *visit 1* for a returner. It never asked for a second visit and never asked for a treat. The six-chapter arc below replaced it to span the 18→24 tail and give treats a purpose; it is the version now in `content.rs`.

## 2. Chapter proposal

Six ordered chapters; requirements are **ANDed** (0 = not required) and **strictly monotonic** (koi, lilies and treats only ever rise), so **no chapter can be missed, skipped or locked out**. A chapter auto-completes and pays its reward once the instant every threshold holds; rewards are one-time, never expire, never multiply rates. Count `treats_fed` on **eaten** treats — the same event as the `+N` popup and ripples — so dropped-but-uneaten pellets don’t count.

**Constant change (adopted):** `KOI_COST_GROWTH 1.55 → 1.50` (all other numbers unchanged). The first 10 minutes barely move, but the 18→24 koi tail drops from ~4.5 h to ~2.6 h idle (2.7 h → 1.5 h active), making the finale a 3-check-in arc instead of a 5-check-in one and letting all 24 names land at the last chapter. **Status:** 1.50 was adopted; the parenthesised 1.55 times are kept only for historical comparison.

| # | ID | Title | One-line copy (journal, while in progress) | Koi | Lilies | Treats fed | Reward | Idle-only | Active (1.5/s) | Return (5 min / 4 h) |
|---|---|---|---|--:|--:|--:|--:|---|---|---|
| 1 | `first_ripples` | First Ripples | A few treats, one new companion: the pond is listening. | 4 | 0 | 5 | 12 | ~5–10 s | ~10 s | visit 1 |
| 2 | `six_colours` | Six Colours | Sanke, Tancho, Asagi arrive — every breed now drifts in your water. | 6 | 4 | 12 | 35 | ~1 min | ~1 min | visit 1 |
| 3 | `lily_garden` | Lily Garden | The pond has grown into a garden, with room for the koi to wander. | 10 | 6 | 25 | 80 | ~2.5–3 min | ~1.5 min | visit 1 |
| 4 | `names_in_the_water` | Names in the Water | Fourteen koi, each with a name: the pond knows its regulars. | 14 | 8 | 50 | 220 | ~8–9 min | ~3.5 min | visit 1 (late in the first 5 min) |
| 5 | `long_afternoon` | The Long Afternoon | No hurry now — the water is busy, the light is golden, and the afternoon is long. | 18 | 10 | 80 | 600 | ~27 min | ~11 min | visit 2 (~4 h) |
| 6 | `stillwater` | Stillwater | Twenty-four names, six colours, a full pond, and nowhere else to be. | 24 | 12 | 120 | 2,000 | ~3.1 h | ~1.5 h | visit 3 (~8 h) |

**Reading the table**
- **Idle-only** includes the treat clicks: 5 / 12 / 25 / 50 / 80 / 120 are cumulative, so the whole arc asks for 120 clicks in total (~1 min at 2 clicks/s, free, worth 2 each at level 0). They are always the smallest, last condition, so a pure idler never feels blocked on a number; they just tap the water for a moment.
- **Active** at 2 treats/s reaches the finale in ~1.3 h; at 1/s, ~1.9 h; at 0.5/s, ~2.4 h. Chapter 4 completes inside the first 4 minutes of a 1.5/s session, so a returner finishes chapters 1–4 in their first sitting.
- **Return** = 5 min visit with 1.5/s feeding + 4 h away. Never-feeding returners (clicking only the treat requirement) get chapter 6 at **visit 4 (~12 h)**. At 1.55: active finale ~2.7 h, feeding returner visit 4 (~12 h), idle returner visit 5 (~16 h).
- **Rewards** total 2,947 — ≈2% of the ~155k ripples needed to finish at 1.50, so they cannot skip a chapter or inflate the economy. They are deliberately generous relative to the *next* purchase early (12 vs. the 5th koi’s 23; 35 vs. the 6th koi’s 51) and token-sized late (2,000 ≈ 4% of the 24th koi’s 49,879). Never scale a reward with rate or koi count; never allow a re-claim.
- **Ordering** is narrative only. Because all three counts are monotonic, a migrated or returning save may satisfy several chapters at once; claim in ID order and batch the toast (the current `claim_chapters` loop already does this).
- **If the journal must stay at five rows** (existing 76 px row layout, no UI change): drop `lily_garden` and keep the rest — `first_ripples` (4/0/5, 12) → `six_colours` (6/4/12, 35) → `names_in_the_water` (14/8/50, 220) → `long_afternoon` (18/10/80, 600) → `stillwater` (24/12/120, 2,000). The arc still spans ~1 min → ~9 min → ~27 min → ~3.1 h idle (~1 min → ~3.5 min → ~11 min → ~1.5 h active; visit 1 → visit 1 → visit 2 → visit 3), and all copy/names stay the same.

**Completion copy** (shown in place of the blurb once a chapter is claimed; past tense, calm, no exclamation marks):
1. First Ripples — *The pond stirs — something small has begun.*
2. Six Colours — *Six colours now drift between the lily pads.*
3. Lily Garden — *The lilies have made a garden of the water.*
4. Names in the Water — *The regulars have names now; the journal is filling up.*
5. The Long Afternoon — *A long, golden afternoon settles over the pond.*
6. Stillwater — *The pond is complete — and still it keeps flowing.*

Toast: keep `Chapter complete — <Title> · +<N> ripples`; for the finale use `Stillwater — the pond is complete. Stay as long as you like. · +2,000 ripples`. HUD: keep one quiet pointer, e.g. `Next: Stillwater · 18 / 24 koi`; once all six are done: `Every chapter is complete — the pond is at peace.`

## 3. Pond journal

**What it shows** (on-demand modal, opened with J/button; the pond keeps running behind it):
- **Header:** “Pond journal” · `small things, quietly gathered · 4 of 6 chapters · 18 of 24 names · 6 of 6 breeds`. When complete, the subtitle becomes `the pond is complete — keep tending whenever you like`. Footer: `Chapters complete on their own — no timers, no streaks.`
- **Chapters (left):** all six in order, each with state dot (ring = not yet, sage = complete, gold = claimed), title, `+N ripples`, one-line copy (blurb while in progress; completion line once claimed), progress label (`14 / 24 koi · 8 / 12 lilies · 50 / 120 treats fed`, omitting zero parts; `complete` once claimed) and a thin progress bar averaged over the non-zero parts. No claim buttons, no red badges.
- **Koi (right):** the six breeds in palette order, each with its blurb (dimmed `not yet met` until that breed appears), header `6 / 6 breeds`; then the 24-name collection: a compact 4 × 6 grid in index order (or grouped under each breed), met names in cream, unmet as faint `· · ·`, header `9 / 24 names`. The current build uses the **full 24-name grid** — the names are the collection layer; hiding 18 of them wasted the hook. The three starters are met on first launch, so the journal is never empty.
- **Pond notes:** Ripples gathered (`total_earned`), Treats fed, Koi invited, Lilies grown, Time by the pond (`pond_seconds`), Chapters `n / 6`. (Breeds/names counts sit in the Koi header; no extra rows needed.)

**Koi names & breeds** (palette order; `name = KOI_NAMES[koi_index % 24]`, `breed = koi_index % 6` — these are already in `content.rs` and read well; keep them):

| Palette | Breed | Blurb | Name indices | Names (in index order) |
|--:|---|---|---|---|
| 0 | Kohaku | Ivory with vermilion patches. | 0, 6, 12, 18 | Mochi, Kumo, Luna, Tofu |
| 1 | Ogon | A single note of gold. | 1, 7, 13, 19 | Sora, Rin, Biscuit, Maple |
| 2 | Showa | Ink and coral on pale ground. | 2, 8, 14, 20 | Peach, Taro, Moss, Clover |
| 3 | Sanke | White, coral, and a little ink. | 3, 9, 15, 21 | Yuki, Aoi, Opal, Fig |
| 4 | Tancho | A single coral crown, nothing else. | 4, 10, 16, 22 | Nori, Ember, Pip, Sunny |
| 5 | Asagi | Pale blue-grey, a blush of coral. | 5, 11, 17, 23 | Hana, Pebble, Juniper, Puddle |

Index-order array for direct copy (24 entries):
`Mochi, Sora, Peach, Yuki, Nori, Hana, Kumo, Rin, Taro, Aoi, Ember, Pebble, Luna, Biscuit, Moss, Opal, Pip, Juniper, Tofu, Maple, Clover, Fig, Sunny, Puddle`

Koi #1 = Mochi the Kohaku; #6 = Hana the Asagi (last new breed); #24 = Puddle the Asagi (last name). Beyond 24, names cycle from the top and the collection stays at 24 first meetings.

## 4. Should we add a “contentment” feeding boost?

**Verdict: no flow-boosting timer. Keep feeding meaningful with chapters, the treat upgrade and a little cosmetic warmth.**

- **Treats are not actually irrelevant.** At level 6, 1.5 treats/s is +21/s — 2× the early idle rate and 50–90% of late idle flow; levels 1–6 pay for themselves in 7–126 s; and the arc asks for 120 treats. There is no gap that a buff needs to fill.
- **A recent-fed bonus is a timer in disguise.** “Recently fed” means it expires; flow drops while you watch, so stopping or closing feels like losing something. That is exactly the subtle pressure the game avoids (no timers, no streaks, no “feed before you leave”), and it creates a “cold pond” moment on return from a 4 h absence. Offline rules get awkward too: include the buff and players optimise their departure; exclude it and flow visibly drops on return.
- **It muddies the economy.** The boost would stack with treat level and with pond size (more koi = more content koi = bigger buff), reward rapid clicking, and make the journal/CLI balance harder to explain — for a feel that the existing happy wiggle, squash, petals, ripple burst and `+N` popup already deliver.
- **What keeps treats meaningful instead:** the six treat thresholds (5 → 120) and `Treats fed` in the journal; treat levels 1–6 as a genuinely strong buy for anyone who feeds; and a **cosmetic contentment** polish — let a fed koi’s `happy` state and 1.15× swim speed last ~6 s instead of 1 s (maybe a tiny warm ring). No rate change, no meter, no timer, nothing to lose.
- If a flow effect is insisted on, the least-bad version: **after any treat is eaten, the pond is “content” for 15 s: +10% flow, refreshed (not stacked), never active while offline, max +10% regardless of koi count, no countdown UI** (only a soft warm tint on the rate). Treat it as decoration, not a mechanic. I would ship without it.

## 5. Finite or endless?

**Finite story, endless pond.** Stillwater completes at chapter 6 (24 koi, 12 lilies, 120 treats, 24/24 names, 6/6 breeds). After that: no chapter 7, no reset, no new currency, no cap — the shop stays open, koi 25+ are “newcomers” (names cycle, collection stays 24), lilies and treat levels keep going, offline flow continues, and the journal records the completed pond at peace.
- **Why not a hard cap:** it turns the finale into a wall and removes the idle loop that is the game. **Why not a “new pond” prestige reset:** it would erase the journal, names and breeds — the whole point of v2 — and contradict “nothing to lose”. **Why not endless chapters:** infinite thresholds become grind or force reward inflation; six chapters give closure and can be extended later as a “Volume II” without changing this arc.
- Post-finale, one optional quiet line in the journal is enough: `The pond is complete — keep tending whenever you like.` No dailies, no streak, no “season”. If the pond grows past 24 koi, show `Newcomers: N` (or none); don’t invent a second collection.

## 6. Risks and anti-patterns

- **Chores/FOMO:** no daily/weekly/streak, no countdowns, no “feed before it expires”, no missable chapters, no decay. Rewards auto-grant on completion — no claim button, no unread badge, no red dot. Only gold marks “done”.
- **Treat quotas:** 120 is the ceiling for the whole game, cumulative, free, and always the smallest bar; never put a big treat gate in front of an early chapter. Don’t make a single treat count the HUD’s main progress, and don’t colour unmet progress coral/red — use the ring/sage/gold language already in the journal.
- **HUD as a to-do list:** show only the next chapter, compact (`Next: Stillwater · 18 / 24 koi`); the full three-part progress belongs in the journal. Existing `progress_label` is too long for the 380 px HUD once it has three parts.
- **Reward inflation/exploits:** one-time only, fixed amounts, no multipliers, no repeatable claims, no scaling with rate; migration must pay each chapter exactly once (reload/autosave safe). Total 2,947 is intentionally ~2% of finishing spend.
- **Copy tone:** warm, concrete, second person; no “Quest complete!”, “Reward unlocked!”, “Hurry!”, no urgency or exclamation marks; completion lines are past tense. Never imply the pond needs you.
- **Celebration vs calm:** use the existing `celebrate(calm)` path so calm motion stays gentle; no forced modal on completion — a toast plus a soft pond ripple and a journal row that quietly flips is enough. Don’t rely on colour alone (`complete` text + dot).
- **Migration:** v1 saves arrive with `treats_fed = 0`; chapters auto-claim in order on load and pay once. A long-held pond will unlock chapters 1–6 as its keeper feeds 5 → 120 treats — frame it as filling in the journal, not as starting over. Never overwrite or re-pay claims.
- **Layout (resolved):** at the 980×640 minimum window the journal is 560 px tall; six chapter rows now use `row_h = 67` with title +18, copy +34, progress +50, bar +57, and the full 24-name grid fits in the right column at 4 columns × 6 rows. A layout unit test checks the modal and top-right controls at four window sizes.

## 7. One small delight worth including (implemented)

**Name the arrival.** When a koi is invited, the new fish floats `<Name> · <Breed>` over the water (e.g. `Aoi · Sanke`), and the first koi of a breed adds a quiet toast: `A new breed joins the pond: Sanke.` This makes the collection visible in the pond, not only in the journal, and turns a shop purchase into meeting a character. On claiming Stillwater, the journal subtitle becomes `the pond is complete — keep tending whenever you like`, and the HUD line settles on `Every chapter is complete — the pond is at peace.` Hovering a koi/name for a tooltip remains a nice optional extra.

### Implementation notes (shipped in v0.2)
- **Requirement model:** `Requirements { koi, lilies, treats }` with `met`, component-wise `progress`/`progress_label`/`compact_progress_label` (zeros omitted), and `fraction` averaged over non-zero parts. Used by all six chapters; tests cover the triple model.
- **Save:** v2 `treats_fed` + `claimed_chapters`; `treats_fed` increments only from eaten treats (`Game::add_treats`).
- **CLI check (actual, 0.25s step, travel ignored):** `--strategy idle --treats-per-min 120` completes chapters at 00:02, 00:17, 01:19, 05:17, 19:36, 2:34:51; `--strategy smart --treats-per-min 90` completes them at 00:03, 00:20, 01:02, 03:32, 12:29, 1:33:10 (its payback rule buys treat levels beyond 6, so it lands slightly slower than the capped model). `--strategy passive` completes none.
- **Constant:** `KOI_COST_GROWTH` is 1.50; README and cost tests were updated (`15 × 1.5ⁿ`; 2nd koi 23, 3rd 34).
- **Journal layout:** six rows at `row_h = 67`; full 24-name 4×6 grid; completion copy replaces blurb once claimed; header summary; fits the 980×640 minimum window.
- **Name arrival:** implemented (`<Name> · <Breed>` popup + first-of-breed toast).
