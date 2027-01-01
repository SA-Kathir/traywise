import { useState } from "react";
import type { FocusPreset, FocusStyle, Settings } from "../../bindings";
import { Collapsible, Pick, Row, SwitchRow } from "../../shell/Settings";
import { useSettings } from "../../shell/SettingsContext";
import { Num } from "../../shell/Tile";
import { clock, control, FALLBACK, lengthName, start, useCycle } from "./cycle";

const MAX = 480;
const clamp = (n: number) => Math.min(MAX, Math.max(1, n));

/** A length in minutes: − and + go by five (by one under five), and the number can be typed. What's typed is held
 *  until the box loses focus, then it shows `value` again: an entry that isn't a length changes nothing. */
function Minutes({ label, value, onChange }: { label: string; value: number; onChange: (n: number) => void }) {
  const [typed, setTyped] = useState<string | null>(null);
  const less = clamp(value > 5 ? (Math.ceil(value / 5) - 1) * 5 : value - 1);
  const more = clamp(value >= 5 ? (Math.floor(value / 5) + 1) * 5 : value + 1);
  return (
    <div className="segmented minutes" role="group" aria-label={label}>
      <button aria-label="Less" title="Less" disabled={value <= 1} onClick={() => onChange(less)}>
        −
      </button>
      <label>
        <input
          type="number"
          min={1}
          max={MAX}
          aria-label={`${label} in minutes`}
          value={typed ?? value}
          onChange={(e) => {
            setTyped(e.target.value);
            const n = Number(e.target.value);
            if (Number.isInteger(n) && n === clamp(n)) onChange(n);
          }}
          onBlur={() => setTyped(null)}
        />
        min
      </label>
      <button aria-label="More" title="More" disabled={value >= MAX} onClick={() => onChange(more)}>
        +
      </button>
    </div>
  );
}

/** While a cycle runs: the time left and its controls. Otherwise: pick one of the saved lengths, change it if
 *  you like, and start. */
export default function Panel() {
  const { settings, save } = useSettings();
  const { state, timed, running, left, rest, word } = useCycle();
  const set = (patch: Partial<Settings>) => save({ ...settings, ...patch });
  const [at, setAt] = useState(0);
  const [open, setOpen] = useState(false);
  const presets = settings.focusPresets;
  const chosen = presets[at] ?? presets[0] ?? FALLBACK;
  const change = (patch: Partial<FocusPreset>) => set({ focusPresets: presets.map((p) => (p === chosen ? { ...p, ...patch } : p)) });
  const then = state?.phase === "longRest" ? "then done" : rest ? "then focus" : state?.round === 4 ? "then a long rest" : "then a rest";
  const dnd = !settings.focusDndFocus ? "off" : settings.focusDndRest ? "always" : "focus";
  const summary = [dnd !== "off" && "Do not disturb", settings.focusChime && "Sound"].filter(Boolean).join(", ") || "All off";
  return (
    <div className="focus-page">
      {timed ? (
        <>
          <div className="row">
            <span className="setting-text grow">
              <span className="setting-label">{running ? word : `${word}, paused`}</span>
              <span className="setting-desc">
                Round {state!.round} of 4, {then}
              </span>
            </span>
            <span className="focus-left">
              <Num text={clock(left)} />
            </span>
          </div>
          <div className="focus-keys">
            <button className="primary" onClick={() => control(running ? "pause" : "resume")}>
              {running ? "Pause" : "Resume"}
            </button>
            {state!.phase !== "longRest" && (
              <button title={rest ? "Go on to the next focus now" : "Go on to the rest now"} onClick={() => control("skip")}>
                Skip
              </button>
            )}
            <button onClick={() => control("end")}>Stop</button>
          </div>
        </>
      ) : (
        <>
          <p className="hint">Four rounds of focus and rest, then a long rest.</p>
          {presets.length > 1 && (
            <Pick
              label="Length"
              options={presets.map((p, i) => ({ id: String(i), label: lengthName(p, presets) }))}
              value={String(presets.indexOf(chosen))}
              onChange={(i) => setAt(Number(i))}
            />
          )}
          <Row label="Focus for">
            <Minutes label="Focus" value={chosen.focus} onChange={(focus) => change({ focus })} />
          </Row>
          <Row label="Then rest for">
            <Minutes label="Rest" value={chosen.rest} onChange={(rest) => change({ rest })} />
          </Row>
          <button className="primary focus-start" onClick={() => start(chosen)}>
            Start
          </button>
        </>
      )}

      <Collapsible title="Options" summary={summary} open={open} onToggle={() => setOpen(!open)}>
        <Row label="Long rest" info="The rest after the fourth round.">
          <Minutes label="Long rest" value={settings.focusLongRest} onChange={(focusLongRest) => set({ focusLongRest })} />
        </Row>
        <Row label="Do not disturb" info="Hides notifications while you focus, or until you stop.">
          <Pick
            label="Do not disturb"
            options={[
              { id: "off", label: "Off" },
              { id: "focus", label: "Focus" },
              { id: "always", label: "Always" },
            ]}
            value={dnd}
            onChange={(d) => set({ focusDndFocus: d !== "off", focusDndRest: d === "always" })}
          />
        </Row>
        <SwitchRow label="Go on by itself" info="Off: each focus and rest waits for you to start it." checked={settings.focusAutoNext} onChange={(focusAutoNext) => set({ focusAutoNext })} />
        <SwitchRow label="Sound when time's up" checked={settings.focusChime} onChange={(focusChime) => set({ focusChime })} />
        <Row label="Tile">
          <Pick<FocusStyle>
            label="Tile"
            options={[
              { id: "arc", label: "Arc" },
              { id: "hourglass", label: "Hourglass" },
            ]}
            value={settings.focusStyle}
            onChange={(focusStyle) => set({ focusStyle })}
          />
        </Row>
      </Collapsible>
    </div>
  );
}
