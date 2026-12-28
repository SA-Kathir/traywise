# Handoff: 0.4.1 work in progress

A throwaway branch: notes, reports and test tools from a cloud session, on top of `feature/qol-0.4.1`. Never merge it. Delete it once nothing here is needed.

## Branches

| Branch | What it is | State |
|---|---|---|
| `feature/qol-0.4.1` | All finished work for 0.4.1 since #43: small features, bug fixes, speed, UX, layout, keyboard | No pull request yet |
| `feature/faster-opening` | One commit on top of it: faster open and close | Needs the owner's yes after trying it |
| `chore/release-0.4.1` (#44) | Version, changelog, roadmap | On hold: its changelog covers only #43 |
| `handoff/0.4.1` | This folder | Not for merging |

Nothing has been run by hand on real Windows. Rust was checked with clippy and 42 unit tests under Wine; the UI in Chromium with stand-in data.

## Try on a real PC

- Switch off Keep awake and Audio devices while they are active (it used to freeze).
- Focus: quit during a cycle, sign out during a cycle, start one with your own Do not disturb already on. Yours should come back exactly as it was.
- Energy saver switched by hand. Sleep and wake during a Focus phase and a Keep awake timer.
- Tray: right-click menu for Keep awake and Focus, middle-click to mute the mics.
- First start with no settings file: the panel opens by itself.
- Open from the screen edge. Win+M with the panel open.
- Switch to Clear Glass with the panel open: the blur should appear at once.
- Measure a release build (speed and RAM) as CLAUDE.md says.

## Glass: being redesigned with the owner

What the owner has said:
- None of the designs in `glass/` is good enough. They are fine, not the best. Something looks off, maybe the rounded corners of the whole panel.
- Today's **Vivid** is still the favourite, because it feels like real glass.
- Option B is only worth it if it is really translucent and takes its colour from what is behind the panel. Otherwise it is too close to Tint.
- Reference for the feel: https://liquidglass.onemorethink.dev/docs (the cloud session could not open it). A search result says every page is also Markdown at `/docs/<page>.md`, with everything in `/llms-full.txt`.

What is known:
- Option B does take its blur from the desktop, but its dark tint goes from 6% on a dark desktop to 90% on a bright one, so on bright wallpapers almost no colour is left. The owner's objection is right.
- Web glass effects bend what is inside the same page. The desktop is not in our page, and `backdrop-filter` cannot see it. Our blur is drawn by Windows (`src-tauri/src/shell/glass.rs`, a host backdrop brush), arrives already blurred, and Windows sets its strength.
- So a real lens effect on the desktop has three routes, none tried:
  1. **Inside the page only.** Bend tiles and text under floating parts (tab bar, slider and switch knobs, trays). An SVG filter in `backdrop-filter` was dropped before: barely visible, and the likely cause of stale blue blocks in WebView2.
  2. **In Windows' compositor.** Thin strips at the rim that show the backdrop shifted or enlarged, to suggest bending. Reads no pixels. Whether the brush allows it is unknown, so it needs a throwaway test first.
  3. **Capture the screen and use a shader.** The real thing, but it breaks the "never read the desktop" rule and costs power on every frame. Only with the owner's explicit yes.
- Defects worth fixing in any design (`reports/glass-critic.md`): the panel's rim is drawn 1.5 px inside its own edge, so it looks like a double border (`glass/edges-125pct.jpg`); corners do not nest (panel 32 px, tiles 24 px, tabs 14 px); on and off tiles are almost equally bright; text is too faint on bright wallpapers.

`glass/*.patch` are the prototypes, against commit `4019985`. Pictures are beside them.

## System tray tile

The owner wants it on the board for sure and left the rest open. Plan: a tile first, as a module that is off by default; its own window later. `tray-spike/` is a throwaway test to run on a real PC first (its README has the steps). It works against a simulated taskbar under Wine; real Windows is untested.

## Decisions for the owner

1. Faster opening (`feature/faster-opening`, `reports/motion.md`). Recommended.
2. Starting modules and default board. A new user has only Volume mixer on. With everything on, the default board is 9 rows and 6 fit.
3. Quit sits next to Settings on every tab and asks nothing. Move it to the end of Settings?
4. Undo for removing a tile and for Reset.
5. Lighter grey text is below the 4.5:1 contrast guideline in Dot (3.8 dark, 2.8 light).
6. Keep a half-typed Wi-Fi password for about 2 minutes if the panel closes.
7. A quiet "busy" state while Wi-Fi or Bluetooth switches.
8. Settings structure: Modules twice, "System" naming two things, updates in two rows (`reports/flows.md`, 7 and 8).
9. Text size setting (100 / 125%).
10. Should pausing Focus give Do not disturb back?

## Not done, no decision needed

- Windows contrast themes: switches and sliders vanish in Dot. A trial fix is in `reports/a11y-contrast-themes.css`.
- Screen readers: picked states, spoken messages, arrow keys in choice groups (`reports/a11y.md`, 6 to 12).
- Switching on Displays or Power adds no tile to Home. Quick toggles has no page (`reports/flows.md`, 4).
- An open Wi-Fi network joins on one click (`reports/ux-laws.md`, 11).
- Low items in `reports/ui-laws.md`, and `docs/design-system.md` has drifted from the code.
- Speed ideas that need a real PC: `TrySuspend` for the hidden panel, Windows' own TLS in the updater (`reports/perf-rust.md`, 5 and 7).

The reports describe the code as it was when each was written. Many findings are fixed since, so check the code before acting on one.

## Test tools

`bench/` opens the built UI in Chromium with stand-in data. Run `pnpm build`, make Playwright available to Node, then `node handoff/bench/monkey.cjs 1 30 dot,glass` for 30 seconds of random use. The header of `bench.cjs` explains the rest.

## Before release

Pull request for `feature/qol-0.4.1` into `dev`, then update #44 (changelog, roadmap, date) for all of it, merge that, then `dev` into `main` and the tag. Each step only on the owner's word.
