import { Suspense, useState, type CSSProperties, type KeyboardEvent } from "react";
import { modules, tileModule, type Size, type TileProps } from "../modules";
import type { TileOption } from "./options";
import { cycle, pairOrDefault, READING_CHOICES } from "../modules/system-monitor/readings";
import { useSettings } from "./SettingsContext";
import { Pending } from "./useLive";

// Segoe Fluent Icons glyphs.
const PREV = String.fromCodePoint(0xe76b);
const NEXT = String.fromCodePoint(0xe76c);

const CELL = 76;
const GAP = 8;
/** The room for a tile in the stage (px): the tray's width less the two arrows. */
const ROOM = 236;
const cells = (size: Size) => size.split("x").map(Number) as [w: number, h: number];
const px = (n: number) => n * CELL + (n - 1) * GAP;

/** The Add tiles and Change tray's picture book: the tile as it really looks (live, at its own size,
 *  shrunk only to fit), with arrows to swipe through everything it comes in. `current`: the one
 *  already on the board. `action` is the button's word. A tile with a choice (`taken` is given) also lists what
 *  it can show, with what the board already has (`taken`) dimmed; the arrows then go through its sizes. */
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
  const options = taken ? all.filter((x) => x.id === o.id) : all;
  const i = options.indexOf(o);
  const current = now === undefined ? -1 : options.indexOf(all[now]);
  const setI = (i: number) => setAt(all.indexOf(options[i]));
  const choices = taken ? all.filter((x, j) => all.findIndex((y) => y.id === x.id) === j) : [];
  // Another choice at the same size if it comes in it, else at its first.
  const choose = (id: string) => setAt(Math.max(all.findIndex((x) => x.id === id && x.size === o.size), all.findIndex((x) => x.id === id)));
  const two = o.id === "system-monitor/monitor";
  const [pair, setPair] = useState(pairOrDefault(readings, settings.monitorReadings));
  const same = i === current && (!two || pair.join() === pairOrDefault(readings, settings.monitorReadings).join());
  const [w, h] = cells(o.size);
  const { Tiles } = modules[tileModule(o.id)];
  const fit = Math.min(1, ROOM / px(w));
  const step = (by: number) => setI((i + by + options.length) % options.length);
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
      {choices.length > 0 && (
        <div className="gallery-choices" role="radiogroup" aria-label="What it shows">
          {choices.map((c) => (
            <button
              key={c.id}
              role="radio"
              aria-checked={c.id === o.id}
              className={c.id === o.id ? "on" : ""}
              disabled={taken!.has(c.id)}
              title={taken!.has(c.id) ? `${c.name}: already on your board` : c.name}
              onClick={() => choose(c.id)}
            >
              {c.name}
            </button>
          ))}
        </div>
      )}
      {two && (
        <div className="gallery-two">
          {([0, 1] as const).map((side) => (
            <button key={side} title="Click for the next one" onClick={() => setPair(cycle(pair, side))}>
              {side ? "Right" : "Left"}: {READING_CHOICES.find(([id]) => id === pair[side])![1]}
            </button>
          ))}
        </div>
      )}
      <button className="gallery-action" disabled={same} onClick={() => onPick(two ? { ...o, readings: pair } : o)}>
        {action}
      </button>
    </div>
  );
}
