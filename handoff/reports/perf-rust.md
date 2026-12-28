# perf-rust: Rust side, idle, RAM, startup, size

Reviewed at 4019985 (all of src-tauri/src read; diff 057c411..4019985 taken into account). Nothing in the repo was changed.

**How far each claim goes.** "Proved" = read in code, counted in the bench, or measured on a built Windows binary. "Estimate" = needs the owner's PC; each has a way to measure it. No Windows timings were possible here.
Findings 1 to 6 and 8 have a working draft in `perf-rust-patch.diff` (7 files). It passes `cargo clippy --all-targets -D warnings` for windows-gnu; it has NOT run on Windows.

## Findings, best benefit for risk first

### 1. The screen is sampled on opens that never use the number (medium, S)
- Proved: `shell/panel.rs` `show()` calls `backdrop_brightness` whenever the panel has no frame: transparent Dot, Glass Blurred and Glass Clear. The only CSS using `--backdrop` is glass.css:436, `.look-glass.glass-clear`. Transparent Dot stopped using it in 9ff12b0 (solid cards, marked a trial).
- Cost: GetDC + HALFTONE StretchBlt + GetDIBits on the main thread before the window shows. It is also a read of the desktop with no purpose, against the narrow exception in CLAUDE.md.
- Fix: `let sampled = settings.look == Look::Glass && settings.glass_clear;`. If Dot's trial ends the other way, add Dot back.
- Estimate: some ms to one frame per open. Measure: time the call with Instant, or compare "panel opened in N ms" before/after in transparent Dot with the autotest build.
- No visible change. CLAUDE.md's sentence on the exception should then name Glass Clear only.

### 2. The mixer works in full while the panel is hidden (medium, S)
- Proved: `volume_mixer/worker.rs` has no notion of hidden (now_playing and system_monitor do). Every volume key press, mute, and any app's audio session starting or stopping sends `Refresh`, which re-lists every session on every output over COM. If anything differs, the whole state with every app's icon goes to the page: Tauri runs it as a script (`emit_js` -> `eval`, tauri webview/mod.rs:2230), so the sleeping WebView2 is woken and React re-renders a hidden panel.
- Size: each icon is at most about 5.7 KB (32 x 32 base64 bound), so up to about 45 KB per event with 8 apps, sent on every step of a held volume key (bursts are merged).
- Fix (in the patch): `Msg::Visible`, note `dirty` while hidden, read once on opening. Device changes are still read while hidden, because that is what clears an app's route to an unplugged output.
- Measure: panel closed, hold volume up/down for 30 s, compare CPUsec of the family in scripts/measure-memory.ps1 before and after.
- Later (M): send icons once per app instead of in every event; the same applies while dragging a slider in the panel.

### 3. Every open reads things no tile shows (medium, S to M)
Proved: `defaultBoard` (src/modules/index.ts:87) has no Airplane, Hotspot or Displays tile, yet with those modules on, every open:
- Quick toggles lists the radios and asks Windows about tethering (`publish_connectivity`).
- Displays opens a WMI connection for the laptop screen (ConnectServer, 2 queries, GetObject, GetMethod) and does a DDC/CI read per external monitor, tried twice when a monitor does not answer (`read_vcp`). The module's own comment puts it at "tens of ms to a second per monitor".
- Fix a (S, in the patch): skip `publish_connectivity` unless the saved board has `quick-toggles/airplane` or `/hotspot`, as `wants_gpu` already does. Adding the tile while open needs one read then: call it from `apply_settings` too (not in the patch).
- Fix b (M): Displays reads on open only if a displays tile is on the board; otherwise when the System tab asks. Also split `Wmi`: connect + read on open, and the "methods" half (query, GetObject, GetMethod, SpawnInstance) only at the first brightness change.
- This runs off the UI thread and does not hold the entrance (`displays_state` answers at once), so the gain is CPU, battery and monitor-bus traffic, not open time.
- Measure: print `Screens::read()` duration; `cargo test displays_live -- --ignored --nocapture` runs it.

### 4. Radios are listed 3 times per open, and Wi-Fi/Bluetooth can be read twice (medium, S)
- Proved: wifi.rs `read`, bluetooth.rs `read` and `airplane_mode` each call `Radio::GetRadiosAsync` from their own thread within the same moment.
- Proved in the bench: `wifi_state` and `bluetooth_state` are full Windows reads, unlike every other module's cached answer. They run on each tile mount: once more when the panel reopens after being left on another tab (on top of the `panel_visible` read), and again on every return from Settings (1 each, both counted). A Wi-Fi read also describes every network in range and every saved profile; a Bluetooth read runs two device queries plus every audio endpoint's property store.
- Fix a (in the patch): one `radios()` list shared for 2 s behind a mutex; the first caller lists, the others wait and share. `State()` is still read live.
- Fix b (S): keep the last published WifiState/BluetoothState in a Mutex and return it from the `_state` command when one was read since the panel opened, like displays/mixer do.
- Measure: Instant around `read()` in both; the live tests `wifi_live` and `bluetooth_live` exist.

### 5. Swap the updater's TLS: about 1.2 MB off an 8 MB exe (medium for "lean", S)
- Proved: the released 0.4.0 exe is 8,045,056 bytes (6.67 MB code), installer 2,783,292. A minimal program using the updater's exact reqwest version, with this repo's release profile, is 2,391,040 bytes with rustls + ring and 1,189,888 with Windows' own TLS (windows-gnu): 1.20 MB less, so roughly 15% of the exe.
- `zip` can go too: it only unpacks old zipped installers (updater.rs:1122), and Traywise publishes the plain setup.exe with `createUpdaterArtifacts: true`. Together 283 -> 277 crates; ring, rustls, webpki and zip leave.
- Fix: `tauri-plugin-updater = { version = "2.14.0", default-features = false, features = ["native-tls", "system-proxy"] }`. Update signatures (minisign) are unchanged.
- Risk: updating is the one path that must not break. Test: install a build with this, point it at a test release, update once, before shipping. The exact saving in the MSVC build shows in CI.
- Not measured: `opt-level = "s"`. A whole-app release build did not fit this shared machine's time limit. One CI run gives the size; keep 3 unless it saves over 1 MB and open time stays the same.

### 6. Startup can sit still for up to 1.5 s waiting for Energy saver (low to medium, S)
- Proved: `power::watch_energy_saver` sleeps in 10 ms steps, up to 150 times, on the main thread, for every look. The tray icon is already visible then but cannot answer clicks, and the panel's WebView2 has not started. Only the Glass look needs the answer, and only when the panel is shown.
- Normally short: Microsoft says the callback comes right after registration (https://learn.microsoft.com/windows/win32/api/powersetting/nf-powersetting-powerregisterforeffectivepowermodenotifications, read through search results; the site itself is not reachable from this session). The 1.5 s is the worst case, on a busy sign-in.
- Fix (in the patch): the first callback stores "was on at start" in a OnceLock; `show()` and `restart_for_blur` read it. No waiting.
- Measure: print the time around the call at sign-in.

### 7. Try TrySuspend instead of MemoryUsageTargetLevel=Low (possibly the biggest RAM gain, unproven, M)
- `shell/webview.rs` sets Low, after which most memory returns within minutes (the owner's own measurement). At Low scripts keep running. `TrySuspend` suspends the renderer; it needs IsVisible=false, resumes by itself when made visible, and Microsoft says to use one approach or the other, not both (TrySuspend sets Low itself, Resume sets Normal).
- Sources (via search): https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/performance , https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2_3 , https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2_19
- Do findings 2 and 8 first. Whether a script sent to a suspended page is queued, dropped or wakes it is not documented in what I could read.
- Risks: slower first frame, a lost "pre" state (flash of tiles) if suspension beats that script, suspension can be refused. Try it on a branch.
- Measure: family working set at 30 s, 2, 5 and 15 min after closing, and open time after 15 min hidden. Keep only if RAM stays down and opening stays near 65 ms.

### 8. Power sends updates to a hidden page (low, S)
- Proved: `power.rs` `on_setting`/`on_mode` publish with no hidden check and no "did it change" check, at every battery percent, plug change and effective-mode change (which includes game mode). The panel reads it all again on opening anyway.
- Fix (in the patch): a VISIBLE flag; the Energy saver state is still updated while hidden. Keep awake, Focus and Audio devices also run hidden, but only send on a real change and feed the tray icon: leave them.

### 9. Opening the GPU counter delays the first system reading (low to medium, S)
- Proved: `system_monitor/worker.rs:40` runs `set_gpu` (opens a wildcard counter over every GPU engine of every process) before `begin()`, so with a GPU tile the memory, disk, battery and network figures wait for it and tiles show the last visit's values. The code itself says opening "takes a moment".
- Fix (in the patch): send first, then open the counter. The first GPU number is no later than about a second after it opens.
- Measure: `cargo test gpu_cost -- --ignored --nocapture` prints the open time.

### 10. Saving settings writes and flushes to disk on the UI thread (low to medium, M)
- Proved: `set_settings` is a plain (not async) command, so it runs on the main thread. Each tile moved or resized rewrites the file, now with `sync_all` (settings.rs:331). While it flushes, tray clicks and Glass Clear's blur pieces wait.
- `sync_all` is right for not losing the board; the thread is the problem. Keep applying at once, and hand the write to one writer thread that keeps only the newest settings and is flushed on exit and before an update installs. The cost is that a failed save must then be reported by an event instead of the command's answer.
- Cheap first step (S): skip the write when the settings equal the current ones.
- Measure first: Instant around `write()`. If it is under about 5 ms on the owner's SSD, leave it.

### 11. Now playing: heavy events, and a possible freeze when switched off (low to medium, M)
- Proved: each pause, seek or timeline report while open re-reads every app (`TryGetMediaPropertiesAsync` and an AppInfo name lookup each) and sends the full cover art again: up to 1 MiB, about 1.4 million characters, for a change of position. Without art the message is about 370 bytes.
- Proved: `stop()` joins the worker on the main thread, and the worker's `.join()` calls on media apps have no timeout. A hung media app can then freeze the panel when the module is switched off. Displays had the same problem, fixed in 2ee44b0 with a run counter; the same fix fits here.
- Fix: send artwork in its own event only when `MediaChanged` fires; cache app names by id; stop without joining.
- While hidden it only wakes to set a flag, about once a second with players that report position that often. Dropping the timeline and playback subscriptions on hide would make that zero (estimate: tiny gain).

### 12. Small, only when nearby (low)
- The update check starts at launch, competing with sign-in. `hide_now` already checks, so checking first on the panel's first close would move it out of startup; the notice then appears from the second open. Owner decision (behaviour).
- `crate-type = ["staticlib", "cdylib", "rlib"]`: the first two are for mobile. `["rlib"]` shortens release builds; no effect on the app.
- Tauri's async runtime makes one worker thread per CPU core. Two would do (`tauri::async_runtime::set`). Estimated under 1 MB; not worth a new dependency on its own.

## Good, do not "fix"
- Tray-first startup, WebView2 made invisible on hide, nothing polls. Hidden: system monitor closes its counters and Displays holds nothing open.
- The system sample is 4,175 bytes a second (283 without the 60 s history), only while open: too small to matter.
- Release profile (LTO, one codegen unit, abort, strip); wake notification and the in-place tray menu cost nothing at idle. Two effective-power-mode registrations with Power on are harmless.
- Audio devices, Keep awake and Focus need to run hidden (tray badge, unplug volume, timers) and do so by events only.

## Suggested order
1, 8, 6, 9 (tiny); 2, 4a, 3a; 5 with an update test; then try 7 and measure; 3b, 4b, 10, 11 if the measured times justify them.
