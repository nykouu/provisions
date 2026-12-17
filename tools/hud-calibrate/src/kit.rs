//! A small HUD made of coloured boxes, one for each rule worth checking.

use std::collections::BTreeMap;
use std::fmt::Write;

use hud_assets::{Vpk, VpkError};

/// One coloured box.
pub struct Probe {
    pub name: String,
    pub colour: [u8; 3],
    /// Whether it's on the main menu or in the main HUD.
    pub menu: bool,
}

pub struct Kit {
    pub probes: Vec<Probe>,
    /// Path to contents, as they go in the HUD folder.
    pub files: BTreeMap<String, Vec<u8>>,
}

/// (name, settings). Boxes are kept clear of each other, and of the bars the
/// game draws along the top and bottom of the menu.
const MENU: &[(&str, &str)] = &[
    ("plain", "xpos 21 ypos 71 wide 33 tall 9"),
    ("right", "xpos r47 ypos 71 wide 29 tall 9"),
    ("centre", "xpos c-17 ypos 71 wide 31 tall 9"),
    ("centre_self", "xpos cs-0.5 ypos 85 wide 37 tall 9"),
    ("right_self", "xpos rs1.3 ypos 85 wide 31 tall 9"),
    ("share", "xpos p0.23 ypos 85 wide 23 tall 9"),
    ("right_share", "xpos rp0.31 ypos 99 wide 27 tall 9"),
    ("sum_centre", "xpos c-93+s0.7 ypos 99 wide 27 tall 9"),
    ("sum_right", "xpos rs1-43 ypos 99 wide 27 tall 9"),
    ("below_centre", "xpos 21 ypos c-141 wide 27 tall 9"),
    ("from_bottom", "xpos 21 ypos r367 wide 27 tall 9"),
    ("fill", "xpos 71 ypos 113 wide f417 tall 9"),
    ("wide_of_tall", "xpos 21 ypos 129 wide o1.7 tall 13"),
    ("tall_of_wide", "xpos 91 ypos 129 wide 29 tall o0.4"),
    ("share_wide", "xpos 201 ypos 129 wide p0.11 tall p0.02"),
    ("multiple", "xpos 331 ypos 129 wide s0.5 tall s0.7"),
    ("default_size", "xpos 421 ypos 129"),
    // Children of `group`, which is 120 by 40 at 41, 152.
    ("group/in_plain", "xpos 7 ypos 5 wide 20 tall 9"),
    (
        "group/in_right",
        "xpos r31 ypos r15 wide 20 tall 9 proportionalToParent 1",
    ),
    (
        "group/in_centre",
        "xpos cs-0.5 ypos cs-0.5 wide 17 tall 7 proportionalToParent 1",
    ),
    (
        "group/in_share",
        "xpos 37 ypos 5 wide p0.2 tall p0.15 proportionalToParent 1",
    ),
    // Inside `strip`, which starts at 50. Measured from the screen's edge.
    ("strip/in_screen_right", "xpos r93 ypos 3 wide 20 tall 9"),
    (
        "compact",
        "xpos 21 xpos_minmode 71 ypos 355 wide 20 tall 9 wide_minmode 25",
    ),
    (
        "shape",
        "xpos 201 ypos 355 wide 20 tall 9 if_wider { wide 37 }",
    ),
    (
        "platform",
        "xpos 271 [$X360] xpos 281 [!$X360] ypos 355 wide 11 [$WIN32] wide 31 tall 9",
    ),
    ("first_wins", "xpos 341 xpos 361 ypos 355 wide 20 tall 9"),
    ("twice", "xpos 401 ypos 355 wide 20 tall 9"),
    (
        "chain_a",
        "xpos 5 ypos 0 wide 20 tall 9 pin_to_sibling Provisions_plain_anchor pin_to_sibling_corner PIN_TOPRIGHT",
    ),
    (
        "chain_b",
        "xpos 7 ypos 0 wide 23 tall 9 pin_to_sibling Provisions_chain_a pin_to_sibling_corner PIN_TOPRIGHT",
    ),
];

/// 4:3, 16:10 and 16:9.
pub const SCREENS: [(i32, i32); 3] = [(1280, 960), (1280, 800), (1280, 720)];

const CORNERS: [&str; 8] = [
    "TOPLEFT",
    "TOPRIGHT",
    "BOTTOMLEFT",
    "BOTTOMRIGHT",
    "CENTER_TOP",
    "CENTER_RIGHT",
    "CENTER_BOTTOM",
    "CENTER_LEFT",
];

/// Copies of real elements: (file, panel, name, settings).
const GAME: &[(&str, &str, &str, &str)] = &[
    (
        "hudplayerhealth",
        "HudPlayerHealth",
        "health_value",
        "xpos 76 xpos_minmode 61 ypos 52 wide 50 tall 18",
    ),
    (
        "hudplayerhealth",
        "HudPlayerHealth",
        "health_max",
        "xpos 76 xpos_minmode 61 ypos 20 wide 50 tall 11",
    ),
    (
        "hudplayerclass",
        "HudPlayerClass",
        "class_picture",
        "xpos 25 xpos_minmode 15 ypos r88 ypos_minmode r54 wide 45 wide_minmode 35 tall 75 tall_minmode 55",
    ),
    (
        "hudammoweapons",
        "HudWeaponAmmo",
        "ammo_panel",
        "xpos 0 ypos 0 wide 94 tall 45",
    ),
    (
        "hudammoweapons",
        "HudWeaponAmmo",
        "ammo_clip",
        "xpos 4 xpos_minmode 8 ypos 3 wide 41 tall 23 zpos 9000",
    ),
    (
        "hudammoweapons",
        "HudWeaponAmmo",
        "ammo_reserve",
        "xpos 59 xpos_minmode 65 ypos 8 wide 40 tall 27 zpos 9000",
    ),
];

pub fn build(vpk: &Vpk) -> Result<Kit, VpkError> {
    let mut kit = Kit {
        probes: Vec::new(),
        files: BTreeMap::new(),
    };
    // TF2 ignores HUDs that don't say which version they're for.
    kit.files.insert(
        "info.vdf".to_owned(),
        b"\"Provisions calibration\"\n{\n\t\"ui_version\"\t\"3\"\n}\n".to_vec(),
    );

    let mut boxes = String::new();
    let mut group = String::new();
    let mut strip = String::new();
    for &(path, settings) in MENU {
        let (into, name) = match path.split_once('/') {
            Some(("group", name)) => (&mut group, name),
            Some((_, name)) => (&mut strip, name),
            None => (&mut boxes, path),
        };
        kit.probe(into, name, settings, true);
    }
    // Every corner of a sibling, then every corner of the panel itself.
    for (i, corner) in CORNERS.iter().enumerate() {
        let x = 31 + 73 * i;
        anchor(&mut boxes, &format!("their_{corner}"), x, 225);
        anchor(&mut boxes, &format!("our_{corner}"), x, 285);
        // These and the anchors are an odd number of pixels at 16:9 and 16:10,
        // which shows how halves are rounded.
        let shape = "xpos 5 ypos 3 wide 21 tall 9";
        let their = format!(
            "{shape} pin_to_sibling Provisions_their_{corner}_anchor \
             pin_corner_to_sibling PIN_TOPLEFT pin_to_sibling_corner PIN_{corner}"
        );
        kit.probe(&mut boxes, &format!("their_{corner}"), &their, true);
        let our = format!(
            "{shape} pin_to_sibling Provisions_our_{corner}_anchor \
             pin_corner_to_sibling PIN_{corner} pin_to_sibling_corner PIN_BOTTOMRIGHT"
        );
        kit.probe(&mut boxes, &format!("our_{corner}"), &our, true);
    }
    for (i, corner) in CORNERS.iter().skip(4).enumerate() {
        anchor(&mut boxes, &format!("both_{corner}"), 31 + 90 * i, 385);
        let both = format!(
            "xpos 5 ypos 3 wide 21 tall 9 pin_to_sibling Provisions_both_{corner}_anchor \
             pin_corner_to_sibling PIN_{corner} pin_to_sibling_corner PIN_{corner}"
        );
        kit.probe(&mut boxes, &format!("both_{corner}"), &both, true);
    }
    anchor(&mut boxes, "plain", 31, 335);
    let group = kit.probe_with("group", "xpos 41 ypos 152 wide 120 tall 40", &group, true);

    let menu = format!(
        "#base \"provisions_default_mainmenuoverride.res\"\n\
         \"Resource/UI/MainMenuOverride.res\"\n{{\n\
         Provisions_backdrop\n{{\n\
         ControlName EditablePanel\nfieldName Provisions_backdrop\n\
         xpos 0 ypos 0 zpos 9000 wide f0 tall f0 visible 1 enabled 1\n\
         PaintBackgroundType 0 paintbackground 1 bgcolor_override \"0 0 0 255\"\n\
         {boxes}{group}\
         Provisions_strip\n{{\n\
         ControlName EditablePanel\nfieldName Provisions_strip\n\
         xpos 50 ypos 199 wide f0 tall 15 visible 1 paintbackground 0\n{strip}}}\n\
         Provisions_twice\n{{\nxpos 441\n}}\n\
         }}\n}}\n"
    );
    kit.add_file(vpk, "resource/ui/mainmenuoverride.res", menu)?;

    let mut by_file: BTreeMap<&str, (&str, String)> = BTreeMap::new();
    for &(file, panel, name, settings) in GAME {
        let (_, text) = by_file.entry(file).or_insert((panel, String::new()));
        kit.probe(text, name, settings, false);
    }
    for (file, (_, text)) in by_file {
        let path = format!("resource/ui/{file}.res");
        let body = format!(
            "#base \"provisions_default_{file}.res\"\n\"Resource/UI/{file}.res\"\n{{\n{text}}}\n"
        );
        kit.add_file(vpk, &path, body)?;
    }
    kit.files.insert(
        "scripts/hudlayout.res".to_owned(),
        vpk.read("scripts/hudlayout.res")?,
    );

    // One script for each window size. The game ignores `wait` after a change of
    // size, so a person has to take the pictures.
    for (i, (width, height)) in SCREENS.into_iter().enumerate() {
        kit.files.insert(
            format!("cfg/shot{}.cfg", i + 1),
            format!("mat_setvideomode {width} {height} 1\nhideconsole\n").into_bytes(),
        );
    }
    Ok(kit)
}

fn anchor(into: &mut String, name: &str, x: usize, y: usize) {
    write!(
        into,
        "Provisions_{name}_anchor\n{{\nControlName EditablePanel\n\
         fieldName Provisions_{name}_anchor\n\
         xpos {x} ypos {y} wide 33 tall 21 visible 1 paintbackground 0\n}}\n"
    )
    .expect("writing to a string can't fail");
}

impl Kit {
    fn probe(&mut self, into: &mut String, name: &str, settings: &str, menu: bool) {
        into.push_str(&self.probe_with(name, settings, "", menu));
    }

    fn probe_with(&mut self, name: &str, settings: &str, inner: &str, menu: bool) -> String {
        let colour = colour(self.probes.len());
        let [r, g, b] = colour;
        self.probes.push(Probe {
            name: format!("Provisions_{name}"),
            colour,
            menu,
        });
        // First value wins, so a probe can choose its own height in the stack.
        format!(
            "Provisions_{name}\n{{\nControlName EditablePanel\nfieldName Provisions_{name}\n\
             {settings}\nzpos 8000 visible 1 enabled 1\n\
             PaintBackgroundType 0 paintbackground 1 bgcolor_override \"{r} {g} {b} 255\"\n{inner}}}\n"
        )
    }

    /// Adds our version of a file, with the game's own beside it as its base.
    fn add_file(&mut self, vpk: &Vpk, path: &str, text: String) -> Result<(), VpkError> {
        let (folder, name) = path.rsplit_once('/').unwrap_or(("", path));
        let default = format!("{folder}/provisions_default_{name}");
        self.files.insert(default, vpk.read(path)?);
        self.files.insert(path.to_owned(), text.into_bytes());
        Ok(())
    }
}

/// Colours that are easy to tell apart, never black.
pub fn colour(index: usize) -> [u8; 3] {
    const LEVELS: [u8; 4] = [0, 85, 170, 255];
    // Stepping by a number with no common factors spreads neighbours out.
    let n = 1 + (index * 23) % 63;
    [LEVELS[n / 16], LEVELS[n / 4 % 4], LEVELS[n % 4]]
}
