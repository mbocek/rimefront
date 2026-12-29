# Controls

| Input | Action |
| --- | --- |
| LMB / drag | select unit / box-select units (Shift adds); the box counts the units inside, selected units get a white ring and selected structures white corner marks; a selected defensive structure outlines its weapon range on the ground |
| RMB on ground | move: every unit at its own speed, so a fast one gets there first; units sent together show one thick white dashed route from where they stand to the goal |
| Alt (Option on a Mac) + RMB | move in formation: the group keeps to its slowest unit so it arrives together, ground units and aircraft each at their own pace; works with Ctrl and Shift too |
| RMB on enemy | attack |
| Ctrl + RMB | attack-move: fight anything met on the way, then carry on; with Alt held the group keeps its slowest unit's pace until it meets the enemy |
| P (held) + RMB | patrol between the current position and the target; P can be rebound (*Patrol*) |
| Shift + RMB | queue the order behind the current ones (the route runs on through each queued goal) |
| RMB with a barracks or factory selected | set its rally point |
| RMB on crystals / refinery (harvester) | harvest / unload |
| RMB on a structure with engineers selected | capture it (enemy) / repair it fully (own, damaged) |
| Menu: tile LMB | build; a finished structure: click, then place it on the map |
| Menu: tile RMB | cancel and refund |
| Wall tile, then LMB drag on the map | lay a straight wall, $50 per segment (RMB / Esc ends) |
| T or REPAIR, then LMB on own structure | start or stop repairing it (stays on for more clicks; RMB / Esc ends it) |
| Y or SELL, then LMB on own structure | sell it for half its price (stays on for more clicks; RMB / Esc ends it) |
| WASD, arrows, screen edge | scroll the camera (Shift = faster) |
| Middle mouse button + drag | drag the map |
| Touchpad: two fingers / pinch / twist | drag the map / zoom / rotate (macOS, where *Touchpad drags the map* is on by default; off in the menu, two fingers zoom instead); two fingers drag only once they have scrolled sideways or pinched, so a wheel smoothed into gestures (Logi Options+, Mos) still zooms; with Ctrl or Cmd held, two fingers or a Magic Mouse zoom; a two-finger click or tap is the right click |
| Minimap: click / drag | jump to that spot |
| Minimap: right click | send the selected units there (with Ctrl, Alt, Shift as on the map), or set a rally point |
| Mouse wheel / Q, E / R | zoom / rotate / reset rotation; from high up every unit wears a sign in its side's colour: circle infantry, square vehicles, triangle artillery, arrowhead aircraft, cross healers and builders, diamond harvesters |
| Alt + mouse wheel, two fingers or middle-button drag | tilt the view between nearly level (35°) and nearly straight down (83°); the reset rotation key also resets the tilt |
| Space or Home | back to base |
| X / Esc | stop / deselect, cancel placement |
| double-click / Ctrl+click a unit | select every unit of that kind on screen |
| M | engineers lay a mine ($100 each) |
| G / H / F | stance of the selected units: aggressive / hold position / hold fire |
| right-click own Troop Carrier | selected infantry climbs in |
| U | selected Troop Carriers let their passengers out |
| B | promote the selected units and defences into the new age, see [eras.md](eras.md) |
| Z / C, then left-click the map | call a recon flight / an artillery barrage there (right-click or Esc cancels) |
| V, or a click on the red arrow at the edge | jump to the last attack on your base or a harvester |
| Ctrl+1-9 (Cmd+1-9) | save the selection as a group |
| 1-9 / twice quickly | select a group / move the camera to it |
| Shift+1-9 | add a group to the selection |
| F1 | show controls in-game |
| F2 | graphics quality Low / Medium / High (also `RIMEFRONT_QUALITY=low\|medium\|high`) |
| F3 | performance overlay: FPS, frame time, GPU time (on macOS how busy all programs together keep the GPU, see `src/main.rs`), CPU (game / system), memory (on macOS the most the game has held), entities |
| F5 / F9 | quick save / quick load |
| F10, Esc (when nothing is selected), MENU button | menu: game, graphics, gameplay, keys, audio, save/load (pauses the game) |

The letter and function keys above are defaults: the menu's *Keys* tab rebinds camera scrolling, rotation,
back to base, stop, repair, sell, quick save / load and F1-F3 (click an action, press the new key; a key
already in use swaps with it). Arrows, Home, Esc, F10, the digits and the modifiers stay fixed. The
controls overview, buttons and tutorial show the current keys.

## Controls guide

*Controls guide* at the top of the main menu, or in the menu's *Gameplay* tab (off by default), teaches these controls in any battle, one at a time in the top left
corner. It suggests only what can be done at that moment (mines need an engineer, boarding a carrier and
infantry) and puts first what cannot wait: a finished structure to place, an attack, damage to repair. A control
counts as learned once the player uses it, also before the guide gets to it; *skip* passes over one. The
tutorial and field tips go before it, and it turns itself off when everything is learned. Turning it on again
starts from the beginning. The lessons are in `ui::controls_guide`.
