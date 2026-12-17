//! Opens every layout file in a HUD, checks that saving gives back the same
//! bytes, then tries edits in memory and checks nothing else moved. Never
//! writes to disk.

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::{env, fs, io};

use hud_assets::Vpk;
use hud_kv::{Document, NodeId};

/// At most this many values are edited in each file, spread evenly.
const EDITS_PER_FILE: usize = 200;
const PROBE: &str = "provisions probe";

#[derive(Default)]
struct Report {
    files: usize,
    edits: usize,
    refused: usize,
    unusual: usize,
    failures: usize,
}

impl Report {
    fn check(&mut self, name: &str, bytes: &[u8]) {
        self.files += 1;
        let doc = Document::parse(bytes);
        if doc.to_bytes() != bytes {
            self.fail(name, "saving without edits changed the file");
            return;
        }
        if let Some(problem) = doc.problems().first() {
            self.unusual += 1;
            println!(
                "  note  {name}:{} {:?}{}",
                problem.line,
                problem.kind,
                match doc.problems().len() {
                    1 => String::new(),
                    n => format!(" and {} more", n - 1),
                }
            );
        }

        let values: Vec<NodeId> = doc.nodes().filter(|&id| doc.value(id).is_some()).collect();
        for &id in values
            .iter()
            .step_by(values.len().div_ceil(EDITS_PER_FILE).max(1))
        {
            self.change(name, &doc, id);
        }
        let blocks: Vec<NodeId> = doc.nodes().filter(|&id| doc.is_block(id)).collect();
        for &id in blocks
            .iter()
            .step_by(blocks.len().div_ceil(EDITS_PER_FILE).max(1))
        {
            self.add_and_remove(name, &doc, id);
        }
    }

    /// Changes one value, then compares every other entry, and the bytes on
    /// either side of the change.
    fn change(&mut self, name: &str, doc: &Document, id: NodeId) {
        let mut edited = doc.clone();
        if edited.set_value(id, PROBE).is_err() {
            self.refused += 1;
            return;
        }
        self.edits += 1;
        let same_elsewhere = doc.nodes().all(|n| {
            n == id
                || (doc.key(n) == edited.key(n)
                    && doc.value(n) == edited.value(n)
                    && doc.condition(n) == edited.condition(n))
        });
        let (before, after) = (doc.to_bytes(), edited.to_bytes());
        let old = doc.value(id).unwrap_or_default().len().max(2) + 2;
        let prefix = before
            .iter()
            .zip(&after)
            .take_while(|(a, b)| a == b)
            .count();
        let suffix = before
            .iter()
            .rev()
            .zip(after.iter().rev())
            .take_while(|(a, b)| a == b)
            .count();
        // UTF-16 takes two bytes a letter, hence the doubling.
        let touched = before.len().saturating_sub(prefix + suffix);
        if !same_elsewhere || touched > old * 2 || edited.value(id).as_deref() != Some(PROBE) {
            self.fail(
                name,
                &format!("changing line {} changed more", doc.line(id)),
            );
        }
    }

    /// Adds a setting to a block and takes it away again.
    fn add_and_remove(&mut self, name: &str, doc: &Document, id: NodeId) {
        let mut edited = doc.clone();
        let Ok(added) = edited.add_value(id, "provisions_probe", PROBE) else {
            self.refused += 1;
            return;
        };
        self.edits += 1;
        let placed = edited.parent(added) == Some(id)
            && edited.key(added) == "provisions_probe"
            && edited.value(added).as_deref() == Some(PROBE);
        let removed = edited.remove(added).is_ok();
        let same = doc.nodes().count() == edited.nodes().count()
            && doc
                .nodes()
                .all(|n| doc.key(n) == edited.key(n) && doc.value(n) == edited.value(n));
        if !placed || !removed || !same {
            self.fail(name, &format!("adding to line {} went wrong", doc.line(id)));
        }
    }

    fn fail(&mut self, name: &str, reason: &str) {
        self.failures += 1;
        println!("  FAIL  {name}: {reason}");
    }
}

fn layout_files(folder: &Path, found: &mut Vec<PathBuf>) -> io::Result<()> {
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let path = entry.path();
        if entry.file_type()?.is_dir() {
            layout_files(&path, found)?;
        } else if path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("res"))
        {
            found.push(path);
        }
    }
    Ok(())
}

fn check_path(path: &Path, report: &mut Report) -> Result<(), Box<dyn std::error::Error>> {
    if path.is_dir() {
        let mut files = Vec::new();
        layout_files(path, &mut files)?;
        files.sort();
        for file in files {
            let name = file
                .strip_prefix(path)
                .unwrap_or(&file)
                .display()
                .to_string();
            report.check(&name, &fs::read(&file)?);
        }
    } else if path.extension().is_some_and(|e| e == "vpk") {
        let vpk = Vpk::open(path)?;
        for name in vpk.paths().filter(|p| p.ends_with(".res")) {
            report.check(name, &vpk.read(name)?);
        }
    } else {
        report.check(&path.display().to_string(), &fs::read(path)?);
    }
    Ok(())
}

fn main() -> ExitCode {
    let paths: Vec<PathBuf> = env::args_os().skip(1).map(PathBuf::from).collect();
    if paths.is_empty() {
        eprintln!("Usage: hud-check <HUD folder, .res file or _dir.vpk>...");
        return ExitCode::from(2);
    }
    let mut ok = true;
    for path in paths {
        println!("{}", path.display());
        let mut report = Report::default();
        if let Err(error) = check_path(&path, &mut report) {
            println!("  FAIL  {error}");
            ok = false;
        }
        println!(
            "  {} files, {} edits tried, {} refused, {} files with something unusual, {} failures",
            report.files, report.edits, report.refused, report.unusual, report.failures
        );
        ok &= report.failures == 0 && report.files > 0;
    }
    if ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
