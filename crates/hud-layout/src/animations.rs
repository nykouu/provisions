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
                let mut out: Vec<Vec<String>> = Vec::new();
                for word in &words[i + 3..end] {
                    let starts = [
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
                    ]
                    .iter()
                    .any(|c| word.eq_ignore_ascii_case(c));
                    match out.last_mut() {
                        Some(step) if !starts => step.push(word.clone()),
                        _ => out.push(vec![word.clone()]),
                    }
                }
                return Some(out);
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
