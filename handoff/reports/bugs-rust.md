# Rust bugs in src-tauri (reviewer: bugs-rust, at 057c411)

Method: read all of src-tauri/src plus the parts of tauri 2.12.4, tauri-runtime-wry 2.12.2, tao 0.37.1, muda 0.20.0, tray-icon 0.25.1, tauri-plugin-updater 2.14.0 and tauri-plugin-single-instance 2.5.4 it relies on. Two small experiments: `../bugs-rust/dnd.rs` (the real `Cycle` and `dnd_for`, native) and `../bugs-rust/exp` (muda with the tray menu's own lines, under Wine). Nothing here was run on real Windows.
"Certain" = follows from the code or was reproduced. "New" = in the 0.4.1 work.

## 1. Focus can leave Do not disturb on for good. HIGH. Certain (a, b, c), likely (d). Part new. Effort M
`focus.rs:219-225` (`dnd_for`), `:296-306`, `:319-330`. It decides whether to switch off from the settings *now* and one `yours` flag, not from whether Traywise is the one holding it on. Output of `dnd.rs`:

| Case | Before cycle | After cycle |
|---|---|---|
| default settings | off | off |
| a. "while focusing" off, "during rests" on (two independent switches, `focus/Panel.tsx:86-87`) | off | **ON** (and on in rounds 2 to 4 too, although "while focusing" is off) |
| b. "while focusing" switched off during round 1 | off | **ON** |
| c. on at the start, you switch it off in Windows during round 1 | on, then off by you | **ON** |

The reverse of c is also wrong: switch it on in Windows during a rest and the next rest or the end switches it off (`yours` only changes for Traywise's own switch, `:319`).

Quitting mid-cycle (`leaving`) uses the same function, so it has the same results.
d. `yours = read() == Some(true)` (`:326`) reads the *active* profile. Windows' automatic rules (playing a game, duplicating the screen) presumably show there as well: start a cycle then and the cycle writes "priority only" as your own choice and never removes it. Also "alarms only" is replaced by "priority only" and not put back. Not tested on Windows.
Related: switching the module off mid-cycle leaves it on by design (`:268`); the next cycle then takes it as yours and never switches it off.

Fix: remember the hold instead. Replace `yours` and `dnd_for` with
```rust
let mut held: Option<HSTRING> = None; // what it was set to when we switched it on
let wanted = match phase { Some(Phase::Focus) => s.focus_dnd_focus, Some(_) => s.focus_dnd_rest, None => false };
if wanted { if held.is_none() { held = selected(); set(ON) } } else if let Some(was) = held.take() { set(&was) }
```
where `selected()` is `get_UserSelectedProfile` (already declared at `:43`, unused; free the string with `audio::take_string`). On `Msg::Changed`, if `held.is_some()` and `selected()` is no longer ON, you switched it off: `held = None`. `Msg::Set` clears `held`. Needs one try on a real PC, as that getter has never been called.

## 2. A Focus phase that ends while the PC sleeps does not end until much later. MEDIUM. High confidence, not testable here. Effort M
`focus.rs:310-316`. Start 25 minutes, close the lid after 5, open it 40 minutes later. `Instant` on Windows counts sleep but the timeout of `recv_timeout` does not (Windows 8 and later), so the worker still waits the 20 minutes left. The tile works from `ends_at` (clock time, `Tiles.tsx:205`) and shows 0:00 for those 20 minutes, "In focus", Do not disturb still on; the chime comes 20 minutes late. Any message would wake it, but opening the panel sends none (Focus has no `panel_visible`).
Keep awake has the same delay; there it is a known shortcut (`keep_awake/worker.rs:54`), but it keeps the PC awake past the time the tooltip names.
Fix: `PowerRegisterSuspendResumeNotification` with `DEVICE_NOTIFY_CALLBACK` (the pattern of `PowerEvents`, `keep_awake/worker.rs:177-214`), sending `Msg::Changed` / `Msg::PowerChanged` on resume; the loop then sees the deadline has passed. Cheap first half (S): also send it from `panel_visible(true)`.

## 3. The tray menu is rebuilt on every status change: clicks get lost, and in the end the menu stops working. MEDIUM. Certain (reproduced). New. Effort S/M
`tray.rs:185-188` makes a new `Menu` and drops the old one in every `redraw`, even when only the tooltip or badge changed.
a. While the menu is open (its loop runs queued redraws), a Focus phase ending, Keep awake running out or the mute shortcut swaps it. The click then carries an id the new menu does not have. Wine: menu open, Down + Enter gives `events ["settings"]`; the same with one redraw while open gives `events []`.
b. muda takes a new id per line from a counter that never goes back, and Windows sends only 16 bits of it (`muda .../windows/mod.rs:42, 1052`). 14 ids per redraw. Wine: clicks work after 4000 redraws, and after 4608 (id 65541) **no line works, Quit included**, until Traywise restarts. That is months at 30 changes a day, about six weeks at 100 mutes a day.
Fix: only call `set_menu` when the *lines* change (which modules, the presets, a cycle running or not, paused or not); keep handles to the check lines and use `set_checked` for the mute and the Keep awake mode. That makes b practically unreachable. For a, skip the rebuild while the menu is open and do it after (the WM_ENTERMENULOOP / WM_EXITMENULOOP pair is not exposed by tray-icon), or build every line once and use `set_enabled` / `set_text`, which never drops the menu and fixes both.

## 4. If the update installer cannot start, Traywise keeps running without a tray icon. MEDIUM (rare, but no way back). Certain by reading. Effort S
`updater.rs:61-64`. The plugin runs the hook *before* `ShellExecuteW` (`updater.rs:1017-1047` in the plugin) and returns an error if that fails (antivirus or a policy blocks the downloaded .exe). By then `cleanup_before_exit` has cleared `manager.tray.icons` and hidden the window. `focus::stayed` (`:128`) puts back only Do not disturb. Result: no icon, no menu, for the rest of the run; the error text is in a panel that has just been hidden and that only the shortcut, the edge or a second launch can open. The plugin's default hook does the same, so it is older than this branch.
Fix: on the error path also make the tray again: let `tray::create` take `&AppHandle`, do not `manage` the status twice, then `redraw`, on the main thread. Then show the panel so the error is seen.

## 5. A status change while the taskbar is not there is lost from the icon. LOW/MEDIUM. Certain by reading; how often at sign-in is unverified. Effort S
Explorer restart itself is handled well: tray-icon adds the icon again on `TaskbarCreated`, and the menu, tooltip and badge come back. But `set_icon` and `set_tooltip` return an error *before* storing the new value when `Shell_NotifyIconW` fails, and `tray.rs:202-203` ignores it. Sequence: Traywise starts before the taskbar (or Explorer is restarting), `apply_settings` tints the icon, that fails, then `TaskbarCreated` adds the plain icon with the tooltip "Traywise". `update` skips equal statuses, so accent, muted dot and tooltip stay wrong until something else changes. Muted microphones without the red dot is the bad case.
Fix: `redraw` returns whether both calls worked; if not, set a `stale` flag and redraw on the next `TrayIconEvent::Enter` (already delivered to `on_tray_icon_event`).

## 6. Settings and the board can be lost. MEDIUM (rare, but loses the whole board). Certain by reading. Effort S
- `settings.rs:248`: *any* read error counts as "no file yet". If the file is locked at sign-in (backup, antivirus) or is not UTF-8, Traywise starts on defaults with onboarding, and the next save overwrites the good file. No `settings.invalid.json` is kept, although the comment at `:245` says so. Fix: defaults only for `ErrorKind::NotFound`; otherwise retry a few times over about a second, then copy the file aside first.
- `settings.rs:281`: written then renamed without a flush. A power cut soon after a tile was moved can leave an empty or zero-filled file, which reads as invalid, so defaults. Fix: `File::create`, `write_all`, `sync_all`, then rename.
- `settings.rs:268`: one unknown value (a look, accent or module from a newer version, after going back) drops *everything*. Fix: check each field on its own against the defaults and keep the default only for the one that fails; skip unknown module ids.

## 7. The restart that brings the blur back can end Keep awake, or close Traywise. LOW/MEDIUM. Effort S
`panel.rs:387-398`, only with the Glass look (blurred) launched while Energy saver was on.
- Certain: it asks `keep_awake::running`, which is `active`. With Keep awake chosen but waiting (Docked and undocked, "While plugged in" on battery, or the new low battery pause), that is false, so closing the panel restarts Traywise and the choice is gone, silently. Fix: `keep_awake/mod.rs:172` should test `mode != Mode::Off`.
- Medium: `app.restart()` on the main thread skips the Exit event (`tauri app.rs:606-610`), so the single-instance plugin never releases its mutex. The new process starts while the old one is still closing; if it gets there first it finds the mutex, hands over to the dying copy and exits. Fix: `app.request_restart()`, which tauri's own docs recommend for this.

## 8. "Check now" and the download can hang for ever. LOW/MEDIUM. Certain that there is no timeout. Check now is new. Effort S
`updater.rs:61`. The plugin says "When it is not set, the requests do not time out". A stalled connection (sleep in the middle, a bad hotspot) leaves "Looking…" with the button disabled, or the install at N% with no way to cancel. The background check has set `last_check` by then, so it does not try again for a day.
Fix: wrap the check in a 20 s timeout. Do not use the builder's `.timeout()`: it also limits the whole download. For the download use `configure_client(|c| c.connect_timeout(..).read_timeout(..))`.

## 9. Airplane mode off can bring back the wrong radios. LOW/MEDIUM. Certain by reading. New. Effort S
`radios.rs:64-97`.
- Old list: Wi-Fi on, Bluetooth off, airplane on in Traywise (list = Wi-Fi). Switch it off in *Windows*, later turn Bluetooth on, then airplane on in Windows. Airplane off in Traywise brings back only Wi-Fi. Fix: clear `WERE_ON` whenever `airplane_mode()` finds a radio on; it runs at every panel open.
- Half done: Wi-Fi goes off, the next radio is refused, and `:87` returns. Trying again records the list anew *without* Wi-Fi (`:82`), so Wi-Fi does not come back. Fix: on a refusal switch the ones already off back on, then return the error.

## 10. Switching Displays off freezes the panel. LOW/MEDIUM. Certain by reading, duration unverified. Effort S
`set_settings` runs on the main thread and `displays/mod.rs:149` joins the worker. If that is reading monitors (tens of ms to a second each by the module's own notes, read twice when one does not answer) or in a 0.7 or 1.5 s wait (`worker.rs:62, 71`), the whole UI stops until it is done. Fix: Displays holds nothing that must be released in order, so do not join: drop the handle, and have the worker check that it is still the current one before it publishes.

## 11. One bad device or app empties a whole list. LOW/MEDIUM. Code certain, frequency unverified. Effort S
- `volume_mixer/worker.rs:161-170`: one output that will not open makes `Device::open` fail: no master volume and no apps until the next device change.
- `now_playing/worker.rs:51` with `:109-127`: an app that closes media between listing and subscribing at start ends the worker. Now playing stays empty until it is switched off and on.
- `volume_mixer/worker.rs:274, 281`: `try_for_each` stops at the first failing session, the same mistake 1af40c1 fixed for microphones.
Fix: skip and log the bad item, as `Mics::set_muted` now does.

## 12. Small ones
- `tray.rs:60, 91`: with no microphone connected, "Mute microphones" gets a tick and keeps it: muda ticks on click and nothing changes, so nothing redraws. Keep awake already handles this (`:68`). Add `redraw(app)`. Two quick middle-clicks can also both send "mute", as the state is a cached copy: send `Msg::ToggleMics`. New, certain, S.
- `displays/worker.rs:191`: an unknown screen id changes the *laptop* screen's brightness. Check the id is the internal one. Certain, rare, S.
- `quick_toggles.rs:147`: `SendMessageW` to Explorer on the main thread; a hung Explorer hangs Traywise. Use `SendMessageTimeoutW` with `SMTO_ABORTIFHUNG`. Certain, rare, S.
- `focus.rs:347` with "start each phase by itself" off: Do not disturb goes on when a focus phase is only *waiting* for your tap, so leaving the desk after a rest silences everything. Behaviour choice for the owner.
- UNVERIFIED: if Windows minimises the panel (Win+M, Win+D) and it is already minimised when the focus loss arrives, `panel.rs:102` ignores it, the modules keep thinking it is open, and since 72b943a the next open refreshes nothing. In Wine the focus loss came first, which is fine. Worth one try on a real PC: Win+M with the panel open, then look for "shown" data being old.

## Checked and fine
- No deadlock found between main thread and workers: `emit`, `eval` and `run_on_main_thread` only queue from other threads (wry `lib.rs:263-280`), `tray::update` releases its lock first, and `Leaving` answers before it publishes.
- `panel_visible` only on change, edge warm-up and undo, and the strip's `WM_DESTROY` clean-up are ordered correctly.
- Explorer restart brings back icon, menu and tooltip. Sign-out reaches `focus::leaving` (tao handles `WM_ENDSESSION`). The shortcut change keeps the old keys when the new ones are taken. The low battery pause and its registration are right.
