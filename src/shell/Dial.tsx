import { useCallback, useEffect, useRef, useState, type KeyboardEvent, type PointerEvent, type ReactNode, type RefObject } from "react";
import { useAsked, useSend } from "./Slider";
import { Num } from "./Tile";

// The volume and brightness dials: a 270° arc open at the bottom. 1×1 is a ring (hover: it slides
// up and shows − 55 % +); 2×2 is a big arc you drag. Scrolling over either changes the level. The
// Dot look draws the arc as dots, the others as a solid arc; the drag handle only shows on hover.

const START = 135;
const SWEEP = 270;
const R = 38;
const clamp = (v: number) => Math.max(0, Math.min(100, Math.round(v)));
const at = (deg: number): [number, number] => [50 + R * Math.cos((deg * Math.PI) / 180), 50 + R * Math.sin((deg * Math.PI) / 180)];

function Arc({ level, dots }: { level: number; dots: number }) {
  const [x1, y1] = at(START);
  const [x2, y2] = at(START + SWEEP);
  const d = `M${x1} ${y1}A${R} ${R} 0 1 1 ${x2} ${y2}`;
  const [tx, ty] = at(START + (SWEEP * level) / 100);
  const lead = Math.round((level / 100) * (dots - 1));
  return (
    <svg className="dial-arc" viewBox="0 0 100 100" aria-hidden>
      <g className="dial-solid">
        <path className="dial-track" d={d} pathLength={100} />
        {level > 0 && <path className="dial-fill" d={d} pathLength={100} strokeDasharray={`${level} 100`} />}
        {level > 0 && <circle className="dial-thumb" cx={tx} cy={ty} r={7} />}
      </g>
      <g className="dial-dots">
        {Array.from({ length: dots }, (_, i) => {
          const [x, y] = at(START + (SWEEP * i) / (dots - 1));
          const lit = level > 0 && i <= lead;
          return <circle key={i} cx={x} cy={y} className={lit ? (i === lead ? "lit lead" : "lit") : undefined} />;
        })}
      </g>
    </svg>
  );
}

/** Scrolling over `root`: one step per 50 px of wheel, and whatever it sits in doesn't scroll. Sideways scrolling is left alone, so swiping to another page works over these tiles. */
function useWheel(root: RefObject<HTMLElement | null>, level: number, send: (v: number) => void) {
  const now = useRef(level);
  now.current = level;
  const tick = useRef(0);
  useEffect(() => {
    const el = root.current!;
    // A wheel already scrolling the board carries on past the dial: it only takes one started over it.
    const board = el.closest(".scroll");
    let passing = -Infinity;
    const scrolled = () => (passing = performance.now());
    board?.addEventListener("scroll", scrolled);
    const wheel = (e: WheelEvent) => {
      if (performance.now() - passing < 250) return void scrolled();
      // A sideways swipe (or Shift + wheel) is the page's: it carries on to the pages' own scrolling.
      if (e.shiftKey || Math.abs(e.deltaX) > Math.abs(e.deltaY)) return;
      e.preventDefault();
      tick.current -= e.deltaY / 50;
      const step = Math.trunc(tick.current);
      if (step === 0) return;
      tick.current -= step;
      now.current = clamp(now.current + step);
      send(now.current);
    };
    el.addEventListener("wheel", wheel, { passive: false });
    return () => {
      el.removeEventListener("wheel", wheel);
      board?.removeEventListener("scroll", scrolled);
    };
  }, [root, send]);
}

const KEYS: Record<string, number> = { ArrowLeft: -1, ArrowDown: -1, ArrowRight: 1, ArrowUp: 1, PageDown: -10, PageUp: 10, Home: -100, End: 100 };

/** Makes a slider focusable and gives it its keys: arrows by 1, PageUp and PageDown by 10, Home and End to
 *  the ends. As in a drag, `dragged` holds the level until the key is let go. */
const keyboard = (level: number, setDragged: (v: number | null) => void, send: (v: number) => void) => ({
  tabIndex: 0,
  onKeyDown: (e: KeyboardEvent) => {
    // Leaves alone the button inside the dial and Ctrl+arrows, which turn the page.
    if (e.target !== e.currentTarget || e.ctrlKey || e.altKey || e.metaKey) return;
    const by = KEYS[e.key];
    if (!by) return;
    e.preventDefault();
    e.stopPropagation(); // PageUp and PageDown would turn the page too (Pages.tsx)
    const v = clamp(level + by);
    setDragged(v);
    send(v);
  },
  onKeyUp: () => setDragged(null),
  onBlur: () => setDragged(null),
});

/** Press-and-hold for a − or + button: one step at once, then repeating, faster and faster. Keyboard
 *  activation (a click with no pointer) steps once. `base` is the level to step from while not holding. */
function useHold(base: number, send: (v: number) => void) {
  const timer = useRef(0);
  const target = useRef(base);
  const holding = useRef(false);
  const stop = () => {
    clearTimeout(timer.current);
    holding.current = false;
  };
  useEffect(() => stop, []);
  const step = (by: number) => {
    target.current = clamp((holding.current ? target.current : base) + by);
    send(target.current);
  };
  return (by: number) => ({
    onPointerDown: () => {
      holding.current = true;
      target.current = base;
      step(by);
      let wait = 380;
      const tick = () => {
        step(by);
        wait = Math.max(60, wait * 0.8);
        timer.current = window.setTimeout(tick, wait);
      };
      timer.current = window.setTimeout(tick, wait);
    },
    onPointerUp: stop,
    onPointerCancel: stop,
    onPointerLeave: stop,
    onClick: (e: { detail: number }) => {
      if (e.detail === 0) step(by);
    },
  });
}

/** A volume or brightness tile at 1×1 or 2×2. `onToggle` (mute) is optional: without it, clicking
 *  the ring or the number opens the module's page, as the other tiles do. */
export function DialTile({
  size,
  noun,
  icon,
  level: reported,
  off,
  detail,
  onChange,
  onToggle,
  open,
}: {
  size: "1x1" | "2x2";
  noun: string;
  /** A Segoe Fluent Icons glyph (the crossed speaker when muted). */
  icon: ReactNode;
  level: number;
  off?: boolean;
  /** The device or screen, under the number at 2×2. */
  detail?: string;
  onChange: (v: number) => void;
  onToggle?: () => void;
  open?: () => void;
}) {
  const big = size === "2x2";
  // While dragging, the arc follows the pointer, not the slightly older value Windows echoes back.
  const [dragged, setDragged] = useState<number | null>(null);
  const out = useSend(onChange);
  const [level, ask] = useAsked(reported);
  const send = useCallback((v: number) => (ask(v), out(v)), [out, ask]);
  const shown = off ? 0 : (dragged ?? level);
  const root = useRef<HTMLDivElement>(null);
  useWheel(root, level, send);

  // The pointer's angle around the arc's centre; the gap at the bottom snaps to the nearer end.
  const pick = (e: PointerEvent<HTMLDivElement>) => {
    const r = e.currentTarget.getBoundingClientRect();
    const deg = (Math.atan2(e.clientY - r.top - r.height / 2, e.clientX - r.left - r.width / 2) * 180) / Math.PI;
    const rel = (deg - START + 720) % 360;
    const v = rel <= SWEEP ? (rel / SWEEP) * 100 : rel - SWEEP < (360 - SWEEP) / 2 ? 100 : 0;
    setDragged(clamp(v));
    send(clamp(v));
  };
  const hold = useHold(level, send);
  const text = off ? "Muted" : `${shown}%`;
  const label = off ? `${noun} muted (click to unmute)` : `${noun} ${shown}`;

  if (!big)
    return (
      <div ref={root} className={`tile dial size-1x1${off ? " off" : ""}`}>
        <button className="dial-ring" title={label} onClick={onToggle ?? open}>
          <Arc level={shown} dots={17} />
          <span className="dial-icon" aria-hidden>
            {icon}
          </span>
        </button>
        <div className="dial-row">
          <button className="dial-step" aria-label={`Lower ${noun}`} {...hold(-5)}>
            −
          </button>
          <span className="dial-value">{off ? text : <Num text={text} />}</span>
          <button className="dial-step" aria-label={`Raise ${noun}`} {...hold(5)}>
            +
          </button>
        </div>
      </div>
    );
  return (
    <div ref={root} className={`tile dial size-2x2${off ? " off" : ""}`}>
      <button className="tile-title" title="Details" onClick={open}>
        <span className="dial-icon icon" aria-hidden>
          {icon}
        </span>
        <span className="tile-label">{noun}</span>
      </button>
      <div
        className="dial-hit"
        role="slider"
        aria-label={noun}
        aria-valuemin={0}
        aria-valuemax={100}
        aria-valuenow={shown}
        {...keyboard(dragged ?? level, setDragged, send)}
        onPointerDown={(e) => {
          e.currentTarget.setPointerCapture(e.pointerId);
          pick(e);
        }}
        onPointerMove={(e) => e.currentTarget.hasPointerCapture(e.pointerId) && pick(e)}
        onPointerUp={() => setDragged(null)}
        onPointerCancel={() => setDragged(null)}
      >
        <Arc level={shown} dots={33} />
        <button className="dial-center" title={onToggle ? label : "Details"} onClick={onToggle ?? open} onPointerDown={(e) => e.stopPropagation()}>
          <span className="dial-big">{off ? <span className="dial-muted">Muted</span> : <Num text={String(shown)} />}</span>
        </button>
      </div>
      {detail && <span className="tile-detail">{detail}</span>}
    </div>
  );
}

export type FaderItem = {
  key: string | number;
  name: string;
  /** A Segoe Fluent Icons glyph or an app's icon image; clicking it mutes, if there's an `onToggle`. */
  icon: ReactNode;
  level: number;
  off?: boolean;
  onChange: (v: number) => void;
  onToggle?: () => void;
};

const FADER_DOTS = 13;

function Fader({ item, main }: { item: FaderItem; main: boolean }) {
  const [dragged, setDragged] = useState<number | null>(null);
  const out = useSend(item.onChange);
  const [level, ask] = useAsked(item.level);
  const send = useCallback((v: number) => (ask(v), out(v)), [out, ask]);
  const root = useRef<HTMLDivElement>(null);
  useWheel(root, level, send);
  const shown = item.off ? 0 : (dragged ?? level);
  const pick = (e: PointerEvent<HTMLDivElement>) => {
    const r = e.currentTarget.getBoundingClientRect();
    const v = clamp(((r.bottom - e.clientY) / r.height) * 100);
    setDragged(v);
    send(v);
  };
  const lit = Math.round((shown / 100) * FADER_DOTS);
  return (
    <div ref={root} className={`fader${main ? " main" : ""}${item.off ? " off" : ""}`} title={item.name}>
      <span className="fader-value">
        <Num text={String(shown)} />
      </span>
      <div
        className="fader-track"
        role="slider"
        aria-label={item.name}
        aria-valuemin={0}
        aria-valuemax={100}
        aria-valuenow={shown}
        {...keyboard(dragged ?? level, setDragged, send)}
        onPointerDown={(e) => {
          e.currentTarget.setPointerCapture(e.pointerId);
          pick(e);
        }}
        onPointerMove={(e) => e.currentTarget.hasPointerCapture(e.pointerId) && pick(e)}
        onPointerUp={() => setDragged(null)}
        onPointerCancel={() => setDragged(null)}
      >
        <div className="fader-fill" style={{ height: `${shown}%` }} />
        <div className="fader-dots">
          {Array.from({ length: FADER_DOTS }, (_, i) => (
            <i key={i} className={i < lit ? (i === lit - 1 ? "lit lead" : "lit") : undefined} />
          ))}
        </div>
      </div>
      {item.onToggle ? (
        <button className="fader-icon" aria-label={`Mute ${item.name}`} onClick={item.onToggle}>
          {item.icon}
        </button>
      ) : (
        <span className="fader-icon" aria-hidden>
          {item.icon}
        </span>
      )}
    </div>
  );
}

/** A 2×2 tile of two or three faders, one per audio app or screen; the first is outlined as the main one. */
export function FaderTile({ items }: { items: FaderItem[] }) {
  return (
    <div className="tile dial faders size-2x2">
      {items.map((item, i) => (
        <Fader key={item.key} item={item} main={i === 0} />
      ))}
    </div>
  );
}
