import { commands, events, type KeepAwakeState, type Mode } from "../../bindings";
import { RING, Ring } from "../../shell/Ring";
import { Num, Tile } from "../../shell/Tile";
import { Pick, Row, SwitchRow } from "../../shell/Settings";
import { useSettings } from "../../shell/SettingsContext";
import { report } from "../../shell/report";
import { useLive } from "../../shell/useLive";
import { useNow } from "../../shell/useNow";
import type { TileProps } from "..";
import { status } from "./status";

// The tile's icon shows its state: a cup while keeping awake, a sleeping moon while not.
const AWAKE = String.fromCodePoint(0xec32);
const ASLEEP = String.fromCodePoint(0xec46);

/** When it keeps the PC awake. */
const WHEN = [
  { id: "on", label: "Always" },
  { id: "timer", label: "Timer" },
  { id: "whilePluggedIn", label: "Plugged in" },
  { id: "whileExternalDisplay", label: "Docked" },
] as const;

/** Timer lengths the − and + buttons step through, in minutes. */
const STEPS = [1, 5, 10, 15, 30, 45, 60, 90, 120, 180, 240, 360, 480, 720];

const setMode = (mode: Mode) => report("Keep awake", commands.keepAwakeSetMode(mode));

const useKeepAwake = () => useLive(commands.keepAwakeState, events.keepAwakeChanged);

/** Home tile: a click keeps the PC awake until turned off, or lets it sleep again. 2×2, as in the
 *  design: a ring of 24 dots that empties as a timer runs out, and 15 min, 1 hour and ∞ shortcuts. */
export function Tiles({ size, open }: TileProps) {
  const state = useKeepAwake();
  const now = useNow(state?.endsAt != null);
  if (!state) return null;
  const total = typeof state.mode === "object" ? state.mode.minutes * 60000 : null;
  // (Never more than the timer's length: `now` can be a second old when it starts.)
  const left = state.endsAt === null ? null : Math.min(total ?? Infinity, Math.max(0, state.endsAt - now));
  const toggle = () => setMode(state.mode === "off" ? "on" : "off");
  if (size !== "2x2") {
    const detail =
      left !== null && !state.batteryLow
        ? size === "1x1"
          ? clock(left)
          : `${clock(left)} left`
        : (condition(state, size === "1x1") ?? (state.active ? "On" : "Off"));
    return (
      <Tile size={size} icon={state.active ? AWAKE : ASLEEP} label="Keep awake" detail={detail} on={state.mode !== "off"} onToggle={toggle} onOpen={open} />
    );
  }
  // The ring: full while on (a timer's share left while timed), empty while off.
  const lit = state.mode === "off" ? 0 : left !== null && total ? Math.ceil((left / total) * RING) : RING;
  // Up to an hour in minutes ("42 min left"), then hours and minutes ("1:30 h left").
  const minutes = left === null ? 0 : Math.ceil(left / 60000);
  const big =
    left === null
      ? null
      : minutes <= 60
        ? [String(minutes), "min left"]
        : [`${Math.floor(minutes / 60)}:${String(minutes % 60).padStart(2, "0")}`, "h left"];
  return (
    <div className={`tile awake size-2x2${state.mode !== "off" ? " on" : ""}`}>
      <button className="tile-title" title="Details" onClick={open}>
        <span className="tile-icon" aria-hidden>
          {state.active ? AWAKE : ASLEEP}
        </span>
        <span className="tile-label">Keep awake</span>
      </button>
      <button className="awake-main" onClick={toggle} aria-pressed={state.mode !== "off"} title={state.mode === "off" ? "Keep awake" : "Let it sleep"}>
        <Ring lit={lit} />
        <span className={big && big[0].length > 4 ? "awake-state long" : "awake-state"}>
          {big ? (
            <>
              <Num text={big[0]} />
              <span className="tile-detail">{big[1]}</span>
            </>
          ) : (
            <span className="tile-label">{state.mode === "off" ? "Off" : state.active ? "On" : "Paused"}</span>
          )}
        </span>
      </button>
      <span className="tile-detail">
        {state.endsAt !== null && !state.batteryLow
          ? `Until ${new Date(state.endsAt).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" })}`
          : (condition(state) ?? (state.mode === "off" ? "Can sleep" : "Until you turn it off"))}
      </span>
      <span className="awake-quick">
        {QUICK.map(([label, mode]) => (
          <button
            key={label}
            className={JSON.stringify(state.mode) === JSON.stringify(mode) ? "on" : ""}
            onClick={() => setMode(mode)}
          >
            {label}
          </button>
        ))}
      </span>
    </div>
  );
}

/** The 2×2 tile's shortcuts. */
const QUICK: [string, Mode][] = [
  ["15m", { minutes: 15 }],
  ["1h", { minutes: 60 }],
  ["∞", "on"],
];

export default function Panel() {
  const state = useKeepAwake();
  const { settings, save } = useSettings();
  if (!state) return null;
  const { mode } = state;
  const on = mode !== "off";
  return (
    <>
      <SwitchRow
        label="Keep this PC awake"
        desc={on ? status(state) + (state.active && state.screenOffSleeps ? ", with the screen on" : "") : "Stops it going to sleep by itself"}
        checked={on}
        onChange={(on) => setMode(on ? "on" : "off")}
      />
      <Row label="When" stacked>
        <Pick<(typeof WHEN)[number]["id"] | "off">
          label="When"
          options={[...WHEN]}
          value={typeof mode === "object" ? "timer" : mode}
          onChange={(id) => setMode(id === "timer" ? { minutes: 30 } : id)}
        />
        {state.endsAt !== null && <Timer endsAt={state.endsAt} />}
      </Row>
      {/* What only matters while it's on. (A PC that sleeps with its screen off keeps that on anyway.) */}
      {on && !state.screenOffSleeps && (
        <SwitchRow
          label="Keep the screen on too"
          checked={state.display}
          onChange={(display) => report("Keep awake", commands.keepAwakeSetDisplay(display))}
        />
      )}
      {on && (
        <SwitchRow
          label="Pause on low battery"
          desc="At 20% or less"
          checked={settings.keepAwakeLowBattery}
          onChange={(keepAwakeLowBattery) => save({ ...settings, keepAwakeLowBattery })}
        />
      )}
    </>
  );
}

/** The time left, with − and + to change it. */
function Timer({ endsAt }: { endsAt: number }) {
  const left = Math.max(0, endsAt - useNow(true));
  function step(direction: 1 | -1) {
    const from = Math.ceil(left / 60000); // a minute not yet over still counts
    const next =
      direction === 1 ? (STEPS.find((s) => s > from) ?? STEPS[STEPS.length - 1]) : ([...STEPS].reverse().find((s) => s < from) ?? STEPS[0]);
    setMode({ minutes: next });
  }
  return (
    <div className="segmented timer">
      <button aria-label="Less time" title="Less time" onClick={() => step(-1)}>
        −
      </button>
      <span>
        <Num text={`${clock(left)} left`} />
      </span>
      <button aria-label="More time" title="More time" onClick={() => step(1)}>
        +
      </button>
    </div>
  );
}

/** What pauses it, or what the Plugged in and Docked modes go by, on the tile. Null in the other modes. */
function condition({ mode, active, batteryLow }: KeepAwakeState, tiny = false) {
  if (tiny && !active && (batteryLow || mode === "whilePluggedIn" || mode === "whileExternalDisplay")) return "Paused";
  if (batteryLow) return "Battery low";
  if (mode === "whilePluggedIn") return active ? (tiny ? "On" : "Plugged in") : "On battery";
  if (mode === "whileExternalDisplay") return active ? "Docked" : "Undocked";
  return null;
}

/** Milliseconds as "1:05:09" or "29:41". */
function clock(ms: number) {
  const total = Math.ceil(ms / 1000);
  const h = Math.floor(total / 3600);
  const m = Math.floor((total % 3600) / 60);
  const s = String(total % 60).padStart(2, "0");
  return h > 0 ? `${h}:${String(m).padStart(2, "0")}:${s}` : `${m}:${s}`;
}
