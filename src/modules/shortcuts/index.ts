import { lazy } from "react";
import type { ModuleUi } from "..";
import { PAGES } from "./pages";

const shortcuts: ModuleUi = {
  name: "Windows shortcuts",
  icon: String.fromCodePoint(0xe8a7), // Segoe Fluent "Open in new window"
  category: "tools",
  description: "Windows Settings pages",
  idle: "does nothing",
  tiles: Object.fromEntries(Object.entries(PAGES).map(([id, p]) => [id, { name: p.name, icon: p.icon, sizes: ["1x1"], notes: { "1x1": "opens it in Windows Settings" } }])),
  choice: "Opens",
  Tiles: lazy(() => import("./Tiles")),
};

export default shortcuts;
