# Changelog

## 0.4.1 (2027-01-01)

**Glass** is now real liquid glass, the power button does a lot more, and there are new tiles for Windows Settings, your network and your disk. Plus simpler pages and a long list of fixes.

### Highlights

- **Glass, rebuilt.** Every tile floats over your desktop on its own and bends what's behind it at the edges. Choose **Frosted** or **Clear**, and **Soft** or **Vivid**. Over a plain window, the glass can show your wallpaper instead. Windows draws it all, so Traywise never sees your screen. It uses more graphics power than the other looks while the panel is open, and none while it's closed.
- **Power menu.** The power button now opens Lock, Sleep, Sign out, Restart, Shut down and Quit Traywise. Anything that closes your apps asks first.
- **Windows shortcuts.** A new module with tiles that open the Windows Settings pages you'd otherwise dig for, like Night light, Startup apps or Storage. Switch it on in Settings › Modules.
- **New tiles.** **Network** shows download and upload together, **Disk** shows how full it is, and **Power** has the battery and the power modes. Bluetooth's 2×2 connects your headphones in one tap.
- **Get around faster.** Drag along the tab bar to move through the pages, and use the mouse wheel to go from one Home page to the next.
- **When headphones disconnect**, Traywise can pause what's playing, and carry on if they're back within 10 seconds.
- **Bluetooth battery levels** for connected devices that share them.

### Smaller changes

- **Focus** has a simpler page: pick a length, adjust it, press Start.
- **Keep awake** is now in Tools, with one switch and one choice of when. It can pause on low battery.
- **Settings** is shorter, with explanations behind an ⓘ.
- The title bar shows the logo and a line with what matters on that page. You can switch the line off.
- The tray menu can start Keep awake and Focus, and a middle-click mutes your microphones.
- One brightness slider for all your screens, and a button to check for updates.
- Three tile sizes that added nothing are gone (Lock 2×1, Project 1×1, Now playing 1×1). Yours change to the nearest size.

### Fixes

- Switching off Keep awake or Audio devices could freeze Traywise.
- Settings wouldn't save if another app used the shortcut that opens Traywise.
- Opening from the screen edge didn't work while some apps covered the screen with a see-through window.
- Do not disturb goes back to how you had it after Focus, even if you quit or update halfway.
- Switching Airplane mode off only brings back what it had switched off.
- Mute all reaches every microphone, and one app or device that fails no longer affects the rest of the mixer.
- Energy saver shows as on when you switched it on yourself.
- Dials and sliders work from the keyboard and stay where you leave them.
- Clearer messages when Windows refuses something, and less work while the panel is closed.

## 0.4.0 (2026-11-14)

Two big things: the **Glass** look, and widgets that are nicer to use (dials, sliders, and a gallery for choosing a tile's size and look). Plus GPU, refresh rate, hotspot and airplane tiles, and Traywise now works on every screen.

- **Glass look.** A fourth look: Windows blurs the desktop behind a transparent panel, with dark translucent tiles, a lit rim and one soft accent colour you choose (blue, green, amber, violet or red), always dark, in Windows' light mode too. A **Style** choice (**Soft**, the default, or **Vivid** with accent rims and shadows) and a **Clear** background option drop the blur and the panel, leaving only the tiles, the header and the tab bar floating over the desktop. While Energy saver is on, Windows draws no blur, so the panel shows a frosted grey instead, and Traywise restarts itself once it's off (when the panel closes, and not while Focus or Keep awake is running). Like transparent Dot, it measures how bright the area behind the panel is (8 × 8 pixels, averaged, deleted at once) so text stays readable over bright wallpapers.
- **Volume and Brightness, redesigned.**
  - **1×1** is a small ring. Hover it and it slides up to show − 62 % +; scroll over it to change the level, and click the Volume ring to mute.
  - **2×2** is a big arc you drag, with the level in the middle and the device under it; scroll works here too, and clicking the Volume number mutes. The drag handle only shows while the pointer is over the tile. Dot draws the arc as dots, with the lead dot growing into the handle.
  - **Sliders** (a second 2×2 for each): one slider per audio app (plus the main volume), or one per screen. The first is outlined as the main one; each drags and scrolls on its own, and the levels show as you hover (the sliders slide down a little to make room).
- **A gallery for adding and resizing tiles.** In Add tiles, picking a tile shows it as it really looks, live, with ‹ › to swipe through its sizes and variants and a caption saying what each is. The resize button on a tile in edit mode opens the same gallery on what the tile is now (marked Current), and **Apply** swaps it in place. Gone: the row of size buttons, and resizing by cycling through every size.
- **Power mode has its own icon**, a gauge, so it no longer looks like the Battery tile's charging bolt.
- **GPU usage** in the System monitor: a GPU tile (1×1, 2×1, 2×2) and "GPU" as a choice for the wide tile's two readings, measured like Task Manager (the busiest GPU engine). It is only measured while the panel is open and a GPU reading is on the board.
- **Refresh rate.** A Refresh rate tile in Displays (1×1, 2×1): a tap goes to the next rate your screen offers at its current resolution. The Displays page has the choices for each screen.
- **Airplane mode and Mobile hotspot** tiles (1×1, 2×1) in Quick toggles. Airplane mode turns every radio off or on, and the hotspot starts or stops Windows' Mobile hotspot on the connection you use for the internet. They show a dash where the PC can't do it.
- **Keep awake while docked.** A new **Docked** mode keeps the PC awake only while an external screen is connected, and lets it sleep when you undock. Windows tells Traywise when a screen is plugged in or out, so nothing polls; virtual displays (remote desktop, screen sharing) don't count, and the page names the screens it found. The timer's start button now carries the accent until the timer runs.
- **Every screen.** The panel opens in the corner of the screen the mouse is on (from the tray icon, the shortcut or the edge), sized for that screen, and the edge handle appears on every screen's outer edge (not where another screen is beside it, so crossing between screens doesn't open the panel). Plugging a screen in or out updates it.
- **Edit mode.** The remove (−) and resize badges sit on the tile's corners in every look, as they did in Dot.
- **Power.** Energy saver is now read from Windows' own power mode instead of guessed from the battery level, so it no longer shows as on after you've switched it off while on battery.

## 0.3.1 (2026-11-07)

A round of quality-of-life changes: a fuller tray, a smarter Focus, and a lot of small polish.

**Heads-up for 0.3.0 users:** the update to 0.3.1 still shows Windows' installer window one last time. From 0.3.1 on, updates download inside Traywise with a progress bar and restart by themselves.

- **Tray.** Right-click the tray icon for Settings, **Mute microphones** and **Keep awake** (each only when its module is on), above Quit. The icon's top left tile now takes your accent colour. Muted microphones show a slashed microphone on the icon and Keep awake a coffee cup, and the tooltip says what's going on, including a running Focus ("Focus until 3:40 PM").
- **Esc.** In edit mode it steps out as before; otherwise it takes a page back to Home, and from Home it closes the panel.
- **Opening from the screen edge.**
  - The handle swells and brightens while you rest on it, so you can see the hover was noticed before the panel appears.
  - Resting on the edge starts waking the panel (after 120 ms, so passing by costs nothing), and the tiles now wait to come in until each has its data, for at most 0.4 s, so the panel never opens half built.
  - Coming back to Home from Settings shows the tiles straight away.
- **Focus, now a Pomodoro.** Start a cycle of focus and rest rounds (25/5 and 50/10 to begin with, your own lengths too, a long rest after the fourth round). Do not disturb can follow the phases, and phases can start by themselves. The tile has two styles, an **arc** of dots or an **hourglass** that turns over at every phase; set up and start from the **Focus page** (folding sections, saved lengths, custom lengths from 1 to 480 minutes). An optional chime plays when a phase ends.
- **Audio devices.**
  - Choose the **microphone** (the default input), on the page and on the 2×2 Microphone tile, like the output.
  - **Quiet on disconnect** (off by default): when the headphones you were using disconnect and Windows falls back to the speakers, they're lowered to 30% if they were louder.
  - The microphone-mute shortcut moved to a new **Settings › Shortcuts** section, next to the one that opens Traywise.
- **Volume mixer.** The device an app plays through is plain text under its name instead of a small pill.
- **Power.** While Energy saver is on, Windows overrides the power mode, so the choices are dimmed and can't be clicked.
- **Displays.** The Project tile has new sizes (2×2, 4×1 and 4×2, with labelled choices), a calmer 2×1 and clearer icons (laptop, two overlapping screens, two screens side by side, a monitor). The 1×1 and 2×1 open the Displays page. The module now says "Project" instead of "Win+P".
- **System monitor.**
  - Network shows how much was downloaded and uploaded since the PC started, and your local IP address, hidden until you click it (click again to copy).
  - The page is calmer: Memory, Battery and Disk are compact, and the network details are behind a closed **Details** row.
  - A wide tile's two readings are chosen on the tile itself in edit mode, instead of on the System page; names are spelled out (Download, Upload).
- **Updates.** Installing an update shows its download progress inside Traywise and restarts the app by itself (see the heads-up above). After an update, a **What's new** card links to the release notes once.
- **Tint look.** The Background choice (Tinted or Transparent) is gone: Tint is always its deep tinted background. Only Dot can be transparent.
- **Fixes.** The edge handle no longer flickers when the pointer skims it; the Project tile's 2×1 spacing; the Local IP and network rows no longer sit in a pill.

## 0.3.0 (2026-11-02)

- **Displays** module: a brightness slider for each screen (the laptop's own, and external monitors that have DDC/CI switched on in their menu), and a **Project** switch like Win+P: PC screen only, Duplicate, Extend or Second screen only. Tiles from 1×1 to 4×2; the page is in the System tab.
- **Power** module: Windows' power mode (Efficiency, Balanced or Performance), the battery with time left, and whether Energy saver is on, with a shortcut to its settings (Windows doesn't let apps switch it). Tiles at 1×1 and 2×1.
- **Per-app output.** In the volume mixer, click the device under an app's name to send it to another output (Spotify on the speakers while a call stays on the headset), or back to Default. Windows remembers it, even after the app or Traywise restarts. An app set to a device that's been unplugged goes back to Default. **Reset all** sends every app back. Apps on other devices now show in the mixer too.
- **Clock** module: the time and date on a tile from 1×1 to 4×2, Digital (dot-matrix numbers) or Analogue (a face of dots). An optional second time zone (picked from a short, searchable list of places) shows on the 4×1, 2×2 and 4×2 tiles, each time labelled with its city: in its own box beside the digital time, or as a second face beside the analogue one. Without one, the bigger tiles give your own time the whole tile. It only updates while the panel is open, once a minute.
- **Focus** module: switches Windows' Do not disturb. The Focus tile turns it on for 25 minutes with a click (or 25 min, 50 min or 1 hour from the 2×2), with a countdown and a ring of dots that empties; it turns itself off when time's up. A plain Do not disturb tile switches it on or off. Both show changes made in Windows too. Windows has no official way to do this, so it uses the same hidden setting Windows' own switch does, and says "Not available" if a Windows update ever removes it.
- **Board pages.** Home can have up to five pages of tiles, each with its own layout:
  - Swipe between pages with a touchpad or touchscreen (or Shift with the mouse wheel); they follow your fingers and snap into place. Ctrl+← / Ctrl+→, PageUp / PageDown and the dots at the bottom work too.
  - In edit mode, pick up a tile and drop it on **Move to** › a page (or a new one) at the bottom.
  - **Pages** in edit mode shows every page as a small outline: go to one, drag to reorder, add, or remove (its tiles go back to Add tiles).
  - A tile is on one page at a time. New installs still start with one page, and your current board becomes page 1.
- **Panel polish.** The title bar, tab bar and Settings' Back button stay pinned while the page scrolls. Switching look or background in Settings no longer closes the panel. Add tiles lists modules first, then asks for the size. Edit mode on a Transparent background shows the look's plain background, and the Add tiles button is no longer covered by tile controls. System Monitor values no longer spill out of small tiles.
- **A new open and close animation.** The title, tabs and tiles come in one after another, each rising out of a soft blur, and they blur away again when it closes (it replaces the edge slide). Every look's panel edge catches the accent along the top and bottom, and brighter where the pointer is; in Dot, hovered tiles get a thin accent ring. A new app icon: four tiles, one switched on.
- **Settings** sections (Modules, Appearance, Opening, System) open and close the same way, with the module switches inside Settings. Dot's light mode is softer: charcoal and off-white instead of black and white.
- **Open from the left or the right edge** (Settings › Opening), and the handle can be in your accent colour.
- **The Liquid look is now called Tint**, since it's cards tinted in one colour and nothing liquid is left. Your saved look carries over, and new installs start with Single hue tiles (the shaded style is still a Settings choice).
- **Fixed:** in Tint with Single hue, hovering a System monitor tile no longer turns it into the shaded look; it stays in its own hue and gets a little lighter.
- **Dot now starts on a plain background** (it used to start over a dot grid) for new installs. Existing installs keep their choice.

## 0.2.0 (2026-10-31)

### Highlights

- **A new look, Dot, the default for new installs.** Monochrome frosted tiles over a dot grid, numbers in a dot-matrix font, words in OCR-A, and one accent colour (Red, Amber, Violet, Blue or Green). Switched-on tiles turn into a solid plate with a small accent dot. It follows Windows' light or dark mode, and its background can be Dots, Plain or Transparent; Transparent glass gets more solid over dark wallpapers. Existing installs keep their look; Liquid and Windows are still there.
- **A customisable home board.** Home is now a grid of tiles you arrange yourself:
  - Tiles come in sizes from 1×1 to 4×2, and bigger ones show more. Their icons show their state (a moon or a sun for dark mode, a crossed-out eye for hidden desktop icons).
  - Edit with the pencil button, or hold a tile: drag (or use the arrow keys), resize, remove, or add tiles from a tray with a size picker. Reset goes back to the default board.
  - **Auto-arrange** fills every gap; switch it off to keep tiles where you put them.
  - Your layout is saved. Switching a module on adds its tiles; switching it off removes them. Updating from 0.1.0 gives you the new default board.
- **New modules:**
  - **Now playing**: what any app is playing, with cover art (a browser shows its own icon), play/pause, skip, a seek bar, shuffle and repeat when the app allows them. The Sound tab lists every app with media.
  - **Wi-Fi**: switch it, see the network you're on, and join another, typing a new network's password right there (it goes straight to Windows).
  - **Bluetooth**: switch it, see your paired devices, and connect or disconnect headphones and speakers.
  - Both have their own **Connect** tab, and tiles up to 2×2 with the network or device name.
- **Open the panel from the right edge of the screen** (Settings › Opening): rest the mouse on the middle of the edge and it slides in, then slides away when you move off. Optional small handle.

### Smaller changes

- System monitor: separate CPU, Memory, Download and Upload tiles, and a wide tile with any two of them (picked on the System page). Graphs zoom in to what they show, so a quiet CPU's ups and downs are visible.
- Volume and Keep awake tiles follow the new design: a level-filled 1×1 and the apps playing beside the master volume at 4×2; a 2×2 with a ring that empties as a timer runs out.
- Settings and Modules pages redesigned as grouped cards of tidy rows. The microphones' shortcut moved to the Audio devices page.
- The panel no longer nudges itself when a setting other than its look is saved.
- The bundled fonts' licences (Doto, OFL; OCR-A, public domain) are installed with the app.

## 0.1.0 (2026-10-26)

The first release.

- One tray icon and one panel, with two looks to pick from on first start (and in Settings):
  - **Liquid**: tiles tinted in one of six colour presets, on a tinted background or floating over the desktop, shaded or in a single hue.
  - **Windows**: flat, like Windows 11's own flyouts; follows light and dark mode.
- Home shows quick tiles, volume and a system summary; tabs (Sound, System) hold each module's full controls.
- A Modules page lists what each module does and what it costs while idle, with an All switch.
- Modules, each switched on or off in Settings → Modules:
  - **Volume mixer**: per-app and master volume and mute.
  - **Audio devices**: pick the default output; mute every microphone, with a shortcut.
  - **Keep awake**: until turned off, for a set time, or while plugged in; optionally keeps the screen on.
  - **System monitor**: CPU, memory, network, battery and disk, while the panel is open.
  - **Quick toggles**: dark mode, desktop icons, lock screen.
- A keyboard shortcut to open or close the panel, Ctrl+Alt+T by default (Settings → Shortcuts).
- Start with Windows.
- Auto-updates: checks GitHub at startup and about once a day, installs only when you click. Can be switched off.
- Per-user installer, no admin rights needed. It isn't code-signed yet, so Windows SmartScreen warns on first install.
