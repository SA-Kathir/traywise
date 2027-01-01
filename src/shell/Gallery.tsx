import { Suspense, useState, type CSSProperties, type KeyboardEvent } from "react";
import { modules, tileModule, type Size, type TileProps } from "../modules";
import type { TileOption } from "./options";
import { pairOrDefault, READING_CHOICES } from "../modules/system-monitor/readings";
import type { Reading } from "../bindings";
import { Select } from "./Select";
import { useSettings } from "./SettingsContext";
import { Pending } from "./useLive";

// Segoe Fluent Icons glyphs.
const PREV = String.fromCodePoint(0xe76b);
const NEXT = String.fromCodePoint(0xe76c);

const CELL = 76;
const GAP = 8;
/** The room for a tile in the stage (px): the tray's width less the two arrows. */
const ROOM = 236;
/** The System monitor's tile of two readings: to people, just its wide sizes. */
const WIDE = "system-monitor/monitor";
const cells = (size: Size) => size.split("x").map(Number) as [w: number, h: number];
const px = (n: number) => n * CELL + (n - 1) * GAP;

/** The Add tiles and Change tray's picture book: the tile as it really looks (live, at its own size,
 *  shrunk only to fit), with arrows to swipe through everything it comes in. `current`: the one
 *  already on the board. `action` is the button's word. A tile with a choice (`taken`: what the
 *  board already has) has a dropdown for what it shows; the arrows then go through its sizes. The System
 *  monitor's wide sizes show two readings, so there it's one for the left and one for the right. */
export function Gallery({
  options: all,
  start,
  current: now,
  taken,
  readings,
  action,
  onPick,
}: {
  options: TileOption[];
  start: number;
  current?: number;
  taken?: Set<string>;
  /** What the two-reading tile being changed shows. */
  readings?: TileProps["readings"];
  action: string;
  onPick: (o: TileOption) => void;
}) {
  const { settings } = useSettings();
  const [at, setAt] = useState(start);
  const o = all[at];
  const free = (x: TileOption) => !taken?.has(x.id);
  // The one picked in the dropdown, kept while a wide size is shown.
  const [single, setSingle] = useState(() => (o.id !== WIDE ? o : all.find((x) => x.id !== WIDE && free(x)))?.id);
  const options = taken ? all.filter((x) => x.id === single || (x.id === WIDE && free(x))) : all;
  const i = options.indexOf(o);
  const current = now === undefined ? -1 : options.indexOf(all[now]);
  const choices = taken ? all.filter((x, j) => x.id !== WIDE && all.findIndex((y) => y.id === x.id) === j) : [];
  // Another choice at the same size if it comes in it, else at its first.
  const choose = (id: string) => {
    setSingle(id);
    setAt(Math.max(all.findIndex((x) => x.id === id && x.size === o.size), all.findIndex((x) => x.id === id)));
  };
  const two = o.id === WIDE;
  const [pair, setPair] = useState(pairOrDefault(readings, settings.monitorReadings));
  const same = i === current && (!two || pair.join() === pairOrDefault(readings, settings.monitorReadings).join());
  const [w, h] = cells(o.size);
  const { Tiles } = modules[tileModule(o.id)];
  const fit = Math.min(1, ROOM / px(w));
  const step = (by: number) => {
    const next = options[(i + by + options.length) % options.length];
    // Going wide keeps what was picked, on the left.
    const kept = single?.slice(single.indexOf("/") + 1) as Reading;
    if (next.id === WIDE && !two && READING_CHOICES.some(([id]) => id === kept) && !pair.includes(kept)) setPair([kept, pair[1]]);
    setAt(all.indexOf(next));
  };
  const keys = (e: KeyboardEvent) => {
    if (e.key === "ArrowLeft") step(-1);
    else if (e.key === "ArrowRight") step(1);
  };
  return (
    <div className="gallery" onKeyDown={keys}>
      <div className="gallery-stage">
        {options.length > 1 && (
          <button className="icon-button" aria-label="Previous" title="Previous" onClick={() => step(-1)}>
            {PREV}
          </button>
        )}
        <div className="gallery-fit" style={{ width: px(w) * fit, height: px(h) * fit }}>
          <div
            key={`${o.id}/${o.size}`}
            className="board gallery-board"
            style={{ "--fit": fit, gridTemplateColumns: `repeat(${w}, ${CELL}px)`, gridAutoRows: `${CELL}px` } as CSSProperties}
            inert
          >
            <div className="board-slot" style={{ gridArea: `1 / 1 / span ${h} / span ${w}` }}>
              <div className="board-tile">
                <Suspense fallback={<Pending />}>
                  <Tiles kind={o.id.slice(o.id.indexOf("/") + 1)} size={o.size} open={() => {}} readings={pair} />
                </Suspense>
              </div>
            </div>
          </div>
        </div>
        {options.length > 1 && (
          <button className="icon-button" aria-label="Next" title="Next" onClick={() => step(1)}>
            {NEXT}
          </button>
        )}
        {i === current && <span className="gallery-current">Current</span>}
      </div>
      {options.length > 1 && (
        <div className="gallery-dots" aria-hidden>
          {options.map((_, j) => (
            <i key={j} className={j === i ? "on" : undefined} />
          ))}
        </div>
      )}
      {!taken && <p className="gallery-name">{o.name}</p>}
      {!(taken && options.length === 1) && <p className="gallery-note">{[o.size.replace("x", "×"), o.note].filter(Boolean).join(" · ")}</p>}
      {taken && (
        <div className="gallery-selects">
          {two
            ? ([0, 1] as const).map((side) => (
                <Select
                  key={side}
                  label={side ? "Right" : "Left"}
                  choices={READING_CHOICES.map(([id, label]) => ({ id, label: id === "memory" ? "Memory" : label }))}
                  value={pair[side]}
                  onChange={(id) => setPair(side ? [pair[0], id as Reading] : [id as Reading, pair[1]])}
                />
              ))
            : single && (
                <Select
                  label={modules[tileModule(o.id)].choice!}
                  choices={choices.map((c) => ({ id: c.id, label: c.name, icon: c.icon, off: free(c) ? undefined : "Added" }))}
                  value={single}
                  onChange={choose}
                />
              )}
        </div>
      )}
      <button className="gallery-action" disabled={same} onClick={() => onPick(two ? { ...o, readings: pair } : o)}>
        {action}
      </button>
    </div>
  );
}
