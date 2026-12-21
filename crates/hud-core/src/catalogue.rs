//! What players would call the parts of a HUD, and which ones are on screen
//! in an ordinary moment of a match.
//!
//! The game's code shows and hides most panels while playing, and a layout
//! file can't say when. So this picks a moment, which is a Soldier at full
//! health on a map with control points unless someone asks for another.

use crate::moment::{Class, Holding, Mode, Moment};

/// One thing a player would point at.
pub(crate) struct Group {
    /// Names from the screen down to the panel.
    pub(crate) path: &'static [&'static str],
    pub(crate) name: &'static str,
    /// When it's on screen, if it isn't always.
    pub(crate) note: &'static str,
    /// The moments that it's on screen.
    pub(crate) when: When,
    /// The parts the game has on screen, what they're called, and what they
    /// might say. Empty if the game draws it by itself.
    pub(crate) parts: &'static [Part],
    /// Whether parts that aren't listed go by what the files say.
    pub(crate) open: bool,
}

/// When something is on screen.
pub(crate) enum When {
    Always,
    Never,
    Class(&'static [Class]),
    Mode(&'static [Mode]),
    /// Holding something with an item meter.
    Meter,
    /// A Demoman holding a shield.
    Shield,
    /// Aiming at someone.
    Aiming,
    /// A Spy in disguise.
    Disguised,
}

impl When {
    pub(crate) fn fits(&self, moment: &Moment) -> bool {
        match self {
            Self::Always => true,
            Self::Never => false,
            Self::Class(list) => list.contains(&moment.class),
            Self::Mode(list) => list.contains(&moment.mode),
            Self::Meter => !matches!(moment.holding, Holding::Nothing | Holding::Shield),
            Self::Shield => moment.holding == Holding::Shield && moment.class == Class::Demoman,
            Self::Aiming => moment.aiming,
            Self::Disguised => moment.disguised && moment.class == Class::Spy,
        }
    }
}

pub(crate) struct Part {
    pub(crate) raw: &'static str,
    pub(crate) name: &'static str,
    pub(crate) sample: &'static str,
    /// The game shows this even when the file says it's hidden.
    pub(crate) forced: bool,
    /// The picture that the game's code picks, if it does.
    pub(crate) picture: &'static str,
}

const fn part(raw: &'static str, name: &'static str, sample: &'static str) -> Part {
    Part {
        raw,
        name,
        sample,
        forced: false,
        picture: "",
    }
}

const fn forced(raw: &'static str, name: &'static str, sample: &'static str) -> Part {
    Part {
        raw,
        name,
        sample,
        forced: true,
        picture: "",
    }
}

/// A part whose picture is chosen by the game's code.
const fn picture(raw: &'static str, name: &'static str, picture: &'static str) -> Part {
    Part {
        raw,
        name,
        sample: "",
        forced: false,
        picture,
    }
}

const fn group(
    path: &'static [&'static str],
    name: &'static str,
    note: &'static str,
    when: When,
    parts: &'static [Part],
) -> Group {
    Group {
        path,
        name,
        note,
        when,
        parts,
        open: false,
    }
}

/// One whose file says by itself what's on screen.
const fn open(
    path: &'static [&'static str],
    name: &'static str,
    note: &'static str,
    when: When,
) -> Group {
    Group {
        path,
        name,
        note,
        when,
        parts: &[],
        open: true,
    }
}

pub(crate) const MAIN_HUD: &[Group] = &[
    group(
        &["HudPlayerStatus", "HudPlayerHealth"],
        "Health",
        "",
        When::Always,
        &[
            part("PlayerStatusHealthValue", "Health number", ""),
            picture(
                "PlayerStatusHealthImage",
                "Health cross",
                "../hud/health_color",
            ),
            part("PlayerStatusHealthImageBG", "Health cross outline", ""),
        ],
    ),
    group(
        &["HudPlayerStatus", "HudPlayerClass"],
        "Class image",
        "",
        When::Always,
        &[
            picture(
                "PlayerStatusClassImage",
                "Class image",
                "../hud/class_soldierblue",
            ),
            part("PlayerStatusClassImageBG", "Class background", ""),
        ],
    ),
    group(
        &["HudWeaponAmmo"],
        "Ammo",
        "",
        When::Always,
        &[
            forced("AmmoInClip", "Loaded ammo", ""),
            forced("AmmoInClipShadow", "Loaded ammo shadow", ""),
            forced("AmmoInReserve", "Spare ammo", ""),
            forced("AmmoInReserveShadow", "Spare ammo shadow", ""),
            part("AmmoNoClip", "Ammo number", ""),
            part("AmmoNoClipShadow", "Ammo number shadow", ""),
            part("HudWeaponAmmoBG", "Ammo background", ""),
        ],
    ),
    group(
        &["HudMatchStatus", "ObjectiveStatusTimePanel"],
        "Round timer",
        "",
        When::Mode(&[
            Mode::Points,
            Mode::Flag,
            Mode::Payload,
            Mode::PayloadRace,
            Mode::PassTime,
            Mode::Halloween,
        ]),
        &[
            forced("TimePanelValue", "Time left", "5:00"),
            part("TimePanelBG", "Timer background", ""),
            part("TimePanelProgressBar", "Timer dial", ""),
        ],
    ),
    group(
        &["HudControlPointIcons"],
        "Control points",
        "Maps with points",
        When::Mode(&[
            Mode::Points,
            Mode::KingOfTheHill,
            Mode::Arena,
            Mode::Halloween,
        ]),
        &[],
    ),
    group(&["HudDeathNotice"], "Kill feed", "", When::Always, &[]),
    group(
        &["HudChat"],
        "Chat",
        "",
        When::Always,
        &[
            part("HudChatHistory", "Messages", ""),
            part("ChatInputLine", "Typing line", ""),
            part("ChatFiltersButton", "Filters button", ""),
        ],
    ),
    group(
        &["HudMedicCharge"],
        "Uber charge",
        "Medic only",
        When::Class(&[Class::Medic]),
        &[
            part("ChargeLabel", "Uber label", ""),
            part("ChargeMeter", "Uber bar", ""),
            part("HealthClusterIcon", "Uber icon", ""),
            part("Background", "Uber background", ""),
        ],
    ),
    group(
        &["CHudAccountPanel"],
        "Metal",
        "Engineer only",
        When::Class(&[Class::Engineer]),
        &[
            part("AccountValue", "Metal number", ""),
            part("MetalIcon", "Metal icon", ""),
            part("AccountBG", "Metal background", ""),
        ],
    ),
    open(
        &["HudDemomanPipes"],
        "Sticky bombs",
        "Demoman only",
        When::Class(&[Class::Demoman]),
    ),
    open(
        &["DisguiseStatus"],
        "Disguise status",
        "Spy in disguise",
        When::Disguised,
    ),
    open(
        &["HudDemomanCharge"],
        "Shield charge",
        "Demoman with a shield",
        When::Shield,
    ),
    open(
        &["HudItemEffectMeter"],
        "Item meter",
        "With some weapons",
        When::Meter,
    ),
    open(
        &["CMainTargetID"],
        "Who you're looking at",
        "When aiming at someone",
        When::Aiming,
    ),
    open(
        &["BuildingStatus_Engineer"],
        "Building status",
        "Engineer only",
        When::Class(&[Class::Engineer]),
    ),
    open(
        &["HudObjectiveStatus", "ObjectiveStatusFlagPanel"],
        "Flags",
        "Capture the Flag",
        When::Mode(&[Mode::Flag]),
    ),
    open(
        &["HudObjectiveStatus", "ObjectiveStatusEscort"],
        "Payload cart",
        "Payload",
        When::Mode(&[Mode::Payload]),
    ),
    open(
        &["HudObjectiveStatus", "ObjectiveStatusMultipleEscort"],
        "Both payload carts",
        "Payload Race",
        When::Mode(&[Mode::PayloadRace]),
    ),
    open(
        &["HudKothTimeStatus"],
        "Both timers",
        "King of the Hill",
        When::Mode(&[Mode::KingOfTheHill]),
    ),
    open(
        &["HudTournament"],
        "Tournament status",
        "Before a tournament match",
        When::Mode(&[Mode::Tournament]),
    ),
    open(
        &["HudTournamentSetup"],
        "Tournament setup",
        "Before a tournament match",
        When::Never,
    ),
    open(
        &["HudStopWatch"],
        "Stopwatch",
        "Tournaments on attack and defence maps",
        When::Never,
    ),
    group(
        &["HudVoiceStatus"],
        "Who's talking",
        "Voice chat",
        When::Never,
        &[],
    ),
    group(&["CHudVote"], "Votes", "During a vote", When::Never, &[]),
    open(
        &["HudMannVsMachineStatus"],
        "Wave status",
        "Mann vs. Machine",
        When::Mode(&[Mode::MannVsMachine]),
    ),
    open(
        &["CurrencyStatusPanel"],
        "Money",
        "Mann vs. Machine",
        When::Mode(&[Mode::MannVsMachine]),
    ),
    open(
        &["HudArenaPlayerCount"],
        "Players left",
        "Arena",
        When::Mode(&[Mode::Arena]),
    ),
    open(
        &["HudObjectiveStatus", "HudPasstime"],
        "PASS Time",
        "PASS Time",
        When::Mode(&[Mode::PassTime]),
    ),
    open(
        &["HudObjectiveStatus", "ObjectiveStatusRobotDestruction"],
        "Robot or player destruction score",
        "Robot Destruction and Player Destruction",
        When::Mode(&[Mode::RobotDestruction, Mode::PlayerDestruction]),
    ),
    open(
        &["HudBossHealth"],
        "Boss health",
        "Halloween bosses",
        When::Mode(&[Mode::Halloween]),
    ),
    open(
        &["HudSpellMenu"],
        "Spell",
        "Halloween spells",
        When::Mode(&[Mode::Halloween]),
    ),
];

/// What the game would put in place of blanks like `%Health%`.
/// The moment itself decides some more, such as health.
const BLANKS: &[(&str, &str)] = &[
    ("actiontext", "Press H to cast"),
    ("activepipes", "2"),
    ("assists", "3"),
    ("backstabs", "0"),
    ("blue_alive", "6"),
    ("bluecount", "11"),
    ("bluenamelabel", "BLU"),
    ("bluescore", "1"),
    ("bluestate", "Ready"),
    ("blueteamname", "BLU"),
    ("blueteamplayercount", "12 players"),
    ("blueteamscore", "2"),
    ("bonus", "0"),
    ("captures", "2"),
    ("classhighlighttext", "Soldier"),
    ("counttext", "1"),
    ("currency", "$400"),
    ("damage", "2150"),
    ("deaths", "7"),
    ("defenses", "1"),
    ("desc1", "Level: 1"),
    ("descriptionlabel", "Time to beat"),
    ("destruction", "1"),
    ("detailslabel", "Winning capture: You"),
    ("disguisename", "Medic"),
    ("dominations", "1"),
    ("gametype", "Control Points"),
    ("headshots", "0"),
    ("healing", "0"),
    ("hint", "Press a number to pick a class"),
    ("invulns", "0"),
    ("killername", "Another player"),
    ("kills", "12"),
    ("mapname", "cp_badlands"),
    ("metal", "200"),
    ("movekey", ""),
    ("noticount", "1"),
    ("numdemoman", "2"),
    ("numengineer", "2"),
    ("numheavy", "1"),
    ("nummedic", "2"),
    ("numpyro", "1"),
    ("numscout", "2"),
    ("numsniper", "1"),
    ("numsoldier", "3"),
    ("numspy", "1"),
    ("playername", "You"),
    ("playerscore", "34"),
    ("pointslabel", "2 points"),
    ("progresscount", "0"),
    ("red_alive", "5"),
    ("redcount", "12"),
    ("rednamelabel", "RED"),
    ("redscore", "0"),
    ("redstate", "Not ready"),
    ("redteamname", "RED"),
    ("redteamplayercount", "12 players"),
    ("redteamscore", "1"),
    ("revenge", "0"),
    ("score", "34"),
    ("scoretobeat", "3:20"),
    ("selectedspell", "Fireball"),
    ("server", "A TF2 server"),
    ("servertime", "18:40"),
    ("servertimeleft", "30:00"),
    ("spectators", "1 spectator"),
    ("stopwatchlabel", "Beat this time"),
    ("support", "40"),
    ("targetdata", "Uber: 80%"),
    ("targetname", "Another player"),
    ("teleports", "0"),
    ("tip", "Aim for the feet with rockets."),
    ("topplayerslabel", "Best players"),
    ("tournamentstatelabel", "Waiting for teams to get ready"),
    ("waitingtoplay", ""),
    ("wave_count", "Wave 3 / 7"),
    ("weaponname", "Syringe Gun"),
    ("winconditions", "First to 5 wins"),
    ("winningteamlabel", "BLU wins!"),
    ("winreasonlabel", "BLU captured every point"),
];

/// Fills in the blanks. `None` if there's one the game wouldn't have anything
/// for in an ordinary moment.
pub(crate) fn fill_blanks(words: &str, moment: &Moment) -> Option<String> {
    let mut result = String::new();
    let mut rest = words;
    while let Some(start) = rest.find('%') {
        result.push_str(&rest[..start]);
        let inner = &rest[start + 1..];
        let end = inner.find(|c: char| !c.is_ascii_alphanumeric() && c != '_');
        match end.filter(|&end| end > 0 && inner[end..].starts_with('%')) {
            Some(end) => {
                let name = &inner[..end];
                let known = BLANKS
                    .iter()
                    .find(|(blank, _)| name.eq_ignore_ascii_case(blank));
                match moment.blank(&name.to_ascii_lowercase()) {
                    Some(value) => result.push_str(&value),
                    None => result.push_str(known?.1),
                }
                rest = &inner[end + 1..];
            }
            // `%%` is how a percent sign is written.
            None => {
                result.push('%');
                rest = inner.strip_prefix('%').unwrap_or(inner);
            }
        }
    }
    result.push_str(rest);
    Some(result)
}

/// Parts of the main menu that have an obvious name.
pub(crate) const MENU: &[(&str, &str)] = &[
    ("QuitButton", "Quit button"),
    ("DisconnectButton", "Disconnect button"),
    ("ResumeButton", "Resume button"),
    ("PlayPVPButton", "Play button"),
    ("QuickplayButton", "Find a Game button"),
    ("ServerBrowserButton", "Server browser button"),
    ("CharacterSetupButton", "Items button"),
    ("GeneralStoreButton", "Shop button"),
    ("SettingsButton", "Settings button"),
    ("TF2SettingsButton", "Advanced settings button"),
    ("AchievementsButton", "Achievements button"),
    ("NewUserForumsButton", "Help button"),
    ("ReplayButton", "Replay button"),
    ("ReplayBrowserButton", "Replay button"),
    ("SteamWorkshopButton", "Workshop button"),
    ("CommentaryButton", "Commentary button"),
    ("CoachPlayersButton", "Coach button"),
    ("ReportBugButton", "Report a bug button"),
    ("CallVoteButton", "Call a vote button"),
    ("MutePlayersButton", "Mute players button"),
    ("RequestCoachButton", "Ask for a coach button"),
    ("Background", "Background"),
    ("TFLogoImage", "TF2 logo"),
    ("TFCharacterImage", "Character image"),
    ("FriendsContainer", "Friends list"),
    ("Notifications_ShowButtonPanel", "Notifications button"),
    ("Notifications_Panel", "Notifications"),
    ("MOTD_ShowButtonPanel", "News button"),
    ("MOTD_Panel", "News"),
    ("QuestLogButton", "Contracts button"),
    ("RankPanel", "Rank"),
    ("CycleRankTypeButton", "Change rank button"),
    ("VRModeButton", "VR button"),
    ("WatchStreamButton", "Streams button"),
];

/// Parts of the main menu that the game's code only shows at certain times,
/// whatever the files say.
pub(crate) const MENU_SOMETIMES: &[&str] = &[
    "BackToReplaysButton",
    "DisconnectButton",
    "EventPromo",
    "icon_generator",
    "MOTD_Panel",
    "NoGCImage",
    "NoGCMessage",
    "Notifications_Panel",
    "Notifications_ShowButtonPanel",
    "RankTooltipPanel",
    "SafeMode",
    "SettingsButtonSDK",
    "ShowPromoCodesButton",
    "StoreHasNewItemsImage",
    "TF2SettingsButtonSDK",
    "TipLabel",
    "TipSubLabel",
    "VRBGPanel",
    "WatchStreamButton",
];

/// Things that the game only shows at times, whatever the files say, anywhere
/// but the main HUD's listed parts and the menu.
pub(crate) const SOMETIMES: &[&str] = &[
    "ActiveTimerBG",
    // Only in matches between groups of friends.
    "BlueLeaderAvatar",
    "BlueLeaderAvatarBG",
    "RedLeaderAvatar",
    "RedLeaderAvatarBG",
    "BuildingStatusHealthImageBG",
    "Icon_Sentry_2",
    "Icon_Sentry_3",
    "LocalPlayerDuelStatsPanel",
    "PlayerStatusHealthBonusImage",
];

/// Things that the game always shows, whatever the files say.
pub(crate) const ALWAYS: &[&str] = &["TimePanelValue"];

/// What the game writes in some labels that have nothing in their file.
pub(crate) const SAMPLES: &[(&str, &str)] = &[
    ("TimePanelValue", "5:00"),
    ("ItemEffectMeterLabel", "Item"),
    ("KillStreakPlayer1Name", "You"),
    ("KillStreakPlayer1Score", "5"),
    ("Player1Name", "You"),
    ("Player1Class", "Soldier"),
    ("Player1Score", "12"),
    ("Player2Name", "Another player"),
    ("Player2Class", "Medic"),
    ("Player2Score", "9"),
    ("Player3Name", "Someone else"),
    ("Player3Class", "Scout"),
    ("Player3Score", "7"),
];

/// The picture of a class beside the menu. The game picks one at random.
pub(crate) const MENU_CHARACTER: (&str, &str) =
    ("TFCharacterImage", "../console/characters/soldier");

/// The pictures that can be behind the menu, where the game also picks one at
/// random. Each has a version for wide screens.
pub(crate) const MENU_BACKGROUNDS: [&str; 4] = ["upward", "2fort", "gravelpit", "mvm"];

/// Names that don't turn into words well.
const NAMES: &[(&str, &str)] = &[
    ("teambutton0", "BLU button"),
    ("teambutton1", "RED button"),
    ("teambutton2", "Random button"),
    ("teambutton3", "Spectate button"),
    ("TeamMenuSelect", "Title"),
    ("TeamMenuAuto", "Random label"),
    ("TeamMenuSpectate", "Spectate label"),
    ("ClassMenuSelect", "Title"),
    ("MenuBG", "Backdrop"),
    ("autodoor", "Random door"),
    ("bluedoor", "BLU door"),
    ("reddoor", "RED door"),
    ("spectate", "Television"),
    ("heavyweapons", "Heavy"),
    ("random", "Random class"),
    ("ShadedBar", "Bottom bar"),
    ("TFPlayerModel", "Class model"),
    ("MainBG", "Main background"),
    ("TimerBG", "Timer background"),
    ("playerpanels_kv", "Player card"),
    ("topbar", "Top bar"),
    ("BuildingStatusItem", "Building"),
    ("CharInfoLoadoutSubPanel", "Items page"),
    ("class_loadout_panel", "Loadout"),
    ("backpack_panel", "Backpack"),
    ("crafting_panel", "Crafting"),
    ("armory_panel", "Catalog"),
    ("StorePage", "Store page"),
    ("Sheet", "Tabs"),
];

/// Turns a raw name into words, for anything not listed above.
pub(crate) fn humanise(raw: &str) -> String {
    let known = NAMES
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case(raw));
    if let Some((_, name)) = known {
        return (*name).to_owned();
    }
    // Things that were added here.
    for (start, name) in [
        ("MyText", "Your text"),
        ("MyImage", "Your image"),
        ("MyShape", "Your shape"),
        // What they were called before.
        ("MyWords", "Your text"),
        ("MyPicture", "Your image"),
    ] {
        let number = raw.strip_prefix(start).and_then(|n| n.parse::<u32>().ok());
        match number {
            Some(1) => return name.to_owned(),
            Some(number) => return format!("{name} {number}"),
            None => {}
        }
    }
    let mut letters: Vec<char> = raw.chars().collect();
    // The game's own names often start with a C, as in CHudVote.
    if matches!(letters[..], ['C', a, b, ..] if a.is_uppercase() && b.is_lowercase()) {
        letters.remove(0);
    }
    let mut words = String::new();
    for (i, &c) in letters.iter().enumerate() {
        let before = i.checked_sub(1).map(|i| letters[i]);
        let after_small = before.is_some_and(|b| b.is_lowercase() || b.is_ascii_digit());
        // The last capital in HUDButton starts a word.
        let ends_capitals = before.is_some_and(char::is_uppercase)
            && letters.get(i + 1).is_some_and(|n| n.is_lowercase());
        if c.is_uppercase() && (after_small || ends_capitals) {
            words.push(' ');
        }
        words.push(if c == '_' || c == '-' { ' ' } else { c });
    }
    let mut result = String::new();
    for word in words.split_whitespace() {
        if result.is_empty() {
            let mut letters = word.chars();
            result.extend(letters.next().into_iter().flat_map(char::to_uppercase));
            result.push_str(letters.as_str());
        } else {
            result.push(' ');
            // Leave short all-capital words such as BG and TF alone.
            if word.chars().all(|c| !c.is_lowercase()) {
                result.push_str(word);
            } else {
                result.push_str(&word.to_lowercase());
            }
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blanks_are_filled_in() {
        let fill = |words| fill_blanks(words, &Moment::default());
        assert_eq!(fill("%Health%").as_deref(), Some("200"));
        assert_eq!(fill("Uber: %charge%%%").as_deref(), Some("Uber: 80%"));
        assert_eq!(fill("100% sure").as_deref(), Some("100% sure"));
        assert_eq!(fill("hi %carrying%"), None);
    }

    #[test]
    fn raw_names_become_words() {
        assert_eq!(humanise("CharacterSetupButton"), "Character setup button");
        assert_eq!(humanise("MOTD_HeaderLabel"), "MOTD header label");
        assert_eq!(humanise("CHudVote"), "Hud vote");
        assert_eq!(humanise("CPIconBlue"), "CP icon blue");
        assert_eq!(humanise("ReloadHUDButton"), "Reload HUD button");
        assert_eq!(humanise("bgImage2Left"), "Bg image2 left");
        assert_eq!(humanise("___"), "");
        assert_eq!(humanise("MyImage1"), "Your image");
        assert_eq!(humanise("MyText2"), "Your text 2");
        assert_eq!(humanise("MyWords2"), "Your text 2");
    }
}
