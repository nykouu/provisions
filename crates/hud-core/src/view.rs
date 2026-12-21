//! Describes one screen of a HUD, ready to draw.

use std::collections::{HashMap, HashSet};

use hud_layout::merge::{self, Files, NotFound, Options, Platform};
use hud_layout::units::Scale;
use hud_layout::{game, units, Panel, PanelId, Rect, Scene, Screen};
use serde::{Deserialize, Serialize};

use crate::catalogue::{self, Group, Part};
use crate::edit::{Copy, Painted};
use crate::moment::{Class, Holding, Moment};
use crate::scheme::{Border, Colour};
use crate::{pictures, samples, Hud, Owner};

/// A screen that can be shown.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    /// What players see in a match.
    MainHud,
    /// The main and pause menu.
    MainMenu,
    /// Who did how well.
    Scoreboard,
    /// Picking a class.
    ClassSelect,
    /// Picking a team.
    TeamSelect,
    /// Watching someone else.
    Spectating,
    /// Watching a tournament.
    Tournament,
    /// The moment after dying.
    FreezeCam,
    /// The end of a round.
    RoundEnd,
    /// The main menu with the list of ways to play open.
    FindGame,
    /// The main menu with the casual queue open.
    CasualQueue,
    /// The main menu with the competitive queue open.
    CompetitiveQueue,
    /// The main menu with Mann vs. Machine open.
    MvmQueue,
    /// Picking a class to change its items.
    Items,
    /// What one class has on.
    Loadout,
    /// Every item the player has.
    Backpack,
    /// Making new items.
    Crafting,
    /// The Mann Co. Store.
    Store,
    /// Waiting for players.
    Waiting,
    /// Round goal.
    TeamGoal,
    /// Sudden death.
    Stalemate,
    /// Teams switching sides.
    TeamSwitch,
    /// Vote.
    Vote,
    /// Build menu.
    BuildMenu,
    /// Destroy menu.
    DestroyMenu,
    /// Disguise menu.
    DisguiseMenu,
    /// Taunt menu.
    TauntMenu,
    /// Match summary.
    MatchSummary,
    /// Map info.
    MapInfo,
    /// Server message.
    ServerMessage,
    /// Loading screen.
    Loading,
    /// Advanced options.
    AdvancedOptions,
    /// A player's own numbers.
    Stats,
    /// Contracts.
    Contracts,
    /// Trading.
    Trading,
    /// New item.
    NewItem,
    /// Item picker.
    ItemPicker,
}

impl Kind {
    /// Every screen, and what to call it.
    pub const ALL: [(Self, &'static str); 37] = [
        (Self::MainHud, "In-game"),
        (Self::MainMenu, "Main menu"),
        (Self::Scoreboard, "Scoreboard"),
        (Self::ClassSelect, "Class select"),
        (Self::TeamSelect, "Team select"),
        (Self::Spectating, "Spectating"),
        (Self::Tournament, "Spectating a tournament"),
        (Self::FreezeCam, "After dying"),
        (Self::RoundEnd, "Round results"),
        (Self::FindGame, "Find a game"),
        (Self::CasualQueue, "Casual queue"),
        (Self::CompetitiveQueue, "Competitive queue"),
        (Self::MvmQueue, "Mann vs. Machine queue"),
        (Self::Items, "Items"),
        (Self::Stats, "Stats"),
        (Self::Loadout, "Loadout"),
        (Self::Backpack, "Backpack"),
        (Self::Crafting, "Crafting"),
        (Self::Store, "Mann Co. Store"),
        (Self::Waiting, "Waiting for players"),
        (Self::TeamGoal, "Round goal"),
        (Self::Stalemate, "Sudden death"),
        (Self::TeamSwitch, "Teams switching sides"),
        (Self::Vote, "Vote"),
        (Self::BuildMenu, "Build menu"),
        (Self::DestroyMenu, "Destroy menu"),
        (Self::DisguiseMenu, "Disguise menu"),
        (Self::TauntMenu, "Taunt menu"),
        (Self::MatchSummary, "Match summary"),
        (Self::MapInfo, "Map info"),
        (Self::ServerMessage, "Server message"),
        (Self::Loading, "Loading screen"),
        (Self::AdvancedOptions, "Advanced options"),
        (Self::Contracts, "Contracts"),
        (Self::Trading, "Trading"),
        (Self::NewItem, "New item"),
        (Self::ItemPicker, "Item picker"),
    ];

    /// Whether it's the main menu, with or without something open over it.
    pub(crate) fn is_menu(self) -> bool {
        matches!(
            self,
            Self::MainMenu
                | Self::FindGame
                | Self::CasualQueue
                | Self::CompetitiveQueue
                | Self::MvmQueue
                | Self::Contracts
        )
    }

    fn page(self) -> Option<&'static game::Page> {
        Some(match self {
            Self::MainHud
            | Self::MainMenu
            | Self::FindGame
            | Self::CasualQueue
            | Self::CompetitiveQueue
            | Self::MvmQueue
            | Self::Contracts => return None,
            Self::Scoreboard => &game::SCOREBOARD,
            Self::ClassSelect => &game::CLASS_SELECT,
            Self::TeamSelect => &game::TEAM_SELECT,
            Self::Spectating => &game::SPECTATING,
            Self::Tournament => &game::TOURNAMENT,
            Self::FreezeCam => &game::FREEZE_CAM,
            Self::RoundEnd => &game::ROUND_END,
            Self::Items => &game::ITEMS,
            Self::Loadout => &game::CLASS_LOADOUT,
            Self::Backpack => &game::BACKPACK,
            Self::Crafting => &game::CRAFTING,
            Self::Store => &game::STORE,
            Self::Waiting => &game::WAITING,
            Self::TeamGoal => &game::TEAM_GOAL,
            Self::Stalemate => &game::STALEMATE,
            Self::TeamSwitch => &game::TEAM_SWITCH,
            Self::Vote => &game::VOTE,
            Self::BuildMenu => &game::BUILD_MENU,
            Self::DestroyMenu => &game::DESTROY_MENU,
            Self::DisguiseMenu => &game::DISGUISE_MENU,
            Self::TauntMenu => &game::TAUNT_MENU,
            Self::MatchSummary => &game::MATCH_SUMMARY,
            Self::MapInfo => &game::MAP_INFO,
            Self::ServerMessage => &game::SERVER_MESSAGE,
            Self::Loading => &game::LOADING,
            Self::AdvancedOptions => &game::ADVANCED_OPTIONS,
            Self::Stats => &game::STATS,
            Self::Trading => &game::TRADING,
            Self::NewItem => &game::NEW_ITEM,
            Self::ItemPicker => &game::ITEM_PICKER,
        })
    }
}

/// Which screen to show, and how.
#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Request {
    /// The screen.
    pub kind: Kind,
    /// Width of the game's window in pixels.
    pub width: i32,
    /// Height of the game's window in pixels.
    pub height: i32,
    /// Compact mode, which TF2 calls the minimal HUD.
    pub compact: bool,
    /// What's going on in the game.
    #[serde(default)]
    pub moment: Moment,
    /// Leaves out the settings, which small previews don't need.
    #[serde(default)]
    pub brief: bool,
}

/// Everything on a screen.
#[derive(Debug, Serialize)]
pub struct View {
    /// What's on it, in the order it's drawn.
    pub elements: Vec<Element>,
    /// The ids that a list should show first, in order.
    pub main: Vec<String>,
    /// The picture behind it all, if the screen has one.
    pub backdrop: Option<String>,
}

/// How a button changes with the pointer.
#[derive(Clone, Debug, Default, Serialize)]
pub struct States {
    /// While the pointer is over it.
    pub hover: Vec<StateLook>,
    /// While it's held down.
    pub press: Vec<StateLook>,
}

/// How one element looks in a state: only what changes is given.
#[derive(Clone, Debug, Serialize)]
pub struct StateLook {
    /// The element that changes: the button, or the picture inside it.
    pub id: String,
    /// Its background.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fill: Option<Colour>,
    /// Its words' colour.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub colour: Option<Colour>,
    /// Its picture.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub picture: Option<Shown>,
    /// Its border.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub border: Option<Shown>,
}

/// One thing on a screen.
#[derive(Clone, Debug, Serialize)]
pub struct Element {
    /// Stays the same between screen shapes and modes.
    pub id: String,
    /// The id of what it's inside, if that's shown too.
    pub parent: Option<String>,
    /// What a player would call it.
    pub name: String,
    /// When it's on screen, if it isn't always.
    pub note: String,
    /// What the files call it.
    pub raw: String,
    /// The kind of control, if the files say.
    pub control: Option<String>,
    /// Left, top, width and height in pixels.
    pub area: [i32; 4],
    /// Whether it's showing in an ordinary moment.
    pub shown: bool,
    /// Whether the game draws it by itself, so there are no parts to show.
    pub by_game: bool,
    /// What it says.
    pub text: Option<Text>,
    /// The picture it shows.
    pub picture: Option<Shown>,
    /// The picture behind it.
    pub border: Option<Shown>,
    /// Lines a pixel thick around it, from the outside in: left, right, top,
    /// then bottom.
    pub lines: [Vec<Colour>; 4],
    /// A solid colour behind it.
    pub fill: Option<Colour>,
    /// How round the colour's corners are, in pixels: top left, top right,
    /// bottom left, then bottom right.
    pub rounding: [i32; 4],
    /// Whether this HUD added it, so that it can be taken out again.
    pub added: bool,
    /// Whether the game's code places it, so that a HUD can't.
    pub locked: bool,
    /// What it's pinned to, if it follows something else around.
    pub follows: Option<String>,
    /// Other things on this screen that read the same lines, so they change
    /// along with it.
    pub shared: Vec<String>,
    /// The file and line that describe it.
    pub source: Option<Source>,
    /// Every value that applies to it.
    pub settings: Vec<Setting>,
    /// Quick effects on it.
    pub extras: Extras,
    /// What it's an effect of, if it's a copy that makes a shadow or a glow.
    /// It goes along with that, so it isn't listed or chosen on its own.
    pub effect_of: Option<String>,
    /// Whether it's a stand-in for something the game draws while it's
    /// played, such as a second backpack slot or a kill in the kill feed. It
    /// can't be changed or chosen by itself.
    pub sample: bool,
    /// How it looks under the pointer and while held down, for a preview.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub states: Option<States>,
    /// The screen it opens when clicked, in a preview.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub goes: Option<Kind>,
    /// Whether what's inside it scrolls, in a preview.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub scrolls: bool,
}

/// Quick effects, each with its colour and size in pixels.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Extras {
    /// A copy behind, and how far away.
    pub shadow: Option<(Colour, f64)>,
    /// Light around it, and how wide.
    pub glow: Option<(Colour, f64)>,
    /// A line around it, and how wide.
    pub outline: Option<(Colour, f64)>,
}

/// A picture on screen.
#[derive(Clone, Debug, Serialize)]
pub struct Shown {
    /// What the files call it. [`Hud::picture`] takes this.
    pub name: String,
    /// A colour to multiply it by.
    pub tint: Option<Colour>,
    /// Whether it's stretched to fill its place.
    pub stretched: bool,
    /// Whether it's repeated to fill its place.
    pub tiled: bool,
    /// The size of the corners that don't stretch: width and height in the
    /// picture's own pixels, then on screen.
    pub corners: Option<[i32; 4]>,
    /// Clockwise quarter turns that the game gives it.
    pub turns: u8,
    /// How far one of the HUD's own pictures was turned, clockwise. It's in
    /// the picture itself.
    pub degrees: f64,
    /// The part of the picture to show, if it's one of many on a sheet: left,
    /// top, width and height in the picture's own pixels.
    pub crop: Option<[i32; 4]>,
}

/// Some words on screen.
#[derive(Clone, Debug, Serialize)]
pub struct Text {
    /// What it says.
    pub words: String,
    /// The font's family name.
    pub family: String,
    /// Height of a line in pixels.
    pub pixels: i32,
    /// From 100 to 900.
    pub weight: i32,
    /// The colour of the letters.
    pub colour: Colour,
    /// Space to leave at the side it starts from, in pixels.
    pub inset: i32,
    /// 0 for left, 1 for the middle, 2 for right.
    pub across: u8,
    /// What the font does to the letters.
    pub effects: crate::scheme::Effects,
    /// 0 for top, 1 for the middle, 2 for the bottom.
    pub down: u8,
}

/// A place in a file.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Source {
    /// The file's path inside the HUD.
    pub file: String,
    /// Counting from 1.
    pub line: usize,
    /// Whose copy of the file it is.
    pub owner: Owner,
}

/// One value, as written.
#[derive(Clone, Debug, Serialize)]
pub struct Setting {
    /// Its name.
    pub key: String,
    /// Its value.
    pub value: String,
    /// Where it was written.
    pub source: Source,
}

/// A panel that covers the screen for all of a match. The game itself only
/// uses it for the round timer, so it's where things that aren't part of any
/// group can go.
pub(crate) const OPEN_SPACE: &[&str] = &["HudMatchStatus"];

/// Works out where everything goes on a screen.
pub(crate) fn scene(files: &dyn Files, request: Request) -> Result<Scene, NotFound> {
    let (screen, options) = (request.screen(), request.options());
    match request.kind.page() {
        Some(page) => page.build(files, screen, &options),
        None if request.kind == Kind::MainMenu => game::main_menu(files, screen, &options),
        None if request.kind == Kind::FindGame => game::find_game(files, screen, &options),
        None if request.kind == Kind::CasualQueue => game::casual_queue(files, screen, &options),
        None if request.kind == Kind::CompetitiveQueue => {
            game::competitive_queue(files, screen, &options)
        }
        None if request.kind == Kind::MvmQueue => game::mvm_queue(files, screen, &options),
        None if request.kind == Kind::Contracts => game::contracts(files, screen, &options),
        None => game::main_hud_with(
            files,
            screen,
            &options,
            &request.moment.meter(),
            request.moment.objective(),
        ),
    }
}

impl Request {
    fn screen(self) -> Screen {
        Screen {
            // Keeps silly numbers from the interface out of the sums.
            width: self.width.clamp(320, 16_384),
            height: self.height.clamp(240, 16_384),
        }
    }

    fn options(self) -> Options {
        Options {
            platform: Platform::current(),
            compact: self.compact,
            conditions: Vec::new(),
        }
    }
}

/// Describes a screen.
pub fn describe(hud: &Hud, request: Request) -> Result<View, NotFound> {
    let (screen, options) = (request.screen(), request.options());
    let scene = scene(hud, request)?;
    // Anything the default HUD doesn't have was added by the author, so the
    // file itself says whether it shows.
    let default = if hud.is_default() {
        ids(&scene).into_values().collect()
    } else {
        let files = |path: &str| hud.game().read(path);
        self::scene(&files, request)
            .map(|scene| ids(&scene).into_values().collect())
            .unwrap_or_default()
    };
    let mut builder = Builder::new(hud, &scene, screen, request, default);
    match request.kind.page() {
        Some(_) => builder.page(),
        None if request.kind.is_menu() => {
            builder.main_menu(&MenuButtons::load(hud, &options));
            builder.over_menu();
        }
        None => builder.main_hud(),
    }
    Ok(builder.finish())
}

/// The buttons in `GameMenu.res`, which says what they do and when. The menu's
/// own layout only says where they go.
struct MenuButtons {
    list: Vec<MenuButton>,
}

struct MenuButton {
    name: String,
    words: String,
    picture: String,
    /// Whether it shows while nobody's playing.
    at_menu: bool,
    /// What it tells the game to do.
    command: String,
}

impl MenuButtons {
    fn load(hud: &Hud, options: &Options) -> Self {
        let file = merge::load(hud, "resource/gamemenu.res", options);
        let entries = file.map(|file| file.entries).unwrap_or_default();
        let list = entries
            .iter()
            // The game skips any that don't do something.
            .filter(|entry| entry.value("command").is_some_and(|c| !c.is_empty()))
            .map(|entry| {
                let text = |key| entry.value(key).unwrap_or_default().to_owned();
                let is_on = |key| entry.value(key).map_or(0, units::whole) != 0;
                MenuButton {
                    name: entry.key.clone(),
                    words: text("label"),
                    picture: text("subimage"),
                    command: text("command"),
                    at_menu: !["OnlyInGame", "OnlyInReplay", "OnlyWhenVREnabled"]
                        .into_iter()
                        .any(is_on),
                }
            })
            .collect::<Vec<MenuButton>>();
        // Some HUDs draw their own copies of the ways to play on the menu and
        // give them no command. In the game the real entries from the list
        // of ways to play sit there instead, so a copy does what the entry
        // with the same words does.
        let plays = merge::load(hud, "resource/ui/matchmakingplaylist.res", options)
            .map(|file| {
                let mut found = Vec::new();
                plays_in(&file.entries, &mut found);
                found
            })
            .unwrap_or_default();
        let mut list = list;
        for button in &mut list {
            if button.command.trim() != "0" {
                continue;
            }
            let same =
                |(words, _): &&(String, String)| words.eq_ignore_ascii_case(button.words.trim());
            if let Some((_, command)) = plays.iter().find(same) {
                button.command = command.clone();
            }
        }
        Self { list }
    }
}

/// The words and commands of the entries in the list of ways to play.
fn plays_in(entries: &[merge::Entry], found: &mut Vec<(String, String)>) {
    for entry in entries {
        let pair = |words: &str, command: &str| {
            Some((
                entry.value(words)?.trim().to_owned(),
                entry.value(command)?.trim().to_owned(),
            ))
        };
        if let Some(play) =
            pair("labelText", "command").or_else(|| pair("button_token", "button_command"))
        {
            found.push(play);
        }
        plays_in(entry.entries(), found);
    }
}

struct Builder<'a> {
    hud: &'a Hud,
    scene: &'a Scene,
    screen: Screen,
    brief: bool,
    moment: Moment,
    /// The screen being described.
    kind: Kind,
    /// What the main menu's buttons tell the game to do, from the other file.
    commands: HashMap<PanelId, String>,
    ids: HashMap<PanelId, String>,
    /// What the default HUD has on this screen.
    default: HashSet<String>,
    owners: HashMap<String, Owner>,
    view: View,
}

/// How a panel is being presented.
struct Look<'a> {
    name: String,
    note: &'a str,
    sample: &'a str,
    /// Words that another file puts here.
    words: Option<&'a str>,
    picture: &'a str,
    parent: Option<PanelId>,
    shown: bool,
    by_game: bool,
}

impl<'a> Builder<'a> {
    fn new(
        hud: &'a Hud,
        scene: &'a Scene,
        screen: Screen,
        request: Request,
        default: HashSet<String>,
    ) -> Self {
        Self {
            hud,
            scene,
            screen,
            brief: request.brief,
            moment: request.moment,
            kind: request.kind,
            commands: HashMap::new(),
            default,
            ids: ids(scene),
            owners: HashMap::new(),
            view: View {
                elements: Vec::new(),
                main: Vec::new(),
                backdrop: None,
            },
        }
    }

    fn main_hud(&mut self) {
        let mut listed = HashSet::new();
        for group in catalogue::MAIN_HUD {
            let Some(id) = self.scene.find(group.path) else {
                continue;
            };
            listed.insert(id);
            self.view.main.push(self.ids[&id].clone());
            self.group(id, group);
        }
        self.on_their_own();
        // Everything else in the main layout, kept out of the way.
        let rest: Vec<PanelId> = self
            .scene
            .panels()
            .filter(|(id, panel)| {
                panel.parent == Some(Scene::ROOT)
                    && !listed.contains(id)
                    && !catalogue::MAIN_HUD
                        .iter()
                        .any(|g| g.path.len() > 1 && panel.name.eq_ignore_ascii_case(g.path[0]))
            })
            .map(|(id, _)| id)
            .collect();
        for id in rest {
            let panel = self.scene.panel(id);
            self.add(
                id,
                Look {
                    name: catalogue::humanise(&panel.name),
                    note: "",
                    sample: "",
                    words: None,
                    picture: "",
                    parent: None,
                    shown: false,
                    by_game: true,
                },
            );
        }
    }

    /// Things that the HUD added without making them part of a group.
    fn on_their_own(&mut self) {
        let Some(space) = self.scene.find(OPEN_SPACE) else {
            return;
        };
        for id in self.inside(space) {
            let panel = self.scene.panel(id);
            let top = panel.parent == Some(space);
            let outer = panel
                .parent
                .filter(|_| !top)
                .map(|parent| &self.ids[&parent]);
            let known = |id: &String| self.view.elements.iter().any(|e| e.id == *id);
            // Parts of the round timer are there already, and the rest of what
            // TF2 has there is for moments that aren't shown.
            if known(&self.ids[&id])
                || (top && self.default.contains(&self.ids[&id]))
                || outer.is_some_and(|outer| !known(outer))
                || panel.blocks.is_empty()
            {
                continue;
            }
            let on_screen = self.scene.visible_rect(id).is_some();
            if top && panel.visible && on_screen {
                self.view.main.push(self.ids[&id].clone());
            }
            self.add(
                id,
                Look {
                    name: catalogue::humanise(&panel.name),
                    note: "",
                    sample: "",
                    words: None,
                    picture: "",
                    parent: panel.parent.filter(|_| !top),
                    shown: panel.visible && !is_sometimes(panel),
                    by_game: is_filled_by_game(panel),
                },
            );
        }
    }

    fn group(&mut self, host: PanelId, group: &Group) {
        self.add(
            host,
            Look {
                name: group.name.to_owned(),
                note: group.note,
                sample: "",
                words: None,
                picture: "",
                parent: None,
                shown: group.when.fits(&self.moment),
                by_game: group.parts.is_empty() && !group.open,
            },
        );
        for id in self.inside(host) {
            let panel = self.scene.panel(id);
            let known = group.parts.iter().find(|part| {
                panel.parent == Some(host) && panel.name.eq_ignore_ascii_case(part.raw)
            });
            let clip = panel.name.to_ascii_lowercase();
            let shown = match known {
                // The game shows one of these pairs, whatever the files say.
                Some(_) if clip.starts_with("ammoinclip") || clip.starts_with("ammoinres") => {
                    self.moment.has_clip()
                }
                Some(_) if clip.starts_with("ammonoclip") => !self.moment.has_clip(),
                Some(Part { forced: true, .. }) => true,
                Some(_) => panel.visible,
                None if group.open => (panel.visible && !is_sometimes(panel)) || is_always(panel),
                None => panel.visible && !self.default.contains(&self.ids[&id]),
            };
            let portrait;
            let picture = match known {
                Some(part) if part.raw == "PlayerStatusClassImage" => {
                    portrait = self.moment.portrait();
                    &portrait
                }
                Some(part) => part.picture,
                None => "",
            };
            self.add(
                id,
                Look {
                    name: known.map_or_else(
                        || catalogue::humanise(&panel.name),
                        |part| part.name.to_owned(),
                    ),
                    note: "",
                    sample: known.map_or("", |part| part.sample),
                    words: None,
                    picture,
                    parent: panel.parent,
                    shown,
                    by_game: is_filled_by_game(panel),
                },
            );
        }
    }

    /// A screen of its own. Its files say what's on it.
    fn page(&mut self) {
        let mut panels = self.scene.panels();
        let Some((host, _)) = panels.find(|(_, panel)| panel.parent == Some(Scene::ROOT)) else {
            return;
        };
        self.tree(host);
    }

    /// The panels that sit over the main menu, such as the matchmaking bar.
    fn over_menu(&mut self) {
        let roots: Vec<PanelId> = self
            .scene
            .panels()
            .filter(|(_, panel)| panel.parent == Some(Scene::ROOT))
            .map(|(id, _)| id)
            .filter(|&id| {
                !self
                    .scene
                    .panel(id)
                    .name
                    .eq_ignore_ascii_case("MainMenuOverride")
            })
            .collect();
        for root in roots {
            let panel = self.scene.panel(root);
            // Something the game's code puts over the menu by itself, such
            // as the shade behind a queue. It's shown, but it can't be changed.
            if panel.blocks.is_empty() && panel.given.fill.is_some() {
                self.view.main.push(self.ids[&root].clone());
                self.add(
                    root,
                    Look {
                        name: catalogue::humanise(&panel.name),
                        note: "Made by the game",
                        sample: "",
                        words: None,
                        picture: "",
                        parent: None,
                        shown: panel.visible,
                        by_game: false,
                    },
                );
                continue;
            }
            self.tree(root);
        }
    }

    /// One panel that sits on the screen by itself, and everything in it.
    fn tree(&mut self, host: PanelId) {
        let screen = self.scene.panel(Scene::ROOT).rect;
        let whole = self.scene.panel(host);
        // Most cover the screen, and then there's no sense in moving them.
        let sheet = whole.rect.width >= screen.width || whole.blocks.is_empty();
        if !sheet {
            self.view.main.push(self.ids[&host].clone());
            self.add(
                host,
                Look {
                    name: "All of it".to_owned(),
                    note: "",
                    sample: "",
                    words: None,
                    picture: "",
                    parent: None,
                    shown: true,
                    by_game: false,
                },
            );
        }
        for id in self.inside(host) {
            let panel = self.scene.panel(id);
            let top = panel.parent == Some(host) && sheet;
            let model = Some(panel)
                .filter(|panel| is_model(panel))
                .and_then(pictures::model_name)
                .filter(|name| self.hud.has_model(name))
                .unwrap_or_default();
            // A model that fills the screen is a backdrop. If its files aren't
            // there, there's nothing to see of it here.
            // Once the game's own contents are filled in, they show instead.
            let filled = is_control(panel, "SectionedListPanel")
                && self.scene.panels().any(|(_, p)| p.parent == Some(id));
            let by_game = is_filled_by_game(panel) && model.is_empty() && !filled;
            let backdrop = by_game && panel.rect.width >= screen.width;
            let shown = panel.visible && !is_sometimes(panel) && !backdrop;
            if top && shown && self.scene.visible_rect(id).is_some() {
                self.view.main.push(self.ids[&id].clone());
            }
            // An entry in the list of ways to play fills its parts in from
            // its own settings.
            let entry = panel
                .parent
                .map(|parent| self.scene.panel(parent))
                .filter(|parent| is_control(parent, "CPlayListEntry"));
            let from_entry = |key: &str| entry.and_then(|entry| entry.setting(key));
            let is = |raw: &str| panel.name.eq_ignore_ascii_case(raw);
            let words = if is("ModeButton") {
                from_entry("button_token")
            } else if is("DescLabel") || is("DescLabelShadow") {
                from_entry("desc_token")
            } else {
                None
            };
            let entry_picture = if is("ModeImage") {
                from_entry("image_name").unwrap_or_default().to_owned()
            } else {
                String::new()
            };
            let picture = if model.is_empty() {
                entry_picture
            } else {
                model
            };
            self.add(
                id,
                Look {
                    name: catalogue::humanise(&panel.name),
                    note: "",
                    sample: "",
                    words,
                    picture: &picture,
                    parent: if top { None } else { panel.parent },
                    shown,
                    by_game,
                },
            );
        }
    }

    fn main_menu(&mut self, buttons: &MenuButtons) {
        let Some(menu) = self.scene.find(&["MainMenuOverride"]) else {
            return;
        };
        let inside = self.inside(menu);
        // Where each of the buttons in the other file belongs.
        let mut added: HashMap<PanelId, &MenuButton> = HashMap::new();
        for button in &buttons.list {
            let named = |&&id: &&PanelId| {
                let name = &self.scene.panel(id).name;
                name.eq_ignore_ascii_case(&button.name)
            };
            if let Some(&id) = inside.iter().find(named) {
                added.insert(id, button);
                self.commands.insert(id, button.command.clone());
            }
        }
        for id in inside {
            let panel = self.scene.panel(id);
            let top = panel.parent == Some(menu);
            let is = |raw: &str| panel.name.eq_ignore_ascii_case(raw);
            let known = catalogue::MENU.iter().find(|(raw, _)| is(raw));
            let button = added.get(&id);
            let shown = match button {
                // The other file has the last word on these.
                Some(button) => button.at_menu,
                None if top && catalogue::MENU_SOMETIMES.iter().any(|raw| is(raw)) => false,
                // The game always shows this one while nobody's playing.
                None => panel.visible || (top && is("Background")),
            };
            // Some HUDs park things off screen to load them early.
            let on_screen = self.scene.visible_rect(id).is_some();
            if top && (panel.visible || shown) && on_screen {
                self.view.main.push(self.ids[&id].clone());
            }
            let outer = panel.parent.and_then(|parent| added.get(&parent));
            let outmost = panel
                .parent
                .and_then(|parent| self.scene.panel(parent).parent)
                .and_then(|parent| added.get(&parent));
            let (words, mut picture) = match (outer, outmost) {
                (Some(button), _) if is("SubButton") => (Some(button.words.as_str()), ""),
                (_, Some(button)) if is("SubImage") => (None, button.picture.as_str()),
                _ => (None, ""),
            };
            if is(catalogue::MENU_CHARACTER.0) && panel.setting("image").is_none() {
                picture = catalogue::MENU_CHARACTER.1;
            }
            // Models such as the rank badge.
            let model = Some(panel)
                .filter(|panel| is_model(panel))
                .and_then(pictures::model_name)
                .filter(|name| self.hud.has_model(name))
                .unwrap_or_default();
            if !model.is_empty() {
                picture = &model;
            }
            let hidden = panel.visible && !shown;
            self.add(
                id,
                Look {
                    name: known.map_or_else(
                        || catalogue::humanise(&panel.name),
                        |(_, name)| (*name).to_owned(),
                    ),
                    note: if hidden { "Only sometimes" } else { "" },
                    sample: "",
                    words,
                    picture,
                    parent: if top { None } else { panel.parent },
                    shown,
                    by_game: false,
                },
            );
        }
        self.view.backdrop = self.backdrop();
    }

    /// The game picks one at random. If the HUD has its own, that's the one to
    /// show.
    fn backdrop(&self) -> Option<String> {
        let wide = self.screen.width as f32 / self.screen.height as f32 >= 1.6;
        let end = if wide { "_widescreen" } else { "" };
        let names =
            catalogue::MENU_BACKGROUNDS.map(|name| format!("console/background_{name}{end}"));
        let owned = names.iter().find(|name| {
            let file = format!("materials/{name}.vtf");
            self.hud.owner(&file) == Some(Owner::Hud)
        });
        Some(format!("../{}", owned.unwrap_or(&names[0])))
    }

    /// Everything inside a panel, at any depth.
    fn inside(&self, host: PanelId) -> Vec<PanelId> {
        let mut found = HashSet::from([host]);
        // Parents always come before their children.
        self.scene
            .panels()
            .filter(|(id, panel)| {
                let inside = panel.parent.is_some_and(|parent| found.contains(&parent));
                if inside {
                    found.insert(*id);
                }
                inside
            })
            .map(|(id, _)| id)
            .collect()
    }

    fn add(&mut self, id: PanelId, look: Look) {
        let panel = self.scene.panel(id);
        let Rect {
            x,
            y,
            width,
            height,
        } = self.scene.screen_rect(id);
        // The file that says where it goes is the one people want.
        let source = panel
            .settings
            .iter()
            .find(|s| s.key.eq_ignore_ascii_case("xpos"))
            .map(|s| s.layout)
            .or(panel.blocks.last().map(|b| b.layout))
            .and_then(|layout| panel.blocks.iter().rfind(|b| b.layout == layout))
            .map(|b| self.source(b.layout, b.origin.file, b.origin.line));
        let wanted = if self.brief { &[][..] } else { &panel.settings };
        let settings = wanted
            .iter()
            .map(|s| Setting {
                key: s.key.clone(),
                value: s.value.clone(),
                source: self.source(s.layout, s.origin.file, s.origin.line),
            })
            .collect();
        let element = Element {
            id: self.ids[&id].clone(),
            parent: look.parent.map(|parent| self.ids[&parent].clone()),
            name: if look.name.is_empty() {
                panel.name.clone()
            } else {
                look.name
            },
            note: look.note.to_owned(),
            raw: panel.name.clone(),
            control: panel.control.clone(),
            area: [x, y, width, height],
            shown: look.shown,
            by_game: look.by_game,
            text: self.text(panel, look.sample, look.words),
            picture: self.picture(panel, look.picture),
            border: self.border(panel),
            lines: self.lines(panel),
            fill: self.fill(panel),
            rounding: self.rounding(panel),
            added: !self.default.contains(&self.ids[&id]) && !panel.blocks.is_empty(),
            locked: panel.blocks.is_empty() || panel.fixed,
            follows: self
                .scene
                .pinned_to(id)
                .map(|pinned| self.ids[&pinned.sibling].clone()),
            shared: Vec::new(),
            source,
            settings,
            extras: self.extras(id),
            effect_of: copy_of(self.scene, id).map(|(of, _)| self.ids[&of].clone()),
            sample: false,
            states: None,
            goes: None,
            scrolls: false,
        };
        self.view.elements.push(element);
    }

    fn source(&mut self, layout: usize, file: usize, line: usize) -> Source {
        let file = &self.scene.layouts()[layout].files[file];
        let owner = match self.owners.get(file) {
            Some(&owner) => owner,
            None => {
                let owner = self.hud.owner(file).unwrap_or(Owner::Game);
                self.owners.insert(file.clone(), owner);
                owner
            }
        };
        Source {
            file: file.clone(),
            line,
            owner,
        }
    }

    /// Fills in the blanks that the game's code gives values to, on this
    /// panel or one it's inside.
    fn given_blanks(&self, panel: &Panel, words: &str) -> String {
        let mut words = words.to_owned();
        let mut at = Some(panel);
        while let Some(panel) = at {
            for (name, value) in &panel.given.blanks {
                let blank = format!("%{name}%");
                let Some(start) = words.to_ascii_lowercase().find(&blank.to_ascii_lowercase())
                else {
                    continue;
                };
                let value = match value.strip_prefix('#') {
                    Some(token) => self
                        .hud
                        .words(token)
                        .map_or_else(|| catalogue::humanise(token), str::to_owned),
                    None => value.clone(),
                };
                words.replace_range(start..start + blank.len(), &value);
            }
            at = panel.parent.map(|id| self.scene.panel(id));
        }
        words
    }

    fn text(&self, panel: &Panel, sample: &str, words: Option<&str>) -> Option<Text> {
        // The plain item meter's label comes from the game's code, by what
        // the player is holding.
        let meter = (panel.name.eq_ignore_ascii_case("ItemEffectMeterLabel")
            && self.moment.holding == Holding::Plain)
            .then_some(match self.moment.class {
                Class::Spy => "#TF_CLOAK",
                Class::Soldier => "#TF_Rage",
                Class::Sniper => "#TF_Jar",
                _ => "#TF_Ball",
            });
        let label = words
            .or(meter)
            .or(panel.given.words.as_deref())
            .or_else(|| panel.setting("labelText"));
        let usual = catalogue::SAMPLES
            .iter()
            .find(|(raw, _)| panel.name.eq_ignore_ascii_case(raw))
            .filter(|_| label.is_none_or(|label| label.trim().is_empty()));
        let sample = usual.map_or(sample, |(_, words)| words);
        let words = if !sample.is_empty() {
            sample.to_owned()
        } else {
            let label = label?;
            match label.strip_prefix('#') {
                Some(token) => self
                    .hud
                    .words(token)
                    .map_or_else(|| catalogue::humanise(token), str::to_owned),
                None => label.to_owned(),
            }
        };
        let words = self.given_blanks(panel, &words);
        let words =
            catalogue::fill_blanks(&words, &self.moment).filter(|w| !w.trim().is_empty())?;
        let words = without_marks(&words);
        let scheme = self.hud.scheme();
        let font = scheme.font(
            panel
                .given
                .font
                .as_deref()
                .or_else(|| panel.setting("font"))
                .unwrap_or("Default"),
            self.screen.height,
        )?;
        let colour = panel
            .given
            .colour
            .iter()
            .map(String::as_str)
            .chain(
                // A button's words are in the colour for how it is now.
                if is_button(panel) {
                    &["defaultFgColor_override"][..]
                } else {
                    &["fgcolor_override", "defaultFgColor_override", "fgcolor"][..]
                }
                .iter()
                .filter_map(|key| panel.setting(key)),
            )
            .find_map(|value| scheme.colour(value))
            .or_else(|| {
                let usual = if is_button(panel) {
                    "Button.TextColor"
                } else {
                    "Label.TextColor"
                };
                scheme.colour(usual)
            })
            .unwrap_or([255; 4]);
        let mut inset = panel
            .given
            .inset
            .unwrap_or_else(|| panel.setting("textinsetx").map_or(0, units::whole));
        // A button the game makes on its own has its words in the middle.
        let usual = if panel.blocks.is_empty() && is_button(panel) {
            "center"
        } else {
            "west"
        };
        let mut align = panel
            .given
            .align
            .as_deref()
            .or_else(|| panel.setting("textAlignment"))
            .unwrap_or(usual)
            .to_ascii_lowercase();
        // A check button always puts its box on the left and its words just
        // after it, whatever its file says.
        let check = panel.control.as_deref().is_some_and(|c| {
            c.eq_ignore_ascii_case("CheckButton") || c.eq_ignore_ascii_case("CExCheckButton")
        });
        // A list to choose from shows its choice from the left, like a box
        // to type in.
        if is_control(panel, "ComboBox") {
            align = "west".to_owned();
            inset = inset.max(Scale::new(self.screen.height).to_pixels(2));
        }
        if check {
            align = "west".to_owned();
            // The box is drawn with the Marlett font. The gap after it was
            // measured in the game.
            let small = panel
                .setting("smallcheckimage")
                .is_some_and(|v| units::whole(v) != 0);
            let box_font = if small { "MarlettSmall" } else { "Marlett" };
            let box_size = scheme
                .font(box_font, self.screen.height)
                .map_or(0, |f| f.pixels);
            let gap = Scale::new(self.screen.height).to_pixels(8);
            inset = box_size + gap;
        }
        Some(Text {
            effects: font.effects,
            words,
            family: font.family.to_owned(),
            pixels: font.pixels,
            weight: font.weight,
            colour,
            inset: if !check
                && panel
                    .setting("use_proportional_insets")
                    .map_or(0, units::whole)
                    > 0
            {
                Scale::new(self.screen.height).to_pixels(inset)
            } else {
                inset
            },
            // Anything else, such as "Left", is ignored, and then it's "west".
            across: match align.trim() {
                "north" | "center" | "south" => 1,
                "north-east" | "east" | "south-east" => 2,
                _ => 0,
            },
            down: if align.contains("north") {
                0
            } else if align.contains("south") {
                2
            } else {
                1
            },
        })
    }

    /// Which of a panel's two team colours to use. Some are for one team, and
    /// the rest go by the player's.
    fn team_picture(&self, panel: &Panel) -> &'static str {
        let mut outer = panel.parent;
        while let Some(id) = outer {
            let name = self.scene.panel(id).name.to_ascii_lowercase();
            if name.starts_with("red") {
                return "teambg_2";
            }
            if name.starts_with("blue") {
                return "teambg_3";
            }
            outer = self.scene.panel(id).parent;
        }
        self.moment.team_picture()
    }

    fn picture(&self, panel: &Panel, chosen: &str) -> Option<Shown> {
        let icon = panel
            .setting("icon")
            .filter(|_| is_control(panel, "CIconPanel"))
            .map(|icon| format!("icon:{icon}"));
        // An image button's usual picture takes over from its own.
        let usual = Some(panel)
            .filter(|panel| panel.name.eq_ignore_ascii_case("SubImage"))
            .and_then(|panel| panel.parent)
            .map(|id| self.scene.panel(id))
            .filter(|button| is_control(button, "CExImageButton"))
            .and_then(|button| button.setting("image_default"))
            .filter(|name| !name.trim().is_empty());
        let name = Some(chosen)
            .filter(|name| !name.is_empty())
            .or(panel.given.picture.as_deref())
            .or(usual)
            .or(icon.as_deref())
            .or_else(|| panel.setting(self.team_picture(panel)))
            .or_else(|| panel.setting("image"))
            // A plain image button shows its resting picture until a pointer
            // is over it.
            .or_else(|| {
                panel
                    .setting("inactiveimage")
                    .filter(|_| is_control(panel, "ImageButton"))
            })?
            .trim();
        if name.is_empty() {
            return None;
        }
        let number = |key: &str| panel.setting(key).map_or(0, units::whole);
        let scaled = |key: &str| Scale::new(self.screen.height).to_pixels(number(key));
        let corners = [
            number("src_corner_width"),
            number("src_corner_height"),
            scaled("draw_corner_width"),
            scaled("draw_corner_height"),
        ];
        // The controls that can keep their corners always fill their place.
        let sliced = panel.control.as_deref().is_some_and(|control| {
            ["ScalableImagePanel", "CTFImagePanel"]
                .iter()
                .any(|c| c.eq_ignore_ascii_case(control))
        });
        // A button says what colour its own picture is.
        let button = panel.parent.map(|id| self.scene.panel(id));
        let button = button.filter(|_| panel.name.eq_ignore_ascii_case("SubImage"));
        let dial = panel
            .control
            .as_deref()
            .filter(|c| c.eq_ignore_ascii_case("CTFProgressBar"));
        let tint = panel
            .given
            .tint
            .as_deref()
            .or_else(|| panel.setting("drawcolor"))
            .or_else(|| panel.setting("iconColor").filter(|_| icon.is_some()))
            .or_else(|| button.and_then(|b| b.setting("image_drawcolor")))
            .or(dial.map(|_| "TimerProgress.Active"))
            .and_then(|colour| self.hud.scheme().colour(colour));
        Some(Shown {
            name: name.to_owned(),
            tint: tint.filter(|&c| c != [255; 4]),
            tiled: number("tileImage") != 0,
            // What the game's code draws in a place of its own fills it.
            stretched: sliced
                || icon.is_some()
                || !chosen.is_empty()
                || number("scaleImage") != 0
                || (panel.blocks.is_empty() && panel.given.picture.is_some()),
            corners: Some(corners).filter(|c| sliced && c.iter().all(|&n| n > 0)),
            turns: if can_turn(panel) {
                quarter_turns(panel.setting("rotation"))
            } else {
                0
            },
            degrees: crate::pictures::looks(self.hud, name).map_or(0.0, |l| l.degrees),
            crop: None,
        })
    }

    fn border(&self, panel: &Panel) -> Option<Shown> {
        self.border_shown(self.named_border(panel)?)
    }

    fn border_shown(&self, border: &Border) -> Option<Shown> {
        let scale = Scale::new(self.screen.height);
        let [width, height, drawn_width, drawn_height] = border.corners;
        let corners = [
            width,
            height,
            scale.to_pixels(drawn_width),
            scale.to_pixels(drawn_height),
        ];
        let tint = border
            .tint
            .as_deref()
            .and_then(|name| self.hud.scheme().colour(name))
            .filter(|&c| c != [255; 4]);
        Some(Shown {
            name: border.picture.clone()?,
            tint,
            stretched: true,
            tiled: false,
            corners: Some(corners).filter(|c| c.iter().all(|&n| n > 0)),
            turns: 0,
            degrees: 0.0,
            crop: None,
        })
    }

    fn named_border(&self, panel: &Panel) -> Option<&Border> {
        let scheme = self.hud.scheme();
        panel
            .given
            .border
            .iter()
            .map(String::as_str)
            .chain(
                ["border_default", "border_override", "border"]
                    .iter()
                    .filter_map(|key| panel.setting(key)),
            )
            .find_map(|name| scheme.border(name))
            .or_else(|| {
                // Item slots that paint a border get the empty slot's from
                // the game's code.
                let paints = panel
                    .setting("paintborder")
                    .is_some_and(|v| units::whole(v) != 0);
                (paints && is_control(panel, "CItemModelPanel"))
                    .then(|| scheme.border("BackpackItemBorder"))
                    .flatten()
            })
    }

    fn lines(&self, panel: &Panel) -> [Vec<Colour>; 4] {
        // A list to choose from always has the scheme's border, unless its
        // file names another.
        let usual = || {
            is_control(panel, "ComboBox")
                .then(|| self.hud.scheme().border("ComboBoxBorder"))
                .flatten()
        };
        self.border_lines(self.named_border(panel).or_else(usual))
    }

    fn border_lines(&self, border: Option<&Border>) -> [Vec<Colour>; 4] {
        std::array::from_fn(|side| {
            let names = border.map_or(&[][..], |b| &b.lines[side]);
            let colours = names
                .iter()
                .filter_map(|name| self.hud.scheme().colour(name));
            colours.filter(|c| c[3] > 0).collect()
        })
    }

    /// The quick effects on a panel.
    fn extras(&self, id: PanelId) -> Extras {
        let scene = self.scene;
        let panel = scene.panel(id);
        let scale = Scale::new(self.screen.height);
        let mut extras = Extras::default();
        let font = |p: &Panel| {
            self.hud
                .scheme()
                .font(p.setting("font")?, self.screen.height)
                .map(|f| f.effects)
        };
        for (copy, kind) in copies(scene, id) {
            let p = scene.panel(copy);
            let colour = self.colour_of(p).unwrap_or([0, 0, 0, 255]);
            match kind {
                Copy::Shadow => {
                    let x = p.setting("xpos").map_or(0, units::whole).abs();
                    extras.shadow = Some((colour, f64::from(scale.to_pixels(x))));
                }
                Copy::Glow => {
                    let blur = font(p).map_or(0, |f| f.blur);
                    extras.glow = Some((colour, f64::from(blur)));
                }
            }
        }
        if font(panel).is_some_and(|f| f.outline) {
            extras.outline = Some(([0, 0, 0, 255], 1.0));
        }
        let image = panel.setting("image").unwrap_or_default();
        if let Some(looks) = crate::pictures::looks(self.hud, image) {
            let rect = panel.rect;
            let (sin, cos) = looks.degrees.to_radians().sin_cos();
            let inner = f64::from(rect.width) * looks.inner[0];
            let upright = inner / (cos.abs() + sin.abs() / looks.ratio.max(0.01));
            let px =
                |(c, fraction): ([u8; 4], f64)| (c, (fraction * upright * 10.0).round() / 10.0);
            extras.outline = looks.outline.map(px);
            if extras.glow.is_none() {
                extras.glow = looks.glow.map(px);
            }
        }
        extras
    }

    /// The colour that matters most about a panel: its letters, its tint or
    /// what's behind it.
    fn colour_of(&self, panel: &Panel) -> Option<Colour> {
        let scheme = self.hud.scheme();
        let first = |keys: &[&str]| {
            keys.iter()
                .find_map(|k| panel.setting(k))
                .and_then(|c| scheme.colour(c))
        };
        if panel.setting("font").is_some() {
            first(&["fgcolor_override", "defaultFgColor_override", "fgcolor"])
        } else if panel.setting("image").is_some() {
            first(&["drawcolor"]).or(Some([255; 4]))
        } else {
            first(&["fillcolor", "bgcolor_override"])
        }
    }

    fn fill(&self, panel: &Panel) -> Option<Colour> {
        let scheme = self.hud.scheme();
        let paints = panel
            .setting("paintbackground")
            .is_none_or(|v| units::whole(v) != 0);
        let colour = if let Some(fill) = panel.given.fill {
            Some(fill)
        } else if let Some(paint) = &panel.given.paint {
            scheme.colour(paint)
        } else if let Some(fill) = panel.setting("fillcolor") {
            scheme.colour(fill)
        } else if !paints {
            None
        } else if is_button(panel) {
            // Buttons have a plate unless they say otherwise. They paint it
            // in the colour for how they are now, whatever their plain
            // background colour says.
            panel
                .setting("defaultBgColor_override")
                .and_then(|name| scheme.colour(name))
                .or_else(|| scheme.colour("Button.BgColor"))
        } else if let Some(fill) = panel.setting("bgcolor_override") {
            scheme.colour(fill)
        } else {
            None
        };
        colour.filter(|c| c[3] > 0)
    }

    fn rounding(&self, panel: &Panel) -> [i32; 4] {
        // A border decides this too, and it's applied last.
        let usual = || is_button(panel).then(|| self.hud.scheme().border("ButtonBorder"))?;
        let round = match self.named_border(panel).or_else(usual) {
            Some(border) => border.round,
            None => panel.setting("PaintBackgroundType").map_or(0, units::whole) == 2,
        };
        if !round {
            return [0; 4];
        }
        let radius = (Scale::new(self.screen.height).to_pixels(8) / 2).max(8);
        let corners = panel.setting("RoundedCorners").map_or(15, units::whole);
        std::array::from_fn(|i| if corners >> i & 1 == 1 { radius } else { 0 })
    }

    /// Finds things in different groups that come from the same lines.
    fn find_shared(&mut self) {
        let places: HashMap<&str, usize> = self
            .view
            .elements
            .iter()
            .enumerate()
            .map(|(i, e)| (e.id.as_str(), i))
            .collect();
        let group = |e: &Element| {
            let mut at = e;
            while let Some(&outer) = at.parent.as_deref().and_then(|id| places.get(id)) {
                at = &self.view.elements[outer];
            }
            at.name.clone()
        };
        let mut users: HashMap<(&str, usize), Vec<String>> = HashMap::new();
        for e in &self.view.elements {
            if let Some(source) = &e.source {
                let list = users.entry((&source.file, source.line)).or_default();
                let name = group(e);
                if !list.contains(&name) {
                    list.push(name);
                }
            }
        }
        let shared: Vec<Vec<String>> = self
            .view
            .elements
            .iter()
            .map(|e| {
                let source = e.source.as_ref();
                let list = source.and_then(|s| users.get(&(s.file.as_str(), s.line)));
                let mine = group(e);
                let others = list.into_iter().flatten().filter(|name| **name != mine);
                others.cloned().collect()
            })
            .collect();
        for (e, shared) in self.view.elements.iter_mut().zip(shared) {
            e.shared = shared;
        }
    }

    fn finish(mut self) -> View {
        if !self.brief {
            self.find_shared();
        }
        // Each panel is drawn after what it's inside, and siblings go by
        // height in the stack.
        let order = draw_order(self.scene);
        let place: HashMap<&str, usize> = order
            .iter()
            .enumerate()
            .map(|(i, id)| (self.ids[id].as_str(), i))
            .collect();
        self.view.elements.sort_by_key(|e| place[e.id.as_str()]);
        // Stand-ins go on top of what they're beside.
        self.repeats();
        self.check_boxes();
        self.kill_feed();
        self.control_points();
        self.chat();
        self.preview();
        self.view
    }

    /// What a preview needs: how buttons change under the pointer, where
    /// they lead, and what scrolls.
    fn preview(&mut self) {
        let scheme = self.hud.scheme();
        let mut found: Vec<(String, Option<States>, Option<Kind>, bool)> = Vec::new();
        let at: HashMap<&str, usize> = self
            .view
            .elements
            .iter()
            .enumerate()
            .map(|(i, e)| (e.id.as_str(), i))
            .collect();
        for (panel_id, panel) in self.scene.panels() {
            let Some(id) = self.ids.get(&panel_id) else {
                continue;
            };
            let Some(e) = at.get(id.as_str()).map(|&i| &self.view.elements[i]) else {
                continue;
            };
            let colour = |keys: &[&str], usual: &str| {
                keys.iter()
                    .filter_map(|key| panel.setting(key))
                    .find_map(|value| scheme.colour(value))
                    .or_else(|| scheme.colour(usual))
            };
            let mut states = States::default();
            let image_button = is_control(panel, "CExImageButton");
            if is_button(panel) || image_button {
                for (state, fill, text, border) in [
                    (
                        "hover",
                        "armedBgColor_override",
                        "armedFgColor_override",
                        "border_armed",
                    ),
                    (
                        "press",
                        "depressedBgColor_override",
                        "depressedFgColor_override",
                        "border_depressed",
                    ),
                ] {
                    let (usual_fill, usual_text) = if state == "hover" {
                        ("Button.ArmedBgColor", "Button.ArmedTextColor")
                    } else {
                        ("Button.DepressedBgColor", "Button.DepressedTextColor")
                    };
                    let look = StateLook {
                        id: id.clone(),
                        fill: e.fill.and(colour(&[fill], usual_fill)),
                        colour: e.text.as_ref().and(colour(&[text], usual_text)),
                        picture: None,
                        border: panel
                            .setting(border)
                            .and_then(|name| scheme.border(name))
                            .and_then(|b| self.border_shown(b)),
                    };
                    let list = if state == "hover" {
                        &mut states.hover
                    } else {
                        &mut states.press
                    };
                    list.push(look);
                }
            }
            if image_button {
                // The picture inside swaps, and may change colour.
                let inside = self.scene.panels().find(|(_, p)| {
                    p.parent == Some(panel_id) && p.name.eq_ignore_ascii_case("SubImage")
                });
                if let Some((sub, _)) = inside {
                    let sub_id = self.ids.get(&sub).cloned();
                    let shown = sub_id
                        .as_ref()
                        .and_then(|i| at.get(i.as_str()))
                        .and_then(|&i| self.view.elements[i].picture.clone());
                    if let (Some(sub_id), Some(shown)) = (sub_id, shown) {
                        for (state, image, tint) in [
                            ("hover", "image_armed", "image_armedcolor"),
                            ("press", "image_selected", "image_selectedcolor"),
                        ] {
                            let name = panel
                                .setting(image)
                                .filter(|n| !n.trim().is_empty())
                                .or_else(|| {
                                    (state == "press")
                                        .then(|| panel.setting("image_armed"))
                                        .flatten()
                                })
                                .filter(|n| !n.trim().is_empty());
                            let tint = panel.setting(tint).and_then(|c| scheme.colour(c));
                            if name.is_none() && tint.is_none() {
                                continue;
                            }
                            let mut picture = shown.clone();
                            if let Some(name) = name {
                                picture.name = name.trim().to_owned();
                            }
                            if let Some(tint) = tint {
                                picture.tint = Some(tint).filter(|&c| c != [255; 4]);
                            }
                            let look = StateLook {
                                id: sub_id.clone(),
                                fill: None,
                                colour: None,
                                picture: Some(picture),
                                border: None,
                            };
                            if state == "hover" {
                                states.hover.push(look);
                            } else {
                                states.press.push(look);
                            }
                        }
                    }
                }
            }
            if is_control(panel, "ImageButton") {
                if let (Some(active), Some(shown)) = (panel.setting("activeimage"), &e.picture) {
                    let mut picture = shown.clone();
                    picture.name = active.trim().to_owned();
                    for list in [&mut states.hover, &mut states.press] {
                        list.push(StateLook {
                            id: id.clone(),
                            fill: None,
                            colour: None,
                            picture: Some(picture.clone()),
                            border: None,
                        });
                    }
                }
            }
            let has = !states.hover.is_empty() || !states.press.is_empty();
            let goes = self.goes(panel_id);
            let scrolls = [
                "ScrollableEditablePanel",
                "CScrollableList",
                "CExScrollingEditablePanel",
            ]
            .iter()
            .any(|c| is_control(panel, c));
            if has || goes.is_some() || scrolls {
                found.push((id.clone(), has.then_some(states), goes, scrolls));
            }
        }
        let at: HashMap<String, usize> = self
            .view
            .elements
            .iter()
            .enumerate()
            .map(|(i, e)| (e.id.clone(), i))
            .collect();
        for (id, states, goes, scrolls) in found {
            if let Some(&i) = at.get(&id) {
                let e = &mut self.view.elements[i];
                e.states = states;
                e.goes = goes;
                e.scrolls = scrolls;
            }
        }
    }

    /// The screen a button opens, from what it tells the game to do.
    fn goes(&self, id: PanelId) -> Option<Kind> {
        let panel = self.scene.panel(id);
        let here = self.kind;
        // A list entry's button does what the entry says.
        let command = panel
            .setting("command")
            .or_else(|| {
                let parent = self.scene.panel(panel.parent?);
                parent.setting("button_command")
            })
            // The main menu's buttons do what the other file says.
            .or_else(|| self.commands.get(&id).map(String::as_str))
            .or_else(|| self.commands.get(&panel.parent?).map(String::as_str));
        // Tabs say which page they open.
        if let Some(words) = panel.given.words.as_deref() {
            match words {
                "#Loadout" => return Some(Kind::Items),
                "#Stats" => return Some(Kind::Stats),
                _ => {}
            }
        }
        let command = command?.trim().to_ascii_lowercase();
        let back = || match here {
            Kind::Loadout | Kind::Backpack | Kind::Crafting | Kind::Stats | Kind::Trading => {
                Some(Kind::Items)
            }
            Kind::CasualQueue | Kind::CompetitiveQueue | Kind::MvmQueue => Some(Kind::FindGame),
            Kind::MainMenu | Kind::MainHud => None,
            _ if here.is_menu() || here.page().is_some() => Some(Kind::MainMenu),
            _ => None,
        };
        match command.as_str() {
            "engine open_charinfo" | "open_charinfo" | "characterloadout" => Some(Kind::Items),
            "engine open_store" | "open_store" | "startshopping" => Some(Kind::Store),
            "questlog" | "view_map" | "engine open_quest_log" => Some(Kind::Contracts),
            "find_game" | "play_competitive_or_casual" => Some(Kind::FindGame),
            "play_casual" => Some(Kind::CasualQueue),
            "play_competitive" => Some(Kind::CompetitiveQueue),
            "play_mvm" | "mannup" => Some(Kind::MvmQueue),
            "backpack" => Some(Kind::Backpack),
            "crafting" => Some(Kind::Crafting),
            "trading" => Some(Kind::Trading),
            "engine open_matchsettings" => None,
            c if c.starts_with("loadout ") => Some(Kind::Loadout),
            "back" | "close" | "nav_close" | "cancel" => back(),
            _ => None,
        }
        .filter(|&to| to != here)
    }

    /// Copies of panels that the game draws more of, such as backpack slots.
    fn repeats(&mut self) {
        // Each slot, by the panel it copies: that one first.
        let mut slots: Vec<(PanelId, Vec<Slot>)> = Vec::new();
        for (n, repeat) in self.scene.repeats().iter().enumerate() {
            let Some(first) = self.ids.get(&repeat.of).cloned() else {
                continue;
            };
            let rect = self.scene.panel(repeat.of).rect;
            let (dx, dy) = (repeat.x - rect.x, repeat.y - rect.y);
            // The panel and everything inside it, in drawing order.
            let mut family = HashSet::from([first.clone()]);
            let mut copies = Vec::new();
            for e in &self.view.elements {
                let inside = e.id == first || e.parent.as_ref().is_some_and(|p| family.contains(p));
                if !inside || e.sample {
                    continue;
                }
                family.insert(e.id.clone());
                let mut copy = e.clone();
                copy.id = format!("{}~{n}", e.id);
                if e.id != first {
                    copy.parent = e.parent.as_ref().map(|p| format!("{p}~{n}"));
                }
                copy.area[0] += dx;
                copy.area[1] += dy;
                stand_in(&mut copy);
                copies.push(copy);
            }
            self.view.elements.extend(copies);
            let here = (format!("{first}~{n}"), repeat.x, repeat.y);
            match slots.iter_mut().find(|(of, _)| *of == repeat.of) {
                Some((_, list)) => list.push(here),
                None => {
                    let rect = self.scene.panel(repeat.of).rect;
                    slots.push((repeat.of, vec![(first.clone(), rect.x, rect.y), here]));
                }
            }
        }
        for (of, list) in slots {
            self.fill_slots(of, &list);
        }
    }

    /// The box at the start of each check button, which the game draws.
    fn check_boxes(&mut self) {
        let scheme = self.hud.scheme();
        let colour = |name: &str, usual: Colour| scheme.colour(name).unwrap_or(usual);
        let fill = colour("CheckButton.BgColor", [62, 70, 55, 255]);
        let (light, dark) = (
            colour("CheckButton.Border1", [20, 20, 20, 255]),
            colour("CheckButton.Border2", [90, 90, 90, 255]),
        );
        let found: HashMap<&str, &Element> = self
            .view
            .elements
            .iter()
            .map(|e| (e.id.as_str(), e))
            .collect();
        let mut boxes = Vec::new();
        for (id, panel) in self.scene.panels() {
            let check = ["CheckButton", "CExCheckButton"]
                .iter()
                .any(|kind| is_control(panel, kind));
            if !check {
                continue;
            }
            let Some(&e) = self.ids.get(&id).and_then(|id| found.get(id.as_str())) else {
                continue;
            };
            if !e.shown {
                continue;
            }
            let small = panel
                .setting("smallcheckimage")
                .is_some_and(|v| units::whole(v) != 0);
            let font = if small { "MarlettSmall" } else { "Marlett" };
            let Some(size) = scheme
                .font(font, self.screen.height)
                .map(|f| f.pixels * 5 / 6)
            else {
                continue;
            };
            let [x, y, _, h] = e.area;
            let inset = Scale::new(self.screen.height).to_pixels(2);
            let mut square = sample_element(
                format!("{}~box", e.id),
                &e.id,
                "The box to tick",
                "CheckImage",
                [x + inset, y + (h - size) / 2, size, size],
                true,
            );
            square.fill = Some(fill).filter(|c| c[3] > 0);
            // The box's edge is drawn as letters, so it's thicker on bigger
            // screens.
            let thick = (size / 16).max(1) as usize;
            square.lines = [
                vec![light; thick],
                vec![dark; thick],
                vec![light; thick],
                vec![dark; thick],
            ];
            boxes.push(square);
        }
        self.view.elements.extend(boxes);
    }

    /// Puts sample items in slots, as the game would show someone's items.
    fn fill_slots(&mut self, of: PanelId, slots: &[Slot]) {
        let panel = self.scene.panel(of);
        let scale = Scale::new(self.screen.height);
        let number = |key: &str| panel.setting(key).map(|v| scale.to_pixels(units::whole(v)));
        let scheme = self.hud.scheme();
        // Away from the store, slots are left empty: what's in them is the
        // player's own. An empty slot has the plain border.
        if self.scene.find(&["store_panel"]).is_none() {
            let border = scheme.border("BackpackItemBorder");
            let shown = border.and_then(|b| self.border_shown(b));
            let lines = self.border_lines(border);
            for (id, _, _) in slots {
                if let Some(slot) = self.view.elements.iter_mut().find(|e| &e.id == id) {
                    slot.by_game = false;
                    if shown.is_some() || lines.iter().any(|side| !side.is_empty()) {
                        slot.border.clone_from(&shown);
                        slot.lines.clone_from(&lines);
                    }
                }
            }
            return;
        }
        // Each item's quality picks the colour round it.
        // The store's items are plain ones.
        let names = ["Unique"];
        let qualities: Vec<(Option<Shown>, [Vec<Colour>; 4])> = names
            .iter()
            .map(|name| {
                let border = scheme.border(&format!("BackpackItemBorder_{name}"));
                (
                    border.and_then(|b| self.border_shown(b)),
                    self.border_lines(border),
                )
            })
            .collect();
        let mut items = Vec::new();
        // With stand-ins in them, slots are drawn like any other panel, so
        // they go in front of what they're on.
        for (id, _, _) in slots {
            if let Some(slot) = self.view.elements.iter_mut().find(|e| &e.id == id) {
                slot.by_game = false;
            }
        }
        for (i, (id, _, _)) in slots.iter().enumerate() {
            let Some(slot) = self.view.elements.iter_mut().find(|e| &e.id == id) else {
                continue;
            };
            let (border, lines) = &qualities[(i / 3) % qualities.len()];
            if border.is_some() || lines.iter().any(|side| !side.is_empty()) {
                slot.border.clone_from(border);
                slot.lines.clone_from(lines);
            }
            let [x, y, w, h] = slot.area;
            let (left, top) = (
                x + number("model_xpos").unwrap_or(0),
                y + number("model_ypos").unwrap_or(0),
            );
            let wide = number("model_wide").unwrap_or(w).min(w);
            let tall = number("model_tall").unwrap_or(h).min(h);
            // The pictures are square, and fit inside without stretching.
            let side = wide.min(tall);
            let item = samples::ITEMS[i % samples::ITEMS.len()];
            let mut picture = slot.clone();
            picture.id = format!("{id}~item");
            picture.parent = Some(id.clone());
            picture.name = "An item".to_owned();
            picture.area = [
                left + (wide - side) / 2,
                top + (tall - side) / 2,
                side,
                side,
            ];
            picture.text = None;
            picture.border = None;
            picture.lines = Default::default();
            picture.fill = None;
            picture.picture = Some(Shown {
                name: format!("../backpack/weapons/w_models/w_{item}_large"),
                tint: None,
                stretched: true,
                tiled: false,
                corners: None,
                turns: 0,
                degrees: 0.0,
                crop: None,
            });
            stand_in(&mut picture);
            items.push(picture);
        }
        self.view.elements.extend(items);
    }

    /// The control points of a map with three, laid out as the game would.
    fn control_points(&mut self) {
        let Some(id) = self.scene.find(&["HudControlPointIcons"]) else {
            return;
        };
        let Some(holder) = self.ids.get(&id).cloned() else {
            return;
        };
        let Some(shown) = self
            .view
            .elements
            .iter()
            .find(|e| e.id == holder)
            .map(|e| e.shown)
        else {
            return;
        };
        let panel = self.scene.panel(id);
        let scale = Scale::new(self.screen.height);
        let number =
            |key: &str, usual: i32| scale.to_pixels(panel.setting(key).map_or(usual, units::whole));
        let (gap_across, gap_down) = (number("separator_width", 7), number("separator_height", 9));
        let size = number("iconsize", 24);
        let offset = number("height_offset", 0);
        let icons = ["icon_obj_blu", "icon_obj_neutral", "icon_obj_red"];
        let widest = gap_across + icons.len() as i32 * (size + gap_across);
        let tall = gap_down + size + gap_down;
        let left = (self.screen.width - widest) / 2;
        let top = self.screen.height - tall - offset;
        for (i, icon) in icons.iter().enumerate() {
            let x = left + gap_across + i as i32 * (size + gap_across);
            let mut point = sample_element(
                format!("{holder}~point{i}"),
                &holder,
                "A control point",
                "HudControlPointIcons",
                [x, top + gap_down, size, size],
                shown,
            );
            point.picture = Some(plain_picture(format!("../sprites/obj_icons/{icon}")));
            self.view.elements.push(point);
        }
    }

    /// A few lines of chat.
    fn chat(&mut self) {
        let Some(chat) = self.scene.find(&["HudChat"]) else {
            return;
        };
        // The lines go in the history, if its file is loaded.
        let id = self
            .scene
            .find(&["HudChat", "HudChatHistory"])
            .unwrap_or(chat);
        // They go with the history, where their font is chosen, or with the
        // chat as a whole if there's no file for it.
        let Some(history) = self.ids.get(&id).or_else(|| self.ids.get(&chat)).cloned() else {
            return;
        };
        let Some(shown) = self
            .view
            .elements
            .iter()
            .find(|e| e.id == history)
            .map(|e| e.shown)
        else {
            return;
        };
        let panel = self.scene.panel(id);
        let scheme = self.hud.scheme();
        let named = panel.setting("font").filter(|name| !name.trim().is_empty());
        let Some(font) = named
            .and_then(|name| scheme.font(name, self.screen.height))
            .or_else(|| scheme.font("ChatFont", self.screen.height))
            .or_else(|| scheme.font("Default", self.screen.height))
        else {
            return;
        };
        let words = scheme
            .colour("ChatTextColor")
            .unwrap_or([235, 226, 202, 255]);
        let Rect { x, y, .. } = self.scene.screen_rect(id);
        let inset = Scale::new(self.screen.height).to_pixels(2);
        let line = font.pixels + font.pixels / 5;
        for (row, (who, red, said)) in samples::CHAT.iter().enumerate() {
            let top = y + inset + row as i32 * line;
            let mut left = x + inset;
            for (part, (text, colour)) in [
                (*who, if *red { samples::RED } else { samples::BLUE }),
                (*said, words),
            ]
            .into_iter()
            .enumerate()
            {
                // Bold letters are wider.
                let bold = if font.weight >= 600 { 1.15 } else { 1.0 };
                let wide = (samples::width_of(text, font.pixels) as f32 * bold).round() as i32;
                let mut piece = sample_element(
                    format!("{history}~chat{row}{part}"),
                    &history,
                    "A chat message",
                    "HudChatHistory",
                    [left, top, wide, line],
                    shown,
                );
                piece.text = Some(Text {
                    words: text.to_owned(),
                    family: font.family.to_owned(),
                    pixels: font.pixels,
                    weight: font.weight,
                    colour,
                    inset: 0,
                    across: 0,
                    effects: font.effects,
                    down: 1,
                });
                left += wide;
                self.view.elements.push(piece);
            }
        }
    }

    /// A few kills in the kill feed, laid out as the game would.
    fn kill_feed(&mut self) {
        let Some(id) = self.scene.find(&["HudDeathNotice"]) else {
            return;
        };
        let Some(feed) = self.ids.get(&id).cloned() else {
            return;
        };
        let panel = self.scene.panel(id);
        let Some(shown) = self
            .view
            .elements
            .iter()
            .find(|e| e.id == feed)
            .map(|e| e.shown)
        else {
            return;
        };
        let scheme = self.hud.scheme();
        let scale = Scale::new(self.screen.height);
        let number = |key: &str, usual: i32| panel.setting(key).map_or(usual, units::whole);
        let colour = |key: &str, usual: Colour| {
            panel
                .setting(key)
                .and_then(|name| scheme.colour(name))
                .unwrap_or(usual)
        };
        let line = scale.to_pixels(number("LineHeight", 16)).max(1);
        let spacing = scale.to_pixels(number("LineSpacing", 4));
        let radius = scale.to_pixels(number("CornerRadius", 3));
        let right = number("RightJustify", 1) != 0;
        let icon_scale = panel
            .setting("IconScale")
            .and_then(|v| v.trim().parse::<f32>().ok())
            .unwrap_or(0.35)
            * self.screen.height as f32
            / 480.0;
        // A font that isn't there, or a blank one, is the scheme's usual font.
        let named = panel
            .setting("TextFont")
            .filter(|name| !name.trim().is_empty());
        let Some(font) = named
            .and_then(|name| scheme.font(name, self.screen.height))
            .or_else(|| scheme.font("Default", self.screen.height))
        else {
            return;
        };
        let blue = colour("TeamBlue", samples::BLUE);
        let red = colour("TeamRed", samples::RED);
        let base = colour("BaseBackgroundColor", [46, 43, 42, 220]);
        let local = colour("LocalBackgroundColor", [245, 229, 196, 200]);
        let local_words = colour("LocalPlayerColor", [0, 0, 0, 255]);
        let pad = scale.to_pixels(3).max(1);
        let Rect { x, y, width, .. } = self.scene.screen_rect(id);
        let text = |words: &str, colour: Colour| Text {
            words: words.to_owned(),
            family: font.family.to_owned(),
            pixels: font.pixels,
            weight: font.weight,
            colour,
            inset: 0,
            across: 1,
            effects: font.effects,
            down: 1,
        };
        let mut made = Vec::new();
        for (row, (killer, killer_red, weapon, victim, victim_red, mine)) in
            samples::KILLS.iter().enumerate()
        {
            let icon = samples::kill_icon(self.hud, weapon, *mine);
            let [icon_wide, icon_tall] = icon.as_ref().map_or([line * 2, line], |(_, r)| {
                [
                    (r[2] as f32 * icon_scale) as i32,
                    (r[3] as f32 * icon_scale) as i32,
                ]
            });
            let tint = |is_red: bool, me: bool| {
                if me {
                    local_words
                } else if is_red {
                    red
                } else {
                    blue
                }
            };
            let killer_wide = samples::width_of(killer, font.pixels);
            let victim_wide = samples::width_of(victim, font.pixels);
            let total = pad + killer_wide + pad + icon_wide + pad + victim_wide + pad;
            let left = if right { x + width - total } else { x };
            let top = y + row as i32 * (line + spacing);
            let base_id = format!("{feed}~kill{row}");
            let mut add = |id: String,
                           area: [i32; 4],
                           fill: Option<Colour>,
                           text: Option<Text>,
                           picture: Option<Shown>| {
                made.push(Element {
                    id,
                    parent: Some(feed.clone()),
                    name: "A kill".to_owned(),
                    note: String::new(),
                    raw: "HudDeathNotice".to_owned(),
                    control: None,
                    area,
                    shown,
                    by_game: false,
                    text,
                    picture,
                    border: None,
                    lines: Default::default(),
                    fill,
                    rounding: [radius; 4],
                    added: false,
                    locked: true,
                    follows: None,
                    shared: Vec::new(),
                    source: None,
                    settings: Vec::new(),
                    extras: Extras::default(),
                    effect_of: None,
                    sample: true,
                    states: None,
                    goes: None,
                    scrolls: false,
                });
            };
            add(
                base_id.clone(),
                [left, top, total, line],
                Some(if *mine { local } else { base }),
                None,
                None,
            );
            let mut at = left + pad;
            add(
                format!("{base_id}a"),
                [at, top, killer_wide, line],
                None,
                Some(text(killer, tint(*killer_red, *mine))),
                None,
            );
            at += killer_wide + pad;
            add(
                format!("{base_id}b"),
                [at, top + (line - icon_tall) / 2, icon_wide, icon_tall],
                None,
                None,
                icon.map(|(name, rect)| Shown {
                    name,
                    tint: None,
                    stretched: true,
                    tiled: false,
                    corners: None,
                    turns: 0,
                    degrees: 0.0,
                    crop: Some(rect),
                }),
            );
            at += icon_wide + pad;
            add(
                format!("{base_id}c"),
                [at, top, victim_wide, line],
                None,
                Some(text(victim, tint(*victim_red, false))),
                None,
            );
        }
        self.view.elements.extend(made);
    }
}

/// One slot for an item: its element's id, and where it goes in its parent.
type Slot = (String, i32, i32);

/// A stand-in with nothing in it yet, inside `parent`.
fn sample_element(
    id: String,
    parent: &str,
    name: &str,
    raw: &str,
    area: [i32; 4],
    shown: bool,
) -> Element {
    Element {
        id,
        parent: Some(parent.to_owned()),
        name: name.to_owned(),
        note: String::new(),
        raw: raw.to_owned(),
        control: None,
        area,
        shown,
        by_game: false,
        text: None,
        picture: None,
        border: None,
        lines: Default::default(),
        fill: None,
        rounding: [0; 4],
        added: false,
        locked: true,
        follows: None,
        shared: Vec::new(),
        source: None,
        settings: Vec::new(),
        extras: Extras::default(),
        effect_of: None,
        sample: true,
        states: None,
        goes: None,
        scrolls: false,
    }
}

/// A picture as the game draws it, stretched to its place.
fn plain_picture(name: String) -> Shown {
    Shown {
        name,
        tint: None,
        stretched: true,
        tiled: false,
        corners: None,
        turns: 0,
        degrees: 0.0,
        crop: None,
    }
}

/// Makes a copy into a stand-in that can't be changed or chosen.
fn stand_in(e: &mut Element) {
    e.sample = true;
    e.by_game = false;
    e.locked = true;
    e.added = false;
    e.source = None;
    e.settings.clear();
    e.shared.clear();
    e.follows = None;
    e.effect_of = None;
}

/// The copies that make a panel's shadow and glow.
pub(crate) fn copies(scene: &Scene, id: PanelId) -> Vec<(PanelId, Copy)> {
    let panel = scene.panel(id);
    let Some(parent) = panel.parent else {
        return Vec::new();
    };
    Copy::ALL
        .into_iter()
        .filter_map(|kind| {
            let copy = scene.child(parent, &format!("{}{}", panel.name, kind.suffix()))?;
            let pinned = scene.panel(copy).setting("pin_to_sibling");
            pinned
                .is_some_and(|to| to.eq_ignore_ascii_case(&panel.name))
                .then_some((copy, kind))
        })
        .collect()
}

/// What a copy makes an effect of, and which.
pub(crate) fn copy_of(scene: &Scene, id: PanelId) -> Option<(PanelId, Copy)> {
    let panel = scene.panel(id);
    let kind = Copy::ALL.into_iter().find(|kind| {
        let name = panel.name.to_ascii_lowercase();
        name.ends_with(&kind.suffix().to_ascii_lowercase())
    })?;
    let original = &panel.name[..panel.name.len() - kind.suffix().len()];
    let sibling = scene.child(panel.parent?, original)?;
    copies(scene, sibling)
        .into_iter()
        .any(|(copy, _)| copy == id)
        .then_some((sibling, kind))
}

/// Which value decides a colour, and the panel that has it. It's the one that
/// shows now, or else the one that the game would use.
pub(crate) fn colour_key(
    scene: &Scene,
    id: PanelId,
    part: Painted,
) -> Option<(PanelId, &'static str)> {
    let panel = scene.panel(id);
    let first = |keys: &[&'static str]| keys.iter().copied().find(|k| panel.setting(k).is_some());
    let key = match part {
        Painted::Letters => first(&["fgcolor_override", "defaultFgColor_override", "fgcolor"])
            .unwrap_or(if is_button(panel) {
                "defaultFgColor_override"
            } else if is_control(panel, "CExLabel") {
                "fgcolor"
            } else {
                "fgcolor_override"
            }),
        Painted::Background => {
            let paints = panel
                .setting("paintbackground")
                .is_none_or(|v| units::whole(v) != 0);
            let shown = first(&["fillcolor", "bgcolor_override", "defaultBgColor_override"]);
            shown
                .filter(|&key| paints || key == "fillcolor")
                .unwrap_or(if is_button(panel) {
                    "defaultBgColor_override"
                } else if is_control(panel, "ImagePanel") {
                    "fillcolor"
                } else {
                    "bgcolor_override"
                })
        }
        Painted::Picture if is_control(panel, "CIconPanel") => "iconColor",
        Painted::Picture if panel.name.eq_ignore_ascii_case("SubImage") => {
            // A button says what colour its own picture is.
            let button = panel
                .parent
                .filter(|_| panel.setting("drawcolor").is_none())?;
            return Some((button, "image_drawcolor"));
        }
        Painted::Picture => "drawcolor",
    };
    Some((id, key))
}

fn is_always(panel: &Panel) -> bool {
    catalogue::ALWAYS
        .iter()
        .any(|raw| panel.name.eq_ignore_ascii_case(raw))
}

fn is_sometimes(panel: &Panel) -> bool {
    catalogue::SOMETIMES
        .iter()
        .any(|raw| panel.name.eq_ignore_ascii_case(raw))
}

/// Whether the game draws something here that a file can't describe, like a 3D
/// model or a list of players.
fn is_filled_by_game(panel: &Panel) -> bool {
    [
        "CAvatarImagePanel",
        "CItemModelPanel",
        "CModelPanel",
        "CTFPlayerModelPanel",
        "SectionedListPanel",
    ]
    .iter()
    .any(|kind| is_control(panel, kind))
}

/// Whether the game turns its picture when it says `rotation`.
pub(crate) fn can_turn(panel: &Panel) -> bool {
    ["ImagePanel", "CTFImagePanel"]
        .iter()
        .any(|kind| is_control(panel, kind))
}

/// Clockwise quarter turns, from what the files say. The game calls 1
/// clockwise and 2 the other way, but on screen they come out the other way
/// round: a fade turned with 1 at the right edge of the queue panels is
/// darkest at that edge. 3 is upside down.
pub(crate) fn quarter_turns(value: Option<&str>) -> u8 {
    match value.map_or(0, units::whole) {
        1 => 3,
        2 => 1,
        3 => 2,
        _ => 0,
    }
}

/// Whether it shows a 3D model that the HUD picks.
pub(crate) fn is_model(panel: &Panel) -> bool {
    ["CModelPanel", "CBaseModelPanel", "CModelImagePanel"]
        .iter()
        .any(|kind| is_control(panel, kind))
}

fn is_control(panel: &Panel, kind: &str) -> bool {
    let control = panel.control.as_deref();
    control.is_some_and(|c| c.eq_ignore_ascii_case(kind))
}

/// Takes out the marks for keyboard shortcuts, as in `&Cancel`, and fills in
/// places where the game puts a number.
fn without_marks(words: &str) -> String {
    let mut result = String::new();
    let mut letters = words.chars();
    while let Some(c) = letters.next() {
        if c == '&' {
            result.extend(letters.next());
        } else {
            result.push(c);
        }
    }
    result.replace("%s1", "10")
}

fn is_button(panel: &Panel) -> bool {
    ["CExImageButton", "CExButton", "Button"]
        .iter()
        .any(|kind| {
            panel
                .control
                .as_deref()
                .is_some_and(|c| c.eq_ignore_ascii_case(kind))
        })
}

fn draw_order(scene: &Scene) -> Vec<PanelId> {
    let mut children: HashMap<PanelId, Vec<PanelId>> = HashMap::new();
    for (id, panel) in scene.panels() {
        if let Some(parent) = panel.parent {
            children.entry(parent).or_default().push(id);
        }
    }
    for list in children.values_mut() {
        // On a tie, the first one ends up on top if it was raised, because the
        // game moves each later one up only as far as it has to.
        list.sort_by(|&a, &b| {
            let z = scene.panel(a).z;
            let tie = if z > 0 { b.cmp(&a) } else { a.cmp(&b) };
            z.cmp(&scene.panel(b).z).then(tie)
        });
    }
    let mut order = Vec::new();
    let mut waiting = vec![Scene::ROOT];
    while let Some(id) = waiting.pop() {
        order.push(id);
        if let Some(list) = children.get(&id) {
            waiting.extend(list.iter().rev());
        }
    }
    order
}

/// A name for each panel that doesn't depend on the screen: its path, with a
/// number if that's taken.
pub(crate) fn ids(scene: &Scene) -> HashMap<PanelId, String> {
    let mut ids: HashMap<PanelId, String> = HashMap::new();
    let mut taken: HashMap<String, usize> = HashMap::new();
    for (id, panel) in scene.panels() {
        let mut path = panel.name.to_ascii_lowercase();
        if let Some(parent) = panel.parent.filter(|&p| p != Scene::ROOT) {
            path = format!("{}/{path}", ids[&parent]);
        }
        let count = taken.entry(path.clone()).or_insert(0);
        *count += 1;
        if *count > 1 {
            path = format!("{path}#{count}");
        }
        ids.insert(id, path);
    }
    ids
}

/// One change an animation makes to an element, for a preview to play.
#[derive(Clone, Debug, Serialize)]
pub struct Motion {
    /// The element it changes.
    pub id: String,
    /// What changes: `x`, `y`, `w`, `h`, `alpha`, `fg`, `bg` or `visible`.
    pub property: String,
    /// What a number becomes: pixels on the screen, or 0 to 255.
    pub to: f64,
    /// What a colour becomes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub colour: Option<Colour>,
    /// How it gets there, as the game names it, in lower case.
    pub curve: String,
    /// The curve's own number, such as how fast a pulse is.
    pub param: f32,
    /// When it starts, in seconds.
    pub start: f32,
    /// How long it takes, in seconds.
    pub duration: f32,
}

/// The animations that change something on a screen, by name.
pub fn animations(hud: &Hud, request: Request) -> Result<Vec<String>, NotFound> {
    let scene = scene(hud, request)?;
    let names: HashSet<String> = scene
        .panels()
        .map(|(_, p)| p.name.to_ascii_lowercase())
        .collect();
    let library = hud_layout::animations::Library::read(hud);
    let mut out: Vec<String> = library
        .names()
        .filter(|event| {
            library
                .panels(event)
                .iter()
                .any(|p| names.contains(&p.to_ascii_lowercase()))
        })
        .map(str::to_owned)
        .collect();
    out.sort_by_key(|e| e.to_ascii_lowercase());
    Ok(out)
}

/// What an animation does to the elements on a screen, over time.
pub fn animate(hud: &Hud, request: Request, event: &str) -> Result<Vec<Motion>, NotFound> {
    let scene = scene(hud, request)?;
    let ids = ids(&scene);
    let scale = scene.scale();
    let scheme = hud.scheme();
    let mut out = Vec::new();
    for step in hud_layout::animations::timeline(hud, event) {
        let found: Vec<PanelId> = scene
            .panels()
            .filter(|(_, p)| p.name.eq_ignore_ascii_case(&step.panel))
            .map(|(id, _)| id)
            .collect();
        for panel in found {
            let Some(id) = ids.get(&panel) else {
                continue;
            };
            let rect = scene.panel(panel).rect;
            let on_screen = scene.screen_rect(panel);
            let space = scene
                .panel(panel)
                .parent
                .map_or(scene.panel(Scene::ROOT).rect, |p| scene.panel(p).rect);
            let space = units::Space {
                width: space.width,
                height: space.height,
            };
            let mut push = |property: &str, to: f64, colour: Option<Colour>| {
                out.push(Motion {
                    id: id.clone(),
                    property: property.to_owned(),
                    to,
                    colour,
                    curve: step.curve.clone(),
                    param: step.param,
                    start: step.start,
                    duration: step.duration,
                });
            };
            let value = step.value.as_str();
            let mut pair = value.split_whitespace();
            match step.property.as_str() {
                "xpos" => {
                    let x = units::position(value, rect.width, space.width, scale);
                    push("x", f64::from(on_screen.x + x - rect.x), None);
                }
                "ypos" => {
                    let y = units::position(value, rect.height, space.height, scale);
                    push("y", f64::from(on_screen.y + y - rect.y), None);
                }
                "position" => {
                    if let (Some(x), Some(y)) = (pair.next(), pair.next()) {
                        let x = units::position(x, rect.width, space.width, scale);
                        let y = units::position(y, rect.height, space.height, scale);
                        push("x", f64::from(on_screen.x + x - rect.x), None);
                        push("y", f64::from(on_screen.y + y - rect.y), None);
                    }
                }
                "wide" | "tall" | "size" => {
                    let (w, h) = match step.property.as_str() {
                        "wide" => (Some(value), None),
                        "tall" => (None, Some(value)),
                        _ => (pair.next(), pair.next()),
                    };
                    let (width, height) =
                        units::size(w, h, (rect.width, rect.height), space, scale);
                    if w.is_some() {
                        push("w", f64::from(width), None);
                    }
                    if h.is_some() {
                        push("h", f64::from(height), None);
                    }
                }
                "alpha" => push("alpha", f64::from(units::whole(value)), None),
                "visible" => push("visible", f64::from(units::whole(value)), None),
                "fgcolor" | "bgcolor" => {
                    if let Some(colour) = scheme.colour(value) {
                        let what = if step.property == "fgcolor" {
                            "fg"
                        } else {
                            "bg"
                        };
                        push(what, 0.0, Some(colour));
                    }
                }
                _ => {}
            }
        }
    }
    Ok(out)
}
