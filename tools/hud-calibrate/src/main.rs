//! Checks the layout rules against the real game.
//!
//! `make` writes a HUD of coloured boxes. Run it in TF2, take screenshots,
//! and `check` compares where each box landed with where Provisions expected.

mod image;
mod kit;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::{env, fs};

use hud_assets::Vpk;
use hud_layout::merge::{Options, Platform};
use hud_layout::{game, PanelId, Rect, Scene, Screen};

use image::Image;
use kit::{Kit, Probe};

type Error = Box<dyn std::error::Error>;

const USAGE: &str = "Usage:
  hud-calibrate make <tf folder> <folder to create>
  hud-calibrate where <tf folder> <HUD folder> <width> <height>
  hud-calibrate check <tf folder> <screenshot.tga>...";

fn main() -> ExitCode {
    let args: Vec<PathBuf> = env::args_os().skip(1).map(PathBuf::from).collect();
    let result = match args.as_slice() {
        [command, tf, output] if command == Path::new("make") => make(tf, output).map(|()| true),
        [command, tf, shots @ ..] if command == Path::new("check") && !shots.is_empty() => {
            check(tf, shots)
        }
        [command, tf, hud, width, height] if command == Path::new("where") => {
            list(tf, hud, width, height).map(|()| true)
        }
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    match result {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn open(tf: &Path) -> Result<(Vpk, Kit), Error> {
    let vpk = Vpk::open(tf.join("tf2_misc_dir.vpk"))?;
    let kit = kit::build(&vpk)?;
    Ok((vpk, kit))
}

fn make(tf: &Path, output: &Path) -> Result<(), Error> {
    let (vpk, kit) = open(tf)?;
    let problems = overlaps(&vpk, &kit)?;
    if !problems.is_empty() {
        return Err(problems.join("\n").into());
    }
    for (path, bytes) in &kit.files {
        let path = output.join(path);
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder)?;
        }
        fs::write(path, bytes)?;
    }
    println!(
        "Wrote {} test boxes to {}",
        kit.probes.len(),
        output.display()
    );
    Ok(())
}

/// Finds boxes that would be hidden, or would hide each other.
fn overlaps(vpk: &Vpk, kit: &Kit) -> Result<Vec<String>, Error> {
    let mut problems = Vec::new();
    for (width, height) in kit::SCREENS {
        for (compact, menu) in [(false, false), (false, true), (true, false), (true, true)] {
            let scene = scene(vpk, kit, Screen { width, height }, compact, menu)?;
            let mut placed: Vec<(&str, PanelId, Rect)> = Vec::new();
            for probe in kit.probes.iter().filter(|p| p.menu == menu) {
                let at = locate(&scene, probe);
                let Some((id, rect)) = at.and_then(|id| Some((id, scene.visible_rect(id)?))) else {
                    problems.push(format!("{width}x{height}: {} can't be seen", probe.name));
                    continue;
                };
                for &(name, other, area) in &placed {
                    // Boxes are meant to sit on top of the one they're inside.
                    let nested = scene.panel(id).parent == Some(other)
                        || scene.panel(other).parent == Some(id)
                        || name == "Provisions_ammo_panel";
                    if !nested && rect.overlap(area).is_some() {
                        problems.push(format!(
                            "{width}x{height}: {} and {name} overlap",
                            probe.name
                        ));
                    }
                }
                placed.push((&probe.name, id, rect));
            }
        }
    }
    Ok(problems)
}

fn scene(vpk: &Vpk, kit: &Kit, screen: Screen, compact: bool, menu: bool) -> Result<Scene, Error> {
    let files = |path: &str| kit.files.get(path).cloned().or_else(|| vpk.read(path).ok());
    let options = Options {
        platform: Platform::current(),
        compact,
        ..Options::default()
    };
    Ok(if menu {
        game::main_menu(&files, screen, &options)?
    } else {
        game::main_hud(&files, screen, &options, game::USUAL_METER)?
    })
}

fn locate(scene: &Scene, probe: &Probe) -> Option<PanelId> {
    scene
        .panels()
        .find(|(_, panel)| panel.name == probe.name)
        .map(|(id, _)| id)
}

/// How far apart two rectangles' edges are, at worst.
fn distance(a: Rect, b: Rect) -> i32 {
    let edges = |r: Rect| [r.x, r.y, r.x + r.width, r.y + r.height];
    edges(a)
        .into_iter()
        .zip(edges(b))
        .map(|(a, b)| (a - b).abs())
        .max()
        .unwrap_or(0)
}

struct Outcome<'a> {
    probe: &'a Probe,
    expected: Option<Rect>,
    found: Option<(Rect, usize)>,
}

impl Outcome<'_> {
    fn off_by(&self) -> Option<i32> {
        Some(distance(self.expected?, self.found?.0))
    }
}

/// The menu's boxes are on black, so look everywhere. In game, the map can have
/// the same colours, so look around where the box should be.
fn search_area(screen: Screen, expected: Option<Rect>, menu: bool) -> Rect {
    const MARGIN: i32 = 40;
    match expected {
        Some(rect) if !menu => Rect {
            x: rect.x - MARGIN,
            y: rect.y - MARGIN,
            width: rect.width + 2 * MARGIN,
            height: rect.height + 2 * MARGIN,
        },
        _ => Rect {
            x: 0,
            y: 0,
            width: screen.width,
            height: screen.height,
        },
    }
}

fn check(tf: &Path, shots: &[PathBuf]) -> Result<bool, Error> {
    let (vpk, kit) = open(tf)?;
    let mut all_good = true;
    for shot in shots {
        let image = Image::from_tga(&fs::read(shot)?)?;
        let Screen { width, height } = image.screen;
        println!("{} ({width} x {height})", shot.display());

        // Work out which screen and mode this is from what fits best.
        let mut best: Option<(usize, bool, bool, Vec<Outcome>)> = None;
        for menu in [true, false] {
            for compact in [false, true] {
                let scene = scene(&vpk, &kit, image.screen, compact, menu)?;
                let outcomes: Vec<Outcome> = kit
                    .probes
                    .iter()
                    .filter(|probe| probe.menu == menu)
                    .map(|probe| {
                        let expected = locate(&scene, probe).and_then(|id| scene.visible_rect(id));
                        let area = search_area(image.screen, expected, menu);
                        Outcome {
                            probe,
                            expected,
                            found: image.find(probe.colour, area),
                        }
                    })
                    .collect();
                let exact = outcomes.iter().filter(|o| o.off_by() == Some(0)).count();
                if best.as_ref().is_none_or(|b| exact > b.0) {
                    best = Some((exact, menu, compact, outcomes));
                }
            }
        }
        let Some((exact, menu, compact, outcomes)) = best else {
            continue;
        };
        let close = outcomes
            .iter()
            .filter(|o| o.off_by().is_some_and(|d| d <= 1))
            .count();
        println!(
            "  {}, {} mode: of {} boxes, {exact} exact and {close} within 1 pixel",
            if menu { "main menu" } else { "in game" },
            if compact { "compact" } else { "normal" },
            outcomes.len()
        );
        all_good &= close == outcomes.len();
        for outcome in &outcomes {
            if outcome.off_by() == Some(0) {
                continue;
            }
            let name = outcome.probe.name.trim_start_matches("Provisions_");
            println!(
                "  {name:<20} expected {:<24} found {}",
                describe(outcome.expected),
                describe(outcome.found.map(|f| f.0)),
            );
        }
    }
    Ok(all_good)
}

/// Prints where everything in a HUD sits. Useful for finding mistakes.
fn list(tf: &Path, hud: &Path, width: &Path, height: &Path) -> Result<(), Error> {
    let vpk = Vpk::open(tf.join("tf2_misc_dir.vpk"))?;
    let number = |path: &Path| path.to_string_lossy().parse::<i32>();
    let screen = Screen {
        width: number(width)?,
        height: number(height)?,
    };
    let mut loose = BTreeMap::new();
    gather(hud, "", &mut loose)?;
    let files = |path: &str| match loose.get(path) {
        Some(path) => fs::read(path).ok(),
        None => vpk.read(path).ok(),
    };
    for compact in [false, true] {
        let options = Options {
            compact,
            ..Options::default()
        };
        for (title, scene) in [
            (
                "in game",
                game::main_hud(&files, screen, &options, game::USUAL_METER),
            ),
            ("main menu", game::main_menu(&files, screen, &options)),
        ] {
            let scene = scene?;
            println!("{title}{}", if compact { ", compact" } else { "" });
            for layout in scene.layouts() {
                for missing in &layout.missing {
                    println!("  missing {missing}");
                }
            }
            for (id, panel) in scene.panels() {
                let hidden = if panel.visible { "" } else { " hidden" };
                println!(
                    "  {:<40} {}{hidden}",
                    panel.name,
                    describe(Some(scene.screen_rect(id)))
                );
            }
        }
    }
    Ok(())
}

/// Finds every file in a folder, by its lower-case path inside it.
fn gather(folder: &Path, prefix: &str, into: &mut BTreeMap<String, PathBuf>) -> Result<(), Error> {
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
        let path = format!("{prefix}{name}");
        if entry.file_type()?.is_dir() {
            gather(&entry.path(), &format!("{path}/"), into)?;
        } else {
            into.insert(path, entry.path());
        }
    }
    Ok(())
}

fn describe(rect: Option<Rect>) -> String {
    rect.map_or("nothing".to_owned(), |r| {
        format!("{}, {} ({} x {})", r.x, r.y, r.width, r.height)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_are_unique() {
        let mut seen = std::collections::HashSet::new();
        for index in 0..60 {
            let colour = kit::colour(index);
            assert_ne!(colour, [0, 0, 0]);
            assert!(seen.insert(colour));
        }
    }
}
