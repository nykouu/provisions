//! Changes a HUD: moving things, resizing them, and so on.
//!
//! Each change works out which values have to be different, then edits only
//! those values in the HUD's own files. A file that the HUD leaves to the game
//! is copied into the HUD first, and one that's shared through `#base` is left
//! alone: the new value goes in the file that uses it.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt;

use hud_kv::{Document, EditError, NodeId};
use hud_layout::merge::{Files, NotFound};
use hud_layout::units::{self, Space};
use hud_layout::{PanelId, Rect, Scene};
use serde::{Deserialize, Serialize};

use crate::assets::{AssetError, FontFile, Shape};
use crate::hud::{can_edit, Encoding};
use crate::scheme;
use crate::view::{self, Kind, Request};
use crate::{Clip, Hud, Owner};

/// A change to make.
#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "do", rename_all = "kebab-case")]
pub enum Change {
    /// Moves or resizes something, along with everything inside it.
    Place {
        /// Which element.
        id: String,
        /// An area in pixels: left, top, width and height.
        from: [f64; 4],
        /// Where that area should end up.
        to: [f64; 4],
        /// Whether the letters grow and shrink too.
        letters: bool,
    },
    /// Measures something from another part of the screen, without moving it.
    Anchor {
        /// Which element.
        id: String,
        /// 0 for left, 1 for the middle, 2 for right.
        across: u8,
        /// 0 for top, 1 for the middle, 2 for the bottom.
        down: u8,
    },
    /// Changes a colour.
    Colour {
        /// Which element.
        id: String,
        /// What has the colour.
        part: Painted,
        /// Red, green, blue and opacity.
        colour: [u8; 4],
    },
    /// Makes an element's letters exactly this many pixels tall.
    Letters {
        /// Which element.
        id: String,
        /// Height of a line.
        pixels: f64,
    },
    /// Writes one value as it is.
    Set {
        /// Which element.
        id: String,
        /// The value's name.
        key: String,
        /// The new value.
        value: String,
    },
    /// Shows another picture. It's shaped to fit, not stretched.
    Picture {
        /// Which element.
        id: String,
        /// What to call it.
        name: String,
        /// The picture, which the app reads from wherever it is.
        #[serde(skip)]
        picture: Option<Clip>,
        /// For an image button, when it shows this picture instead: while
        /// the pointer is over it, or while it's held down.
        #[serde(default)]
        when: Moment,
    },
    /// Adds something: an image, some text, or with `shape`, a shape.
    Add {
        /// An element of the group that it should move with. Empty for
        /// something that stands on its own.
        #[serde(default)]
        id: String,
        /// Where it goes, in pixels: left, top, width and height.
        area: [f64; 4],
        /// What it says. Empty if it's a picture.
        #[serde(default)]
        words: String,
        /// What to call it, if it's a picture.
        #[serde(default)]
        name: String,
        /// The picture itself.
        #[serde(skip)]
        picture: Option<Clip>,
        /// A shape instead of an image or text.
        #[serde(default)]
        shape: Option<ShapeKind>,
    },
    /// Puts something in front of what's beside it, or behind.
    Stack {
        /// Which element.
        id: String,
        /// Whether it goes to the front.
        front: bool,
    },
    /// Adds an effect, changes it or takes it away.
    Effect {
        /// Which element.
        id: String,
        /// Which effect, and how it should be.
        effect: Effect,
    },
    /// Turns a picture clockwise to some angle. The game can only turn its own
    /// pictures by quarter turns, so those are rounded to one.
    Rotate {
        /// Which element.
        id: String,
        /// How far from upright.
        degrees: f64,
    },
    /// Takes out something that the HUD added.
    Remove {
        /// Which element.
        id: String,
    },
    /// Writes an element's letters in another typeface.
    Font {
        /// Which element.
        id: String,
        /// The typeface.
        family: String,
        /// Whether to change everything that uses the same font.
        everywhere: bool,
        /// The typeface's file, if it isn't the game's or the HUD's already.
        #[serde(skip)]
        file: Option<FontFile>,
    },
    /// Replaces the text of a whole file.
    File {
        /// Its path in the HUD.
        path: String,
        /// Everything it should say.
        text: String,
    },
    /// Puts something back as it was when the HUD was opened.
    Reset {
        /// Which element.
        id: String,
    },
}

/// A shape to add.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum ShapeKind {
    /// Drawn by the game, so it stays sharp at any size.
    Rectangle,
    /// Also drawn by the game, with corners that it rounds by itself.
    Rounded,
    /// The rest are images, which a tint can colour. This one is round.
    Ellipse,
    /// Pointing up.
    Triangle,
    /// With five points.
    Star,
    /// A square on its corner.
    Diamond,
}

impl ShapeKind {
    fn name(self) -> &'static str {
        match self {
            Self::Rectangle => "rectangle",
            Self::Rounded => "rounded",
            Self::Ellipse => "ellipse",
            Self::Triangle => "triangle",
            Self::Star => "star",
            Self::Diamond => "diamond",
        }
    }
}

/// A quick effect. Without a colour, it's taken away.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Effect {
    /// A copy behind, some pixels down and to the right.
    Shadow {
        /// Its colour.
        colour: Option<[u8; 4]>,
        /// How far, in pixels.
        distance: f64,
    },
    /// Light around it, some pixels wide.
    Glow {
        /// Its colour.
        colour: Option<[u8; 4]>,
        /// How wide, in pixels.
        size: f64,
    },
    /// A line around it. TF2 draws them around letters itself, always black
    /// and a pixel wide.
    Outline {
        /// Its colour.
        colour: Option<[u8; 4]>,
        /// How wide, in pixels.
        size: f64,
    },
}

/// Copies of a panel that make an effect. They're pinned to it, so they go
/// where it goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Copy {
    Shadow,
    Glow,
}

impl Copy {
    pub(crate) const ALL: [Self; 2] = [Self::Shadow, Self::Glow];

    pub(crate) fn suffix(self) -> &'static str {
        match self {
            Self::Shadow => "_Shadow",
            Self::Glow => "_Glow",
        }
    }
}

/// What to change about how one of the HUD's own images looks. `None` leaves
/// it as it is.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Restyle {
    pub(crate) degrees: Option<f64>,
    pub(crate) outline: Option<Option<([u8; 4], f64)>>,
    pub(crate) glow: Option<Option<([u8; 4], f64)>>,
}

/// Something new to put on screen.
enum New {
    Image(String),
    Text(String),
    Box { rounded: bool },
}

/// When an image button shows a picture.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Moment {
    /// Most of the time.
    #[default]
    Always,
    /// While the pointer is over it.
    Hovered,
    /// While it's being clicked.
    Clicked,
}

impl Moment {
    /// The button's value for this picture.
    pub fn key(self) -> &'static str {
        match self {
            Self::Always => "image_default",
            Self::Hovered => "image_armed",
            Self::Clicked => "image_selected",
        }
    }
}

/// Something that has a colour.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Painted {
    /// The letters of some words.
    Letters,
    /// What's behind an element.
    Background,
    /// A picture, whose own colours are multiplied by this one.
    #[serde(alias = "image")]
    Picture,
}

/// What a change can give an element, which is also what goes back on a reset.
const KEPT: [&str; 24] = [
    "xpos",
    "ypos",
    "zpos",
    "wide",
    "tall",
    "font",
    "image",
    "teambg_1",
    "teambg_2",
    "teambg_3",
    "labelText",
    "textAlignment",
    "visible",
    "fgcolor",
    "fgcolor_override",
    "defaultFgColor_override",
    "fillcolor",
    "bgcolor_override",
    "defaultBgColor_override",
    "paintbackground",
    "drawcolor",
    "iconColor",
    "image_drawcolor",
    "rotation",
];

/// Where the edits stand.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Status {
    /// Whether there's anything to undo.
    pub can_undo: bool,
    /// Whether there's anything to redo.
    pub can_redo: bool,
    /// Whether anything isn't saved yet.
    pub unsaved: bool,
}

/// Why a change wasn't made. Nothing has been changed.
#[derive(Debug)]
pub enum ChangeError {
    /// The screen's layout is missing.
    Missing(NotFound),
    /// There's no such element at this screen size.
    Gone,
    /// The game decides this in its own code.
    Locked,
    /// A file can't take the change.
    File(String, EditError),
    /// The new picture or font can't be used.
    Asset(AssetError),
    /// It comes with the game, so the game needs it.
    NotAdded,
    /// The game fills this whole group in, so nothing else would show.
    NoRoom,
    /// It isn't a text file of a HUD.
    NotAHudFile(String),
    /// Only buttons notice the pointer.
    NotAButton,
}

impl fmt::Display for ChangeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Missing(error) => write!(f, "The HUD can't be read: {error}."),
            Self::Gone => f.write_str("That isn't on this screen any more."),
            Self::Locked => f.write_str("TF2 decides this, so a HUD can't change it."),
            Self::Asset(error) => error.fmt(f),
            Self::NotAdded => f.write_str(
                "This comes with TF2, so it can't be taken out. Only things you added can.",
            ),
            Self::NoRoom => {
                f.write_str("TF2 fills this in by itself. Choose something else to add it to.")
            }
            Self::NotAHudFile(path) => write!(f, "{path} isn't a file that a HUD can change."),
            Self::File(file, error) => write!(f, "{file} can't be changed: {error}."),
            Self::NotAButton => f.write_str(
                "Only image buttons notice the pointer, so only they can change when hovered or clicked.",
            ),
        }
    }
}

impl std::error::Error for ChangeError {}

/// One value that should be different.
#[derive(Clone)]
struct Set {
    panel: PanelId,
    key: &'static str,
    value: String,
}

impl Hud {
    /// Makes a change to a screen. Changes in a row with the same label that
    /// isn't empty are undone together.
    pub fn change(
        &mut self,
        request: Request,
        change: &Change,
        label: &str,
    ) -> Result<Status, ChangeError> {
        let result = self.make(request, change);
        match result {
            Ok(()) => self.edits.finish(label),
            Err(_) => self.edits.abandon(),
        }
        self.forget_scheme();
        result.map(|()| self.status())
    }

    /// Takes back the last change.
    pub fn undo(&mut self) -> Status {
        self.edits.undo();
        self.forget_scheme();
        self.status()
    }

    /// Makes the last undone change again.
    pub fn redo(&mut self) -> Status {
        self.edits.redo();
        self.forget_scheme();
        self.status()
    }

    /// Where the edits stand.
    pub fn status(&self) -> Status {
        Status {
            can_undo: self.edits.can_undo(),
            can_redo: self.edits.can_redo(),
            unsaved: self.edits.unsaved().next().is_some(),
        }
    }

    fn make(&mut self, request: Request, change: &Change) -> Result<(), ChangeError> {
        if let Change::File { path, text } = change {
            if !can_edit(path) || path.chars().any(char::is_uppercase) {
                return Err(ChangeError::NotAHudFile(path.clone()));
            }
            let encoding = self
                .read(path)
                .map_or(Encoding::Utf8, |bytes| Encoding::of(&bytes).0);
            self.put(path, Some(encoding.write(text)));
            return Ok(());
        }
        let scene = view::scene(self, request).map_err(ChangeError::Missing)?;
        let ids = view::ids(&scene);
        let find = |wanted: &str| {
            let found = ids.iter().find(|(_, id)| *id == wanted);
            found.map(|(&panel, _)| panel).ok_or(ChangeError::Gone)
        };
        let edit = Edit {
            scene: &scene,
            compact: request.compact,
        };
        match change {
            Change::Place {
                id,
                from,
                to,
                letters,
            } => {
                let panel = find(id)?;
                if scene.panel(panel).blocks.is_empty() || scene.panel(panel).fixed {
                    return Err(ChangeError::Locked);
                }
                let map = Map::new(*from, *to);
                let mut sets = edit.place(panel, &map);
                if *letters && map.grows() {
                    sets.extend(edit.scale_letters(self, &edit.inside(panel), map.down)?);
                }
                edit.write(self, &sets)
            }
            Change::Anchor { id, across, down } => {
                let panel = find(id)?;
                // Some groups are a see-through sheet over the whole screen.
                // It's what's on it that needs to stick somewhere.
                let mut sets = Vec::new();
                if edit.is_sheet(panel) {
                    for (id, inner) in scene.panels() {
                        if inner.parent == Some(panel) && scene.visible_rect(id).is_some() {
                            sets.extend(edit.anchor(id, *across, *down).unwrap_or_default());
                        }
                    }
                } else {
                    sets = edit.anchor(panel, *across, *down)?;
                }
                edit.write(self, &sets)
            }
            Change::Letters { id, pixels } => {
                let panel = find(id)?;
                let font = scene.panel(panel).setting("font").map(str::to_owned);
                let font = font.ok_or(ChangeError::Locked)?;
                let height = scene.panel(Scene::ROOT).rect.height;
                let pixels = pixels.round().clamp(1.0, 2000.0) as i32;
                let value = scheme::font_in_pixels(self, &font, pixels, height)
                    .map_err(|error| ChangeError::File(scheme::FILE.to_owned(), error))?;
                edit.write(
                    self,
                    &[Set {
                        panel,
                        key: "font",
                        value,
                    }],
                )
            }
            Change::Colour { id, part, colour } => {
                let (panel, key) =
                    view::colour_key(&scene, find(id)?, *part).ok_or(ChangeError::Locked)?;
                let [r, g, b, a] = colour;
                let mut sets = vec![Set {
                    panel,
                    key,
                    value: format!("{r} {g} {b} {a}"),
                }];
                let off = scene.panel(panel).setting("paintbackground");
                if key == "bgcolor_override" && off.is_some_and(|v| units::whole(v) == 0) {
                    sets.push(Set {
                        panel,
                        key: "paintbackground",
                        value: "1".to_owned(),
                    });
                }
                edit.write(self, &sets)
            }
            Change::File { .. } => Ok(()),
            Change::Picture {
                id,
                name,
                picture,
                when,
            } if *when != Moment::Always => {
                let panel = find(id)?;
                let button = image_button(&scene, panel).ok_or(ChangeError::NotAButton)?;
                let shown = scene.child(button, "SubImage").unwrap_or(button);
                let rect = scene.panel(shown).rect;
                let size = [rect.width, rect.height].map(f64::from);
                let mut sets = Vec::new();
                // Without a usual picture to go back to, the game would keep
                // showing this one once the pointer leaves.
                if scene.panel(button).setting("image_default").is_none() {
                    let usual = scene.panel(shown).setting("image").unwrap_or_default();
                    sets.push(Set {
                        panel: button,
                        key: Moment::Always.key(),
                        value: usual.to_owned(),
                    });
                }
                // An empty name with no picture takes it away again.
                let value = if name.is_empty() && picture.is_none() {
                    String::new()
                } else {
                    add_picture(self, picture.as_ref(), name, edit.shape(size))?
                };
                sets.push(Set {
                    panel: button,
                    key: when.key(),
                    value,
                });
                edit.write(self, &sets)
            }
            Change::Picture {
                id, name, picture, ..
            } => {
                let panel = find(id)?;
                let rect = scene.panel(panel).rect;
                let size = [rect.width, rect.height].map(f64::from);
                let name = add_picture(self, picture.as_ref(), name, edit.shape(size))?;
                if view::is_model(scene.panel(panel)) {
                    return edit.replace_model(self, panel, &name);
                }
                // A picture in each team's colours takes over from `image`.
                let mut keys = vec!["image"];
                for key in ["teambg_1", "teambg_2", "teambg_3"] {
                    if scene.panel(panel).setting(key).is_some() {
                        keys.push(key);
                    }
                }
                let mut sets: Vec<Set> = keys
                    .into_iter()
                    .map(|key| Set {
                        panel,
                        key,
                        value: name.clone(),
                    })
                    .collect();
                sets.push(Set {
                    panel,
                    key: "scaleImage",
                    value: "1".to_owned(),
                });
                edit.write(self, &sets)
            }
            Change::Add {
                id,
                area,
                words,
                name,
                picture,
                shape,
            } => {
                let host = if id.is_empty() {
                    edit.open_space(request.kind).ok_or(ChangeError::NoRoom)?
                } else {
                    find(id)?
                };
                let new = match shape {
                    Some(ShapeKind::Rectangle) => New::Box { rounded: false },
                    Some(ShapeKind::Rounded) => New::Box { rounded: true },
                    Some(kind) => {
                        let fit = edit.shape([area[2], area[3]]);
                        let clip = Clip::from(crate::assets::draw_shape(*kind));
                        let name = format!("shape_{}", kind.name());
                        New::Image(add_picture(self, Some(&clip), &name, fit)?)
                    }
                    None if words.is_empty() => {
                        let fit = edit.shape([area[2], area[3]]);
                        New::Image(add_picture(self, picture.as_ref(), name, fit)?)
                    }
                    None => New::Text(words.clone()),
                };
                edit.add(self, host, *area, &new)
            }
            Change::Effect { id, effect } => {
                let panel = find(id)?;
                let p = scene.panel(panel);
                if p.blocks.is_empty() || p.fixed {
                    return Err(ChangeError::Locked);
                }
                let is_text = edit.font(self, panel).is_some();
                match *effect {
                    Effect::Shadow { colour, distance } => {
                        let wanted = colour.map(|c| (c, distance));
                        edit.set_copy(self, panel, Copy::Shadow, wanted)
                    }
                    Effect::Glow { colour, size } if is_text => {
                        edit.set_copy(self, panel, Copy::Glow, colour.map(|c| (c, size)))
                    }
                    Effect::Outline { colour, .. } if is_text => {
                        let font = p.setting("font").ok_or(ChangeError::Locked)?.to_owned();
                        let height = scene.panel(Scene::ROOT).rect.height;
                        let mut effects = self
                            .scheme()
                            .font(&font, height)
                            .map(|f| f.effects)
                            .unwrap_or_default();
                        effects.outline = colour.is_some();
                        let value = scheme::font_with(self, &font, effects)
                            .map_err(|e| ChangeError::File(scheme::FILE.to_owned(), e))?;
                        edit.write(
                            self,
                            &[Set {
                                panel,
                                key: "font",
                                value,
                            }],
                        )
                    }
                    Effect::Glow { colour, size } => {
                        let look = Restyle {
                            glow: Some(colour.map(|c| (c, size))),
                            ..Restyle::default()
                        };
                        edit.restyle(self, panel, look)
                    }
                    Effect::Outline { colour, size } => {
                        let look = Restyle {
                            outline: Some(colour.map(|c| (c, size))),
                            ..Restyle::default()
                        };
                        edit.restyle(self, panel, look)
                    }
                }
            }
            Change::Rotate { id, degrees } => {
                let panel = find(id)?;
                let p = scene.panel(panel);
                if !view::can_turn(p) || p.blocks.is_empty() || p.fixed {
                    return Err(ChangeError::Locked);
                }
                let rect = scene.screen_rect(panel);
                let [x, y, w, h] = [rect.x, rect.y, rect.width, rect.height].map(f64::from);
                let from = [x, y, w, h];
                let mut sets;
                if edit.own_image(self, panel).is_some() {
                    let look = Restyle {
                        degrees: Some(*degrees),
                        ..Restyle::default()
                    };
                    return edit.restyle(self, panel, look);
                } else {
                    let quarters = ((degrees / 90.0).round() as i64).rem_euclid(4) as u8;
                    let before = view::quarter_turns(p.setting("rotation"));
                    sets = if (quarters + before) % 2 == 1 {
                        // On its side, so the place turns too.
                        let to = [x + (w - h) / 2.0, y + (h - w) / 2.0, h, w];
                        edit.place(panel, &Map::new(from, to))
                    } else {
                        Vec::new()
                    };
                    sets.push(Set {
                        panel,
                        key: "rotation",
                        // See `view::quarter_turns` for why 1 is the other
                        // way round.
                        value: [0, 2, 3, 1][usize::from(quarters)].to_string(),
                    });
                }
                edit.write(self, &sets)
            }
            Change::Stack { id, front } => {
                let panel = find(id)?;
                let value = edit.stack(panel, *front).ok_or(ChangeError::Locked)?;
                edit.write_one(self, panel, "zpos", &value)
            }
            Change::Remove { id } => {
                let panel = find(id)?;
                let files = |path: &str| self.game().read(path);
                let default = view::scene(&files, request).map_err(ChangeError::Missing)?;
                if view::ids(&default).values().any(|there| there == id) {
                    return Err(ChangeError::NotAdded);
                }
                // A picture that took over from a 3D model gives its place back.
                if let Some(model) = edit.model_behind(panel) {
                    let known = view::ids(&default);
                    let showed = known
                        .iter()
                        .any(|(&there, id)| *id == ids[&model] && default.panel(there).visible);
                    if showed {
                        Edit {
                            scene: &scene,
                            compact: false,
                        }
                        .write_one(self, model, "visible", "1")?;
                    }
                }
                // Its shadow and glow go with it.
                let mut all = vec![panel];
                all.extend(
                    view::copies(&scene, panel)
                        .into_iter()
                        .map(|(copy, _)| copy),
                );
                edit.remove_all(self, &all)
            }
            Change::Font {
                id,
                family,
                everywhere,
                file,
            } => {
                let panel = find(id)?;
                let name = scene.panel(panel).setting("font").map(str::to_owned);
                let name = name.ok_or(ChangeError::Locked)?;
                let refuse = |error| ChangeError::File(scheme::FILE.to_owned(), error);
                if let Some(file) = file {
                    let path = self.add_font_file(file);
                    scheme::add_family(self, &file.family, &path).map_err(refuse)?;
                }
                if *everywhere {
                    return scheme::change_family(self, &name, family).map_err(refuse);
                }
                let value = scheme::font_in_family(self, &name, family).map_err(refuse)?;
                edit.write(
                    self,
                    &[Set {
                        panel,
                        key: "font",
                        value,
                    }],
                )
            }
            Change::Set { id, key, value } => {
                let panel = find(id)?;
                edit.write_one(self, panel, key, value)
            }
            Change::Reset { id } => {
                let panel = find(id)?;
                let first = |path: &str| self.read_first(path);
                let old = view::scene(&first, request).map_err(ChangeError::Missing)?;
                let old_ids: HashMap<String, PanelId> = view::ids(&old)
                    .into_iter()
                    .map(|(panel, id)| (id, panel))
                    .collect();
                let mut sets = Vec::new();
                let mut extra = Vec::new();
                for panel in edit.inside(panel) {
                    let Some(&was) = old_ids.get(&ids[&panel]) else {
                        continue;
                    };
                    for key in KEPT {
                        let now = scene.panel(panel).setting(key);
                        match old.panel(was).setting(key) {
                            Some(value) if now != Some(value) => {
                                let value = value.to_owned();
                                sets.push(Set { panel, key, value });
                            }
                            None if now.is_some() => extra.push((panel, key)),
                            _ => {}
                        }
                    }
                }
                // Taking lines out moves what's after them, so the rest is
                // worked out again after that.
                if !extra.is_empty() && edit.take_out(self, &extra)? {
                    return self.make(request, change);
                }
                edit.write(self, &sets)
            }
        }
    }

    /// Reads a file as it was when the HUD was opened.
    fn read_first(&self, path: &str) -> Option<Vec<u8>> {
        match self.edits.first(path) {
            Some(Some(bytes)) => Some(bytes.to_vec()),
            Some(None) => self.game().read(path),
            None => self.read(path),
        }
    }
}

/// The image button that a panel is, or whose picture it is.
fn image_button(scene: &Scene, panel: PanelId) -> Option<PanelId> {
    let is_button = |id: PanelId| {
        scene
            .panel(id)
            .control
            .as_deref()
            .is_some_and(|c| c.eq_ignore_ascii_case("CExImageButton"))
    };
    if is_button(panel) {
        return Some(panel);
    }
    let parent = scene.panel(panel).parent?;
    (scene.panel(panel).name.eq_ignore_ascii_case("SubImage") && is_button(parent))
        .then_some(parent)
}

fn add_picture(
    hud: &mut Hud,
    picture: Option<&Clip>,
    name: &str,
    shape: Shape,
) -> Result<String, ChangeError> {
    let picture = picture.ok_or(ChangeError::Asset(AssetError::NotAPicture))?;
    hud.add_picture(picture, name, shape)
        .map_err(ChangeError::Asset)
}

/// Turns points in one area into points in another.
struct Map {
    from: [f64; 2],
    to: [f64; 2],
    across: f64,
    down: f64,
}

impl Map {
    fn new(from: [f64; 4], to: [f64; 4]) -> Self {
        let grow = |from: f64, to: f64| {
            let factor = to / from;
            if from >= 1.0 && to >= 1.0 && factor.is_finite() {
                factor
            } else {
                1.0
            }
        };
        Self {
            from: [from[0], from[1]],
            to: [to[0], to[1]],
            across: grow(from[2], to[2]),
            down: grow(from[3], to[3]),
        }
    }

    fn grows(&self) -> bool {
        (self.across - 1.0).abs() > 1e-6 || (self.down - 1.0).abs() > 1e-6
    }

    fn apply(&self, rect: Rect) -> Rect {
        let x = self.to[0] + (f64::from(rect.x) - self.from[0]) * self.across;
        let y = self.to[1] + (f64::from(rect.y) - self.from[1]) * self.down;
        Rect {
            x: x.round() as i32,
            y: y.round() as i32,
            width: (f64::from(rect.width) * self.across).round() as i32,
            height: (f64::from(rect.height) * self.down).round() as i32,
        }
    }
}

struct Edit<'a> {
    scene: &'a Scene,
    compact: bool,
}

impl Edit<'_> {
    /// A panel and everything inside it, outermost first.
    fn inside(&self, host: PanelId) -> Vec<PanelId> {
        let mut found = vec![host];
        for (id, panel) in self.scene.panels() {
            if panel.parent.is_some_and(|parent| found.contains(&parent)) {
                found.push(id);
            }
        }
        found
    }

    /// Whether a panel covers the screen and is only there to hold others.
    fn is_sheet(&self, id: PanelId) -> bool {
        let screen = self.scene.panel(Scene::ROOT).rect;
        let rect = self.scene.panel(id).rect;
        rect.width >= screen.width
            && rect.height >= screen.height * 9 / 10
            && self.scene.panels().any(|(_, p)| p.parent == Some(id))
    }

    fn place(&self, host: PanelId, map: &Map) -> Vec<Set> {
        let scene = self.scene;
        let scale = scene.scale();
        if !map.grows() {
            // Everything inside comes along by itself.
            let old = scene.screen_rect(host);
            let new = map.apply(old);
            return self.shift(host, new.x - old.x, new.y - old.y);
        }

        let mut sets = Vec::new();
        // Where each panel ends up, for the ones inside it.
        let mut placed: HashMap<PanelId, Rect> = HashMap::new();
        for id in self.inside(host) {
            let panel = scene.panel(id);
            let old = scene.screen_rect(id);
            let parent_old = panel.parent.map_or(old, |p| scene.screen_rect(p));
            let parent = panel
                .parent
                .and_then(|p| placed.get(&p).copied())
                .unwrap_or(parent_old);
            let along = Rect {
                x: old.x - parent_old.x + parent.x,
                y: old.y - parent_old.y + parent.y,
                ..old
            };
            // Leave things that are parked off screen.
            let screen = scene.panel(Scene::ROOT).rect;
            let parked = old.overlap(screen).is_none();
            if panel.blocks.is_empty() || parked || self.is_sheet(id) {
                placed.insert(id, along);
                continue;
            }

            let goal = map.apply(old);
            // Places can be measured from the parent, which may have grown.
            let mut space = scene.space(id);
            let old_parent = panel.parent.map(|p| scene.panel(p).rect);
            if let Some(old_parent) = old_parent {
                let measured = (space.width, space.height) == (old_parent.width, old_parent.height);
                if measured && id != host {
                    space = Space {
                        width: parent.width,
                        height: parent.height,
                    };
                }
            }
            // What the values that are there now come to with that room.
            let (kept_width, kept_height) = units::size(
                panel.setting("wide"),
                panel.setting("tall"),
                (old.width, old.height),
                space,
                scale,
            );
            let mut new = along;
            for (key, other, now, wanted, room, kept) in [
                (
                    "wide",
                    "tall",
                    old.width,
                    goal.width,
                    space.width,
                    kept_width,
                ),
                (
                    "tall",
                    "wide",
                    old.height,
                    goal.height,
                    space.height,
                    kept_height,
                ),
            ] {
                let text = panel.setting(key).unwrap_or_default();
                // One side can be a multiple of the other, which still works
                // if both change alike.
                let follows = text.starts_with(['o', 'O'])
                    && panel.setting(other).is_some()
                    && (map.across - map.down).abs() < 0.01;
                // A share of the parent grows with it by itself, and is better
                // left as it is.
                let size = if follows || now == wanted {
                    wanted
                } else if !text.is_empty() && (kept - wanted).abs() <= 1 {
                    kept
                } else {
                    let value = units::size_to(text, wanted, room, scale);
                    let fits = match value.strip_prefix('f') {
                        Some(less) => room - scale.to_pixels(units::whole(less)),
                        None => scale.to_pixels(units::whole(&value)),
                    };
                    sets.push(Set {
                        panel: id,
                        key,
                        value,
                    });
                    fits
                };
                if key == "wide" {
                    new.width = size;
                } else {
                    new.height = size;
                }
            }

            // A pinned panel follows its neighbour, so only the gap can change.
            // The one being resized also has to make up for the corner it's
            // held by.
            let gaps = scene.pinned_to(id).map(|pinned| {
                let (across, down) = (
                    f64::from(panel.rect.x) * map.across,
                    f64::from(panel.rect.y) * map.down,
                );
                if id != host {
                    return (across.round() as i32, down.round() as i32);
                }
                let before = pinned.corner.on_own(old.width, old.height);
                let after = pinned.corner.on_own(new.width, new.height);
                let (x_way, y_way) = pinned.direction;
                (
                    panel.rect.x + (goal.x - old.x + after.0 - before.0) * x_way,
                    panel.rect.y + (goal.y - old.y + after.1 - before.1) * y_way,
                )
            });
            for (key, gap, parent_at, wanted, size, room) in [
                (
                    "xpos",
                    gaps.map(|g| g.0),
                    parent.x,
                    goal.x,
                    new.width,
                    space.width,
                ),
                (
                    "ypos",
                    gaps.map(|g| g.1),
                    parent.y,
                    goal.y,
                    new.height,
                    space.height,
                ),
            ] {
                let target = gap.unwrap_or(wanted - parent_at);
                let text = panel.setting(key).unwrap_or_default();
                let value = units::move_to(text, target, size, room, scale);
                // A pinned one lands next to its neighbour, where it was meant to.
                let at = match gap {
                    Some(_) => wanted,
                    None => parent_at + units::position(&value, size, room, scale),
                };
                if value != text {
                    sets.push(Set {
                        panel: id,
                        key,
                        value,
                    });
                }
                if key == "xpos" {
                    new.x = at;
                } else {
                    new.y = at;
                }
            }
            placed.insert(id, new);
        }
        sets
    }

    /// Moves one panel by some pixels.
    fn shift(&self, id: PanelId, right: i32, down: i32) -> Vec<Set> {
        let panel = self.scene.panel(id);
        let (x_way, y_way) = self.scene.pinned_to(id).map_or((1, 1), |p| p.direction);
        let Space { width, height } = self.scene.space(id);
        let scale = self.scene.scale();
        let rect = panel.rect;
        let mut sets = Vec::new();
        for (key, by, at, size, room) in [
            ("xpos", right * x_way, rect.x, rect.width, width),
            ("ypos", down * y_way, rect.y, rect.height, height),
        ] {
            if by != 0 {
                let text = panel.setting(key).unwrap_or_default();
                let value = units::move_to(text, at + by, size, room, scale);
                sets.push(Set {
                    panel: id,
                    key,
                    value,
                });
            }
        }
        sets
    }

    fn anchor(&self, id: PanelId, across: u8, down: u8) -> Result<Vec<Set>, ChangeError> {
        let panel = self.scene.panel(id);
        if panel.blocks.is_empty() || panel.fixed || self.scene.pinned_to(id).is_some() {
            return Err(ChangeError::Locked);
        }
        let Space { width, height } = self.scene.space(id);
        let rect = panel.rect;
        let text = |side: u8, at, size, room| {
            let start = ["0", "c0", "r0"][usize::from(side.min(2))];
            units::move_to(start, at, size, room, self.scene.scale())
        };
        Ok(vec![
            Set {
                panel: id,
                key: "xpos",
                value: text(across, rect.x, rect.width, width),
            },
            Set {
                panel: id,
                key: "ypos",
                value: text(down, rect.y, rect.height, height),
            },
        ])
    }

    /// How a picture should fit a place of some size, in pixels.
    fn shape(&self, [width, height]: [f64; 2]) -> Shape {
        let screen = self.scene.panel(Scene::ROOT).rect;
        Shape {
            ratio: width.max(1.0) / height.max(1.0),
            // Empty bars beside a backdrop would look like a mistake.
            fill: width >= f64::from(screen.width) && height >= f64::from(screen.height),
        }
    }

    /// A panel over the whole screen for things that aren't part of any group.
    fn open_space(&self, kind: Kind) -> Option<PanelId> {
        match kind {
            Kind::MainHud => self.scene.find(view::OPEN_SPACE),
            kind if kind.is_menu() => self.scene.find(&["MainMenuOverride"]),
            _ => {
                let top = |(_, p): &(PanelId, &hud_layout::Panel)| p.parent == Some(Scene::ROOT);
                self.scene.panels().find(top).map(|(id, _)| id)
            }
        }
    }

    /// The `zpos` that puts a panel in front of everything beside it, or
    /// behind.
    fn stack(&self, id: PanelId, front: bool) -> Option<String> {
        let panel = self.scene.panel(id);
        if panel.blocks.is_empty() {
            return None;
        }
        let beside = self
            .scene
            .panels()
            .filter(|&(other, p)| other != id && p.parent == panel.parent && !p.blocks.is_empty());
        let heights = beside.map(|(_, p)| p.z);
        let z = if front {
            heights.max().map_or(panel.z, |z| panel.z.max(z + 1))
        } else {
            heights.min().map_or(panel.z, |z| panel.z.min(z - 1))
        };
        Some(z.clamp(-30_000, 30_000).to_string())
    }

    /// Shows a picture where a 3D model was, and hides the model.
    fn replace_model(&self, hud: &mut Hud, id: PanelId, picture: &str) -> Result<(), ChangeError> {
        // This can only change or add values. What's new goes at the end of
        // the file after that, so nothing moves in between.
        // The picture is for both layouts, so the model goes from both too.
        let both = Edit {
            scene: self.scene,
            compact: false,
        };
        both.write_one(hud, id, "visible", "0")?;
        let panel = self.scene.panel(id);
        let same = |key: &str| panel.setting(key).unwrap_or("0").to_owned();
        let place = ["xpos", "ypos", "zpos", "wide", "tall"].map(same);
        let host = panel.parent.ok_or(ChangeError::Locked)?;
        self.add_at(hud, host, &place, &New::Image(picture.to_owned()))
    }

    /// The name of one of the HUD's own images that a panel shows, if it does.
    fn own_image(&self, hud: &Hud, id: PanelId) -> Option<String> {
        let panel = self.scene.panel(id);
        let image = panel.setting("image")?;
        let mine = view::can_turn(panel)
            && image.starts_with("replay/thumbnails/")
            && hud.owner(&format!("materials/vgui/{image}.vtf")) == Some(Owner::Hud);
        mine.then(|| image.to_owned())
    }

    /// Changes how one of the HUD's own images looks, keeping its middle where
    /// it is.
    fn restyle(&self, hud: &mut Hud, id: PanelId, look: Restyle) -> Result<(), ChangeError> {
        let image = self.own_image(hud, id).ok_or(ChangeError::Locked)?;
        let rect = self.scene.screen_rect(id);
        let [x, y, w, h] = [rect.x, rect.y, rect.width, rect.height].map(f64::from);
        let (name, [nw, nh]) = hud
            .restyle_picture(&image, [w, h], look)
            .map_err(ChangeError::Asset)?;
        let to = [x + (w - nw) / 2.0, y + (h - nh) / 2.0, nw, nh];
        let mut sets = self.place(id, &Map::new([x, y, w, h], to));
        sets.push(Set {
            panel: id,
            key: "image",
            value: name,
        });
        self.write(hud, &sets)
    }

    /// Adds, changes or takes away a copy behind a panel, which makes its
    /// shadow or glow. `wanted` is its colour, then how far away for a shadow
    /// or how wide for a glow, in pixels.
    fn set_copy(
        &self,
        hud: &mut Hud,
        id: PanelId,
        kind: Copy,
        wanted: Option<([u8; 4], f64)>,
    ) -> Result<(), ChangeError> {
        let scene = self.scene;
        let panel = scene.panel(id);
        let existing = view::copies(scene, id)
            .into_iter()
            .find(|&(_, k)| k == kind)
            .map(|(copy, _)| copy);
        let Some((colour, amount)) = wanted.filter(|(c, _)| c[3] > 0) else {
            return match existing {
                Some(copy) => self.remove(hud, copy),
                None => Ok(()),
            };
        };
        let [r, g, b, a] = colour;
        let colour = format!("{r} {g} {b} {a}");
        let scale = scene.scale();
        let offset = match kind {
            // From a top-left corner, the game counts towards the top left.
            Copy::Shadow => (-scale.to_units(amount.round() as i32).max(1)).to_string(),
            Copy::Glow => "0".to_owned(),
        };
        let font = match (kind, panel.setting("font")) {
            (Copy::Glow, Some(font)) => {
                let height = scene.panel(Scene::ROOT).rect.height;
                let mut effects = hud
                    .scheme()
                    .font(font, height)
                    .map(|f| f.effects)
                    .unwrap_or_default();
                effects.blur = amount.round().clamp(1.0, 64.0) as i32;
                effects.additive = true;
                let blurred = scheme::font_with(hud, font, effects)
                    .map_err(|e| ChangeError::File(scheme::FILE.to_owned(), e))?;
                Some(blurred)
            }
            _ => None,
        };
        // The keys for its colour: every one that it has, or the one that the
        // game would read.
        let is_text = panel.setting("font").is_some();
        let is_image = panel.setting("image").is_some();
        let keys: Vec<&'static str> = {
            let wanted: &[&'static str] = if is_text {
                &["fgcolor", "fgcolor_override", "defaultFgColor_override"]
            } else if is_image {
                &["drawcolor"]
            } else {
                &["bgcolor_override", "fillcolor"]
            };
            let mut keys: Vec<_> = wanted
                .iter()
                .copied()
                .filter(|k| panel.setting(k).is_some())
                .collect();
            if keys.is_empty() {
                let part = if is_text {
                    Painted::Letters
                } else if is_image {
                    Painted::Picture
                } else {
                    Painted::Background
                };
                keys.extend(view::colour_key(scene, id, part).map(|(_, key)| key));
            }
            keys
        };

        if let Some(copy) = existing {
            let mut sets: Vec<Set> = keys
                .iter()
                .map(|&key| Set {
                    panel: copy,
                    key,
                    value: colour.clone(),
                })
                .collect();
            if kind == Copy::Shadow {
                for key in ["xpos", "ypos"] {
                    let value = offset.clone();
                    sets.push(Set {
                        panel: copy,
                        key,
                        value,
                    });
                }
            }
            if let Some(value) = font {
                sets.push(Set {
                    panel: copy,
                    key: "font",
                    value,
                });
            }
            return self.write_plain(hud, &sets);
        }

        // A copy of everything about it, apart from where it is.
        const LEFT_OUT: [&str; 7] = [
            "fieldname",
            "xpos",
            "ypos",
            "zpos",
            "pin_to_sibling",
            "pin_corner_to_sibling",
            "pin_to_sibling_corner",
        ];
        let mut values: Vec<(String, String)> = Vec::new();
        for setting in &panel.settings {
            let key = setting.key.to_ascii_lowercase();
            let stem = key.strip_suffix("_minmode").unwrap_or(&key);
            if LEFT_OUT.contains(&stem) || values.iter().any(|(k, _)| k.eq_ignore_ascii_case(&key))
            {
                continue;
            }
            let Some(value) = panel.setting(&setting.key) else {
                continue;
            };
            let value = if keys.iter().any(|k| k.eq_ignore_ascii_case(&key)) {
                colour.clone()
            } else if key == "font" {
                font.clone().unwrap_or_else(|| value.to_owned())
            } else {
                value.to_owned()
            };
            values.push((setting.key.clone(), value));
        }
        for key in &keys {
            if !values.iter().any(|(k, _)| k.eq_ignore_ascii_case(key)) {
                values.push(((*key).to_owned(), colour.clone()));
            }
        }
        let name = format!("{}{}", panel.name, kind.suffix());
        values.extend([
            ("fieldName".to_owned(), name.clone()),
            ("xpos".to_owned(), offset.clone()),
            ("ypos".to_owned(), offset),
            ("zpos".to_owned(), (panel.z - 1).to_string()),
            ("pin_to_sibling".to_owned(), panel.name.clone()),
            ("pin_corner_to_sibling".to_owned(), "PIN_TOPLEFT".to_owned()),
            ("pin_to_sibling_corner".to_owned(), "PIN_TOPLEFT".to_owned()),
        ]);

        // Beside it, in the file that describes it.
        let block = panel.blocks.iter().rev().find(|b| b.origin.file == 0);
        let layout = block
            .or(panel.blocks.last())
            .ok_or(ChangeError::Locked)?
            .layout;
        let path = scene.layouts()[layout].files[0].clone();
        let refuse = |error| ChangeError::File(path.clone(), error);
        let mut doc = Document::parse(hud.read(&path).ok_or(ChangeError::Gone)?);
        let parent = match block.and_then(|b| doc.parent(b.origin.node)) {
            Some(parent) => parent,
            None => doc.first_root_or_add(&path).map_err(refuse)?,
        };
        let added = doc.add_block(parent, &name).map_err(refuse)?;
        for (key, value) in &values {
            doc.add_value(added, key, value).map_err(refuse)?;
        }
        hud.put(&path, Some(doc.to_bytes()));
        Ok(())
    }

    /// The hidden model in the same place as a picture, if there is one.
    fn model_behind(&self, id: PanelId) -> Option<PanelId> {
        let picture = self.scene.panel(id);
        let found = self.scene.panels().find(|(_, p)| {
            let same = p.parent == picture.parent && p.rect == picture.rect;
            same && !p.visible && view::is_model(p)
        });
        found.map(|(id, _)| id)
    }

    /// Adds a picture or some words to the group that a panel is in.
    fn add(
        &self,
        hud: &mut Hud,
        near: PanelId,
        area: [f64; 4],
        new: &New,
    ) -> Result<(), ChangeError> {
        let scene = self.scene;
        let (host, _) = self.host(near)?;
        let rect = scene.screen_rect(host);
        let scale = scene.scale();
        let [x, y, width, height] = area.map(|n| n.round().clamp(-32_768.0, 32_767.0) as i32);
        let units = |pixels: i32| scale.to_units(pixels).to_string();
        // On top of whatever else is there.
        let top = scene
            .panels()
            .filter(|(_, p)| p.parent == Some(host))
            .map(|(_, p)| p.z)
            .max()
            .unwrap_or(0);
        // Things on an open screen stick to the side that they're nearest to,
        // so they make sense at other shapes too.
        let screen = scene.panel(Scene::ROOT).rect;
        let side = |at: i32, from: i32, size: i32, room: i32| {
            if rect != screen {
                return units(at - from);
            }
            let start = match (at + size / 2) * 3 / room.max(1) {
                i32::MIN..=0 => "0",
                1 => "c0",
                _ => "r0",
            };
            units::move_to(start, at, size, room, scale)
        };
        let place = [
            side(x, rect.x, width, screen.width),
            side(y, rect.y, height, screen.height),
            (top + 1).to_string(),
            units(width.max(4)),
            units(height.max(4)),
        ];
        self.add_at(hud, host, &place, new)
    }

    /// The group that a panel is in, and the layout that lists what's in it.
    fn host(&self, near: PanelId) -> Result<(PanelId, usize), ChangeError> {
        let scene = self.scene;
        let mut host = near;
        loop {
            if host == Scene::ROOT {
                return Err(ChangeError::NoRoom);
            }
            let of_file = scene.panels().find_map(|(_, p)| {
                let block = p.blocks.iter().find(|b| b.inside.is_none())?;
                let mine = p.parent == Some(host) && p.control.is_some();
                mine.then_some(block.layout)
            });
            match of_file {
                Some(layout) => return Ok((host, layout)),
                None => host = scene.panel(host).parent.ok_or(ChangeError::NoRoom)?,
            }
        }
    }

    /// Adds a picture or some words to a group. The place is `xpos`, `ypos`,
    /// `zpos`, `wide` and `tall`.
    fn add_at(
        &self,
        hud: &mut Hud,
        near: PanelId,
        place: &[String; 5],
        new: &New,
    ) -> Result<(), ChangeError> {
        let scene = self.scene;
        let (host, layout) = self.host(near)?;
        let path = scene.layouts()[layout].files[0].clone();
        let refuse = |error| ChangeError::File(path.clone(), error);
        let (base, control) = match new {
            New::Image(_) => ("MyImage", "ImagePanel"),
            New::Text(_) => ("MyText", "CExLabel"),
            New::Box { .. } => ("MyShape", "EditablePanel"),
        };
        let name = (1..)
            .map(|number| format!("{base}{number}"))
            .find(|name| scene.child(host, name).is_none())
            .unwrap_or_default();
        let mut values = vec![
            ("ControlName", control),
            ("fieldName", &name),
            ("xpos", &place[0]),
            ("ypos", &place[1]),
            ("zpos", &place[2]),
            ("wide", &place[3]),
            ("tall", &place[4]),
            ("visible", "1"),
            ("enabled", "1"),
        ];
        match new {
            New::Image(image) => {
                values.extend([("image", image.as_str()), ("scaleImage", "1")]);
                // Shapes are white, so they take any colour.
                if image.contains("/shape_") {
                    values.push(("drawcolor", "236 227 203 255"));
                }
            }
            New::Text(words) => values.extend([
                ("labelText", words.as_str()),
                ("font", "HudFontMediumSmall"),
                ("fgcolor", "TanLight"),
                ("textAlignment", "center"),
            ]),
            New::Box { rounded } => values.extend([
                ("bgcolor_override", "236 227 203 255"),
                ("paintbackground", "1"),
                ("paintbackgroundtype", if *rounded { "2" } else { "0" }),
            ]),
        }
        let bytes = hud.read(&path).ok_or(ChangeError::Gone)?;
        let mut doc = Document::parse(bytes);
        let root = doc.first_root_or_add(&path).map_err(refuse)?;
        let block = doc.add_block(root, &name).map_err(refuse)?;
        for (key, value) in values {
            doc.add_value(block, key, value).map_err(refuse)?;
        }
        hud.put(&path, Some(doc.to_bytes()));
        Ok(())
    }

    /// Takes a panel out of every file of the HUD that describes it.
    fn remove(&self, hud: &mut Hud, id: PanelId) -> Result<(), ChangeError> {
        self.remove_all(hud, &[id])
    }

    /// Takes some panels out of every file of the HUD that describes them.
    fn remove_all(&self, hud: &mut Hud, ids: &[PanelId]) -> Result<(), ChangeError> {
        let mut by_file: BTreeMap<&str, Vec<NodeId>> = BTreeMap::new();
        for block in ids.iter().flat_map(|&id| &self.scene.panel(id).blocks) {
            let file = &self.scene.layouts()[block.layout].files[block.origin.file];
            let list = by_file.entry(file).or_default();
            // The same file can be read for more than one panel.
            if !list.contains(&block.origin.node) {
                list.push(block.origin.node);
            }
        }
        for (path, mut nodes) in by_file {
            let refuse = |error| ChangeError::File(path.to_owned(), error);
            let mut doc = Document::parse(hud.read(path).ok_or(ChangeError::Gone)?);
            // From the end, so the rest keep their ids.
            nodes.sort_unstable_by_key(|&node| Reverse(node));
            for node in nodes {
                doc.remove(node).map_err(refuse)?;
            }
            hud.put(path, Some(doc.to_bytes()));
        }
        Ok(())
    }

    /// Takes values out of the HUD's own files. Says whether there were any.
    fn take_out(&self, hud: &mut Hud, list: &[(PanelId, &str)]) -> Result<bool, ChangeError> {
        let mut by_file: BTreeMap<&str, BTreeSet<Reverse<NodeId>>> = BTreeMap::new();
        for &(panel, key) in list {
            let settings = &self.scene.panel(panel).settings;
            for setting in settings.iter().filter(|s| s.key.eq_ignore_ascii_case(key)) {
                let files = &self.scene.layouts()[setting.layout].files;
                // What's shared with other files wasn't added by a change.
                if setting.origin.file == 0 {
                    let nodes = by_file.entry(&files[0]).or_default();
                    nodes.insert(Reverse(setting.origin.node));
                }
            }
        }
        for (path, nodes) in &by_file {
            let refuse = |error| ChangeError::File((*path).to_owned(), error);
            let mut doc = Document::parse(hud.read(path).ok_or(ChangeError::Gone)?);
            for &Reverse(node) in nodes {
                doc.remove(node).map_err(refuse)?;
            }
            hud.put(path, Some(doc.to_bytes()));
        }
        Ok(!by_file.is_empty())
    }

    /// How tall a panel's letters are, in pixels.
    fn font(&self, hud: &Hud, id: PanelId) -> Option<i32> {
        let name = self.scene.panel(id).setting("font")?;
        let height = self.scene.panel(Scene::ROOT).rect.height;
        Some(hud.scheme().font(name, height)?.pixels)
    }

    /// Gives panels fonts of another size, making the ones that don't exist.
    /// The fonts are added right away, but the panels still have to be told.
    fn scale_letters(
        &self,
        hud: &mut Hud,
        panels: &[PanelId],
        factor: f64,
    ) -> Result<Vec<Set>, ChangeError> {
        let height = self.scene.panel(Scene::ROOT).rect.height;
        let mut found = Vec::new();
        let mut wanted = Vec::new();
        for &id in panels {
            let panel = self.scene.panel(id);
            let font = panel.setting("font").zip(self.font(hud, id));
            let Some((name, pixels)) = font.filter(|_| !panel.blocks.is_empty()) else {
                continue;
            };
            let units = f64::from(pixels) * factor * 480.0 / f64::from(height);
            found.push(id);
            wanted.push((name, units.round().clamp(1.0, 400.0) as i32));
        }
        let names = scheme::fonts_in_sizes(hud, &wanted)
            .map_err(|error| ChangeError::File(scheme::FILE.to_owned(), error))?;
        let sets = found.into_iter().zip(names);
        Ok(sets
            .map(|(panel, value)| Set {
                panel,
                key: "font",
                value,
            })
            .collect())
    }

    fn write(&self, hud: &mut Hud, sets: &[Set]) -> Result<(), ChangeError> {
        // Copies that make shadows and glows change along with what they copy.
        const MIRRORED: [&str; 14] = [
            "wide",
            "tall",
            "font",
            "labelText",
            "image",
            "textAlignment",
            "rotation",
            "visible",
            "scaleImage",
            "wrap",
            "centerwrap",
            "textinsetx",
            "paintbackgroundtype",
            "tileImage",
        ];
        let mut all: Vec<Set> = sets.to_vec();
        for set in sets {
            if !MIRRORED.contains(&set.key) {
                continue;
            }
            for (copy, kind) in view::copies(self.scene, set.panel) {
                if all.iter().any(|s| s.panel == copy && s.key == set.key) {
                    continue;
                }
                let value = match (set.key, kind) {
                    ("font", Copy::Glow) => {
                        let height = self.scene.panel(Scene::ROOT).rect.height;
                        let blurred = self
                            .scene
                            .panel(copy)
                            .setting("font")
                            .and_then(|f| hud.scheme().font(f, height).map(|f| f.effects));
                        let mut effects = hud
                            .scheme()
                            .font(&set.value, height)
                            .map(|f| f.effects)
                            .unwrap_or_default();
                        effects.blur = blurred.map_or(4, |b| b.blur.max(1));
                        effects.additive = true;
                        scheme::font_with(hud, &set.value, effects)
                            .map_err(|e| ChangeError::File(scheme::FILE.to_owned(), e))?
                    }
                    _ => set.value.clone(),
                };
                all.push(Set {
                    panel: copy,
                    key: set.key,
                    value,
                });
            }
        }
        self.write_plain(hud, &all)
    }

    /// Writes values, and nothing more.
    fn write_plain(&self, hud: &mut Hud, sets: &[Set]) -> Result<(), ChangeError> {
        // A whole file at a time, because adding to one moves the ids that the
        // scene knows.
        let mut by_layout: BTreeMap<usize, Vec<(PanelId, &str, &str)>> = BTreeMap::new();
        for set in sets {
            let layout = self.layout_for(set.panel, set.key)?;
            let list = by_layout.entry(layout).or_default();
            list.push((set.panel, set.key, &set.value));
        }
        let mut written = BTreeSet::new();
        for (layout, sets) in by_layout {
            // Some panels read the same file, such as the two carts in Payload
            // Race. They change together, so once is enough, and doing it twice
            // would use places that have moved.
            if written.insert(&self.scene.layouts()[layout].files[0]) {
                self.write_file(hud, layout, &sets)?;
            }
        }
        // Sizes that were only passed through on the way to this one.
        let replaced = sets
            .iter()
            .filter(|s| s.key == "font")
            .filter_map(|s| self.scene.panel(s.panel).setting("font"))
            .collect();
        scheme::forget_unused(hud, &replaced)
            .map_err(|error| ChangeError::File(scheme::FILE.to_owned(), error))
    }

    fn write_one(
        &self,
        hud: &mut Hud,
        panel: PanelId,
        key: &str,
        value: &str,
    ) -> Result<(), ChangeError> {
        let layout = self.layout_for(panel, key)?;
        self.write_file(hud, layout, &[(panel, key, value)])
    }

    /// The layout whose file decides a value.
    fn layout_for(&self, panel: PanelId, key: &str) -> Result<usize, ChangeError> {
        let panel = self.scene.panel(panel);
        panel
            .settings
            .iter()
            .find(|s| s.key.eq_ignore_ascii_case(key))
            .map(|s| s.layout)
            .or(panel.blocks.last().map(|b| b.layout))
            .ok_or(ChangeError::Locked)
    }

    fn write_file(
        &self,
        hud: &mut Hud,
        layout: usize,
        sets: &[(PanelId, &str, &str)],
    ) -> Result<(), ChangeError> {
        let files = &self.scene.layouts()[layout].files;
        let path = files[0].clone();
        let refuse = |error| ChangeError::File(path.clone(), error);
        let bytes = hud.read(&path).ok_or(ChangeError::Gone)?;
        let mut doc = Document::parse(bytes);
        // Some HUDs have files that do nothing but point to others.
        doc.first_root_or_add(&path).map_err(refuse)?;

        // Changing a value keeps every id, so those go first. Additions work
        // backwards from the end of the file, where they can't move the ids
        // that are still to come.
        let mut additions: BTreeMap<Reverse<NodeId>, Vec<Addition>> = BTreeMap::new();
        for &(panel, key, value) in sets {
            let found = self
                .scene
                .panel(panel)
                .settings
                .iter()
                .rfind(|s| s.layout == layout && s.key.eq_ignore_ascii_case(key));
            let mut condition = None;
            let mut name = key.to_owned();
            if let Some(setting) = found {
                let file = setting.origin.file;
                let shared;
                let source = if file == 0 {
                    &doc
                } else {
                    let bytes = hud.read(&files[file]).ok_or(ChangeError::Gone)?;
                    shared = Document::parse(bytes);
                    &shared
                };
                let node = setting.origin.node;
                let written = source.key(node).to_ascii_lowercase();
                // Blocks like `if_wider` have the last word, so stay inside.
                condition = source
                    .parent(node)
                    .map(|parent| source.key(parent).into_owned())
                    .filter(|name| name.to_ascii_lowercase().starts_with("if_"));
                let for_compact = written.ends_with(COMPACT);
                if file == 0 && (!self.compact || for_compact || condition.is_some()) {
                    doc.set_value(node, value).map_err(refuse)?;
                    continue;
                }
                name = source.key(node).into_owned();
            }
            // Compact mode gets its own value, so the normal one stays.
            if self.compact && condition.is_none() && !name.to_ascii_lowercase().ends_with(COMPACT)
            {
                name.push_str(COMPACT);
            }
            let (block, mut path) = self.block_in(&doc, panel, layout)?;
            path.extend(condition);
            additions.entry(Reverse(block)).or_default().push(Addition {
                path,
                name,
                value: value.to_owned(),
            });
        }
        for (Reverse(block), list) in additions {
            for addition in list {
                let mut at = block;
                for name in &addition.path {
                    at = match doc.child(at, name) {
                        Some(existing) => existing,
                        None => doc.add_block(at, name).map_err(refuse)?,
                    };
                }
                let existing = doc
                    .child(at, &addition.name)
                    .filter(|&id| doc.condition(id).is_none() && !doc.is_block(id));
                match existing {
                    Some(id) => doc.set_value(id, &addition.value).map_err(refuse)?,
                    None => {
                        doc.add_value(at, &addition.name, &addition.value)
                            .map_err(refuse)?;
                        if let Some(usual) = addition.name.strip_suffix(COMPACT) {
                            // Some of TF2's files say the same thing twice. The
                            // compact value only replaces the first, and then
                            // the second one would win.
                            while let Some(twin) = second(&doc, at, usual) {
                                doc.remove(twin).map_err(refuse)?;
                            }
                        }
                    }
                }
            }
        }
        hud.put(&path, Some(doc.to_bytes()));
        Ok(())
    }

    /// The block for a panel in a layout's own file, or the nearest one around
    /// it and the names still to add.
    fn block_in(
        &self,
        doc: &Document,
        panel: PanelId,
        layout: usize,
    ) -> Result<(NodeId, Vec<String>), ChangeError> {
        let blocks = &self.scene.panel(panel).blocks;
        let here = || blocks.iter().filter(|b| b.layout == layout);
        if let Some(block) = here().rfind(|b| b.origin.file == 0) {
            return Ok((block.origin.node, Vec::new()));
        }
        let block = here().next_back().ok_or(ChangeError::Locked)?;
        let (around, mut path) = match block.inside {
            Some(outer) => self.block_in(doc, outer, layout)?,
            None => (doc.roots().next().ok_or(ChangeError::Gone)?, Vec::new()),
        };
        path.push(block.name.clone());
        Ok((around, path))
    }
}

/// A value that's written a second time in the same block, which the game
/// ignores.
fn second(doc: &Document, block: NodeId, key: &str) -> Option<NodeId> {
    doc.children(block)
        .filter(|&id| !doc.is_block(id) && doc.condition(id).is_none())
        .filter(|&id| doc.key(id).eq_ignore_ascii_case(key))
        .nth(1)
}

const COMPACT: &str = "_minmode";

/// A value to add to a block, inside some blocks that may not exist yet.
struct Addition {
    path: Vec<String>,
    name: String,
    value: String,
}
