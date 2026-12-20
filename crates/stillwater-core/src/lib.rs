//! Stillwater's pure core: rules, content, chapters, and save handling.
//!
//! No rendering or windowing dependencies live here, so the same code powers
//! the game, the headless balance CLI, and the test suite.

pub mod content;
mod game;

pub use content::*;
pub use game::*;
