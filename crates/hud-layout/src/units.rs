//! The little language of `xpos`, `ypos`, `wide` and `tall`.
//!
//! Numbers are in units of 1/480 of the screen's height. Each step rounds
//! towards zero, exactly where the game does, so results match to the pixel.

/// Turns HUD units into pixels, and back.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scale {
    screen_height: i32,
}

impl Scale {
    /// For a screen of this height in pixels.
    pub fn new(screen_height: i32) -> Self {
        Self { screen_height }
    }

    /// Units to pixels.
    pub fn to_pixels(self, units: i32) -> i32 {
        (f64::from(units) * (f64::from(self.screen_height) / 480.0)) as i32
    }

    /// Pixels to units.
    pub fn to_units(self, pixels: i32) -> i32 {
        (pixels as f32 / (self.screen_height as f32 / 480.0)) as i32
    }
}

/// What a size or position is measured against.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Space {
    /// Width in pixels.
    pub width: i32,
    /// Height in pixels.
    pub height: i32,
}

/// Works out a panel's width and height in pixels.
///
/// `current` is the size it has already, which is kept for anything not given.
pub fn size(
    wide: Option<&str>,
    tall: Option<&str>,
    current: (i32, i32),
    space: Space,
    scale: Scale,
) -> (i32, i32) {
    (
        length(
            wide,
            tall,
            current.0,
            current.1,
            space.width,
            space.height,
            scale,
            false,
        ),
        length(
            tall,
            wide,
            current.1,
            current.0,
            space.height,
            space.width,
            scale,
            false,
        ),
    )
}

#[allow(clippy::too_many_arguments)]
fn length(
    text: Option<&str>,
    other: Option<&str>,
    current: i32,
    other_current: i32,
    space: i32,
    other_space: i32,
    scale: Scale,
    from_other: bool,
) -> i32 {
    let Some(text) = text else { return current };
    let (kind, rest) = split_letter(text, "fops");
    match kind {
        // Fill, less this much.
        Some('f') => space - scale.to_pixels(whole(rest)),
        // A multiple of the other side.
        Some('o') => {
            if from_other {
                // Each side asks for the other, so the game gives up.
                return 0;
            }
            let other = length(
                other,
                text.into(),
                other_current,
                current,
                other_space,
                space,
                scale,
                true,
            );
            // The game converts to units and back, which can lose a pixel.
            let other = scale.to_pixels(scale.to_units(other));
            (other as f32 * decimal(rest)) as i32
        }
        // A share of the space. The whole part is also taken off first.
        Some('p') => ((space - scale.to_pixels(whole(rest))) as f32 * decimal(rest)) as i32,
        // A multiple of the size it already has.
        Some('s') => (current as f32 * decimal(rest)) as i32,
        _ => scale.to_pixels(whole(rest)),
    }
}

/// Works out a position in pixels along one axis.
///
/// `size` is the panel's own size, and `space` is what it's measured against.
pub fn position(text: &str, size: i32, space: i32, scale: Scale) -> i32 {
    let mut result = 0;
    let mut sign = 1;
    let mut rest = text;
    loop {
        let (side, after) = split_letter(rest, "rc");
        let (unit, number) = split_letter(after, "sp");
        let offset = match unit {
            Some('s') => (size as f32 * decimal(number)) as i32,
            Some('p') => (space as f32 * decimal(number)) as i32,
            _ => scale.to_pixels(whole(number)),
        };
        result += sign
            * match side {
                Some('r') => space - offset,
                Some('c') => space / 2 + offset,
                _ => offset,
            };

        // Sums such as `c-50+s0.5` carry on after the number.
        let unsigned = number.strip_prefix(['+', '-']).unwrap_or(number);
        let next = unsigned.trim_start_matches(|c: char| c.is_ascii_digit() || c == '.');
        sign = match next.as_bytes().first() {
            Some(b'+') => 1,
            Some(b'-') => -1,
            _ => return result,
        };
        rest = &next[1..];
    }
}

/// Changes a position so that it comes out at `target` pixels, or as near as
/// whole units allow. What it's measured from stays the same: `c-50` might
/// become `c-37`, and `rs1-5` might become `rs1-9`.
pub fn move_to(text: &str, target: i32, size: i32, space: i32, scale: Scale) -> String {
    let place = |text: &str| position(text, size, space, scale);
    if place(text) == target {
        return text.to_owned();
    }
    let mut terms = terms(text);
    // A plain number at the end is the easiest to change. Failing that, one
    // measured from a side, such as `r10`. Failing that, add one.
    let plain = |t: &&mut Term| t.unit.is_none();
    let at = match terms.iter_mut().rev().find(plain) {
        Some(term) => {
            term.number = whole(&term.number).to_string();
            terms.iter().rposition(|t| t.unit.is_none())
        }
        None => None,
    };
    let at = at.unwrap_or_else(|| {
        terms.push(Term {
            negative: false,
            side: None,
            unit: None,
            number: "0".to_owned(),
        });
        terms.len() - 1
    });
    let first = whole(&terms[at].number);
    let near = first.saturating_add(scale.to_units((target - place(text)).abs()));
    let reach = near - first + 2;
    let mut best = (i32::MAX, text.to_owned());
    for number in (first - reach)..=(first + reach) {
        terms[at].number = number.to_string();
        let candidate = join(&terms);
        let miss = (place(&candidate) - target).abs();
        if miss < best.0 {
            best = (miss, candidate);
        }
    }
    best.1
}

/// Changes a width or height so that it comes out at `target` pixels. A size
/// that fills the screen keeps doing so, and anything else becomes plain.
pub fn size_to(text: &str, target: i32, space: i32, scale: Scale) -> String {
    let fills = matches!(split_letter(text, "f").0, Some('f'));
    let wanted = if fills { space - target } else { target };
    let near = scale.to_units(wanted);
    let number = (near - 2..=near + 2)
        .min_by_key(|&n| (scale.to_pixels(n) - wanted).abs())
        .unwrap_or(near);
    format!("{}{number}", if fills { "f" } else { "" })
}

/// One part of a sum like `c-50+s0.5`.
struct Term {
    negative: bool,
    side: Option<char>,
    unit: Option<char>,
    number: String,
}

fn terms(text: &str) -> Vec<Term> {
    let mut terms = Vec::new();
    let mut negative = false;
    let mut rest = text;
    loop {
        let (side, after) = split_letter(rest, "rc");
        let (unit, number) = split_letter(after, "sp");
        let unsigned = number.strip_prefix(['+', '-']).unwrap_or(number);
        let next = unsigned.trim_start_matches(|c: char| c.is_ascii_digit() || c == '.');
        terms.push(Term {
            negative,
            side,
            unit,
            number: number[..number.len() - next.len()].to_owned(),
        });
        negative = match next.as_bytes().first() {
            Some(b'+') => false,
            Some(b'-') => true,
            _ => return terms,
        };
        rest = &next[1..];
    }
}

fn join(terms: &[Term]) -> String {
    let mut text = String::new();
    for (i, term) in terms.iter().enumerate() {
        let mut number = term.number.clone();
        let mut negative = term.negative;
        if i > 0 {
            // `+-5` would work, but nobody writes it that way.
            if term.side.is_none() && term.unit.is_none() {
                if let Some(positive) = number.strip_prefix('-') {
                    number = positive.to_owned();
                    negative = !negative;
                }
            }
            text.push(if negative { '-' } else { '+' });
        }
        text.extend(term.side);
        text.extend(term.unit);
        text.push_str(&number);
    }
    text
}

fn split_letter<'a>(text: &'a str, letters: &str) -> (Option<char>, &'a str) {
    let first = text.chars().next().map(|c| c.to_ascii_lowercase());
    match first {
        Some(c) if letters.contains(c) => (Some(c), &text[1..]),
        _ => (None, text),
    }
}

/// Reads a whole number from the start of some text, like C's `atoi`.
pub fn whole(text: &str) -> i32 {
    let text = text.trim_start();
    let (negative, digits) = match text.as_bytes().first() {
        Some(b'-') => (true, &text[1..]),
        Some(b'+') => (false, &text[1..]),
        _ => (false, text),
    };
    let value = digits
        .bytes()
        .take_while(u8::is_ascii_digit)
        .fold(0i32, |n, b| {
            n.saturating_mul(10).saturating_add(i32::from(b - b'0'))
        });
    if negative {
        -value
    } else {
        value
    }
}

/// Reads a decimal number from the start of some text, like C's `atof`.
pub fn decimal(text: &str) -> f32 {
    let text = text.trim_start();
    let mut end = 0;
    let mut seen_dot = false;
    for (i, b) in text.bytes().enumerate() {
        match b {
            b'+' | b'-' if i == 0 => {}
            b'.' if !seen_dot => seen_dot = true,
            b'0'..=b'9' => {}
            _ => break,
        }
        end = i + 1;
    }
    text[..end].parse::<f64>().unwrap_or(0.0) as f32
}
