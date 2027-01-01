import type { KeepAwakeState } from "../../bindings";

/** What it does now, in a few words. (Apart from the page, so the title's line can say it without loading that.) */
export function status({ mode, active, batteryLow, endsAt, external }: KeepAwakeState) {
  if (mode === "off") return "Off";
  if (batteryLow) return "Paused: the battery is low";
  if (mode === "whilePluggedIn") return active ? "Awake while it's plugged in" : "Paused: it's on battery";
  if (mode === "whileExternalDisplay") return active ? `Awake while ${external.join(", ")} is connected` : "Paused: no external screen";
  if (endsAt !== null) return `Awake until ${new Date(endsAt).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" })}`;
  return "Awake until you turn it off";
}
