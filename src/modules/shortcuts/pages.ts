import type { SettingsPage } from "../../bindings";

const glyph = String.fromCodePoint;

/** The Windows Settings pages that have a tile. `short`: what fits a tile (about seven letters a line). The icons
 *  are Segoe Fluent's. */
export const PAGES: Partial<Record<SettingsPage, { name: string; short?: string; icon: string }>> = {
  nightLight: { name: "Night light", icon: glyph(0xf08c) },
  update: { name: "Windows Update", short: "Updates", icon: glyph(0xe895) },
  apps: { name: "Installed apps", short: "Apps", icon: glyph(0xe71d) },
  startupApps: { name: "Startup apps", icon: glyph(0xe7b5) },
  defaultApps: { name: "Default apps", icon: glyph(0xe7ac) },
  storage: { name: "Storage", icon: glyph(0xeda2) },
  display: { name: "Display", icon: glyph(0xe7f4) },
  mouse: { name: "Mouse", icon: glyph(0xe962) },
  printers: { name: "Printers", short: "Printer", icon: glyph(0xe749) },
  vpn: { name: "VPN", icon: glyph(0xe705) },
  personalise: { name: "Personalisation", short: "Themes", icon: glyph(0xe771) },
  about: { name: "About this PC", short: "This PC", icon: glyph(0xe946) },
};
