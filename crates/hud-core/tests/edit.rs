//! Edits a made-up HUD and checks both the result and the files.

mod common;

use std::fs;
use std::path::Path;

use common::Folder;
use hud_core::edit::{Change, ChangeError, Effect, Painted, ShapeKind};
use hud_core::save::{self, Backups, SaveError};
use hud_core::view::{describe, Element, Kind, Request, View};
use hud_core::{Clip, Game, Hud, Moment, Owner, Picture};

const FILES: &[(&str, &str)] = &[
    ("tf/gameinfo.txt", ""),
    (
        "tf/scripts/hudlayout.res",
        "r\n{\n\tHudPlayerStatus\n\t{\n\t\t\"wide\"\t\"f0\"\n\t\t\"tall\"\t\"480\"\n\t}\n\
         \tHudWeaponAmmo\n\t{\n\t\t\"xpos\"\t\"r95\" // right\n\t\t\"ypos\"\t\"r55\"\n\
         \t\t\"wide\"\t\"94\"\n\t\t\"tall\"\t\"45\"\n\t}\n}\n",
    ),
    (
        "tf/resource/ui/hudammoweapons.res",
        "r\n{\n\tAmmoInClip\n\t{\n\t\tControlName\tCExLabel\n\t\txpos\t4\n\t\typos\t0\n\
         \t\twide\t55\n\t\ttall\t40\n\t\tfont\tBig\n\t\tlabelText\t%Ammo%\n\t}\n}\n",
    ),
    (
        "tf/resource/clientscheme.res",
        "Scheme\n{\n\tFonts\n\t{\n\t\tBig\n\t\t{\n\t\t\t1\n\t\t\t{\n\t\t\t\tname\tX\n\
         \t\t\t\ttall\t20\n\t\t\t\tweight\t500\n\t\t\t}\n\t\t}\n\t\tSmall\n\t\t{\n\t\t\t1\n\
         \t\t\t{\n\t\t\t\tname\tX\n\t\t\t\ttall\t14\n\t\t\t\tyres\t\"1 99999\"\n\t\t\t}\n\t\t}\n\t}\n}\n",
    ),
    ("tf/custom/Mine/info.vdf", "hud { ui_version 3 }"),
    (
        "tf/custom/Mine/Resource/UI/HudPlayerHealth.res",
        "#base \"shared.res\"\nr\n{\n\tHudPlayerHealth\n\t{\n\t\txpos\t10\n\t\typos\tr100\n\
         \t\twide\t200\n\t\ttall\t90\n\t}\n\tPlayerStatusHealthValue\n\t{\n\
         \t\tControlName\tCExLabel\n\t\txpos\t20\n\t\txpos_minmode\t60\n\t}\n}\n",
    ),
    (
        "tf/custom/Mine/Resource/UI/shared.res",
        "r\n{\n\tPlayerStatusHealthValue\n\t{\n\t\typos\t30\n\t\twide\t50\n\t\ttall\t18\n\
         \t\tfont\tBig\n\t}\n\tOnlyShared\n\t{\n\t\tControlName\tPanel\n\t\txpos\t5\n\
         \t\typos\t5\n\t\twide\t10\n\t\ttall\t10\n\t}\n\tPinned\n\t{\n\t\tControlName\tPanel\n\
         \t\txpos\t5\n\t\twide\t10\n\t\ttall\t10\n\t\tpin_to_sibling\tOnlyShared\n\
         \t\tpin_corner_to_sibling\tPIN_BOTTOMRIGHT\n\t}\n}\n",
    ),
];

const HEALTH: &str = "resource/ui/hudplayerhealth.res";
const SHARED: &str = "resource/ui/shared.res";
const LAYOUT: &str = "scripts/hudlayout.res";

fn request(compact: bool) -> Request {
    Request {
        kind: Kind::MainHud,
        width: 640,
        height: 480,
        compact,
        moment: Moment::default(),
        brief: false,
    }
}

fn look(hud: &Hud, compact: bool) -> View {
    describe(hud, request(compact)).unwrap()
}

fn find<'a>(view: &'a View, raw: &str) -> &'a Element {
    view.elements.iter().find(|e| e.raw == raw).unwrap()
}

fn area(hud: &Hud, raw: &str) -> [i32; 4] {
    find(&look(hud, false), raw).area
}

fn mine(folder: &Folder) -> Hud {
    let game = Game::open(&folder.0).unwrap();
    Hud::open(game, &folder.0.join("tf/custom/Mine")).unwrap()
}

/// Moves something by its name in the files.
fn shift(hud: &mut Hud, raw: &str, right: i32, down: i32, compact: bool) {
    let view = look(hud, compact);
    let element = find(&view, raw);
    let from = element.area.map(f64::from);
    let to = [
        from[0] + f64::from(right),
        from[1] + f64::from(down),
        from[2],
        from[3],
    ];
    let change = Change::Place {
        id: element.id.clone(),
        from,
        to,
        letters: false,
    };
    hud.change(request(compact), &change, "").unwrap();
}

fn scale(hud: &mut Hud, raw: &str, factor: f64) {
    let view = look(hud, false);
    let element = find(&view, raw);
    let from = element.area.map(f64::from);
    let to = [from[0], from[1], from[2] * factor, from[3] * factor];
    let change = Change::Place {
        id: element.id.clone(),
        from,
        to,
        letters: true,
    };
    hud.change(request(false), &change, "").unwrap();
}

fn backups(folder: &Folder) -> Backups {
    Backups::new(folder.0.join("backups"))
}

#[test]
fn moving_changes_one_value_and_nothing_else() {
    let folder = Folder::new("move", FILES);
    let mut hud = mine(&folder);
    let before = hud.text(HEALTH).unwrap();
    shift(&mut hud, "HudPlayerHealth", 7, 0, false);
    assert_eq!(area(&hud, "HudPlayerHealth"), [17, 380, 200, 90]);
    // What's inside comes along.
    assert_eq!(area(&hud, "PlayerStatusHealthValue")[0], 37);
    assert_eq!(
        hud.text(HEALTH).unwrap(),
        before.replacen("xpos\t10", "xpos\t17", 1)
    );
}

#[test]
fn a_file_from_the_game_is_copied_first() {
    let folder = Folder::new("copy", FILES);
    let mut hud = mine(&folder);
    assert_eq!(hud.owner(LAYOUT), Some(Owner::Game));
    shift(&mut hud, "HudWeaponAmmo", -10, 5, false);
    assert_eq!(area(&hud, "HudWeaponAmmo"), [535, 430, 94, 45]);
    assert_eq!(hud.owner(LAYOUT), Some(Owner::Hud));
    let text = hud.text(LAYOUT).unwrap();
    // Still measured from the bottom right, with its comment.
    assert!(text.contains("\"r105\" // right") && text.contains("\"r50\""));
    // The game's own copy is never written to.
    hud.save(&backups(&folder), "now", false).unwrap();
    let game = fs::read_to_string(folder.0.join("tf/scripts/hudlayout.res")).unwrap();
    assert!(game.contains("r95"));
}

#[test]
fn shared_files_are_left_alone() {
    let folder = Folder::new("shared", FILES);
    let mut hud = mine(&folder);
    let shared = hud.text(SHARED).unwrap();
    // One has a block here already, and the other doesn't.
    shift(&mut hud, "PlayerStatusHealthValue", 0, 4, false);
    shift(&mut hud, "OnlyShared", 3, 0, false);
    assert_eq!(hud.text(SHARED).unwrap(), shared);
    assert_eq!(area(&hud, "PlayerStatusHealthValue"), [30, 414, 50, 18]);
    assert_eq!(area(&hud, "OnlyShared"), [18, 385, 10, 10]);
    let view = look(&hud, false);
    let settings = &find(&view, "PlayerStatusHealthValue").settings;
    let ypos = settings.iter().find(|s| s.key == "ypos").unwrap();
    assert_eq!(ypos.source.file, HEALTH);
}

#[test]
fn files_that_only_point_to_others_can_be_changed() {
    let folder = Folder::new("pointer", FILES);
    let ui = folder.0.join("tf/custom/Mine/Resource/UI");
    let real = fs::read_to_string(ui.join("HudPlayerHealth.res")).unwrap();
    fs::write(ui.join("real.res"), &real).unwrap();
    fs::write(ui.join("HudPlayerHealth.res"), "#base \"real.res\"\n").unwrap();
    let mut hud = mine(&folder);
    shift(&mut hud, "HudPlayerHealth", 7, 0, false);
    shift(&mut hud, "PlayerStatusHealthValue", 0, 4, false);
    scale(&mut hud, "HudPlayerHealth", 1.5);
    assert_eq!(area(&hud, "HudPlayerHealth"), [17, 380, 300, 135]);
    assert_eq!(hud.text("resource/ui/real.res").unwrap(), real);
    assert!(hud
        .text(HEALTH)
        .unwrap()
        .starts_with("#base \"real.res\"\n"));
}

#[test]
fn compact_mode_has_its_own_values() {
    let folder = Folder::new("compact", FILES);
    let mut hud = mine(&folder);
    let at = |hud: &Hud, compact| find(&look(hud, compact), "PlayerStatusHealthValue").area;
    let (normal, compact) = (at(&hud, false), at(&hud, true));
    // `xpos` has a compact value already, and `ypos` doesn't.
    shift(&mut hud, "PlayerStatusHealthValue", 5, 6, true);
    assert_eq!(at(&hud, false), normal);
    assert_eq!(at(&hud, true), [compact[0] + 5, compact[1] + 6, 50, 18]);
    shift(&mut hud, "PlayerStatusHealthValue", -2, 0, false);
    assert_eq!(at(&hud, false)[0], normal[0] - 2);
    assert_eq!(at(&hud, true)[0], compact[0] + 5);
}

#[test]
fn pinned_things_move_the_right_way() {
    let folder = Folder::new("pinned", FILES);
    let mut hud = mine(&folder);
    let start = area(&hud, "Pinned");
    shift(&mut hud, "Pinned", 9, 0, false);
    assert_eq!(area(&hud, "Pinned")[0], start[0] + 9);
    // It also follows what it's pinned to.
    shift(&mut hud, "OnlyShared", 20, 0, false);
    assert_eq!(area(&hud, "Pinned")[0], start[0] + 29);
    // Its far corner is the one that's held, but resizing keeps the near one.
    let start = area(&hud, "Pinned");
    scale(&mut hud, "Pinned", 3.0);
    assert_eq!(area(&hud, "Pinned"), [start[0], start[1], 30, 30]);
    let view = look(&hud, false);
    let follows = find(&view, "Pinned").follows.as_ref();
    assert_eq!(follows, Some(&find(&view, "OnlyShared").id));
}

#[test]
fn growing_a_group_grows_what_is_in_it() {
    let folder = Folder::new("grow", FILES);
    let mut hud = mine(&folder);
    scale(&mut hud, "HudPlayerHealth", 1.5);
    assert_eq!(area(&hud, "HudPlayerHealth"), [10, 380, 300, 135]);
    assert_eq!(area(&hud, "PlayerStatusHealthValue"), [40, 425, 75, 27]);
    let text = |hud: &Hud| {
        let view = look(hud, false);
        let settings = &find(&view, "PlayerStatusHealthValue").settings;
        let font = settings.iter().find(|s| s.key == "font").unwrap();
        font.value.clone()
    };
    assert_eq!(text(&hud), "Big_Provisions30");
    let scheme = hud.text("resource/clientscheme.res").unwrap();
    // The original font is still there for everything else that uses it.
    assert!(scheme.contains("tall\t20") && scheme.contains("\"Big_Provisions30\""));
    // Growing again replaces the size instead of piling names up.
    scale(&mut hud, "HudPlayerHealth", 2.0);
    assert_eq!(text(&hud), "Big_Provisions60");
    let scheme = hud.text("resource/clientscheme.res").unwrap();
    assert!(!scheme.contains("Provisions30"));
    // Going back brings it back, for as long as it's used.
    hud.undo();
    let scheme = hud.text("resource/clientscheme.res").unwrap();
    assert!(scheme.contains("Provisions30") && !scheme.contains("Provisions60"));
}

#[test]
fn letters_change_by_themselves() {
    let folder = Folder::new("letters", FILES);
    let mut hud = mine(&folder);
    let id = find(&look(&hud, false), "AmmoInClip").id.clone();
    let before = area(&hud, "AmmoInClip");
    let change = Change::Letters {
        id: id.clone(),
        pixels: 44.0,
    };
    hud.change(request(false), &change, "").unwrap();
    let view = look(&hud, false);
    let clip = find(&view, "AmmoInClip");
    assert_eq!(clip.text.as_ref().unwrap().pixels, 44);
    assert_eq!(clip.area, before);
    // A font that's only for certain screens becomes one for every screen.
    let set = Change::Set {
        id: id.clone(),
        key: "font".to_owned(),
        value: "Small".to_owned(),
    };
    hud.change(request(false), &set, "").unwrap();
    let change = Change::Letters { id, pixels: 28.0 };
    hud.change(request(false), &change, "").unwrap();
    let view = look(&hud, false);
    assert_eq!(find(&view, "AmmoInClip").text.as_ref().unwrap().pixels, 28);
}

#[test]
fn letters_can_be_any_number_of_pixels() {
    let folder = Folder::new("exact", FILES);
    let mut hud = mine(&folder);
    let id = id_of(&hud, "AmmoInClip");
    let tall = |hud: &Hud, height: i32| {
        let on = Request {
            width: height * 16 / 9,
            height,
            ..request(false)
        };
        let view = describe(hud, on).unwrap();
        let pixels = find(&view, "AmmoInClip").text.as_ref().unwrap().pixels;
        pixels
    };
    let on = Request {
        width: 1920,
        height: 1080,
        ..request(false)
    };
    for pixels in 30..60 {
        let id = id.clone();
        let change = Change::Letters {
            id,
            pixels: f64::from(pixels),
        };
        hud.change(on, &change, "").unwrap();
        assert_eq!(tall(&hud, 1080), pixels);
    }
    // 59 pixels of 1080 are 79 of 1440, and somewhere near that elsewhere.
    assert_eq!(tall(&hud, 1440), 79);
    assert!((tall(&hud, 1111) - 61).abs() <= 1);
    // Only the font that's in use stays.
    let scheme = hud.text("resource/clientscheme.res").unwrap();
    assert_eq!(scheme.matches("_Provisions").count(), 1, "{scheme}");
    // Scaling it later starts from the same font.
    let change = Change::Letters { id, pixels: 45.0 };
    hud.change(on, &change, "").unwrap();
    let text = hud.text("resource/clientscheme.res").unwrap();
    assert!(
        text.contains("Big_Provisions20") && !text.contains("px1080"),
        "{text}"
    );
}

#[test]
fn colours_change_and_go_back() {
    let folder = Folder::new("colour", FILES);
    let mut hud = mine(&folder);
    let before = hud.text(HEALTH).unwrap();
    let id = id_of(&hud, "PlayerStatusHealthValue");
    do_it(
        &mut hud,
        Change::Set {
            id: id.clone(),
            key: "labelText".into(),
            value: "Hi".into(),
        },
    );
    for (part, colour) in [
        (Painted::Letters, [10, 20, 30, 255]),
        (Painted::Background, [1, 2, 3, 128]),
    ] {
        let id = id.clone();
        do_it(&mut hud, Change::Colour { id, part, colour });
    }
    let view = look(&hud, false);
    let words = find(&view, "PlayerStatusHealthValue");
    assert_eq!(words.text.as_ref().unwrap().colour, [10, 20, 30, 255]);
    assert_eq!(words.fill, Some([1, 2, 3, 128]));
    let text = hud.text(HEALTH).unwrap();
    assert!(text.contains("\"fgcolor\"\t\"10 20 30 255\""), "{text}");
    do_it(&mut hud, Change::Reset { id });
    assert_eq!(hud.text(HEALTH).unwrap(), before);
}

#[test]
fn anchoring_does_not_move_anything() {
    let folder = Folder::new("anchor", FILES);
    let mut hud = mine(&folder);
    let before = area(&hud, "HudWeaponAmmo");
    let id = find(&look(&hud, false), "HudWeaponAmmo").id.clone();
    let change = Change::Anchor {
        id,
        across: 1,
        down: 0,
    };
    hud.change(request(false), &change, "").unwrap();
    assert_eq!(area(&hud, "HudWeaponAmmo"), before);
    let text = hud.text(LAYOUT).unwrap();
    assert!(text.contains("\"c225\"") && text.contains("\"425\""));
}

#[test]
fn a_sheet_over_the_screen_anchors_what_is_on_it() {
    let folder = Folder::new("sheet", FILES);
    let mut hud = mine(&folder);
    let id = find(&look(&hud, false), "HudPlayerHealth").id.clone();
    let set = |hud: &mut Hud, key: &str, value: &str| {
        let change = Change::Set {
            id: id.clone(),
            key: key.to_owned(),
            value: value.to_owned(),
        };
        hud.change(request(false), &change, "").unwrap();
    };
    for (key, value) in [
        ("xpos", "0"),
        ("ypos", "0"),
        ("wide", "f0"),
        ("tall", "480"),
    ] {
        set(&mut hud, key, value);
    }
    let before = area(&hud, "PlayerStatusHealthValue");
    let change = Change::Anchor {
        id: id.clone(),
        across: 0,
        down: 2,
    };
    hud.change(request(false), &change, "").unwrap();
    assert_eq!(area(&hud, "PlayerStatusHealthValue"), before);
    let text = hud.text(HEALTH).unwrap();
    assert!(text.contains("\"r450\"") && text.contains("xpos\t0"));
}

#[test]
fn undo_redo_and_reset_are_exact() {
    let folder = Folder::new("undo", FILES);
    let mut hud = mine(&folder);
    let files = [HEALTH, SHARED, LAYOUT, "resource/clientscheme.res"];
    let all = |hud: &Hud| files.map(|file| hud.text(file).unwrap());
    let start = all(&hud);
    let places = look(&hud, false)
        .elements
        .iter()
        .map(|e| e.area)
        .collect::<Vec<_>>();
    shift(&mut hud, "HudPlayerHealth", 33, -20, false);
    scale(&mut hud, "HudPlayerHealth", 1.3);
    shift(&mut hud, "HudWeaponAmmo", 5, 5, false);
    let end = all(&hud);
    for _ in 0..3 {
        hud.undo();
    }
    assert_eq!(all(&hud), start);
    assert_eq!(hud.owner(LAYOUT), Some(Owner::Game));
    let status = hud.status();
    assert!(!status.unsaved && !status.can_undo && status.can_redo);
    for _ in 0..3 {
        hud.redo();
    }
    assert_eq!(all(&hud), end);
    for raw in ["HudPlayerHealth", "HudWeaponAmmo"] {
        let id = find(&look(&hud, false), raw).id.clone();
        hud.change(request(false), &Change::Reset { id }, "")
            .unwrap();
    }
    let now = look(&hud, false)
        .elements
        .iter()
        .map(|e| e.area)
        .collect::<Vec<_>>();
    assert_eq!(now, places);
}

#[test]
fn refused_changes_change_nothing() {
    let folder = Folder::new("refused", FILES);
    let mut hud = mine(&folder);
    let id = find(&look(&hud, false), "HudWeaponAmmo").id.clone();
    let quote = Change::Set {
        id,
        key: "xpos".to_owned(),
        value: "1\" }".to_owned(),
    };
    let result = hud.change(request(false), &quote, "");
    assert!(matches!(result, Err(ChangeError::File(..))));
    let gone = Change::Reset {
        id: "nothing".to_owned(),
    };
    assert!(matches!(
        hud.change(request(false), &gone, ""),
        Err(ChangeError::Gone)
    ));
    assert!(!hud.status().unsaved && !hud.status().can_undo);
}

#[test]
fn the_first_save_makes_a_backup() {
    let folder = Folder::new("save", FILES);
    let mut hud = mine(&folder);
    let on_disk = folder
        .0
        .join("tf/custom/Mine/Resource/UI/HudPlayerHealth.res");
    let original = fs::read(&on_disk).unwrap();
    shift(&mut hud, "HudPlayerHealth", 7, 0, false);
    shift(&mut hud, "HudWeaponAmmo", 7, 0, false);
    assert_eq!(fs::read(&on_disk).unwrap(), original);

    let saved = hud
        .save(&backups(&folder), "2026-12-17 03.30", false)
        .unwrap();
    assert_eq!(saved.files, [HEALTH, LAYOUT]);
    let backup = saved.backup.unwrap();
    assert_eq!(backup, folder.0.join("backups/Mine/2026-12-17 03.30"));
    let kept = fs::read(backup.join("Resource/UI/HudPlayerHealth.res")).unwrap();
    assert_eq!(kept, original);
    assert!(fs::read_to_string(&on_disk).unwrap().contains("xpos\t17"));
    assert!(!hud.status().unsaved);

    // A fresh look at the folder agrees, and nothing is left lying around.
    let again = mine(&folder);
    assert_eq!(
        area(&again, "HudPlayerHealth"),
        area(&hud, "HudPlayerHealth")
    );
    let names = fs::read_dir(on_disk.parent().unwrap()).unwrap();
    assert_eq!(names.count(), 2);

    // Undoing past a save and saving again takes the added file away.
    hud.undo();
    let saved = hud.save(&backups(&folder), "later", false).unwrap();
    assert!(saved.backup.is_none());
    assert!(!folder
        .0
        .join("tf/custom/Mine/scripts/hudlayout.res")
        .exists());
}

#[test]
fn changes_by_another_program_are_noticed() {
    let folder = Folder::new("outside-edit", FILES);
    let mut hud = mine(&folder);
    let file = folder
        .0
        .join("tf/custom/Mine/Resource/UI/HudPlayerHealth.res");
    shift(&mut hud, "HudPlayerHealth", 7, 0, false);
    fs::write(&file, "r { }").unwrap();
    let result = hud.save(&backups(&folder), "now", false);
    assert!(matches!(result, Err(SaveError::ChangedOutside(files)) if files == [HEALTH]));
    assert_eq!(fs::read_to_string(&file).unwrap(), "r { }");
    let saved = hud.save(&backups(&folder), "now", true).unwrap();
    let kept = saved
        .backup
        .unwrap()
        .join("Resource/UI/HudPlayerHealth.res");
    assert_eq!(fs::read_to_string(kept).unwrap(), "r { }");
    assert!(fs::read_to_string(&file).unwrap().contains("xpos\t17"));
}

#[test]
fn a_new_hud_gets_a_name_and_a_folder() {
    let folder = Folder::new("create", FILES);
    let mut hud = Hud::default_for(Game::open(&folder.0).unwrap());
    shift(&mut hud, "HudWeaponAmmo", 7, 0, false);
    let save = |hud: &mut Hud| hud.save(&backups(&folder), "now", false);
    assert!(matches!(save(&mut hud), Err(SaveError::NeedsName)));
    for bad in ["", "  ", "../up", "a/b", "mine", "MINE"] {
        assert!(
            matches!(hud.create(bad), Err(SaveError::BadName(_))),
            "{bad}"
        );
    }
    hud.create("My First HUD").unwrap();
    save(&mut hud).unwrap();
    let home = folder.0.join("tf/custom/my first hud");
    assert!(home.join("scripts/hudlayout.res").is_file());
    let info = fs::read_to_string(home.join("info.vdf")).unwrap();
    assert!(info.contains("\"ui_version\"\t\"3\""));
    assert!(hud.is_installed());
    let again = Hud::open(Game::open(&folder.0).unwrap(), &home).unwrap();
    assert_eq!(area(&again, "HudWeaponAmmo"), area(&hud, "HudWeaponAmmo"));
}

#[test]
fn only_one_hud_at_a_time() {
    let folder = Folder::new("rivals", FILES);
    let game = Game::open(&folder.0).unwrap();
    let mine = folder.0.join("tf/custom/Mine");
    let other = folder.0.join("tf/custom/Other");
    fs::create_dir_all(other.join("resource/ui")).unwrap();
    assert_eq!(save::rivals(&game, &mine), std::slice::from_ref(&other));
    let off = save::turn_off(&game, &other).unwrap();
    assert!(!other.exists() && save::rivals(&game, &mine).is_empty());
    assert_eq!(save::turned_off(game.folder()), std::slice::from_ref(&off));
    // Using it again moves it back, and it can still be saved.
    fs::write(off.join("resource/ui/hudplayerhealth.res"), FILES[5].1).unwrap();
    let mut back = Hud::open(Game::open(&folder.0).unwrap(), &off).unwrap();
    assert_eq!(back.install(&backups(&folder), "now").unwrap(), other);
    assert!(back.is_installed() && !off.exists());
    shift(&mut back, "HudPlayerHealth", 7, 0, false);
    back.save(&backups(&folder), "now", false).unwrap();
    let text = fs::read_to_string(other.join("resource/ui/hudplayerhealth.res")).unwrap();
    assert!(text.contains("xpos\t17"));
    // Only folders in the right place can be moved.
    assert!(save::turn_off(&game, &folder.0).is_err());
    assert!(save::turn_off(&game, Path::new("/")).is_err());
}

#[test]
fn a_hud_from_elsewhere_is_copied_in() {
    let folder = Folder::new("install", FILES);
    let elsewhere = folder.0.join("downloads/Theirs");
    fs::create_dir_all(elsewhere.join("Resource/UI")).unwrap();
    fs::write(elsewhere.join("Resource/UI/A.res"), "new").unwrap();
    let mut hud = Hud::open(Game::open(&folder.0).unwrap(), &elsewhere).unwrap();
    assert!(!hud.is_installed());
    let first = hud.install(&backups(&folder), "now").unwrap();
    assert_eq!(first, folder.0.join("tf/custom/theirs"));
    assert!(first.join("resource/ui/a.res").is_file());
    // A second time, the one that was there is kept.
    fs::write(first.join("extra.txt"), "x").unwrap();
    hud.install(&backups(&folder), "now").unwrap();
    assert!(!first.join("extra.txt").exists());
    assert!(folder.0.join("backups/theirs/now/extra.txt").is_file());
}

fn red() -> Picture {
    Picture {
        width: 10,
        height: 10,
        pixels: vec![[255, 0, 0, 255]; 100],
    }
}

fn id_of(hud: &Hud, raw: &str) -> String {
    find(&look(hud, false), raw).id.clone()
}

fn do_it(hud: &mut Hud, change: Change) {
    hud.change(request(false), &change, "").unwrap();
}

#[test]
fn pictures_can_be_added_and_taken_out() {
    let folder = Folder::new("picture", FILES);
    let mut hud = mine(&folder);
    let before = hud.text(HEALTH).unwrap();
    let id = id_of(&hud, "PlayerStatusHealthValue");
    do_it(
        &mut hud,
        Change::Add {
            id,
            area: [40.0, 400.0, 60.0, 30.0],
            words: String::new(),
            name: "My Logo.png".into(),
            picture: Some(red().into()),
            shape: None,
        },
    );
    let view = look(&hud, false);
    let added = find(&view, "MyImage1");
    assert_eq!(added.area, [40, 400, 60, 30]);
    assert!(added.added && added.shown);
    let name = added.picture.as_ref().unwrap().name.clone();
    assert_eq!(name, "replay/thumbnails/my_logo");
    let picture = hud.picture(&name).unwrap();
    assert_eq!((picture.width, picture.height), (32, 16));
    assert_eq!(picture.pixels[0], [0; 4]);
    assert_eq!(picture.pixels[8 * 32 + 16], [255, 0, 0, 255]);

    let other = id_of(&hud, "AmmoInClip");
    let refused = hud.change(request(false), &Change::Remove { id: other }, "");
    assert!(matches!(refused, Err(ChangeError::NotAdded)));
    do_it(
        &mut hud,
        Change::Remove {
            id: added.id.clone(),
        },
    );
    assert_eq!(hud.text(HEALTH).unwrap(), before);
    // One step each.
    hud.undo();
    hud.undo();
    assert!(hud.picture(&name).is_none());
    assert!(!hud.status().unsaved);
}

#[test]
fn words_can_be_added() {
    let folder = Folder::new("words", FILES);
    let mut hud = mine(&folder);
    let id = id_of(&hud, "HudPlayerHealth");
    let change = Change::Add {
        id,
        area: [40.0, 400.0, 60.0, 30.0],
        words: "Hello".into(),
        name: String::new(),
        picture: None,
        shape: None,
    };
    do_it(&mut hud, change);
    let view = look(&hud, false);
    let added = find(&view, "MyText1");
    assert!(hud.text(HEALTH).unwrap().contains("\"Hello\""));
    assert_eq!(added.area, [40, 400, 60, 30]);
}

/// The same files, and some for things that stand on their own.
const OPEN: &[(&str, &str)] = &[
    (
        "tf/scripts/hudlayout.res",
        "r\n{\n\tHudMatchStatus\n\t{\n\t\twide\tf0\n\t\ttall\tf0\n\t}\n\
         \tHudPlayerStatus\n\t{\n\t\twide\tf0\n\t\ttall\t480\n\t}\n}\n",
    ),
    (
        "tf/resource/ui/hudmatchstatus.res",
        "r\n{\n\tRoundSign\n\t{\n\t\tControlName\tPanel\n\t\tzpos\t3\n\t\twide\t50\n\t}\n}\n",
    ),
    (
        "tf/resource/ui/teammenu.res",
        "r\n{\n\tMenuBG\n\t{\n\t\tControlName\tCModelPanel\n\t\txpos\t0\n\t\typos\t0\n\
         \t\twide\tf0\n\t\ttall\tf0\n\t\tvisible\t1\n\t\tmodel\n\t\t{\n\
         \t\t\tmodelname\tmodels/a.mdl\n\t\t}\n\t}\n}\n",
    ),
];

fn moving() -> Clip {
    let blue = Picture {
        pixels: vec![[0, 0, 255, 255]; 100],
        ..red()
    };
    Clip {
        frames: vec![red(), blue],
        rate: 12.5,
    }
}

#[test]
fn things_can_stand_on_their_own() {
    let files: Vec<_> = FILES[..1]
        .iter()
        .chain(&FILES[2..])
        .chain(OPEN)
        .copied()
        .collect();
    let folder = Folder::new("free", &files);
    let mut hud = mine(&folder);
    for (words, area) in [
        ("Hello", [540.0, 20.0, 60.0, 30.0]),
        ("", [300.0, 200.0, 30.0, 30.0]),
    ] {
        let change = Change::Add {
            id: String::new(),
            area,
            words: words.into(),
            name: "ball.gif".into(),
            picture: Some(moving()),
            shape: None,
        };
        do_it(&mut hud, change);
    }
    let view = look(&hud, false);
    let added = find(&view, "MyText1");
    assert_eq!((added.area, &added.parent), ([540, 20, 60, 30], &None));
    assert!(view.main.contains(&added.id));
    let text = hud.text("resource/ui/hudmatchstatus.res").unwrap();
    assert!(
        text.contains("\"r100\"") && text.contains("\"c-20\""),
        "{text}"
    );

    // It moves, and the picture in it stays where it was.
    shift(&mut hud, "MyText1", -10, 5, false);
    assert_eq!(area(&hud, "MyText1"), [530, 25, 60, 30]);
    assert_eq!(area(&hud, "MyImage1"), [300, 200, 30, 30]);

    let view = look(&hud, false);
    let picture = find(&view, "MyImage1");
    let clip = hud.clip(&picture.picture.as_ref().unwrap().name).unwrap();
    assert_eq!((clip.frames.len(), clip.rate), (2, 12.5));
    assert!(clip.frames[1].pixels[0][2] > 240);

    // The picture was added last, so it starts in front.
    let place = |hud: &Hud, raw: &str| look(hud, false).elements.iter().position(|e| e.raw == raw);
    assert!(place(&hud, "MyImage1") > place(&hud, "MyText1"));
    let id = picture.id.clone();
    do_it(&mut hud, Change::Stack { id, front: false });
    assert!(place(&hud, "MyImage1") < place(&hud, "MyText1"));
    let id = id_of(&hud, "MyImage1");
    do_it(&mut hud, Change::Stack { id, front: true });
    assert!(place(&hud, "MyImage1") > place(&hud, "MyText1"));
}

#[test]
fn images_can_be_turned() {
    let mut files: Vec<_> = FILES[..1]
        .iter()
        .chain(&FILES[2..])
        .chain(OPEN)
        .copied()
        .collect();
    files.push((
        "tf/custom/Mine/resource/ui/hudmatchstatus.res",
        "r\n{\n\tLogo\n\t{\n\t\tControlName\tImagePanel\n\t\txpos\t100\n\t\typos\t100\n\
         \t\twide\t40\n\t\ttall\t20\n\t\timage\tsomething\n\t}\n}\n",
    ));
    let folder = Folder::new("turn", &files);
    let mut hud = mine(&folder);

    // The game turns its own pictures by quarters, and the place turns too.
    let logo = id_of(&hud, "Logo");
    let before = area(&hud, "Logo");
    let turn = |hud: &mut Hud, id: &str, degrees: f64| {
        let id = id.to_owned();
        do_it(hud, Change::Rotate { id, degrees });
    };
    turn(&mut hud, &logo, 85.0);
    let after = area(&hud, "Logo");
    assert_eq!((after[2], after[3]), (before[3], before[2]));
    let centre = |a: [i32; 4]| [a[0] * 2 + a[2], a[1] * 2 + a[3]];
    assert!(centre(after)
        .iter()
        .zip(centre(before))
        .all(|(a, b)| (a - b).abs() <= 4));
    let view = look(&hud, false);
    assert_eq!(find(&view, "Logo").picture.as_ref().unwrap().turns, 1);
    turn(&mut hud, &logo, 180.0);
    assert_eq!(
        (area(&hud, "Logo")[2], area(&hud, "Logo")[3]),
        (before[2], before[3])
    );
    let text = hud.text("resource/ui/hudmatchstatus.res").unwrap();
    assert!(text.contains("\"rotation\"\t\"3\""), "{text}");

    // An image of its own can be turned to any angle.
    let change = Change::Add {
        id: String::new(),
        area: [300.0, 200.0, 200.0, 100.0],
        words: String::new(),
        name: "flag.png".into(),
        picture: Some(red().into()),
        shape: None,
    };
    do_it(&mut hud, change);
    let id = id_of(&hud, "MyImage1");
    let first = area(&hud, "MyImage1");
    turn(&mut hud, &id, 30.0);
    let view = look(&hud, false);
    let image = find(&view, "MyImage1");
    let shown = image.picture.as_ref().unwrap();
    assert_eq!((shown.degrees, shown.name.contains("flag_s")), (30.0, true));
    // 200 by 100 turned a twelfth of the way round needs about 223 by 187.
    let [_, _, w, h] = image.area;
    assert!((w - 223).abs() <= 4 && (h - 187).abs() <= 4, "{w} by {h}");
    let turned = hud.picture(&shown.name).unwrap();
    assert_eq!(turned.pixels[0][3], 0, "the corners are clear");
    // Turning it again starts from the original, and upright is the original.
    turn(&mut hud, &id, 45.0);
    turn(&mut hud, &id, 0.0);
    let view = look(&hud, false);
    let image = find(&view, "MyImage1");
    assert!(!image.picture.as_ref().unwrap().name.contains("_s"));
    assert!(
        image
            .area
            .iter()
            .zip(first)
            .all(|(a, b)| (a - b).abs() <= 3),
        "{:?}",
        image.area
    );
}

#[test]
fn shapes_and_effects() {
    let files: Vec<_> = FILES[..1]
        .iter()
        .chain(&FILES[2..])
        .chain(OPEN)
        .copied()
        .collect();
    let folder = Folder::new("effects", &files);
    let mut hud = mine(&folder);
    let add = |hud: &mut Hud, shape: Option<ShapeKind>, words: &str, area: [f64; 4]| {
        let change = Change::Add {
            id: String::new(),
            area,
            words: words.into(),
            name: "x.png".into(),
            picture: Some(red().into()),
            shape,
        };
        do_it(hud, change);
    };
    add(
        &mut hud,
        Some(ShapeKind::Rounded),
        "",
        [100.0, 100.0, 80.0, 40.0],
    );
    add(
        &mut hud,
        Some(ShapeKind::Star),
        "",
        [300.0, 100.0, 50.0, 50.0],
    );
    add(&mut hud, None, "Hello", [100.0, 300.0, 120.0, 30.0]);
    let view = look(&hud, false);
    let rounded = find(&view, "MyShape1");
    assert_eq!(rounded.fill, Some([236, 227, 203, 255]));
    assert!(rounded.rounding.iter().all(|&r| r > 0));
    let star = find(&view, "MyImage1");
    assert!(star.picture.as_ref().unwrap().name.contains("shape_star"));
    let drawn = hud.picture(&star.picture.as_ref().unwrap().name).unwrap();
    // The middle is filled and the corners aren't.
    let middle = drawn.pixels[drawn.height / 2 * drawn.width + drawn.width / 2];
    assert_eq!((middle[3], drawn.pixels[0][3]), (255, 0));

    // A shadow is a copy behind, and it follows its original around.
    let effect = |hud: &mut Hud, raw: &str, effect: Effect| {
        let id = id_of(hud, raw);
        do_it(hud, Change::Effect { id, effect });
    };
    // A font that these files have.
    let id = id_of(&hud, "MyText1");
    let (key, value) = ("font".into(), "Big".into());
    do_it(&mut hud, Change::Set { id, key, value });
    let shadow = |colour| Effect::Shadow {
        colour,
        distance: 9.0,
    };
    effect(&mut hud, "MyText1", shadow(Some([0, 0, 0, 200])));
    let view = look(&hud, false);
    let words = find(&view, "MyText1");
    let copy = find(&view, "MyText1_Shadow");
    assert_eq!(copy.effect_of.as_deref(), Some(words.id.as_str()));
    assert_eq!(copy.text.as_ref().unwrap().colour, [0, 0, 0, 200]);
    let (colour, distance) = words.extras.shadow.unwrap();
    assert_eq!(colour, [0, 0, 0, 200]);
    assert!((distance - 9.0).abs() <= 2.0);
    assert_eq!([copy.area[2], copy.area[3]], [words.area[2], words.area[3]]);
    let gap = |hud: &Hud| {
        let [a, b] = [area(hud, "MyText1"), area(hud, "MyText1_Shadow")];
        [b[0] - a[0], b[1] - a[1], b[2] - a[2], b[3] - a[3]]
    };
    let before = gap(&hud);
    assert!(before[0] > 0 && before[0] == before[1]);
    shift(&mut hud, "MyText1", 40, -20, false);
    scale(&mut hud, "MyText1", 1.5);
    assert_eq!(gap(&hud)[2..], [0, 0], "the copy keeps the same size");
    assert!(
        (gap(&hud)[0] - before[0]).abs() <= 4,
        "and stays as far away"
    );

    // Glowing words are a blurred copy, and outlined words use the font.
    effect(
        &mut hud,
        "MyText1",
        Effect::Glow {
            colour: Some([255, 200, 0, 255]),
            size: 6.0,
        },
    );
    effect(
        &mut hud,
        "MyText1",
        Effect::Outline {
            colour: Some([0, 0, 0, 255]),
            size: 1.0,
        },
    );
    let view = look(&hud, false);
    let glow = find(&view, "MyText1_Glow").text.as_ref().unwrap();
    assert_eq!((glow.effects.blur, glow.effects.additive), (6, true));
    let words = find(&view, "MyText1");
    assert!(words.text.as_ref().unwrap().effects.outline);
    assert_eq!(words.extras.glow.map(|g| g.1), Some(6.0));

    // Images of the HUD's own get them drawn in.
    effect(
        &mut hud,
        "MyImage1",
        Effect::Outline {
            colour: Some([255, 0, 0, 255]),
            size: 4.0,
        },
    );
    effect(
        &mut hud,
        "MyImage1",
        Effect::Glow {
            colour: Some([0, 0, 255, 255]),
            size: 6.0,
        },
    );
    let view = look(&hud, false);
    let star = find(&view, "MyImage1");
    let (_, outline) = star.extras.outline.unwrap();
    assert!((outline - 4.0).abs() < 0.6, "{outline}");
    assert!(
        star.area[2] > 50 && star.area[3] > 50,
        "there's room for them"
    );

    // Taking them away leaves things as they were.
    effect(&mut hud, "MyText1", shadow(None));
    effect(
        &mut hud,
        "MyImage1",
        Effect::Outline {
            colour: None,
            size: 0.0,
        },
    );
    effect(
        &mut hud,
        "MyImage1",
        Effect::Glow {
            colour: None,
            size: 0.0,
        },
    );
    let view = look(&hud, false);
    assert!(view.elements.iter().all(|e| e.raw != "MyText1_Shadow"));
    let star = find(&view, "MyImage1");
    assert!(star.picture.as_ref().unwrap().name.ends_with("shape_star"));
    assert!((star.area[2] - 50).abs() <= 3, "{:?}", star.area);
    // And taking something out takes its copies too.
    let id = id_of(&hud, "MyText1");
    do_it(&mut hud, Change::Remove { id });
    assert!(look(&hud, false)
        .elements
        .iter()
        .all(|e| !e.raw.starts_with("MyText1")));
}

#[test]
fn a_picture_can_take_over_from_a_model() {
    let files: Vec<_> = FILES[..1]
        .iter()
        .chain(&FILES[2..])
        .chain(OPEN)
        .copied()
        .collect();
    let folder = Folder::new("backdrop", &files);
    let mut hud = mine(&folder);
    let on = Request {
        kind: Kind::TeamSelect,
        ..request(true)
    };
    let shows = |hud: &Hud, raw: &str| {
        let view = describe(hud, on).unwrap();
        let found = view.elements.iter().find(|e| e.raw == raw);
        let hidden = |e: &Element| {
            e.settings
                .iter()
                .any(|s| s.key == "visible" && s.value == "0")
        };
        found.map(|e| (e.area, !hidden(e)))
    };
    let whole = [0, 0, 640, 480];
    assert_eq!(shows(&hud, "MenuBG"), Some((whole, true)));
    let change = Change::Picture {
        id: "team/menubg".into(),
        name: "x.png".into(),
        picture: Some(red().into()),
        when: Default::default(),
    };
    hud.change(on, &change, "").unwrap();
    assert_eq!(shows(&hud, "MenuBG"), Some((whole, false)));
    assert_eq!(shows(&hud, "MyImage1"), Some((whole, true)));
    // Taking it out brings the model back.
    let id = "team/myimage1".into();
    hud.change(on, &Change::Remove { id }, "").unwrap();
    assert_eq!(shows(&hud, "MenuBG"), Some((whole, true)));
    assert_eq!(shows(&hud, "MyImage1"), None);
}

#[test]
fn files_can_be_typed_in() {
    let folder = Folder::new("typed", FILES);
    let mut hud = mine(&folder);
    let type_in = |hud: &mut Hud, path: &str, text: String| {
        let path = path.to_owned();
        hud.change(request(false), &Change::File { path, text }, "")
    };
    let text = hud.text(HEALTH).unwrap();
    type_in(&mut hud, HEALTH, format!("{text}\n// hi")).unwrap();
    assert!(hud.text(HEALTH).unwrap().ends_with("// hi"));
    hud.undo();
    assert_eq!(hud.text(HEALTH).unwrap(), text);
    for path in [
        "../x.res",
        "resource/../../x.res",
        "cfg/autoexec.cfg",
        "resource/a.dll",
    ] {
        let refused = type_in(&mut hud, path, String::new());
        assert!(
            matches!(refused, Err(ChangeError::NotAHudFile(_))),
            "{path}"
        );
    }
}

#[test]
fn typefaces_change_here_or_everywhere() {
    let folder = Folder::new("typeface", FILES);
    let mut hud = mine(&folder);
    let family = |hud: &Hud, raw: &str| {
        let view = look(hud, false);
        let text = find(&view, raw).text.as_ref().unwrap();
        (text.family.clone(), text.pixels)
    };
    let change = |hud: &mut Hud, everywhere| {
        let change = Change::Font {
            id: id_of(hud, "AmmoInClip"),
            family: "Verdana".into(),
            everywhere,
            file: None,
        };
        do_it(hud, change);
    };
    // Give both the same font to begin with.
    let set = Change::Set {
        id: id_of(&hud, "PlayerStatusHealthValue"),
        key: "labelText".into(),
        value: "%Health%".into(),
    };
    do_it(&mut hud, set);
    let before = family(&hud, "AmmoInClip");
    assert_eq!(before, ("X".into(), 20));
    change(&mut hud, false);
    assert_eq!(family(&hud, "AmmoInClip"), ("Verdana".into(), 20));
    assert_eq!(family(&hud, "PlayerStatusHealthValue"), before);
    // A new size keeps the typeface.
    let bigger = Change::Letters {
        id: id_of(&hud, "AmmoInClip"),
        pixels: 30.0,
    };
    do_it(&mut hud, bigger);
    assert_eq!(family(&hud, "AmmoInClip"), ("Verdana".into(), 30));
    let scheme = hud.text("resource/clientscheme.res").unwrap();
    assert_eq!(scheme.matches("_Provisions").count(), 1, "{scheme}");
    hud.undo();
    hud.undo();
    change(&mut hud, true);
    assert_eq!(family(&hud, "AmmoInClip"), ("Verdana".into(), 20));
    assert_eq!(family(&hud, "PlayerStatusHealthValue").0, "Verdana");
    let scheme = hud.text("resource/clientscheme.res").unwrap();
    assert!(!scheme.contains("_Provisions"), "{scheme}");
    hud.undo();
    assert_eq!(family(&hud, "AmmoInClip"), before);
}

#[test]
fn panels_that_share_a_file_change_together() {
    let mut files = FILES.to_vec();
    files.push((
        "tf/scripts/hudlayout.res",
        "r { HudObjectiveStatus { wide f0 tall 480 } }",
    ));
    files.push((
        "tf/resource/ui/objectivestatusmultipleescort.res",
        "r { ObjectiveStatusMultipleEscort { xpos 0 ypos 0 wide 640 tall 480 }
            BlueEscortPanel { ControlName CTFHudEscort xpos 10 ypos 10 wide 200 tall 100 }
            RedEscortPanel { ControlName CTFHudEscort xpos 10 ypos 200 wide 200 tall 100 } }",
    ));
    files.push((
        "tf/resource/ui/objectivestatusescort.res",
        "r { Bar { ControlName ImagePanel xpos 20 ypos 20 wide 100 tall 10 tall 10 } }",
    ));
    let folder = Folder::new("together", &files);
    let mut hud = mine(&folder);
    let bars = |hud: &Hud| -> Vec<[i32; 4]> {
        let view = look(hud, true);
        let bars = view.elements.iter().filter(|e| e.raw == "Bar");
        bars.map(|e| e.area).collect()
    };
    assert_eq!(bars(&hud).len(), 3);
    let id = id_of(&hud, "ObjectiveStatusMultipleEscort");
    let change = Change::Place {
        id,
        from: [0.0, 0.0, 200.0, 200.0],
        to: [0.0, 0.0, 400.0, 400.0],
        letters: true,
    };
    // New values are added for compact mode, which moves everything after them.
    hud.change(request(true), &change, "").unwrap();
    let file = hud.text("resource/ui/objectivestatusescort.res").unwrap();
    assert_eq!(file.matches("wide_minmode").count(), 1, "{file}");
    assert!(bars(&hud).iter().all(|bar| bar[2..] == [200, 20]), "{file}");
    let view = look(&hud, true);
    let cart = view.elements.iter().find(|e| e.raw == "Bar").unwrap();
    assert_eq!(cart.shared.len(), 1);
}

#[test]
fn image_buttons_swap_pictures_when_hovered_or_clicked() {
    let files: Vec<_> = FILES
        .iter()
        .copied()
        .chain([(
            "tf/custom/Mine/resource/ui/mainmenuoverride.res",
            "r { MainMenuOverride { wide f0 tall 480 }
                Gear { ControlName CExImageButton xpos 10 ypos 10 wide 20 tall 20
                    SubImage { image glyph_options wide 16 tall 16 } }
                Plain { ControlName ImagePanel xpos 50 ypos 10 wide 20 tall 20 image glyph_x } }",
        )])
        .collect();
    let folder = Folder::new("hover", &files);
    let mut hud = mine(&folder);
    let on = Request {
        kind: Kind::MainMenu,
        ..request(false)
    };
    let view = describe(&hud, on).unwrap();
    let gear = find(&view, "Gear").id.clone();
    let picture = |hud: &Hud, raw: &str| {
        let view = describe(hud, on).unwrap();
        let e = find(&view, raw);
        e.picture.as_ref().map(|p| p.name.clone())
    };
    let setting = |hud: &Hud, key: &str| {
        let view = describe(hud, on).unwrap();
        find(&view, "Gear")
            .settings
            .iter()
            .find(|s| s.key.eq_ignore_ascii_case(key))
            .map(|s| s.value.clone())
    };
    let hover = Change::Picture {
        id: gear.clone(),
        name: "shiny.png".into(),
        picture: Some(red().into()),
        when: hud_core::edit::Moment::Hovered,
    };
    hud.change(on, &hover, "").unwrap();
    let armed = setting(&hud, "image_armed").unwrap();
    assert!(armed.contains("shiny"), "{armed}");
    // It knows what to go back to once the pointer leaves.
    assert_eq!(
        setting(&hud, "image_default").as_deref(),
        Some("glyph_options")
    );
    assert_eq!(picture(&hud, "SubImage").as_deref(), Some("glyph_options"));
    // Taking it away leaves the button as it was.
    let undo = Change::Picture {
        id: gear,
        name: String::new(),
        picture: None,
        when: hud_core::edit::Moment::Hovered,
    };
    hud.change(on, &undo, "").unwrap();
    assert_eq!(setting(&hud, "image_armed").as_deref(), Some(""));
    // A plain image doesn't notice the pointer.
    let plain = Change::Picture {
        id: find(&describe(&hud, on).unwrap(), "Plain").id.clone(),
        name: "shiny.png".into(),
        picture: Some(red().into()),
        when: hud_core::edit::Moment::Clicked,
    };
    assert!(matches!(
        hud.change(on, &plain, ""),
        Err(ChangeError::NotAButton)
    ));
}

#[test]
fn copied_things_can_be_pasted_into_another_hud() {
    let files: Vec<_> = FILES.iter().chain(OPEN).copied().collect();
    let folder = Folder::new("paste", &files);
    let from = mine(&folder);
    let source = find(&look(&from, false), "AmmoInClip").clone();
    let board =
        hud_core::clipboard::copy(&from, request(false), std::slice::from_ref(&source.id)).unwrap();
    assert!(!board.is_empty(), "{:?} {:?}", source.shown, source.text);
    let game = Game::open(&folder.0).unwrap();
    let mut into = Hud::default_for(game);
    let (status, made) =
        hud_core::clipboard::paste(&mut into, request(false), &board, "paste").unwrap();
    assert!(status.unsaved && !made.is_empty());
    let view = look(&into, false);
    let pasted = view.elements.iter().find(|e| e.id == made[0]).unwrap();
    assert!(pasted.added);
    let said = |e: &Element| {
        e.settings
            .iter()
            .find(|s| s.key.eq_ignore_ascii_case("labelText"))
            .map(|s| s.value.clone())
    };
    assert_eq!(
        said(pasted).as_deref(),
        source.text.as_ref().map(|t| t.words.as_str())
    );
    // It lands where it was copied from, give or take the files' rounding.
    for (x, y) in pasted.area.iter().zip(source.area) {
        assert!((x - y).abs() <= 3, "{:?} {:?}", pasted.area, source.area);
    }
    // One undo takes it all out again.
    into.undo();
    assert!(!look(&into, false).elements.iter().any(|e| e.id == made[0]));
}

#[test]
fn the_chat_box_can_be_changed() {
    let chat = (
        "tf/resource/ui/basechat.res",
        "r { HudChat { ControlName EditablePanel xpos 10 ypos 275 wide 280 tall 120 }
            ChatInputLine { ControlName EditablePanel xpos 10 ypos 395 wide 260 tall 2 }
            HudChatHistory { ControlName RichText xpos 10 ypos 17 wide 260 tall 75 font Small } }",
    );
    let layout = (
        "tf/scripts/hudlayout.res",
        "r { HudChat { ControlName EditablePanel fieldName HudChat xpos 10 ypos 275 wide 320 tall 120 } }",
    );
    let files: Vec<_> = FILES[2..]
        .iter()
        .copied()
        .chain([FILES[0], chat, layout])
        .collect();
    let folder = Folder::new("chat", &files);
    let mut hud = mine(&folder);
    let view = look(&hud, false);
    let history = find(&view, "HudChatHistory");
    assert!(history.shown && !history.locked);
    // The line for typing only shows while someone types.
    assert!(!find(&view, "ChatInputLine").shown);
    let id = history.id.clone();
    do_it(&mut hud, Change::Letters { id, pixels: 30.0 });
    let view = look(&hud, false);
    let line = view
        .elements
        .iter()
        .find(|e| {
            e.sample && e.parent.as_deref() == Some(find(&view, "HudChatHistory").id.as_str())
        })
        .unwrap();
    assert_eq!(line.text.as_ref().unwrap().pixels, 30);
}

#[test]
fn a_preview_can_play_animations_and_knows_how_buttons_change() {
    let animation = (
        "tf/scripts/hudanimations_tf.txt",
        "event HudLowAmmoPulse { Animate AmmoInClip FgColor \"255 0 0 255\" Linear 0.0 0.2\n Animate AmmoInClip Alpha 0 Linear 0.2 0.3 }\nevent Elsewhere { Animate Nothing Alpha 0 Linear 0 1 }",
    );
    let files: Vec<_> = FILES.iter().copied().chain([animation]).collect();
    let folder = Folder::new("animate", &files);
    let hud = mine(&folder);
    // Only the animations that touch this screen are offered.
    let found = hud_core::view::animations(&hud, request(false)).unwrap();
    assert_eq!(found, vec!["HudLowAmmoPulse".to_owned()]);
    let motions = hud_core::view::animate(&hud, request(false), "HudLowAmmoPulse").unwrap();
    let ammo = find(&look(&hud, false), "AmmoInClip").id.clone();
    assert_eq!(motions.len(), 2);
    assert!(motions.iter().all(|m| m.id == ammo));
    assert_eq!(motions[0].property, "fg");
    assert_eq!(motions[0].colour, Some([255, 0, 0, 255]));
    assert_eq!(
        (
            motions[1].property.as_str(),
            motions[1].start,
            motions[1].duration
        ),
        ("alpha", 0.2, 0.3)
    );
}

#[test]
fn menu_copies_of_the_ways_to_play_go_where_the_real_ones_do() {
    let files: Vec<_> = FILES
        .iter()
        .copied()
        .chain([
            (
                "tf/custom/Mine/resource/ui/mainmenuoverride.res",
                "r { MainMenuOverride { wide f0 tall 480 }
                    FakeQuickPlayButton { ControlName EditablePanel xpos 10 ypos 10 wide 100 tall 20
                        SubButton { ControlName CExImageButton wide 100 tall 20 } } }",
            ),
            (
                "tf/custom/Mine/resource/gamemenu.res",
                "m { FakeQuickPlayButton { label \"#MMenu_PlayMultiplayer\" command 0 } }",
            ),
            (
                "tf/custom/Mine/resource/ui/matchmakingplaylist.res",
                "r { CasualEntryButton { ControlName EditablePanel
                    SubButton { ControlName CExImageButton labelText \"#MMenu_PlayMultiplayer\" command play_casual } } }",
            ),
        ])
        .collect();
    let folder = Folder::new("plays", &files);
    let hud = mine(&folder);
    let on = Request {
        kind: Kind::MainMenu,
        ..request(false)
    };
    let view = describe(&hud, on).unwrap();
    assert_eq!(find(&view, "SubButton").goes, Some(Kind::CasualQueue));
}
