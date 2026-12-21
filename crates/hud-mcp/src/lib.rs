//! Lets AI apps look at a HUD and change it, with the Model Context Protocol.
//!
//! [`Server::handle`] answers one message. Where messages come from is up to
//! whoever calls it: [`link`] covers a program that an AI app starts, which
//! passes everything on to the editor's window if that's open.

pub mod draw;
pub mod link;
mod tools;

use std::path::PathBuf;

use hud_core::save::Backups;
use hud_core::Hud;
use serde_json::{json, Value};

/// What a message did to the open HUD, so that a window can keep up.
#[derive(Default)]
pub struct Effect {
    /// Another HUD is open now.
    pub opened: bool,
    /// The HUD was changed or saved.
    pub changed: bool,
    /// The HUD that was open before another was opened, for a window that
    /// keeps both.
    pub replaced: Option<Hud>,
}

/// Answers messages from an AI app.
pub struct Server {
    /// The game's folder, if it isn't in Steam's usual places.
    pub game: Option<PathBuf>,
    /// Where copies go before saving.
    pub backups: Backups,
    /// The date and time, for naming backups.
    pub now: fn() -> String,
    /// Whether the person can see the HUD in a window.
    pub windowed: bool,
}

/// The newest version of the protocol that this knows.
const VERSION: &str = "2025-06-18";
const KNOWN: [&str; 4] = ["2024-11-05", "2025-03-26", "2025-06-18", "2025-11-25"];

const ABOUT: &str = "Provisions edits HUDs for Team Fortress 2. \
Start with open_hud, then see_screen to look at a screen and list_elements for exact places. \
Places are in pixels of the screen size you ask for, 1920 by 1080 unless you say otherwise. \
TF2 has a normal and a compact layout, and a player only sees one of them: open_hud says which. \
Nothing reaches the disk until save_hud, and every change can be undone. \
Prefer move_element and the other specific tools to write_file. \
Only call use_in_tf2 when the person asks to try the HUD.";

impl Server {
    /// Answers one message, which is one line of JSON. Some need no answer.
    pub fn handle(&self, message: &str, hud: &mut Option<Hud>) -> (Option<String>, Effect) {
        let mut effect = Effect::default();
        let message: Value = match serde_json::from_str(message) {
            Ok(message) => message,
            Err(_) => {
                return (
                    Some(failure(&Value::Null, -32700, "That isn't JSON.")),
                    effect,
                )
            }
        };
        let method = message["method"].as_str().unwrap_or_default();
        // Only requests have an id, and only they get an answer.
        let Some(id) = message.get("id").filter(|id| !id.is_null()) else {
            return (None, effect);
        };
        if method.is_empty() {
            return (None, effect);
        }
        let result = match method {
            "initialize" => {
                let asked = message["params"]["protocolVersion"].as_str();
                let version = asked.filter(|v| KNOWN.contains(v)).unwrap_or(VERSION);
                json!({
                    "protocolVersion": version,
                    "capabilities": { "tools": {} },
                    "serverInfo": {
                        "name": "provisions",
                        "title": "Provisions HUD Editor",
                        "version": env!("CARGO_PKG_VERSION"),
                    },
                    "instructions": ABOUT,
                })
            }
            "ping" => json!({}),
            "tools/list" => json!({ "tools": tools::list() }),
            "tools/call" => {
                let params = &message["params"];
                let name = params["name"].as_str().unwrap_or_default();
                let arguments = params.get("arguments").cloned().unwrap_or(json!({}));
                match tools::call(self, name, arguments, hud, &mut effect) {
                    Some(Ok(content)) => json!({ "content": content }),
                    // The assistant should see what went wrong, so this isn't
                    // an error of the protocol.
                    Some(Err(why)) => json!({
                        "content": [{ "type": "text", "text": why }],
                        "isError": true,
                    }),
                    None => {
                        let answer = failure(id, -32602, "There's no tool with that name.");
                        return (Some(answer), effect);
                    }
                }
            }
            _ => return (Some(failure(id, -32601, "That isn't supported.")), effect),
        };
        let answer = json!({ "jsonrpc": "2.0", "id": id, "result": result });
        (Some(answer.to_string()), effect)
    }
}

fn failure(id: &Value, code: i32, message: &str) -> String {
    let error = json!({ "code": code, "message": message });
    json!({ "jsonrpc": "2.0", "id": id, "error": error }).to_string()
}
