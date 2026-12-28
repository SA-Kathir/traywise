# Tray test

Checks whether Traywise could show Windows' system tray icons in a tile. A throwaway, like the glass blur test.

It opens a hidden window that gets apps' tray messages before the taskbar does, notes each one and passes it straight on to the real taskbar. Nothing is installed or saved. Closing the window puts everything back.

1. `cargo run` and use your PC for a few minutes: icons show up as apps change them. Hover one for its name; click and right-click it.
2. Close it, then `cargo run -- --ask`, which also asks every app to add its icon again, as Explorer does when it restarts. More icons should show up.

If your real tray ever looks wrong afterwards, restart Windows Explorer in Task Manager.

Worth noting down:
- Which icons never show up, or show the wrong picture?
- Do clicks and right-click menus open, in the right place, and close again when you click elsewhere?
- After `--ask`: is anything missing or doubled in the real tray? Did any app pop up?
- Does it still work after restarting Explorer, locking the PC, and waking it from sleep?
- The last lines it prints when closed.
