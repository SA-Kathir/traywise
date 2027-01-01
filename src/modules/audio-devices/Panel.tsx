import { commands, events, type AudioDevice, type AudioDevicesState } from "../../bindings";
import { Tile, TileCard } from "../../shell/Tile";
import { Pick, Row } from "../../shell/Settings";
import { useSettings } from "../../shell/SettingsContext";
import { report } from "../../shell/report";
import { useLive } from "../../shell/useLive";
import type { TileProps } from "..";

// Segoe Fluent Icons glyphs.
const MIC = String.fromCodePoint(0xe720);
const MIC_OFF = String.fromCodePoint(0xec54);
const HEADPHONES = String.fromCodePoint(0xe7f6);
const SPEAKERS = String.fromCodePoint(0xe7f5);

const useAudioDevices = () => useLive(commands.audioDevicesState, events.audioDevicesChanged);

/** "Headphones (Realtek(R) Audio)" -> "Headphones": the part in brackets is the sound card. */
const shortName = (name: string) => name.replace(/\s*\(.*\)\s*$/, "") || name;

const muteMics = (muted: boolean) => report("Microphones", commands.audioDevicesMuteMics(muted));

/** A guess from the name: Windows doesn't say whether an output is headphones. */
const outputIcon = (name: string) => (/headphone|headset|earbud/i.test(name) ? HEADPHONES : SPEAKERS);

/** Home tiles: the output device (opens the list; at 2×2, the list itself) and mute-all for microphones. */
export function Tiles({ kind, size, open }: TileProps) {
  const state = useAudioDevices();
  if (!state) return null;
  if (kind === "mics") {
    const muted = state.micsMuted;
    if (size === "2x2")
      return (
        <TileCard size={size} label="Microphone" onOpen={open}>
          <Inputs state={state} />
          {muted !== null && (
            <button className={muted ? "on" : ""} onClick={() => muteMics(!muted)}>
              {muted ? "Unmute all" : "Mute all"}
            </button>
          )}
        </TileCard>
      );
    return (
      <Tile
        size={size}
        icon={muted ? MIC_OFF : MIC}
        label="Microphones"
        detail={muted === null ? "None" : muted ? "Muted" : "On"}
        on={muted === false}
        onToggle={muted === null ? undefined : () => muteMics(!muted)}
        onOpen={open}
      />
    );
  }
  const output = state.outputs.find((d) => d.isDefault);
  if (size === "2x2")
    return (
      <TileCard size={size} label="Output" onOpen={open}>
        <Outputs state={state} />
      </TileCard>
    );
  return (
    <Tile
      size={size}
      icon={output ? outputIcon(output.name) : SPEAKERS}
      label="Output"
      detail={output ? shortName(output.name) : "No device"}
      onOpen={open}
    />
  );
}

export default function Panel() {
  const state = useAudioDevices();
  if (!state) return null;

  return (
    <>
      <Outputs state={state} />
      <Inputs state={state} />
      <OnDisconnectRow />
      <Mics state={state} />
    </>
  );
}

function Outputs({ state }: { state: AudioDevicesState }) {
  return <DeviceList devices={state.outputs} none="No output device." label="Output device" icon={outputIcon} pick={commands.audioDevicesSetOutput} />;
}

function Inputs({ state }: { state: AudioDevicesState }) {
  return <DeviceList devices={state.inputs} none="No microphone." label="Input device" icon={() => MIC} pick={commands.audioDevicesSetInput} />;
}

/** The devices to choose the default from. */
function DeviceList(props: {
  devices: AudioDevice[];
  none: string;
  label: string;
  icon: (name: string) => string;
  pick: (id: string) => unknown;
}) {
  const { devices } = props;
  if (devices.length === 0) return <p className="hint">{props.none}</p>;
  const shorts = devices.map((d) => shortName(d.name));
  return (
    <div className="segmented vertical" role="radiogroup" aria-label={props.label}>
      {devices.map((d, i) => (
        <button
          key={d.id}
          role="radio"
          aria-checked={d.isDefault}
          className={d.isDefault ? "on" : ""}
          title={d.name}
          onClick={() => d.isDefault || props.pick(d.id)}
        >
          <span className="icon" aria-hidden>
            {props.icon(d.name)}
          </span>
          {/* Two "Speakers" on different sound cards keep their full names, to tell them apart. */}
          {shorts.indexOf(shorts[i]) === shorts.lastIndexOf(shorts[i]) ? shorts[i] : d.name}
        </button>
      ))}
    </div>
  );
}

/** What happens when headphones disconnect and the sound would carry on through the speakers. */
function OnDisconnectRow() {
  const { settings, save } = useSettings();
  return (
    <Row
      label="On disconnect"
      info="When headphones disconnect. Quiet: the speakers start at 30% if they're louder. Pause: what's playing pauses, and plays on if they're back within 10 seconds."
    >
      <Pick
        label="On disconnect"
        options={[
          { id: "nothing", label: "Off" },
          { id: "quiet", label: "Quiet" },
          { id: "pause", label: "Pause" },
        ]}
        value={settings.onDisconnect}
        onChange={(onDisconnect) => save({ ...settings, onDisconnect })}
      />
    </Row>
  );
}

function Mics({ state: { micsMuted } }: { state: AudioDevicesState }) {
  if (micsMuted === null) return <p className="hint">No microphone.</p>;
  return (
    <>
      <div className="row mics">
        <span className="icon" aria-hidden>
          {micsMuted ? MIC_OFF : MIC}
        </span>
        <span className="grow">{micsMuted ? "All microphones muted" : "Microphones on"}</span>
        <button className={micsMuted ? "on" : ""} onClick={() => muteMics(!micsMuted)}>
          {micsMuted ? "Unmute all" : "Mute all"}
        </button>
      </div>
    </>
  );
}
