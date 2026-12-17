//! Finds and reads TF2's own files, straight from the player's copy of the
//! game. Nothing here ever writes to the game folder.

mod vpk;
mod vtf;
mod write;

pub use vpk::{Vpk, VpkError};
pub use vtf::{read_vtf, Picture, VtfError};
pub use write::write_vtf;
