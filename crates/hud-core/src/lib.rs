//! Opens TF2 HUDs and describes them for an editor to show.
//!
//! Nothing here knows about windows or buttons. [`steam`] finds the game,
//! [`Hud`] opens a HUD on top of the game's own files, and [`view`] lists what
//! is on a screen: where each thing sits, what it says, and which file and
//! line put it there.

pub mod assets;
mod catalogue;
pub mod clipboard;
pub mod edit;
mod edits;
mod game;
mod hud;
mod moment;
mod pictures;
mod samples;
pub mod save;
mod scheme;
pub mod steam;
mod typeface;
pub mod view;

pub use game::{Game, GameError};
pub use hud::{Font, Hud, HudError, Owner};
pub use hud_assets::{Clip, Picture};
pub use moment::{Class, Holding, Mode, Moment};
pub use scheme::Effects;
