//! Single source of truth for Stillwater's numbers, names, chapters, and copy.
//!
//! Both the game and the headless CLI read from these definitions, so balance
//! changes and new content happen in one place.

// --- Balance ---------------------------------------------------------------

pub const START_RIPPLES: f64 = 12.0;
pub const START_KOI: u32 = 3;
pub const START_LILIES: u32 = 2;

/// Ripples per second produced by one koi before the lily bonus.
pub const BASE_KOI_RATE: f64 = 0.4;
/// Each lily adds this fraction to the whole pond's flow.
pub const LILY_FLOW_BONUS: f64 = 0.12;

/// Ripples from a single treat at feed level 0, and per feed level after that.
pub const TREAT_BASE: f64 = 2.0;
pub const TREAT_STEP: f64 = 2.0;

pub const KOI_BASE_COST: f64 = 15.0;
pub const KOI_COST_GROWTH: f64 = 1.5;
pub const LILY_BASE_COST: f64 = 25.0;
pub const LILY_COST_GROWTH: f64 = 1.7;
pub const TREAT_BASE_COST: f64 = 20.0;
pub const TREAT_COST_GROWTH: f64 = 1.8;

/// Offline ripples are capped at four hours and earned at half rate.
pub const OFFLINE_CAP_SECS: f64 = 4.0 * 60.0 * 60.0;
pub const OFFLINE_EFFICIENCY: f64 = 0.5;

pub const SAVE_VERSION: u32 = 2;
pub const AUTOSAVE_SECS: f64 = 4.0;
/// Minimum time between dropped treats, so click-spam cannot outrun the pond.
pub const FEED_COOLDOWN: f64 = 0.14;
/// A dropped treat sinks away after this many seconds.
pub const PELLET_LIFETIME: f32 = 16.0;
/// Soft cap on loaded koi/lilies, so a corrupt save cannot ask for an army.
pub const MAX_KOI: u32 = 128;
pub const MAX_LILIES: u32 = 128;
pub const MAX_FEED_LEVEL: u32 = 10_000;

// --- Upgrades --------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Upgrade {
    Koi,
    Lily,
    Treat,
}

pub struct UpgradeDef {
    pub kind: Upgrade,
    pub title: &'static str,
    pub blurb: &'static str,
    pub key: &'static str,
    pub base_cost: f64,
    pub growth: f64,
}

pub const UPGRADE_DEFS: [UpgradeDef; 3] = [
    UpgradeDef {
        kind: Upgrade::Koi,
        title: "Koi",
        blurb: "Another companion drifts into the pond.",
        key: "1",
        base_cost: KOI_BASE_COST,
        growth: KOI_COST_GROWTH,
    },
    UpgradeDef {
        kind: Upgrade::Lily,
        title: "Lily pad",
        blurb: "Calms the water; each lily lifts flow by 12%.",
        key: "2",
        base_cost: LILY_BASE_COST,
        growth: LILY_COST_GROWTH,
    },
    UpgradeDef {
        kind: Upgrade::Treat,
        title: "Koi treats",
        blurb: "Finer pellets; each treat is worth more.",
        key: "3",
        base_cost: TREAT_BASE_COST,
        growth: TREAT_COST_GROWTH,
    },
];

impl Upgrade {
    pub const ALL: [Upgrade; 3] = [Upgrade::Koi, Upgrade::Lily, Upgrade::Treat];

    pub fn index(self) -> usize {
        match self {
            Upgrade::Koi => 0,
            Upgrade::Lily => 1,
            Upgrade::Treat => 2,
        }
    }

    pub fn from_index(index: usize) -> Option<Self> {
        Self::ALL.get(index).copied()
    }

    pub fn def(self) -> &'static UpgradeDef {
        &UPGRADE_DEFS[self.index()]
    }

    pub fn key(self) -> &'static str {
        self.def().key
    }

    pub fn title(self) -> &'static str {
        self.def().title
    }

    pub fn blurb(self) -> &'static str {
        self.def().blurb
    }
}

// --- Koi: six breeds, twenty-four names -------------------------------------

pub struct BreedDef {
    pub id: &'static str,
    pub name: &'static str,
    pub blurb: &'static str,
}

/// Order matches the palettes in the renderer: Kohaku, Ogon, Showa, Sanke,
/// Tancho, Asagi.
pub const BREED_DEFS: [BreedDef; 6] = [
    BreedDef {
        id: "kohaku",
        name: "Kohaku",
        blurb: "Ivory with vermilion patches.",
    },
    BreedDef {
        id: "ogon",
        name: "Ogon",
        blurb: "A single note of gold.",
    },
    BreedDef {
        id: "showa",
        name: "Showa",
        blurb: "Ink and coral on pale ground.",
    },
    BreedDef {
        id: "sanke",
        name: "Sanke",
        blurb: "White, coral, and a little ink.",
    },
    BreedDef {
        id: "tancho",
        name: "Tancho",
        blurb: "A single coral crown, nothing else.",
    },
    BreedDef {
        id: "asagi",
        name: "Asagi",
        blurb: "Pale blue-grey, a blush of coral.",
    },
];

/// Koi names are assigned by index, so a pond's koi keep their names across
/// restarts without storing a list of fish.
pub const KOI_NAMES: [&str; 24] = [
    "Mochi", "Sora", "Peach", "Yuki", "Nori", "Hana", "Kumo", "Rin", "Taro", "Aoi", "Ember",
    "Pebble", "Luna", "Biscuit", "Moss", "Opal", "Pip", "Juniper", "Tofu", "Maple", "Clover",
    "Fig", "Sunny", "Puddle",
];

pub fn breed_for_koi(index: usize) -> &'static BreedDef {
    &BREED_DEFS[index % BREED_DEFS.len()]
}

pub fn name_for_koi(index: usize) -> &'static str {
    KOI_NAMES[index % KOI_NAMES.len()]
}

// --- Chapters: gentle goals, no failure -------------------------------------

/// Three monotonic counts; every chapter can be met, missed, or locked out —
/// never any of those. A zero field means “not required”.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Requirements {
    pub koi: u32,
    pub lilies: u32,
    pub treats: u64,
}

impl Requirements {
    pub const fn new(koi: u32, lilies: u32, treats: u64) -> Self {
        Self {
            koi,
            lilies,
            treats,
        }
    }

    pub fn met(self, koi: u32, lilies: u32, treats_fed: u64) -> bool {
        koi >= self.koi && lilies >= self.lilies && treats_fed >= self.treats
    }

    /// Current/target pairs for the non-zero parts only.
    pub fn progress(self, koi: u32, lilies: u32, treats_fed: u64) -> Vec<(u64, u64)> {
        let mut parts = Vec::with_capacity(3);
        if self.koi > 0 {
            parts.push((koi.min(self.koi) as u64, self.koi as u64));
        }
        if self.lilies > 0 {
            parts.push((lilies.min(self.lilies) as u64, self.lilies as u64));
        }
        if self.treats > 0 {
            parts.push((treats_fed.min(self.treats), self.treats));
        }
        parts
    }

    /// 0.0..=1.0, averaged over the non-zero parts.
    pub fn fraction(self, koi: u32, lilies: u32, treats_fed: u64) -> f32 {
        let parts = self.progress(koi, lilies, treats_fed);
        if parts.is_empty() {
            return 1.0;
        }
        let sum: f32 = parts
            .iter()
            .map(|(current, target)| *current as f32 / (*target).max(1) as f32)
            .sum();
        sum / parts.len() as f32
    }

    /// Requirement summary for tables/CLI, e.g. `24 koi · 12 lily pads · 120 treats fed`.
    pub fn label(self) -> String {
        let mut parts = Vec::new();
        if self.koi > 0 {
            parts.push(format!("{} koi", self.koi));
        }
        if self.lilies > 0 {
            parts.push(format!("{} lily pads", self.lilies));
        }
        if self.treats > 0 {
            parts.push(format!("{} treats fed", self.treats));
        }
        parts.join(" · ")
    }

    fn progress_with(self, koi: u32, lilies: u32, treats_fed: u64, compact: bool) -> String {
        let mut parts = Vec::new();
        if self.koi > 0 {
            parts.push(if compact {
                format!("{}/{} koi", koi.min(self.koi), self.koi)
            } else {
                format!("{} / {} koi", koi.min(self.koi), self.koi)
            });
        }
        if self.lilies > 0 {
            parts.push(if compact {
                format!("{}/{} lilies", lilies.min(self.lilies), self.lilies)
            } else {
                format!("{} / {} lily pads", lilies.min(self.lilies), self.lilies)
            });
        }
        if self.treats > 0 {
            parts.push(if compact {
                format!("{}/{} treats", treats_fed.min(self.treats), self.treats)
            } else {
                format!(
                    "{} / {} treats fed",
                    treats_fed.min(self.treats),
                    self.treats
                )
            });
        }
        parts.join(" · ")
    }

    /// Journal/readable progress, e.g. `14 / 24 koi · 8 / 12 lily pads · 50 / 120 treats fed`.
    pub fn progress_label(self, koi: u32, lilies: u32, treats_fed: u64) -> String {
        self.progress_with(koi, lilies, treats_fed, false)
    }

    /// Tighter progress for the single HUD line, e.g. `14/24 koi · 8/12 lilies`.
    pub fn compact_progress_label(self, koi: u32, lilies: u32, treats_fed: u64) -> String {
        self.progress_with(koi, lilies, treats_fed, true)
    }
}

pub struct ChapterDef {
    pub id: &'static str,
    pub title: &'static str,
    /// Shown while the chapter is still in progress.
    pub blurb: &'static str,
    /// Shown in place of the blurb once the chapter is claimed (past tense, calm).
    pub completion: &'static str,
    pub requirement: Requirements,
    pub reward: f64,
}

/// Six gentle, non-blocking chapters: a first-sitting arc (1–4), a second visit
/// (5), and a full-pond finale (6). None gate content or expire.
pub const CHAPTER_DEFS: [ChapterDef; 6] = [
    ChapterDef {
        id: "first_ripples",
        title: "First Ripples",
        blurb: "A few treats, one new companion: the pond is listening.",
        completion: "The pond stirs — something small has begun.",
        requirement: Requirements::new(4, 0, 5),
        reward: 12.0,
    },
    ChapterDef {
        id: "six_colours",
        title: "Six Colours",
        blurb: "Sanke, Tancho, Asagi arrive — every breed now drifts in your water.",
        completion: "Six colours now drift between the lily pads.",
        requirement: Requirements::new(6, 4, 12),
        reward: 35.0,
    },
    ChapterDef {
        id: "lily_garden",
        title: "Lily Garden",
        blurb: "The pond has grown into a garden, with room for the koi to wander.",
        completion: "The lilies have made a garden of the water.",
        requirement: Requirements::new(10, 6, 25),
        reward: 80.0,
    },
    ChapterDef {
        id: "names_in_the_water",
        title: "Names in the Water",
        blurb: "Fourteen koi, each with a name: the pond knows its regulars.",
        completion: "The regulars have names now; the journal is filling up.",
        requirement: Requirements::new(14, 8, 50),
        reward: 220.0,
    },
    ChapterDef {
        id: "long_afternoon",
        title: "The Long Afternoon",
        blurb: "No hurry now — the water is busy, the light is golden, and the afternoon is long.",
        completion: "A long, golden afternoon settles over the pond.",
        requirement: Requirements::new(18, 10, 80),
        reward: 600.0,
    },
    ChapterDef {
        id: "stillwater",
        title: "Stillwater",
        blurb: "Twenty-four names, six colours, a full pond, and nowhere else to be.",
        completion: "The pond is complete — and still it keeps flowing.",
        requirement: Requirements::new(24, 12, 120),
        reward: 2000.0,
    },
];

pub fn chapter_def(id: &str) -> Option<&'static ChapterDef> {
    CHAPTER_DEFS.iter().find(|chapter| chapter.id == id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn ids_and_keys_are_unique() {
        let chapter_ids: HashSet<_> = CHAPTER_DEFS.iter().map(|c| c.id).collect();
        assert_eq!(chapter_ids.len(), CHAPTER_DEFS.len());
        let keys: HashSet<_> = UPGRADE_DEFS.iter().map(|u| u.key).collect();
        assert_eq!(keys.len(), UPGRADE_DEFS.len());
        let breeds: HashSet<_> = BREED_DEFS.iter().map(|b| b.id).collect();
        assert_eq!(breeds.len(), BREED_DEFS.len());
        let names: HashSet<_> = KOI_NAMES.iter().collect();
        assert_eq!(names.len(), KOI_NAMES.len());
    }

    #[test]
    fn content_numbers_are_sane() {
        assert!(
            UPGRADE_DEFS
                .iter()
                .all(|def| def.base_cost > 0.0 && def.growth > 1.0)
        );
        assert!(CHAPTER_DEFS.iter().all(|chapter| chapter.reward > 0.0));
        assert_eq!(KOI_NAMES.len(), 24);
        assert_eq!(BREED_DEFS.len(), 6);
    }

    #[test]
    fn requirement_progress_behaves() {
        let req = Requirements::new(4, 0, 5);
        assert!(!req.met(4, 99, 4));
        assert!(req.met(4, 0, 5));
        assert_eq!(req.label(), "4 koi · 5 treats fed");
        assert_eq!(req.progress_label(3, 2, 1), "3 / 4 koi · 1 / 5 treats fed");
        assert_eq!(req.compact_progress_label(3, 2, 1), "3/4 koi · 1/5 treats");
        assert!((req.fraction(2, 0, 5) - 0.75).abs() < 1e-6);
        assert!(req.progress(99, 99, 99).iter().all(|(c, t)| c == t));

        let mixed = Requirements::new(24, 12, 120);
        assert!(!mixed.met(24, 12, 119));
        assert!(mixed.met(24, 12, 120));
        assert_eq!(
            mixed.progress_label(12, 6, 60),
            "12 / 24 koi · 6 / 12 lily pads · 60 / 120 treats fed"
        );
        assert_eq!(
            mixed.compact_progress_label(12, 6, 60),
            "12/24 koi · 6/12 lilies · 60/120 treats"
        );
        assert!((mixed.fraction(12, 6, 60) - 0.5).abs() < 1e-6);
    }

    #[test]
    fn every_chapter_has_a_real_requirement() {
        for chapter in CHAPTER_DEFS {
            assert!(
                chapter.requirement.koi > 0
                    || chapter.requirement.lilies > 0
                    || chapter.requirement.treats > 0
            );
            assert!(!chapter.completion.is_empty());
        }
    }
}
