import type { ReactNode } from "react";
import { commands, events, type ModuleId } from "../bindings";
import { categories, type Category } from "../modules";
import { status } from "../modules/keep-awake/status";
import { battery } from "../modules/system-monitor/battery";
import { useLive } from "./useLive";
import { useNow } from "./useNow";

/** The logo beside the title: four tiles, one for each category. On Home all four are lit; on a category's page their
 *  lights run together into its own. */
function Mark({ view }: { view: "home" | Category }) {
  const at = Object.keys(categories).indexOf(view);
  return (
    <span className="mark" data-at={at < 0 ? undefined : at} aria-hidden="true">
      {[0, 1, 2, 3].map((i) => (
        <i key={i} />
      ))}
      {[0, 1, 2, 3].map((i) => (
        <b key={i} />
      ))}
    </span>
  );
}

const short = (name: string) => name.replace(/\s*\(.*\)\s*$/, "") || name;
const MODE = { efficiency: "Efficiency", balanced: "Balanced", performance: "Performance" };

function Today() {
  const now = useNow(true);
  return new Date(now).toLocaleDateString("en-GB", { weekday: "long", day: "numeric", month: "long" });
}
function Mixer() {
  const s = useLive(commands.mixerState, events.mixerChanged);
  if (!s?.master) return null;
  return `${s.device ? `${short(s.device)} · ` : ""}${s.master.muted ? "Muted" : `${s.master.volume}%`}`;
}
function Output() {
  const s = useLive(commands.audioDevicesState, events.audioDevicesChanged);
  const now = s?.outputs.find((o) => o.isDefault);
  return now ? short(now.name) : null;
}
function Power() {
  const s = useLive(commands.powerState, events.powerChanged);
  return s && [s.battery && battery(s.battery), s.mode && MODE[s.mode]].filter(Boolean).join(" · ");
}
function Wifi() {
  const s = useLive(commands.wifiState, events.wifiChanged);
  if (!s || s.on === null) return null;
  return s.on ? s.connected?.ssid || (s.connected ? "Connected" : "Not connected") : "Wi-Fi off";
}
function Bluetooth() {
  const s = useLive(commands.bluetoothState, events.bluetoothChanged);
  const n = s?.devices.filter((d) => d.connected).length;
  return n ? ` · ${n} ${n === 1 ? "device" : "devices"}` : null;
}
function Awake() {
  const s = useLive(commands.keepAwakeState, events.keepAwakeChanged);
  return s && (s.mode === "off" ? "Keep awake off" : status(s));
}

/** The logo, the title and, under it, a line with what matters on this page now. Only modules that are on are asked. */
export function Title({ view, enabled, line, children }: { view: "home" | Category; enabled: ModuleId[]; line: boolean; children: ReactNode }) {
  const on = (id: ModuleId) => enabled.includes(id);
  const lines: Record<"home" | Category, ReactNode> = {
    home: <Today />,
    sound: on("volume-mixer") ? <Mixer /> : on("audio-devices") && <Output />,
    system: on("power") && <Power />,
    connect: (
      <>
        {on("wifi") && <Wifi />}
        {on("bluetooth") && <Bluetooth />}
      </>
    ),
    tools: on("keep-awake") && <Awake />,
  };
  return (
    <>
      <Mark view={view} />
      <div className="grow title">
        {children}
        {line && (
          <p key={view} className="title-line">
            {lines[view]}
          </p>
        )}
      </div>
    </>
  );
}
