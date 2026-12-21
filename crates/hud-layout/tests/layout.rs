//! Expected numbers here are worked out by hand from the game's rules.

use std::collections::HashMap;

use hud_layout::merge::{self, Options, Platform};
use hud_layout::units::{move_to, position, size, size_to, Scale, Space};
use hud_layout::{Rect, Scene, Screen};

fn files(list: &[(&str, &str)]) -> impl Fn(&str) -> Option<Vec<u8>> {
    let map: HashMap<String, Vec<u8>> = list
        .iter()
        .map(|(path, text)| (path.to_string(), text.as_bytes().to_vec()))
        .collect();
    move |path: &str| map.get(path).cloned()
}

fn scene(text: &str, screen: (i32, i32)) -> Scene {
    let layout = merge::load(&files(&[("a.res", text)]), "a.res", &Options::default()).unwrap();
    let mut scene = Scene::new(Screen {
        width: screen.0,
        height: screen.1,
    });
    scene.apply(Scene::ROOT, layout);
    scene
}

fn rect(scene: &Scene, path: &[&str]) -> (i32, i32, i32, i32) {
    let Rect {
        x,
        y,
        width,
        height,
    } = scene.screen_rect(scene.find(path).unwrap());
    (x, y, width, height)
}

#[test]
fn positions() {
    let s = Scale::new(1080);
    let p = |text| position(text, 100, 1920, s);
    assert_eq!(p("10"), 22); // 22.5, rounded towards zero
    assert_eq!(p("-10"), -22);
    assert_eq!(p("r10"), 1898);
    assert_eq!(p("r+10"), 1898);
    assert_eq!(p("R-10"), 1942);
    assert_eq!(p("c"), 960);
    assert_eq!(p("c-10"), 938);
    assert_eq!(p("cs-0.5"), 910);
    assert_eq!(p("rs1"), 1820);
    assert_eq!(p("p0.25"), 480);
    assert_eq!(p("rp.25"), 1440);
    assert_eq!(p("s1.5"), 150);
    assert_eq!(p("c-10+s0.5"), 988);
    assert_eq!(p("rs1-10"), 1798);
    assert_eq!(p(""), 0);
    assert_eq!(p("junk"), 0);
}

#[test]
fn moving_keeps_what_its_measured_from() {
    let s = Scale::new(480);
    let m = |text, target| move_to(text, target, 100, 640, s);
    assert_eq!(m("10", 25), "25");
    assert_eq!(m("10", -5), "-5");
    assert_eq!(m("c-50", 283), "c-37");
    assert_eq!(m("R95", 540), "r100");
    assert_eq!(m("rs1", 535), "rs1-5");
    assert_eq!(m("rs1-5", 531), "rs1-9");
    assert_eq!(m("cs-0.5", 280), "cs-0.5+10");
    assert_eq!(m("c-209+273-12", 380), "c-209+273-4");
    assert_eq!(m("c-209+273-12", 400), "c-209+273+16");
    assert_eq!(m("", 7), "7");
    // Nothing to do means nothing changes, however it's written.
    assert_eq!(m("010.7", 10), "010.7");
}

#[test]
fn moving_gets_as_near_as_it_can() {
    for height in [480, 720, 768, 1080, 1440, 2160] {
        let s = Scale::new(height);
        let width = height * 16 / 9;
        for text in [
            "0", "r95", "c-50", "cs-0.5", "rs1-5", "p0.3", "c10+s0.2", "-7",
        ] {
            for target in (-300..width + 300).step_by(37) {
                let moved = move_to(text, target, 123, width, s);
                let miss = (position(&moved, 123, width, s) - target).abs();
                assert!(
                    miss <= height / 480 / 2 + 1,
                    "{text} to {target}: {moved} at {height}"
                );
            }
        }
    }
}

#[test]
fn resizing() {
    let s = Scale::new(1080);
    assert_eq!(size_to("100", 450, 1920, s), "200");
    assert_eq!(size_to("f0", 1897, 1920, s), "f10");
    assert_eq!(size_to("o1", 225, 1920, s), "100");
}

#[test]
fn sizes() {
    let s = Scale::new(1080);
    let space = Space {
        width: 1920,
        height: 1080,
    };
    let z = |w, t| size(Some(w), Some(t), (64, 24), space, s);
    assert_eq!(z("100", "50"), (225, 112));
    assert_eq!(z("f0", "f10"), (1920, 1058));
    assert_eq!(z("p0.5", "p0.1"), (960, 108));
    assert_eq!(z("p1.1", "10"), (2109, 22)); // (1920 - 2) * 1.1
                                             // 50 units is 112 pixels, which converts back to only 49 units.
    assert_eq!(z("o1", "50"), (110, 112));
    assert_eq!(z("o1", "o1"), (0, 0));
    assert_eq!(z("s2", "s0.5"), (128, 12));
    assert_eq!(size(None, Some("10"), (64, 24), space, s), (64, 22));
}

#[test]
fn right_means_the_screen_unless_asked() {
    let text = r#"r {
        box { ControlName EditablePanel xpos 100 ypos 0 wide 200 tall 100
            a { ControlName Panel xpos r50 wide 10 tall 10 }
            b { ControlName Panel xpos r50 wide 10 tall 10 proportionalToParent 1 }
        } }"#;
    let s = scene(text, (640, 480));
    assert_eq!(rect(&s, &["box", "a"]).0, 100 + 590);
    assert_eq!(rect(&s, &["box", "b"]).0, 100 + 150);
}

#[test]
fn pins_push_outwards() {
    let pinned = |ours: &str, theirs: &str| {
        let text = format!(
            "r {{ a {{ ControlName Panel xpos 100 ypos 100 wide 50 tall 20 }}
            b {{ ControlName Panel xpos 5 ypos 3 wide 10 tall 10 pin_to_sibling A
                pin_corner_to_sibling {ours} pin_to_sibling_corner {theirs} }} }}"
        );
        let (x, y, ..) = rect(&scene(&text, (640, 480)), &["b"]);
        (x, y)
    };
    assert_eq!(pinned("PIN_TOPLEFT", "PIN_TOPRIGHT"), (155, 97));
    assert_eq!(pinned("0", "2"), (95, 123));
    assert_eq!(pinned("PIN_TOPLEFT", "PIN_TOPLEFT"), (95, 97));
    assert_eq!(pinned("3", "3"), (145, 113));
    assert_eq!(pinned("pin_center_top", "PIN_CENTER_BOTTOM"), (125, 123));
    assert_eq!(pinned("7", "5"), (155, 108));
}

#[test]
fn centre_pins_round_like_the_game() {
    // Measured in TF2 at 1280 x 720, where this box is 25 pixels wide.
    let text = "r { a { ControlName Panel xpos 323 ypos 285 wide 35 tall 22 }
        b { ControlName Panel xpos 5 ypos 3 wide 17 tall 8 pin_to_sibling a
            pin_corner_to_sibling PIN_CENTER_TOP pin_to_sibling_corner PIN_BOTTOMRIGHT } }";
    assert_eq!(rect(&scene(text, (1280, 720)), &["b"]), (530, 464, 25, 12));
}

#[test]
fn circular_pins_do_not_hang() {
    let s = scene(
        "r { a { ControlName Panel xpos 1 pin_to_sibling b }
             b { ControlName Panel xpos 2 pin_to_sibling a } }",
        (640, 480),
    );
    rect(&s, &["a"]);
    rect(&s, &["b"]);
}

#[test]
fn base_files_fill_gaps_and_remember_where_from() {
    let f = files(&[
        (
            "resource/ui/a.res",
            "#base \"../Base\\B.res\"\n#base \"missing.res\"\nr { x { xpos 1 } }",
        ),
        (
            "resource/base/b.res",
            "#base \"b.res\"\nr { X { XPOS 2 ypos 3 } y { wide 4 } }",
        ),
    ]);
    let l = merge::load(&f, "Resource\\UI\\A.res", &Options::default()).unwrap();
    assert_eq!(l.files, ["resource/ui/a.res", "resource/base/b.res"]);
    assert_eq!(l.missing, ["resource/ui/missing.res"]);
    let x = &l.entries[0];
    assert_eq!(x.value("xpos"), Some("1"));
    assert_eq!(x.get("xpos").unwrap().origin.file, 0);
    assert_eq!(x.value("ypos"), Some("3"));
    assert_eq!(x.get("ypos").unwrap().origin.file, 1);
    assert_eq!(l.entries[1].key, "y");
    assert!(merge::load(&f, "nope.res", &Options::default()).is_err());
}

#[test]
fn base_files_can_be_outside_the_hud() {
    let f = files(&[
        ("scripts/a.res", "#base \"../../../cfg/x.txt\"\nr { }"),
        ("../../cfg/x.txt", "#base \"y.txt\"\nr { x { xpos 1 } }"),
        ("../../cfg/y.txt", "r { y { xpos 1 } }"),
    ]);
    let l = merge::load(&f, "scripts/a.res", &Options::default()).unwrap();
    assert_eq!(l.missing, [""; 0]);
    assert_eq!(l.entries.len(), 2);
}

#[test]
fn compact_mode_and_conditions() {
    let f = files(&[(
        "a.res",
        "r { x { xpos 1 xpos_minmode 2 tall_minmode 5 wide 1 if_wider { wide 9 ypos 8 }
             zpos 1 [$X360] zpos 2 [$WIN32] zpos_minmode_x 7 } }",
    )]);
    let load = |compact, conditions: &[&str]| {
        let options = Options {
            compact,
            conditions: conditions.iter().map(|c| c.to_string()).collect(),
            ..Options::default()
        };
        merge::load(&f, "a.res", &options)
            .unwrap()
            .entries
            .remove(0)
    };
    let normal = load(false, &[]);
    assert_eq!(normal.value("xpos"), Some("1"));
    assert_eq!(normal.value("wide"), Some("1"));
    assert_eq!(normal.value("zpos"), Some("2"));
    let compact = load(true, &["if_wider"]);
    assert_eq!(compact.value("xpos"), Some("2"));
    assert_eq!(compact.value("tall"), Some("5"));
    assert_eq!(compact.value("wide"), Some("9"));
    assert_eq!(compact.value("ypos"), Some("8"));
    assert_eq!(compact.value("xpos_minmode"), None);
}

#[test]
fn platform_conditions() {
    let (win, linux) = (Platform::Windows, Platform::Linux);
    assert!(win.accepts("[$WIN32]") && linux.accepts("[$WIN32]"));
    assert!(win.accepts("[!$X360]") && !win.accepts("[$X360]"));
    assert!(win.accepts("[$WINDOWS]") && !linux.accepts("[$WINDOWS]"));
    assert!(linux.accepts("[$POSIX]") && linux.accepts("[!$OSX]"));
    assert!(!win.accepts("[$NONSENSE]") && !win.accepts("[!$NONSENSE]"));
}

#[test]
fn image_buttons_have_a_picture_inside() {
    let s = scene(
        "r { a { ControlName CExImageButton xpos 10 ypos 10
               SubImage { xpos 5 ypos 6 wide 7 tall 8 } Other { ControlName Panel } } }",
        (640, 480),
    );
    assert_eq!(rect(&s, &["a", "SubImage"]), (15, 16, 7, 8));
    assert!(s.find(&["a", "Other"]).is_none());
}

#[test]
fn a_file_can_place_its_own_panel_and_nested_ones() {
    let f = files(&[(
        "h.res",
        "r { Health { xpos 10 ypos r120 wide 250 tall 120 }
             Value { ControlName CExLabel fieldName Number xpos 76 ypos 52 wide 50 tall 18
                 Extra { ControlName Panel } }
             Group { ControlName EditablePanel xpos 5 Data { xpos 1 }
                 Inner { ControlName Panel xpos 7 ypos 1 } } }",
    )]);
    let mut s = Scene::new(Screen {
        width: 640,
        height: 480,
    });
    let status = s.add_panel(Scene::ROOT, "Status");
    let health = s.add_panel(status, "Health");
    s.apply(
        health,
        merge::load(&f, "h.res", &Options::default()).unwrap(),
    );
    assert_eq!(rect(&s, &["Status", "Health"]), (10, 360, 250, 120));
    assert_eq!(rect(&s, &["Status", "Health", "Number"]), (86, 412, 50, 18));
    assert_eq!(rect(&s, &["Status", "Health", "Group", "Inner"]).0, 22);
    assert!(s.find(&["Status", "Health", "Number", "Extra"]).is_none());
    assert!(s.find(&["Status", "Health", "Group", "Data"]).is_none());
}

#[test]
fn rank_panels_get_the_badge() {
    let menu = r#""x" {
        "Big" { "ControlName" "CPvPRankPanel" "fieldName" "Big" "wide" "200" "tall" "200" "visible" "0" "matchgroup" "MatchGroup_Casual_12v12" "show_progress" "0" }
        "Small" { "ControlName" "CPvPRankPanel" "fieldName" "Small" "wide" "200" "tall" "50" "visible" "0" "show_model" "0" }
    }"#;
    let rank = r#""x" {
        "ModelContainer" { "fieldName" "ModelContainer" "wide" "f0" "tall" "f0"
            "RankModel" { "ControlName" "CBaseModelPanel" "fieldName" "RankModel" "wide" "50" "tall" "50" "model" { "modelname" "" } }
        }
        "BGPanel" { "fieldName" "BGPanel" "wide" "100" "tall" "20" }
    }"#;
    let files = files(&[
        ("resource/ui/mainmenuoverride.res", menu),
        ("resource/ui/pvprankpanel.res", rank),
    ]);
    let screen = Screen {
        width: 640,
        height: 480,
    };
    let scene = hud_layout::game::main_menu(&files, screen, &Options::default()).unwrap();
    let find = |path: &[&str]| scene.panel(scene.find(path).unwrap());
    // The game shows these whatever the file says.
    assert!(find(&["MainMenuOverride", "Big"]).visible);
    assert!(!find(&["MainMenuOverride", "Big", "BGPanel"]).visible);
    assert!(!find(&["MainMenuOverride", "Small", "ModelContainer"]).visible);
    let model = find(&["MainMenuOverride", "Big", "ModelContainer", "RankModel"]);
    let name = model.model.iter().find(|(k, _)| k == "modelname").unwrap();
    assert_eq!(name.1, "models/vgui/12v12_badge.mdl");
}

#[test]
fn backpack_slots_go_where_the_game_puts_them() {
    let info =
        r#""x" { "character_info" { "fieldName" "character_info" "wide" "f0" "tall" "480" } }"#;
    let items = r#""x" {
        "CharInfoLoadoutSubPanel" { "ControlName" "EditablePanel" "fieldName" "CharInfoLoadoutSubPanel" "visible" "0" "wide" "f0" "tall" "480"
            "backpack_panel" { "ControlName" "EditablePanel" "fieldName" "backpack_panel" "visible" "0" "wide" "f0" "tall" "400" }
        }
    }"#;
    let backpack = r#""x" {
        "backpack_panel" { "ControlName" "Frame" "fieldName" "backpack_panel" "wide" "f0" "tall" "400"
            "item_ypos" "60" "item_backpack_offcenter_x" "-288" "item_backpack_xdelta" "4" "item_backpack_ydelta" "3"
            "modelpanels_kv" { "ControlName" "CItemModelPanel" "wide" "54" "tall" "42" "visible" "0" }
        }
    }"#;
    let files = files(&[
        ("resource/ui/charinfopanel.res", info),
        ("resource/ui/charinfoloadoutsubpanel.res", items),
        ("resource/ui/econ/backpackpanel.res", backpack),
    ]);
    // 480 tall, so the game's units are pixels.
    let screen = Screen {
        width: 640,
        height: 480,
    };
    let scene = hud_layout::game::BACKPACK
        .build(&files, screen, &Options::default())
        .unwrap();
    let slot = scene
        .find(&[
            "character_info",
            "CharInfoLoadoutSubPanel",
            "backpack_panel",
            "modelpanels_kv",
        ])
        .unwrap();
    // The first slot is the one the file describes, shown where the first
    // slot goes; the other 49 are copies of it.
    let rect = scene.panel(slot).rect;
    assert!(scene.panel(slot).visible);
    assert_eq!((rect.x, rect.y), (320 - 288, 60));
    let repeats = scene.repeats();
    assert_eq!(repeats.len(), 49);
    // Ten across, then the next row.
    assert_eq!((repeats[0].x, repeats[0].y), (32 + 58, 60));
    assert_eq!((repeats[9].x, repeats[9].y), (32, 60 + 45));
}

#[test]
fn tabbed_pages_go_under_the_title_and_tabs() {
    let info = r#""x" {
        "character_info" { "fieldName" "character_info" "wide" "f0" "tall" "480"
            "settitlebarvisible" "1" "title_font" "Big" }
        "Sheet" { "fieldName" "Sheet" "tabheight" "20" "yoffset" "14" }
    }"#;
    let items = r#""x" {
        "CharInfoLoadoutSubPanel" { "ControlName" "Frame" "fieldName" "CharInfoLoadoutSubPanel" "xpos" "0" "ypos" "40" "wide" "f0" "tall" "480"
            "selectlabely_default" "25"
            "SelectLabel" { "ControlName" "CExLabel" "ypos" "300" "tall" "30" }
            "LoadoutChangesLabel" { "ControlName" "CExLabel" "ypos" "35" "tall" "30" }
        }
    }"#;
    let scheme = r#""Scheme" { "Fonts" { "Big" { "1" { "name" "TF2 Build" "tall" "24" } } } }"#;
    let files = files(&[
        ("resource/ui/charinfopanel.res", info),
        ("resource/ui/charinfoloadoutsubpanel.res", items),
        ("resource/clientscheme.res", scheme),
    ]);
    let screen = Screen {
        width: 2560,
        height: 1440,
    };
    let scene = hud_layout::game::ITEMS
        .build(&files, screen, &Options::default())
        .unwrap();
    let page = scene
        .find(&["character_info", "CharInfoLoadoutSubPanel"])
        .unwrap();
    // Wherever its file puts it: under a title bar of (5 + 7 + 1) units and
    // 24 unscaled pixels of title, then 20 + 14 units of tabs.
    let rect = scene.panel(page).rect;
    assert_eq!(rect.y, 13 * 3 + 24 + 34 * 3);
    // Away from a match the note is hidden and the heading moves up.
    let label = scene.child(page, "SelectLabel").unwrap();
    assert_eq!(scene.panel(label).rect.y, 25 * 3);
    let note = scene.child(page, "LoadoutChangesLabel").unwrap();
    assert!(!scene.panel(note).visible);
}

#[test]
fn queues_slide_in_on_the_right_with_their_kinds_of_match() {
    let menu =
        r#""x" { "MainMenuOverride" { "fieldName" "MainMenuOverride" "wide" "f0" "tall" "480" } }"#;
    let side = r#""x" {
        "CasualCriteria" { "fieldName" "CasualCriteria" "xpos" "r0" "ypos" "10" "wide" "270" "tall" "f70" "proportionaltoparent" "1" }
        "InnerGradient" { "ControlName" "ImagePanel" "fieldName" "InnerGradient" "wide" "30" "tall" "f0" }
        "criteria" { "ControlName" "CCasualCriteriaPanel" "fieldName" "criteria" "ypos" "40" "wide" "f0" "tall" "f73" "proportionaltoparent" "1" }
    }"#;
    let criteria = r#""x" {
        "PlaylistBGPanel" { "ControlName" "EditablePanel" "fieldName" "PlaylistBGPanel" "wide" "f0" "tall" "f0" "proportionaltoparent" "1"
            "GameModesList" { "ControlName" "CScrollableList" "fieldName" "GameModesList" "ypos" "65" "wide" "f15" "tall" "f65" "proportionaltoparent" "1" }
        }
    }"#;
    let group = r#""x" {
        "MatchmakingGroupPanel" { "fieldName" "ScrollableImageListEntry" "wide" "f0" "tall" "25" "proportionaltoparent" "1" }
        "Checkbutton" { "ControlName" "CExCheckButton" "fieldName" "Checkbutton" "labeltext" "" }
    }"#;
    let category = r#""x" {
        "MatchmakingCategoryPanel" { "fieldName" "MatchmakingCategoryPanel" "wide" "f0" "tall" "50" "collapsed_height" "57" "proportionaltoparent" "1" }
        "TopContainer" { "ControlName" "EditablePanel" "fieldName" "TopContainer" "wide" "f0" "tall" "f0"
            "Title" { "ControlName" "CExLabel" "labelText" "%title_token%" }
            "BGImage" { "ControlName" "ImagePanel" "fieldName" "BGImage" }
        }
    }"#;
    let files = files(&[
        ("resource/ui/mainmenuoverride.res", menu),
        ("resource/ui/matchmakingdashboardcasualcriteria.res", side),
        ("resource/ui/matchmakingcasualcriteria.res", criteria),
        ("resource/ui/matchmakinggrouppanel.res", group),
        ("resource/ui/matchmakingcategorypanel.res", category),
    ]);
    let screen = Screen {
        width: 640,
        height: 480,
    };
    let scene = hud_layout::game::casual_queue(&files, screen, &Options::default()).unwrap();
    let side = scene.find(&["CasualCriteria"]).unwrap();
    assert_eq!(scene.panel(side).rect.x, 640 - 270);
    let inner = scene.child(side, "InnerGradient").unwrap();
    assert!(!scene.panel(inner).visible);
    // Something dims the menu behind it, down to the bar along the bottom.
    let dimmer = scene.find(&["DashboardDimmer"]).unwrap();
    assert_eq!(scene.panel(dimmer).rect.height, 480 - 59);
    let list = [
        "CasualCriteria",
        "criteria",
        "PlaylistBGPanel",
        "GameModesList",
    ];
    let at = |name: &str| {
        let mut path = list.to_vec();
        path.push(name);
        scene.panel(scene.find(&path).unwrap()).rect
    };
    // A heading for each group, then its kinds of match, a few pixels apart.
    assert_eq!(at("Group1").y, -4);
    assert_eq!(at("Group1Mode1").y, -4 + 25);
    assert_eq!(at("Group1Mode1").height, 57);
    assert_eq!(at("Group1Mode2").y, -4 + 25 + 57 + 5);
    assert_eq!(at("Group2").y, -4 + 25 + 5 * 57 + 4 * 5 + 2);
    let mode = scene.find(&[
        list[0],
        list[1],
        list[2],
        list[3],
        "Group1Mode2",
        "TopContainer",
    ]);
    let top = scene.panel(mode.unwrap());
    assert!(top
        .given
        .blanks
        .iter()
        .any(|(name, value)| name == "title_token" && value == "#Gametype_CTF"));
}

#[test]
fn friends_lists_fill_in_with_made_up_mercs() {
    let menu = r#""x" {
        "MainMenuOverride" { "fieldName" "MainMenuOverride" "wide" "f0" "tall" "480" }
        "SteamFriendsList" { "ControlName" "CSteamFriendsListPanel" "fieldname" "SteamFriendsList"
            "xpos" "10" "ypos" "10" "wide" "240" "tall" "70"
            "columns_count" "2" "inset_x" "10" "inset_y" "5" "row_gap" "5" "column_gap" "10"
            "friendpanel_kv" { "wide" "100" "tall" "20" }
        }
    }"#;
    let friend = r#""x" {
        "avatar" { "fieldName" "avatar" "xpos" "1" "ypos" "1" "wide" "o1" "tall" "f2" "proportionaltoparent" "1" }
        "NameLabel" { "ControlName" "Label" "fieldName" "NameLabel" "labelText" "%name%" }
    }"#;
    let files = files(&[
        ("resource/ui/mainmenuoverride.res", menu),
        ("resource/ui/steamfriendpanel.res", friend),
    ]);
    let screen = Screen {
        width: 640,
        height: 480,
    };
    let scene = hud_layout::game::main_menu(&files, screen, &Options::default()).unwrap();
    let list = scene
        .find(&["MainMenuOverride", "SteamFriendsList"])
        .unwrap();
    let friends: Vec<_> = scene
        .panels()
        .filter(|(_, p)| p.parent == Some(list))
        .map(|(id, p)| (id, p.rect))
        .collect();
    assert!(friends.len() >= 4);
    // Two across, from the inset, with the gaps between.
    assert_eq!((friends[0].1.x, friends[0].1.y), (10, 5));
    assert_eq!((friends[1].1.x, friends[1].1.y), (10 + 100 + 10, 5));
    assert_eq!((friends[2].1.x, friends[2].1.y), (10, 5 + 20 + 5));
    assert_eq!((friends[0].1.width, friends[0].1.height), (100, 20));
    let avatar = scene.child(friends[0].0, "avatar").unwrap();
    assert!(scene.panel(avatar).given.picture.is_some());
    assert_eq!(scene.panel(avatar).rect.height, 18);
}

#[test]
fn party_slots_fill_in_wherever_the_menu_puts_them() {
    let menu = r#""x" {
        "MainMenuOverride" { "fieldName" "MainMenuOverride" "wide" "f0" "tall" "480" }
        "PartySlot0" { "ControlName" "CDashboardPartyMember" "fieldName" "PartySlot0"
            "xpos" "10" "ypos" "300" "wide" "20" "tall" "20" "party_slot" "0" }
        "PartySlot1" { "ControlName" "CDashboardPartyMember" "fieldName" "PartySlot1"
            "xpos" "40" "ypos" "300" "wide" "20" "tall" "20" "party_slot" "1" }
    }"#;
    let member = r#""x" {
        "avatar" { "fieldName" "avatar" "wide" "f2" "tall" "f2" "scaleImage" "1" }
        "EmptyImage" { "ControlName" "ImagePanel" "fieldName" "EmptyImage" "wide" "f2" "tall" "f2"
            "image" "class_portraits/silhouette_alpha" }
    }"#;
    let files = files(&[
        ("resource/ui/mainmenuoverride.res", menu),
        (
            "resource/ui/matchmakingdashboard.res",
            r#""x" { "TopBar" { "ControlName" "EditablePanel" } }"#,
        ),
        ("resource/ui/dashboardpartymember.res", member),
    ]);
    let screen = Screen {
        width: 640,
        height: 480,
    };
    let scene = hud_layout::game::main_menu(&files, screen, &Options::default()).unwrap();
    let first = scene.find(&["MainMenuOverride", "PartySlot0"]).unwrap();
    let second = scene.find(&["MainMenuOverride", "PartySlot1"]).unwrap();
    // The player's own picture in the first, an empty one in the rest.
    let avatar = scene.child(first, "avatar").unwrap();
    assert!(scene.panel(avatar).visible);
    assert!(scene.panel(avatar).given.picture.is_some());
    assert!(
        !scene
            .panel(scene.child(first, "EmptyImage").unwrap())
            .visible
    );
    assert!(
        scene
            .panel(scene.child(second, "EmptyImage").unwrap())
            .visible
    );
    assert!(!scene.panel(scene.child(second, "avatar").unwrap()).visible);
}

#[test]
fn scoreboards_fill_in_with_made_up_players() {
    let board = r#""x" {
        "scores" { "ControlName" "CTFClientScoreBoardDialog" "fieldName" "scoreinfo" "wide" "640" "tall" "480"
            "avatar_width" "28" "name_width" "118" "score_width" "25" "class_width" "15" "ping_width" "15" }
        "BluePlayerList" { "ControlName" "SectionedListPanel" "fieldName" "BluePlayerList"
            "xpos" "5" "ypos" "67" "wide" "310" "tall" "280" "linespacing" "18" "linegap" "5" }
    }"#;
    let files = files(&[("resource/ui/scoreboard.res", board)]);
    let screen = Screen {
        width: 640,
        height: 480,
    };
    let scene = hud_layout::game::SCOREBOARD
        .build(&files, screen, &Options::default())
        .unwrap();
    let list = scene.find(&["scoreinfo", "BluePlayerList"]).unwrap();
    let rows: Vec<_> = scene
        .panels()
        .filter(|(_, p)| p.parent == Some(list) && p.name.starts_with("Player"))
        .map(|(id, p)| (id, p.rect))
        .collect();
    // As many as fit, one under another with the gap between.
    assert!(rows.len() >= 10, "{}", rows.len());
    assert_eq!(rows[1].1.y - rows[0].1.y, 18 + 5);
    let name = scene.child(rows[0].0, "Name").unwrap();
    assert!(scene.panel(name).given.words.is_some());
    assert!(rows.iter().all(|(_, r)| r.y + r.height <= 280));
}
