# Opening, closing and motion (motion)

Method. The real UI in the bench (Chromium), `html[data-island]` set to pre / in / out exactly as Rust does. Filmstrips and opacity numbers are exact: every animation is paused and moved to the given millisecond. Frame counts and main-thread time are relative only (software rendering, 7 runs each, medians). Rust behaviour is read from `src-tauri/src/shell/panel.rs`. **Nothing here ran on Windows**: the window show/hide, WebView2 wake and focus parts are from code. The code read is commit 4019985; other sessions have since edited `src/`, so find code by name if a line has moved.

Verdict: yes, it is too slow for something opened dozens of times a day. Getting data is not the problem (2 frames when warm). The animation is.

## Timeline today (Dot default board, 12 tiles)

T = the moment Rust sets "in".

| Moment | Today | Prototype | Source |
|---|---|---|---|
| Edge only: mouse rests before anything opens | 250 ms (modules wake at 120) | same | edge.rs HOVER_MS, WARM_MS |
| Click or shortcut to a drawn page | about 65 ms, **but that page is blank** | same time, title and tabs already there | CLAUDE.md figure, not re-measured |
| Drawn to T, data already known | 2 frames (8 to 32 ms, 30 runs) plus one message to Rust | same | bench |
| Drawn to T, a tile never answers | up to 400 ms blank | up to 150 ms, title and tabs shown | HOLD_MS |
| First tile begins | T + 100 | T + 0 | island.css |
| Half of the tile area visible | **T + 455** | **T + 120** | filmstrip |
| 90% visible | **T + 580** | **T + 175** | filmstrip |
| Last piece still | T + 960 | T + 310 | island.css |
| Close: first visible change to tiles (5%) | about 200 ms after the request | 20 ms | filmstrip |
| Close: window gone | 390 ms | 130 ms | OUT_MS |
| Shortcut works again after closing | **640 ms** | at once (turns round) | toggle, hide_now |

All three ways of opening share everything after "in". Against the yardsticks: usable at roughly 65 + 30 + 455 = 550 ms or more is past the 400 ms Doherty threshold, and more than twice the 170 to 250 ms given for Windows 11 flyouts. The project's longest motion token is 320 ms (`--tw-duration-slow`); the entrance is three times that, and uses none of the tokens' curves.

## Findings

### 1. The entrance takes about a second; half the board is still missing at 455 ms. HIGH
Evidence: `motion-1-home-now.png`, `motion-4-before-after-dot.png`, `-glass.png`. The 40 ms stagger runs over 11 steps, and the largest tiles (system monitor, media) are 8th and 9th, so what fills the panel comes last.
Fix: title and tabs shown from the first frame; 15 ms steps capped at 90 ms; opacity 120 ms, movement 220 ms; no blur. Set IN_MS to 330 and HOLD_MS to 150.
Effort S. **Owner decision**: it keeps "tiles rise one after another" but drops the soft blur, which was a 0.3.0 feature.

### 2. Closing from any page except Home looks broken. HIGH
Evidence: `motion-2-other-views.png`. From a tab or Settings, the title fades and the cards stay at full strength for 390 ms, then blink out. In edit mode the Auto-arrange bar is left alone on an empty panel. island.css names only the header, tabs, board slots, dots and notices.
Fix: one selector that covers every direct piece of every page (in the patch). Effort S. Bug fix.

### 3. The next open can start with the last page. HIGH (length on Windows unverified)
Evidence: `motion-2-other-views.png`, column 'next open, "pre"': close on Settings and the Settings cards are still drawn while the panel waits. The view goes back to Home only when `panel-shown` arrives (App.tsx), after the window is already visible (`show` calls `win.show()` before it emits).
Fix: go Home as the panel hides (`hide_now` sends `tw-hidden`). Effort S. Bug fix.

### 4. The shortcut is dead for 640 ms after closing. HIGH
Evidence (code): a second press during the 390 ms close returns early ("already closing"). `hide_now` then stamps `last_hidden` again, so the 250 ms guard starts over: 390 + 250. The guard is there for the tray click whose mouse-down already took the focus; a shortcut takes no focus.
Fix: `toggle(app, from_tray)`. Guard only the tray, count from when the close began, and let a press while closing turn it round. `show` already supports that (it cancels the pending hide). The guard becomes 400 ms, because today's real 640 ms was also covering slow tray clicks. Effort S. Bug fix.

### 5. Closing during the entrance flashes the whole board on. MEDIUM
Evidence: `motion-3-interrupted.png`. 180 ms in, tile opacities are 0.62, 0.35, then ten zeros. One frame after "out" all twelve are 1, then they fade. The exit keyframes start from the resting state, not from what is on screen.
Fix: transitions instead of keyframes, which carry on from the current value. In the prototype the opacities are identical before and after (0.84, 0.73, 0.59, 0.43, 0.26, 0.07, 0...). Effort S, same patch.

### 6. Invisible controls can be clicked, Quit included. MEDIUM
Evidence: in "pre", clicking the blank panel at (336, 28) sent `quit` to Rust, and (60, 140) sent `wifi_set_on`. In "out", after everything had faded, (60, 140) still sent `wifi_set_on`. The wait is short when warm, up to 400 ms when a tile is slow.
Fix: `pointer-events: none` on the panel in "pre" and "out". Clicks during "in" keep working. Verified: no calls. Effort S.

### 7. The open-time measurement does not measure opening. MEDIUM
Evidence (code): (a) `autotest` hides, waits 200 ms, then shows. The hide takes 390 ms and `show` cancels it, so with animations on the window is never hidden between its 10 opens. (b) `panel_painted` fires two frames after `panel-shown`, while the page is still blank. The printed number cannot see this problem, and a CI speed check built on it would not either.
Fix: wait `OUT_MS + 300 ms` in `autotest` (in the patch). Also print a second number when `panel_ready` arrives (not in the patch). Effort S.

### 8. In Glass Clear, every frame of the animation sends the tile shapes to Rust. MEDIUM
Evidence: `glass_shapes` calls per open 53, per close 22. Prototype: 21 and 8. Main-thread time over an open: Dot 47 to 23 ms, Glass 52 to 23 ms. Removing only the blur gives 38 and 41 ms. No dropped frames in either version here (26 frames in 400 ms in both), so I do not claim jank.
Fix: comes with finding 1.

### 9. The sheet slides in Dot only, and never slides out. LOW
Evidence: opening Add tiles starts `dot-tray-in` / `dot-fade-in` (320 ms) in Dot; in Tint, Windows and Glass nothing on the sheet animates. Closing is instant in all four.
Fix: move both keyframes from dot.css to the shared `.tray` / `.scrim` in liquid.css, at 220 ms. Leave the close instant (quick is fine) or fade 120 ms. Effort S. Look change.

### 10. Tile feedback differs by look and misses the spec. LOW
Evidence (transitions recorded while driving each look): Glass tile hover, press and release have no transition; Tint, Windows and Glass tiles snap on and off; Dot's on/off fill takes 80 ms while its text takes 140 ms (the spec says 140 for tile on/off). Page change to Settings and entering edit mode are instant everywhere, though the spec lists 320 ms for edit mode.
Fix: `.tile { transition: background-color 140ms, color 140ms }` in liquid.css and drop Dot's 80 ms override for the on/off case. Keep view changes instant and change the spec row instead: for a utility, instant is right. Effort S.

### 11. Reduced motion leaves some movement. LOW
Evidence: with reduced motion on, Dot still has 6 timed transitions and the other looks 21. The ones that move: dial dots (`r`), the Settings chevron, and the switch knob (Tint, Windows, Glass). By reading the CSS, also the 1x1 dial ring and row, the faders (`translate`) and Dot's `fader-dots` (`scale`). The design system says all durations are 0.
Fix, once, at the end of liquid.css:
`@media (prefers-reduced-motion: reduce) { .panel *, .panel *::before, .panel *::after { transition-duration: 0s !important; animation-duration: 0s !important; } }`
Not prototyped. Effort S.

### 12. The page dot lights late by keyboard. LOW
Evidence: clicking a dot lights it at 11 ms and the page slides for about 310 ms. PageDown moves the page for 292 ms and the dot changes at 343 ms, because it waits for `scrollend` (Pages.tsx). A swipe uses the same handler.
Fix: in `go(to)`, call `onPage(to)`; the layout effect then does the slide, as it does for a dot. Not prototyped. Effort S.

Small: entering edit mode moves the board up 4 px (Dot), 5 (Windows), 7 (Tint, Glass) with no transition.

## Proposed timings

| Motion | Now | Proposed | Curve |
|---|---|---|---|
| Title, tabs | 440 ms, after the wait | none, there at the first frame | |
| Tiles: opacity | 460 ms | 120 ms | ease-out |
| Tiles: rise | 460 ms, 16 px, 0.93, blur 5 px | 220 ms (base), 12 px, 0.97, no blur | (0, 0, 0, 1) standard |
| Stagger | 100 ms then 40 ms steps, last at 500 | 0 then 15 ms steps, last at 90 | |
| Close | 200 ms plus 0 to 190 stagger, blur | 120 ms, all at once, 6 px down | (0.4, 0, 1, 1) exit |
| HOLD_MS / IN_MS / OUT_MS | 400 / 1000 / 390 | 150 / 330 / 130 | |
| Reopen guard | 250 from the end of the close, everything | 400 from its start, tray only | |
| Hover, press | 80 (Dot), 120, or none | 80 everywhere (instant) | standard |
| Tile on/off, switch | 0, 80, 120, 140 | 140 (fast) | standard |
| Sheet in | 320 Dot, none elsewhere | 220 everywhere | standard |
| Page slide | about 300 (browser) | leave it, change the spec's 220 | browser |
| Tile glide, appear, remove in edit | 180, 260, 160 | leave | |

## Prototype
Exact diff: `motion.patch` (applies to 4019985; App.tsx, island.css, panel.rs, tray.rs). The page half was built and filmed. The Rust half passes `cargo check` for x86_64-pc-windows-gnu with the autotest feature, but was never run. Reopening while closing was tested on the page side only: opacity 0.76, 0.61 (still fading for the moment between readings), then 1.
Filmstrips: `motion-4-before-after-dot.png`, `motion-4-before-after-glass.png`, `motion-5-prototype-other-views.png`.

To try on a PC: press the shortcut twice fast; tray-click to close with a slow press; close from Settings and reopen; open from the edge; Windows' Animation effects off; Glass Clear while opening.
Risk: a tray click held longer than 400 ms closes and then reopens the panel (today the limit is about 640).

## Already good
- The dragged tile stays exactly under the pointer (0 px off, 8 samples, all four looks), and edit-mode glides are short and can be interrupted.
- Remembered tile data makes the wait 2 frames, from Home, a tab or Settings.
- With reduced motion the entrance and exit are fully off; nothing moves while the panel is idle.
