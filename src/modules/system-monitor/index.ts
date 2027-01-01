import { lazy } from "react";
import type { ModuleUi } from "..";

const systemMonitor: ModuleUi = {
  name: "System monitor",
  icon: String.fromCodePoint(0xe9d9), // Segoe Fluent "Diagnostic"
  category: "system",
  description: "CPU, memory, GPU, network",
  idle: "off till opened",
  tiles: {
    cpu: { name: "CPU", sizes: ["1x1", "2x1", "2x2"] },
    memory: { name: "Memory", sizes: ["1x1", "2x1", "2x2"] },
    network: {
      name: "Network",
      sizes: ["2x1", "2x2"],
      notes: { "2x1": "download and upload", "2x2": "download, upload and their last minute" },
    },
    disk: {
      name: "Disk",
      sizes: ["1x1", "2x1"],
      notes: { "1x1": "how full it is", "2x1": "how full it is, and the free space" },
    },
    gpu: { name: "GPU", sizes: ["1x1", "2x1", "2x2"] },
    monitor: { name: "Two at once", sizes: ["4x1", "4x2"] },
  },
  choice: true,
  Tiles: lazy(() => import("./Panel").then((m) => ({ default: m.Tiles }))),
  Panel: lazy(() => import("./Panel")),
};

export default systemMonitor;
