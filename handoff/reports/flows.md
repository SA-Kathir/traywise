# flows: structure and copy

Checked at b5796f2 by driving the current build in the bench (Dot unless said) and reading the source. Not run on Windows: anything about the installer, tray icon or Windows' own messages is from the code. "OWNER" = a look or behaviour change to agree first.

## Part 1. Structure and flows

### 1. HIGH. Tapping a tile opens its tab at the top, often with the module off screen
`src/App.tsx:354` only sets the category. With every module on, measured top of each card in the 648 px panel: **Power 1116**, **Now playing 678**, **Displays 622**, Bluetooth 407, Volume mixer 380. Tapping Battery on Home shows Keep awake and System monitor, with nothing about batteries in view.
Screenshot: flows-tile-lands-off-screen.png (now, then fixed). For Power the page is too short to put it at the very top, but all of it is in view.
**Fix (built and tested):** flows-scroll-to-module.patch. The tapped module's id is kept, and its card is scrolled into view once `settled()` says the cards above have their data. Measured after: Power 468 to the end of the page, Displays 92, Volume mixer 142, Now playing 440, all in view. Add `scroll-margin-top: 8px` to the cards: without it the first card shifts by 8 px. Effort S.

### 2. HIGH. A Focus cycle can't be ended from the default tile or the Focus page
The default tile is 2×1. At 1×1 and 2×1 the whole tile is one button that only starts, pauses or resumes (`src/modules/focus/Tiles.tsx:69`, no `onOpen`, so no link to the page either). The Focus page (`src/modules/focus/Panel.tsx`) never reads the running state: it shows no time, Pause, Next or End. Pressing 50/10 there while a cycle runs restarts it at once (seen: `focus_start {50,10}`). End exists only on the 2×2 and 4×2 tiles and in the tray's right-click menu. Do not disturb follows the cycle, so someone who doesn't find End has notifications held for the rest of it.
Screenshot: flows-focus-dead-end.png.
**Fix:** (a) pass `onOpen={open}` at Tiles.tsx:69 (and :49, :53 for Do not disturb), so the small tiles get the same chevron as the others at 2×1; (b) at the top of the page, while `state.phase` is set, replace the Start row with the time, the phase word and Pause / Next / End, reusing `focusControl`; (c) while running, label the lengths row "Start again with". Effort S for (a), S to M for (b).

### 3. HIGH. First run: nothing appears, then Next, Done gives an almost empty panel
- `src-tauri/src/shell/panel.rs` creates the panel hidden and nothing in `lib.rs` opens it when `onboarded` is false. After installing, the only sign is a tray icon, which Windows 11 normally puts in the overflow (that part unverified here). README › Install doesn't say where to look either.
- Fresh settings have one module on (`settings.rs`, `enabled_modules: [VolumeMixer]`). Next, Done leads to a Home with one Volume tile and two tabs (flows-first-run.png). The step reads "1 of 12 on" with no advice.
- The Modules step has no Back, though step 1 is where the look is chosen.
**Fix:** open the panel once from `setup` when not onboarded (S, `panel::open`). OWNER: start setup with a sensible set on (Volume mixer, Audio devices, Wi-Fi, Bluetooth, Quick toggles, Now playing, Clock). Modules are meant to be opt-in, so the lean version is to keep defaults as they are and add one line under the title: "Switch on what you want. Off costs nothing." Add Back to step 2 (S).

### 4. HIGH. Switching a module on can appear to do nothing
`withModules` (`src/shell/HomeBoard.tsx`) adds only tiles listed in `defaultBoard` (`src/modules/index.ts`), which has none for Displays or Power. Test: customised board, switch on Displays and Power: the saved board still holds only the mixer. Brightness and Battery are among the first things people look for. Quick toggles is worse: it adds Dark mode only, has no page and no tab, so Lock, Desktop icons, Airplane mode and Mobile hotspot exist only inside Edit home › Add tiles › Quick toggles.
**Fix:** give each module a "first tiles" list for switching on, separate from the new-user board: Displays → Brightness 2×1, Power → Battery 2×1 (S). Quick toggles → a small page of plain switch rows in Tools, or add Airplane mode too (M). OWNER for the default board itself.

### 5. MEDIUM. Add tiles › Turn on more modules leaves edit mode running underneath
`src/App.tsx:393` changes the view but leaves `editing` and `adding` set. Seen: Back goes to Settings (never visited), Back again lands in Edit home with the tray open. With Esc the first **two** presses do nothing visible, the third goes Home.
**Fix:** in the same patch: `openModules={() => (setAdding(false), setEditing(false), setView("modules"))}`; tested, Back, Back lands on a normal Home and Esc works first time. Better still, make Back go where you came from (Home) for this route and for "Choose modules" on the welcome screen, which also goes back to Settings (`App.tsx:239`). Effort S.

### 6. MEDIUM. Reset throws away every page, and says "Reset board?"
`App.tsx:311` saves `pages: null`. With two pages, both are gone; there is no undo. The label names one board, and at that width it wraps and squeezes "Auto-arrange" and "Pages 1/2" onto two lines (flows-edit.png, last panel).
**Fix:** "Reset board?" → "Reset all?", which is true and fits its button on one line. "Auto-arrange" still wraps to two beside it (measured), so let the confirm button cover that label while it asks. Keep the old pages in state until Done and offer "Undo" in that spot. S for the label, M for undo.

### 7. MEDIUM. Two Modules pages, and one Settings section that is 1,354 px long
The same list is a page (`view === "modules"`, from Add tiles and the welcome screen) and a section folded inside Settings (`Settings.tsx`, `inline`). In Settings it is 1354 px in a 596 px window, "12 of 12 on" appears twice in a row, and Appearance and the rest are pushed two screens down (flows-settings.png).
**Fix:** make the Settings row a link to the page, which already exists; delete the `inline` branch. Less code, one place. Effort S. OWNER (it was inlined on purpose at some point).

### 8. MEDIUM. Settings: things named or filed oddly
- **"System"** is both a tab (displays, power, keep awake) and a Settings section (version, startup, updates). Rename the section **"About and updates"**; "Start with Windows" moves to Opening.
- **Opening and Shortcuts split one topic.** The shortcut that opens the panel is under Shortcuts, the screen edge under Opening. Put "Open Traywise" (the shortcut) first in Opening, then Start with Windows, then the edge. That leaves only the microphone shortcut, which can stay in Shortcuts.
- **Updates take two rows** and the version shows twice: "Version 0.4.1" in the summary and again in the "Traywise" row. Merge: row "Version 0.4.1" with Check now; row "Check once a day" with the switch.
- Module options on the module's own page (Clock style, Focus lengths, Quiet on disconnect, Pause on low battery) are in the right place. Keep.
Effort S to M. OWNER.

### 9. MEDIUM. Features nobody will be told about
Only reachable by gesture, hover, hold or scroll:

| Feature | How | Another way in? | Suggestion |
|---|---|---|---|
| Mute all mics from the tray | Middle-click the icon (`tray.rs`, new) | menu line, but nothing mentions the click: not UI, README or CHANGELOG | Add to the tooltip when the module is on ("Middle-click to mute") and to README |
| Remove and resize a tile | Hover it in edit mode; at rest no tile shows a badge (flows-edit.png, first panel) | Delete key | Show both badges on every tile in edit mode. OWNER |
| Change what the wide monitor tile reads | Hover, then the pills under each half | none | Show the pills all the time in edit mode |
| Move a tile to another page | "Move to" bar, only while dragging | none, so not possible by keyboard | Add "Move to page…" to the Change tray |
| Reorder pages | Drag in Pages | arrow keys (said only to screen readers) | Fine, the hint says it |
| 1×1 Volume and Brightness: level | Scroll, or hover for − + | none on the tile | The gallery note says so. Fine |
| 1×1 Volume: open the mixer | not possible (click mutes) | Sound tab | Fine, but the tooltip should say what a click does |
| Sliders tile (2×2, both): open the page | not possible, no title | tab | Give it a title like the dial |
| Mute an app on the Sliders tile | Click its icon; app names only on hover | Sound tab | Add a tooltip "Mute Spotify" (`Dial.tsx` has only an aria-label) |
| Refresh rate, Power mode 1×1: next value | Tap cycles, without saying to what | page | Tooltip "120 Hz. Click for 165 Hz" |
| Local IP | Details › click to show › click to copy | none | Fine, but show the copy step |
| Edit mode | Hold a tile | pencil | Fine |
| Turn pages | swipe, Shift + wheel, Ctrl+arrows, PageUp/Down | dots | Fine |
| Quiet on disconnect: what it does | "i" tooltip | none | Use a visible line, as Pause on low battery does |

### 10. LOW
- **What's new stays after you read it.** "See what's new" opens the browser and the card is still there next time (seen: 1 card after the click). Save `lastSeenVersion` in the same click (`UpdateNotice.tsx`). S.
- **Quit sits beside Settings on every tab**, one tap, no question, and it ends a running Focus cycle or Keep awake timer. The tray menu has Quit too. OWNER: move it to the last row of Settings.
- **Airplane mode and Mobile hotspot** are in Tools (Quick toggles) while Wi-Fi and Bluetooth are in Connect. Finding 4's page could sit in Connect for those two. OWNER.
- **Battery is on the System tab twice**, "76%, 4 h 10 min left" in System monitor and "4h 10m" in Power. Hide the first when Power is on.
- **Bluetooth:** headphones have a Connect button, a mouse has none and nothing says why. Add for those rows: "Connects by itself".
- **README:** the tray menu line leaves out Focus, and "Other tabs" leaves out Tools. The CHANGELOG has no 0.4.1 section yet.

## Part 2. Words

Measured limit in Dot: a 2×1 tile's second line holds **11 characters**; a 1×1 line holds **7**. Every replacement marked (fits) was drawn in the tile and measured. Screenshot: flows-dot-cut-text.png.

### Cut off in Dot
| Where | Before | On screen | After |
|---|---|---|---|
| src/modules/keep-awake/Panel.tsx:46 (default board) | Off · tap to keep awake | Off · ta... | Off |
| src/modules/keep-awake/Panel.tsx:183 | While plugged in / Paused on battery | Paused o... | Plugged in / On battery (fits); 1×1 On / Paused |
| src/modules/keep-awake/Panel.tsx:184 | While docked / No external screen | No exter... | Docked / Undocked (fits); 1×1 Docked / Waiting |
| src/modules/bluetooth/Panel.tsx:38 | Nothing connected | Nothing ... | No devices (fits) |
| src/modules/wifi/Panel.tsx:35 | Not connected | Not conn... | No network (fits) |
| src/modules/wifi/Panel.tsx:31, bluetooth/Panel.tsx:29, focus/Tiles.tsx:49 | Not available | Not avai... | Unavailable (fits); 1×1 N/A |
| src/modules/now-playing/Panel.tsx:44 | Nothing playing | Nothing ... | Not playing (fits) |
| src/modules/displays/Panel.tsx:70, :161 | Can't change | Can't ch... | No control (fits); refresh: Fixed rate (fits) |
| src/modules/quick-toggles/Tiles.tsx:70 | Lock this PC | Lock thi... | This PC (fits) |

### Raw or broken errors (flows-raw-errors.png)
Errors were fed in by the bench, so the exact Windows and plugin wording is unverified; that they are passed through untouched is from the code.

| Where | Before | After |
|---|---|---|
| src-tauri/src/modules/wifi.rs:223, :236 with wifi/Panel.tsx:78 | Cafe Guest: Cafe Guest is out of range | Rust returns "out of range" |
| src-tauri/src/updater.rs (`update_install`, `e.to_string()`) shown by UpdateNotice.tsx | error sending request for url (https://github.com/...), running out of the card | Couldn't download the update. Check your connection and try again. |
| src-tauri/src/shell/panel.rs:188, shown under the last Settings card, away from the shortcut | couldn't use Ctrl+Alt+K to open Traywise: (plugin's error) | In the Shortcuts section, the line already used there (Settings.tsx:259): Ctrl+Alt+K is already used by another app: pick other keys. |
| src-tauri/src/modules/quick_toggles.rs:252 | Dark mode: couldn't change the setting: Access is denied. (0x80070005) | Dark mode: Windows didn't allow the change |
| src-tauri/src/modules/quick_toggles.rs:210 | Hotspot: Windows couldn't start the hotspot (Status code name) | Mobile hotspot: Windows couldn't start it. Try Windows' own settings. |
| src-tauri/src/radios.rs:58, :107 | Wi-Fi: Windows refused (DeniedByUser) | Wi-Fi: Windows didn't allow the change |
| src-tauri/src/modules/wifi.rs:238 | couldn't connect (status name) | couldn't connect. Try More Wi-Fi settings below. |
| src-tauri/src/settings.rs:362 | couldn't save settings: (system error) | Couldn't save your settings. Your last change was undone. |

One rule covers these: log the detail with `eprintln!`, show a sentence. Note `wifi/Panel.tsx:79` compares the text `"wrong password"` to reopen the password box: change both together, or send a code. An overflow guard is needed as well: `overflow-wrap: anywhere` on `.error`.

### One thing, two names
| Thing | Names now | Use |
|---|---|---|
| Main volume | "Volume" (tile), "Volume mixer" (gallery), "Master" (mixer/Panel.tsx:105, :148), "main volume" (gallery notes) | Volume on the tile and first row; "Main volume" in the notes |
| Hotspot | "Hotspot" (quick-toggles/Tiles.tsx:53), "Mobile hotspot" (index.ts:15) | Mobile hotspot, as Windows says (label wraps to 2 lines like Airplane mode) |
| Memory | "Memory" and, on the wide tile and its pills, "RAM" (system-monitor/Panel.tsx:40, readings.ts:6) | Memory if it fits the half tile, else RAM everywhere |
| Microphone | "Microphone" at 2×2 (audio-devices/Panel.tsx:33), "Microphones" (:46), "mic", "Input device" | Microphone for the picker, Microphones for the mute. Drop "Input" |
| Home | "Edit home", "Your home is empty", "Every tile is on your board", "Reset board?" | Home in the UI; keep "board" for docs |
| Screen | "Display", "screen", "monitor" in one card | Screen in sentences; Displays only as the module's name |
| Project | "PC only" / "PC screen only", "2nd only" / "Second screen only" (displays/Panel.tsx:52, :55); "1 screen" / "One screen" (:180, :199) | Keep the short pair on tiles; the page has room for Windows' names |
| Power mode | Efficiency / Eco, Balanced / Balance, Performance / Max (power/Panel.tsx:12-14) | Eco, Balance, Max only at 1×1 is fine; "None" when there's no mode (:82) → N/A |
| Until I stop it | "Until turned off" (tray), "Until you turn it off" (tile) | Until you turn it off |
| Nothing there | "–", "N/A", "Not available", "None", "No device", "Can't change" | Unavailable (2×1), N/A (1×1); "–" only while loading |
| Times | "4 h 10 min left", "4h 10m", "15m", "1 h 30 min" | "4 h 10 min" in sentences and pages, "4h 10m" on tiles |

### Unclear or jargon
| Where | Before | After |
|---|---|---|
| src/shell/ModulesPage.tsx:62 and each index.ts | Idle: waits for power / does nothing / off till opened | Three phrases only: "Idle: nothing runs", "Idle: waits for Windows", "Runs only while open". "Waits for power" reads as a fault |
| src/modules/keep-awake/Panel.tsx:128-130 | This PC goes to sleep when its screen turns off, whatever apps ask (it uses Windows' Modern Standby). To keep it awake, also keep the display on. | This PC sleeps when its screen turns off. To keep it awake, keep the screen on too. |
| src/modules/keep-awake/Panel.tsx (timer button) | Timer: 30 min | Start 30 min |
| src/modules/system-monitor/index.ts:16 | Two readings | Two side by side |
| src/modules/system-monitor/Panel.tsx:194 | Since boot | Since startup |
| src/modules/displays/Panel.tsx:303 | Turn on DDC/CI in a monitor's own menu to change it here. | To change its brightness here, turn on DDC/CI in the monitor's own menu. |
| src/modules/power/Panel.tsx:140 | Power modes need the Balanced power plan. | To use power modes, pick the Balanced plan in Windows' Power Options. |
| src/modules/focus/Panel.tsx:88 | Start each phase by itself | Start the next phase automatically |
| src/modules/focus/Panel.tsx:57, :74 | Custom; Save the custom length | Your own (focus, rest); Keep this length |
| src/shell/Settings.tsx:224 | Rest the mouse on its middle | Rest the mouse halfway down the edge |
| src/shell/Settings.tsx:260 | Turn on Audio devices | Needs the Audio devices module |
| src/shell/Settings.tsx:301 | Found one: see the top of the panel | Found: install it at the top |
| src/shell/AddTiles.tsx:106 | Turn on more modules | Switch on more modules ("switch" is used elsewhere) |
| src/modules/volume-mixer/index.ts:14 | a ring; scroll or tap to change | a ring; scroll to change, tap to mute (a tap doesn't change the level) |
| src/modules/audio-devices/Panel.tsx:132 | Quiet on disconnect + "i" | Same label, with a visible line: Speakers drop to 30% when headphones disconnect |

## Good, leave alone
- Edit mode's gallery: live tile, a caption for each size, and "Current" on the one you have.
- Every open starts on Home, and Esc steps out one level at a time (apart from finding 5).
- Tone: short plain sentences and contractions, sentence case held almost everywhere. Hints such as "Mutes or unmutes every mic" and "Removing a page puts its tiles back in Add tiles." say exactly what will happen.
