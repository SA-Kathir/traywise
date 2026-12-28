# ui-laws: visual design audit of Dot, Tint and Windows

Checked against the current build of `feature/qol-0.4.1` (b5796f2). Every tile kind at every size in three data sets (typical, on, off or unavailable) in Dot dark and light, Tint, Windows dark and light (75 boards); the four tab pages; Settings with each section open; setup; edit mode; gallery; pages overview; Wi-Fi join; mixer output list. Numbers are bounding boxes and computed styles in CSS pixels.

`ui-laws-fixes.css` holds the CSS fixes below, appended to the real build and checked in the bench before and after. It is written as overrides so it can be tried in one go. In the repo, edit the rules named here instead. It leaves Glass alone except for the rules marked "all looks".

Screens: `ui-laws-tint-windows.png`, `ui-laws-dot.png`, `ui-laws-pages.png`, `ui-laws-default-board.png` (before, after). Full contact sheets: `ui-laws-sheet-<look>-<size>.png`.

Bench limits: Tint and Windows use Inter, which is wider than Segoe, and stand-in icons. Text fit is only claimed for Dot, or where no font could fit.

## High

**1. Tint and Windows: the switch on the 2x2 Wi-Fi and Bluetooth tiles opens the page instead of switching.**
The details chevron sits on the switch: switch x 131 to 163, y 114 to 132; chevron button x 147 to 169, y 108 to 130. A click on the lit knob went to Connect and sent no `wifi_set_on`. In Dot the same click switches. The lit switch is also invisible: track and tile are both rgb(76,194,255) in Windows, so only a black blob shows; Tint is nearly the same.
Fix, liquid.css near `.tile-switch` (line 2270):
```css
.tile.size-2x2:has(.tile-switch) .tile-more { top: auto; bottom: 6px; }
:is(.look-liquid, .look-windows) .tile.on .tile-switch.on { background: var(--on-accent); }
:is(.look-liquid, .look-windows) .tile.on .tile-switch.on::before { background: var(--accent); }
```
Verified: the knob is now the hit target in all five looks and modes tested. Effort S. No decision needed.

**2. Tint and Windows: units are as big as the numbers, so stat tiles wrap and clip.**
`.stat-chip-value` sets 22 px (40 px on tall tiles) for the whole line, unit included. "18.5 GB" and "625 KB/s" become two lines; at 1x1 the text ends 1 px below the tile (348 against 347) where 12 px padding is meant. This is the font's fault only in part: 52 px of width cannot hold "625 KB/s" at 22 px in Segoe either, and Segoe's taller lines should make the clip worse (unverified). Dot already splits them, 20 and 12 px. The default board shows it on RAM (that one may just fit in real Segoe).
Fix, liquid.css `.stat-chip-value`: 12/14 px weight 400 on the line; `.num` 22/26 px weight 300, and 40 px at 2x2 and 4x2. Effort S. Restores the hierarchy the spec asks for.

## Medium

**3. Microphones says "On" on an unlit tile, next to Dark mode's "On" on a lit one.** On the default board, all looks. Lit means muted here, so the one tile that lights up in the bad case uses the same word as its neighbours that light up in the good case. Fix, audio-devices/Panel.tsx, the `detail`: "Live" instead of "On" (fits 1x1). S. Wording: owner's pick. The lit-when-muted choice itself is fine once the word stops clashing.

**4. Dot 2x1: names and states do not fit.** The text gets 88 px. "Microphones" ends 5.6 px from the tile's edge (12 meant). Cut off: Keep awake "Off · ta..." (176 px needed, on the default board), "Lock thi...", "Not avai...", "Can't ch...", "Nothing ...". "Refresh rate" breaks over two lines and crowds the number.
Fix: icon well 36 to 32 px and column gap 12 to 8 px at 2x1, which gives 96 px ("Microphones", "Lock this PC" and "Can't change" then fit); `white-space: nowrap` on the name when the tile shows a number. Shorter words: Keep awake "Off" at every size (keep-awake/Panel.tsx:46), "While plugged in" to "Plugged in", "Paused on battery" to "On battery", "Not available" to "Unavailable", "Nothing playing" to "No media" at 2x1. S. The well size is a small look change (the spec says 40, the code has 36).

**5. The default board is 9 rows; 6 fit.** Scroll height 764 in a 552 px window. A new user's first view cuts Now playing through its buttons and hides Clock and both Focus tiles, while the panel's height was chosen to fit 6 rows and the dots. Fix: a two-page default. Page 1: today's first four groups, then Clock 4x1 (exactly 6 rows; tested in Dot and Windows, no scrolling). Page 2: Now playing, Focus, Do not disturb. This also shows people that pages exist. `defaultBoard` in modules/index.ts and `pagesToShow` in HomeBoard.tsx. M. **Owner decides.**

**6. Settings cards sit off centre and the module groups read backwards.** Every closed card has 26 px above its text and 18 below in Dot (27 and 19 in Tint and Windows), five times over, also Lengths and Options in Focus. In Settings, Modules, each group name is 10 px under the previous group and 18 px above its own, so "System" looks like a footer of Sound.
Fix, liquid.css beside the `.setting` padding rules (all looks):
```css
section > .setting:first-child { padding-top: 2px; }
section > div > h2 { margin-top: 16px; }
section > div > h2 + .setting { padding-top: 2px; }
```
Measured after: 26 above, 10 below each group name; each closed card is 8 px shorter. S.

**7. Focus tile, idle: title and icon do not line up, and jump on start.** Dot 2x2: icon y 112 to 126, "Focus" 121 to 135, so 9 px low; running, both are 112 to 126. The gear picks up Dot's 32 px minimum button height. At 4x2 idle the icon also sits in a 36 px round well that vanishes when running (the 2x1 well rule wins over `.look-dot .pomo .tile-icon`). Tint and Windows are 2 px off. Running at 4x2, "round 2 of 4" ends 5.9 px from the edge.
Fix: `.tile.pomo .tile-title .tile-icon { align-self: center }`; in dot.css `.pomo .pomo-gear { min-height: 0; padding: 0 4px }`, `.tile.pomo .tile-title .tile-icon { width: auto; height: auto; background: none }`, `.pomo.size-4x2 .pomo-main { gap: 12px }`. S.

**8. Tint and Windows, Connect: networks you can join are pushed out of line.** The connected network's icon starts at x 33, the others at 43, their names at 58 and 65; rows are 33 and 45 px tall; "More Wi-Fi settings" is indented too. Button padding leaks into the row. In Dot the two links ("More Wi-Fi settings", "Pair a new device") shrink to their text, 191 px wide instead of 312, so the arrow floats mid-card.
Fix: `:is(.look-liquid, .look-windows) section > :is(button.net-row, .link-row) { width: calc(100% + 20px); margin-inline: -10px }`; `.look-dot section > .link-row { width: calc(100% + 16px); padding-inline: 8px }`. S.

**9. Volume 4x2: a muted app reads 0 with its slider full.** Discord, muted at 100: number 0, slider value 100. The main bar beside it goes to 0. The Sound page shows 100 and a full slider for the same app, with only the small speaker to say it is muted. Fix, volume-mixer/Panel.tsx:128: `value={app.muted ? 0 : app.volume} real={app.volume}`, as line 105 does for the main bar; the same in `Row`. The sliders there are also 129 px wide in a 143 px column, so they miss the numbers' right edge by 14 px: `.vol-app input[type="range"] { display: block; width: 100% }`. S. (bugs-ui 8 covers the muted level's behaviour; this is its display.)

**10. Displays page, Project.** The heading touches the refresh rates above it (0 px above, 8 below), because `.segmented + h2` no longer matches now that they are wrapped. In Dot the four choices are inset 3 px from everything else in the card. In Windows a grey track with square corners shows behind 12 px rounded buttons, in a look whose controls are 4 px.
Fix: `.display-row + h2 { margin-top: 16px }`; Dot `.segmented.project-grid { padding: 0 }`; Windows `.segmented.project-grid { background: none; border-radius: 0 }` and 4 px buttons. S.

**11. The picked choice is hard to see in two places.** Lit Keep awake 2x2 in Windows: the picked length differs from the others by 10% against 8% white and an accent line on an accent tile, so it is invisible; Tint is close to that. First-run look picker in Windows: the picked card is 10% against 8% grey plus a 2 px line at the bottom.
Fix: `:is(.look-liquid, .look-windows) .awake.on .awake-quick button.on { background: var(--on-accent); color: var(--accent); box-shadow: none }`; `.look-windows .looks button.on { box-shadow: inset 0 0 0 2px var(--accent) }`. S.

**12. Unavailable looks the same as off, in six wordings.** With the hardware missing, tiles are drawn at full strength like any "Off" tile and say "–", "N/A", "None", "Can't change", "No battery", "1 screen", and GPU "–%". A tap on Airplane or Hotspot does nothing. Only Project dims. Fix: an `unavailable` prop on `Tile` that dims icon and text (Dot's `text-disabled` token exists and is unused for this), and one word, "None" at 1x1, "Unavailable" wider; no unit after "–" (system-monitor/Panel.tsx, `props.unit`). S to M. The dimming is a look change.

## Low

- **Dot: shadows fall on the neighbour.** Each tile's `0 8px 24px` shadow is painted over the tile before it, so lit plates have a grey smudge along the right edge (244 down to 223 in dark; flat 244 with the fix). Hover drops the shadow altogether. Fix: `0 8px 16px -8px` on board tiles, and keep it on hover. S.
- **Dot 1x1 Output is "Head...".** The commonest output name. Two lines are allowed but one word cannot break. Fix: show "Head\u00ADphones" (soft hyphen, giving "Head-" over "phones"; tested). Add it to the text shown, not to the name: the headphone icon is chosen from the name. S.
- **Dot, three-digit speeds.** "112.5" MB/s ends 4 px from the edge at 1x1 and 2x2. Drop the decimal from 100 MB/s in `rate()`. S.
- **Clock 2x2, two faces, Dot:** "LOS ANGELES" runs to the tile's edge. `.clock.size-2x2 .clock-place .clock-label { max-width: 100% }` shortens it. S.
- **Output and Microphone 2x2 float in the middle** while the other titled 2x2 tiles start at the top, so titles in a row do not line up (Output's is about 30 px lower). `.tile-card.size-2x2 { justify-content: flex-start }`. S, look change.
- **Keep awake page, "Plugged in" is on two lines** in every look (Dot is accurate). Let the four buttons size to their words: `flex: 1 1 auto; white-space: nowrap`. S.
- **Wi-Fi password row.** The Cancel cross is centred on the name and field together, about 10 px above Join; Dot's field is 24 px beside a 32 px button. `form.net-row { align-items: flex-end }`, field and buttons 32 px. S.
- **"Quiet on disconnect" touches its (i).** The 6 px margin is lost to `.setting .icon { margin: 0 }`. `.setting-label .icon.info { margin-left: 6px }`. S.
- **Chevrons mean "has a page" only sometimes.** Output, Microphone, Power mode and Battery show one; Volume, Brightness, stats and Clock open a page without one. Either add it to the 2x2 and wider titles or drop it. Owner decides.
- **Windows: "Follows Windows' light or dark mode and its colours"** is wrong: the accent is always the default blue (#4CC2FF or #005FB8). Drop "and its colours". S.
- **Windows: more boxes than Windows has.** Header buttons, the mixer's five mute buttons and the gallery arrows all have a fill and border at rest. Windows 11's flyouts, as far as I know, leave such icon buttons bare until hover. `.look-windows .icon-button { background: transparent; border-color: transparent }`. S, not prototyped, owner decides.

## Drift from docs/design-system.md

- **Light theme:** 10 tokens differ, on purpose per the comment in dot.css ("Softer than white on black"), but the doc was not updated: bg-base #ECECE9 (doc #F4F4F2), bg-deep #E2E2DE (#EAEAE7), glass-tile 60/76/50% (72/88/60%), glass-float #F4F4F1/80 (#FAFAF8/74), its hover #FAFAF8/90 (#FFFFFF/90), text-primary and control-fill #1C1C1E (#0B0B0C), text-inverse #F4F4F2 (#FFFFFF). Update the doc.
- **Tokens in the doc but not the code:** icon-primary, icon-secondary, tile-on-fill, tile-on-text, accent-soft-bg, all of `--tw-space-*`. dot.css:1167 uses the missing `--tw-icon-secondary`, so that fill does nothing; no visible effect today because a later rule covers the running state.
- **Transparent Dot:** the doc says the cards' alpha follows the brightness; the code is solid (alpha 1).
- **Connected network and device icons** should be in the accent; they are plain.
- **Memory and Disk bars on the System page are red in Dot.** The doc keeps levels neutral and red rare. `.look-dot .meter i { background: var(--tw-control-fill) }`. Owner decides.
- **Icon well:** doc 40 px, code 36.

## Good, keep

- The board grid is exact: 76 px cells and 8 px gaps in every look, and 6 rows plus dots fit with no scrolling.
- Dot's hierarchy (Doto number, small unit, quiet overline) and its light mode hold up at every size. Its lit plate with one red dot is the clearest "on" state of the three looks.
- The gallery, pages overview, analogue clock and dials need no changes.
