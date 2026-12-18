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
        // The game carries on without a file, so one bad panel shouldn't hide
        // the rest.
        if let Ok(layout) = merge::load(files, file, options) {
            scene.apply(panel, layout);
        }
    }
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
#[derive(Clone, Copy, Debug)]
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
/// The achievements list.
pub const ACHIEVEMENTS: Page = Page {
    host: "AchievementsDialog",
    in_layout: false,
    file: "resource/ui/achievementsdialog.res",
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
    opened: &[],
    closed: &[],
    grid: None,
    animations: &[],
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
        make(&mut scene, files, options, self.inside);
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
            settle(&mut scene, files, event);
        }
        if let Some((path, grid)) = self.grid {
            if let Some(host) = scene.find(path) {
                lay_out(&mut scene, host, grid);
            }
        }
        // The game makes one of these for each player, in two rows.
        if let Some(card) = scene.child(host, "playerpanels_kv") {
            let number = |key| scene.panel(host).setting(key).map_or(0, units::whole);
            let scale = scene.scale();
            let x = screen.width / 2 + scale.to_pixels(number("team1_player_base_offset_x"));
            let y = scale.to_pixels(number("team1_player_base_y"));
            scene.fix(card, x, y);
            scene.show(card);
        }
        Ok(scene)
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
                "alpha" | "visible" => {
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
    rank_panels(&mut scene, files, &options);
    dashboard(&mut scene, files, &options);
    Ok(scene)
}

/// The main menu with the list of ways to play open beside it.
pub fn find_game(files: &dyn Files, screen: Screen, options: &Options) -> Result<Scene, NotFound> {
    let mut scene = main_menu(files, screen, options)?;
    let Ok(layout) = merge::load(
        files,
        "resource/ui/matchmakingdashboardplaylist.res",
        options,
    ) else {
        return Ok(scene);
    };
    // The file calls the panel this.
    let side = scene.add_panel(Scene::ROOT, "ExpandableList");
    scene.apply(side, layout);
    // The game fades this in with an animation, from clear.
    if let Some(shade) = scene.child(side, "Shade") {
        scene.panel_mut(shade).visible = false;
    }
    // It slides in from the right edge, where its file puts it.
    let Rect { x, y, width, .. } = scene.panel(side).rect;
    if x + width > screen.width {
        scene.fix(side, screen.width - width, y);
    }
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
    for n in 0..6 {
        if let Some(slot) = scene.child(top, &format!("PartySlot{n}")) {
            if let Ok(layout) = merge::load(files, "resource/ui/dashboardpartymember.res", options)
            {
                scene.apply(slot, layout);
            }
            // The game shows one state at a time: the player's own picture in
            // the first slot, and an empty one in the rest.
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
        }
    }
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

/// The file the game loads into each rank panel.
pub const RANK_PANEL: &str = "resource/ui/pvprankpanel.res";

/// Fills in the panels that show a player's rank, with the badge that the
/// game would pick for them.
fn rank_panels(scene: &mut Scene, files: &dyn Files, options: &Options) {
    let ranks: Vec<_> = scene
        .panels()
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
        match panel
            .model
            .iter_mut()
            .find(|(key, _)| key.eq_ignore_ascii_case("modelname"))
        {
            Some((_, name)) if name.is_empty() => *name = badge.to_owned(),
            Some(_) => {}
            None => panel.model.push(("modelname".to_owned(), badge.to_owned())),
        }
    }
}
