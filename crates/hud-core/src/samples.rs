//! Stand-ins for what the game draws only while it's played, so a HUD can be
//! seen as it will look: more slots in the backpack, and kills in the kill
//! feed. They follow the panels they come from and can't be changed alone.

use hud_kv::Document;
use hud_layout::merge::Files;

use crate::scheme::Colour;
use crate::Hud;

/// Where the game keeps the kill icons, and which ones there are.
const ICONS: &str = "scripts/mod_textures.txt";

/// Three kills: who, their team, the weapon, who died, their team, and
/// whether the player was in it.
pub(crate) const KILLS: [(&str, bool, &str, &str, bool, bool); 3] = [
    ("Scout", false, "scattergun", "Soldier", true, false),
    ("Pyro", true, "flamethrower", "Heavy", false, false),
    ("You", false, "tf_projectile_rocket", "Sniper", true, true),
];

/// A kill icon: the picture it's on, as the HUD's files name pictures, and
/// where on it, in the picture's own pixels. `dark` picks the sheet the game
/// uses on a light background, for the player's own kills.
pub(crate) fn kill_icon(hud: &Hud, name: &str, dark: bool) -> Option<(String, [i32; 4])> {
    let doc = Document::parse(hud.read(ICONS)?);
    let root = doc.roots().next()?;
    let data = doc.child(root, "TextureData")?;
    let icon = doc.child(data, name)?;
    let value = |key: &str| {
        doc.child(icon, key)
            .and_then(|id| doc.value(id))
            .map(|v| v.trim().to_owned())
    };
    let number = |key: &str| value(key).and_then(|v| v.parse::<i32>().ok());
    let file = dark
        .then(|| value("dnegfile"))
        .flatten()
        .or_else(|| value("dfile"))
        .or_else(|| value("file"))?;
    let rect = [
        number("x")?,
        number("y")?,
        number("width")?,
        number("height")?,
    ];
    // Picture names start from the vgui folder.
    let file = file.replace('\\', "/").to_ascii_lowercase();
    let name = file
        .strip_prefix("vgui/")
        .map_or_else(|| format!("../{file}"), str::to_owned);
    Some((name, rect))
}

/// About how wide some words are in a font this many pixels tall. The game
/// measures them exactly; this is close enough for a stand-in.
pub(crate) fn width_of(words: &str, pixels: i32) -> i32 {
    (words.chars().count() as f32 * pixels as f32 * 0.55).round() as i32
}

/// The usual colours, for HUDs that leave them out.
pub(crate) const BLUE: Colour = [153, 204, 255, 255];
pub(crate) const RED: Colour = [255, 64, 64, 255];

/// Stock weapons to fill slots with, by the names of their pictures.
pub(crate) const ITEMS: [&str; 12] = [
    "rocketlauncher",
    "scattergun",
    "minigun",
    "shotgun",
    "knife",
    "grenadelauncher",
    "flamethrower",
    "sniperrifle",
    "medigun",
    "wrench",
    "bat",
    "revolver",
];

/// The qualities of the made-up items, by the end of the name of the border
/// the game draws round each, three items at a time.
pub(crate) const QUALITIES: [&str; 6] =
    ["4", "Strange", "Vintage", "Unique", "Haunted", "Collectors"];

/// Some chat: who, whether they're on RED, and what they said.
pub(crate) const CHAT: [(&str, bool, &str); 3] = [
    ("Scout", false, ": gg"),
    ("Medic", true, ": need a dispenser here"),
    ("Soldier", false, ": nice shot"),
];
