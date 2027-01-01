import { commands, events, type FocusAction, type FocusPreset } from "../../bindings";
import { report } from "../../shell/report";
import { useLive } from "../../shell/useLive";
import { useNow } from "../../shell/useNow";

const pad = (n: number) => String(n).padStart(2, "0");

/** Seconds as "24:10" (minutes can pass 59: "90:00"). */
export function clock(seconds: number) {
  const s = Math.ceil(seconds);
  return `${pad(Math.floor(s / 60))}:${pad(s % 60)}`;
}

/** If the saved lengths are missing (a settings file edited by hand). */
export const FALLBACK: FocusPreset = { focus: 25, rest: 5 };
/** A saved length on a button: "25 min", or "25/5" when another one focuses as long. */
export const lengthName = (p: FocusPreset, all: FocusPreset[]) =>
  all.some((o) => o !== p && o.focus === p.focus) ? `${p.focus}/${p.rest}` : `${p.focus} min`;

export const start = (p: FocusPreset) => report("Focus", commands.focusStart(p.focus, p.rest));
export const control = (action: FocusAction) => report("Focus", commands.focusControl(action));

/** The state from Rust, and what the tiles and the page work out from it. `state` is null until it arrives. */
export function useCycle() {
  const state = useLive(commands.focusState, events.focusChanged);
  const timed = state?.phase != null;
  const running = timed && state.leftMs == null;
  const now = useNow(running);
  /** Seconds left in the phase. */
  const left = !timed ? 0 : state.leftMs != null ? state.leftMs / 1000 : Math.max(0, ((state.endsAt ?? now) - now) / 1000);
  const rest = state?.phase === "rest" || state?.phase === "longRest";
  const word = state?.phase === "longRest" ? "Long rest" : rest ? "Rest" : "In focus";
  return { state, timed, running, left, rest, word };
}
