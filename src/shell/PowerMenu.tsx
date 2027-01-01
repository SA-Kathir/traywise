import { useEffect, useState } from "react";
import { commands, type PowerAction } from "../bindings";
import { Tray } from "./AddTiles";
import { report } from "./report";

const glyph = String.fromCodePoint;
// Segoe Fluent Icons glyphs. `ask`: it closes your apps, so it takes a second click.
const ACTIONS: { id: PowerAction; label: string; icon: string; ask?: string }[] = [
  { id: "lock", label: "Lock", icon: glyph(0xe72e) },
  { id: "sleep", label: "Sleep", icon: glyph(0xe708) },
  { id: "screenOff", label: "Screen off", icon: glyph(0xe7f4) },
  { id: "signOut", label: "Sign out", icon: glyph(0xf3b1), ask: "Sign out now?" },
  { id: "restart", label: "Restart", icon: glyph(0xe777), ask: "Restart now?" },
  { id: "shutDown", label: "Shut down", icon: glyph(0xe7e8), ask: "Shut down now?" },
];
const CLOSE = glyph(0xe711);

/** What the header's power button opens: the PC's power options, and quitting Traywise. */
export function PowerMenu({ onClose }: { onClose: () => void }) {
  const [asking, setAsking] = useState<PowerAction | null>(null);
  // On PCs that sleep when their screen turns off, Sleep is all there is.
  const [screenOffSleeps, setScreenOffSleeps] = useState(true);
  useEffect(() => void commands.powerScreenOffSleeps().then(setScreenOffSleeps), []);
  return (
    <Tray title="Power" onClose={onClose} label="Power">
      <div className="power-menu">
        {ACTIONS.filter((a) => a.id !== "screenOff" || !screenOffSleeps).map((a) => (
          <button
            key={a.id}
            className={asking === a.id ? "primary" : ""}
            onClick={() => {
              if (a.ask && asking !== a.id) return setAsking(a.id);
              onClose();
              report(a.label, commands.powerAction(a.id));
            }}
          >
            <span className="icon" aria-hidden>
              {a.icon}
            </span>
            {asking === a.id ? a.ask : a.label}
          </button>
        ))}
        <button onClick={() => commands.quit()}>
          <span className="icon" aria-hidden>
            {CLOSE}
          </span>
          Quit Traywise
        </button>
      </div>
    </Tray>
  );
}
