//! Opens a made-up HUD on top of a made-up game.

mod common;

use std::path::Path;

use common::Folder;
use hud_core::view::{describe, Element, Kind, Request, View};
use hud_core::{Game, Hud, HudError, Owner};

const FILES: &[(&str, &str)] = &[
    ("tf/gameinfo.txt", ""),
    ("tf/cfg/option.txt", "r { HudChat { xpos 77 } }"),
    (
        "tf/scripts/hudlayout.res",
        "r { HudPlayerStatus { wide f0 tall 480 }
            HudWeaponAmmo { xpos r95 ypos r55 wide 94 tall 45 }
            HudChat { xpos 10 ypos 275 wide 320 tall 120 }
            HudTrain { xpos 1 } }",
    ),
    (
        "tf/resource/ui/hudplayerhealth.res",
        "r { HudPlayerHealth { ypos r120 wide 250 tall 120 }
            PlayerStatusHealthValue { ControlName CExLabel xpos 76 ypos 52 wide 50 tall 18
                labelText %Health% font Big fgcolor Tan textAlignment center }
            PlayerStatusRune { ControlName ImagePanel visible 1 } }",
    ),
    (
        "tf/resource/clientscheme.res",
        "r { Colors { Tan \"236 227 203 255\" Alias Tan Button.BgColor \"1 2 3\" }
            Borders { ButtonBorder { backgroundtype 2 } }
            Fonts { Big { 1 { name \"TF2 Build\" tall 24 weight 500 } }
                    Default { 1 { name Verdana tall 14 yres \"768 1023\" } 2 { name Verdana tall 9 } } } }",
    ),
    ("tf/resource/tf_english.txt", "\"lang\" { \"Tokens\" { \"TF_Hi\" \"Hello there\" } }"),
    (
        "tf/resource/gamemenu.res",
        "m { ServerButton { label #TF_Hi command go subimage glyph_x OnlyAtMenu 1 }
             VoteButton { label Vote command go OnlyInGame 1 }
             Nothing { label Nothing } }",
    ),
    (
        "tf/resource/ui/mainmenuoverride.res",
        "r { MainMenuOverride { wide f0 tall 480 }
            ServerButton { ControlName EditablePanel visible 0 wide 100 tall 26
                SubButton { ControlName CExImageButton wide 90 tall 26
                    SubImage { wide 14 tall 14 } } }
            VoteButton { ControlName EditablePanel visible 1 wide 100 tall 26 }
            QuitButton { ControlName CExImageButton labelText Quit wide 100 tall 26 RoundedCorners 5 } }",
    ),
    ("tf/secret.txt", "r { }"),
    ("outside.txt", "r { HudChat { xpos 99 } }"),
    (
        "tf/custom/My HUD/Scripts/HudLayout.res",
        "#base \"../../../cfg/option.txt\"\n#base \"../../../../outside.txt\"\nr {
            HudPlayerStatus { wide f0 tall 480 }
            HudWeaponAmmo { xpos 5 ypos 5 wide 94 tall 45 } }",
    ),
    (
        "tf/custom/My HUD/resource/ui/hudplayerhealth.res",
        "r { HudPlayerHealth { wide 250 tall 120 }
            PlayerStatusRune { ControlName ImagePanel visible 1 }
            MyLabel { ControlName CExLabel labelText #TF_Hi fgcolor Alias }
            MyOff { ControlName CExLabel visible 0 } }",
    ),
];

fn look(hud: &Hud, height: i32) -> View {
    let request = Request {
        kind: Kind::MainHud,
        width: height * 4 / 3,
        height,
        compact: false,
        moment: hud_core::Moment::default(),
        brief: false,
    };
    describe(hud, request).unwrap()
}

fn find<'a>(view: &'a View, raw: &str) -> &'a Element {
    view.elements.iter().find(|e| e.raw == raw).unwrap()
}

fn game(folder: &Folder) -> Game {
    Game::open(&folder.0).unwrap()
}

#[test]
fn default_hud() {
    let folder = Folder::new("default", FILES);
    let view = look(&Hud::default_for(game(&folder)), 480);

    let health = find(&view, "PlayerStatusHealthValue");
    assert_eq!(health.name, "Health number");
    assert_eq!(health.area, [76, 412, 50, 18]);
    assert!(health.shown);
    let text = health.text.as_ref().unwrap();
    assert_eq!((text.words.as_str(), text.pixels), ("200", 24));
    assert_eq!(text.colour, [236, 227, 203, 255]);
    assert_eq!((text.across, text.down), (1, 1));
    let source = health.source.as_ref().unwrap();
    assert_eq!(source.file, "resource/ui/hudplayerhealth.res");
    assert_eq!((source.line, source.owner), (2, Owner::Game));

    // Only there with a powerup, so it isn't in an ordinary moment.
    assert!(!find(&view, "PlayerStatusRune").shown);
    // Never named as something a player would look for.
    let train = find(&view, "HudTrain");
    assert!(!train.shown && !view.main.contains(&train.id));
}

#[test]
fn menu_buttons_come_from_two_files() {
    let folder = Folder::new("menu", FILES);
    let request = Request {
        kind: Kind::MainMenu,
        width: 640,
        height: 480,
        compact: false,
        moment: hud_core::Moment::default(),
        brief: false,
    };
    let view = describe(&Hud::default_for(game(&folder)), request).unwrap();
    // Shown at the menu even though its own file hides it.
    assert!(find(&view, "ServerButton").shown);
    let words = &find(&view, "SubButton").text.as_ref().unwrap().words;
    assert_eq!(words, "Hello there");
    let picture = find(&view, "SubImage").picture.as_ref().unwrap();
    assert_eq!(picture.name, "glyph_x");
    // Only shown in a match, though its own file shows it.
    assert!(!find(&view, "VoteButton").shown);
    let quit = find(&view, "QuitButton");
    assert_eq!(quit.fill, Some([1, 2, 3, 255]));
    assert_eq!(quit.rounding, [8, 0, 8, 0]);
    assert_eq!(
        view.backdrop.as_deref(),
        Some("../console/background_upward")
    );
}

#[test]
fn a_hud_on_top_of_the_game() {
    let folder = Folder::new("custom", FILES);
    // The folder around it works too.
    let hud = Hud::open(game(&folder), &folder.0.join("tf/custom")).unwrap();
    assert_eq!(hud.name(), "My HUD");
    let view = look(&hud, 480);

    assert_eq!(find(&view, "HudWeaponAmmo").area[0], 5);
    let mine = find(&view, "MyLabel");
    assert!(mine.shown && !find(&view, "MyOff").shown);
    assert_eq!(mine.name, "My label");
    let text = mine.text.as_ref().unwrap();
    assert_eq!(text.words, "Hello there");
    assert_eq!(text.colour, [236, 227, 203, 255]);
    assert_eq!(mine.source.as_ref().unwrap().owner, Owner::Hud);
    assert_eq!(text.pixels, 9);
    let tall = look(&hud, 1000);
    assert_eq!(find(&tall, "MyLabel").text.as_ref().unwrap().pixels, 14);
    // The same thing keeps its id at any size.
    assert_eq!(find(&tall, "MyLabel").id, mine.id);
}

#[test]
fn files_outside_the_game_are_out_of_reach() {
    let folder = Folder::new("outside", FILES);
    let hud = Hud::open(game(&folder), &folder.0.join("tf/custom/My HUD")).unwrap();
    // From the game's cfg folder, not from outside.txt.
    assert_eq!(find(&look(&hud, 480), "HudChat").area[0], 77);
    assert!(hud.text("../../../outside.txt").is_none());
    assert!(hud.text("../../../../../../../../etc/hostname").is_none());
    assert!(hud.text("/etc/hostname").is_none());
}

#[test]
fn the_wrong_folder_is_explained() {
    let folder = Folder::new("wrong", FILES);
    let wrong = Hud::open(game(&folder), &folder.0.join("tf/cfg"));
    assert!(matches!(wrong, Err(HudError::NotAHud(_))));
    assert!(Game::open(Path::new("/nonexistent")).is_err());
}

#[test]
fn the_players_minimal_hud_setting_is_read() {
    let folder = Folder::new("minimal", FILES);
    assert!(!game(&folder).uses_compact());
    let settings = folder.0.join("tf/cfg/config.cfg");
    std::fs::write(&settings, b"name \"\xff\"\r\ncl_hud_minmode \"1\"\r\n").unwrap();
    assert!(game(&folder).uses_compact());
    std::fs::write(&settings, "cl_hud_minmode 0\ncl_hud_minmode_x 1").unwrap();
    assert!(!game(&folder).uses_compact());
}

#[test]
fn installed_huds_are_listed() {
    let folder = Folder::new("installed", FILES);
    let found = hud_core::steam::installed_huds(&folder.0.join("tf"));
    assert_eq!(found, [folder.0.join("tf/custom/My HUD")]);
}
