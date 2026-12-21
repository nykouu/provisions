use crate::controls::is_container;
use crate::merge::{Body, Entry, Layout, Origin};
use crate::units::{self, Scale, Space};

/// The size of the game's window in pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Screen {
    /// Width in pixels.
    pub width: i32,
    /// Height in pixels.
    pub height: i32,
}

/// A rectangle in pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rect {
    /// Left edge.
    pub x: i32,
    /// Top edge.
    pub y: i32,
    /// Width.
    pub width: i32,
    /// Height.
    pub height: i32,
}

impl Rect {
    /// The area two rectangles share.
    pub fn overlap(self, other: Self) -> Option<Self> {
        let x = self.x.max(other.x);
        let y = self.y.max(other.y);
        let width = (self.x + self.width).min(other.x + other.width) - x;
        let height = (self.y + self.height).min(other.y + other.height) - y;
        (width > 0 && height > 0).then_some(Self {
            x,
            y,
            width,
            height,
        })
    }
}

/// A point on a panel's edge that another panel can be pinned to.
#[allow(missing_docs)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Corner {
    #[default]
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
    CentreTop,
    CentreRight,
    CentreBottom,
    CentreLeft,
}

impl Corner {
    const ALL: [(Self, &'static str); 8] = [
        (Self::TopLeft, "PIN_TOPLEFT"),
        (Self::TopRight, "PIN_TOPRIGHT"),
        (Self::BottomLeft, "PIN_BOTTOMLEFT"),
        (Self::BottomRight, "PIN_BOTTOMRIGHT"),
        (Self::CentreTop, "PIN_CENTER_TOP"),
        (Self::CentreRight, "PIN_CENTER_RIGHT"),
        (Self::CentreBottom, "PIN_CENTER_BOTTOM"),
        (Self::CentreLeft, "PIN_CENTER_LEFT"),
    ];

    /// Reads a name or a single digit. Anything else means the top left.
    pub fn parse(text: &str) -> Self {
        if text.len() == 1 {
            let index = units::whole(text) as usize;
            return Self::ALL.get(index).map_or(Self::TopLeft, |&(c, _)| c);
        }
        Self::ALL
            .iter()
            .find(|(_, name)| name.eq_ignore_ascii_case(text))
            .map_or(Self::TopLeft, |&(c, _)| c)
    }

    /// Where the corner is on something of this size. Halves round down.
    fn on(self, width: i32, height: i32) -> (i32, i32) {
        let x = match self {
            Self::TopLeft | Self::BottomLeft | Self::CentreLeft => 0,
            Self::CentreTop | Self::CentreBottom => width / 2,
            Self::TopRight | Self::BottomRight | Self::CentreRight => width,
        };
        let y = match self {
            Self::TopLeft | Self::TopRight | Self::CentreTop => 0,
            Self::CentreLeft | Self::CentreRight => height / 2,
            Self::BottomLeft | Self::BottomRight | Self::CentreBottom => height,
        };
        (x, y)
    }

    /// Where the corner is on a panel of this size that's being pinned by it.
    /// Unlike on the panel it's pinned to, the game rounds halves up.
    pub fn on_own(self, width: i32, height: i32) -> (i32, i32) {
        let (x, y) = self.on(width, height);
        match self {
            Self::CentreTop | Self::CentreBottom => (width - x, y),
            Self::CentreLeft | Self::CentreRight => (x, height - y),
            _ => (x, y),
        }
    }

    /// Offsets from a pin push outwards, so they flip on the left and top.
    fn direction(self) -> (i32, i32) {
        let x = match self {
            Self::TopLeft | Self::BottomLeft | Self::CentreLeft => -1,
            _ => 1,
        };
        let y = match self {
            Self::TopLeft | Self::TopRight | Self::CentreTop => -1,
            _ => 1,
        };
        (x, y)
    }
}

#[derive(Clone, Debug)]
struct Pin {
    sibling: String,
    ours: Corner,
    theirs: Corner,
}

/// A block that described a panel.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Block {
    /// Its name, which isn't always the panel's.
    pub name: String,
    /// Position in [`Scene::layouts`].
    pub layout: usize,
    /// Where it was written.
    pub origin: Origin,
    /// The panel whose own block this one is written inside, if any.
    pub inside: Option<PanelId>,
}

/// How a panel follows another one around.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pinned {
    /// The panel it follows.
    pub sibling: PanelId,
    /// Which way its `xpos` and `ypos` push it: 1 for right or down, and -1
    /// for left or up.
    pub direction: (i32, i32),
    /// The corner of its own that stays put when its size changes.
    pub corner: Corner,
}

/// A value that decides something about a panel.
#[derive(Clone, Debug, PartialEq)]
pub struct Setting {
    /// The name, such as `xpos`.
    pub key: String,
    /// The value as written.
    pub value: String,
    /// Position in [`Scene::layouts`].
    pub layout: usize,
    /// Where it was written.
    pub origin: Origin,
}

/// Identifies a [`Panel`] in a [`Scene`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PanelId(usize);

/// What the game's own code puts into a panel, rather than its file.
#[derive(Clone, Debug, Default)]
pub struct Given {
    /// Words it's given, often a `#token` to look up.
    pub words: Option<String>,
    /// A picture it's given.
    pub picture: Option<String>,
    /// A colour it's filled with.
    pub fill: Option<[u8; 4]>,
    /// The scheme's name for the colour it's filled with.
    pub paint: Option<String>,
    /// The scheme's name for the colour its picture is tinted.
    pub tint: Option<String>,
    /// Where its words go, as a file would say: `west`, `east`, `center`.
    pub align: Option<String>,
    /// Values for the `%name%` blanks in the words of panels inside it.
    pub blanks: Vec<(String, String)>,
    /// The scheme's name for the colour of its words.
    pub colour: Option<String>,
    /// The scheme's name for the font of its words.
    pub font: Option<String>,
    /// The scheme's name for the border drawn round it.
    pub border: Option<String>,
    /// Space before its words, in pixels.
    pub inset: Option<i32>,
}

/// One thing on screen.
#[derive(Clone, Debug)]
pub struct Panel {
    /// The name other panels and the game know it by.
    pub name: String,
    /// The kind of control, if the layout says.
    pub control: Option<String>,
    /// What it sits inside. `None` for the screen itself.
    pub parent: Option<PanelId>,
    /// Place and size as written, before any pin is followed.
    pub rect: Rect,
    /// Whether the layout shows it. The game can change this while playing.
    pub visible: bool,
    /// Higher is drawn later. Ties keep their order.
    pub z: i32,
    /// The blocks that described it, in the order they were applied.
    pub blocks: Vec<Block>,
    /// Every value that applies to it.
    pub settings: Vec<Setting>,
    /// What it says about the 3D model it shows, if it does.
    pub model: Vec<(String, String)>,
    /// Whether the game's code decides where it goes.
    pub fixed: bool,
    /// Whether the game's code also decides its size, before its own file
    /// is read, so the file can't move it.
    held: bool,
    /// What the game's code puts into it.
    pub given: Given,
    pin: Option<Pin>,
}

/// Everything on one screen.
#[derive(Clone, Debug)]
pub struct Scene {
    scale: Scale,
    panels: Vec<Panel>,
    layouts: Vec<Layout>,
    repeats: Vec<Repeat>,
}

/// Another place where the game draws a copy of a panel, such as a second
/// slot in the backpack. The copies follow the panel, so they can't be
/// changed by themselves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Repeat {
    /// The panel that's copied.
    pub of: PanelId,
    /// Where the copy goes, from the corner of the panel's parent.
    pub x: i32,
    /// Where the copy goes, from the corner of the panel's parent.
    pub y: i32,
}

impl Scene {
    /// An empty screen. Its own panel is [`Scene::ROOT`].
    pub fn new(screen: Screen) -> Self {
        let root = Panel {
            rect: Rect {
                x: 0,
                y: 0,
                width: screen.width,
                height: screen.height,
            },
            ..Panel::new("", None)
        };
        Self {
            scale: Scale::new(screen.height),
            panels: vec![root],
            layouts: Vec::new(),
            repeats: Vec::new(),
        }
    }

    /// The panel that covers the whole screen.
    pub const ROOT: PanelId = PanelId(0);

    /// Adds a panel that the game's own code creates.
    pub fn add_panel(&mut self, parent: PanelId, name: &str) -> PanelId {
        self.panels.push(Panel::new(name, Some(parent)));
        PanelId(self.panels.len() - 1)
    }

    /// Makes a panel as big as the screen, as the game does for some.
    pub(crate) fn fill(&mut self, id: PanelId) {
        self.panels[id.0].rect = self.panels[0].rect;
    }

    /// Puts a panel where the game's code wants it, whatever its layout says.
    pub(crate) fn fix(&mut self, id: PanelId, x: i32, y: i32) {
        let panel = &mut self.panels[id.0];
        (panel.rect.x, panel.rect.y) = (x, y);
        panel.pin = None;
        panel.fixed = true;
    }

    /// Gives a panel the place and size the game's code gives it, before its
    /// file is read. Its own file then only fills it in.
    pub(crate) fn hold(&mut self, id: PanelId, rect: Rect) {
        let panel = &mut self.panels[id.0];
        panel.rect = rect;
        panel.pin = None;
        panel.fixed = true;
        panel.held = true;
    }

    /// Changes a panel's size, as the game's code does after its file is
    /// read. What's inside stays where it was put.
    pub(crate) fn resize(&mut self, id: PanelId, width: i32, height: i32) {
        let rect = &mut self.panels[id.0].rect;
        (rect.width, rect.height) = (width, height);
    }

    /// Applies a file whose outermost block is for a panel the game makes,
    /// under the name the game gives that panel, to a panel with another
    /// name. The game can make many from one file this way.
    pub(crate) fn apply_as(&mut self, id: PanelId, mut layout: Layout, block: &str) {
        let name = self.panels[id.0].name.clone();
        if let Some(entry) = layout
            .entries
            .iter_mut()
            .find(|e| e.key.eq_ignore_ascii_case(block))
        {
            entry.key.clone_from(&name);
        }
        self.apply(id, layout);
        // Its file may name it, but the game keeps its own name for it.
        self.panels[id.0].name = name;
    }

    /// A block written inside one of a panel's own blocks, as a layout of
    /// its own that reads from the same files, so changes to what's made
    /// from it go back to where it's written.
    pub(crate) fn inner_layout(&self, id: PanelId, key: &str) -> Option<Layout> {
        let entry = self.inner_block(id, key)?.clone();
        let block = self.panel(id).blocks.iter().rev().find(|block| {
            self.layouts
                .get(block.layout)
                .is_some_and(|l| l.files.len() > block.origin.file)
        })?;
        let layout = &self.layouts[block.layout];
        Some(Layout {
            files: layout.files.clone(),
            missing: Vec::new(),
            entries: vec![entry],
        })
    }

    /// A block written inside one of a panel's own blocks, such as the
    /// settings a list gives each thing in it.
    pub fn inner_block(&self, id: PanelId, key: &str) -> Option<&Entry> {
        fn find(entries: &[Entry], origin: Origin) -> Option<&Entry> {
            entries.iter().find_map(|entry| {
                if entry.origin == origin {
                    Some(entry)
                } else {
                    find(entry.entries(), origin)
                }
            })
        }
        self.panel(id).blocks.iter().rev().find_map(|block| {
            let layout = self.layouts.get(block.layout)?;
            find(&layout.entries, block.origin)?.get(key)
        })
    }

    /// Whether one panel is somewhere inside another.
    pub fn is_inside(&self, id: PanelId, outer: PanelId) -> bool {
        let mut at = self.panel(id).parent;
        while let Some(parent) = at {
            if parent == outer {
                return true;
            }
            at = self.panel(parent).parent;
        }
        false
    }

    pub(crate) fn panel_mut(&mut self, id: PanelId) -> &mut Panel {
        &mut self.panels[id.0]
    }

    /// Where the game draws more copies of panels.
    pub fn repeats(&self) -> &[Repeat] {
        &self.repeats
    }

    pub(crate) fn repeat(&mut self, of: PanelId, x: i32, y: i32) {
        self.repeats.push(Repeat { of, x, y });
    }

    /// Shows a panel whatever its layout says.
    pub(crate) fn show(&mut self, id: PanelId) {
        self.panels[id.0].visible = true;
    }

    /// Applies a layout file to a panel, creating whatever it describes.
    pub fn apply(&mut self, host: PanelId, layout: Layout) {
        let source = self.layouts.len();
        self.apply_blocks(host, &layout.entries, source, true);
        self.layouts.push(layout);
    }

    /// The files that have been applied.
    pub fn layouts(&self) -> &[Layout] {
        &self.layouts
    }

    /// Every panel, in the order the game would create them.
    pub fn panels(&self) -> impl Iterator<Item = (PanelId, &Panel)> {
        self.panels
            .iter()
            .enumerate()
            .map(|(i, panel)| (PanelId(i), panel))
    }

    /// One panel.
    pub fn panel(&self, id: PanelId) -> &Panel {
        &self.panels[id.0]
    }

    /// Finds a panel directly inside another. Ignores upper and lower case.
    pub fn child(&self, parent: PanelId, name: &str) -> Option<PanelId> {
        self.panels()
            .find(|(_, p)| p.parent == Some(parent) && p.name.eq_ignore_ascii_case(name))
            .map(|(id, _)| id)
    }

    /// Follows names down from the screen.
    pub fn find(&self, path: &[&str]) -> Option<PanelId> {
        path.iter()
            .try_fold(Self::ROOT, |id, name| self.child(id, name))
    }

    /// Where a panel ends up on screen.
    pub fn screen_rect(&self, id: PanelId) -> Rect {
        let panel = self.panel(id);
        let (mut x, mut y) = self.place_in_parent(id, &mut Vec::new());
        if let Some(parent) = panel.parent {
            let parent = self.screen_rect(parent);
            x += parent.x;
            y += parent.y;
        }
        Rect { x, y, ..panel.rect }
    }

    /// The part of a panel that isn't cut off by whatever it sits inside, or
    /// `None` if it's cut off completely.
    pub fn visible_rect(&self, id: PanelId) -> Option<Rect> {
        let mut rect = self.screen_rect(id);
        let mut parent = self.panel(id).parent;
        while let Some(id) = parent {
            rect = rect.overlap(self.screen_rect(id))?;
            parent = self.panel(id).parent;
        }
        Some(rect)
    }

    /// What a panel's place and size are measured against.
    pub fn space(&self, id: PanelId) -> Space {
        self.space_for(id, self.panel(id).setting("proportionalToParent"))
    }

    /// Places are measured against the whole screen, not the parent, unless a
    /// panel asks otherwise.
    fn space_for(&self, id: PanelId, to_parent: Option<&str>) -> Space {
        let Rect { width, height, .. } = match self.panel(id).parent {
            Some(parent) if to_parent.is_some_and(|v| units::whole(v) == 1) => {
                self.panel(parent).rect
            }
            _ => self.panel(Self::ROOT).rect,
        };
        Space { width, height }
    }

    /// Turns units into pixels for this screen.
    pub fn scale(&self) -> Scale {
        self.scale
    }

    /// How a panel follows another one, if it's pinned.
    pub fn pinned_to(&self, id: PanelId) -> Option<Pinned> {
        let panel = self.panel(id);
        let pin = panel.pin.as_ref()?;
        let sibling = self.child(panel.parent?, &pin.sibling)?;
        (sibling != id).then(|| Pinned {
            sibling,
            direction: pin.theirs.direction(),
            corner: pin.ours,
        })
    }

    fn place_in_parent(&self, id: PanelId, following: &mut Vec<PanelId>) -> (i32, i32) {
        let panel = self.panel(id);
        let Rect {
            x,
            y,
            width,
            height,
        } = panel.rect;
        let sibling = panel
            .pin
            .as_ref()
            .zip(panel.parent)
            .and_then(|(pin, parent)| {
                let sibling = self.child(parent, &pin.sibling)?;
                Some((pin, sibling))
            });
        let Some((pin, sibling)) = sibling else {
            return (x, y);
        };
        following.push(id);
        // Two panels pinned to each other have no right answer.
        if following.contains(&sibling) {
            return (x, y);
        }
        let base = self.place_in_parent(sibling, following);
        let size = self.panel(sibling).rect;
        let theirs = pin.theirs.on(size.width, size.height);
        let ours = pin.ours.on_own(width, height);
        let direction = pin.theirs.direction();
        (
            base.0 + theirs.0 - ours.0 + x * direction.0,
            base.1 + theirs.1 - ours.1 + y * direction.1,
        )
    }

    fn apply_blocks(&mut self, host: PanelId, blocks: &[Entry], source: usize, top: bool) {
        for block in blocks {
            if !matches!(block.body, Body::Block(_)) {
                continue;
            }
            let is_host = self.panel(host).name.eq_ignore_ascii_case(&block.key);
            let existing = if is_host {
                Some(host)
            } else {
                self.child(host, &block.key)
            };
            let control = block.value("ControlName");
            let target = match existing {
                Some(id) => id,
                // At the top of a file, a block with no control is usually for
                // a panel the game makes itself. Deeper down it's just data.
                None if control.is_some() || top => self.add_panel(host, &block.key),
                None => continue,
            };
            self.apply_block(target, block, source, (!top).then_some(host));
        }
    }

    fn has_picture(&self, id: PanelId) -> bool {
        let control = self.panel(id).control.as_deref();
        control.is_some_and(|c| c.eq_ignore_ascii_case("CExImageButton"))
    }

    fn apply_block(&mut self, id: PanelId, block: &Entry, source: usize, inside: Option<PanelId>) {
        let space = self.space_for(id, block.value("proportionalToParent"));
        let scale = self.scale;
        let panel = &mut self.panels[id.0];

        let rect = &mut panel.rect;
        if !panel.held {
            (rect.width, rect.height) = units::size(
                block.value("wide"),
                block.value("tall"),
                (rect.width, rect.height),
                space,
                scale,
            );
            if let Some(text) = block.value("xpos") {
                rect.x = units::position(text, rect.width, space.width, scale);
            }
            if let Some(text) = block.value("ypos") {
                rect.y = units::position(text, rect.height, space.height, scale);
            }
        }

        if let Some(z) = block.value("zpos") {
            panel.z = units::whole(z);
        }
        match block.value("visible").map_or(1, units::whole) {
            0 => panel.visible = false,
            1 => panel.visible = true,
            _ => {}
        }
        // Fully see-through is as good as hidden until something fades it in.
        if block.value("alpha").is_some_and(|a| units::whole(a) == 0) {
            panel.visible = false;
        }
        if let Some(control) = block.value("ControlName") {
            panel.control = Some(control.to_owned());
        }
        if let Some(name) = block.value("fieldName") {
            panel.name = name.to_owned();
        }
        let corner = |key| block.value(key).map_or(Corner::TopLeft, Corner::parse);
        if !panel.held {
            panel.pin = block.value("pin_to_sibling").map(|sibling| Pin {
                sibling: sibling.to_owned(),
                ours: corner("pin_corner_to_sibling"),
                theirs: corner("pin_to_sibling_corner"),
            });
        }
        panel.blocks.push(Block {
            name: block.key.clone(),
            layout: source,
            origin: block.origin,
            inside,
        });
        panel.apply_settings(block, source);
        if let Some(model) = block.get("model") {
            let values = model
                .entries()
                .iter()
                .filter_map(|entry| match &entry.body {
                    Body::Value(value) => Some((entry.key.clone(), value.clone())),
                    Body::Block(_) => None,
                });
            panel.model = values.collect();
        }

        if panel.control.as_deref().is_none_or(is_container) {
            self.apply_blocks(id, block.entries(), source, false);
        } else if let Some(image) = block.get("SubImage").filter(|_| self.has_picture(id)) {
            // Buttons of this kind make their own panel for a picture.
            let target = self
                .child(id, "SubImage")
                .unwrap_or_else(|| self.add_panel(id, "SubImage"));
            self.apply_block(target, image, source, Some(id));
        }
    }
}

impl Panel {
    /// The value with this name. Ignores upper and lower case.
    pub fn setting(&self, key: &str) -> Option<&str> {
        self.settings
            .iter()
            .find(|s| s.key.eq_ignore_ascii_case(key))
            .map(|s| s.value.as_str())
    }

    /// The first value with a name wins within a block, but a later block
    /// replaces an earlier one.
    fn apply_settings(&mut self, block: &Entry, layout: usize) {
        let mut seen: Vec<&str> = Vec::new();
        for entry in block.entries() {
            let Body::Value(value) = &entry.body else {
                continue;
            };
            if seen.iter().any(|key| key.eq_ignore_ascii_case(&entry.key)) {
                continue;
            }
            seen.push(&entry.key);
            let setting = Setting {
                key: entry.key.clone(),
                value: value.clone(),
                layout,
                origin: entry.origin,
            };
            match self
                .settings
                .iter_mut()
                .find(|s| s.key.eq_ignore_ascii_case(&entry.key))
            {
                Some(existing) => *existing = setting,
                None => self.settings.push(setting),
            }
        }
    }

    /// Every panel starts at 64 by 24 pixels until told otherwise.
    fn new(name: &str, parent: Option<PanelId>) -> Self {
        Self {
            name: name.to_owned(),
            control: None,
            parent,
            rect: Rect {
                x: 0,
                y: 0,
                width: 64,
                height: 24,
            },
            visible: true,
            z: 0,
            blocks: Vec::new(),
            settings: Vec::new(),
            model: Vec::new(),
            fixed: false,
            held: false,
            given: Given::default(),
            pin: None,
        }
    }
}
