//! Which files the game puts together for each screen.

use crate::merge::{self, Files, NotFound, Options};
use crate::{units, Scene, Screen};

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

/// The HUD players see in a match. `meter` is the file for the meter of
/// whatever the player is holding, such as [`USUAL_METER`].
pub fn main_hud(
    files: &dyn Files,
    screen: Screen,
    options: &Options,
    meter: &str,
) -> Result<Scene, NotFound> {
    let mut scene = Scene::new(screen);
    let layout = merge::load(files, "scripts/hudlayout.res", options)?;
    scene.apply(Scene::ROOT, layout);
    make(&mut scene, files, options, MAIN_HUD);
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
}

/// Who did how well, while holding Tab.
pub const SCOREBOARD: Page = Page {
    host: "scores",
    in_layout: false,
    file: "resource/ui/scoreboard.res",
    inside: &[],
};
/// Picking a class.
pub const CLASS_SELECT: Page = Page {
    host: "class",
    in_layout: false,
    file: "resource/ui/classselection.res",
    inside: &[],
};
/// Picking a team.
pub const TEAM_SELECT: Page = Page {
    host: "team",
    in_layout: false,
    file: "resource/ui/teammenu.res",
    inside: &[],
};
/// Watching someone else play.
pub const SPECTATING: Page = Page {
    host: "specgui",
    in_layout: false,
    file: "resource/ui/spectator.res",
    inside: &[],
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
};
/// The end of a round.
pub const ROUND_END: Page = Page {
    host: "WinPanel",
    in_layout: true,
    file: "resource/ui/winpanel.res",
    inside: &[],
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
    Ok(scene)
}
