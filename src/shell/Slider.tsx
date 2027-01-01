import { useCallback, useEffect, useRef, useState, type CSSProperties } from "react";

/** At most one change per frame (~60 a second) while a slider is dragged. */
const SEND_EVERY_MS = 16;

/** `onChange` at most once per frame; when it is called too soon, the latest value goes out once
 *  the frame is up, so the final position always lands. Shared by the sliders and the dials. */
export function useSend(onChange: (v: number) => void) {
  const lastSent = useRef(0);
  const pending = useRef<number | null>(null);
  const timer = useRef<number | undefined>(undefined);
  const change = useRef(onChange);
  change.current = onChange;

  useEffect(() => () => clearTimeout(timer.current), []);

  return useCallback((v: number) => {
    const wait = SEND_EVERY_MS - (performance.now() - lastSent.current);
    if (wait <= 0) {
      clearTimeout(timer.current); // it would send an older value after this one
      timer.current = undefined;
      lastSent.current = performance.now();
      change.current(v);
      return;
    }
    pending.current = v;
    timer.current ??= window.setTimeout(() => {
      timer.current = undefined;
      lastSent.current = performance.now();
      if (pending.current !== null) change.current(pending.current);
    }, wait);
  }, []);
}

/** How long a level that was asked for shows if Windows never reports it. */
const ASKED_MS = 600;

/** The level to show and to step from: what was last asked for (the setter), until Windows reports it;
 *  then Windows' own. So quick steps add up, and nothing jumps back while a slow monitor answers. */
export function useAsked(level: number) {
  const [asked, setAsked] = useState<number | null>(null);
  useEffect(() => {
    if (asked === null) return;
    if (asked === level) return setAsked(null);
    const t = setTimeout(() => setAsked(null), ASKED_MS);
    return () => clearTimeout(t);
  }, [asked, level]);
  return [asked ?? level, setAsked] as const;
}

/** A 0–100 slider that sends at most one change per frame while dragged (volume, brightness).
 *  `name` is read out as "<name> <what>"; `bare`: the slider alone, without its number; `real`: the level
 *  behind a muted 0. */
export function Slider({
  name,
  what = "volume",
  value,
  onChange,
  bare,
  real,
}: {
  name: string;
  what?: string;
  value: number;
  onChange: (v: number) => void;
  bare?: boolean;
  real?: number;
}) {
  // While dragging, show the thumb where the pointer is, not the slightly older value Windows echoes back.
  const [dragged, setDragged] = useState<number | null>(null);
  const dragging = useRef(false);
  const send = useSend(onChange);
  const [level, ask] = useAsked(value);

  const shown = dragged ?? level;
  const endDrag = () => {
    dragging.current = false;
    setDragged(null);
  };
  return (
    <>
      <input
        type="range"
        min={0}
        max={100}
        value={shown}
        style={{ "--fill": `${shown}%` } as CSSProperties}
        aria-label={`${name} ${what}`}
        onPointerDown={() => (dragging.current = true)}
        onPointerUp={endDrag}
        onPointerCancel={endDrag}
        onChange={(e) => {
          const picked = Number(e.target.value);
          // Muted, it shows 0: a key steps from the real level, not from there.
          const v = dragging.current || real === undefined ? picked : Math.max(0, Math.min(100, real + picked - shown));
          if (dragging.current) setDragged(v);
          ask(v);
          send(v);
        }}
      />
      {!bare && <span className="mixer-value">{shown}</span>}
    </>
  );
}
