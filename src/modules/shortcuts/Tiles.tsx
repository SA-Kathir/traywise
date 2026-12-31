import { commands, type SettingsPage } from "../../bindings";
import type { TileProps } from "..";
import { PAGES } from "./pages";

// Segoe Fluent "Open in new window".
const LEAVES = String.fromCodePoint(0xe8a7);

/** Home tiles: each opens its page of Windows Settings. The arrow in the corner says it leaves Traywise. */
export default function Tiles({ kind }: TileProps) {
  const page = PAGES[kind as SettingsPage];
  if (!page) return null;
  return (
    <div className="tile size-1x1 leaves">
      <button className="tile-main" title={`Open ${page.name} in Windows Settings`} onClick={() => commands.openSettings(kind as SettingsPage)}>
        <span className="tile-icon" aria-hidden>
          {page.icon}
        </span>
        <span className="tile-detail">{page.short ?? page.name}</span>
        <span className="icon tile-leaves" aria-hidden>
          {LEAVES}
        </span>
      </button>
    </div>
  );
}
