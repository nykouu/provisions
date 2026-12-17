//! Reads and writes the KeyValues text format TF2 uses for HUD files (`.res`).
//!
//! The file's own bytes are the source of truth. Parsing only records where
//! each key and value sits, and an edit replaces just those bytes. Comments,
//! spacing and odd formatting therefore survive by construction.
//!
//! ```
//! use hud_kv::Document;
//!
//! let mut doc = Document::parse("\"Health\"\n{\n\t\"xpos\"\t\"c-50\" // centred\n}\n");
//! let health = doc.find(&["Health"]).unwrap();
//! let xpos = doc.child(health, "xpos").unwrap();
//! doc.set_value(xpos, "c-37").unwrap();
//! assert_eq!(doc.to_bytes(), b"\"Health\"\n{\n\t\"xpos\"\t\"c-37\" // centred\n}\n");
//! ```

mod document;
mod encoding;
mod parser;

pub use document::{Document, EditError, NodeId};
pub use parser::{Directive, DirectiveKind, Problem, ProblemKind};
