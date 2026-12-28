# Glass look: why it reads as "ugly", and what fixes it (glass-critic)

Method: the real built UI on the bench, Glass on bloom / light / dark / busy, Soft and Vivid, Blurred and Clear, blue plus amber, violet, green and red, against Dot, Tint and Windows. Contrast is the WCAG ratio of the text colour against the pixel behind it (text hidden, screenshot sampled). The wallpaper blur is simulated, so treat ratios as close, not exact. A prototype was built in `scratchpad/review/glass-critic/proto/` (only `src/shell/glass.css` and `glass-widgets.css` changed; the repository is untouched) and measured the same way.

Pictures: `glass-critic-before-after.png` (top now, bottom prototype), `-soft-walls`, `-vivid-walls`, `-four-looks`, `-pages`, `-settings-edit`, `-states`, `-edges-125pct`, `-edges-200pct`, `-on-options` (two "on" styles), `-proto-pages`.

## The short version

Glass has almost no material: a 20 % panel tint and a 36 % tile tint, both the same near-black. So there is little for the eye to separate tiles from panel, or on from off, and outlines, lips and gradients were added to do that job. The result is a wireframe on dark desktops and grey fog on bright ones.

| Measured (Soft, Blurred) | bloom | light | dark | busy | prototype, worst wall |
|---|---|---|---|---|---|
| Panel title | 16.0 | **1.7** | 18.0 | **1.8** | 8.2 |
| Off tile name | 15.5 | **3.7** | 17.9 | **3.8** | 6.4 |
| On tile name | 8.2 | **2.3** | 9.6 | **2.4** | 8.3 |
| On tile detail | 5.2 | **1.8** | 6.1 | **1.8** | 5.1 |
| Header icons | 6.5 | **1.6** | 14.0 | **1.7** | 6.2 |
| On fill against off fill | **1.01** | **1.04** | **1.10** | **1.00** | 3.3 |
| Off tile against panel | 1.14 | 2.20 | **1.01** | 2.14 | 1.25 |

Text needs 4.5. A ratio of 1.0 means the two surfaces are equally light.

## Causes, ranked by how much they contribute

### 1. The panel has no body, so bright desktops turn it to fog (high)
- Evidence: table above. On a light wallpaper the title is 1.7:1 and the "Done" button in edit mode is about 1.1:1, close to invisible (`-settings-edit`, bottom row).
- Cause: `glass.css:11` frost `rgb(14 17 22 / 0.2)`, fixed. Clear mode does adapt (`glass.css:436`) and passes on the same walls (title 9.1). Blurred already receives the same `--backdrop` number at every open (`panel.rs:246`, `framed` is false for Glass; `App.tsx:119`) and ignores it.
- Fix: `--tw-glass-frost: rgb(20 23 29 / calc(0.46 + var(--backdrop, 0.5) * 0.34))`. No new Rust and no new sampling.
- Effort S. Look change: owner decides. History: an adaptive tint existed for part of 2026-11-08 (014d83e, 0.4 + 0.25) and went when the tiles turned dark (aa54e2e). The commit gives no reason for dropping it.

### 2. On and off are the same tile (high)
- Evidence: on against off fill is 1.00 to 1.10 on every wall, in Vivid too (1.02 to 1.06). The signal is also backwards: an on tile's text is dimmer than an off tile's (8.2 against 15.5 on bloom), so switched-on things look disabled. The other three looks fill the tile and can be read at a glance (`-four-looks`).
- Cause: `glass.css:128-149`, a 15 % to 8 % tint over the same slab, with accent-coloured text.
- Fix, two options, both rendered in `-on-options`:
  - **A, tinted glass (my pick for Soft):** fill `color-mix(in srgb, var(--tw-glass-blue) 42%, transparent)`, flat, no slab under it, text #F7F8FA, detail white 80 %. Sampled on bloom and light: name 5.5 to 7.6, detail 4.4 to 5.9. It still looks like glass. Computed (not rendered) for the other accents on the light wall: name violet 6.0, red 5.9, green 4.5, amber 4.3, so amber needs a slightly weaker fill, about 38 %.
  - **B, solid (Vivid):** fill `color-mix(in srgb, var(--tw-glass-accent) 92%, transparent)`, text `--on-accent` #0B1626. Name 8.3 or better, on against off 3.3 to 6.9. Louder when many tiles are on.
- History: tints from 3 % to 52 % were tried, always with accent-coloured text. White text on a tint, and a solid fill with dark text, were not. 03354ad (34 % to 20 %) is the nearest to A and was replaced the same day.
- Effort M (Focus and Keep awake 2x2 contents need checking in each state). Owner decides.

### 3. Everything is outlined, often twice (high)
- Evidence: panel, tiles, cards, tabs, buttons, page dots and segments each carry a diagonal grey gradient rim, a blurred inner lip, or both. On dark desktops a tile differs from the panel by 1.01, so the outline is the only thing drawn. The white lip at 50 % also sits close to the owner's "no white specular highlights" rule.
- Cause: `glass.css:92-123`, `155-163`, `396-401`, `408-414`, `439-474`, `491-516`.
- Fix: one edge for everything, `box-shadow: inset 0 0 0 1px rgb(255 255 255 / 0.08)`. No gradient, no lip, no `::after`. Buttons get a fill (white 10 %, hover 16 %) and no edge.
- Effort M. Owner decides.

### 4. Tiles are darker than the panel, so they read as holes (medium)
- Evidence: off tile against panel 1.01 on dark, 1.14 on bloom; on light they are mid-grey blocks. A dark layer cannot separate from an already dark desktop.
- Fix: `--tw-glass-slab: rgb(255 255 255 / 0.09)`, hover `/ 0.14`. Prototype: 1.25 to 1.39 on all four walls.
- **History, so the owner can judge:** a 7 % white tile was tried twice on 2026-11-08 and swapped for dark tiles (27f8118, aa54e2e). The second commit says "now that the blur really draws", so the light version was probably judged without a working blur (my inference). It also sat on a 40 % panel, not 46 to 80 %. If the answer is still no, keep dark tiles and take causes 1, 2, 3 and 5; dark desktops will then still lean on the outline.
- Effort S once cause 1 is in.

### 5. The panel's rim is drawn inside its own edge (medium, a defect)
- Evidence: `-edges-125pct` and `-edges-200pct`. The fill ends at 16 px and the rim starts at 17.5 px, so a strip of panel shows outside the line and it reads as a double border. At 200 % the line is also uneven: 2 device px at the top and left, 4 at the right and bottom. At the owner's 125 % it smears over 3 px.
- Cause: `glass.css:391-394` (`inset: 17.5px; border-radius: 30.5px`) with `padding: 1.5px`. These are left from the black outline that 02785c3 removed.
- Fix: delete that rule and the gradient; use `inset: 16px; border-radius: 32px; box-shadow: inset 0 0 0 1px rgb(255 255 255 / 0.16)`.
- Effort S. A bug fix.

### 6. Corners do not nest (medium)
- Evidence, measured: panel 32, tiles 16 px inside it at 24 (concentric would be 16); tab bar on the same margin at 14; tab 12; segmented control 12 with 12 inside it at 2 px. A 76 px tile at 24 looks like a blob and needed extra padding rules (`glass.css:361-373`).
- Fix: panel 32, tiles, cards and tab bar 18, tab 15, segmented 10, segment 8, buttons 10. 18 is the base radius in `liquid.css`, so the padding overrides can go.
- Effort S. Owner decides.

### 7. The header buttons are ovals (medium, a defect)
- Evidence: 29 x 25 px with `border-radius: 50%` (`glass.css:182`; padding 6 x 8 from `liquid.css:623`). Visible in every Glass screenshot. They also carry a hard drop shadow (`glass.css:408-414`) that nothing else has in Soft, and so do the media buttons.
- Fix: `display: grid; place-items: center; width: 28px; height: 28px; padding: 0`, white 10 % fill, no shadow. The board moves down 3 px; six rows and the page dots still fit (board ends at 614, dots start at 634).
- Effort S.

### 8. The accent means too many things (medium)
- Evidence: accent marks on, selected tab, selected segment, hover ring, slider fill, chart line, edit dashes and link text. Hovering an off tile gives it an accent ring (`-states`, Soft). In Vivid the "on" state is also an accent ring (from the CSS; hover was not captured in Vivid).
- Fix: accent only for on, values and the one primary button. Selected tab and segment: white 20 % fill, white icon. Hover: a lighter fill, no ring. Delete `glass.css:308-326` and `579-603`.
- Effort S. Owner decides: the hover ring was added on purpose in 019111f and 20b5bb2 because a dimming fill was hard to see. This one lightens instead.

### 9. Cards are cut off square inside the round corner (low, a defect)
- Evidence: `-edges-200pct`, top right. On pages that scroll, the last card stops in a straight line 4 px above the panel's edge and its corner crosses the rim.
- Fix: on the page scroller, `margin-bottom: -12px; padding-bottom: 20px; border-radius: 0 0 32px 32px`. Works in the prototype in Blurred; Clear was not checked on scrolling pages.
- Effort S.

### 10. Edit mode draws four lines in every 8 px gap (low)
- Evidence: `-settings-edit`: each tile has its rim plus a dashed accent outline 2 px outside it.
- Fix: `outline: 1px dashed rgb(255 255 255 / 0.35); outline-offset: -1px`, so the dashes replace the edge. Badges solid #F7F8FA with dark glyphs.
- Effort S.

### 11. The stylesheet fights itself (medium for upkeep; it causes 3, 5 and 7)
- `section, .tile, .stats` is styled at line 92 and again at 396, which drops the first one's glow; `.icon-button` at 182 and 408; `html::after` at 49, 64 and 391.
- The same masked-gradient block is pasted 6 times and the same lip shadow 13 times. Focus needs `html .panel.look-glass` (`glass-widgets.css:182-200`) only to undo `liquid.css`'s filled-tile rules.
- Comments and `docs/design-system.md` still describe removed things ("a dark 1.5 px outline", "a deep drop shadow", "no accent rim" next to an accent hover ring).
- The prototype is 590 lines against 857 for the two files (gzip 5.8 kB against 7.1 kB), with no masks.
- Effort M, done together with the above.

## Keep
- Clear mode's legibility: it adapts, and the names of off tiles pass everywhere.
- The soft accent set, the smooth dials, battery and line clock, and the white slider knob.
- The panel's own drop shadow and the dark Add tiles tray.

## Not judged
- "23 %" and "18.5 GB" wrap on 1x1 tiles here in Tint, Windows and Glass alike. The bench font is wider than Segoe, so check on Windows.
- Real Windows blur, Energy saver's solid panel, and pressed states beyond a capture.

## Direction

One sheet of smoked glass, with quiet lighter panes set into it. The panel does the work: it is dark enough to hold white text on any desktop and still lets colour through on dark and colourful ones. Tiles are a step lighter than the panel, all with the same faint edge and the same corner. Nothing glows, shines or is outlined to be noticed. Colour appears only where something is on or has a value, as a filled pane, so the board can be read from across the desk. Soft tints that pane and Vivid fills it. Clear is the same tiles without the sheet.

## Tokens

| Token | Now | Proposed |
|---|---|---|
| Panel tint | #0E1116 at 20 %, fixed | `rgb(20 23 29 / calc(0.46 + var(--backdrop, 0.5) * 0.34))` |
| Tile fill | #0E1116 at 36 % | white 9 %, hover 14 % |
| Tile fill, Clear | #0E1116 at 50 % + brightness x 30 % | `rgb(28 31 38 / calc(0.58 + var(--backdrop, 0.5) * 0.24))` |
| Tile on, Soft | deep accent 15 % to 8 % over the tile | deep accent 42 % (amber about 38 %), flat |
| Tile on, Vivid | deep accent 9 % to 3 %, 2 px gradient ring | soft accent 92 %, solid |
| Text on a lit tile | accent | Soft: #F7F8FA, detail white 80 %. Vivid: #0B1626, detail 75 % |
| Selected tab or segment | same as a lit tile | white 20 %, text #F7F8FA |
| Well | black 22 % | black 20 % |
| Edge, tiles | gradient 55 / 10 / 5 / 28 % plus lip | 1 px white 8 % |
| Edge, panel | 1.5 px gradient, 1.5 px inside | 1 px white 16 %, on the edge |
| Radius | 32 / 24 / 14 / 12 / 12 | panel 32, tile, card and tab bar 18, tab 15, button 10, segmented 10, segment 8 |
| Shadow | panel; header and media buttons; every tile in Vivid | panel only, unchanged |
| Text | #F7F8FA, 78 %, 62 % | unchanged |

Note: the prototype build uses solid fills in both styles (Soft the soft accent, Vivid the deep one, whose detail text is only 3.8:1). Option A was added on top as extra CSS for `-on-options`. The table is the recommendation, not a copy of the prototype.

Suggested order: 5, 7 and 9 as bug fixes; then 1; then show the owner 2 and 4 side by side; then 3, 6, 8 and 10 as one clean-up that also settles 11.
