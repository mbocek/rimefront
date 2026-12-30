# Settings, saves and updates

## Settings and saves

Settings (graphics: preset, shadows, AO, bloom, SMAA, vegetation, wind, scene resolution, VSync, frame rate limit, fullscreen;
gameplay: language, side colour, game speed, controls guide, edge scrolling, touchpad dragging, scroll speed, damage numbers (of selected units, always or off), health bars, overlay; key
bindings, stored by key name and only where they differ from the defaults; won missions and field tips
already read, and controls the guide has taught) are saved
automatically to `~/.config/rimefront/settings.json` (Windows: `%APPDATA%\rimefront`). Saved games live in
the `saves/` directory next to it: a quick save plus 3 slots. In the main menu *Continue* loads the newest of them and *Load game* lists them all,
saying why when one cannot be loaded. A crash is written with its backtrace to
`crash.log` beside them, as well as to the terminal, so a game started from the desktop leaves it too.
A game that shows no new frame for 10 seconds writes `freeze-<time>.txt` there (the newest five are kept): the
version, the level and how far the match was, whether the game went on later and, on macOS, where in the code
every thread stood. The reports stay on the computer; attach them when reporting the problem.

The game was called Iron Tide before ([rename.md](rename.md)) and kept its data in `iron_tide`. The first time
Rimefront starts and finds no `rimefront` directory but an `iron_tide` one, it moves that over, settings, saves,
replays, levels and worlds alike (`bring_over_data_from_before_the_rename`); where the two lie on different
volumes it copies them instead and leaves the old directory in place.

The frame rate limit (30 / 60 / 120 fps or unlimited, default 60) keeps the game from spending CPU on frames
a display cannot show. While the window is in the background the game keeps playing, but at no more than
30 frames per second, and so do the main menu and a paused battle. Measured in the main menu on the development Mac: unlimited 79 % of one core, 60 fps 67 %,
30 fps 37 %.

*Scene resolution* is how many of the screen's pixels the battlefield is drawn with, across and down: 50, 70 or
100 %, or *Automatic*, which takes 70 % on a dense (Retina) display and 100 % elsewhere. The game camera draws
into a picture of that size, and a second camera stretches it over the screen and draws the interface on top at
full resolution (`view::scene_resolution`). In the main menu the battlefield is not drawn at all. The GPU is what
heats a laptop here: a 1600 x 900 window on a Retina display has 3200 x 1800 pixels. Measured on an Apple M5 Pro
at 60 fps, High preset, a modern firefight of 102 units in 3200 x 1800: GPU time per frame 15.1 ms at 100 %,
10.3 ms at 70 %. High shadows use three cascades instead of four since then, which saves about 0.7 ms more on a
zoomed-out view (11.4 → 10.7 ms, two runs each). Bevy only takes powers of two for the shadow map's size.

What the CPU goes on, measured at a fixed 30 fps in a match: the scenery used to be 45 000 entities (a glTF
scene per grass tuft); merging each scenery model into one mesh brought that to 11 000 but did not change the
CPU, as Bevy skips static entities cheaply. The Low quality preset saves about 13 %. Running the game's
schedules on one thread saves about 13 % per frame, because most systems are chained and the multi-threaded
executor mostly paid for waking worker threads. The rest is Bevy's fixed cost per frame.

Profiling a match with `cargo build --release --features bevy/trace_chrome` (per-system spans in a Chrome
trace; capture runs render into a picture instead of the window so the numbers match real play) showed the game's own
systems under 1 ms per second each, and the time in rendering. Every crystal is some fifteen meshes, so the
crystal fields were thousands of shadow casters: their floating shards and glowing cores no longer cast
shadows. Shadow queueing fell by about 70 % and the render thread by about 10 %. Since then a crystal is
merged into one mesh per material (from some 22 entities to 8), and the wind in the vegetation and the
hovering crystal shards are computed per vertex on the GPU (`assets/shaders/motion.wesl`) instead of moving
transforms on the CPU every frame; a match went from about 11 000 entities to 8 300. The same shader gives
each tree, bush and rock a slightly different shade from where it stands, so forests need no extra models,
and pulses the crystals' glow: changing a material asset every frame (as the glow did) makes Bevy rewrite
the draw data of every mesh using it. The shader's material is bindless like the standard one, otherwise
meshes with different materials cannot share a batch. Measured on the development Mac (30 s capture runs,
High preset, same map): the whole process went from 26.9 to 24.1 s of CPU time, about 10 % less. Interface systems now write text, colours and sizes only when they change, because any write
makes Bevy measure text and lay out the whole interface again; that took about 7 % off the main thread.

## Side colour

*Side colour* picks the colour of the player's units and structures, and of their marks on the minimap, from
twelve far enough apart (`SIDE_PALETTE`), or leaves the side its own: in the settings, or on the network page,
where it is a row of swatches beside a tank turning in the colour chosen. The tank stands far above any map
and a camera of its own draws it into a picture for the page, only while the page is open
(`ui::main_menu::color_picker`). Models carry a key colour the game
paints the side's onto ([development.md](development.md)), so any side can take any colour. In a battle on
this machine the player's side takes it; in a network battle every player tells the others theirs
(`Message::Paint`), and the host keeps them for a guest who joins once the battle is under way; in
a world the player asks for it on entering, and the world gives it unless another side's colour is too much
like it, then the colour of the palette furthest from the others. Computer sides of a world get palette
colours the same way, and every player is sent each side's colour once, and again when it changes.

## Updates

At start-up the game asks GitHub for the latest release of this repository (one request to
`api.github.com`, sent as `rimefront/<version>` with nothing about the player). When a newer version has a
package for this computer, the main menu shows a banner, and one click updates the game
(`self_update`): it downloads the package that matches how this copy is installed (the disk image for
`Rimefront.app`, the archive for a folder holding the executable beside `assets`), checks it against the
release's `SHA256SUMS.txt`, unpacks it next to the installation and moves the new files in, the old ones
aside, then starts the new version and quits. If a move fails the old files go back. The next start removes
the staging folder (`.update` inside a folder installation, `.rimefront-update` beside the app) with the old
copy in it. A copy that cannot write where it is installed, or a development build with no assets beside
its executable, keeps the old behaviour: the package is saved into the Downloads folder and opened (a disk
image is mounted on macOS, the zip or archive is shown in its folder on Windows and Linux). Release builds are signed and notarized once the certificates are configured in CI (see [docs/signing.md](signing.md)); until then they are unsigned. The check
can be switched off with *Check for updates* in the menu's *Gameplay* tab, and capture runs never check.
