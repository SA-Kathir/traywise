import { useEffect, useRef } from "react";
import { type Drop, makeDrop } from "./drop";

export type Tab = { id: string; name: string; icon: string };

/** The category bar. `liquid` (the Glass look): the lit tab lifts into a drop of clear glass that can be
 *  dragged along the bar, through the pages (drop.ts); at rest it is the same plain bar as in every look.
 *  `onPick` also gets which side the new tab is on: 1 to the right of the last, -1 to its left. */
export function Tabs({ tabs, value, onPick, liquid }: { tabs: Tab[]; value: string; onPick: (id: string, side: number) => void; liquid: boolean }) {
  const nav = useRef<HTMLElement>(null);
  const drop = useRef<Drop | null>(null);
  const pick = useRef<(i: number) => void>(() => {});
  // The last one asked for, which `value` only becomes once its page is ready.
  const asked = useRef(value);
  useEffect(() => {
    asked.current = value;
  }, [value]);
  pick.current = (i) => {
    const from = tabs.findIndex((t) => t.id === asked.current);
    if (i === from) return;
    asked.current = tabs[i].id;
    onPick(tabs[i].id, Math.sign(i - from));
  };

  // Made anew when the tabs change (a module switched on or off), since it holds a copy of them.
  const ids = tabs.map((t) => t.id).join();
  useEffect(() => {
    if (!liquid || !nav.current) return;
    const made = makeDrop(nav.current, (i) => pick.current(i));
    drop.current = made;
    return () => {
      drop.current = null;
      made.remove();
    };
  }, [liquid, ids]);
  // The page changed: a drop that was waiting for its tab to light up can go.
  useEffect(() => drop.current?.settle(), [value]);

  return (
    <nav ref={nav} className="tabs" aria-label="Categories">
      <div className="tabs-row">
        {tabs.map((t, i) => (
          <button
            key={t.id}
            className={value === t.id ? "on" : ""}
            aria-current={value === t.id ? "page" : undefined}
            aria-label={t.name}
            title={t.name}
            onClick={() => pick.current(i)}
          >
            {t.icon}
          </button>
        ))}
      </div>
    </nav>
  );
}
