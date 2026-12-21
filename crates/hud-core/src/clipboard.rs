//! Copying things out of one HUD and putting them in another, or back in the
//! same one.
//!
//! What's copied is what can be seen: words in their font, size and colour,
//! pictures as they're drawn, and plain coloured boxes. Each becomes something
//! new that stands on its own in the HUD it's pasted into.

use std::collections::HashSet;

use crate::assets::FontFile;
use crate::edit::{Change, ChangeError, Painted, ShapeKind, Status};
use crate::view::{self, Element, Request};
use crate::{Clip, Hud};

/// One thing that was copied.
#[derive(Clone, Debug)]
pub struct Copied {
    /// Where it was: left, top, width and height, in pixels.
    pub area: [f64; 4],
    /// What it shows.
    pub what: What,
    /// The colour behind it.
    pub fill: Option<[u8; 4]>,
    /// Whether that colour has round corners.
    pub round: bool,
}

/// What a copied thing shows.
#[derive(Clone, Debug)]
pub enum What {
    /// Some words.
    Words {
        /// The words themselves.
        words: String,
        /// Their typeface.
        family: String,
        /// How tall a line of them is.
        pixels: f64,
        /// Their colour.
        colour: [u8; 4],
    },
    /// A picture, as it was drawn.
    Picture {
        /// What it was called.
        name: String,
        /// The picture, tinted and cut out as it was shown.
        clip: Clip,
    },
    /// Only its colour.
    Plain,
}

/// Everything copied at once, and the screen it was copied from.
#[derive(Clone, Debug, Default)]
pub struct Clipboard {
    /// What was copied, from the back to the front.
    pub items: Vec<Copied>,
    /// The screen's width and height.
    pub screen: [i32; 2],
    /// The copied words' fonts, in case the HUD they go into doesn't have
    /// them.
    pub fonts: Vec<FontFile>,
}

impl Clipboard {
    /// Whether nothing was copied.
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
}

/// Copies elements, with everything inside them, as they look on a screen.
pub fn copy(hud: &Hud, request: Request, ids: &[String]) -> Result<Clipboard, String> {
    let view = view::describe(hud, request).map_err(|e| e.to_string())?;
    let mut family: HashSet<&str> = ids.iter().map(String::as_str).collect();
    let mut chosen: Vec<&Element> = Vec::new();
    // Parents come before what's inside them, so one pass finds them all.
    for e in &view.elements {
        let inside = e.parent.as_deref().is_some_and(|p| family.contains(p));
        if family.contains(e.id.as_str()) || inside {
            family.insert(&e.id);
            if e.shown && !e.sample && e.effect_of.is_none() {
                chosen.push(e);
            }
        }
    }
    let mut items = Vec::new();
    let mut fonts: Vec<FontFile> = Vec::new();
    for e in chosen {
        let area = e.area.map(f64::from);
        let round = e.rounding.iter().any(|&r| r > 0);
        let picture = e.picture.as_ref().and_then(|shown| {
            let mut clip = hud.clip(&shown.name)?;
            if let Some(tint) = shown.tint {
                tint_clip(&mut clip, tint);
            }
            if let Some(crop) = shown.crop {
                crop_clip(&mut clip, crop);
            }
            let name = shown
                .name
                .rsplit(['/', '\\'])
                .next()
                .unwrap_or("image")
                .to_owned();
            Some(What::Picture { name, clip })
        });
        let has_picture = picture.is_some();
        if let Some(picture) = picture {
            items.push(Copied {
                area,
                what: picture,
                fill: e.fill,
                round,
            });
        }
        let words = e.text.as_ref().filter(|t| !t.words.trim().is_empty());
        if let Some(text) = words {
            if !fonts.iter().any(|f| f.family == text.family) {
                if let Some(bytes) = hud.font(&text.family) {
                    fonts.push(FontFile {
                        family: text.family.clone(),
                        bytes,
                    });
                }
            }
            items.push(Copied {
                area,
                what: What::Words {
                    words: text.words.clone(),
                    family: text.family.clone(),
                    pixels: f64::from(text.pixels),
                    colour: text.colour,
                },
                // A picture already took the colour behind.
                fill: e.fill.filter(|_| !has_picture),
                round,
            });
        } else if !has_picture && e.fill.is_some() {
            items.push(Copied {
                area,
                what: What::Plain,
                fill: e.fill,
                round,
            });
        }
    }
    Ok(Clipboard {
        items,
        screen: [request.width, request.height],
        fonts,
    })
}

/// Puts copied things in a HUD, where they were on the screen they came from.
/// They're undone together. Gives the ids of what was made.
pub fn paste(
    hud: &mut Hud,
    request: Request,
    board: &Clipboard,
    label: &str,
) -> Result<(Status, Vec<String>), ChangeError> {
    let [width, height] = board.screen;
    // The same distance from the middle across, and the same share of the
    // way down.
    let scale = f64::from(request.height) / f64::from(height.max(1));
    let shift = f64::from(request.width) / 2.0 - f64::from(width) / 2.0 * scale;
    let mut made = Vec::new();
    let mut status = hud.status();
    for item in &board.items {
        let [x, y, w, h] = item.area;
        let area = [x * scale + shift, y * scale, w * scale, h * scale];
        let before: HashSet<String> = ids(hud, request)?;
        let add = match &item.what {
            What::Words { words, .. } => Change::Add {
                id: String::new(),
                area,
                words: words.clone(),
                name: String::new(),
                picture: None,
                shape: None,
            },
            What::Picture { name, clip } => Change::Add {
                id: String::new(),
                area,
                words: String::new(),
                name: name.clone(),
                picture: Some(clip.clone()),
                shape: None,
            },
            What::Plain => Change::Add {
                id: String::new(),
                area,
                words: String::new(),
                name: String::new(),
                picture: None,
                shape: Some(if item.round {
                    ShapeKind::Rounded
                } else {
                    ShapeKind::Rectangle
                }),
            },
        };
        status = hud.change(request, &add, label)?;
        let view = view::describe(hud, request).map_err(ChangeError::Missing)?;
        let Some(new) = view
            .elements
            .iter()
            .find(|e| e.added && !before.contains(&e.id))
            .map(|e| e.id.clone())
        else {
            continue;
        };
        let mut then = Vec::new();
        if let What::Words {
            family,
            pixels,
            colour,
            ..
        } = &item.what
        {
            let known = hud.fonts().iter().any(|f| f.name == *family);
            let file = board.fonts.iter().find(|f| f.family == *family).cloned();
            if known || file.is_some() {
                then.push(Change::Font {
                    id: new.clone(),
                    family: family.clone(),
                    everywhere: false,
                    file: if known { None } else { file },
                });
            }
            then.push(Change::Letters {
                id: new.clone(),
                pixels: pixels * scale,
            });
            then.push(Change::Colour {
                id: new.clone(),
                part: Painted::Letters,
                colour: *colour,
            });
        }
        if let Some(fill) = item.fill {
            then.push(Change::Colour {
                id: new.clone(),
                part: Painted::Background,
                colour: fill,
            });
        }
        for change in then {
            // A detail that can't be copied leaves the rest in place.
            if let Ok(after) = hud.change(request, &change, label) {
                status = after;
            }
        }
        made.push(new);
    }
    Ok((status, made))
}

fn ids(hud: &Hud, request: Request) -> Result<HashSet<String>, ChangeError> {
    let view = view::describe(hud, request).map_err(ChangeError::Missing)?;
    Ok(view.elements.into_iter().map(|e| e.id).collect())
}

fn tint_clip(clip: &mut Clip, tint: [u8; 4]) {
    for (channel, tint) in clip
        .frames
        .iter_mut()
        .flat_map(|frame| frame.pixels.iter_mut())
        .flat_map(|pixel| pixel.iter_mut().zip(tint))
    {
        *channel = (u16::from(*channel) * u16::from(tint) / 255) as u8;
    }
}

fn crop_clip(clip: &mut Clip, [left, top, width, height]: [i32; 4]) {
    for frame in &mut clip.frames {
        let (w, h) = (frame.width as i32, frame.height as i32);
        let (left, top) = (left.clamp(0, w), top.clamp(0, h));
        let (width, height) = (width.clamp(1, w - left), height.clamp(1, h - top));
        if w - left < 1 || h - top < 1 {
            continue;
        }
        let mut pixels = Vec::with_capacity((width * height) as usize);
        for row in top..top + height {
            let start = (row * w + left) as usize;
            pixels.extend_from_slice(&frame.pixels[start..start + width as usize]);
        }
        frame.pixels = pixels;
        frame.width = width as _;
        frame.height = height as _;
    }
}
