//! Keeps track of changes before they're saved, so they can be undone.

use std::collections::BTreeMap;
use std::mem;

/// What a file holds. `None` means that the HUD doesn't have the file.
pub(crate) type Contents = Option<Vec<u8>>;

/// Enough to undo a whole evening's work.
const MOST_STEPS: usize = 500;

#[derive(Default)]
pub(crate) struct Edits {
    files: BTreeMap<String, Edited>,
    done: Vec<Step>,
    undone: Vec<Step>,
    /// Changes since the last finished step.
    open: BTreeMap<String, Contents>,
}

struct Edited {
    /// What's on disk, as far as we know.
    saved: Contents,
    now: Contents,
    /// What it held when the HUD was opened.
    first: Contents,
}

/// What each file held before or after a change.
struct Step {
    label: String,
    before: BTreeMap<String, Contents>,
}

impl Edits {
    /// What an edited file holds now. `None` if it was never edited.
    pub(crate) fn current(&self, path: &str) -> Option<Option<&[u8]>> {
        self.files.get(path).map(|file| file.now.as_deref())
    }

    /// Every file that has been edited.
    pub(crate) fn paths(&self) -> impl Iterator<Item = &str> {
        self.files.keys().map(String::as_str)
    }

    /// What an edited file held when the HUD was opened.
    pub(crate) fn first(&self, path: &str) -> Option<Option<&[u8]>> {
        self.files.get(path).map(|file| file.first.as_deref())
    }

    /// Changes a file. `saved` reads what's on disk, the first time.
    pub(crate) fn put(&mut self, path: &str, now: Contents, saved: impl Fn() -> Contents) {
        let file = self.files.entry(path.to_owned()).or_insert_with(|| {
            let saved = saved();
            Edited {
                now: saved.clone(),
                first: saved.clone(),
                saved,
            }
        });
        let before = mem::replace(&mut file.now, now);
        self.open.entry(path.to_owned()).or_insert(before);
    }

    /// Ends a step. Two in a row with the same label that isn't empty are
    /// undone together.
    pub(crate) fn finish(&mut self, label: &str) {
        let before = mem::take(&mut self.open);
        let changed = before
            .iter()
            .any(|(path, old)| self.files.get(path).is_some_and(|file| file.now != *old));
        if !changed {
            return;
        }
        self.undone.clear();
        match self.done.last_mut() {
            Some(last) if !label.is_empty() && last.label == label => {
                for (path, old) in before {
                    last.before.entry(path).or_insert(old);
                }
            }
            _ => self.done.push(Step {
                label: label.to_owned(),
                before,
            }),
        }
        if self.done.len() > MOST_STEPS {
            self.done.remove(0);
        }
    }

    /// Throws away changes since the last finished step.
    pub(crate) fn abandon(&mut self) {
        for (path, old) in mem::take(&mut self.open) {
            if let Some(file) = self.files.get_mut(&path) {
                file.now = old;
            }
        }
    }

    pub(crate) fn can_undo(&self) -> bool {
        !self.done.is_empty()
    }

    pub(crate) fn can_redo(&self) -> bool {
        !self.undone.is_empty()
    }

    pub(crate) fn undo(&mut self) {
        if let Some(step) = self.done.pop() {
            let step = self.swap(step);
            self.undone.push(step);
        }
    }

    pub(crate) fn redo(&mut self) {
        if let Some(step) = self.undone.pop() {
            let step = self.swap(step);
            self.done.push(step);
        }
    }

    /// Puts back what a step holds, and keeps what was there instead.
    fn swap(&mut self, mut step: Step) -> Step {
        for (path, contents) in &mut step.before {
            if let Some(file) = self.files.get_mut(path) {
                mem::swap(contents, &mut file.now);
            }
        }
        step
    }

    /// Files that differ from what's on disk: path, disk, now.
    pub(crate) fn unsaved(&self) -> impl Iterator<Item = (&str, &Contents, &Contents)> {
        self.files
            .iter()
            .filter(|(_, file)| file.saved != file.now)
            .map(|(path, file)| (path.as_str(), &file.saved, &file.now))
    }

    /// Notes that a file is now on disk.
    pub(crate) fn saved(&mut self, path: &str) {
        if let Some(file) = self.files.get_mut(path) {
            file.saved.clone_from(&file.now);
        }
        // So that the next change is its own step.
        if let Some(last) = self.done.last_mut() {
            last.label.clear();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(edits: &Edits) -> Option<&str> {
        edits
            .current("a")
            .unwrap()
            .map(|b| std::str::from_utf8(b).unwrap())
    }

    fn change(edits: &mut Edits, to: &str, label: &str) {
        edits.put("a", Some(to.into()), || Some("disk".into()));
        edits.finish(label);
    }

    #[test]
    fn undo_and_redo() {
        let mut edits = Edits::default();
        change(&mut edits, "one", "");
        change(&mut edits, "two", "");
        edits.undo();
        assert_eq!(text(&edits), Some("one"));
        edits.undo();
        assert_eq!(text(&edits), Some("disk"));
        assert_eq!(edits.unsaved().count(), 0);
        assert!(!edits.can_undo());
        edits.redo();
        edits.redo();
        assert_eq!(text(&edits), Some("two"));
        edits.undo();
        change(&mut edits, "three", "");
        assert!(!edits.can_redo());
    }

    #[test]
    fn nudges_are_undone_together() {
        let mut edits = Edits::default();
        for to in ["one", "two", "three"] {
            change(&mut edits, to, "nudge a");
        }
        change(&mut edits, "four", "nudge b");
        edits.undo();
        assert_eq!(text(&edits), Some("three"));
        edits.undo();
        assert_eq!(text(&edits), Some("disk"));
    }

    #[test]
    fn failed_changes_leave_no_trace() {
        let mut edits = Edits::default();
        change(&mut edits, "one", "");
        edits.put("a", Some("half".into()), || None);
        edits.abandon();
        assert_eq!(text(&edits), Some("one"));
        edits.undo();
        assert_eq!(text(&edits), Some("disk"));
    }

    #[test]
    fn undoing_past_a_save_counts_as_a_change() {
        let mut edits = Edits::default();
        change(&mut edits, "one", "");
        edits.saved("a");
        assert_eq!(edits.unsaved().count(), 0);
        edits.undo();
        assert_eq!(edits.unsaved().count(), 1);
        assert_eq!(edits.first("a"), Some(Some(&b"disk"[..])));
    }
}
