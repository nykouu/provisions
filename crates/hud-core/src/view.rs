//! Describes one screen of a HUD, ready to draw.

use std::collections::{HashMap, HashSet};

use hud_layout::merge::{self, Files, NotFound, Options, Platform};
use hud_layout::units::Scale;
use hud_layout::{game, units, Panel, PanelId, Rect, Scene, Screen};
use serde::{Deserialize, Serialize};

use crate::catalogue::{self, Group, Part};
use crate::edit::Painted;
use crate::moment::Moment;
use crate::scheme::{Border, Colour};
use crate::{pictures, Hud, Owner};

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
}

impl Kind {
    /// Every screen, and what to call it.
    pub const ALL: [(Self, &'static str); 9] = [
        (Self::MainHud, "In-game"),
        (Self::MainMenu, "Main menu"),
        (Self::Scoreboard, "Scoreboard"),
        (Self::ClassSelect, "Class select"),
        (Self::TeamSelect, "Team select"),
        (Self::Spectating, "Spectating"),
        (Self::Tournament, "Spectating a tournament"),
        (Self::FreezeCam, "After dying"),
        (Self::RoundEnd, "Round results"),
    ];

    fn page(self) -> Option<&'static game::Page> {
        Some(match self {
            Self::MainHud | Self::MainMenu => return None,
            Self::Scoreboard => &game::SCOREBOARD,
            Self::ClassSelect => &game::CLASS_SELECT,
            Self::TeamSelect => &game::TEAM_SELECT,
            Self::Spectating => &game::SPECTATING,
            Self::Tournament => &game::TOURNAMENT,
            Self::FreezeCam => &game::FREEZE_CAM,
            Self::RoundEnd => &game::ROUND_END,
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

/// One thing on a screen.
#[derive(Debug, Serialize)]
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
}

/// A picture on screen.
#[derive(Debug, Serialize)]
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
}

/// Some words on screen.
#[derive(Debug, Serialize)]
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
#[derive(Debug, Serialize)]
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
        None => game::main_hud(files, screen, &options, &request.moment.meter()),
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
        None if request.kind == Kind::MainMenu => {
            builder.main_menu(&MenuButtons::load(hud, &options));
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
                    at_menu: !["OnlyInGame", "OnlyInReplay", "OnlyWhenVREnabled"]
                        .into_iter()
                        .any(is_on),
                }
            })
            .collect();
        Self { list }
    }
}

struct Builder<'a> {
    hud: &'a Hud,
    scene: &'a Scene,
    screen: Screen,
    brief: bool,
    moment: Moment,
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
            let by_game = is_filled_by_game(panel) && model.is_empty();
            let backdrop = by_game && panel.rect.width >= screen.width;
            let shown = panel.visible && !is_sometimes(panel) && !backdrop;
            if top && shown && self.scene.visible_rect(id).is_some() {
                self.view.main.push(self.ids[&id].clone());
            }
            self.add(
                id,
                Look {
                    name: catalogue::humanise(&panel.name),
                    note: "",
                    sample: "",
                    words: None,
                    picture: &model,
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

    fn text(&self, panel: &Panel, sample: &str, words: Option<&str>) -> Option<Text> {
        let label = words.or_else(|| panel.setting("labelText"));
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
        let words =
            catalogue::fill_blanks(&words, &self.moment).filter(|w| !w.trim().is_empty())?;
        let words = without_marks(&words);
        let scheme = self.hud.scheme();
        let font = scheme.font(
            panel.setting("font").unwrap_or("Default"),
            self.screen.height,
        )?;
        let colour = ["fgcolor_override", "defaultFgColor_override", "fgcolor"]
            .iter()
            .filter_map(|key| panel.setting(key))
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
        let inset = panel.setting("textinsetx").map_or(0, units::whole);
        let align = panel
            .setting("textAlignment")
            .unwrap_or("west")
            .to_ascii_lowercase();
        Some(Text {
            words,
            family: font.family.to_owned(),
            pixels: font.pixels,
            weight: font.weight,
            colour,
            inset: if panel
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
        let name = Some(chosen)
            .filter(|name| !name.is_empty())
            .or(icon.as_deref())
            .or_else(|| panel.setting(self.team_picture(panel)))
            .or_else(|| panel.setting("image"))?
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
            .setting("drawcolor")
            .or_else(|| panel.setting("iconColor").filter(|_| icon.is_some()))
            .or_else(|| button.and_then(|b| b.setting("image_drawcolor")))
            .or(dial.map(|_| "TimerProgress.Active"))
            .and_then(|colour| self.hud.scheme().colour(colour));
        Some(Shown {
            name: name.to_owned(),
            tint: tint.filter(|&c| c != [255; 4]),
            tiled: number("tileImage") != 0,
            stretched: sliced || icon.is_some() || !chosen.is_empty() || number("scaleImage") != 0,
            corners: Some(corners).filter(|c| sliced && c.iter().all(|&n| n > 0)),
        })
    }

    fn border(&self, panel: &Panel) -> Option<Shown> {
        let border = self.named_border(panel)?;
        let scale = Scale::new(self.screen.height);
        let [width, height, drawn_width, drawn_height] = border.corners;
        let corners = [
            width,
            height,
            scale.to_pixels(drawn_width),
            scale.to_pixels(drawn_height),
        ];
        Some(Shown {
            name: border.picture.clone()?,
            tint: None,
            stretched: true,
            tiled: false,
            corners: Some(corners).filter(|c| c.iter().all(|&n| n > 0)),
        })
    }

    fn named_border(&self, panel: &Panel) -> Option<&Border> {
        ["border_default", "border_override", "border"]
            .iter()
            .filter_map(|key| panel.setting(key))
            .find_map(|name| self.hud.scheme().border(name))
    }

    fn lines(&self, panel: &Panel) -> [Vec<Colour>; 4] {
        std::array::from_fn(|side| {
            let names = self.named_border(panel).map_or(&[][..], |b| &b.lines[side]);
            let colours = names
                .iter()
                .filter_map(|name| self.hud.scheme().colour(name));
            colours.filter(|c| c[3] > 0).collect()
        })
    }

    fn fill(&self, panel: &Panel) -> Option<Colour> {
        let scheme = self.hud.scheme();
        let paints = panel
            .setting("paintbackground")
            .is_none_or(|v| units::whole(v) != 0);
        let colour = if let Some(fill) = panel.setting("fillcolor") {
            scheme.colour(fill)
        } else if !paints {
            None
        } else if let Some(fill) = panel.setting("bgcolor_override") {
            scheme.colour(fill)
        } else if is_button(panel) {
            // Buttons have a plate unless they say otherwise.
            panel
                .setting("defaultBgColor_override")
                .and_then(|name| scheme.colour(name))
                .or_else(|| scheme.colour("Button.BgColor"))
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
        self.view
    }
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

/// Whether it shows a 3D model that the HUD picks.
pub(crate) fn is_model(panel: &Panel) -> bool {
    is_control(panel, "CModelPanel")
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
