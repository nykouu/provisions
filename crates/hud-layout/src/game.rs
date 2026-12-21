//! Which files the game puts together for each screen.

use crate::merge::{self, Files, NotFound, Options};
use crate::{animations, units, PanelId, Rect, Scene, Screen};

/// A panel that the game's code creates: the path to its parent, its name, and
/// the file it reads.
type Made = (&'static [&'static str], &'static str, &'static str);

/// Parents come before what goes inside them.
const MAIN_HUD: &[Made] = &[
    (
        &["HudPlayerStatus"],
        "HudPlayerClass",
        "resource/ui/hudplayerclass.res",
    ),
    (
        &["HudPlayerStatus"],
        "HudPlayerHealth",
        "resource/ui/hudplayerhealth.res",
    ),
    (&[], "HudWeaponAmmo", "resource/ui/hudammoweapons.res"),
    // The chat box's history and the line for typing.
    (&[], "HudChat", "resource/ui/basechat.res"),
    (&[], "HudMedicCharge", "resource/ui/hudmediccharge.res"),
    (&[], "HudMatchStatus", "resource/ui/hudmatchstatus.res"),
    (
        &["HudMatchStatus"],
        "ObjectiveStatusTimePanel",
        "resource/ui/hudobjectivetimepanel.res",
    ),
    (&[], "CHudAccountPanel", "resource/ui/hudaccountpanel.res"),
    (&[], "HudDemomanPipes", "resource/ui/huddemomanpipes.res"),
    (&[], "HudDemomanCharge", "resource/ui/huddemomancharge.res"),
    (&[], "DisguiseStatus", "resource/ui/disguisestatuspanel.res"),
    (
        &["DisguiseStatus"],
        "SpectatorGUIHealth",
        "resource/ui/spectatorguihealth.res",
    ),
    (&[], "HudBowCharge", "resource/ui/hudbowcharge.res"),
    (&[], "CMainTargetID", "resource/ui/targetid.res"),
    (
        &["CMainTargetID"],
        "SpectatorGUIHealth",
        "resource/ui/spectatorguihealth.res",
    ),
    (
        &["HudObjectiveStatus"],
        "ObjectiveStatusFlagPanel",
        "resource/ui/hudobjectiveflagpanel.res",
    ),
    (
        &["HudObjectiveStatus", "ObjectiveStatusFlagPanel"],
        "BlueFlag",
        "resource/ui/flagstatus.res",
    ),
    (
        &["HudObjectiveStatus", "ObjectiveStatusFlagPanel"],
        "RedFlag",
        "resource/ui/flagstatus.res",
    ),
    (
        &["HudObjectiveStatus"],
        "ObjectiveStatusEscort",
        "resource/ui/objectivestatusescort.res",
    ),
    (
        &["HudObjectiveStatus"],
        "ObjectiveStatusMultipleEscort",
        "resource/ui/objectivestatusmultipleescort.res",
    ),
    (
        &["HudObjectiveStatus", "ObjectiveStatusMultipleEscort"],
        "BlueEscortPanel",
        "resource/ui/objectivestatusescort.res",
    ),
    (
        &["HudObjectiveStatus", "ObjectiveStatusMultipleEscort"],
        "RedEscortPanel",
        "resource/ui/objectivestatusescort.res",
    ),
    (
        &[],
        "HudKothTimeStatus",
        "resource/ui/hudobjectivekothtimepanel.res",
    ),
    (
        &["HudKothTimeStatus"],
        "BlueTimer",
        "resource/ui/hudobjectivetimepanel.res",
    ),
    (
        &["HudKothTimeStatus"],
        "RedTimer",
        "resource/ui/hudobjectivetimepanel.res",
    ),
    (&[], "HudTournament", "resource/ui/hudtournament.res"),
    (
        &[],
        "HudTournamentSetup",
        "resource/ui/hudtournamentsetup.res",
    ),
    (&[], "HudStopWatch", "resource/ui/hudstopwatch.res"),
    (
        &["HudStopWatch"],
        "ObjectiveStatusTimePanel",
        "resource/ui/hudobjectivetimepanel.res",
    ),
    // Mann vs. Machine.
    (
        &[],
        "HudMannVsMachineStatus",
        "resource/ui/hudmannvsmachinestatus.res",
    ),
    (
        &["HudMannVsMachineStatus"],
        "WaveStatusPanel",
        "resource/ui/wavestatuspanel.res",
    ),
    (
        &[],
        "CurrencyStatusPanel",
        "resource/ui/hudcurrencyaccount.res",
    ),
    // Arena.
    (
        &[],
        "HudArenaPlayerCount",
        "resource/ui/hudarenaplayercount.res",
    ),
    // PASS Time.
    (
        &["HudObjectiveStatus"],
        "HudPasstime",
        "resource/ui/hudpasstime.res",
    ),
    (
        &["HudObjectiveStatus", "HudPasstime"],
        "HudTeamScore",
        "resource/ui/hudpasstimeteamscore.res",
    ),
    (
        &["HudObjectiveStatus", "HudPasstime"],
        "HudPasstimeBallStatus",
        "resource/ui/hudpasstimeballstatus.res",
    ),
    // Halloween.
    (&[], "HudBossHealth", "resource/ui/hudbosshealth.res"),
    (&[], "HudSpellMenu", "resource/ui/hudspellselection.res"),
];

/// The list of an Engineer's buildings. The game stacks these itself.
const BUILDINGS: [&str; 4] = [
    "resource/ui/hud_obj_sentrygun.res",
    "resource/ui/hud_obj_dispenser.res",
    "resource/ui/hud_obj_tele_entrance.res",
    "resource/ui/hud_obj_tele_exit.res",
];

/// The file for a meter that only some weapons have.
pub const USUAL_METER: &str = "resource/ui/huditemeffectmeter.res";

fn make(scene: &mut Scene, files: &dyn Files, options: &Options, made: &[Made]) {
    for &(parent, name, file) in made {
        let parent = scene.find(parent).unwrap_or(Scene::ROOT);
        let panel = scene
            .child(parent, name)
            .unwrap_or_else(|| scene.add_panel(parent, name));
        if let Some(page) = sheet_page(scene, files, options, parent) {
            scene.hold(panel, page);
            sheet_tabs(scene, files, options, parent);
        }
        // The game carries on without a file, so one bad panel shouldn't hide
        // the rest.
        if let Ok(layout) = merge::load(files, file, options) {
            scene.apply(panel, layout);
        }
    }
}

/// Where a window with tabs puts each of its pages, if this is one. The
/// window's tab strip is its "Sheet", which says how tall the tabs are. Each
/// page fills the window under its title and tabs, wherever its own file says
/// it goes.
fn sheet_page(
    scene: &Scene,
    files: &dyn Files,
    options: &Options,
    window: PanelId,
) -> Option<Rect> {
    let sheet = scene.panel(scene.child(window, "Sheet")?);
    let number = |key: &str| sheet.setting(key).map_or(0, units::whole);
    let tabs = number("tabheight");
    if tabs == 0 {
        return None;
    }
    let scale = scene.scale();
    let frame = scene.panel(window);
    let setting = |key: &str| frame.setting(key);
    let area = frame.rect;
    // The window's title bar takes the top, unless it's turned off. Its
    // writing is never scaled with the screen.
    let title = if setting("settitlebarvisible").map_or(1, units::whole) == 0 {
        0
    } else {
        const INSET: i32 = 5;
        const BORDER: i32 = 7;
        let inset = INSET + setting("titletextinsetY").map_or(0, units::whole);
        let writing = setting("title_font")
            .and_then(|font| font_tall(files, options, font))
            .unwrap_or(0);
        scale.to_pixels(inset) + writing + scale.to_pixels(BORDER) + scale.to_pixels(1)
    };
    // The sides are kept clear by a few plain pixels, also never scaled.
    let side = setting("clientinsetx_override").map_or(5, units::whole);
    let top = title + scale.to_pixels(tabs) + scale.to_pixels(number("yoffset"));
    Some(Rect {
        x: side,
        y: top,
        width: area.width - 2 * side,
        height: area.height - title - scale.to_pixels(tabs),
    })
}

/// The items screen's heading. Away from a match there's nothing to say about
/// changes waiting for the next life, so its note is hidden and the heading
/// goes where the screen's file says it goes then.
fn loadout_labels(scene: &mut Scene) {
    let pages: Vec<PanelId> = scene
        .panels()
        .filter(|(_, p)| p.setting("selectlabely_default").is_some())
        .map(|(id, _)| id)
        .collect();
    let scale = scene.scale();
    for page in pages {
        let y = scene
            .panel(page)
            .setting("selectlabely_default")
            .map_or(0, units::whole);
        if let Some(label) = scene.child(page, "SelectLabel") {
            scene.fix(label, 0, scale.to_pixels(y));
        }
        if let Some(note) = scene.child(page, "LoadoutChangesLabel") {
            scene.panel_mut(note).visible = false;
        }
    }
}

/// The classes along the items screen, in the order the game puts them.
const CLASSES: [&str; 9] = [
    "scout",
    "soldier",
    "pyro",
    "demoman",
    "heavyweapons",
    "engineer",
    "medic",
    "sniper",
    "spy",
];

/// The game lines the class pictures up in a row across the middle of the
/// items screen, all at their smallest while no pointer is over them. Their
/// own files' places are ignored.
fn class_row(scene: &mut Scene) {
    let pages: Vec<PanelId> = scene
        .panels()
        .filter(|(_, p)| p.setting("class_ypos").is_some())
        .map(|(id, _)| id)
        .collect();
    let scale = scene.scale();
    for page in pages {
        let number =
            |key: &str| scale.to_pixels(scene.panel(page).setting(key).map_or(0, units::whole));
        let [top, gap, width, height] = [
            "class_ypos",
            "class_xdelta",
            "class_wide_min",
            "class_tall_min",
        ]
        .map(number);
        let count = CLASSES.len() as i32;
        let left = (scene.panel(page).rect.width - (width * count + gap * (count - 1))) / 2;
        for (i, name) in CLASSES.iter().enumerate() {
            if let Some(button) = scene.child(page, name) {
                let x = left + (width + gap) * i as i32;
                scene.fix(button, x, top);
                scene.resize(button, width, height);
            }
        }
    }
}

/// The names on each window's tabs, as the game's code gives them, and the
/// page each one opens.
const TABS: &[(&str, &[(&str, &str)])] = &[
    (
        "character_info",
        &[
            ("#Loadout", "CharInfoLoadoutSubPanel"),
            ("#Stats", "TFStatsSummary"),
        ],
    ),
    (
        "store_panel",
        &[
            ("#Store_Home", "StorePage"),
            ("#Store_Items", ""),
            ("#Store_Bundles", ""),
            ("#Store_Maps", ""),
        ],
    ),
];

/// Puts a window's tab strip under its title, and the tabs along its top,
/// with the first one open.
fn sheet_tabs(scene: &mut Scene, files: &dyn Files, options: &Options, window: PanelId) {
    let Some(sheet) = scene.child(window, "Sheet") else {
        return;
    };
    if scene.child(sheet, "Tab1").is_some() {
        return;
    }
    let Some(page) = sheet_page(scene, files, options, window) else {
        return;
    };
    let scale = scene.scale();
    let number = |key: &str| scene.panel(sheet).setting(key).map_or(0, units::whole);
    let [tabs, offset, indent, delta] =
        ["tabheight", "yoffset", "tabxindent", "tabxdelta"].map(|key| scale.to_pixels(number(key)));
    // The strip starts under the title, where the pages' tabs start.
    let top = page.y - tabs - offset;
    scene.fix(sheet, page.x, top);
    scene.resize(sheet, page.width, page.height + tabs);
    let name = scene.panel(window).name.clone();
    let Some(&(_, titles)) = TABS.iter().find(|(n, _)| name.eq_ignore_ascii_case(n)) else {
        return;
    };
    let style = scene.inner_block(sheet, "tabskv").cloned();
    let value = |key: &str| style.as_ref().and_then(|s| s.value(key)).map(str::to_owned);
    let font = value("font");
    // The writing on a tab isn't scaled with the screen.
    let inset = value("textinsetx").map_or(0, |v| units::whole(&v));
    let letters = font
        .as_deref()
        .and_then(|font| font_tall(files, options, font))
        .map_or(30, |tall| scale.to_pixels(tall));
    let mut x = indent;
    // The tab whose page is there is the one open.
    let shown = titles
        .iter()
        .position(|(_, page)| !page.is_empty() && scene.child(window, page).is_some())
        .unwrap_or(0);
    for (i, (title, _)) in titles.iter().enumerate() {
        let open = i == shown;
        let words = title
            .strip_prefix('#')
            .map_or(title.len(), |token| token.len().min(8));
        // Each tab is as wide as its name, with room either side. The
        // name's width is guessed from the font's height.
        let width = (words as f32 * letters as f32 * 0.62) as i32 + inset * 4;
        let tab = scene.add_panel(sheet, &format!("Tab{}", i + 1));
        let (y, height) = if open {
            (2 + offset, tabs - 1)
        } else {
            (4 + offset, tabs - 3)
        };
        scene.hold(
            tab,
            Rect {
                x,
                y,
                width,
                height,
            },
        );
        let panel = scene.panel_mut(tab);
        panel.control = Some("PageTab".to_owned());
        panel.given.words = Some((*title).to_owned());
        panel.given.font.clone_from(&font);
        panel.given.inset = Some(inset);
        panel.given.colour = value(if open {
            "selectedcolor"
        } else {
            "unselectedcolor"
        });
        panel.given.border = value(if open {
            "activeborder_override"
        } else {
            "normalborder_override"
        });
        x += width + 1 + delta;
    }
}

/// How tall the scheme makes a font, in pixels, when it isn't scaled with the
/// screen.
fn font_tall(files: &dyn Files, options: &Options, font: &str) -> Option<i32> {
    let scheme = merge::load(files, "resource/clientscheme.res", options).ok()?;
    let fonts = scheme
        .entries
        .iter()
        .find(|e| e.key.eq_ignore_ascii_case("Fonts"))?;
    let font = fonts.get(font)?;
    let first = font.entries().first()?;
    first.value("tall").map(units::whole)
}

/// Parts of the main HUD that only flash up when something happens, or that
/// the game moves into place itself.
const MOMENTARY: &[&[&str]] = &[
    &[
        "HudObjectiveStatus",
        "HudPasstime",
        "HudPasstimeBallStatus",
        "EventTitleLabel",
    ],
    &[
        "HudObjectiveStatus",
        "HudPasstime",
        "HudPasstimeBallStatus",
        "EventBonusLabel",
    ],
    &[
        "HudObjectiveStatus",
        "HudPasstime",
        "HudPasstimeBallStatus",
        "EventDetailLabel",
    ],
    &[
        "HudObjectiveStatus",
        "HudPasstime",
        "HudPasstimeBallStatus",
        "ProgressSelfPlayerIcon",
    ],
    &[
        "HudObjectiveStatus",
        "HudPasstime",
        "HudPasstimeBallStatus",
        "ProgressBallIcon",
    ],
];

/// Where PASS Time's player markers go. The game makes one for each player
/// and slides them along the bar.
const PASS_TIME_BALL: &[&str] = &["HudObjectiveStatus", "HudPasstime", "HudPasstimeBallStatus"];

/// The HUD players see in a match. `meter` is the file for the meter of
/// whatever the player is holding, such as [`USUAL_METER`].
pub fn main_hud(
    files: &dyn Files,
    screen: Screen,
    options: &Options,
    meter: &str,
) -> Result<Scene, NotFound> {
    main_hud_with(files, screen, options, meter, None)
}

/// Where Robot Destruction and Player Destruction put their score. Each map
/// names the file for it.
pub const DESTRUCTION: &[&str] = &["HudObjectiveStatus", "ObjectiveStatusRobotDestruction"];

/// The HUD players see in a match, as [`main_hud`], with the file that the
/// map gives for [`DESTRUCTION`], if it gives one.
pub fn main_hud_with(
    files: &dyn Files,
    screen: Screen,
    options: &Options,
    meter: &str,
    objective: Option<&str>,
) -> Result<Scene, NotFound> {
    let mut scene = Scene::new(screen);
    let layout = merge::load(files, "scripts/hudlayout.res", options)?;
    scene.apply(Scene::ROOT, layout);
    make(&mut scene, files, options, MAIN_HUD);
    // The line for typing and its button only show while someone types.
    for part in ["ChatInputLine", "ChatFiltersButton"] {
        if let Some(id) = scene.find(&["HudChat", part]) {
            scene.panel_mut(id).visible = false;
        }
    }
    if let Some(file) = objective {
        if let Ok(layout) = merge::load(files, file, options) {
            let [parent @ .., name] = DESTRUCTION else {
                unreachable!()
            };
            if let Some(parent) = scene.find(parent) {
                let panel = scene
                    .child(parent, name)
                    .unwrap_or_else(|| scene.add_panel(parent, name));
                scene.apply(panel, layout);
                // The game copies this for each robot; it isn't drawn itself.
                if let Some(template) = scene.child(panel, "robot_kv") {
                    scene.panel_mut(template).visible = false;
                }
            }
        }
    }
    // The game shows these only for a moment, when something happens.
    for path in MOMENTARY {
        if let Some(panel) = scene.find(path) {
            scene.panel_mut(panel).visible = false;
        }
    }
    if let Some(ball) = scene.find(PASS_TIME_BALL) {
        let markers: Vec<_> = scene
            .panels()
            .filter(|(_, p)| {
                p.parent == Some(ball) && p.name.to_ascii_lowercase().starts_with("playericon")
            })
            .map(|(id, _)| id)
            .collect();
        for id in markers {
            scene.panel_mut(id).visible = false;
        }
    }
    let meter =
        merge::load(files, meter, options).or_else(|_| merge::load(files, USUAL_METER, options));
    if let Ok(meter) = meter {
        let panel = scene
            .child(Scene::ROOT, "HudItemEffectMeter")
            .unwrap_or_else(|| scene.add_panel(Scene::ROOT, "HudItemEffectMeter"));
        scene.apply(panel, meter);
    }
    if let Some(list) = scene.child(Scene::ROOT, "BuildingStatus_Engineer") {
        let gap = scene.scale().to_pixels(9);
        let left = (9.0 * screen.width as f32 / 640.0) as i32;
        let mut top = gap;
        for file in BUILDINGS {
            let item = scene.add_panel(list, "BuildingStatusItem");
            if let Ok(layout) = merge::load(files, file, options) {
                scene.apply(item, layout);
            }
            scene.fix(item, left, top);
            top += scene.panel(item).rect.height;
        }
    }
    Ok(scene)
}

/// A screen that takes over for a while, like the scoreboard.
#[derive(Clone, Copy, Debug)]
pub struct Page {
    /// The panel that everything is in. Its file can give it another name.
    host: &'static str,
    /// Whether the main layout says where that panel goes.
    in_layout: bool,
    file: &'static str,
    inside: &'static [Made],
    /// Panels the game shows when this page is open, though their files hide
    /// them.
    opened: &'static [&'static [&'static str]],
    /// Panels the game hides on this page, though their files show them.
    closed: &'static [&'static [&'static str]],
    /// Slots for items that the game lays out itself, and the panel whose
    /// settings say where.
    grid: Option<(&'static [&'static str], Grid)>,
    /// Animations the game plays as the page opens. The page shows where they
    /// end.
    animations: &'static [&'static str],
}

/// The ways the game lays out slots for items.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Grid {
    /// A page of the backpack: ten across and five down.
    Backpack,
    /// What a class has on: weapons on the left, the rest beside them.
    Loadout,
    /// Items for sale, in rows.
    Store,
}

/// Who did how well, while holding Tab.
pub const SCOREBOARD: Page = Page {
    host: "scores",
    in_layout: false,
    file: "resource/ui/scoreboard.res",
    inside: &[],
    opened: &[],
    closed: &[],
    grid: None,
    animations: &[],
};
/// Picking a class.
pub const CLASS_SELECT: Page = Page {
    host: "class",
    in_layout: false,
    file: "resource/ui/classselection.res",
    inside: &[],
    opened: &[],
    closed: &[],
    grid: None,
    animations: &[],
};
/// Picking a team.
pub const TEAM_SELECT: Page = Page {
    host: "team",
    in_layout: false,
    file: "resource/ui/teammenu.res",
    inside: &[],
    opened: &[],
    closed: &[],
    grid: None,
    animations: &[],
};
/// Watching someone else play.
pub const SPECTATING: Page = Page {
    host: "specgui",
    in_layout: false,
    file: "resource/ui/spectator.res",
    inside: &[],
    opened: &[],
    closed: &[],
    grid: None,
    animations: &[],
};
/// Watching a tournament.
pub const TOURNAMENT: Page = Page {
    host: "specgui",
    in_layout: false,
    file: "resource/ui/spectatortournament.res",
    inside: &[(
        &["specgui", "playerpanels_kv"],
        "SpectatorGUIHealth",
        "resource/ui/spectatortournamentguihealth.res",
    )],
    opened: &[],
    closed: &[],
    grid: None,
    animations: &[],
};
/// The moment after dying.
pub const FREEZE_CAM: Page = Page {
    host: "FreezePanel",
    in_layout: true,
    file: "resource/ui/freezepanel_basic.res",
    inside: &[(
        &["FreezePanel", "FreezePanelBase"],
        "FreezePanelHealth",
        "resource/ui/freezepanelkillerhealth.res",
    )],
    opened: &[],
    closed: &[],
    grid: None,
    animations: &[],
};
/// The end of a round.
pub const ROUND_END: Page = Page {
    host: "WinPanel",
    in_layout: true,
    file: "resource/ui/winpanel.res",
    inside: &[],
    opened: &[],
    closed: &[],
    grid: None,
    animations: &[],
};

/// The items screen: what each class has on.
const LOADOUT: Made = (
    &["character_info"],
    "CharInfoLoadoutSubPanel",
    "resource/ui/charinfoloadoutsubpanel.res",
);
/// Where the items screen's own pages go.
const ITEMS_PAGE: &[&str] = &["character_info", "CharInfoLoadoutSubPanel"];

/// Picking a class to change what it has on.
pub const ITEMS: Page = Page {
    host: "character_info",
    in_layout: false,
    file: "resource/ui/charinfopanel.res",
    inside: &[LOADOUT],
    opened: &[ITEMS_PAGE],
    closed: &[],
    grid: None,
    animations: &[],
};
/// A player's own numbers, on the second tab of the items screen.
pub const STATS: Page = Page {
    host: "character_info",
    in_layout: false,
    file: "resource/ui/charinfopanel.res",
    inside: &[(
        &["character_info"],
        "TFStatsSummary",
        "resource/ui/statsummary_embedded.res",
    )],
    opened: &[&["character_info", "TFStatsSummary"]],
    closed: &[],
    grid: None,
    animations: &[],
};
/// What one class has on.
pub const CLASS_LOADOUT: Page = Page {
    host: "character_info",
    in_layout: false,
    file: "resource/ui/charinfopanel.res",
    inside: &[
        LOADOUT,
        (
            ITEMS_PAGE,
            "class_loadout_panel",
            "resource/ui/classloadoutpanel.res",
        ),
        (
            &[
                "character_info",
                "CharInfoLoadoutSubPanel",
                "class_loadout_panel",
            ],
            "loadout_preset_panel",
            "resource/ui/loadoutpresetpanel.res",
        ),
    ],
    opened: &[
        ITEMS_PAGE,
        &[
            "character_info",
            "CharInfoLoadoutSubPanel",
            "class_loadout_panel",
        ],
    ],
    closed: &[],
    grid: Some((
        &[
            "character_info",
            "CharInfoLoadoutSubPanel",
            "class_loadout_panel",
        ],
        Grid::Loadout,
    )),
    animations: &[],
};
/// Every item the player has.
pub const BACKPACK: Page = Page {
    host: "character_info",
    in_layout: false,
    file: "resource/ui/charinfopanel.res",
    inside: &[
        LOADOUT,
        (
            ITEMS_PAGE,
            "backpack_panel",
            "resource/ui/econ/backpackpanel.res",
        ),
    ],
    opened: &[
        ITEMS_PAGE,
        &[
            "character_info",
            "CharInfoLoadoutSubPanel",
            "backpack_panel",
        ],
    ],
    closed: &[],
    grid: Some((
        &[
            "character_info",
            "CharInfoLoadoutSubPanel",
            "backpack_panel",
        ],
        Grid::Backpack,
    )),
    animations: &[],
};
/// Making new items out of old ones.
pub const CRAFTING: Page = Page {
    host: "character_info",
    in_layout: false,
    file: "resource/ui/charinfopanel.res",
    inside: &[
        LOADOUT,
        (
            ITEMS_PAGE,
            "crafting_panel",
            "resource/ui/craftingpanel.res",
        ),
    ],
    opened: &[
        ITEMS_PAGE,
        &[
            "character_info",
            "CharInfoLoadoutSubPanel",
            "crafting_panel",
        ],
    ],
    closed: &[],
    grid: None,
    animations: &[],
};
/// The Mann Co. Store, on its first page.
pub const STORE: Page = Page {
    host: "store_panel",
    in_layout: false,
    file: "resource/ui/econ/store/v2/storepanel.res",
    inside: &[(
        &["store_panel"],
        "StorePage",
        "resource/ui/econ/store/v2/storehome_premium.res",
    )],
    opened: &[&["store_panel", "StorePage"]],
    closed: &[],
    grid: Some((&["store_panel", "StorePage"], Grid::Store)),
    animations: &[],
};

/// The buildings in the Engineer's build menu, each ready to build.
const BUILD_ITEMS: &[Made] = &[
    (
        &["HudMenuEngyBuild"],
        "active_item_1",
        "resource/ui/build_menu/sentry_active.res",
    ),
    (
        &["HudMenuEngyBuild"],
        "active_item_2",
        "resource/ui/build_menu/dispenser_active.res",
    ),
    (
        &["HudMenuEngyBuild"],
        "active_item_3",
        "resource/ui/build_menu/tele_entrance_active.res",
    ),
    (
        &["HudMenuEngyBuild"],
        "active_item_4",
        "resource/ui/build_menu/tele_exit_active.res",
    ),
];
const BUILD_SHOWN: &[&[&str]] = &[
    &["HudMenuEngyBuild"],
    &["HudMenuEngyBuild", "active_item_1"],
    &["HudMenuEngyBuild", "active_item_2"],
    &["HudMenuEngyBuild", "active_item_3"],
    &["HudMenuEngyBuild", "active_item_4"],
];
/// The buildings in the Engineer's destroy menu, each built.
const DESTROY_ITEMS: &[Made] = &[
    (
        &["HudMenuEngyDestroy"],
        "active_item_1",
        "resource/ui/destroy_menu/sentry_active.res",
    ),
    (
        &["HudMenuEngyDestroy"],
        "active_item_2",
        "resource/ui/destroy_menu/dispenser_active.res",
    ),
    (
        &["HudMenuEngyDestroy"],
        "active_item_3",
        "resource/ui/destroy_menu/tele_entrance_active.res",
    ),
    (
        &["HudMenuEngyDestroy"],
        "active_item_4",
        "resource/ui/destroy_menu/tele_exit_active.res",
    ),
];
const DESTROY_SHOWN: &[&[&str]] = &[
    &["HudMenuEngyDestroy"],
    &["HudMenuEngyDestroy", "active_item_1"],
    &["HudMenuEngyDestroy", "active_item_2"],
    &["HudMenuEngyDestroy", "active_item_3"],
    &["HudMenuEngyDestroy", "active_item_4"],
];
/// The classes in the Spy's disguise menu, as RED sees them.
const DISGUISE_ITEMS: &[Made] = &[
    (
        &["HudMenuSpyDisguise"],
        "class_item_red_1",
        "resource/ui/disguise_menu/scout_red.res",
    ),
    (
        &["HudMenuSpyDisguise"],
        "class_item_red_2",
        "resource/ui/disguise_menu/soldier_red.res",
    ),
    (
        &["HudMenuSpyDisguise"],
        "class_item_red_3",
        "resource/ui/disguise_menu/pyro_red.res",
    ),
    (
        &["HudMenuSpyDisguise"],
        "class_item_red_4",
        "resource/ui/disguise_menu/demoman_red.res",
    ),
    (
        &["HudMenuSpyDisguise"],
        "class_item_red_5",
        "resource/ui/disguise_menu/heavy_red.res",
    ),
    (
        &["HudMenuSpyDisguise"],
        "class_item_red_6",
        "resource/ui/disguise_menu/engineer_red.res",
    ),
    (
        &["HudMenuSpyDisguise"],
        "class_item_red_7",
        "resource/ui/disguise_menu/medic_red.res",
    ),
    (
        &["HudMenuSpyDisguise"],
        "class_item_red_8",
        "resource/ui/disguise_menu/sniper_red.res",
    ),
    (
        &["HudMenuSpyDisguise"],
        "class_item_red_9",
        "resource/ui/disguise_menu/spy_red.res",
    ),
];
const DISGUISE_SHOWN: &[&[&str]] = &[
    &["HudMenuSpyDisguise"],
    &["HudMenuSpyDisguise", "class_item_red_1"],
    &["HudMenuSpyDisguise", "class_item_red_2"],
    &["HudMenuSpyDisguise", "class_item_red_3"],
    &["HudMenuSpyDisguise", "class_item_red_4"],
    &["HudMenuSpyDisguise", "class_item_red_5"],
    &["HudMenuSpyDisguise", "class_item_red_6"],
    &["HudMenuSpyDisguise", "class_item_red_7"],
    &["HudMenuSpyDisguise", "class_item_red_8"],
    &["HudMenuSpyDisguise", "class_item_red_9"],
];

/// The Engineer's build menu.
pub const BUILD_MENU: Page = Page {
    host: "HudMenuEngyBuild",
    in_layout: true,
    file: "resource/ui/build_menu/hudmenuengybuild.res",
    inside: BUILD_ITEMS,
    opened: BUILD_SHOWN,
    closed: &[
        &["HudMenuEngyBuild", "already_built_item_1"],
        &["HudMenuEngyBuild", "already_built_item_2"],
        &["HudMenuEngyBuild", "already_built_item_3"],
        &["HudMenuEngyBuild", "already_built_item_4"],
        &["HudMenuEngyBuild", "cant_afford_item_1"],
        &["HudMenuEngyBuild", "cant_afford_item_2"],
        &["HudMenuEngyBuild", "cant_afford_item_3"],
        &["HudMenuEngyBuild", "cant_afford_item_4"],
        &["HudMenuEngyBuild", "unavailable_item_1"],
        &["HudMenuEngyBuild", "unavailable_item_2"],
        &["HudMenuEngyBuild", "unavailable_item_3"],
        &["HudMenuEngyBuild", "unavailable_item_4"],
    ],
    grid: None,
    animations: &[],
};
/// The Engineer's destroy menu.
pub const DESTROY_MENU: Page = Page {
    host: "HudMenuEngyDestroy",
    in_layout: true,
    file: "resource/ui/destroy_menu/hudmenuengydestroy.res",
    inside: DESTROY_ITEMS,
    opened: DESTROY_SHOWN,
    closed: &[
        &["HudMenuEngyDestroy", "inactive_item_1"],
        &["HudMenuEngyDestroy", "inactive_item_2"],
        &["HudMenuEngyDestroy", "inactive_item_3"],
        &["HudMenuEngyDestroy", "inactive_item_4"],
        &["HudMenuEngyDestroy", "unavailable_item_1"],
        &["HudMenuEngyDestroy", "unavailable_item_2"],
        &["HudMenuEngyDestroy", "unavailable_item_3"],
        &["HudMenuEngyDestroy", "unavailable_item_4"],
    ],
    grid: None,
    animations: &[],
};
/// The Spy's disguise menu.
pub const DISGUISE_MENU: Page = Page {
    host: "HudMenuSpyDisguise",
    in_layout: true,
    file: "resource/ui/disguise_menu/hudmenuspydisguise.res",
    inside: DISGUISE_ITEMS,
    opened: DISGUISE_SHOWN,
    closed: &[
        &["HudMenuSpyDisguise", "class_item_blue_1"],
        &["HudMenuSpyDisguise", "class_item_blue_2"],
        &["HudMenuSpyDisguise", "class_item_blue_3"],
        &["HudMenuSpyDisguise", "class_item_blue_4"],
        &["HudMenuSpyDisguise", "class_item_blue_5"],
        &["HudMenuSpyDisguise", "class_item_blue_6"],
        &["HudMenuSpyDisguise", "class_item_blue_7"],
        &["HudMenuSpyDisguise", "class_item_blue_8"],
        &["HudMenuSpyDisguise", "class_item_blue_9"],
    ],
    grid: None,
    animations: &[],
};
/// Picking a taunt.
pub const TAUNT_MENU: Page = Page {
    host: "HudMenuTauntSelection",
    in_layout: true,
    file: "resource/ui/hudmenutauntselection.res",
    inside: &[],
    opened: &[&["HudMenuTauntSelection"]],
    closed: &[],
    grid: None,
    animations: &[],
};
/// A vote that's going on.
pub const VOTE: Page = Page {
    host: "CHudVote",
    in_layout: true,
    file: "resource/ui/votehud.res",
    inside: &[],
    opened: &[&["CHudVote"], &["CHudVote", "VoteActive"]],
    closed: &[
        &["CHudVote", "VoteSetupDialog"],
        &["CHudVote", "VotePassed"],
        &["CHudVote", "VoteFailed"],
        &["CHudVote", "CallVoteFailed"],
    ],
    grid: None,
    animations: &[],
};
/// Before a match starts.
pub const WAITING: Page = Page {
    host: "WaitingForPlayersPanel",
    in_layout: true,
    file: "resource/ui/waitingforplayerspanel.res",
    inside: &[],
    opened: &[&["WaitingForPlayersPanel"]],
    closed: &[&["WaitingForPlayersPanel", "WaitingForPlayersEndingLabel"]],
    grid: None,
    animations: &[],
};
/// Sudden death.
pub const STALEMATE: Page = Page {
    host: "HudStalemate",
    in_layout: true,
    file: "resource/ui/hudstalemate.res",
    inside: &[],
    opened: &[&["HudStalemate"]],
    closed: &[],
    grid: None,
    animations: &[],
};
/// The teams swapping sides.
pub const TEAM_SWITCH: Page = Page {
    host: "HudTeamSwitch",
    in_layout: true,
    file: "resource/ui/hudteamswitch.res",
    inside: &[],
    opened: &[&["HudTeamSwitch"]],
    closed: &[],
    grid: None,
    animations: &[],
};
/// What a team has to do this round.
pub const TEAM_GOAL: Page = Page {
    host: "HudTeamGoal",
    in_layout: true,
    file: "resource/ui/hudteamgoal.res",
    inside: &[],
    opened: &[&["HudTeamGoal"]],
    closed: &[],
    grid: None,
    animations: &[],
};
/// The end of an official match.
pub const MATCH_SUMMARY: Page = Page {
    host: "MatchSummary",
    in_layout: false,
    file: "resource/ui/hudmatchsummary.res",
    inside: &[],
    opened: &[&["MatchSummary"]],
    closed: &[],
    grid: None,
    animations: &["HudMatchSummary_SlideInPanels"],
};

/// The map's name and goal, on joining.
pub const MAP_INFO: Page = Page {
    host: "mapinfo",
    in_layout: false,
    file: "resource/ui/mapinfomenu.res",
    inside: &[],
    opened: &[],
    closed: &[],
    grid: None,
    animations: &[],
};
/// A server's welcome message.
pub const SERVER_MESSAGE: Page = Page {
    host: "info",
    in_layout: false,
    file: "resource/ui/textwindow.res",
    inside: &[],
    opened: &[],
    closed: &[],
    grid: None,
    animations: &[],
};
/// The loading screen.
pub const LOADING: Page = Page {
    host: "TFStatsSummary",
    in_layout: false,
    file: "resource/ui/statsummary.res",
    inside: &[],
    opened: &[],
    closed: &[],
    grid: None,
    animations: &[],
};
/// TF2's advanced options.
pub const ADVANCED_OPTIONS: Page = Page {
    host: "TFAdvancedOptionsDialog",
    in_layout: false,
    file: "resource/ui/tfadvancedoptionsdialog.res",
    inside: &[],
    opened: &[],
    closed: &[],
    grid: None,
    animations: &[],
};
/// Trading with someone.
pub const TRADING: Page = Page {
    host: "trading_panel",
    in_layout: false,
    file: "resource/ui/econ/tradingpanel.res",
    inside: &[],
    opened: &[],
    closed: &[],
    grid: None,
    animations: &[],
};
/// A new item.
pub const NEW_ITEM: Page = Page {
    host: "item_pickup",
    in_layout: false,
    file: "resource/ui/econ/itempickuppanel.res",
    inside: &[],
    opened: &[],
    closed: &[],
    grid: None,
    animations: &[],
};
/// Picking an item for a slot.
pub const ITEM_PICKER: Page = Page {
    host: "ItemSelectionPanel",
    in_layout: false,
    file: "resource/ui/itemselectionpanel.res",
    inside: &[],
    opened: &[],
    closed: &[],
    grid: None,
    animations: &[],
};
/// The Contracker.
pub const CONTRACTS: Page = Page {
    host: "QuestMap",
    in_layout: false,
    file: "resource/ui/econ/questmappanel.res",
    inside: &[],
    opened: &[&["QuestMap"]],
    // A player who has been through the introduction sees the map.
    closed: &[&["QuestMap", "MainContainer", "MapAreaPanel", "Introduction"]],
    grid: None,
    animations: &["QuestMap_Start", "QuestMap_MapLoaded"],
};
impl Page {
    /// Puts the screen together.
    pub fn build(
        &self,
        files: &dyn Files,
        screen: Screen,
        options: &Options,
    ) -> Result<Scene, NotFound> {
        let mut scene = Scene::new(screen);
        self.build_into(&mut scene, files, options)?;
        Ok(scene)
    }

    /// Puts the screen together on top of what's already there.
    fn build_into(
        &self,
        scene: &mut Scene,
        files: &dyn Files,
        options: &Options,
    ) -> Result<(), NotFound> {
        if self.in_layout {
            let mut layout = merge::load(files, "scripts/hudlayout.res", options)?;
            // The rest of the HUD isn't part of this.
            layout
                .entries
                .retain(|entry| entry.key.eq_ignore_ascii_case(self.host));
            scene.apply(Scene::ROOT, layout);
        }
        let layout = merge::load(files, self.file, options)?;
        let host = scene.child(Scene::ROOT, self.host).unwrap_or_else(|| {
            let host = scene.add_panel(Scene::ROOT, self.host);
            scene.fill(host);
            host
        });
        scene.apply(host, layout);
        make(scene, files, options, self.inside);
        loadout_labels(scene);
        class_row(scene);
        let board = scene
            .panels()
            .find(|(_, p)| {
                p.control
                    .as_deref()
                    .is_some_and(|c| c.eq_ignore_ascii_case("CTFClientScoreBoardDialog"))
            })
            .map(|(id, _)| id);
        if let Some(board) = board {
            scoreboard_players(scene, files, options, board);
        }
        if let Some(map) = scene.find(&["QuestMap", "MainContainer", "MapAreaPanel"]) {
            contracker_map(scene, files, options, map);
        }
        if let Some(stats) = scene.find(&["character_info", "TFStatsSummary"]) {
            stats_parts(scene, files, options, stats);
        }
        for path in self.opened {
            if let Some(panel) = scene.find(path) {
                scene.show(panel);
            }
        }
        for path in self.closed {
            if let Some(panel) = scene.find(path) {
                scene.panel_mut(panel).visible = false;
            }
        }
        for event in self.animations {
            settle(scene, files, event);
        }
        if let Some((path, grid)) = self.grid {
            if let Some(host) = scene.find(path) {
                lay_out(scene, host, grid);
                if grid == Grid::Backpack {
                    backpack_parts(scene, host);
                }
                if grid == Grid::Loadout {
                    loadout_parts(scene, host);
                }
            }
        }
        // The game makes one of these for each player, in two rows.
        if let Some(card) = scene.child(host, "playerpanels_kv") {
            let number = |key| scene.panel(host).setting(key).map_or(0, units::whole);
            let scale = scene.scale();
            let x = scene.panel(Scene::ROOT).rect.width / 2
                + scale.to_pixels(number("team1_player_base_offset_x"));
            let y = scale.to_pixels(number("team1_player_base_y"));
            scene.fix(card, x, y);
            scene.show(card);
        }
        Ok(())
    }
}

/// The Contracker, open over the main menu.
pub fn contracts(files: &dyn Files, screen: Screen, options: &Options) -> Result<Scene, NotFound> {
    let mut scene = main_menu(files, screen, options)?;
    // The bar along the top goes away while it's open.
    if let Some(bar) = scene.child(Scene::ROOT, "MMDashboard") {
        scene.panel_mut(bar).visible = false;
    }
    CONTRACTS.build_into(&mut scene, files, options)?;
    Ok(scene)
}

/// How many pages of items the made-up backpack has.
const BACKPACK_PAGES: i32 = 36;

/// What the backpack's code fills in: its title and page number, the choices
/// shown in its two lists, and a button for each page.
fn backpack_parts(scene: &mut Scene, host: PanelId) {
    let blanks = &mut scene.panel_mut(host).given.blanks;
    blanks.push(("loadoutclass".to_owned(), "#BackpackTitle".to_owned()));
    blanks.push(("backpackpage".to_owned(), format!("1/{BACKPACK_PAGES}")));
    for (list, first) in [
        ("ShowRarityComboBox", "#TF_Backpack_ShowMarketableBorders"),
        ("SortByComboBox", "#Backpack_SortBy_Header"),
    ] {
        if let Some(list) = scene.child(host, list) {
            scene.panel_mut(list).given.words = Some(first.to_owned());
        }
    }
    let Some(template) = scene.inner_layout(host, "pagebuttons_kv") else {
        return;
    };
    let scale = scene.scale();
    let number = |key: &str| scene.panel(host).setting(key).map_or(0, units::whole);
    let per_row = number("page_button_per_row").max(1);
    let [y, across, down, tall, offcenter] = [
        "page_button_y",
        "page_button_x_delta",
        "page_button_y_delta",
        "page_button_height",
        "item_backpack_offcenter_x",
    ]
    .map(|key| scale.to_pixels(number(key)));
    // They share the width of the grid of items, in rows.
    let bar = 2 * offcenter.abs();
    let wide = (bar - (per_row - 1) * across) / per_row;
    let start = scene.panel(host).rect.width / 2 + offcenter;
    for i in 0..BACKPACK_PAGES {
        let page = scene.add_panel(host, &format!("page_{i}"));
        let (row, column) = (i / per_row, i % per_row);
        scene.hold(
            page,
            Rect {
                x: start + column * (wide + across),
                y: y + row * (tall + down),
                width: wide,
                height: tall,
            },
        );
        scene.apply_as(page, template.clone(), "pagebuttons_kv");
        let panel = scene.panel_mut(page);
        panel.visible = true;
        panel
            .given
            .blanks
            .push(("page".to_owned(), (i + 1).to_string()));
        // Only pages with new items in them say so.
        if let Some(new) = scene.child(page, "New") {
            scene.panel_mut(new).visible = false;
        }
        // The page that's open has an orange button.
        if let Some(button) = scene.child(page, "Button").filter(|_| i == 0) {
            scene.panel_mut(button).given.fill = Some([145, 73, 59, 255]);
        }
    }
}

/// What a class's loadout page shows that its code decides: which class it
/// is, the buttons for its pages and team, the four sets of items, and what
/// its items do. Its taunts page is closed.
fn loadout_parts(scene: &mut Scene, host: PanelId) {
    let scale = scene.scale();
    scene
        .panel_mut(host)
        .given
        .blanks
        .push(("loadoutclass".to_owned(), "#TF_Scout".to_owned()));
    for name in ["TauntCaratLabel", "TauntLabel", "TauntHintLabel"] {
        if let Some(label) = scene.child(host, name) {
            scene.panel_mut(label).visible = false;
        }
    }
    if let Some(label) = scene.child(host, "PassiveAttribsLabel") {
        let panel = scene.panel_mut(label);
        panel.visible = true;
        panel.given.words = Some("Current on-wearer attributes:\nNone".to_owned());
    }
    let Some(slot) = scene.child(host, "modelpanels_kv") else {
        return;
    };
    let first = scene.panel(slot).rect;
    // The page buttons go down beside the first column of items, then one
    // for each team, which only the code makes.
    let side = scale.to_pixels(25);
    let step = side + scale.to_pixels(2);
    let x = first.x + first.width + scale.to_pixels(4) - 1;
    let buttons = [
        ("CharacterLoadoutButton", None),
        ("TauntLoadoutButton", None),
        ("RedTeamButton", Some(("R", "HUDRedTeamSolid"))),
        ("BlueTeamButton", Some(("B", "HUDBlueTeamSolid"))),
    ];
    for (i, (name, made)) in buttons.into_iter().enumerate() {
        let button = match made {
            None => match scene.child(host, name) {
                Some(button) => button,
                None => continue,
            },
            Some((letter, colour)) => {
                let button = scene.add_panel(host, name);
                let panel = scene.panel_mut(button);
                panel.control = Some("CExButton".to_owned());
                panel.given.words = Some(letter.to_owned());
                panel.given.font = Some("HudFontMediumBold".to_owned());
                panel.given.colour = Some(colour.to_owned());
                panel.given.paint = Some("Button.BgColor".to_owned());
                button
            }
        };
        scene.hold(
            button,
            Rect {
                x,
                y: first.y + step * i as i32,
                width: side,
                height: side,
            },
        );
        scene.panel_mut(button).visible = true;
    }
    // The items page is the one open.
    if let Some(button) = scene.child(host, "CharacterLoadoutButton") {
        scene.panel_mut(button).given.paint = Some("Econ.Button.PresetDefaultColorBg".to_owned());
    }
    preset_buttons(scene, host, first.y);
}

/// The buttons for a class's four sets of items, side by side in the middle
/// of the page, with the first set in use.
fn preset_buttons(scene: &mut Scene, host: PanelId, y: i32) {
    let Some(presets) = scene.child(host, "loadout_preset_panel") else {
        return;
    };
    let Some(template) = scene.inner_layout(presets, "presetbutton_kv") else {
        return;
    };
    let scale = scene.scale();
    let screen = scene.panel(Scene::ROOT).rect.width;
    let wide = scene.panel(presets).rect.width;
    scene.fix(presets, (screen - wide) / 2, y);
    // Gaps between them are measured across the screen, not down it.
    let gap = (2.0 * screen as f32 / 640.0) as i32;
    for i in 0..4 {
        let button = scene.add_panel(presets, &format!("LoadPresetButton{i}"));
        scene.apply_as(button, template.clone(), "presetbutton_kv");
        let size = scene.panel(button).rect;
        let (width, height) = if size.width > 0 {
            (size.width, size.height)
        } else {
            (scale.to_pixels(25), scale.to_pixels(25))
        };
        let start = (wide - 4 * (width + gap)) / 2;
        scene.hold(
            button,
            Rect {
                x: start + i * (width + gap),
                y: 0,
                width,
                height,
            },
        );
        let panel = scene.panel_mut(button);
        panel.visible = true;
        panel.control = Some("CExButton".to_owned());
        panel.given.words = Some(format!("#TF_ItemPresetName{i}"));
        let loaded = i == 0;
        panel.given.paint = Some(
            if loaded {
                "Econ.Button.PresetDefaultColorBg"
            } else {
                "Button.BgColor"
            }
            .to_owned(),
        );
        panel.given.colour = Some(
            if loaded {
                "Econ.Button.PresetDefaultColorFg"
            } else {
                "Button.TextColor"
            }
            .to_owned(),
        );
    }
}

/// Made-up numbers for the stats page, one row for each class: the most
/// points in a life, and seconds played.
const STATS_SAMPLE: [(&str, i32, i32); 9] = [
    ("#TF_Class_Name_Scout", 38, 41_220),
    ("#TF_Class_Name_Soldier", 52, 96_310),
    ("#TF_Class_Name_Pyro", 31, 22_870),
    ("#TF_Class_Name_Demoman", 44, 58_400),
    ("#TF_Class_Name_HWGuy", 36, 30_090),
    ("#TF_Class_Name_Engineer", 61, 47_760),
    ("#TF_Class_Name_Medic", 73, 120_540),
    ("#TF_Class_Name_Sniper", 29, 18_330),
    ("#TF_Class_Name_Spy", 34, 26_910),
];

/// The records the stats page lists for any class, with made-up values.
const RECORDS: [(&str, &str); 15] = [
    ("#TF_ClassRecord_MostPoints", "73"),
    ("#TF_ClassRecord_MostKills", "41"),
    ("#TF_ClassRecord_MostAssists", "38"),
    ("#TF_ClassRecord_MostCaptures", "6"),
    ("#TF_ClassRecord_MostDefenses", "12"),
    ("#TF_ClassRecord_MostDamage", "9840"),
    ("#TF_ClassRecord_MostDestruction", "9"),
    ("#TF_ClassRecord_MostDominations", "4"),
    ("#TF_ClassRecord_LongestLife", "14:52"),
    ("#TF_ClassRecord_MostHealing", "11320"),
    ("#TF_ClassRecord_MostInvulns", "8"),
    ("#TF_ClassRecord_MostSentryKills", "27"),
    ("#TF_ClassRecord_MostTeleports", "33"),
    ("#TF_ClassRecord_MostHeadshots", "19"),
    ("#TF_ClassRecord_MostBackstabs", "15"),
];

/// Time played, the way the stats page writes it.
fn clock(seconds: i32) -> String {
    let (hours, minutes, seconds) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes}:{seconds:02}")
    }
}

/// What the stats page's code fills in: the class names, two bar charts
/// with their numbers beside each bar, and a list of records. It's the
/// version with lists to choose what's shown.
fn stats_parts(scene: &mut Scene, files: &dyn Files, options: &Options, host: PanelId) {
    let scale = scene.scale();
    let Some(data) = scene.child(host, "StatData") else {
        return;
    };
    for (name, shown) in [
        ("NonInteractiveHeaders", false),
        ("InteractiveHeaders", true),
    ] {
        if let Some(headers) = scene.child(data, name) {
            scene.panel_mut(headers).visible = shown;
        }
    }
    if let Some(headers) = scene.child(data, "InteractiveHeaders") {
        for (list, first) in [
            ("BarChartComboA", "#StatSummary_StatTitle_MostPoints"),
            ("BarChartComboB", "#StatSummary_StatTitle_TotalPlaytime"),
            ("ClassCombo", "#StatSummary_Label_AsAnyClass"),
        ] {
            if let Some(list) = scene.child(headers, list) {
                scene.panel_mut(list).given.words = Some(first.to_owned());
            }
        }
    }
    let mut blanks = Vec::new();
    let mut talls: std::collections::HashMap<String, i32> = std::collections::HashMap::new();
    let most = STATS_SAMPLE.iter().map(|s| s.1).max().unwrap_or(1).max(1);
    let longest = STATS_SAMPLE.iter().map(|s| s.2).max().unwrap_or(1).max(1);
    // How long the numbers are, guessed from their font.
    let spacing = scale.to_pixels(4).max(4);
    for (i, &(class, points, seconds)) in STATS_SAMPLE.iter().enumerate() {
        let n = i + 1;
        blanks.push((format!("class{n}"), class.to_owned()));
        for (side, value, max, words) in [
            ("A", points, most, points.to_string()),
            ("B", seconds, longest, clock(seconds)),
        ] {
            let (Some(bar), Some(label)) = (
                scene.child(data, &format!("ClassBar{n}{side}")),
                scene.child(data, &format!("ClassBarLabel{n}{side}")),
            ) else {
                continue;
            };
            let full = scene.panel(bar).rect;
            let width = ((value as f32 / max as f32) * full.width as f32).max(1.0) as i32;
            // Reading the scheme is slow, so each font is looked up once.
            let font = scene
                .panel(label)
                .setting("font")
                .unwrap_or_default()
                .to_owned();
            let tall = *talls
                .entry(font.clone())
                .or_insert_with(|| font_tall(files, options, &font).unwrap_or(10));
            let letters = (words.len() as f32 * tall as f32 * 0.55) as i32;
            let label_y = scene.panel(label).rect.y;
            let fits = width + letters + spacing <= full.width;
            let (bar_x, label_x) = if side == "B" {
                let x = full.x;
                (
                    x,
                    if fits {
                        x + width + spacing
                    } else {
                        x + width - letters - spacing
                    },
                )
            } else {
                let x = full.x + full.width - width;
                (
                    x,
                    if fits {
                        x - letters - spacing
                    } else {
                        x + spacing
                    },
                )
            };
            scene.hold(
                bar,
                Rect {
                    x: bar_x,
                    y: full.y,
                    width,
                    height: full.height,
                },
            );
            scene.fix(label, label_x, label_y);
            blanks.push((format!("classbarlabel{n}{side}"), words));
        }
    }
    for (i, (label, value)) in RECORDS.iter().enumerate() {
        let n = i + 1;
        blanks.push((format!("classrecord{n}label"), (*label).to_owned()));
        blanks.push((format!("classrecord{n}value"), (*value).to_owned()));
    }
    blanks.push(("tiptext".to_owned(), "#Tip_1_1".to_owned()));
    scene.panel_mut(host).given.blanks.extend(blanks);
}

/// The top of the Contracker's map, which the game's code fills in: its
/// background, its name, and a link to each area under it. Where the links
/// go comes from the game's list of areas, in units across from the middle
/// of the screen and down from its top.
const CONTRACKER_LINKS: [(&str, i32, i32, i32, i32); 2] = [
    ("mercenary_park", -119, 198, 108, 0),
    ("pyroland", 56, 198, 18, 0),
];

fn contracker_map(scene: &mut Scene, files: &dyn Files, options: &Options, map: PanelId) {
    let Ok(layout) = merge::load(
        files,
        "resource/ui/quests/cyoa/regions/region_overworld.res",
        options,
    ) else {
        return;
    };
    // The code makes these before reading the file.
    let region = scene.add_panel(map, "Region");
    let zoom = scene.add_panel(region, "ZoomPanel");
    scene.add_panel(zoom, "PathsPanel");
    scene.apply(region, layout);
    scene.panel_mut(region).visible = true;
    scene
        .panel_mut(region)
        .given
        .blanks
        .push(("region_name".to_owned(), ".\\root".to_owned()));
    // The name lights up once the map has zoomed in.
    if let Some(name) = scene.child(region, "RegionName") {
        scene.panel_mut(name).given.colour = Some("QuestMap_ActiveOrange".to_owned());
    }
    // The area's own pictures are drawn zoomed in, about the middle.
    let factor = scene
        .panel(zoom)
        .setting("zoom")
        .and_then(|z| z.trim().parse::<f32>().ok())
        .unwrap_or(1.0);
    let pictures: Vec<PanelId> = scene
        .panels()
        .filter(|(_, p)| p.parent == Some(zoom) && p.control.is_some())
        .map(|(id, _)| id)
        .collect();
    let area = scene.panel(zoom).rect;
    let (cx, cy) = (area.width as f32 / 2.0, area.height as f32 / 2.0);
    for id in pictures {
        let r = scene.panel(id).rect;
        let (w, h) = (r.width as f32 * factor, r.height as f32 * factor);
        let mx = cx + (r.x as f32 + r.width as f32 / 2.0 - cx) * factor;
        let my = cy + (r.y as f32 + r.height as f32 / 2.0 - cy) * factor;
        scene.hold(
            id,
            Rect {
                x: (mx - w / 2.0) as i32,
                y: (my - h / 2.0) as i32,
                width: w as i32,
                height: h as i32,
            },
        );
    }
    // The code draws a faint grid behind it all, as zoomed in as the
    // pictures and lined up on the middle.
    if let Some(paths) = scene.child(zoom, "PathsPanel") {
        let (w, h) = (area.width as f32, area.height as f32);
        let span = w / 30.0 * factor;
        let thick = 2;
        let mut lines = Vec::new();
        if span >= 4.0 {
            let first = (w / 2.0) % span;
            let mut x = first;
            while x < w {
                lines.push(Rect {
                    x: x as i32 - thick / 2,
                    y: 0,
                    width: thick,
                    height: area.height,
                });
                x += span;
            }
            let top = h / 2.0 - h * factor / 2.0;
            let mut y = top.rem_euclid(span);
            while y < h {
                lines.push(Rect {
                    x: 0,
                    y: y as i32 - thick / 2,
                    width: area.width,
                    height: thick,
                });
                y += span;
            }
        }
        for (i, rect) in lines.into_iter().enumerate() {
            let line = scene.add_panel(paths, &format!("GridLine{i}"));
            scene.hold(line, rect);
            scene.panel_mut(line).given.fill = Some([255, 255, 255, 10]);
        }
    }
    // There's nowhere further out to go back to.
    if let Some(back) = scene.child(region, "ReturnButton") {
        scene.panel_mut(back).visible = false;
    }
    // The map is the page open, so its button is lit.
    if let Some(container) = scene.panel(map).parent {
        if let Some(button) = scene.child(container, "MapButton") {
            let lit = scene
                .panel(button)
                .setting("image_selected")
                .map(str::to_owned);
            if let (Some(lit), Some(picture)) = (lit, scene.child(button, "SubImage")) {
                scene.panel_mut(picture).given.picture = Some(lit);
            }
        }
    }
    // Stars only count in some areas.
    if let Some(status) = scene.child(map, "GlobalStatus") {
        for part in [
            "StarsAvailableTooltip",
            "AvailableStarsImage",
            "AvailableStarsLabel",
            "TotalStarsTooltip",
            "TotalStarsImage",
            "TotalStarsLabel",
        ] {
            if let Some(id) = scene.child(status, part) {
                scene.panel_mut(id).visible = false;
            }
        }
        scene
            .panel_mut(status)
            .given
            .blanks
            .push(("reward_credits".to_owned(), ": 0".to_owned()));
    }
    let Ok(link_layout) = merge::load(
        files,
        "resource/ui/quests/cyoa/questmapregionlink.res",
        options,
    ) else {
        return;
    };
    let scale = scene.scale();
    let screen = scene.panel(Scene::ROOT).rect.width;
    let inside = scene.screen_rect(zoom);
    for (i, &(name, across, down, done, open)) in CONTRACKER_LINKS.iter().enumerate() {
        let link = scene.add_panel(zoom, &format!("Link{i}"));
        scene.apply_as(link, link_layout.clone(), "Link");
        let x = screen / 2 + scale.to_pixels(across) - inside.x;
        let y = scale.to_pixels(down) - inside.y;
        scene.fix(link, x, y);
        let panel = scene.panel_mut(link);
        panel.visible = true;
        panel.given.blanks.extend([
            ("link_region_name".to_owned(), name.to_owned()),
            ("completed".to_owned(), format!("Completed: {done}")),
            ("available".to_owned(), format!("Available: {open}")),
        ]);
        // Only an area with a contract on the go says so, and only one
        // with contracts to start is lit up.
        if let Some(active) = scene.child(link, "ActiveLabel") {
            scene.panel_mut(active).visible = false;
        }
        // The line under the name is as long as the name, but no shorter
        // than 80 units. The name's width is guessed from its font.
        if let Some(line) = scene.child(link, "WhiteLine") {
            let tall = scene
                .child(link, "LinkRegionNameButton")
                .and_then(|b| scene.panel(b).setting("font").map(str::to_owned))
                .and_then(|font| font_tall(files, options, &font))
                .unwrap_or(10);
            let letters = name.len() as f32 * tall as f32 * 0.62;
            let width = scale.to_pixels((letters.round() as i32).max(80));
            let height = scene.panel(line).rect.height;
            scene.resize(line, width, height);
        }
        if let Some(icon) = scene.child(link, "RegionIcon") {
            let colour = if open > 0 {
                "QuestMap_ActiveOrange"
            } else {
                "QuestMap_InactiveGrey"
            };
            scene.panel_mut(icon).given.tint = Some(colour.to_owned());
        }
    }
}

/// Made-up players for the scoreboard: name, class, score, and how good
/// their connection is, from 0 (best) to 3. Each team is sorted by score.
const BLU_PLAYERS: [(&str, &str, i32, usize); 12] = [
    ("Jeremy", "scout", 41, 0),
    ("Jane Doe", "soldier", 37, 1),
    ("Dell Conagher", "engineer", 33, 0),
    ("Mikhail", "heavy", 29, 1),
    ("Ludwig", "medic", 27, 0),
    ("Mundy", "sniper", 22, 2),
    ("Tavish DeGroot", "demo", 18, 0),
    ("Mr. Mumbles", "pyro", 15, 1),
    ("Gentleman Spy", "spy", 12, 3),
    ("Saxton Hale", "soldier", 9, 0),
    ("Merasmus", "demo", 6, 2),
    ("Miss Pauling", "scout", 3, 1),
];
const RED_PLAYERS: [(&str, &str, i32, usize); 12] = [
    ("Gray Mann", "spy", 44, 1),
    ("Blutarch", "soldier", 35, 0),
    ("Redmond", "heavy", 31, 0),
    ("Zepheniah", "engineer", 28, 2),
    ("Bidwell", "medic", 24, 0),
    ("Barnabus", "pyro", 21, 1),
    ("Archimedes", "medic", 17, 0),
    ("Radigan", "demo", 14, 3),
    ("Elizabeth", "sniper", 11, 0),
    ("Gargoyle", "scout", 8, 1),
    ("Mann Bot", "heavy", 5, 2),
    ("Bombinomicon", "scout", 2, 0),
];
const PINGS: [&str; 4] = ["low", "med", "high", "very_high"];

/// Fills each team's list on the scoreboard with made-up players, laid out
/// the way the game's list does it: a row of column names, then a row for
/// each player, in columns as wide as the scoreboard's file says.
fn scoreboard_players(scene: &mut Scene, files: &dyn Files, options: &Options, board: PanelId) {
    let scale = scene.scale();
    let number = |scene: &Scene, key: &str, usual: i32| {
        scale.to_pixels(scene.panel(board).setting(key).map_or(usual, units::whole))
    };
    let [medal, avatar, spacer, name, streak, streak_image, nemesis, score, class, ping] = [
        ("medal_column_width", 15),
        ("avatar_width", 0),
        ("spacer", 5),
        ("name_width", 0),
        ("killstreak_width", 20),
        ("killstreak_image_width", 20),
        ("nemesis_width", 20),
        ("score_width", 0),
        ("class_width", 0),
        ("ping_width", 0),
    ]
    .map(|(key, usual)| number(scene, key, usual));
    // Lines in the list are never scaled.
    const INDENT: i32 = 6;
    let header_font = font_tall(files, options, "DefaultVerySmall").unwrap_or(12);
    let header_tall = scale.to_pixels(header_font) + 7;
    let icon = scale.to_pixels(13);
    for (list_name, players, colour) in [
        ("BluePlayerList", &BLU_PLAYERS, "TeamBlue"),
        ("RedPlayerList", &RED_PLAYERS, "TeamRed"),
    ] {
        let Some(list) = scene.child(board, list_name) else {
            continue;
        };
        let p = scene.panel(list);
        if !p.visible {
            continue;
        }
        let area = p.rect;
        let setting = |key: &str, usual: i32| {
            let value = p.setting(key).map_or(0, units::whole);
            scale.to_pixels(if value == 0 { usual } else { value })
        };
        let (line, gap) = (setting("linespacing", 20), {
            let value = p.setting("linegap").map_or(0, units::whole);
            scale.to_pixels(value)
        });
        let (x, wide) = (5, area.width - 10);
        let extra = area.width
            - medal
            - avatar
            - spacer
            - name
            - streak
            - streak_image
            - 2 * nemesis
            - score
            - class
            - ping
            - spacer
            - 2 * INDENT;
        // Where each column starts, along a row.
        let columns = [
            medal,
            avatar,
            spacer,
            name + extra,
            streak,
            streak_image,
            nemesis,
            nemesis,
            score,
            class,
            ping,
        ];
        let mut starts = [0; 11];
        let mut at = 0;
        for (i, width) in columns.iter().enumerate() {
            starts[i] = at;
            at += width;
        }
        let text = |scene: &mut Scene,
                    parent,
                    label: &str,
                    rect: Rect,
                    words: &str,
                    font: &str,
                    colour: &str,
                    align: &str| {
            let id = scene.add_panel(parent, label);
            scene.hold(id, rect);
            let panel = scene.panel_mut(id);
            panel.control = Some("Label".to_owned());
            panel.given.words = Some(words.to_owned());
            panel.given.font = Some(font.to_owned());
            panel.given.colour = Some(colour.to_owned());
            panel.given.align = Some(align.to_owned());
        };
        // The row of column names.
        let header = scene.add_panel(list, "SectionHeader");
        scene.hold(
            header,
            Rect {
                x,
                y: 5,
                width: wide,
                height: header_tall,
            },
        );
        let head = |i: usize| Rect {
            x: starts[i] + INDENT,
            y: 0,
            width: columns[i] - INDENT,
            height: header_tall,
        };
        let heading = "SectionedListPanel.HeaderTextColor";
        text(
            scene,
            header,
            "NameHeader",
            head(3),
            "#TF_Scoreboard_Name",
            "DefaultVerySmall",
            heading,
            "west",
        );
        text(
            scene,
            header,
            "ScoreHeader",
            head(8),
            "#TF_Scoreboard_Score",
            "DefaultVerySmall",
            heading,
            "east",
        );
        let divider = scene.add_panel(header, "Divider");
        scene.hold(
            divider,
            Rect {
                x: 0,
                y: header_tall - 1,
                width: wide,
                height: 1,
            },
        );
        scene.panel_mut(divider).given.paint = Some("SectionedListPanel.DividerColor".to_owned());
        let mut y = 5 + header_tall;
        for (n, &(who, what, points, lag)) in players.iter().enumerate() {
            // Rows past the bottom are scrolled out of sight.
            if y + line > area.height {
                break;
            }
            let row = scene.add_panel(list, &format!("Player{n}"));
            scene.hold(
                row,
                Rect {
                    x,
                    y,
                    width: wide,
                    height: line,
                },
            );
            scene.panel_mut(row).given.fill = Some([0, 0, 0, 80]);
            let cell = |i: usize| Rect {
                x: starts[i] + INDENT,
                y: 0,
                width: (columns[i] - INDENT).max(1),
                height: line,
            };
            let picture = |scene: &mut Scene, label: &str, rect: Rect, image: String| {
                let id = scene.add_panel(row, label);
                scene.hold(id, rect);
                let panel = scene.panel_mut(id);
                panel.control = Some("ImagePanel".to_owned());
                panel.given.picture = Some(image);
            };
            if avatar > 0 {
                let side = avatar.min(line);
                let rect = Rect {
                    x: starts[1],
                    y: (line - side) / 2,
                    width: side,
                    height: side,
                };
                let team = if colour == "TeamRed" { "red" } else { "blue" };
                // The pictures of a class's face spell the Engineer short.
                let face = if what == "engineer" { "engi" } else { what };
                picture(scene, "Avatar", rect, format!("../hud/class_{face}{team}"));
            }
            text(scene, row, "Name", cell(3), who, "Default", colour, "west");
            text(
                scene,
                row,
                "Score",
                cell(8),
                &points.to_string(),
                "Default",
                colour,
                "east",
            );
            let icon_at = |i: usize| Rect {
                x: starts[i] + columns[i] - icon,
                y: (line - icon) / 2,
                width: icon,
                height: icon,
            };
            // Only the player's own team shows its classes.
            if colour == "TeamBlue" {
                picture(
                    scene,
                    "Class",
                    icon_at(9),
                    format!("../hud/leaderboard_class_{what}"),
                );
            }
            picture(
                scene,
                "Ping",
                icon_at(10),
                format!("../hud/scoreboard_ping_{}", PINGS[lag]),
            );
            y += line + gap;
        }
    }
}

/// Puts panels where an animation leaves them.
fn settle(scene: &mut Scene, files: &dyn Files, event: &str) {
    let scale = scene.scale();
    for change in animations::changes(files, event) {
        let found: Vec<PanelId> = scene
            .panels()
            .filter(|(_, p)| p.name.eq_ignore_ascii_case(&change.panel))
            .map(|(id, _)| id)
            .collect();
        for id in found {
            let space = scene
                .panel(id)
                .parent
                .map_or(scene.panel(Scene::ROOT).rect, |parent| {
                    scene.panel(parent).rect
                });
            let rect = scene.panel(id).rect;
            match change.property.as_str() {
                "xpos" => {
                    let x = units::position(&change.value, rect.width, space.width, scale);
                    scene.fix(id, x, rect.y);
                }
                "ypos" => {
                    let y = units::position(&change.value, rect.height, space.height, scale);
                    scene.fix(id, rect.x, y);
                }
                "wide" | "tall" => {
                    let (w, h) = if change.property == "wide" {
                        (Some(change.value.as_str()), None)
                    } else {
                        (None, Some(change.value.as_str()))
                    };
                    let (width, height) = units::size(
                        w,
                        h,
                        (rect.width, rect.height),
                        units::Space {
                            width: space.width,
                            height: space.height,
                        },
                        scale,
                    );
                    scene.panel_mut(id).rect.width = width;
                    scene.panel_mut(id).rect.height = height;
                }
                // Something left all but see-through counts as hidden.
                "alpha" => {
                    scene.panel_mut(id).visible = units::whole(&change.value) >= 32;
                }
                "visible" => {
                    scene.panel_mut(id).visible = units::whole(&change.value) != 0;
                }
                _ => {}
            }
        }
    }
}

/// Puts the slots for items where the game would. The first slot is the
/// panel the files describe; the rest are copies of it.
fn lay_out(scene: &mut Scene, host: PanelId, grid: Grid) {
    let Some(slot) = scene.child(host, "modelpanels_kv") else {
        return;
    };
    let scale = scene.scale();
    let number =
        |key: &str| scale.to_pixels(scene.panel(host).setting(key).map_or(0, units::whole));
    let count = |key: &str, usual: i32| {
        scene
            .panel(host)
            .setting(key)
            .map_or(usual, units::whole)
            .max(1)
    };
    let middle = scene.panel(host).rect.width / 2;
    let Rect { width, height, .. } = scene.panel(slot).rect;
    let places: Vec<(i32, i32)> = match grid {
        Grid::Backpack => {
            let (left, top) = (
                middle + number("item_backpack_offcenter_x"),
                number("item_ypos"),
            );
            let (across, down) = (
                number("item_backpack_xdelta"),
                number("item_backpack_ydelta"),
            );
            (0..50)
                .map(|i| {
                    let (column, row) = (i % 10, i / 10);
                    (
                        left + column * (width + across),
                        top + row * (height + down),
                    )
                })
                .collect()
        }
        Grid::Store => {
            let columns = count("item_columns", 4);
            let left = number("item_xpos") + middle + number("item_offcenter_x");
            let top = number("item_ypos");
            let (across, down) = (number("item_xdelta"), number("item_ydelta"));
            (0..count("item_panels", 12))
                .map(|i| {
                    let (column, row) = (i % columns, i / columns);
                    (
                        left + column * (width + across),
                        top + row * (height + down),
                    )
                })
                .collect()
        }
        Grid::Loadout => {
            // Weapons in the first column, then hats and the action item.
            // Taunts go in a third column, 200 real pixels further on, but
            // most classes show only these two.
            let (first, second) = (
                number("item_xpos_offcenter_a"),
                number("item_xpos_offcenter_b"),
            );
            let (top, step) = (number("item_ypos"), number("item_ydelta"));
            [(0, 0), (0, 1), (0, 2), (1, 0), (1, 1), (1, 2), (1, 3)]
                .iter()
                .map(|&(column, row)| {
                    let offset = if column == 0 {
                        first
                    } else {
                        second + (column - 1) * 200
                    };
                    (middle + offset, top + step * row)
                })
                .collect()
        }
    };
    let Some((&(x, y), rest)) = places.split_first() else {
        return;
    };
    scene.fix(slot, x, y);
    scene.show(slot);
    for &(x, y) in rest {
        scene.repeat(slot, x, y);
    }
}

/// The main menu, which is also the pause menu.
pub fn main_menu(files: &dyn Files, screen: Screen, options: &Options) -> Result<Scene, NotFound> {
    let mut options = options.clone();
    let wide = screen.width as f32 / screen.height as f32 >= 1.6;
    options
        .conditions
        .push(if wide { "if_wider" } else { "if_taller" }.to_owned());
    let mut scene = Scene::new(screen);
    let layout = merge::load(files, "resource/ui/mainmenuoverride.res", &options)?;
    let menu = scene.add_panel(Scene::ROOT, "MainMenuOverride");
    scene.apply(menu, layout);
    rank_panels(&mut scene, files, &options, None);
    badges(&mut scene, files, &options, None);
    friends(&mut scene, files, &options);
    dashboard(&mut scene, files, &options);
    Ok(scene)
}

/// The main menu with the list of ways to play open beside it.
pub fn find_game(files: &dyn Files, screen: Screen, options: &Options) -> Result<Scene, NotFound> {
    let mut scene = main_menu(files, screen, options)?;
    // The file calls the panel this.
    let Some(side) = side_panel(
        &mut scene,
        files,
        options,
        "resource/ui/matchmakingdashboardplaylist.res",
        "ExpandableList",
        &[],
    ) else {
        return Ok(scene);
    };
    if let Some(list) = scene.child(side, "playlist") {
        if let Ok(layout) = merge::load(files, "resource/ui/matchmakingplaylist.res", options) {
            scene.apply(list, layout);
        }
        let entries: Vec<_> = scene
            .panels()
            .filter(|(_, p)| p.parent == Some(list))
            .filter(|(_, p)| {
                let control = p.control.as_deref().unwrap_or_default();
                control.eq_ignore_ascii_case("CPlayListEntry")
                    || control.eq_ignore_ascii_case("CEventPlayListEntry")
            })
            .map(|(id, p)| (id, p.name.eq_ignore_ascii_case("EventEntry")))
            .collect();
        for (entry, event) in entries {
            if event {
                // Only there while there's an event on.
                scene.panel_mut(entry).visible = false;
                continue;
            }
            if let Ok(layout) = merge::load(files, "resource/ui/mainmenuplaylistentry.res", options)
            {
                scene.apply(entry, layout);
            }
        }
    }
    Ok(scene)
}

/// One of the panels that slides in from the right of the main menu, such as
/// a queue. The rest of the menu is dimmed behind it.
fn side_panel(
    scene: &mut Scene,
    files: &dyn Files,
    options: &Options,
    file: &str,
    name: &str,
    made: &[(&str, &str, &str)],
) -> Option<PanelId> {
    let layout = merge::load(files, file, options).ok()?;
    let screen = scene.panel(Scene::ROOT).rect;
    // The game puts this over the menu, but not over the bar along the
    // bottom. It asks for it nearly black, but on screen the menu stays
    // about a third as bright, which is what's copied here.
    let dimmer = scene.add_panel(Scene::ROOT, "DashboardDimmer");
    let footer = scene.scale().to_pixels(59);
    scene.hold(
        dimmer,
        Rect {
            x: 0,
            y: 0,
            width: screen.width,
            height: screen.height - footer,
        },
    );
    {
        let panel = scene.panel_mut(dimmer);
        panel.z = 1000;
        panel.given.fill = Some([0, 0, 0, 173]);
    }
    let side = scene.add_panel(Scene::ROOT, name);
    // Some parts are made by the game's code, so their blocks in the file
    // don't say what they are.
    for &(group, part, control) in made {
        let group = scene
            .child(side, group)
            .unwrap_or_else(|| scene.add_panel(side, group));
        let part = scene.add_panel(group, part);
        scene.panel_mut(part).control = Some(control.to_owned());
    }
    scene.apply(side, layout);
    // While it's the one on top, the game fades its shade and inner fade
    // out, and hides the button that goes back to the one under it.
    for part in ["Shade", "InnerGradient", "ReturnButton"] {
        if let Some(part) = scene.child(side, part) {
            scene.panel_mut(part).visible = false;
        }
    }
    // It slides in until its right edge meets the screen's.
    let Rect { y, width, .. } = scene.panel(side).rect;
    scene.fix(side, screen.width - width, y);
    rank_panels(scene, files, options, Some(side));
    badges(scene, files, options, Some(side));
    Some(side)
}

/// One kind of casual match: its name, what it's about, and its picture.
type Mode = (&'static str, &'static str, &'static str);

/// The kinds of casual match, as the game's item schema groups them. The
/// game reads these from its schema; seasonal ones are left out.
const CASUAL_GROUPS: &[(&str, &[Mode])] = &[
    (
        "#TF_MMCat_Core",
        &[
            (
                "#Gametype_AttackDefense",
                "#Gametype_AttackDefense_Desc",
                "casual/gametype_ad",
            ),
            ("#Gametype_CTF", "#Gametype_CTF_Desc", "casual/gametype_ctf"),
            ("#Gametype_CP", "#Gametype_CP_Desc", "casual/gametype_cp"),
            (
                "#Gametype_Koth",
                "#Gametype_KOTH_Desc",
                "casual/gametype_koth",
            ),
            (
                "#Gametype_Escort",
                "#Gametype_Escort_Desc",
                "casual/gametype_payload",
            ),
        ],
    ),
    (
        "#TF_MMCat_Alternative",
        &[
            (
                "#Gametype_EscortRace",
                "#Gametype_EscortRace_Desc",
                "casual/gametype_plr",
            ),
            (
                "#GameType_Misc",
                "#GameType_Misc_Desc",
                "casual/gametype_arena",
            ),
            (
                "#GameType_Powerup",
                "#Gametype_Powerup_Desc",
                "casual/gametype_mannpower",
            ),
            (
                "#GameType_Passtime",
                "#Gametype_Passtime_Desc",
                "casual/gametype_passtime",
            ),
        ],
    ),
];

/// The main menu with the casual queue open: the maps to play on, in groups.
pub fn casual_queue(
    files: &dyn Files,
    screen: Screen,
    options: &Options,
) -> Result<Scene, NotFound> {
    let mut scene = main_menu(files, screen, options)?;
    let Some(side) = side_panel(
        &mut scene,
        files,
        options,
        "resource/ui/matchmakingdashboardcasualcriteria.res",
        "CasualCriteria",
        &[],
    ) else {
        return Ok(scene);
    };
    let Some(criteria) = scene.child(side, "criteria") else {
        return Ok(scene);
    };
    if let Ok(layout) = merge::load(files, "resource/ui/matchmakingcasualcriteria.res", options) {
        scene.apply(criteria, layout);
    }
    rank_panels(&mut scene, files, options, Some(criteria));
    badges(&mut scene, files, options, Some(criteria));
    let Some(list) = scene
        .child(criteria, "PlaylistBGPanel")
        .and_then(|bg| scene.child(bg, "GameModesList"))
    else {
        return Ok(scene);
    };
    if let Some(selected) = scene
        .child(criteria, "PlaylistBGPanel")
        .and_then(|bg| scene.child(bg, "SelectedCount"))
    {
        scene.panel_mut(selected).given.blanks.push((
            "selected_maps_count".to_owned(),
            "109 maps selected".to_owned(),
        ));
    }
    let group_file = merge::load(files, "resource/ui/matchmakinggrouppanel.res", options).ok();
    let category_file =
        merge::load(files, "resource/ui/matchmakingcategorypanel.res", options).ok();
    let scale = scene.scale();
    // The list puts each one under the last, with a few plain pixels
    // between, never scaled.
    let mut y = 0;
    for (number, (group, categories)) in CASUAL_GROUPS.iter().enumerate() {
        let panel = scene.add_panel(list, &format!("Group{}", number + 1));
        if let Some(layout) = group_file.clone() {
            scene.apply_as(panel, layout, "MatchmakingGroupPanel");
        }
        if let Some(check) = scene.child(panel, "Checkbutton") {
            scene.panel_mut(check).given.words = Some((*group).to_owned());
        }
        y += if number > 0 { 2 } else { -4 };
        let Rect { x, height, .. } = scene.panel(panel).rect;
        scene.fix(panel, x, y);
        y += height;
        for (index, (title, desc, picture)) in categories.iter().enumerate() {
            let name = format!("Group{}Mode{}", number + 1, index + 1);
            let panel = scene.add_panel(list, &name);
            if let Some(layout) = category_file.clone() {
                scene.apply_as(panel, layout, "MatchmakingCategoryPanel");
            }
            if let Some(top) = scene.child(panel, "TopContainer") {
                let given = &mut scene.panel_mut(top).given;
                given
                    .blanks
                    .push(("title_token".to_owned(), (*title).to_owned()));
                given
                    .blanks
                    .push(("desc_token".to_owned(), (*desc).to_owned()));
                if let Some(image) = scene.child(top, "BGImage") {
                    scene.panel_mut(image).given.picture = Some((*picture).to_owned());
                }
            }
            // Until it's opened to show its maps, it's this tall.
            let shut = scene
                .panel(panel)
                .setting("collapsed_height")
                .map_or(17, units::whole);
            let Rect { x, width, .. } = scene.panel(panel).rect;
            scene.resize(panel, width, scale.to_pixels(shut));
            y += if index > 0 { 5 } else { 0 };
            scene.fix(panel, x, y);
            y += scene.panel(panel).rect.height;
        }
    }
    Ok(scene)
}

/// The main menu with the competitive queue open.
pub fn competitive_queue(
    files: &dyn Files,
    screen: Screen,
    options: &Options,
) -> Result<Scene, NotFound> {
    let mut scene = main_menu(files, screen, options)?;
    side_panel(
        &mut scene,
        files,
        options,
        "resource/ui/matchmakingdashboardcomp.res",
        "CompStats",
        &[],
    );
    Ok(scene)
}

/// The main menu with Mann vs. Machine open: Mann Up or Boot Camp.
pub fn mvm_queue(files: &dyn Files, screen: Screen, options: &Options) -> Result<Scene, NotFound> {
    let mut scene = main_menu(files, screen, options)?;
    side_panel(
        &mut scene,
        files,
        options,
        "resource/ui/matchmakingdashboardmvmmodeselect.res",
        "MVMModeSelect",
        &[
            ("MannUpGroupBox", "PlayNowButton", "CExButton"),
            ("PracticeGroupBox", "PracticeButton", "CExButton"),
        ],
    );
    Ok(scene)
}

/// The bar along the top of the main menu: the party, and the button to find
/// a game.
fn dashboard(scene: &mut Scene, files: &dyn Files, options: &Options) {
    let Ok(layout) = merge::load(files, "resource/ui/matchmakingdashboard.res", options) else {
        return;
    };
    let bar = scene.add_panel(Scene::ROOT, "MMDashboard");
    scene.apply(bar, layout);
    let Some(top) = scene.child(bar, "TopBar") else {
        return;
    };
    party_slots(scene, files, options);
    // These show only while queuing, while invited, or during a match.
    for name in [
        "QueueContainer",
        "JoinPartyLobbyContainer",
        "DisconnectButton",
        "ResumeButton",
    ] {
        if let Some(part) = scene.child(top, name) {
            scene.panel_mut(part).visible = false;
        }
    }
}

/// Fills in the slots for the people in the player's party, wherever the
/// HUD puts them: on the bar along the top, or on the menu itself. The game
/// shows one state at a time: the player's own picture in the first slot,
/// and an empty one in the rest.
fn party_slots(scene: &mut Scene, files: &dyn Files, options: &Options) {
    let slots: Vec<(PanelId, i32)> = scene
        .panels()
        .filter(|(_, p)| {
            p.control
                .as_deref()
                .is_some_and(|c| c.eq_ignore_ascii_case("CDashboardPartyMember"))
        })
        .map(|(id, p)| (id, p.setting("party_slot").map_or(0, units::whole)))
        .collect();
    for (slot, n) in slots {
        if let Ok(layout) = merge::load(files, "resource/ui/dashboardpartymember.res", options) {
            scene.apply(slot, layout);
        }
        let keep = if n == 0 { "avatar" } else { "EmptyImage" };
        for part in [
            "avatar",
            "EmptyImage",
            "LeaderIcon",
            "BannedIcon",
            "OutOfDateIcon",
            "OfflineIcon",
            "StatusDimmer",
            "Spinner",
        ] {
            if let Some(id) = scene.child(slot, part) {
                scene.panel_mut(id).visible = part == keep;
            }
        }
        // The player's own picture comes from Steam, so a class stands in.
        if let Some(avatar) = scene.child(slot, "avatar").filter(|_| n == 0) {
            scene.panel_mut(avatar).given.picture = Some("../hud/class_scoutred".to_owned());
        }
    }
}

/// Made-up friends for the friends list: who, what they're doing, and the
/// picture shown for them. The game lists the ones playing TF2 first.
const FRIENDS: &[(&str, &str, &str, &str)] = &[
    (
        "Jane Doe",
        "#TF_Friends_PlayingTF2",
        "CreditsGreen",
        "../hud/class_soldierred",
    ),
    (
        "Mikhail",
        "#TF_Friends_PlayingTF2",
        "CreditsGreen",
        "../hud/class_heavyblue",
    ),
    (
        "Tavish DeGroot",
        "#TF_Friends_PlayingOther",
        "ProgressBarBlue",
        "../hud/class_demored",
    ),
    (
        "Dell Conagher",
        "#TF_Friends_Online",
        "ProgressBarBlue",
        "../hud/class_engiblue",
    ),
    (
        "Ludwig",
        "#TF_Friends_Online",
        "ProgressBarBlue",
        "../hud/class_medicred",
    ),
    (
        "Mundy",
        "#TF_Friends_Online",
        "ProgressBarBlue",
        "../hud/class_sniperblue",
    ),
    (
        "Jeremy",
        "#TF_Friends_Away",
        "QuestMap_InactiveGrey",
        "../hud/class_scoutred",
    ),
    (
        "Pyro",
        "#TF_Friends_Snooze",
        "QuestMap_InactiveGrey",
        "../hud/class_pyroblue",
    ),
];

/// Fills each friends list in, as the game does from Steam, in rows.
fn friends(scene: &mut Scene, files: &dyn Files, options: &Options) {
    let lists: Vec<PanelId> = scene
        .panels()
        .filter(|(_, p)| {
            p.control
                .as_deref()
                .is_some_and(|c| c.eq_ignore_ascii_case("CSteamFriendsListPanel"))
        })
        .map(|(id, _)| id)
        .collect();
    let Ok(file) = merge::load(files, "resource/ui/steamfriendpanel.res", options) else {
        return;
    };
    let scale = scene.scale();
    for list in lists {
        let number =
            |key: &str, usual: i32| scene.panel(list).setting(key).map_or(usual, units::whole);
        let columns = number("columns_count", 1).max(1);
        let [inset_x, inset_y, column_gap, row_gap] = [
            ("inset_x", 10),
            ("inset_y", 10),
            ("column_gap", 10),
            ("row_gap", 5),
        ]
        .map(|(key, usual)| scale.to_pixels(number(key, usual)));
        let size = scene.inner_block(list, "friendpanel_kv").map(|kv| {
            let space = scene.panel(list).rect;
            units::size(
                kv.value("wide"),
                kv.value("tall"),
                (scale.to_pixels(100), scale.to_pixels(20)),
                units::Space {
                    width: space.width,
                    height: space.height,
                },
                scale,
            )
        });
        let (width, height) = size.unwrap_or((scale.to_pixels(100), scale.to_pixels(20)));
        for (i, &(name, status, colour, picture)) in FRIENDS.iter().enumerate() {
            let i = i as i32;
            let friend = scene.add_panel(list, name);
            scene.hold(
                friend,
                Rect {
                    x: (i % columns) * (width + column_gap) + inset_x,
                    y: (i / columns) * (height + row_gap) + inset_y,
                    width,
                    height,
                },
            );
            // The game's code makes these, so the file doesn't say what they
            // are.
            for (part, control) in [
                ("avatar", "CAvatarImagePanel"),
                ("StatusLabel", "Label"),
                ("InteractButton", "CExButton"),
            ] {
                let part = scene.add_panel(friend, part);
                scene.panel_mut(part).control = Some(control.to_owned());
            }
            scene.apply(friend, file.clone());
            let given = &mut scene.panel_mut(friend).given;
            given.blanks.push(("name".to_owned(), name.to_owned()));
            given.blanks.push(("status".to_owned(), status.to_owned()));
            if let Some(label) = scene.child(friend, "StatusLabel") {
                scene.panel_mut(label).given.colour = Some(colour.to_owned());
            }
            if let Some(avatar) = scene.child(friend, "avatar") {
                scene.panel_mut(avatar).given.picture = Some(picture.to_owned());
            }
        }
    }
}

/// The player's level for badges: a made-up one.
const LEVEL: i32 = 1;

/// Fills in the panels that show the player's casual badge, as a 3D model.
fn badges(scene: &mut Scene, files: &dyn Files, options: &Options, under: Option<PanelId>) {
    let found: Vec<PanelId> = scene
        .panels()
        .filter(|&(id, _)| under.is_none_or(|under| scene.is_inside(id, under)))
        .filter(|(_, p)| {
            let control = p.control.as_deref().unwrap_or_default();
            ["CTFBadgePanel", "CTFLocalPlayerBadgePanel"]
                .iter()
                .any(|kind| control.eq_ignore_ascii_case(kind))
        })
        .map(|(id, _)| id)
        .collect();
    for badge in found {
        // The game makes the model panel itself, and fills it from this file.
        let model = scene
            .child(badge, "BadgePanel")
            .unwrap_or_else(|| scene.add_panel(badge, "BadgePanel"));
        if let Ok(layout) = merge::load(files, "resource/ui/badgepanel.res", options) {
            scene.apply(model, layout);
        }
        let panel = scene.panel_mut(model);
        if panel.control.is_none() {
            panel.control = Some("CModelImagePanel".to_owned());
        }
        casual_badge(panel);
    }
}

/// Sets a casual badge model up for the player's level, as the game does: the
/// colour changes every 25 levels, and the stars, bullets, plates and banner
/// within that.
fn casual_badge(panel: &mut crate::Panel) {
    let index = LEVEL - 1;
    let (bullets, plates, banner) = match (index / 5) % 5 {
        0 => (0, 0, 0),
        1 => (1, 0, 0),
        2 => (2, 1, 0),
        3 => (3, 2, 1),
        _ => (4, 3, 1),
    };
    for (key, value) in [
        ("modelname", "models/vgui/12v12_badge.mdl".to_owned()),
        ("skin", (LEVEL / 25).to_string()),
        ("body:stars", (index % 5 + 1).to_string()),
        ("body:bullets", bullets.to_string()),
        ("body:plates", plates.to_string()),
        ("body:banner", banner.to_string()),
    ] {
        match panel
            .model
            .iter_mut()
            .find(|(k, _)| k.eq_ignore_ascii_case(key))
        {
            Some((_, v)) => *v = value,
            None => panel.model.push((key.to_owned(), value)),
        }
    }
}

/// The file the game loads into each rank panel.
pub const RANK_PANEL: &str = "resource/ui/pvprankpanel.res";

/// Fills in the panels that show a player's rank, with the badge that the
/// game would pick for them.
fn rank_panels(scene: &mut Scene, files: &dyn Files, options: &Options, under: Option<PanelId>) {
    let ranks: Vec<_> = scene
        .panels()
        .filter(|&(id, _)| under.is_none_or(|under| scene.is_inside(id, under)))
        .filter(|(_, panel)| {
            let control = panel.control.as_deref().unwrap_or_default();
            ["CPvPRankPanel", "CMiniPvPRankPanel"]
                .iter()
                .any(|kind| control.eq_ignore_ascii_case(kind))
        })
        .map(|(id, panel)| {
            let mini = panel.control.as_deref() == Some("CMiniPvPRankPanel");
            let group = panel.setting("matchgroup").unwrap_or_default().to_owned();
            let on = |key| panel.setting(key).is_none_or(|v| units::whole(v) != 0);
            let shows = [on("show_progress"), on("show_model"), on("show_name")];
            (id, mini, group, shows)
        })
        .collect();
    for (rank, mini, group, [progress, model, name]) in ranks {
        let mut options = options.clone();
        if mini {
            options.conditions.push("if_mini".to_owned());
        }
        if let Ok(layout) = merge::load(files, RANK_PANEL, &options) {
            scene.apply(rank, layout);
        }
        // The game shows these whenever it's connected to Steam's item
        // servers, whatever the files say.
        scene.show(rank);
        // The game makes these two itself, so they're there without a file.
        let container = scene
            .child(rank, "ModelContainer")
            .unwrap_or_else(|| scene.add_panel(rank, "ModelContainer"));
        scene
            .child(container, "RankModel")
            .unwrap_or_else(|| scene.add_panel(container, "RankModel"));
        let badge = if group.to_ascii_lowercase().contains("ladder") {
            "models/vgui/competitive_badge.mdl"
        } else {
            "models/vgui/12v12_badge.mdl"
        };
        // The game shows or hides parts as the rank panel's own settings say.
        for (path, on) in [
            (&["BGPanel"][..], progress),
            (&["ModelContainer"][..], model),
            (&["BGPanel", "NameLabel"][..], name),
        ] {
            let found = path.iter().try_fold(rank, |id, part| scene.child(id, part));
            if let Some(found) = found {
                scene.panel_mut(found).visible = on;
            }
        }
        let model = scene
            .child(container, "RankModel")
            .unwrap_or_else(|| scene.add_panel(container, "RankModel"));
        let panel = scene.panel_mut(model);
        if panel.control.is_none() {
            panel.control = Some("CBaseModelPanel".to_owned());
        }
        let named = panel
            .model
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case("modelname"))
            .is_some_and(|(_, name)| !name.trim().is_empty());
        if named {
            continue;
        }
        if badge.contains("12v12") {
            casual_badge(panel);
        } else {
            panel
                .model
                .retain(|(key, _)| !key.eq_ignore_ascii_case("modelname"));
            panel.model.push(("modelname".to_owned(), badge.to_owned()));
        }
    }
}
