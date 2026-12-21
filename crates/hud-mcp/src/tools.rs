//! What an AI app can do, and how each thing is done.

use std::fs;
use std::path::{Path, PathBuf};

use base64::prelude::{Engine, BASE64_STANDARD};
use hud_core::assets::{self, Installed};
use hud_core::edit::{self, Change, Painted, ShapeKind};
use hud_core::save::{self, SaveError};
use hud_core::view::{describe, Element, Kind, Request, View};
use hud_core::{steam, Game, Hud, Moment, Owner};
use serde::de::DeserializeOwned;
use serde::Deserialize;
use serde_json::{json, Value};

use crate::{draw, Effect, Server};

type Answer = Result<Vec<Value>, String>;

fn text(words: impl Into<String>) -> Answer {
    Ok(vec![json!({ "type": "text", "text": words.into() })])
}

/// Every tool, described for an assistant.
pub(crate) fn list() -> Value {
    let kinds: Vec<Value> = Kind::ALL.iter().map(|(kind, _)| json!(kind)).collect();
    // Which screen something is on, and how it's being shown.
    let screen = json!({
        "screen": { "type": "string", "enum": kinds, "description": "Which screen. main-hud is what players see in a match." },
        "width": { "type": "integer", "description": "Screen width in pixels. 1920 if left out." },
        "height": { "type": "integer", "description": "Screen height in pixels. 1080 if left out." },
        "compact": { "type": "boolean", "description": "The compact layout (TF2's minimal HUD). Left out, it's the one this player's TF2 shows." },
        "moment": {
            "type": "object",
            "description": "What's going on in the game, which decides what's on screen.",
            "properties": {
                "class": { "type": "string", "enum": ["scout", "soldier", "pyro", "demoman", "heavy", "engineer", "medic", "sniper", "spy"] },
                "red": { "type": "boolean" },
                "health": { "type": "integer" },
                "ammo": { "type": "integer" },
                "charge": { "type": "integer" },
                "mode": { "type": "string", "enum": ["points", "flag", "payload", "payload-race", "king-of-the-hill", "tournament"] }
            }
        }
    });
    let tool = |name: &str,
                title: &str,
                about: &str,
                on_screen: bool,
                more: Value,
                needs: &[&str],
                hints: Value| {
        let mut properties = if on_screen { screen.clone() } else { json!({}) };
        if let (Some(all), Some(more)) = (properties.as_object_mut(), more.as_object()) {
            all.extend(more.clone());
        }
        let mut needs: Vec<&str> = needs.to_vec();
        if on_screen {
            needs.insert(0, "screen");
        }
        json!({
            "name": name,
            "title": title,
            "description": about,
            "inputSchema": { "type": "object", "properties": properties, "required": needs },
            "annotations": hints,
        })
    };
    let reads = json!({ "readOnlyHint": true, "openWorldHint": false });
    // These can all be undone, and don't touch the disk.
    let edits = json!({ "readOnlyHint": false, "destructiveHint": false, "openWorldHint": false });
    let writes = json!({ "readOnlyHint": false, "destructiveHint": true, "openWorldHint": false });
    let id = json!({ "type": "string", "description": "The element's id, from list_elements." });
    json!([
        tool("list_huds", "List HUDs", "Lists the HUDs in this player's TF2, and which one is open.", false, json!({}), &[], reads.clone()),
        tool(
            "open_hud", "Open a HUD",
            "Opens a HUD to look at or change. Use one of the names from list_huds, or \"default\" to start a new HUD from TF2's own.",
            false, json!({ "name": { "type": "string" } }), &["name"], edits.clone()
        ),
        tool("see_screen", "See a screen", "Draws a screen of the open HUD as an image. Things the game fills in by itself are outlined with their name.", true, json!({}), &[], reads.clone()),
        tool(
            "list_elements", "List elements",
            "Lists what's on a screen: id, name, and place as [left, top, width, height] in pixels. Indented ones are inside the one above. Moving a group moves everything in it.",
            true, json!({
                "inside": { "type": "string", "description": "Only this element and what's in it." },
                "hidden": { "type": "boolean", "description": "Also list what isn't showing at this moment." }
            }), &[], reads.clone()
        ),
        tool("get_element", "Get an element", "Gives every raw value of one element, and the file and line each comes from.", true, json!({ "id": id }), &["id"], reads.clone()),
        tool(
            "move_element", "Move or resize an element",
            "Moves or resizes an element or group. Leave width and height out to only move it. Letters and everything inside are resized too.",
            true, json!({
                "id": id,
                "left": { "type": "number" }, "top": { "type": "number" },
                "new_width": { "type": "number" }, "new_height": { "type": "number" }
            }), &["id", "left", "top"], edits.clone()
        ),
        tool(
            "stick_element", "Stick an element to a side",
            "Measures an element's place from another part of the screen, without moving it. This decides where it goes on other screen shapes.",
            true, json!({
                "id": id,
                "across": { "type": "string", "enum": ["left", "centre", "right"] },
                "down": { "type": "string", "enum": ["top", "middle", "bottom"] }
            }), &["id", "across", "down"], edits.clone()
        ),
        tool("set_value", "Set a raw value", "Sets one raw value of an element, such as fgcolor, zpos, visible or labelText.", true, json!({ "id": id, "key": { "type": "string" }, "value": { "type": "string" } }), &["id", "key", "value"], edits.clone()),
        tool(
            "set_image", "Change an image",
            "Makes an element show a PNG, JPEG, WebP or GIF from this computer. It's converted for TF2 and keeps its shape, and moving ones keep moving. On a 3D backdrop, it takes the backdrop's place. On an image button in a menu, `when` sets the image it swaps to while hovered or clicked instead; an empty path takes that swap away.",
            true, json!({
                "id": id,
                "path": { "type": "string", "description": "Full path of the image." },
                "when": { "type": "string", "enum": ["always", "hovered", "clicked"], "description": "For image buttons only. Always if left out." }
            }), &["id", "path"], edits.clone()
        ),
        tool(
            "add_element", "Add an image, text or a shape",
            "Adds an image, some text or a shape. Give one of path, text or shape. Without a group, it stands on its own. With one, it moves along with it, but TF2 only draws what's inside the group's own box, so check with see_screen. Rectangles are drawn by the game; other shapes are white images, coloured with set_colour on their image.",
            true, json!({
                "group": { "type": "string", "description": "The id of an element to add it beside. Leave it out for something that stands on its own." },
                "left": { "type": "number" }, "top": { "type": "number" },
                "new_width": { "type": "number" }, "new_height": { "type": "number" },
                "path": { "type": "string" }, "text": { "type": "string" },
                "shape": { "type": "string", "enum": ["rectangle", "rounded", "ellipse", "triangle", "star", "diamond"] }
            }), &["left", "top", "new_width", "new_height"], edits.clone()
        ),
        tool(
            "set_effect", "Add or remove a quick effect",
            "Gives an element a shadow, glow or outline, or takes it away when colour is left out. A shadow is a copy behind that follows it. On text, a glow is a blurred copy, and TF2 always draws outlines black and a pixel wide. On images that this HUD added, outlines and glows are drawn into the image.",
            true, json!({
                "id": id,
                "effect": { "type": "string", "enum": ["shadow", "glow", "outline"] },
                "red": { "type": "integer" }, "green": { "type": "integer" }, "blue": { "type": "integer" },
                "opacity": { "type": "integer", "description": "From 0 to 255. Solid if left out." },
                "size": { "type": "number", "description": "In pixels: how far away a shadow is, or how wide a glow or outline is." }
            }), &["id", "effect"], edits.clone()
        ),
        tool(
            "rotate_element", "Turn an image",
            "Turns an image clockwise. TF2 turns its own images by quarter turns only; images this HUD added can go to any angle.",
            true, json!({ "id": id, "degrees": { "type": "number" } }), &["id", "degrees"], edits.clone()
        ),
        tool(
            "stack_element", "Put an element in front or behind",
            "Puts an element in front of everything in the same group, or behind it.",
            true, json!({ "id": id, "front": { "type": "boolean" } }), &["id", "front"], edits.clone()
        ),
        tool("remove_element", "Remove an element", "Takes out something that this HUD added. Things that come with TF2 can only be hidden, with set_value visible 0.", true, json!({ "id": id }), &["id"], edits.clone()),
        tool("list_fonts", "List fonts", "Lists the fonts on this computer and the ones the HUD already has.", false, json!({}), &[], reads.clone()),
        tool(
            "set_font", "Change a font",
            "Writes an element's letters in another font, copying it into the HUD if needed.",
            true, json!({ "id": id, "family": { "type": "string" }, "everywhere": { "type": "boolean", "description": "Change everything that uses the same font, not only this." } }), &["id", "family"], edits.clone()
        ),
        tool(
            "set_colour", "Change a colour",
            "Sets a colour of an element: its letters, its background, or a tint that its image is multiplied by.",
            true, json!({
                "id": id,
                "part": { "type": "string", "enum": ["letters", "background", "image"] },
                "red": { "type": "integer" }, "green": { "type": "integer" }, "blue": { "type": "integer" },
                "opacity": { "type": "integer", "description": "From 0 to 255. Solid if left out." }
            }), &["id", "part", "red", "green", "blue"], edits.clone()
        ),
        tool("set_letter_size", "Change letter size", "Makes an element's letters exactly this many pixels tall, at this screen height.", true, json!({ "id": id, "pixels": { "type": "number" } }), &["id", "pixels"], edits.clone()),
        tool("reset_element", "Reset an element", "Puts an element back as it was when the HUD was opened.", true, json!({ "id": id }), &["id"], edits.clone()),
        tool("list_files", "List files", "Lists the HUD's own text files.", false, json!({ "game": { "type": "boolean", "description": "Also list TF2's files that the HUD could replace." } }), &[], reads.clone()),
        tool("read_file", "Read a file", "Reads one of the HUD's text files, or TF2's if the HUD doesn't have it.", false, json!({ "path": { "type": "string" } }), &["path"], reads),
        tool("write_file", "Write a file", "Replaces all the text of one of the HUD's files. The other tools are safer for changing single things.", false, json!({ "path": { "type": "string" }, "text": { "type": "string" } }), &["path", "text"], edits.clone()),
        tool("undo", "Undo", "Takes back the last change.", false, json!({}), &[], edits.clone()),
        tool("redo", "Redo", "Makes the last undone change again.", false, json!({}), &[], edits),
        tool("save_hud", "Save the HUD", "Writes the changes to disk, after backing up the HUD. A new HUD needs a name.", false, json!({ "name": { "type": "string", "description": "Only for a HUD that was started from the default one." } }), &[], writes.clone()),
        tool("use_in_tf2", "Use the HUD in TF2", "Makes TF2 use this HUD, and moves the other HUDs to tf/custom_off. Nothing is deleted. Save first.", false, json!({}), &[], writes),
    ])
}

/// Which screen a tool is about.
#[derive(Deserialize)]
struct On {
    screen: Kind,
    width: Option<i32>,
    height: Option<i32>,
    compact: Option<bool>,
    #[serde(default)]
    moment: Moment,
}

impl On {
    fn request(&self, hud: &Hud) -> Request {
        Request {
            kind: self.screen,
            width: self.width.unwrap_or(1920).clamp(640, 3840),
            height: self.height.unwrap_or(1080).clamp(480, 2160),
            compact: self.compact.unwrap_or_else(|| hud.game().uses_compact()),
            moment: self.moment,
            brief: false,
        }
    }
}

fn read<T: DeserializeOwned>(arguments: &Value) -> Result<T, String> {
    T::deserialize(arguments).map_err(|error| format!("The arguments aren't right: {error}."))
}

fn opened(hud: &mut Option<Hud>) -> Result<&mut Hud, String> {
    hud.as_mut()
        .ok_or_else(|| "No HUD is open. Use open_hud first.".to_owned())
}

/// Does what a tool does. `None` if there's no such tool.
pub(crate) fn call(
    server: &Server,
    name: &str,
    arguments: Value,
    hud: &mut Option<Hud>,
    effect: &mut Effect,
) -> Option<Answer> {
    Some(match name {
        "list_huds" => list_huds(server, hud.as_ref()),
        "open_hud" => read(&arguments).and_then(|Named { name }| {
            let answer = open_hud(server, &name, hud, effect)?;
            effect.opened = true;
            text(answer)
        }),
        "see_screen" => look(&arguments, hud).and_then(|(hud, request, view)| {
            let (width, height) = (request.width as u32, request.height as u32);
            let png = draw::png(hud, &view, width, height).ok_or("It couldn't be drawn.")?;
            Ok(vec![
                json!({ "type": "image", "data": BASE64_STANDARD.encode(png), "mimeType": "image/png" }),
            ])
        }),
        "list_elements" => list_elements(&arguments, hud),
        "get_element" => get_element(&arguments, hud),
        "list_files" => list_files(&arguments, hud),
        "read_file" => read(&arguments).and_then(|Path_ { path }| {
            let words = opened(hud)?.text(&path.to_lowercase());
            text(words.ok_or("There's no such file.")?)
        }),
        "list_fonts" => list_fonts(hud),
        "undo" | "redo" => opened(hud).and_then(|hud| {
            let before = hud.status();
            let (can, after): (_, fn(&mut Hud) -> _) = if name == "undo" {
                (before.can_undo, Hud::undo)
            } else {
                (before.can_redo, Hud::redo)
            };
            if !can {
                return Err(format!("There's nothing to {name}."));
            }
            after(hud);
            effect.changed = true;
            text("Done.")
        }),
        "save_hud" => {
            let saved = save_hud(server, &arguments, hud);
            effect.changed = saved.is_ok();
            saved
        }
        "use_in_tf2" => {
            let used = use_in_tf2(server, hud);
            effect.changed = used.is_ok();
            used
        }
        _ => {
            let change = match to_change(name, &arguments)? {
                Ok(change) => change,
                Err(why) => return Some(Err(why)),
            };
            let made = make(&arguments, &change, hud);
            effect.changed = made.is_ok();
            made
        }
    })
}

#[derive(Deserialize)]
struct Named {
    name: String,
}

#[derive(Deserialize)]
struct Path_ {
    path: String,
}

fn game(server: &Server) -> Result<Game, String> {
    let folder = server.game.clone().or_else(steam::find_game);
    let folder = folder.ok_or("TF2 wasn't found. Open Provisions and choose its folder.")?;
    Game::open(&folder).map_err(|error| error.to_string())
}

fn title(folder: &Path) -> String {
    let name = folder.file_name().unwrap_or_default();
    name.to_string_lossy().into_owned()
}

fn list_huds(server: &Server, open: Option<&Hud>) -> Answer {
    let game = game(server)?;
    let mut lines = Vec::new();
    for folder in steam::installed_huds(game.folder()) {
        lines.push(format!("{} (in use by TF2)", title(&folder)));
    }
    for folder in save::turned_off(game.folder()) {
        lines.push(format!("{} (turned off)", title(&folder)));
    }
    lines.push("default (TF2's own, to start a new HUD from)".to_owned());
    if let Some(hud) = open {
        let unsaved = if hud.status().unsaved {
            ", with changes that aren't saved"
        } else {
            ""
        };
        lines.push(format!("\nOpen now: {}{unsaved}", hud.name()));
    }
    text(lines.join("\n"))
}

fn open_hud(
    server: &Server,
    name: &str,
    hud: &mut Option<Hud>,
    effect: &mut Effect,
) -> Result<String, String> {
    // In the window, the one that was open stays open in its own tab.
    if !server.windowed && hud.as_ref().is_some_and(|hud| hud.status().unsaved) {
        return Err("The HUD that's open has changes that aren't saved. Save or undo them first, or ask the person what to do with them.".to_owned());
    }
    let game = game(server)?;
    let compact = game.uses_compact();
    let new = if name.eq_ignore_ascii_case("default") {
        Hud::default_for(game)
    } else {
        // Only by name, so that nothing outside the game gets opened.
        let folder = steam::installed_huds(game.folder())
            .into_iter()
            .chain(save::turned_off(game.folder()))
            .find(|folder| title(folder).eq_ignore_ascii_case(name))
            .ok_or("There's no HUD with that name. See list_huds.")?;
        Hud::open(game, &folder).map_err(|error| error.to_string())?
    };
    let layout = if compact { "compact" } else { "normal" };
    let answer = format!(
        "Opened {}. This player's TF2 shows the {layout} layout.{}",
        new.name(),
        if server.windowed {
            " The person can see it in Provisions, and your changes as you make them."
        } else {
            ""
        }
    );
    effect.replaced = hud.replace(new);
    Ok(answer)
}

fn look<'a>(
    arguments: &Value,
    hud: &'a mut Option<Hud>,
) -> Result<(&'a Hud, Request, View), String> {
    let hud = opened(hud)?;
    let request = read::<On>(arguments)?.request(hud);
    let view = describe(hud, request).map_err(|error| error.to_string())?;
    Ok((hud, request, view))
}

/// Where an element can be seen. Many groups are as big as the screen, so a
/// group is as big as what shows in it. The window does the same.
fn extent(view: &View, e: &Element) -> [i32; 4] {
    ink(view, e).map_or(e.area, |[left, top, right, bottom]| {
        [left, top, right - left, bottom - top]
    })
}

/// Left, top, right and bottom of what shows, if anything does.
fn ink(view: &View, e: &Element) -> Option<[i32; 4]> {
    let inside = |other: &&Element| other.shown && other.parent.as_deref() == Some(&e.id);
    let parts: Vec<&Element> = view.elements.iter().filter(inside).collect();
    let [x, y, width, height] = e.area;
    let draws = e.by_game
        || e.text.is_some()
        || e.picture.is_some()
        || e.border.is_some()
        || e.fill.is_some();
    let own = (draws || parts.is_empty()) && width > 0 && height > 0 && !is_outside(view, e);
    let own = own.then(|| [x, y, x + width, y + height]);
    let parts = parts.into_iter().filter_map(|part| ink(view, part));
    parts.chain(own).reduce(|a, b| {
        [
            a[0].min(b[0]),
            a[1].min(b[1]),
            a[2].max(b[2]),
            a[3].max(b[3]),
        ]
    })
}

/// Whether the game hides all of it, because it's outside what it's part of.
fn is_outside(view: &View, e: &Element) -> bool {
    let edges = |[x, y, width, height]: [i32; 4]| [x, y, x + width, y + height];
    let [mut left, mut top, mut right, mut bottom] = edges(e.area);
    let mut outer = e.parent.as_deref();
    while let Some(around) = outer.and_then(|id| view.elements.iter().find(|o| o.id == id)) {
        let area = edges(around.area);
        (left, top) = (left.max(area[0]), top.max(area[1]));
        (right, bottom) = (right.min(area[2]), bottom.min(area[3]));
        outer = around.parent.as_deref();
    }
    right <= left || bottom <= top
}

fn list_elements(arguments: &Value, hud: &mut Option<Hud>) -> Answer {
    #[derive(Deserialize)]
    struct More {
        inside: Option<String>,
        #[serde(default)]
        hidden: bool,
    }
    let More { inside, hidden } = read(arguments)?;
    let (_, request, view) = look(arguments, hud)?;
    let mut lines = vec![format!(
        "{} by {}, {} layout",
        request.width,
        request.height,
        if request.compact { "compact" } else { "normal" }
    )];
    let top = |e: &&Element| match &inside {
        Some(id) => e.id == *id,
        None => e.parent.is_none(),
    };
    for element in view.elements.iter().filter(top) {
        add_lines(&view, element, 0, hidden, &mut lines);
    }
    if lines.len() == 1 {
        return Err("There's nothing there. Ids come from list_elements.".to_owned());
    }
    text(lines.join("\n"))
}

fn add_lines(view: &View, e: &Element, depth: usize, hidden: bool, lines: &mut Vec<String>) {
    if !e.shown && !hidden {
        return;
    }
    let mut line = format!(
        "{}{} | {} | {:?}",
        "  ".repeat(depth),
        e.id,
        e.name,
        extent(view, e)
    );
    if let Some(text) = &e.text {
        line += &format!(
            " | says {:?}, {} {}px",
            text.words, text.family, text.pixels
        );
    }
    if let Some(picture) = &e.picture {
        line += &format!(" | image {}", picture.name);
    }
    for (is, note) in [
        (!e.shown, "hidden now"),
        (
            is_outside(view, e),
            "outside its group's box, so TF2 doesn't draw it",
        ),
        (e.locked, "can't be moved"),
        (e.by_game, "filled in by the game"),
        (e.added, "added by this HUD"),
    ] {
        if is {
            line += &format!(" | {note}");
        }
    }
    if !e.shared.is_empty() {
        line += &format!(" | changes together with {}", e.shared.join(", "));
    }
    if let Some(leader) = &e.follows {
        line += &format!(" | pinned to {leader}");
    }
    lines.push(line);
    let inside = |other: &&Element| other.parent.as_deref() == Some(&e.id);
    for part in view.elements.iter().filter(inside) {
        add_lines(view, part, depth + 1, hidden, lines);
    }
}

#[derive(Deserialize)]
struct Id {
    id: String,
}

fn get_element(arguments: &Value, hud: &mut Option<Hud>) -> Answer {
    let Id { id } = read(arguments)?;
    let (_, _, view) = look(arguments, hud)?;
    let e = view.elements.iter().find(|e| e.id == id);
    let e = e.ok_or("There's no such element on this screen.")?;
    let mut lines = vec![
        format!(
            "{} ({}), {}",
            e.name,
            e.raw,
            e.control.as_deref().unwrap_or("no control")
        ),
        format!("at {:?}", extent(&view, e)),
    ];
    for s in &e.settings {
        let owner = match s.source.owner {
            Owner::Hud => "",
            Owner::Game => ", TF2's own",
        };
        lines.push(format!(
            "{} = {:?} ({} line {}{owner})",
            s.key, s.value, s.source.file, s.source.line
        ));
    }
    text(lines.join("\n"))
}

fn list_files(arguments: &Value, hud: &mut Option<Hud>) -> Answer {
    let game = arguments["game"].as_bool().unwrap_or(false);
    let files = opened(hud)?.text_files();
    let lines: Vec<String> = files
        .into_iter()
        .filter(|(_, owner)| game || *owner == Owner::Hud)
        .map(|(path, owner)| match owner {
            Owner::Hud => path,
            Owner::Game => format!("{path} (TF2's own)"),
        })
        .collect();
    if lines.is_empty() {
        return text("This HUD has no files of its own yet.");
    }
    text(lines.join("\n"))
}

fn list_fonts(hud: &mut Option<Hud>) -> Answer {
    let mut lines = vec!["Already in the HUD or TF2:".to_owned()];
    lines.extend(opened(hud)?.fonts().iter().map(|font| font.name.clone()));
    lines.push("\nOn this computer:".to_owned());
    for font in Installed::find().list() {
        let note = if font.restricted {
            " (its licence doesn't allow sharing it)"
        } else {
            ""
        };
        lines.push(format!("{}{note}", font.family));
    }
    text(lines.join("\n"))
}

/// Pictures are read from wherever the person keeps them. Only what turns out
/// to be a picture is ever used.
fn picture(path: &str) -> Result<(String, hud_core::Clip), String> {
    const MOST: u64 = 64 * 1024 * 1024;
    let path = PathBuf::from(path);
    let size = fs::metadata(&path).map_err(|error| format!("The image can't be read: {error}."))?;
    if !size.is_file() || size.len() > MOST {
        return Err("That isn't an image, or it's too big.".to_owned());
    }
    let bytes = fs::read(&path).map_err(|error| format!("The image can't be read: {error}."))?;
    let picture = assets::read_picture(&bytes).map_err(|error| error.to_string())?;
    Ok((title(&path), picture))
}

/// The change that a tool asks for. `None` if there's no such tool.
fn to_change(name: &str, arguments: &Value) -> Option<Result<Change, String>> {
    Some(match name {
        "move_element" => read(arguments).map(
            |Place {
                 id,
                 left,
                 top,
                 new_width,
                 new_height,
             }| {
                // The old area is filled in once the screen is known.
                Change::Place {
                    id,
                    from: [0.0; 4],
                    to: [
                        left,
                        top,
                        new_width.unwrap_or(0.0),
                        new_height.unwrap_or(0.0),
                    ],
                    letters: true,
                }
            },
        ),
        "stick_element" => read(arguments).map(|Stick { id, across, down }| Change::Anchor {
            id,
            across: match across.as_str() {
                "left" => 0,
                "right" => 2,
                _ => 1,
            },
            down: match down.as_str() {
                "top" => 0,
                "bottom" => 2,
                _ => 1,
            },
        }),
        "set_value" => {
            read(arguments).map(|Value_ { id, key, value }| Change::Set { id, key, value })
        }
        "set_letter_size" => {
            read(arguments).map(|Letters { id, pixels }| Change::Letters { id, pixels })
        }
        "set_colour" => read(arguments).map(|c: Paint| Change::Colour {
            id: c.id,
            part: c.part,
            colour: [c.red, c.green, c.blue, c.opacity.unwrap_or(255)],
        }),
        "reset_element" => read(arguments).map(|Id { id }| Change::Reset { id }),
        "set_effect" => read(arguments).map(|e: Fx| {
            let colour = e
                .red
                .zip(e.green)
                .zip(e.blue)
                .map(|((r, g), b)| [r, g, b, e.opacity.unwrap_or(255)]);
            let size = e.size.unwrap_or(4.0);
            let effect = match e.effect.as_str() {
                "glow" => edit::Effect::Glow { colour, size },
                "outline" => edit::Effect::Outline { colour, size },
                _ => edit::Effect::Shadow {
                    colour,
                    distance: size,
                },
            };
            Change::Effect { id: e.id, effect }
        }),
        "rotate_element" => read(arguments).map(|t: Turn| Change::Rotate {
            id: t.id,
            degrees: t.degrees,
        }),
        "stack_element" => read(arguments).map(|Stack { id, front }| Change::Stack { id, front }),
        "remove_element" => read(arguments).map(|Id { id }| Change::Remove { id }),
        "set_image" | "set_picture" => read(arguments).and_then(|With { id, path, when }| {
            // Nothing to show takes a hover or click image away.
            let (name, picture) = if path.is_empty() && when != edit::Moment::Always {
                (String::new(), None)
            } else {
                let (name, picture) = picture(&path)?;
                (name, Some(picture))
            };
            Ok(Change::Picture {
                id,
                name,
                picture,
                when,
            })
        }),
        "add_element" => read(arguments).and_then(|new: New| {
            let area = [new.left, new.top, new.new_width, new.new_height];
            let words = new.text.unwrap_or_default();
            let (name, picture) = match &new.path {
                _ if new.shape.is_some() => (String::new(), None),
                Some(path) if words.is_empty() => {
                    let (name, picture) = picture(path)?;
                    (name, Some(picture))
                }
                _ if !words.is_empty() => (String::new(), None),
                _ => return Err("Give one of path, text or shape.".to_owned()),
            };
            Ok(Change::Add {
                id: new.group,
                area,
                words: if new.shape.is_some() {
                    String::new()
                } else {
                    words
                },
                name,
                picture,
                shape: new.shape,
            })
        }),
        "set_font" => read(arguments).map(
            |Type {
                 id,
                 family,
                 everywhere,
             }| Change::Font {
                id,
                family,
                everywhere,
                file: None,
            },
        ),
        "write_file" => read(arguments).map(|Write { path, text }| Change::File {
            path: path.replace('\\', "/").to_lowercase(),
            text,
        }),
        _ => return None,
    })
}

#[derive(Deserialize)]
struct Place {
    id: String,
    left: f64,
    top: f64,
    new_width: Option<f64>,
    new_height: Option<f64>,
}

#[derive(Deserialize)]
struct Stick {
    id: String,
    across: String,
    down: String,
}

#[derive(Deserialize)]
struct Value_ {
    id: String,
    key: String,
    value: String,
}

#[derive(Deserialize)]
struct Paint {
    id: String,
    part: Painted,
    red: u8,
    green: u8,
    blue: u8,
    opacity: Option<u8>,
}

#[derive(Deserialize)]
struct Letters {
    id: String,
    pixels: f64,
}

#[derive(Deserialize)]
struct Stack {
    id: String,
    front: bool,
}

#[derive(Deserialize)]
struct With {
    id: String,
    path: String,
    #[serde(default)]
    when: edit::Moment,
}

#[derive(Deserialize)]
struct New {
    #[serde(default)]
    group: String,
    left: f64,
    top: f64,
    new_width: f64,
    new_height: f64,
    path: Option<String>,
    #[serde(alias = "words")]
    text: Option<String>,
    shape: Option<ShapeKind>,
}

#[derive(Deserialize)]
struct Fx {
    id: String,
    effect: String,
    red: Option<u8>,
    green: Option<u8>,
    blue: Option<u8>,
    opacity: Option<u8>,
    size: Option<f64>,
}

#[derive(Deserialize)]
struct Turn {
    id: String,
    degrees: f64,
}

#[derive(Deserialize)]
struct Type {
    id: String,
    family: String,
    #[serde(default)]
    everywhere: bool,
}

#[derive(Deserialize)]
struct Write {
    path: String,
    text: String,
}

fn make(arguments: &Value, change: &Change, hud: &mut Option<Hud>) -> Answer {
    let hud = opened(hud)?;
    let mut change = change.clone();
    // Files aren't on any one screen.
    let on = if matches!(change, Change::File { .. }) {
        json!({ "screen": "main-hud" })
    } else {
        arguments.clone()
    };
    let request = read::<On>(&on)?.request(hud);
    let area = |hud: &Hud, id: &str| {
        let view = describe(hud, request).ok()?;
        let element = view.elements.iter().find(|e| e.id == id)?;
        Some(extent(&view, element))
    };
    match &mut change {
        Change::Place { id, from, to, .. } => {
            let old = area(hud, id).ok_or("There's no such element on this screen.")?;
            *from = old.map(f64::from);
            for side in [2, 3] {
                if to[side] <= 0.0 {
                    to[side] = from[side];
                }
            }
        }
        Change::Font { family, file, .. } => {
            let known = hud
                .fonts()
                .iter()
                .find(|f| f.name.eq_ignore_ascii_case(family));
            if let Some(font) = known {
                family.clone_from(&font.name);
            } else {
                let found = Installed::find().file(family);
                let found = found.ok_or("That font isn't on this computer. See list_fonts.")?;
                family.clone_from(&found.family);
                *file = Some(found);
            }
        }
        _ => {}
    }
    hud.change(request, &change, "")
        .map_err(|error| error.to_string())?;
    let now = match &change {
        Change::Place { id, .. } | Change::Anchor { id, .. } | Change::Reset { id } => {
            area(hud, id)
        }
        _ => None,
    };
    text(match now {
        Some(area) => format!("Done. It's at {area:?} now. Not saved yet."),
        None => "Done. Not saved yet.".to_owned(),
    })
}

fn save_hud(server: &Server, arguments: &Value, hud: &mut Option<Hud>) -> Answer {
    let hud = opened(hud)?;
    if hud.folder().is_none() {
        let name = arguments["name"].as_str().unwrap_or_default();
        if name.trim().is_empty() {
            return Err(
                "This is a new HUD, so it needs a name. Ask the person what to call it.".to_owned(),
            );
        }
        hud.create(name).map_err(|error| error.to_string())?;
    }
    match hud.save(&server.backups, &(server.now)(), false) {
        Ok(saved) if saved.files.is_empty() => text("There was nothing to save."),
        Ok(saved) => text(format!("Saved {}: {}.", hud.name(), saved.files.join(", "))),
        // Deciding whose changes to lose is up to the person.
        Err(SaveError::ChangedOutside(files)) => Err(format!(
            "Another program changed {} since this HUD was opened, so nothing was saved. The person can choose what to keep by saving in the Provisions window.",
            files.join(", ")
        )),
        Err(error) => Err(error.to_string()),
    }
}

fn use_in_tf2(server: &Server, hud: &mut Option<Hud>) -> Answer {
    let hud = opened(hud)?;
    if hud.status().unsaved {
        return Err("Save the HUD first.".to_owned());
    }
    let (copied, off) = save::use_in_game(hud, &server.backups, &(server.now)())
        .map_err(|error| error.to_string())?;
    let mut answer = "TF2 will use this HUD.".to_owned();
    if !off.is_empty() {
        answer += &format!(" Turned off: {}.", off.join(", "));
    }
    answer += if copied || !off.is_empty() {
        " If TF2 is open, it has to be restarted."
    } else {
        " If TF2 is open, hud_reloadscheme in its console shows layout changes. Fonts and the menu need a restart."
    };
    text(answer)
}
