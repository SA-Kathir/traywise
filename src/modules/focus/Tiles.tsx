import { useEffect, useRef, useState } from "react";
import { commands, type FocusMode, type FocusPreset } from "../../bindings";
import { Num, Tile } from "../../shell/Tile";
import { report } from "../../shell/report";
import { useSettings } from "../../shell/SettingsContext";
import type { TileProps } from "..";
import { clock, control, start, useCycle } from "./cycle";
import { Arc, Hourglass } from "./Gauges";

// Segoe Fluent Icons glyphs.
const TARGET = String.fromCodePoint(0xe1d2);
const BELL_OFF = String.fromCodePoint(0xe7ed);
const PAUSE = String.fromCodePoint(0xe769);
const PLAY = String.fromCodePoint(0xe768);
const NEXT = String.fromCodePoint(0xe893);
const STOP = String.fromCodePoint(0xe71a);
const GEAR = String.fromCodePoint(0xe713);

const FALLBACK: FocusPreset = { focus: 25, rest: 5 };

/** Two tiles: Focus is a Pomodoro-style cycle (focus and rest rounds that can switch Do not disturb
 *  on while they run); Do not disturb is a plain on/off switch that never affects the cycle. Both
 *  show changes made in Windows too. */
export default function Tiles({ kind, size, open }: TileProps) {
  const { state, timed, running, left, rest, word } = useCycle();
  const { settings } = useSettings();
  // The hourglass is turned over each time the phase changes (a skip included), not when it first appears.
  const phaseKey = state?.phase ? `${state.phase}${state.round}` : null;
  const lastKey = useRef(phaseKey);
  const [turns, setTurns] = useState(0);
  useEffect(() => {
    if (phaseKey && lastKey.current && phaseKey !== lastKey.current) setTurns((n) => n + 1);
    lastKey.current = phaseKey;
  }, [phaseKey]);
  if (!state) return null;

  if (!state.available)
    return <Tile size={size} icon={kind === "dnd" ? BELL_OFF : TARGET} label={kind === "dnd" ? "Do not disturb" : "Focus"} detail={size === "1x1" ? "N/A" : "Unavailable"} onOpen={open} />;

  if (kind === "dnd") {
    const set = (mode: FocusMode) => report("Do not disturb", commands.focusSet(mode));
    return <Tile size={size} icon={BELL_OFF} label="Do not disturb" detail={state.on ? "On" : "Off"} on={state.on} onToggle={() => set(state.on ? "off" : "on")} onOpen={open} />;
  }

  const preset = settings.focusPresets[0] ?? FALLBACK;
  // A tap on the tile starts the first preset, or pauses or resumes.
  const toggle = () => (timed ? control(running ? "pause" : "resume") : start(preset));

  const total = (state.minutes ?? 0) * 60;

  if (size !== "2x2" && size !== "4x2") {
    // 1×1 has room for minutes only: "24m".
    const detail = !timed ? "Off" : !running ? "Paused" : size === "1x1" ? `${Math.ceil(left / 60)}m` : `${clock(left)} ${rest ? "rest" : "left"}`;
    return <Tile size={size} icon={TARGET} label="Focus" detail={detail} on={timed} onToggle={toggle} onOpen={open} />;
  }

  // Arc: focus empties it from the right, a rest refills it from the left.
  const lit = !timed ? 0 : Math.ceil((rest ? 1 - left / total : left / total) * 19);
  const time = clock(left);
  const glass = settings.focusStyle === "hourglass";
  const round = state.round ?? 0;
  const gfx = glass ? <Hourglass key={turns} turned={turns > 0} elapsed={total - left} total={total || 1} off={!timed} /> : <Arc lit={lit} />;
  const gear = (
    <button className="glyph pomo-gear" aria-label="Set up" title="Set up lengths and options" onClick={open}>
      {GEAR}
    </button>
  );
  if (size === "4x2") {
    // Left: the arc or hourglass, with the countdown under it while a cycle runs. Right: the saved
    // lengths to start (idle) or the phase and its controls (running), and the four rounds.
    const presets = settings.focusPresets.slice(0, 2);
    const rounds = (
      <span className="pomo-rounds" role="img" aria-label={timed ? `Round ${round} of 4` : "Four rounds"}>
        {[1, 2, 3, 4].map((r) => (
          <i key={r} className={timed ? (r < round ? "done" : r === round ? "cur" : undefined) : undefined} />
        ))}
      </span>
    );
    return (
      <div className={`tile pomo size-4x2 ${glass ? "glass" : "arc"}${timed ? " on" : ""}${rest ? " rest" : ""}`}>
        <span className="tile-title">
          <span className="tile-icon" aria-hidden>
            {TARGET}
          </span>
          <span className="tile-label">Focus</span>
          {!timed && gear}
        </span>
        <span className="pomo-body">
          <button className="pomo-main" onClick={toggle} title={timed ? (running ? "Pause" : "Resume") : `Start ${preset.focus} focus, ${preset.rest} rest`}>
            <span className="pomo-gfx">
              {gfx}
              {!timed && (
                <span className="pomo-play glyph" aria-hidden>
                  {PLAY}
                </span>
              )}
            </span>
            {timed && (
              <span className="pomo-read">
                <Num text={time} />
              </span>
            )}
          </button>
          <span className="pomo-side">
            {timed ? (
              <>
                <span className="tile-detail">{running ? word : `${word} · paused`}</span>
                {rounds}
                <span className="pomo-keys">
                  <button className="glyph" aria-label={running ? "Pause" : "Resume"} title={running ? "Pause" : "Resume"} onClick={toggle}>
                    {running ? PAUSE : PLAY}
                  </button>
                  <button className="glyph" aria-label="Next phase" title="Skip to the next phase" onClick={() => control("skip")}>
                    {NEXT}
                  </button>
                  <button className="glyph" aria-label="End" title="End" onClick={() => control("end")}>
                    {STOP}
                  </button>
                </span>
              </>
            ) : (
              <>
                <span className="tile-detail">Start</span>
                <span className="pomo-presets">
                  {presets.map((p, i) => (
                    <button key={`${p.focus}/${p.rest}/${i}`} title={`Start ${p.focus} focus, ${p.rest} rest`} aria-label={`Start ${p.focus} minutes focus, ${p.rest} minutes rest`} onClick={() => start(p)}>
                      {p.focus}/{p.rest}
                    </button>
                  ))}
                </span>
                {rounds}
              </>
            )}
          </span>
        </span>
      </div>
    );
  }
  return (
    <div className={`tile pomo size-${size} ${glass ? "glass" : "arc"}${timed ? " on" : ""}${rest ? " rest" : ""}`}>
      <span className="tile-title">
        <span className="tile-icon" aria-hidden>
          {TARGET}
        </span>
        <span className="tile-label">Focus</span>
        {!timed && gear}
        {timed && (
          <span className="pomo-rounds" title={`Round ${round} of 4`}>
            {[1, 2, 3, 4].map((r) => (
              <i key={r} className={r < round ? "done" : r === round ? "cur" : undefined} />
            ))}
          </span>
        )}
      </span>
      <button className="pomo-main" onClick={toggle} title={timed ? (running ? "Pause" : "Resume") : `Start ${preset.focus} focus, ${preset.rest} rest`}>
        <span className="pomo-gfx">
          {gfx}
          {!timed && (
            <span className="pomo-play glyph" aria-hidden>
              {PLAY}
            </span>
          )}
        </span>
        {timed ? (
          <span className="pomo-read">
            <Num text={time} />
            {!glass && <span className="tile-detail">{running ? word : "Paused"}</span>}
          </span>
        ) : (
          <span className="pomo-read idle">
            <span className="tile-label">Ready</span>
            <span className="tile-detail">
              {preset.focus} min · {preset.rest} rest
            </span>
          </span>
        )}
      </button>
      {timed && (
        <span className="pomo-keys">
          <button className="glyph" aria-label={running ? "Pause" : "Resume"} title={running ? "Pause" : "Resume"} onClick={toggle}>
            {running ? PAUSE : PLAY}
          </button>
          <button className="glyph" aria-label="Next phase" title="Skip to the next phase" onClick={() => control("skip")}>
            {NEXT}
          </button>
          <button className="glyph" aria-label="End" title="End" onClick={() => control("end")}>
            {STOP}
          </button>
        </span>
      )}
    </div>
  );
}
