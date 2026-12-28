# UI performance review (perf-ui)

**How measured.** The real built UI (source as of 057c411) in Chromium on the bench: 4 shared cores, software GPU, 1.25 scale, stand-in Rust data. Milliseconds are for this machine, so trust ratios and counts over absolute times. Raster and GPU times are not representative of a real PC. WebView2 on Windows was not measured.

**Patch.** `perf-ui.patch` holds fixes 1 to 3 (3 files, 25 lines added, 31 removed). It was rebuilt on the working tree at about 08:50 UTC, which included another session's uncommitted `Guard` edits; it type-checks, builds and passes `git apply --check` there. Home, Sound, System and Connect are pixel-identical before and after in Dot, Tint, Windows and Glass (checked on the 057c411 copy).

## 1. The first visit to each tab shows empty cards for 0.3 to 0.6 s (high, effort S)
Once per app run, per tab. Click to every card filled, 3 runs each:

| Tab | Now | Fixed |
|---|---|---|
| Sound | 608 to 613 ms, 37 empty frames | 9 to 17 ms, 0 |
| System | 313 ms, 19 empty frames | 15 to 33 ms, 0 or 1 |
| Connect | 313 ms, 19 empty frames | 7 to 13 ms, 0 |
| Tools | 313 ms, 19 empty frames | 13 to 15 ms, 0 |

The page's code arrives in under 2 ms. The wait is React's own: once a Suspense fallback has been drawn, React waits at least 300 ms before the next reveal (react-dom-client.production.js:12185). It happens even when the module's tile is already on the board, because its `Panel` is a separate `lazy`. Screenshot: `perf-ui-first-tab-visit.png` (120 ms after the click, then 600 ms).

Fix, in `src/App.tsx`: drop the Suspense inside each card in `CategoryPage`, put one Suspense round the page, and open tabs and tile pages with `startTransition(() => setView(...))`. The old page stays until the new one is ready.

Not covered: the gallery preview (`src/shell/Gallery.tsx:58`) has the same pattern, so a module with no tile on the board probably shows a blank preview for 300 ms the first time. Unverified.

## 2. Every mouse move restyles the whole page, for an effect that has never worked (high, effort S)
`src/App.tsx:80-95` writes `--gx`/`--gy` on `body` on each pointer frame. Custom properties inherit, so 135 to 330 elements are restyled per move. The only rule that reads them, `html:not(.clear) body::after` (`src/shell/liquid.css:2850`), sets both to fixed values on itself, so the pointer's never win. The older Dot-only version of the rule (before abf3b6b) did the same.

Proof it is dead: with the pointer at three corners the screenshots are byte-identical in Dot, Tint and Windows. `body::after` always computes 50%. In Glass and transparent Dot the edge is not drawn at all, but the cost is still paid.

| | Now | Fixed |
|---|---|---|
| Main thread per mouse move, Dot | 2.38 ms | 0.66 ms |
| Tint / Windows / Glass | 1.80 / 2.03 / 2.02 ms | 0.60 / 0.64 / 0.36 ms |
| Style alone, Dot | 1.35 ms | 0.03 ms |
| Dragging a tile, 60 moves, Dot | 385 ms (style 206) | 188 ms (style 14) |

Fix: delete the handler and the two variables. Nothing changes on screen.

**Owner decision.** The alternative is to make the glow really follow the mouse. Tried, on its own element: it works, but costs 1.93 ms per move in Dot and repaints the full-window edge each time (raster about 620 to 880 ms per 60 moves against 90 to 280 ms now, on a software GPU). Recommendation: delete.

## 3. Glass, Clear: tells Rust the same shapes again and again (medium, effort S)
`src/shell/glassShapes.ts` measures and sends on every class or style change under `body`, even when no tile moved. Each message makes Rust set every blur piece again on the main thread.

| Messages sent | Now | Fixed |
|---|---|---|
| 60 mouse moves | 61 | 0 |
| 60 volume changes | 22 | 0 |
| 10 s idle with music | 10 | 1 |
| Open animation | 58 | 53 (needed) |

Fix: keep the last list as text and skip an equal one; forget it on `tw-opened`. Needs one check on Windows: Rust drops shapes that arrive before the blur exists (`shell/panel.rs`, "no blur made yet"), and until now a repeat would have healed that. Switch to Clear with the panel open and see that the blur appears.

## 4. Mixer updates still reach the page while the panel is hidden (low, unverified cost)
By reading only: `modules/volume_mixer/worker.rs` publishes on every change with no check for visibility, unlike now-playing and system-monitor. Volume keys or apps starting sounds wake the hidden page's script. Each update costs about 0.35 ms of script here. Gate it as now-playing does (a `visible` and a `dirty` flag). Effort S to M.

## Looked at and rejected: would not be felt
- **Memoising components.** Events only re-render their own module's tile. React's work: system sample 0.53 ms a second, volume echo 0.17 ms, now-playing 0.16 ms. A settings save re-renders everything, but takes about 1.5 ms.
- **Skipping the hidden dot graphs outside Dot.** 192 of 365 elements on the default board are undrawn, but a whole sample costs about 3 to 4 ms a second of main thread in every look.
- **Splitting the 278 KB main chunk.** 202 KB is react-dom; Settings is 9 KB, HomeBoard 7.7 KB, App 7.5 KB. It loads once, at launch, while hidden.
- **Loading only the current look's CSS.** Deleting 138 to 393 rules of the other looks changed a full restyle by 0 ms (1.6 ms Dot, 0.9 Tint, 0.8 Windows).
- **Dead CSS.** One class is not found in the TypeScript by name: `.tray-tile`. Remove it when passing.
- **Smaller messages.** Sample 4.1 KB, 0.2 ms. Mixer with 8 icons 32 KB, 0.1 ms. Now playing resends the cover each time: 300 KB costs 0.9 ms, the 1 MB maximum 2.5 ms. Only worth splitting if a player reports every second with a huge cover. Rust and WebView2 transfer cost was not measured.

## Good, leave alone
- Idle and open with music playing: about 6 ms of main thread a second (0.6% of a core). With nothing playing and no events, no measurable work and no running animations or frame loops.
- Opening: about 60 ms of main-thread work spread over 1 s. Page swipe: about 25 ms in total.
- No React development code ships, and StrictMode costs nothing in the release build. Fonts are small and local (OCR-A 8.9 KB, Doto inlined). JS heap 3.3 MB, 470 DOM nodes.
