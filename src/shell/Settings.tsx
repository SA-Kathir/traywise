import { getVersion } from "@tauri-apps/api/app";
import { useEffect, useState, type ReactNode } from "react";
import { commands, events, type Accent, type Look, type Preset, type Settings } from "../bindings";
import { ModulesPage } from "./ModulesPage";
import { modules } from "../modules";
import { useLive } from "./useLive";

const LOOKS: { id: Look; label: string }[] = [
  { id: "dot", label: "Dot" },
  { id: "liquid", label: "Tint" },
  { id: "windows", label: "Windows" },
  { id: "glass", label: "Glass" },
];

const PRESETS: { id: Preset; label: string }[] = [
  { id: "ocean", label: "Ocean" },
  { id: "graphite", label: "Graphite" },
  { id: "forest", label: "Forest" },
  { id: "plum", label: "Plum" },
  { id: "ember", label: "Ember" },
  { id: "rose", label: "Rose" },
];

const ACCENTS: { id: Accent; label: string }[] = [
  { id: "red", label: "Red" },
  { id: "amber", label: "Amber" },
  { id: "violet", label: "Violet" },
  { id: "blue", label: "Blue" },
  { id: "green", label: "Green" },
];

// Segoe Fluent Icons glyph.
const CHEVRON = String.fromCodePoint(0xe76c);
const INFO = String.fromCodePoint(0xe946);

type Props = { settings: Settings; onChange: (next: Settings) => void };

/** Saves settings: shows the change at once, and goes back to what is saved if Rust couldn't save it. */
export function useSave({ onChange }: Pick<Props, "onChange">) {
  const [error, setError] = useState<string | null>(null);
  async function save(next: Settings) {
    onChange(next);
    const r = await commands.setSettings(next);
    if (r.status === "error") {
      onChange(await commands.getSettings()); // not this render's: another change may have been saved since
      setError(r.error);
    } else {
      setError(null);
      window.dispatchEvent(new Event("tw-saved")); // (the Glass look listens: shell/glassShapes.ts)
    }
  }
  return { save, error, setError };
}

export function SettingsPage(props: Props) {
  const { settings } = props;
  // One section open at a time; each shows what it holds when closed.
  const [open, setOpen] = useState<string | null>(null);
  const toggle = (id: string) => () => setOpen(open === id ? null : id);
  const { save, error, setError } = useSave(props);
  // null until Windows has answered.
  const [autostart, setAutostart] = useState<boolean | null>(null);
  const [version, setVersion] = useState("");
  // Another app may have the shortcut that opens the panel. Asked again after each save, which tries it again.
  const [shortcutWorks, setShortcutWorks] = useState(true);
  useEffect(() => {
    commands.panelShortcutWorks().then(setShortcutWorks);
  }, [settings]);

  useEffect(() => {
    commands.getAutostart().then((r) => (r.status === "ok" ? setAutostart(r.data) : setError(r.error)));
    getVersion().then(setVersion);
  }, []);

  async function toggleAutostart(on: boolean) {
    const r = await commands.setAutostart(on);
    if (r.status === "ok") setAutostart(on);
    else setError(r.error);
  }

  // The mute shortcut belongs to Audio devices: it only works, and can only fail, while that module is on.
  const audioOn = settings.enabledModules.includes("audio-devices");
  const audio = useLive(commands.audioDevicesState, events.audioDevicesChanged);

  const dotBackground = settings.transparent ? "transparent" : settings.plainBackground ? "plain" : "dots";

  return (
    <>
      <Collapsible
        title="Modules"
        summary={`${settings.enabledModules.length} of ${Object.keys(modules).length} on`}
        open={open === "modules"}
        onToggle={toggle("modules")}
      >
        <ModulesPage inline settings={settings} onChange={props.onChange} />
      </Collapsible>

      <Collapsible
        title="Appearance"
        summary={LOOKS.find((l) => l.id === settings.look)?.label ?? ""}
        open={open === "appearance"}
        onToggle={toggle("appearance")}
      >
        <Row label="Look" stacked>
          <Pick label="Look" options={LOOKS} value={settings.look} onChange={(look) => save({ ...settings, look })} />
        </Row>
        {settings.look === "glass" && (
          <>
            <Row label="Glass" info="Glass uses more graphics power than the other looks while the panel is open, and none while it's closed.">
              <Choice label="Glass" options={["Frosted", "Clear"]} value={settings.glassClear} onChange={(glassClear) => save({ ...settings, glassClear })} />
            </Row>
            <Row label="Style">
              <Choice label="Style" options={["Soft", "Vivid"]} value={settings.glassVivid} onChange={(glassVivid) => save({ ...settings, glassVivid })} />
            </Row>
            <Row label="Wallpaper" info="In tiles: the glass shows your wallpaper when there is nothing much behind it. Tray: your wallpaper is always behind the tiles.">
              <Pick
                label="Wallpaper"
                options={[
                  { id: "tiles", label: "In tiles" },
                  { id: "tray", label: "Tray" },
                  { id: "off", label: "Off" },
                ]}
                value={settings.glassWallpaper}
                onChange={(glassWallpaper) => save({ ...settings, glassWallpaper })}
              />
            </Row>
            <Row label="Accent">
              <Swatches label="Accent" options={ACCENTS} swatch={(id) => `glass-swatch accent-${id}`} value={settings.glassAccent} onChange={(glassAccent) => save({ ...settings, glassAccent })} />
            </Row>
          </>
        )}
        {settings.look === "dot" && (
          <>
            <Row label="Background">
              <Pick
                label="Background"
                options={[
                  { id: "dots", label: "Dots" },
                  { id: "plain", label: "Plain" },
                  { id: "transparent", label: "None" },
                ]}
                value={dotBackground}
                onChange={(b) =>
                  save({ ...settings, transparent: b === "transparent", plainBackground: b === "transparent" ? settings.plainBackground : b === "plain" })
                }
              />
            </Row>
            <Row label="Accent">
              <Swatches label="Accent" options={ACCENTS} swatch={(id) => `dot-swatch accent-${id}`} value={settings.accent} onChange={(accent) => save({ ...settings, accent })} />
            </Row>
          </>
        )}
        {settings.look === "liquid" && (
          <>
            <Row label="Tiles">
              <Choice label="Tiles" options={["Shaded", "Single hue"]} value={settings.singleHue} onChange={(singleHue) => save({ ...settings, singleHue })} />
            </Row>
            <Row label="Colour">
              <Swatches label="Colour" options={PRESETS} swatch={(id) => `bg-${id}`} value={settings.preset} onChange={(preset) => save({ ...settings, preset })} />
            </Row>
          </>
        )}
        <SwitchRow
          label="Status under the title"
          info="A line on each page with what matters there now, like the volume or the battery."
          checked={settings.titleLine}
          onChange={(titleLine) => save({ ...settings, titleLine })}
        />
      </Collapsible>

      <Collapsible
        title="Opening and shortcuts"
        summary={`${settings.panelShortcut} · ${settings.edgeOpen ? `${settings.edgeSide === "left" ? "Left" : "Right"} edge` : "Screen edge off"}`}
        open={open === "opening"}
        onToggle={toggle("opening")}
      >
        <Row label="Open or close">
          <ShortcutPicker keys={settings.panelShortcut} onChange={(panelShortcut) => save({ ...settings, panelShortcut })} />
        </Row>
        {!shortcutWorks && <p className="error">{settings.panelShortcut} is already used by another app: pick other keys.</p>}
        {open === "opening" && error && <p className="error">{error}</p>}
        <Row label="Mute mics" info={audioOn ? "Or middle-click the tray icon." : "Needs the Audio devices module."}>
          <ShortcutPicker
            keys={settings.micShortcut}
            disabled={!audioOn}
            onChange={(micShortcut) => save({ ...settings, micShortcut })}
          />
        </Row>
        {audioOn && audio?.shortcut?.error && (
          <p className="error" title={audio.shortcut.error}>
            {audio.shortcut.keys} is already used by another app: pick other keys.
          </p>
        )}
        <Row label="Screen edge" info="Opens Traywise when the mouse rests on the middle of that side of the screen.">
          <Pick
            label="Screen edge"
            options={[
              { id: "off", label: "Off" },
              { id: "left", label: "Left" },
              { id: "right", label: "Right" },
            ]}
            value={settings.edgeOpen ? settings.edgeSide : "off"}
            onChange={(side) => save({ ...settings, edgeOpen: side !== "off", edgeSide: side === "off" ? settings.edgeSide : side })}
          />
        </Row>
        {settings.edgeOpen && (
          <Row label="Edge handle" info="A small mark on the edge that shows where to rest the mouse.">
            <Pick
              label="Edge handle"
              options={[
                { id: "off", label: "Off" },
                { id: "grey", label: "Grey" },
                { id: "accent", label: "Accent" },
              ]}
              value={!settings.edgeHandle ? "off" : settings.edgeHandleAccent ? "accent" : "grey"}
              onChange={(h) => save({ ...settings, edgeHandle: h !== "off", edgeHandleAccent: h === "off" ? settings.edgeHandleAccent : h === "accent" })}
            />
          </Row>
        )}
      </Collapsible>

      <Collapsible title="System" summary={version && `Version ${version}`} open={open === "system"} onToggle={toggle("system")}>
        <SwitchRow label="Start with Windows" checked={autostart ?? false} disabled={autostart === null} onChange={toggleAutostart} />
        <SwitchRow
          label="Look for updates daily"
          checked={settings.checkUpdates}
          onChange={(checkUpdates) => save({ ...settings, checkUpdates })}
        />
        <CheckNow version={version} />
      </Collapsible>

      {error && open !== "opening" && <p className="error">{error}</p>}
    </>
  );
}

/** Looks for a newer version now. One that's found shows at the top of the panel, with its Install button. */
function CheckNow({ version }: { version: string }) {
  const [state, setState] = useState<"idle" | "checking" | "latest" | "found" | "failed">("idle");
  async function check() {
    setState("checking");
    const r = await commands.updateCheck();
    setState(r.status === "error" ? "failed" : r.data ? "found" : "latest");
  }
  const desc = { idle: "Free and open source", checking: "Looking…", latest: "You have the latest version", found: "Found one: see the top of the panel", failed: "Couldn't reach GitHub" }[state];
  return (
    <Row label={`Traywise ${version}`} desc={desc}>
      <button disabled={state === "checking"} onClick={check}>
        Check now
      </button>
    </Row>
  );
}

/** A settings section that opens and closes: its name and a summary of it, then what's inside. */
export function Collapsible(props: { title: string; summary: string; open: boolean; onToggle: () => void; children: ReactNode }) {
  return (
    <section>
      <button className="setting link" aria-expanded={props.open} onClick={props.onToggle}>
        <span className="setting-text">
          <span className="setting-label">{props.title}</span>
          <span className="setting-desc">{props.summary}</span>
        </span>
        <span className={props.open ? "icon chevron open" : "icon chevron"} aria-hidden>
          {CHEVRON}
        </span>
      </button>
      {props.open && props.children}
    </section>
  );
}

/** The (i) beside a setting's name: hover it for the explanation. */
function Info({ text }: { text?: string }) {
  if (!text) return null;
  return (
    <span className="icon info" tabIndex={0} role="img" title={text} aria-label={text} onClick={(e) => e.preventDefault()}>
      {INFO}
    </span>
  );
}

/** A setting: its name (a line on what it does, or an (i) with more), then its control; `stacked` puts the
 *  control under the name, for choices that need the width. */
export function Row(props: { label: string; desc?: string; info?: string; stacked?: boolean; children: ReactNode }) {
  return (
    <div className={props.stacked ? "setting stacked" : "setting"}>
      <span className="setting-text">
        <span className="setting-label">
          {props.label}
          <Info text={props.info} />
        </span>
        {props.desc && <span className="setting-desc">{props.desc}</span>}
      </span>
      {props.children}
    </div>
  );
}

/** Colours to pick from: `swatch` gives each its class. */
function Swatches<T extends string>(props: { label: string; options: { id: T; label: string }[]; swatch: (id: T) => string; value: T; onChange: (value: T) => void }) {
  return (
    <div className="colour-pick" role="radiogroup" aria-label={props.label}>
      {props.options.map((o) => (
        <button
          key={o.id}
          role="radio"
          aria-checked={props.value === o.id}
          aria-label={o.label}
          title={o.label}
          className={props.value === o.id ? "on" : ""}
          onClick={() => props.onChange(o.id)}
        >
          <span className={`swatch ${props.swatch(o.id)}`} aria-hidden />
        </button>
      ))}
    </div>
  );
}

/** A setting that's on or off; the whole row toggles it. */
export function SwitchRow(props: { label: string; desc?: string; info?: string; checked: boolean; disabled?: boolean; onChange: (on: boolean) => void }) {
  return (
    <label className="setting">
      <span className="setting-text">
        <span className="setting-label">
          {props.label}
          <Info text={props.info} />
        </span>
        {props.desc && <span className="setting-desc">{props.desc}</span>}
      </span>
      <input type="checkbox" checked={props.checked} disabled={props.disabled} onChange={(e) => props.onChange(e.target.checked)} />
    </label>
  );
}

/** One of a few choices, as a segmented control. */
export function Pick<T extends string>(props: { label: string; options: { id: T; label: string }[]; value: T; onChange: (value: T) => void }) {
  return (
    <div className="segmented" role="radiogroup" aria-label={props.label}>
      {props.options.map((o) => (
        <button key={o.id} role="radio" aria-checked={props.value === o.id} className={props.value === o.id ? "on" : ""} onClick={() => props.onChange(o.id)}>
          {o.label}
        </button>
      ))}
    </div>
  );
}

/** A two-way choice saved as a yes/no setting: the second option means yes. */
function Choice(props: { label: string; options: [string, string]; value: boolean; onChange: (value: boolean) => void }) {
  return (
    <div className="segmented" role="radiogroup" aria-label={props.label}>
      {props.options.map((text, i) => {
        const on = props.value === (i === 1);
        return (
          <button key={text} role="radio" aria-checked={on} className={on ? "on" : ""} onClick={() => props.onChange(i === 1)}>
            {text}
          </button>
        );
      })}
    </div>
  );
}

const MODIFIER_KEYS = ["Control", "Alt", "Shift", "Meta"];

/** Click, then press the new key combination (with Ctrl, Alt, Shift or Win). Esc cancels. */
export function ShortcutPicker({ keys, disabled, onChange }: { keys: string; disabled?: boolean; onChange: (keys: string) => void }) {
  const [listening, setListening] = useState(false);

  function onKeyDown(e: React.KeyboardEvent) {
    if (!listening || MODIFIER_KEYS.includes(e.key)) return;
    e.preventDefault();
    if (e.key === "Escape") return setListening(false);
    const modifiers = [e.ctrlKey && "Ctrl", e.altKey && "Alt", e.shiftKey && "Shift", e.metaKey && "Super"].filter(Boolean);
    if (modifiers.length === 0) return; // a lone key would fire while typing anywhere
    // "KeyM" -> "M", "Digit1" -> "1"; others ("F9", "Space") are already what Rust expects.
    const key = e.code.replace(/^(Key|Digit)/, "");
    setListening(false);
    onChange([...modifiers, key].join("+"));
  }

  return (
    <button
      className={listening ? "on" : ""}
      disabled={disabled}
      onClick={() => setListening(true)}
      onKeyDown={onKeyDown}
      onBlur={() => setListening(false)}
    >
      {listening ? "Press keys…" : keys}
    </button>
  );
}
