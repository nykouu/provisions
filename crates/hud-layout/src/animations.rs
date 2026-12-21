//! Where the game's animations leave things. Some screens, such as the match
//! summary, slide their panels into place, so the files alone only say where
//! they start.

use crate::merge::Files;

/// The file that lists the animation files, in the order the game reads them.
const MANIFEST: &str = "scripts/hudanimations_manifest.txt";

/// One property that an animation ends on, such as `xpos` 0.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change {
    /// The panel's name.
    pub panel: String,
    /// The property, such as `xpos` or `alpha`, in lower case.
    pub property: String,
    /// What it ends as, as written.
    pub value: String,
}

/// The words that start a step of an event.
const COMMANDS: [&str; 13] = [
    "animate",
    "runevent",
    "firecommand",
    "playsound",
    "setvisible",
    "stopevent",
    "stoppanelanimations",
    "setinputenabled",
    "runeventchild",
    "stopanimation",
    "setfont",
    "settexture",
    "setstring",
];

/// The words of an animation file, with quotes taken off and comments left
/// out.
fn words(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in text.lines() {
        let line = line.split("//").next().unwrap_or_default();
        let mut rest = line.trim();
        while !rest.is_empty() {
            if let Some(quoted) = rest.strip_prefix('"') {
                let end = quoted.find('"').unwrap_or(quoted.len());
                out.push(quoted[..end].to_owned());
                rest = quoted.get(end + 1..).unwrap_or_default().trim_start();
            } else {
                let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
                out.push(rest[..end].to_owned());
                rest = rest[end..].trim_start();
            }
        }
    }
    out
}

/// The files the game reads animations from, in its order.
fn files_in_order(files: &dyn Files) -> Vec<String> {
    let listed: Vec<String> = files
        .read(MANIFEST)
        .map(|bytes| {
            let words = words(&String::from_utf8_lossy(&bytes));
            words
                .windows(2)
                .filter(|pair| pair[0].eq_ignore_ascii_case("file"))
                .map(|pair| pair[1].replace('\\', "/").to_ascii_lowercase())
                .collect()
        })
        .unwrap_or_default();
    if listed.is_empty() {
        vec!["scripts/hudanimations_tf.txt".to_owned()]
    } else {
        listed
    }
}

/// The steps of an event: the first one the game finds by that name wins.
fn steps(files: &dyn Files, event: &str) -> Option<Vec<Vec<String>>> {
    for file in files_in_order(files) {
        let Some(bytes) = files.read(&file) else {
            continue;
        };
        let words = words(&String::from_utf8_lossy(&bytes));
        let mut i = 0;
        while i + 2 < words.len() {
            if words[i].eq_ignore_ascii_case("event")
                && words[i + 1].eq_ignore_ascii_case(event)
                && words[i + 2] == "{"
            {
                let end = words[i + 3..]
                    .iter()
                    .position(|w| w == "}")
                    .map_or(words.len(), |n| i + 3 + n);
                // Each step starts with a command word.
                return Some(split(&words[i + 3..end]));
            }
            i += 1;
        }
    }
    None
}

/// Where an event leaves each property it changes. Later steps win, and
/// events it runs are followed.
pub fn changes(files: &dyn Files, event: &str) -> Vec<Change> {
    let mut out = Vec::new();
    follow(files, event, &mut out, 0);
    out
}

fn follow(files: &dyn Files, event: &str, out: &mut Vec<Change>, depth: u8) {
    if depth > 4 {
        return;
    }
    for step in steps(files, event).unwrap_or_default() {
        let command = step[0].to_ascii_lowercase();
        match (command.as_str(), &step[1..]) {
            ("animate", [panel, property, value, ..]) => {
                let property = property.to_ascii_lowercase();
                out.retain(|c: &Change| {
                    !(c.panel.eq_ignore_ascii_case(panel) && c.property == property)
                });
                out.push(Change {
                    panel: panel.clone(),
                    property,
                    value: value.clone(),
                });
            }
            ("setvisible", [panel, value, ..]) => {
                out.retain(|c: &Change| {
                    !(c.panel.eq_ignore_ascii_case(panel) && c.property == "visible")
                });
                out.push(Change {
                    panel: panel.clone(),
                    property: "visible".to_owned(),
                    value: value.clone(),
                });
            }
            ("runevent", [name, ..]) => follow(files, name, out, depth + 1),
            _ => {}
        }
    }
}

/// One timed change in an animation, as a preview plays it.
#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    /// The panel's name.
    pub panel: String,
    /// The property, such as `xpos` or `alpha`, in lower case. Showing or
    /// hiding is `visible`.
    pub property: String,
    /// What it becomes, as written.
    pub value: String,
    /// How it gets there: `linear`, `accel`, `deaccel`, `spline`, `pulse`,
    /// `flicker`, `gain`, `bias` or `bounce`, in lower case.
    pub curve: String,
    /// The curve's own number, such as how fast a pulse is.
    pub param: f32,
    /// When it starts, in seconds from the start of the event.
    pub start: f32,
    /// How long it takes, in seconds.
    pub duration: f32,
}

/// Every event in the animation files, read once: the first by each name
/// wins, as in the game.
pub struct Library {
    events: Vec<(String, Vec<Vec<String>>)>,
    by_name: std::collections::HashMap<String, usize>,
}

impl Library {
    /// Reads all the animation files.
    pub fn read(files: &dyn Files) -> Self {
        let mut library = Self {
            events: Vec::new(),
            by_name: std::collections::HashMap::new(),
        };
        for file in files_in_order(files) {
            let Some(bytes) = files.read(&file) else {
                continue;
            };
            let words = words(&String::from_utf8_lossy(&bytes));
            let mut i = 0;
            while i + 2 < words.len() {
                if words[i].eq_ignore_ascii_case("event") && words[i + 2] == "{" {
                    let end = words[i + 3..]
                        .iter()
                        .position(|w| w == "}")
                        .map_or(words.len(), |n| i + 3 + n);
                    let key = words[i + 1].to_ascii_lowercase();
                    if !library.by_name.contains_key(&key) {
                        library.by_name.insert(key, library.events.len());
                        library
                            .events
                            .push((words[i + 1].clone(), split(&words[i + 3..end])));
                    }
                    i = end;
                }
                i += 1;
            }
        }
        library
    }

    /// The names of every event.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.events.iter().map(|(name, _)| name.as_str())
    }

    fn steps(&self, event: &str) -> &[Vec<String>] {
        self.by_name
            .get(&event.to_ascii_lowercase())
            .map_or(&[], |&i| &self.events[i].1)
    }

    /// Everything an event does over time, following the events it runs.
    pub fn timeline(&self, event: &str) -> Vec<Step> {
        let mut out = Vec::new();
        self.play(event, 0.0, &mut out, 0);
        out.sort_by(|a, b| a.start.total_cmp(&b.start));
        out
    }

    /// The panels an event changes, following the events it runs.
    pub fn panels(&self, event: &str) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for step in self.timeline(event) {
            if !out.iter().any(|p| p.eq_ignore_ascii_case(&step.panel)) {
                out.push(step.panel);
            }
        }
        out
    }

    fn play(&self, event: &str, offset: f32, out: &mut Vec<Step>, depth: u8) {
        if depth > 6 {
            return;
        }
        play_steps(self, self.steps(event), offset, out, depth);
    }
}

/// Splits an event's words into steps, each starting with a command.
fn split(words: &[String]) -> Vec<Vec<String>> {
    let mut out: Vec<Vec<String>> = Vec::new();
    for word in words {
        let starts = COMMANDS.iter().any(|c| word.eq_ignore_ascii_case(c));
        match out.last_mut() {
            Some(step) if !starts => step.push(word.clone()),
            _ => out.push(vec![word.clone()]),
        }
    }
    out
}

/// Everything an event does over time, following the events it runs.
pub fn timeline(files: &dyn Files, event: &str) -> Vec<Step> {
    Library::read(files).timeline(event)
}

fn play_steps(
    library: &Library,
    steps: &[Vec<String>],
    offset: f32,
    out: &mut Vec<Step>,
    depth: u8,
) {
    let number = |text: &str| text.trim().parse::<f32>().unwrap_or(0.0);
    for step in steps {
        let command = step[0].to_ascii_lowercase();
        match (command.as_str(), &step[1..]) {
            ("animate", [panel, property, value, curve, rest @ ..]) => {
                let curve = curve.to_ascii_lowercase();
                // A few curves take a number of their own first.
                let takes = ["pulse", "flicker", "gain", "bias"].contains(&curve.as_str());
                let (param, times) = if takes {
                    (
                        rest.first().map_or(0.0, |p| number(p)),
                        rest.get(1..).unwrap_or_default(),
                    )
                } else {
                    (0.0, rest)
                };
                out.push(Step {
                    panel: panel.clone(),
                    property: property.to_ascii_lowercase(),
                    value: value.clone(),
                    curve,
                    param,
                    start: offset + times.first().map_or(0.0, |t| number(t)),
                    duration: times.get(1).map_or(0.0, |t| number(t)),
                });
            }
            ("setvisible", [panel, value, rest @ ..]) => out.push(Step {
                panel: panel.clone(),
                property: "visible".to_owned(),
                value: value.clone(),
                curve: "linear".to_owned(),
                param: 0.0,
                start: offset + rest.first().map_or(0.0, |t| number(t)),
                duration: 0.0,
            }),
            ("runevent", [name, rest @ ..]) => {
                let delay = rest.first().map_or(0.0, |t| number(t));
                library.play(name, offset + delay, out, depth + 1);
            }
            _ => {}
        }
    }
}

/// The names of every event, from all the animation files.
pub fn events(files: &dyn Files) -> Vec<String> {
    Library::read(files).names().map(str::to_owned).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fake(Vec<(&'static str, &'static str)>);
    impl Files for Fake {
        fn read(&self, path: &str) -> Option<Vec<u8>> {
            self.0
                .iter()
                .find(|(p, _)| *p == path)
                .map(|(_, t)| t.as_bytes().to_vec())
        }
    }

    #[test]
    fn a_timeline_follows_events_it_runs_after_their_delay() {
        let files = Fake(vec![(
            "scripts/hudanimations_tf.txt",
            "event Hurt { Animate Health Alpha 0 Linear 0 0.5\n RunEvent Glow 1.0 }\nevent Glow { Animate Health FgColor \"255 0 0 255\" Pulse 4 0.25 0.5 }",
        )]);
        let steps = timeline(&files, "hurt");
        assert_eq!(steps.len(), 2);
        assert_eq!(
            (steps[0].property.as_str(), steps[0].duration),
            ("alpha", 0.5)
        );
        assert_eq!(steps[1].curve, "pulse");
        assert_eq!(
            (steps[1].param, steps[1].start, steps[1].duration),
            (4.0, 1.25, 0.5)
        );
        assert_eq!(events(&files), vec!["Hurt".to_owned(), "Glow".to_owned()]);
    }

    #[test]
    fn the_first_event_by_a_name_wins_and_runs_others() {
        let files = Fake(vec![
            (MANIFEST, "hudanimations_manifest { \"file\" \"scripts/mine.txt\" \"file\" \"scripts/hudanimations_tf.txt\" }"),
            ("scripts/mine.txt", "event Slide { Animate Blue xpos \"c-100\" Linear 0 1 // mine\n RunEvent Other 0 }"),
            ("scripts/hudanimations_tf.txt", "event Slide { Animate Blue xpos 0 Accel 0 1 }\nevent Other { Animate Red Alpha 0 Linear 0 1 Animate Red Alpha 255 Linear 1 1 }"),
        ]);
        let found = changes(&files, "slide");
        assert_eq!(
            found,
            vec![
                Change {
                    panel: "Blue".into(),
                    property: "xpos".into(),
                    value: "c-100".into()
                },
                Change {
                    panel: "Red".into(),
                    property: "alpha".into(),
                    value: "255".into()
                },
            ]
        );
    }
}
