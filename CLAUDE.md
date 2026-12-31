# Traywise

A free, open-source (GPL-3.0-or-later) Windows 11 tray toolkit: one tray icon and one panel, with features as modules you switch on or off. It's inspired by vorssaint/vorssaint-utils (macOS). Don't use Vorssaint's name, icon or look, which are trademarked, and don't copy its code (it's Swift).

Priorities, in order: **1. fast and lean, with no bloat; 2. a distinctive, polished look** (Dot, the default, is Nothing OS-inspired with restrained glass; see `docs/design-system.md`).

**Start here:** read `CLAUDE.local.md` if it exists (private maintainer notes: design links, accounts, the reasons behind boundaries; git-ignored, so never commit or quote it). Then read `docs/ROADMAP.md`, which has what's released, what's in progress (open PRs, branches, worktrees), what's next, the product boundaries and open owner decisions. Read it, then run `git fetch && gh pr list` to see what has changed since it was written.

## Sources of truth

- **Design:**
  - The maintainers' Figma file (link in `CLAUDE.local.md`). Its "Design System" page holds tokens, components, tiles at every size and board screens.
  - `docs/design-system.md` is the written spec the code follows. New UI is designed in Figma first, or Figma is updated to match what shipped.
- **Releases:** `CHANGELOG.md` (each release's section becomes its GitHub release notes) and CONTRIBUTING.md › Branches for the release steps.
- **Repo:** https://github.com/SA-Kathir/traywise, through the `gh` CLI (account details in `CLAUDE.local.md`).

## Product boundaries

- Out of scope: launcher features (clipboard history, snippets, notes, calculator, web search). The Focus module's Pomodoro-style timer (focus/rest cycles that can switch Do not disturb on) is in scope because it is part of Focus, not a general timer app. Launchers can drive Traywise through `traywise://` links instead (planned).
- No paid services (code signing etc.) for now.
- **Keep private notes private:** no Figma links, account names, personal details or mentions of other people's projects in tracked files, commits, PRs, issues or release notes. They belong in `CLAUDE.local.md`.
- Never decompile or copy other products (Nothing OS, Vorssaint). Learn from public material only.

## Working with the owner

- The owner knows TypeScript and React. Rust and the Windows APIs are a black box to them, so explain every change in plain terms: what it does on their PC, not just the code.
- Keep diffs small and reviewable (Ponytail is enabled for this project). One module or concern per change.
- Commit as you go, in small atomic commits (one concern each). No `Co-Authored-By` or other AI attribution in commit messages. Never push or create a GitHub repo without asking.
- **Branches (see CONTRIBUTING.md):**
  - Never commit to `main`; it holds released versions only, each tagged `vX.Y.Z`.
  - New work goes on `feature/<name>` or `fix/<name>`, branched from `dev`, and is merged back into `dev` by pull request.
  - Check `git branch --show-current` before your first commit.
- **Parallel sessions:**
  - Several Claude sessions often work at once, each on its own branch in its own **git worktree**: a sibling folder like `../tw-<name>`, made with `git worktree add ../tw-<name> -b feature/<name> origin/dev`. Then copy `CLAUDE.local.md` into it, since worktrees don't get untracked files.
  - Never switch branches in another session's folder.
  - **Only one Traywise can run at a time** (single-instance, and `pnpm tauri dev` uses port 1420). Before launching, check `tasklist | grep -i traywise` and port 1420.
  - Never kill another session's process. Ask the owner before closing their installed copy, and close your own copy when done.
- **Brainstorm before building:** the owner likes to agree the interaction and look first. Ask short, specific questions, then work in small steps, and stop for their OK after each.
- **Commit messages and PR titles use Conventional Commits** (see CONTRIBUTING.md):
  - Format: `<type>(<scope>): <imperative summary>`, e.g. `feat(board): swipeable board pages`, `fix(mixer): …`, `docs: …`.
  - Types: feat, fix, perf, refactor, style, docs, test, build, ci, chore.
  - Scope is the module or area.

## Stack

- **Tauri 2**: shell, tray, windows, installer (NSIS only)
- **Rust**: everything that talks to Windows, using Microsoft's `windows` crate
- **React + TypeScript + Vite**: everything you see
- **pnpm**
- **Generated Rust → TypeScript types** (tauri-specta or ts-rs). The UI never hand-writes the shape of data that comes from Rust.

## Layout (target)

```
src/                      React (owner's side)
  shell/                  panel frame, Tint theme (`look-liquid`), navigation, settings page
  modules/<id>/           index.ts (id, name, icon, lazy panel) + its components
  bindings.ts             GENERATED from Rust. Never edit by hand.
src-tauri/src/
  main.rs / lib.rs        startup, tray, loads enabled modules
  module.rs               the module contract: id, start(), stop()
  shell/                  tray.rs, panel.rs (show/hide/position), webview.rs
  modules/<id>/           one folder per module
```

Module rules:
- A disabled module is never started in Rust (no threads, hooks or subscriptions), and its UI is lazy-loaded, so its code isn't loaded at all.
- Modules are built in. No third-party plugin loading; that would mean running other people's native code.
- Event-driven, never polling. When nothing is happening, CPU should be about 0%.

## Hard-won rules (measured; first proven in ../glass-spike)

Measured numbers from the spike, release build: about 65 ms to open, 0.2% of a CPU core while hidden, about 140–150 MB of RAM (working set) once hidden for a minute or more. The spike's old "76 MB" was an early reading taken ~30 s after hiding, not the steady state. Keep open time and CPU there; the RAM target is paused for now (WebView2 browser flags cut it to ~125–130 MB, not adopted yet).

- **Three looks, picked at first run and in Settings** (`look-dot` / `look-liquid` / `look-windows` on `.panel`, styles in `src/shell/liquid.css`, Dot's overrides in `src/shell/dot.css`):
  - **Dot** (default): built from `docs/design-system.md`'s tokens (`--tw-*`). Monochrome, one accent preset, bundled Doto (OFL) for numbers and the wordmark only, bundled OCR-A (public domain, one weight) for every word, dot-grid or plain background, follows Windows light/dark. Blur only on floating layers (the Add tiles tray).
  - **Tint** (the class and saved value are still `liquid`; it was called Liquid until 0.3.0): cards tinted in a colour preset (Ocean, Graphite, Forest, Plum, Ember, Rose; one muted hue each, never bright; the owner rejected the multicolour Dusk preset) with a thin edge of the same hue; the tab bar, icon buttons and titles use the preset too. The background is always a deep shade of the preset (the Transparent option was removed: only Dot can be transparent). One Settings choice: **Tiles** Shaded (lighter top left, fading darker) or Single hue (`.flat`). No blobs, no white specular highlight, no `backdrop-filter`: the owner found blobs-behind-glass random and "vibe-coded". The look's classes are on `.panel` and on `html` (so the scrollbar's strip matches).
  - **Windows:** flat like Windows 11's flyouts, follows Windows light/dark mode, Windows' default blue. Text and light fills use `rgb(var(--ink) / a)`, so light mode only flips `--ink`.
- **The panel has a fixed height (648 logical px: the header, the tabs, 6 rows of tiles and the page dots)**; pages that do not fit scroll. The owner found a window that resized to each page's content jarring.
- **Native Mica/Acrylic doesn't work** on the owner's PC, even with fixes. Don't go back to it.
- **Never read the desktop or wallpaper**, with one exception the owner allowed (2026-10-30, extended to the Glass look 2026-11-08, and to a second number 2026-12-31): for the transparent Dot look and for Glass, `sample_behind` in `shell/panel.rs` shrinks the area behind the panel to an 8 × 8 sample as it opens, makes two numbers of it (how bright it is, for the glass's strength, and how plain, for whether the glass shows the wallpaper), and deletes it. Nothing is stored, sent or used for anything else; keep it that way.
- **The background doesn't move.** It used to drift for ~10 s after each open (continuous motion costs about 35% of a core), but blurred behind the glass the motion wasn't noticeable, so the owner agreed to drop it. The SVG refraction filter (`url(#liquid-refract)` in `backdrop-filter`) was dropped too: it was barely visible and is the likely cause of stale blue blocks seen in WebView2. Glass's tab bar bends its own icons with a plain `filter` instead (`shell/drop.ts`).
- **Liquid glass over the real desktop** (`shell/desktop.rs`, `shell/glass.rs`): Windows' own blur can't be bent visibly (a transform on a backdrop brush is refused, and it is already blurred), so Glass uses dwmapi.dll's undocumented, numbered functions for a live *drawing object* of the wallpaper (147) and the open windows (163, 164). Its pixels can't be read, so the rule above holds. What it needs, each found the hard way: an interop compositor, a hidden window that is shown, cloaked and left out of previews to ask with, and asking again at each open (a window that opens while the panel is open isn't in the picture until then), always for the whole screen: an area partly off it is ignored without an error. Test it with a window of your own behind the panel, not with the owner's. With the panel open it takes 16 to 19 % of the owner's GPU (the Windows look: 3 %). **It all runs in Windows' own compositor, so too much of it slows down the whole PC** (it did, for the owner): one shared picture (a visual surface) and about 30 pieces a tile; never mirrors of a blurred layer, a surface made from another surface, or hundreds of pieces a tile. Run any change to it with a watchdog that stops the app when `DwmFlush` or the panel stalls, never bare. It falls back to Windows' blur if any step fails, and after a crash (`glass.trial` in the settings folder). Windows gives no blur (black) to an app started while Energy saver is on.
- **When the panel hides, call `controller.SetIsVisible(false)` on WebView2.** Hiding the window alone keeps WebView2 rendering, which cost about 39% of a core while hidden.
- **Set WebView2 `MemoryUsageTargetLevel` to Low while hidden and Normal before showing** (through `ICoreWebView2_19`). It trims RAM right after hiding (dips to ~65–75 MB), but most of it comes back within a minute or two.
- **Create the panel window in code** (`WebviewWindowBuilder`), not in tauri.conf.json: borderless, transparent, always on top, no taskbar entry. Windows 11's rounded corners, border and shadow whenever the panel has a background (`framed`/`frame` in `shell/panel.rs`); transparent Tint turns all three off, since rounded corners alone bring the system shadow and border. The frame's shadow takes 18 x 10 physical px of the window, so `place` adds it back (Windows misreports a frame right after resizing an unframed window, so it only measures when framed).
- **Panel behaviour:**
  - Left-click on the tray icon toggles it; right-click opens a menu with Quit.
  - Losing focus hides it.
  - Ignore a tray click within 250 ms of a focus-loss hide; it's the same click.
  - Alt+F4 hides instead of quitting.
  - Optional (Settings › Opening): resting the mouse on the middle of the right screen edge opens it (`shell/edge.rs`, a 1 px native strip; Windows' hover message, no polling). It opens at the right, centred, without focus, opens like any other open (the tiles rise in one after another, `shell/island.css`), and closes when the pointer leaves unless clicked into. It's shown with ShowWindow, so hide with ShowWindow too and ask Windows (not Tauri) whether it's open. Never `minimizable(false)`: it gives the panel a title bar.
- **Position:** bottom-right of the primary monitor's work area with a 12 px margin. Physical pixels; convert when using logical builder APIs. The display is scaled 125%.
- **Bundle identifier:** letters, numbers, hyphens and dots only. An underscore broke the build.
- **Measure in release builds** (`pnpm tauri build --no-bundle`). Debug builds give misleading speed and memory numbers. The spike's `scripts/measure-memory.ps1` sums the app plus its WebView2 child processes.

## Commands

- Dev, with hot reload: `pnpm tauri dev`
- Release exe: `pnpm tauri build --no-bundle`, which produces `src-tauri/target/release/traywise.exe`
- Measure: `pnpm tauri build --no-bundle --features autotest`, run `traywise.exe > log.txt` (it opens/closes itself 10 times, printing `panel opened in N ms`), then `powershell -NoProfile -ExecutionPolicy Bypass -File scripts/measure-memory.ps1`. Wait 2+ minutes: RAM dips right after hiding, then settles higher.
- Bindings: `src/bindings.ts` (tauri-specta) is rewritten whenever a debug build starts (`pnpm tauri dev`), and `cargo test` fails if it's stale. New commands/events go in `bindings()` in `src-tauri/src/lib.rs`.
- CI: `.github/workflows/ci.yml` (Windows runner) runs `pnpm build`, clippy with `-D warnings`, `cargo test` and the release build.
- UI logic tests: `pnpm test` (plain scripts Node runs as TypeScript, no test framework).
- Type-check: `pnpm exec tsc --noEmit`. Rust: `cargo build`, `cargo clippy`, `cargo test` in `src-tauri`.
- Rust may not be on PATH in a fresh shell: `export PATH="$HOME/.cargo/bin:$PATH"`.

## Environment notes

- Windows 11 (build 26200). Long paths are disabled, and the project path is about 45 characters, so keep nesting shallow.
- The shell is Git Bash. PowerShell scripts need `-NoProfile -ExecutionPolicy Bypass -File`.
