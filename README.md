# Provisions HUD Editor

A visual, drag-and-drop editor for Team Fortress 2 HUDs. Easy on the surface,
with everything a HUD maker needs underneath.

It's early, but it works: open a HUD, drag things around, save, and try it in
TF2. New HUDs start from the default one.

## What's here

| Folder | What it does |
| --- | --- |
| `app` | The app: a [Tauri](https://tauri.app) window with a React interface. |
| `crates/hud-core` | Finds TF2, opens a HUD, describes what's on each screen, and changes it safely. |
| `crates/hud-kv` | Reads and writes `.res` files. Edits change only the bytes they need to. |
| `crates/hud-assets` | Reads TF2's archives and images from the player's copy of the game. Never writes there. |
| `crates/hud-layout` | Works out where everything sits on screen, at any size and in compact mode. |
| `crates/hud-mcp` | Lets AI apps look at a HUD and change it. |
| `tools/hud-check` | Opens every layout file in a HUD and checks that saving is safe. |
| `tools/hud-calibrate` | Compares our sums with the real game, to the pixel. |

## Installers

| System | File |
| --- | --- |
| Windows | `.exe` or `.msi` |
| macOS | `.dmg`, for both Intel and Apple chips |
| Linux | `.AppImage`, `.deb` or `.rpm` |

They aren't signed yet. Windows may say that it doesn't know the app: choose
**More info**, then **Run anyway**. On a Mac, allow it under **System Settings >
Privacy & Security** after trying to open it once.

## Trying it from the source

You need [Rust](https://rustup.rs) 1.88 or newer, [Node](https://nodejs.org) 22
or newer, and [what Tauri needs](https://tauri.app/start/prerequisites/) on your
system.

```sh
cd app
npm install
npm run app
```

`npm run bundle` makes an installer. GitHub builds them too: every push to `main`
tests the code and makes installers for Windows, macOS and Linux, under
**Actions**. Pushing a tag like `v0.1.0` puts them in a draft release. The parts without a window build and test on
their own:

```sh
cargo test
cargo run --release -p hud-check -- "path/to/a/HUD"
```

`hud-check` makes its edits in memory and never writes to disk. A `note` means
the file itself is unusual, such as a missing brace. A `FAIL` means a bug in
Provisions.

## Checking against the real game

TF2's rules for placing things aren't written down anywhere complete, so
`hud-calibrate` measures them. It makes a HUD of coloured boxes, one for each
rule, and compares screenshots with what Provisions expected.

1. Make the test HUD and copy it into `tf/custom`. The `!` makes it load before
   your own HUD, which stays untouched.

   ```sh
   cargo run --release -p hud-calibrate -- make "path/to/tf" "target/!provisions_calibration"
   ```
2. Start TF2 and type `map itemtest` in the console. Join a team as Soldier.
3. Open the console and type `exec shot1`. The window changes size and shows
   coloured boxes on black. Press F5 to take a screenshot, Escape to go back to
   the game, and F5 again. Do the same with `exec shot2` and `exec shot3`.
4. Compare them:

   ```sh
   cargo run --release -p hud-calibrate -- check "path/to/tf" path/to/tf/screenshots/*.tga
   ```
5. Delete the test HUD from `tf/custom`, and set your screen size back in TF2's
   video options.

The menu's `shape` box can look wrong just after the window changes size: the
game picks its wide or narrow layout using the old size. Boxes under an open
console are reported as missing.

`hud-calibrate where` lists where everything in any HUD ends up.

## Using it

- **Drag** something to move it. It snaps to the screen and to other things; hold
  Alt to stop that. The arrow keys nudge, and Shift makes them jump.
- **Click again** to pick one part of a group.
- **Drag the handles** at the corners and sides, or use Smaller and Bigger, to
  resize. Shift keeps the shape, and Alt resizes from the middle. Groups keep
  their shape, so what's inside stays lined up.
- **Drag the round handle** above to turn something. Your own images turn to any
  angle; the game's own images turn in quarter turns, as TF2 allows. Shift
  turns in steps of 15°.
- **Type exact numbers** for an element's place and size, and for its letters in
  pixels. Arrow keys in a box go up and down, and Shift goes ten times as far.
- **Colour** opens a picker for letters, backgrounds and image tints, with RGB,
  opacity and hex values.
- **Sticks to** decides which side something stays near on other screen shapes.
- Under **Advanced** are the raw values from the files, which you can type over.
- **Compact** switches to TF2's minimal HUD, which has its own places. It starts
  on the layout your TF2 shows, and says so if you switch to the other one.
- **More screens** has 32 more screens in groups: match screens such as the
  scoreboard, sudden death and the match summary, in-game menus such as the
  build, disguise and taunt menus and votes, joining a server, items and the
  store, Find a Game, and other menus. The main menu has its bar along the top, with your party.
- Things the game fills in while it's played show as samples you can't move:
  kills in the kill feed, chat lines, control points, and items in the
  backpack, loadout and store slots. Change the first item slot and the rest
  follow, as they do in the game.
- Under each screen shape, a warning says if something goes off screen, or runs
  into something else, on that shape but not on the others.
- The list on the left sorts what's on screen into kinds, with what's inside
  each one a click away.
- **Change the match** shows the HUD as another class or team, with other numbers,
  or on another kind of map: control points, Capture the Flag, Payload, Payload
  Race, King of the Hill, a tournament, Mann vs. Machine, Arena, PASS Time,
  Halloween, Robot Destruction or Player Destruction. It can also show what
  you're holding, for its meter (the cloak, the Buff Banner, the Thermal
  Thruster, a Demoman's shield and others), who you're aiming at, and a Spy's
  disguise.
- The screen-shape previews along the bottom show the real screen, small.
- **Settings**, at the top left, has the AI app connection, which TF2 folder to
  use, what's behind the HUD and what the scroll wheel does.
- **Right-click** anything for a menu: use your own image, change the text or
  font, bring it to the front, take it out, and more.
- **Image**, **Text** and **Shape** add something new. With nothing chosen, it stands on
  its own. With part of a group chosen, it joins that group and moves with it.
  Rectangles are drawn by TF2 itself; circles, triangles, diamonds and stars are
  images you can tint.
- **Effects** adds a shadow, glow or outline. A shadow or glow is a copy behind
  that follows the original around. Your own images get their glow and outline
  drawn in; text uses TF2's own font effects, so its outline is always black and
  a pixel wide.
- The main menu shows your rank badge as a 3D model, read from your TF2 files.
- **Use your own** replaces an image, including the 3D backdrops of the team and
  class select screens. Images keep their shape, and can be dropped on the
  window. Letters can use any font on your computer, which is copied into the HUD.
- **Images can move**: GIF, APNG and WebP become animated TF2 materials, with up
  to 300 frames and at most 512 pixels a side.
- **Scroll** to zoom in on the pointer, or use Ctrl with + and -. Ctrl 0 shows the
  whole screen again. Drag with the middle button, or hold Space, to look around.
- **Files** opens the HUD's files beside the preview, which follows as you type.
- **Try it in TF2** saves, then makes this the HUD that TF2 uses. Others are moved
  to `tf/custom_off`, and you can switch back from the start screen.

## Using it with AI apps

Provisions is also an [MCP](https://modelcontextprotocol.io) server, so apps like
Claude can look at a HUD and change it. Open **Settings** at the top left, then
**AI apps**, for the exact command. For Claude Code it looks like this:

```sh
claude mcp add provisions -- /path/to/provisions --mcp
```

With the window's permission, the AI app works on the HUD that's open there, and
you see and can undo each change. The window only listens on your own computer,
to programs that can read a secret in its private folder. When it's closed or
hasn't allowed that, the AI app works on the files by itself, with the same
backups.

It can list and open your HUDs, see a screen as an image, move and change things,
save, and make TF2 use a HUD. It can't open folders outside TF2, but it can read
any image that it's given the path of.

## How editing stays safe

The file's own bytes are the source of truth. Reading a file only records where
each name and value sits, and an edit swaps just those bytes, then reads the
result again. If that would make the file worse, the edit is refused and
nothing changes.

- The first save copies the whole HUD to the backups folder before touching it.
  The app can show you where that is.
- A file that the HUD leaves to TF2 is copied into the HUD first. TF2's own files
  are never written to.
- A file that others build on with `#base` is left alone. The new value goes in
  the file that uses it.
- If another program changed a file since you opened the HUD, saving asks first.

## Milestones

- [x] **0. Files:** read and write `.res` files
- [x] **1. Layout:** work out where everything sits on screen
- [x] **2. Viewer:** open a HUD and look around
- [x] **3. Editing:** the first release
- [x] **4. Assets:** your own images and fonts, a text editor, and more screens
- [x] **5. Coverage:** the remaining screens, game modes and situations

## Licence

Provisions is free software under the [GNU General Public License, version 3](LICENSE).
You can use, change and share it, and anything you share that's made from it has
to be free in the same way. HUDs you make with Provisions are yours.

The Grandstander font in `app/src/assets` has its own licence, the SIL Open Font
License, which is beside it. The room behind the HUD, `room.webp`, is a
screenshot of Team Fortress 2. What it shows belongs to Valve, so the GPL doesn't
cover it.

---

A fan project. Not made or endorsed by Valve. No game files are included,
apart from what that screenshot shows.
