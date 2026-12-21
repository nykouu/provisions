//! The app's window, and what it can ask the computer to do.
//!
//! The window never gets to name a file to write. It asks for a change to the
//! open HUD or for it to be saved, and `hud-core` decides what that touches.

// Stops an extra console window on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};
use std::{fs, io};

use hud_core::assets::{self, Installed as Typefaces, InstalledFont};
use hud_core::clipboard::{self, Clipboard};
use hud_core::edit::{Change, Status};
use hud_core::save::{self, Backups, SaveError};
use hud_core::view::{self, Request, View};
use hud_core::{steam, Clip, Font, Game, Hud, Owner, Picture};
use hud_mcp::link::{self, Listening};
use hud_mcp::Server;
use serde::{Deserialize, Serialize};
use tauri::ipc::Response;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_opener::OpenerExt;

/// The HUDs that are open, one in each tab. The one in the tab being looked
/// at is the one everything works on.
#[derive(Default)]
struct Open(Mutex<Huds>);

#[derive(Default)]
struct Huds {
    /// The HUD in the tab being looked at.
    current: Option<Hud>,
    /// That tab.
    tab: Option<u32>,
    /// The HUDs in the other tabs.
    parked: HashMap<u32, Hud>,
    /// The number for the next tab.
    next: u32,
}

impl Huds {
    /// Puts a newly opened HUD in a tab of its own, and looks at that tab.
    fn add(&mut self, hud: Hud) -> u32 {
        self.park();
        let tab = self.next;
        self.next += 1;
        (self.current, self.tab) = (Some(hud), Some(tab));
        tab
    }

    /// Moves the HUD being looked at out of the way.
    fn park(&mut self) {
        if let (Some(hud), Some(tab)) = (self.current.take(), self.tab.take()) {
            self.parked.insert(tab, hud);
        }
    }
}

impl Open {
    fn lock(&self) -> MutexGuard<'_, Huds> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn edit<T>(&self, work: impl FnOnce(&mut Hud) -> Result<T, String>) -> Result<T, String> {
        work(self.lock().current.as_mut().ok_or("No HUD is open.")?)
    }

    fn with<T>(&self, work: impl FnOnce(&Hud) -> Option<T>) -> Result<T, String> {
        let huds = self.lock();
        let hud = huds.current.as_ref().ok_or("No HUD is open.")?;
        work(hud).ok_or_else(|| "That file isn't there any more.".to_owned())
    }
}

/// What was copied last, from whichever HUD.
#[derive(Default)]
struct Copied(Mutex<Clipboard>);

#[derive(Serialize)]
struct Found {
    /// TF2's folder, if it's there.
    game: Option<PathBuf>,
    /// HUDs in its `custom` folder.
    huds: Vec<Installed>,
    /// HUDs that were turned off to make room for another.
    off: Vec<Installed>,
}

#[derive(Serialize)]
struct Installed {
    name: String,
    folder: PathBuf,
}

/// Looks for TF2 in a folder the player chose, or else in Steam.
#[tauri::command(async)]
fn find(chosen: Option<PathBuf>, app: AppHandle) -> Result<Found, String> {
    let game = match chosen {
        Some(folder) => {
            let game = Game::open(&folder).map_err(|e| e.to_string())?;
            let game = game.folder().to_path_buf();
            // For AI apps, which can work without this window.
            let keep = |settings: &mut Settings| settings.game = Some(game.clone());
            let _ = Settings::change(&data_folder(&app)?, keep);
            Some(game)
        }
        None => steam::find_game(),
    };
    let list = |find: fn(&Path) -> Vec<PathBuf>| {
        let folders = game.as_deref().map(find).unwrap_or_default();
        folders.into_iter().map(Installed::new).collect()
    };
    Ok(Found {
        huds: list(steam::installed_huds),
        off: list(save::turned_off),
        game,
    })
}

impl Installed {
    fn new(folder: PathBuf) -> Self {
        let name = folder.file_name().unwrap_or_default();
        Self {
            name: name.to_string_lossy().into_owned(),
            folder,
        }
    }
}

#[derive(Clone, Serialize)]
struct Opened {
    /// The tab it's open in.
    tab: u32,
    name: String,
    /// `None` for the default HUD.
    folder: Option<PathBuf>,
    fonts: Vec<Font>,
    /// Whether the player's TF2 shows the compact layout.
    plays_compact: bool,
}

/// Opens a HUD, or the default one if there's no folder.
#[tauri::command(async)]
fn open(game: PathBuf, folder: Option<PathBuf>, state: State<Open>) -> Result<Opened, String> {
    let game = Game::open(&game).map_err(|e| e.to_string())?;
    let hud = match folder {
        Some(folder) => Hud::open(game, &folder).map_err(|e| e.to_string())?,
        None => Hud::default_for(game),
    };
    let mut huds = state.lock();
    let tab = huds.next;
    let opened = Opened::new(&hud, tab);
    huds.add(hud);
    Ok(opened)
}

/// Looks at another tab's HUD.
#[tauri::command(async)]
fn focus(tab: u32, state: State<Open>) -> Result<(), String> {
    let mut huds = state.lock();
    if huds.tab == Some(tab) {
        return Ok(());
    }
    let hud = huds
        .parked
        .remove(&tab)
        .ok_or("That HUD isn't open any more.")?;
    huds.park();
    (huds.current, huds.tab) = (Some(hud), Some(tab));
    Ok(())
}

/// Copies things from the HUD being looked at. Says how many.
#[tauri::command(async)]
fn copy(
    request: Request,
    ids: Vec<String>,
    state: State<Open>,
    copied: State<Copied>,
) -> Result<usize, String> {
    let board = state.edit(|hud| clipboard::copy(hud, request, &ids))?;
    let count = board.items.len();
    if count > 0 {
        *copied.0.lock().unwrap_or_else(PoisonError::into_inner) = board;
    }
    Ok(count)
}

/// What pasting made.
#[derive(Serialize)]
struct Pasted {
    status: Status,
    made: Vec<String>,
}

/// Puts what was copied last into the HUD being looked at.
#[tauri::command(async)]
fn paste(
    request: Request,
    label: String,
    state: State<Open>,
    copied: State<Copied>,
) -> Result<Pasted, String> {
    let board = copied
        .0
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    if board.is_empty() {
        return Err("Nothing has been copied yet.".to_owned());
    }
    state.edit(|hud| {
        let (status, made) =
            clipboard::paste(hud, request, &board, &label).map_err(|e| e.to_string())?;
        Ok(Pasted { status, made })
    })
}

impl Opened {
    fn new(hud: &Hud, tab: u32) -> Self {
        Self {
            tab,
            name: hud.name().to_owned(),
            folder: hud.folder().map(Path::to_path_buf),
            fonts: hud.fonts().to_vec(),
            plays_compact: hud.game().uses_compact(),
        }
    }
}

/// Makes a change. Changes in a row with the same label are undone together.
#[tauri::command(async)]
fn change(
    request: Request,
    mut change: Change,
    label: String,
    file: Option<PathBuf>,
    state: State<Open>,
    typefaces: State<Computer>,
) -> Result<Status, String> {
    match &mut change {
        Change::Picture { name, picture, .. } => {
            if let Some(file) = file {
                (*name, *picture) = read_picture(&file).map(|(name, clip)| (name, Some(clip)))?;
            }
        }
        Change::Add {
            name,
            picture,
            area,
            ..
        } => {
            if let Some(file) = file {
                let (title, clip) = read_picture(&file)?;
                *area = within(*area, &clip.frames[0]);
                (*name, *picture) = (title, Some(clip));
            }
        }
        Change::Font { family, file, .. } => {
            let known = state.with(|hud| Some(hud.fonts().iter().any(|f| f.name == *family)))?;
            if !known {
                let found = typefaces.get().file(family);
                *file = Some(found.ok_or("That font isn't on this computer any more.")?);
            }
        }
        _ => {}
    }
    state.edit(|hud| {
        hud.change(request, &change, &label)
            .map_err(|e| e.to_string())
    })
}

fn read_picture(file: &Path) -> Result<(String, Clip), String> {
    let bytes = fs::read(file).map_err(|e| format!("That file can't be read: {e}"))?;
    let clip = assets::read_picture(&bytes).map_err(|e| e.to_string())?;
    let title = file.file_name().unwrap_or_default();
    Ok((title.to_string_lossy().into_owned(), clip))
}

/// The largest area in the middle of another that has a picture's shape.
fn within([x, y, width, height]: [f64; 4], picture: &Picture) -> [f64; 4] {
    let shape = picture.width as f64 / picture.height as f64;
    let (wide, tall) = (width.min(height * shape), height.min(width / shape));
    [
        x + (width - wide) / 2.0,
        y + (height - tall) / 2.0,
        wide,
        tall,
    ]
}

/// The fonts on this computer, which take a moment to find.
#[derive(Default)]
struct Computer(OnceLock<Typefaces>);

impl Computer {
    fn get(&self) -> &Typefaces {
        self.0.get_or_init(Typefaces::find)
    }
}

#[tauri::command(async)]
fn typefaces(typefaces: State<Computer>) -> Vec<InstalledFont> {
    typefaces.get().list().to_vec()
}

/// The open HUD's fonts, which an edit can change.
#[tauri::command(async)]
fn fonts(state: State<Open>) -> Result<Vec<Font>, String> {
    state.with(|hud| Some(hud.fonts().to_vec()))
}

/// Forgets the open HUD, along with any changes that weren't saved.
#[tauri::command(async)]
fn close(tab: u32, state: State<Open>) {
    let mut huds = state.lock();
    if huds.tab == Some(tab) {
        (huds.current, huds.tab) = (None, None);
    } else {
        huds.parked.remove(&tab);
    }
}

/// The text files that the open HUD has, or could have.
#[tauri::command(async)]
fn text_files(state: State<Open>) -> Result<Vec<(String, Owner)>, String> {
    state.with(|hud| Some(hud.text_files()))
}

/// The animations that change something on a screen.
#[tauri::command(async)]
fn animations(request: Request, state: State<Open>) -> Result<Vec<String>, String> {
    state.edit(|hud| view::animations(hud, request).map_err(|e| e.to_string()))
}

/// What an animation does to a screen over time.
#[tauri::command(async)]
fn animate(
    request: Request,
    event: String,
    state: State<Open>,
) -> Result<Vec<view::Motion>, String> {
    state.edit(|hud| view::animate(hud, request, &event).map_err(|e| e.to_string()))
}

/// Whether the HUD being looked at can undo, redo, or has unsaved changes.
#[tauri::command(async)]
fn status(state: State<Open>) -> Result<Status, String> {
    state.edit(|hud| Ok(hud.status()))
}

#[tauri::command(async)]
fn undo(state: State<Open>) -> Result<Status, String> {
    state.edit(|hud| Ok(hud.undo()))
}

#[tauri::command(async)]
fn redo(state: State<Open>) -> Result<Status, String> {
    state.edit(|hud| Ok(hud.redo()))
}

/// What happened when saving. The window asks about the first three.
#[derive(Serialize)]
#[serde(tag = "result", rename_all = "kebab-case")]
enum Saving {
    Saved {
        hud: Opened,
        status: Status,
        backup: Option<PathBuf>,
        /// Whether TF2 only reads one of these files when it starts.
        restart: bool,
    },
    NeedsName,
    ChangedOutside {
        files: Vec<String>,
    },
}

/// Saves the open HUD. A new one needs a name. `when` labels the backup.
#[tauri::command(async)]
fn save(
    name: Option<String>,
    when: String,
    anyway: bool,
    app: AppHandle,
    state: State<Open>,
) -> Result<Saving, String> {
    let backups = backups(&app)?;
    let tab = state.lock().tab.unwrap_or_default();
    state.edit(|hud| {
        let mut restart = false;
        if let Some(name) = name {
            hud.create(&name).map_err(|e| e.to_string())?;
            restart = true;
        }
        match hud.save(&backups, &when, anyway) {
            Ok(saved) => {
                // Fonts and the menu are only read when the game starts.
                restart |= saved.files.iter().any(|file| {
                    ["scheme", "menu", ".ttf", ".otf", ".vtf"]
                        .iter()
                        .any(|k| file.contains(k))
                });
                Ok(Saving::Saved {
                    hud: Opened::new(hud, tab),
                    status: hud.status(),
                    backup: saved.backup,
                    restart,
                })
            }
            Err(SaveError::NeedsName) => Ok(Saving::NeedsName),
            Err(SaveError::ChangedOutside(files)) => Ok(Saving::ChangedOutside { files }),
            Err(error) => Err(error.to_string()),
        }
    })
}

/// What has to happen before TF2 can show the open HUD.
#[derive(Serialize)]
struct Plan {
    /// Whether it still has to be copied into the game.
    copy: bool,
    /// Other HUDs to turn off first. TF2 expects only one.
    rivals: Vec<String>,
}

#[tauri::command(async)]
fn plan(state: State<Open>) -> Result<Plan, String> {
    state.edit(|hud| {
        let folder = hud.folder().ok_or("Save your HUD first.")?;
        let rivals = save::rivals(hud.game(), folder);
        Ok(Plan {
            copy: !hud.is_installed(),
            rivals: rivals.into_iter().map(|f| Installed::new(f).name).collect(),
        })
    })
}

/// Puts the open HUD in the game and turns off the others. Says whether that
/// changed anything that TF2 only notices when it starts.
#[tauri::command(async)]
fn put_in_game(when: String, app: AppHandle, state: State<Open>) -> Result<bool, String> {
    let backups = backups(&app)?;
    state.edit(|hud| {
        let used = save::use_in_game(hud, &backups, &when);
        let (copied, off) = used.map_err(|e| e.to_string())?;
        Ok(copied || !off.is_empty())
    })
}

/// Asks Steam to start TF2.
#[tauri::command(async)]
fn start_game(app: AppHandle) -> Result<(), String> {
    app.opener()
        .open_url("steam://rungameid/440", None::<&str>)
        .map_err(|e| e.to_string())
}

/// Shows where backups are kept.
#[tauri::command(async)]
fn show_backups(app: AppHandle) -> Result<(), String> {
    let folder = backup_folder(&app)?;
    std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    app.opener()
        .open_path(folder.to_string_lossy(), None::<&str>)
        .map_err(|e| e.to_string())
}

/// Away from the game, which would try to load them.
fn backup_folder(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(data_folder(app)?.join("backups"))
}

fn data_folder(app: &AppHandle) -> Result<PathBuf, String> {
    app.path().app_data_dir().map_err(|e| e.to_string())
}

/// What's remembered between runs, apart from what the window keeps itself.
#[derive(Default, Deserialize, Serialize)]
#[serde(default)]
struct Settings {
    /// The folder that TF2 is in, if the player chose one.
    game: Option<PathBuf>,
    /// Whether AI apps can work in this window.
    ai: bool,
}

impl Settings {
    fn load(data: &Path) -> Self {
        let bytes = fs::read(data.join("settings.json")).unwrap_or_default();
        serde_json::from_slice(&bytes).unwrap_or_default()
    }

    fn change(data: &Path, change: impl FnOnce(&mut Self)) -> io::Result<()> {
        let mut settings = Self::load(data);
        change(&mut settings);
        fs::create_dir_all(data)?;
        fs::write(
            data.join("settings.json"),
            serde_json::to_vec_pretty(&settings)?,
        )
    }
}

/// Where AI apps connect, while that's allowed.
#[derive(Default)]
struct Ai(Mutex<Option<Listening>>);

#[derive(Serialize)]
struct AiStatus {
    on: bool,
    /// The program an AI app has to start, and what to tell it.
    program: String,
    arguments: [&'static str; 1],
}

/// What AI apps did to the open HUD.
#[derive(Clone, Serialize)]
struct ChangedByAi {
    hud: Opened,
    status: Status,
    /// Whether it's another HUD than before.
    another: bool,
}

/// Says whether AI apps can work in this window, after changing that if asked.
#[tauri::command(async)]
fn ai(on: Option<bool>, app: AppHandle, state: State<Ai>) -> Result<AiStatus, String> {
    let mut listening = state.0.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(on) = on {
        // Stops first, so that turning it on again gives it a new secret.
        *listening = None;
        if on {
            *listening = Some(listen(&app)?);
        }
        let _ = Settings::change(&data_folder(&app)?, |settings| settings.ai = on);
    }
    // An AppImage runs from a place that's gone afterwards.
    let program = std::env::var_os("APPIMAGE").map(PathBuf::from);
    let program = program.or_else(|| std::env::current_exe().ok());
    Ok(AiStatus {
        on: listening.is_some(),
        program: program.unwrap_or_default().to_string_lossy().into_owned(),
        arguments: [MCP],
    })
}

/// Lets AI apps work on the HUD that's open in the window.
fn listen(app: &AppHandle) -> Result<Listening, String> {
    let data = data_folder(app)?;
    let app = app.clone();
    let answer = move |message: &str| {
        let data = data_folder(&app).ok()?;
        let server = Server {
            windowed: true,
            ..server(&data)
        };
        let state = app.state::<Open>();
        let mut huds = state.lock();
        let (answer, effect) = server.handle(message, &mut huds.current);
        if effect.opened {
            // What was open stays open in its tab, and the new one gets its
            // own.
            if let (Some(old), Some(tab)) = (effect.replaced, huds.tab) {
                huds.parked.insert(tab, old);
            }
            huds.tab = Some(huds.next);
            huds.next += 1;
        }
        if effect.opened || effect.changed {
            let tab = huds.tab.unwrap_or_default();
            if let Some(hud) = huds.current.as_ref() {
                let news = ChangedByAi {
                    hud: Opened::new(hud, tab),
                    status: hud.status(),
                    another: effect.opened,
                };
                // The window catches up the next time if this gets lost.
                let _ = app.emit("changed-by-ai", news);
            }
        }
        answer
    };
    link::listen(&data, answer).map_err(|e| format!("AI apps can't connect: {e}"))
}

fn server(data: &Path) -> Server {
    Server {
        game: Settings::load(data).game,
        backups: Backups::new(data.join("backups")),
        now: link::utc_now,
        windowed: false,
    }
}

/// Tells the program to talk to an AI app instead of opening a window.
const MCP: &str = "--mcp";
const IDENTIFIER: &str = "io.github.nykouu.provisions";

fn talk_to_ai_app() -> io::Result<()> {
    let data = dirs::data_dir().ok_or_else(|| io::Error::other("there's no folder for data"))?;
    let data = data.join(IDENTIFIER);
    link::serve(
        &data,
        &server(&data),
        io::stdin().lock(),
        io::stdout().lock(),
    )
}

fn backups(app: &AppHandle) -> Result<Backups, String> {
    backup_folder(app).map(Backups::new)
}

/// Describes one screen of the open HUD.
#[tauri::command(async)]
fn describe(request: Request, state: State<Open>) -> Result<View, String> {
    let huds = state.lock();
    let hud = huds.current.as_ref().ok_or("No HUD is open.")?;
    view::describe(hud, request).map_err(|e| e.to_string())
}

/// One of the open HUD's fonts.
#[tauri::command(async)]
fn font(name: String, state: State<Open>) -> Result<Response, String> {
    state.with(|hud| hud.font(&name)).map(Response::new)
}

/// One of the pictures in the open HUD, as a PNG, multiplied by a colour. If it
/// moves, so does the PNG.
#[tauri::command(async)]
fn picture(name: String, tint: Option<[u8; 4]>, state: State<Open>) -> Result<Response, String> {
    let mut clip = state.with(|hud| hud.clip(&name))?;
    if let Some(tint) = tint {
        for (channel, tint) in clip
            .frames
            .iter_mut()
            .flat_map(|frame| frame.pixels.iter_mut())
            .flat_map(|pixel| pixel.iter_mut().zip(tint))
        {
            *channel = (u16::from(*channel) * u16::from(tint) / 255) as u8;
        }
    }
    encode(&clip).map(Response::new).map_err(|e| e.to_string())
}

fn encode(clip: &Clip) -> Result<Vec<u8>, png::EncodingError> {
    let picture = &clip.frames[0];
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, picture.width as u32, picture.height as u32);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_compression(png::Compression::Fast);
    if clip.frames.len() > 1 {
        encoder.set_animated(clip.frames.len() as u32, 0)?;
        let length = (1000.0 / clip.rate).round().clamp(1.0, 65_535.0);
        encoder.set_frame_delay(length as u16, 1000)?;
    }
    let mut writer = encoder.write_header()?;
    for frame in &clip.frames {
        writer.write_image_data(frame.pixels.as_flattened())?;
    }
    writer.finish()?;
    Ok(bytes)
}

/// The fonts TF2 uses for its own menus, for the app's buttons and headings.
#[tauri::command(async)]
fn menu_font(game: PathBuf, secondary: bool) -> Result<Response, String> {
    let game = Game::open(&game).map_err(|e| e.to_string())?;
    let file = if secondary {
        "resource/tf2secondary.ttf"
    } else {
        "resource/tf2build.ttf"
    };
    let bytes = game.read(file).ok_or("TF2 doesn't have this font.")?;
    Ok(Response::new(bytes))
}

/// The text of one of the open HUD's files.
#[tauri::command(async)]
fn file_text(file: String, state: State<Open>) -> Result<String, String> {
    state.with(|hud| hud.text(&file))
}

/// Shows one of the HUD's own files in the file manager.
#[tauri::command(async)]
fn show_file(file: String, app: AppHandle, state: State<Open>) -> Result<(), String> {
    let path = state.with(|hud| hud.locate(&file).map(|path| path.into_owned()))?;
    app.opener()
        .reveal_item_in_dir(path)
        .map_err(|e| e.to_string())
}

fn main() {
    if std::env::args().nth(1).as_deref() == Some(MCP) {
        if let Err(error) = talk_to_ai_app() {
            eprintln!("provisions: {error}");
        }
        return;
    }
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .manage(Open::default())
        .manage(Copied::default())
        .manage(Computer::default())
        .manage(Ai::default())
        .setup(|app| {
            let handle = app.handle();
            if data_folder(handle).is_ok_and(|data| Settings::load(&data).ai) {
                let state = app.state::<Ai>();
                *state.0.lock().unwrap_or_else(PoisonError::into_inner) = listen(handle).ok();
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            find,
            open,
            focus,
            status,
            animations,
            animate,
            copy,
            paste,
            describe,
            font,
            picture,
            menu_font,
            file_text,
            show_file,
            change,
            typefaces,
            fonts,
            close,
            text_files,
            ai,
            undo,
            redo,
            save,
            plan,
            put_in_game,
            start_game,
            show_backups
        ])
        .run(tauri::generate_context!())
        .expect("the app's window couldn't be made");
}
