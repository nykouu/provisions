//! Works out where everything in a TF2 HUD sits on screen, in real pixels.
//!
//! The rules were learned by reading Valve's public SDK and checked against
//! the running game (see `tools/hud-calibrate`). No SDK code is used here.
//!
//! It happens in three steps:
//!
//! 1. [`merge::load`] reads a layout file, pulls in its `#base` files, and
//!    applies platform conditions and compact-mode values. Every value
//!    remembers which file and line it came from.
//! 2. [`Scene`] turns blocks into panels and works out their sizes.
//! 3. [`Scene::screen_rect`] follows pins and parents to a place on screen.
//!
//! [`game`] knows which files make up each screen.

pub mod animations;
mod controls;
pub mod game;
pub mod merge;
mod scene;
pub mod units;

pub use scene::{
    Block, Corner, Given, Panel, PanelId, Pinned, Rect, Repeat, Scene, Screen, Setting,
};
