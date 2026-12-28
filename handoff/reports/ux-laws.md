# UX laws audit (ux-laws)

Driven in the bench with real mouse events against the current build (b5796f2; the patch still applies at 4308112; Dot look, 360 x 648, 12 modules on, default board unless stated). Distances are straight lines in px between click centres, starting at the bottom right corner (the tray). Scripts: `review/ux-laws/{b,c,d,f}.cjs`. Glass styling and open/close timing were left out as asked.

`ux-laws.patch` (4 files, small) holds working fixes for findings 2, 4 and 7 and half of 1. It builds, type-checks and was re-driven with the same scripts. "HEAD fixed" items found earlier (holding + or a dial opened edit mode; silent failures on Keep awake and others) were retested and are gone.

## Everyday paths, counted

| Task | Clicks | Path (target size, distance) | Verdict |
|---|---|---|---|
| Mute | 1 | number in the dial (57x57, 473) | good |
| One app's volume | 2 | Sound tab (64x32, 619) > slider (76x20, 422) | few clicks, small slider: 76 px for 100 steps |
| Switch output | 2 | Output tile (160x76, 350) > device (290x30, 146) | good |
| Join a new network | 2 + password + Enter | Connect tab (64x32, 584) > row | good, until the panel closes (finding 5) |
| Start Focus | 1 | tile (160x76), 204 px of scrolling first | easy to start, cannot be ended (finding 1) |
| Keep awake 30 min | 2 | chevron (22x22, 369) > "Timer: 30 min" (210x26, 135) | ok; tray menu: right-click > Keep awake > For 30 minutes |
| Find "Start with Windows" | 3 | gear > System > switch (40x20; whole row works) | good |
| Switch a module on | 3 + Back | gear > Modules > switch, 303 px of scrolling | ok |
| Add a tile | 6 | pencil > Add tiles > module > tile > Add > Done | the tray closes after each one (finding 8) |
| Add three toggles | 14 | the last four steps again for each | poor |
| Resize a tile | 5 | pencil > corner (24x24) > next > Apply > Done | ok |
| Remove a tile | 2 (+ Done) | pencil > minus (24x24) | no undo (finding 3) |
| Add a page with a tile | 9 | pencil > Pages > + > page 2 > Add tiles > module > tile > Add > Done | + does not go to the new page (finding 7) |
| First run | 3 | Next > Done, plus one switch per module | finding 6 |
| Tab or view change | 1 | 16 to 32 ms median to the second frame, 37 ms worst (7 each, headless) | excellent |

## Findings

### 1. A Focus cycle started from the default board cannot be ended in the panel (high)
- **Evidence:** the default tile is 2x1. One click starts 25 min; the running tile has one button, which only pauses or resumes. The Focus page shows 25/5, 50/10, Start, Lengths, Options and no sign of a running cycle; pressing a length there starts again from round 1 with no warning. Pausing does not switch Do not disturb back (`focus.rs`, `FocusAction::Pause` only stops the clock), so "Paused" keeps notifications silenced until you switch Do not disturb off yourself. The only ways to end the cycle are the tray menu, or resizing the tile to 2x2. `ux-laws-focus-no-end.png`. (The flows review saw the same gap.)
- **Laws:** user control and freedom, Zeigarnik, visibility of status.
- **Fix:** (a) `src/modules/focus/Tiles.tsx:70` pass `onOpen={open}` so the 2x1 tile has the usual chevron (in the patch). (b) `src/modules/focus/Panel.tsx`: read `focusState`; while a phase runs, replace the Start card with the time, "In focus, round 2 of 4", and Pause / Next / End, calling `focusControl` as the 2x2 does. (c) Consider giving Do not disturb back while paused.
- **Effort:** a is S, b is S to M. **Owner:** (c) is a behaviour decision.

### 2. Switching a module off throws away its tiles, and "All modules" wipes the board in one click (high)
- **Evidence:** a two-page custom board; one click on All modules (40x20 switch, the first control in Settings > Modules) saves `pages: [[],[]]`, no question asked. Clicking it back gives the default tiles on page 1 and an empty page 2. One module off and on: a 2x2 Focus tile comes back 2x1, and Displays > Project does not come back at all. Reset asks twice for the same loss. `ux-laws-modules-wipe.png`.
- **Laws:** error prevention, Postel, peak-end (undoing a careful setup is the worst moment available).
- **Fix:** `withModules` in `src/shell/HomeBoard.tsx:75`: keep the tiles in the file. `pagesToShow` already leaves out tiles of modules that are off. In the patch (one line): the same test then gives both pages and sizes back. Limit: editing the board while the module is off still drops them.
- **Effort:** S. **Owner:** no.

### 3. Removing a tile has no undo, and the next tile slides under the pointer (medium)
- **Evidence:** two clicks on the same spot (22, 102) 450 ms apart removed Wi-Fi and then Bluetooth: with Auto-arrange the neighbour glides in and its own minus lands under the pointer. Every edit is saved at once and Done is the only exit. Getting a tile back is 4 clicks and loses its place, size and readings. `ux-laws-edit-gaps.png`.
- **Fix:** keep the pages as they were on entering edit mode and the previous step in `App.tsx`; after a removal show one line at the bottom, "Wi-Fi removed  Undo", using the same slot as `.error` (a neutral tone). One step is enough; it can cover Reset and removing a page too.
- **Effort:** S to M. **Owner:** wording and look of the line.

### 4. Scrolling Home changes the volume by accident (medium)
- **Evidence:** the board is 748 px tall in a 552 px view, and the dial fills 160 x 160 of the top right. Scroll down, then up again with the mouse at x = 264: the board stops part way (scrollTop 12) as the dial arrives under the pointer and the remaining notches move the volume 62 > 70. Started over the dial, a scroll never moves the board.
- **Laws:** Postel, selective attention, error prevention.
- **Fix:** `useWheel` in `src/shell/Dial.tsx:42`: ignore a wheel that began by scrolling the board (nothing for 250 ms after its last scroll). In the patch: the same test scrolls to 0 with no volume change, and a fresh scroll over the dial still changes it. Scrolling a dial on purpose, an owner choice, is untouched.
- **Effort:** S. **Owner:** no.

### 5. A half-typed Wi-Fi password is lost when the panel closes (medium)
- **Evidence:** typed a password for Neighbour, fired `panel-shown` as a reopen does: Home shows, and on Connect the form is gone. The panel hides on losing focus, so opening a password manager or a chat to copy the password always does this. No way to show what is typed either.
- **Laws:** Tesler, flow, recognition over recall.
- **Fix:** in `src/modules/wifi/Panel.tsx` keep `joining` and the text in a module variable for about 2 minutes (memory only, cleared on success or Cancel); in `App.tsx`'s `panelShown` handler, return to Connect when one is pending. Add a show-password button to the field.
- **Effort:** S to M. **Owner:** yes, "every open starts on Home" gets one exception.

### 6. First run ends on an almost empty panel (medium)
- **Evidence:** with Rust's real defaults (Volume mixer only), Next > Done gives one 160 px tile in an otherwise blank panel. Step 2 is 12 undecided switches over about two screens, each with an "Idle:" line, and nothing recommended. Its Done button scrolls away (y = -466 at the end of the list) although the code comment says it sits up top for that reason. There is no Back and no "1 of 2". `ux-laws-setup.png`.
- **Laws:** choice overload, Hick, goal gradient, peak-end, paradox of the active user.
- **Fix:** switch on a starter set for a fresh install (`src-tauri/src/settings.rs:145`), for example Volume mixer, Audio devices, Wi-Fi, Bluetooth, Quick toggles, Keep awake, Now playing: the board packs into full rows and nobody has to choose. In `Setup.tsx` make the header sticky, title it "2 of 2", and add Back.
- **Effort:** S. **Owner:** yes, which modules are on by default (leanness against first impression; off modules cost nothing, on ones idle).

### 7. A new page is blank, and adding one leaves you on the old one (low)
- **Evidence:** in edit mode page 2 is plain black with no words (`ux-laws-edit-gaps.png`, right); outside edit mode the same page says "This page is empty." with Add tiles. The + in Pages adds the page but keeps the current one, so it takes another click to get there.
- **Fix:** `src/App.tsx:346`: drop `&& !editing` (in the patch, looks right). `src/shell/PagesOverview.tsx`: + calls `onChange([...pages, []], pages.length)` and closes.
- **Effort:** S. **Owner:** no.

### 8. A tile you add lands out of sight, and the tray closes each time (low)
- **Evidence:** Battery was placed at y = 852 in a 648 px panel; the view did not move, so nothing seems to have happened (`ux-laws-edit-gaps.png`, left). Three toggles took 14 clicks.
- **Fix:** after `setBoard(add(...))` in `App.tsx`, `scrollIntoView({ block: "nearest" })` on the new `[data-id]`. A second quiet button beside Add ("Add another") can keep the tray open on the module's list.
- **Effort:** S. **Owner:** the second button.

### 9. Slow switches show nothing while Windows works (medium)
- **Evidence:** 0.85 s after clicking Bluetooth the tile's pixels are identical to before; tiles change only when Rust's event arrives. In Rust `wifi_set_on` and the hotspot wait for Windows before publishing. How long that takes on a real PC is unverified, but it is the kind of call that passes 400 ms, and a second click just sends the same request again, so it looks ignored. The Wi-Fi and Bluetooth pages already do this right for connecting ("Connecting...").
- **Law:** Doherty threshold.
- **Fix:** in `Tile.tsx`, when `onToggle` returns a promise, set `aria-busy` until it settles and ignore clicks meanwhile; CSS dims the icon to 60 % after 150 ms, so quick ones never flash. No animation needed.
- **Effort:** S to M. **Owner:** the look of "busy".

### 10. Quit sits 8 px from Settings, on every tab, with one click and no question (medium)
- **Evidence:** 32x32 buttons at x = 272 and 312. One click with Focus running calls `quit` at once; Keep awake, Focus, the shortcuts and the edge handle all stop. The power glyph also reads as "power" in an app that has a Power module and a Lock tile. Quit is already in the tray's right-click menu, where Windows users look.
- **Laws:** Fitts, error prevention, Jakob, Occam.
- **Fix:** take it out of the header and put "Quit Traywise" at the end of Settings > System. If it must stay, ask twice like Reset does, at least while Focus or Keep awake runs.
- **Effort:** S. **Owner:** yes, and `docs/design-system.md` (Panel layout) lists it.

### 11. An open network joins on one click, dropping the current one (low)
- **Evidence:** one click on the Cafe Guest row calls `wifi_connect` straight away while Home 5G is connected. The row is full width, 8 px from its neighbours, and nothing says it is a button. Windows opens the row and shows Connect.
- **Fix:** for `!n.secure && !n.saved` in `pick()` (`src/modules/wifi/Panel.tsx`), open the row in place with "Open network: others can see what you send" and Join. Saved networks can stay one click.
- **Effort:** S. **Owner:** no.

### 12. Small things
- **Too small to hit easily** (WCAG 2.2's minimum is 24): page dots 16x12, system Details 74x12, app output 83x14, tile chevron 22x22, sliders 20 high (media position 12), 1x1 dial steps 18 wide. Padding with a negative margin enlarges the target without changing the look; start with the page dots.
- **Keep awake 2x1 is cut off in Dot** (accurate fonts): "Off · ta..." instead of "Off · tap to keep awake" (`keep-awake/Panel.tsx`). Use "Off".
- **"Timer: 30 min"** is a button that reads as a label. "Start 30 min" says what it does.
- **1x1 Wi-Fi** says "Wi-Fi", and its tooltip is "Wi-Fi: Wi-Fi". The tooltip has room for the network's name; Bluetooth beside it says "On".
- **An update card cannot be put off.** It sits above everything on every tab and in edit mode until installed; with What's new the board starts at y = 260 instead of 100. Add a × that hides it until the next version, or show it on Home only.

## Law by law

| Law | Result | Evidence |
|---|---|---|
| Fitts | partly | Tiles, tabs (64x32) and rows are large and near the tray. Quit beside Settings; page dots, chevrons and Details are under 24 px |
| Hick | partly | Tabs hold 5 choices, settings 5 sections. First run asks 12 undecided questions |
| Jakob | partly | Tiles and flyout behave like Quick Settings. Quit in a header and joining on one click do not |
| Miller | pass | Never more than 5 tabs, 5 settings sections, 5 networks before "Show more" |
| Doherty (400 ms) | partly | Views change in 16 to 32 ms. Slow radio switches give no sign of work (9) |
| Tesler | partly | Rust absorbs a lot (per-app output, docked mode). Restoring tiles and passwords is pushed to the user (2, 5) |
| Postel | partly | Accepts mouse, wheel, keys and touch. The wheel is read as volume when it meant scroll (4) |
| Pareto | pass | Mute, output, Focus and toggles are 1 or 2 clicks from Home |
| Parkinson | pass | Focus and Keep awake start with a sensible length already set |
| Occam | partly | Little is spare; Quit appears twice and the "Idle:" line is noise during setup |
| Zeigarnik | partly | 2x2 Focus shows round 2 of 4 and Pause / Next / End. The default 2x1 leaves a cycle nobody can finish (1) |
| Goal gradient | partly | Update shows real download progress. Setup has no "1 of 2" |
| Peak-end | partly | Opening is quick; setup ends on one tile (6) |
| Von Restorff | pass | One accent: Done, Join and on-tiles stand out. Orange errors differ from the red accent |
| Serial position | pass | Home first in tabs, most used tiles top left. In Sound, Audio devices comes before the mixer, so the last app sits at the fold |
| Aesthetic-usability | pass | Consistent cards and rhythm in Dot |
| Choice overload | partly | Tile gallery shows one option at a time, good. Modules step (6) |
| Cognitive load | partly | Closed settings sections say what they hold. Three 1x1 tiles read only "On" and rely on the icon |
| Mental models | partly | Off means "stop", but it also deletes tiles (2). Paused keeps Do not disturb on (1) |
| Paradox of the active user | partly | Live look preview in setup is ideal; Done without reading gives an empty app |
| Flow | partly | Losing focus closes the panel, right for a flyout, but it discards the password (5) |
| Selective attention | partly | A new tile appears off screen (8); an error line at the bottom is seen |
| N1 Visibility of status | partly | Tray icon badges and tooltips are excellent; Focus page and slow switches are silent |
| N2 Real-world match | partly | Plain words throughout; "Timer: 30 min" hides its verb |
| N3 Control and freedom | fail | No undo anywhere, no End for Focus |
| N4 Consistency | partly | A tile click toggles or opens by type; the chevron marks it, but Focus and Do not disturb 2x1 have none |
| N5 Error prevention | fail | Reset and Remove page ask twice; All modules, Quit and open networks do not |
| N6 Recognition over recall | partly | Every icon has a tooltip; tabs are icon-only |
| N7 Efficiency | pass | Shortcuts, middle-click mute, long-press to edit, arrow keys, PageUp/PageDown |
| N8 Minimalist design | pass | Nothing decorative competes with the readings |
| N9 Recover from errors | partly | "Wi-Fi: couldn't change the setting: Access is denied." names the thing and the cause, for 8 s; no next step |
| N10 Help | pass | One-line descriptions where needed; What's new links to the notes |

## Good, keep it
- Mute is 1 click and output 2, on big targets; view changes are far below 400 ms.
- Reset and Remove page ask in place on the same button, with no dialog. Copy this wherever a question is needed.
- Tray icon badges, tooltip and menu (Keep awake lengths, Focus End); the gallery showing the live tile at each size.
