import { useEffect } from "react";
import { commands, events } from "../../bindings";
import { Tile } from "../../shell/Tile";
import { report } from "../../shell/report";
import { useLive } from "../../shell/useLive";
import type { TileProps } from "..";

// Segoe Fluent Icons glyphs.
// Each tile's icon shows its state: a moon or a sun, the desktop or a crossed-out eye.
const MOON = String.fromCodePoint(0xe708);
const SUN = String.fromCodePoint(0xe706);
const DESKTOP = String.fromCodePoint(0xe7f4);
const HIDDEN = String.fromCodePoint(0xed1a);
const LOCK = String.fromCodePoint(0xe72e);
const AIRPLANE = String.fromCodePoint(0xe709);
const HOTSPOT = String.fromCodePoint(0xe704); // "Mobile hotspot"

/** Home tiles: dark mode, desktop icons, lock, airplane mode, hotspot. They have no page of their own. */
export default function Tiles({ kind, size }: TileProps) {
  const state = useLive(commands.quickTogglesState, events.quickTogglesChanged);
  // Rust only reads these two (slow) for a board that shows them: one just added, or in the gallery, asks.
  const connectivity = kind === "airplane" || kind === "hotspot";
  useEffect(() => {
    if (connectivity) commands.quickTogglesConnectivity();
  }, [connectivity]);
  if (!state) return null;
  if (kind === "dark")
    return (
      <Tile
        size={size}
        icon={state.dark ? MOON : SUN}
        label="Dark mode"
        detail={state.dark ? "On" : "Off"}
        on={state.dark}
        onToggle={() => report("Dark mode", commands.quickTogglesSetDark(!state.dark))}
      />
    );
  if (kind === "icons")
    return (
      <Tile
        size={size}
        icon={state.desktopIcons ? DESKTOP : HIDDEN}
        label="Desktop icons"
        detail={state.desktopIcons ? "Shown" : "Hidden"}
        on={state.desktopIcons}
        onToggle={() => report("Desktop icons", commands.quickTogglesSetDesktopIcons(!state.desktopIcons))}
      />
    );
  // The next two come a moment after the rest (Windows makes them wait) and may not exist on this PC.
  if (connectivity) {
    const air = kind === "airplane";
    const on = air ? state.airplane : state.hotspot;
    const label = air ? "Airplane mode" : "Mobile hotspot";
    return (
      <Tile
        size={size}
        icon={air ? AIRPLANE : HOTSPOT}
        label={label}
        detail={on === null ? "–" : on ? "On" : "Off"}
        on={on === true}
        onToggle={on === null ? undefined : () => report(label, air ? commands.quickTogglesSetAirplane(!on) : commands.quickTogglesSetHotspot(!on))}
      />
    );
  }
  return (
    <Tile
      size={size}
      icon={LOCK}
      label="Lock"
      detail={size === "1x1" ? "Lock" : "This PC"}
      onToggle={() => report("Lock", commands.quickTogglesLock())}
    />
  );
}
