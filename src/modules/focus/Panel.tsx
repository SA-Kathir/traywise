import { useState } from "react";
import { commands, type FocusStyle, type Settings } from "../../bindings";
import { Collapsible, Pick, Row, SwitchRow } from "../../shell/Settings";
import { useSettings } from "../../shell/SettingsContext";

const MAX_PRESETS = 4;
const valid = (n: number) => Number.isInteger(n) && n >= 1 && n <= 480;

/** A short centred number box (minutes). It holds what's typed until it loses focus, then shows `value`
 *  again: an entry `onChange` didn't take goes back to the last one it did. */
function Minutes({ label, value, onChange }: { label: string; value: number; onChange: (n: number) => void }) {
  const [typed, setTyped] = useState<string | null>(null);
  return (
    <input
      className="text timer-minutes"
      type="number"
      min={1}
      max={480}
      aria-label={label}
      value={typed ?? (value || "")}
      onChange={(e) => {
        setTyped(e.target.value);
        onChange(Number(e.target.value));
      }}
      onBlur={() => setTyped(null)}
    />
  );
}

type Section = "lengths" | "options";

export default function Panel() {
  const { settings, save, showTile } = useSettings();
  const set = (patch: Partial<Settings>) => save({ ...settings, ...patch });
  const [focus, setFocus] = useState(45);
  const [rest, setRest] = useState(10);
  const [open, setOpen] = useState<Section | null>(null);
  const toggle = (s: Section) => () => setOpen(open === s ? null : s);
  const presets = settings.focusPresets;
  // Starting takes you Home to watch the tile, if the board has one; otherwise you stay here.
  const start = (f: number, r: number) => commands.focusStart(f, r).then(() => showTile("focus/focus"));
  const optionsSummary = [settings.focusStyle === "arc" ? "Arc" : "Hourglass", settings.focusDndFocus && "Do not disturb", settings.focusChime && "Sound"].filter(Boolean).join(", ");
  return (
    <div className="focus-page">
      <div className="setting stacked">
        <span className="setting-text">
          <span className="setting-label">Start</span>
        </span>
        <div className="focus-starts">
          {presets.map((p, i) => (
            <button key={`${p.focus}/${p.rest}/${i}`} title={`${p.focus} focus, ${p.rest} rest`} onClick={() => start(p.focus, p.rest)}>
              {p.focus}/{p.rest}
            </button>
          ))}
        </div>
      </div>
      <Row label="Custom">
        <Minutes label="Focus minutes" value={focus} onChange={setFocus} />
        <Minutes label="Rest minutes" value={rest} onChange={setRest} />
        <button disabled={!valid(focus) || !valid(rest)} onClick={() => start(focus, rest)}>
          Start
        </button>
      </Row>

      <Collapsible title="Lengths" summary={`${presets.map((p) => `${p.focus}/${p.rest}`).join(", ")}, long rest ${settings.focusLongRest}`} open={open === "lengths"} onToggle={toggle("lengths")}>
        {presets.map((p, i) => (
          <Row key={`${p.focus}/${p.rest}/${i}`} label={`${p.focus} focus · ${p.rest} rest`} desc={i === 0 ? "Default: what the tile starts" : undefined}>
            <button aria-label="Remove this length" disabled={presets.length === 1} onClick={() => set({ focusPresets: presets.filter((_, j) => j !== i) })}>
              ×
            </button>
          </Row>
        ))}
        {presets.length < MAX_PRESETS && (
          <Row label="Save the custom length">
            <button disabled={!valid(focus) || !valid(rest)} onClick={() => set({ focusPresets: [...presets, { focus, rest }] })}>
              Save {focus}/{rest}
            </button>
          </Row>
        )}
        <Row label="Long rest" desc="After the fourth round, in minutes">
          <Minutes label="Long rest minutes" value={settings.focusLongRest} onChange={(n) => valid(n) && set({ focusLongRest: n })} />
        </Row>
      </Collapsible>

      <Collapsible title="Options" summary={optionsSummary} open={open === "options"} onToggle={toggle("options")}>
        <SwitchRow label="Do not disturb while focusing" checked={settings.focusDndFocus} onChange={(focusDndFocus) => set({ focusDndFocus })} />
        <SwitchRow label="Do not disturb during rests" checked={settings.focusDndRest} onChange={(focusDndRest) => set({ focusDndRest })} />
        <SwitchRow label="Start each phase by itself" checked={settings.focusAutoNext} onChange={(focusAutoNext) => set({ focusAutoNext })} />
        <SwitchRow label="Play a sound when a phase ends" checked={settings.focusChime} onChange={(focusChime) => set({ focusChime })} />
        <Row label="Tile style" desc="How the Focus tile draws the countdown">
          <Pick<FocusStyle>
            label="Tile style"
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
