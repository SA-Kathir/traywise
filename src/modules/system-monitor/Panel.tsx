import { useEffect, useState } from "react";
import {
  commands,
  events,
  type Point,
  type Reading as ReadingId,
  type SystemSample,
} from "../../bindings";
import { useSettings } from "../../shell/SettingsContext";
import { Ring, RING } from "../../shell/Ring";
import { Num } from "../../shell/Tile";
import { battery } from "./battery";
import { pairOrDefault } from "./readings";
import { useLive } from "../../shell/useLive";
import type { Size, TileProps } from "..";

// Segoe Fluent "ChevronRight", as in Settings.
const CHEVRON = String.fromCodePoint(0xe76c);

const useSample = () =>
  useLive(commands.systemMonitorState, events.systemSampled);

/** The graphs zoom in to the highest reading shown, but never further than this (CPU %, network
 *  bytes a second), so a quiet PC's jitter doesn't look like a spike. */
const CPU_FLOOR = 10;
const NET_FLOOR = 10 * 1024;
/** The Dot look's dots: 4 px with 3 px gaps. */
const PITCH = 7;

/** Home tiles, as in the design: CPU or Memory, a dot-matrix number and its graph; at 4×1 and 4×2
 *  two of them side by side, picked on the tile in edit mode. Clicking opens the page. */
export function Tiles({ kind, size, open, readings }: TileProps) {
  const s = useSample();
  if (kind === "network") return <NetworkTile s={s} size={size} open={open} />;
  if (kind === "disk") return <DiskTile s={s} size={size} open={open} />;
  const { settings } = useSettings();
  const ready = s !== null && s.memoryTotal > 0;
  const reading = (id: ReadingId, i: number) => {
    const r = READINGS[id];
    return (
      <Reading
        key={i} // both sides may show the same reading, so the id is no key
        label={size.startsWith("4") && id === "memory" ? "RAM" : r.label}
        sub={ready ? r.sub(s) : ""}
        value={ready ? r.value(s) : "–"}
        unit={r.unit}
        values={ready ? s.history.map(r.history) : []}
        floor={r.floor}
        size={size}
      />
    );
  };
  return (
    <button
      className={`tile stats size-${size}`}
      onClick={open}
      title="Show details"
    >
      {kind === "monitor"
        ? pairOrDefault(readings, settings.monitorReadings).map(reading)
        : reading(kind as ReadingId, 0)}
    </button>
  );
}

type TileSample = { s: SystemSample | null; size: Size; open: () => void };

/** Network: download and upload side by side (arrow, number, unit); at 2×2 their last minute under them. */
function NetworkTile({ s, size, open }: TileSample) {
  const down = s?.download ?? null;
  const up = s?.upload ?? null;
  const say = (v: number | null) => (v === null ? "–" : rate(v));
  const cell = (arrow: string, word: string, v: number | null) => (
    <span className="net-cell" role="group" aria-label={`${word} ${say(v)}`}>
      <span className="stat-chip-label" aria-hidden>
        {arrow}
      </span>
      <span className="stat-chip-value" aria-hidden>
        <Num text={say(v)} />
      </span>
    </span>
  );
  const name = `Network: download ${say(down)}, upload ${say(up)}`;
  return (
    <button className={`tile stats net size-${size}`} onClick={open} aria-label={name} title={name}>
      <span className="net-pair">
        {cell("↓", "Download", down)}
        {cell("↑", "Upload", up)}
      </span>
      {size === "2x2" && s && (
        <span className="net-graph">
          <Graph
            values={s.history.map((p) => p.download)}
            also={s.history.map((p) => p.upload)}
            floor={NET_FLOOR}
            cols={19}
            rows={5}
          />
        </span>
      )}
    </button>
  );
}

/** Disk (the Windows drive): at 1×1 a ring with the percentage used, at 2×1 a bar and the free space. */
function DiskTile({ s, size, open }: TileSample) {
  const ready = s !== null && s.diskTotal > 0;
  const used = ready ? Math.round((1 - s.diskFree / s.diskTotal) * 100) : null;
  const free = ready ? `${gb(s.diskFree)} GB free of ${gb(s.diskTotal)} GB` : "No reading";
  const name = ready ? `Disk: ${used}% used, ${free}` : "Disk";
  return (
    <button className={`tile stats disk size-${size}`} onClick={open} aria-label={name} title={name}>
      {size === "1x1" ? (
        <span className="disk-ring">
          <Ring lit={Math.round(((used ?? 0) / 100) * RING)} />
          <span className="stat-chip-value" aria-hidden>
            <Num text={used === null ? "–" : `${used}%`} />
          </span>
        </span>
      ) : (
        <span className="disk-text">
          <span className="stat-chip-label">Disk</span>
          <span className="disk-free" aria-hidden>
            {free}
          </span>
          <span className="meter" aria-hidden>
            <i style={{ width: `${used ?? 0}%` }} />
          </span>
        </span>
      )}
    </button>
  );
}

/** What each reading shows on a tile: its name, a detail (at 2×2 and 4×2), the number (with its
 *  unit, apart for the dot type) and its history for the graph. */
const READINGS: Record<
  ReadingId,
  {
    label: string;
    unit: string;
    floor: number;
    sub: (s: SystemSample) => string;
    value: (s: SystemSample) => string;
    history: (p: Point) => number;
  }
> = {
  cpu: {
    label: "CPU",
    unit: "%",
    floor: CPU_FLOOR,
    sub: (s) =>
      s.cpuMhz === null ? "" : `${(s.cpuMhz / 1000).toFixed(1)} GHz`,
    value: (s) => (s.cpu === null ? "–" : String(s.cpu)),
    history: (p) => p.cpu,
  },
  memory: {
    label: "Memory",
    unit: "GB",
    floor: 10,
    sub: (s) => `of ${Math.round(s.memoryTotal / 1024)} GB`,
    value: (s) => (s.memoryUsed / 1024).toFixed(1),
    history: (p) => p.memory,
  },
  download: {
    label: "Download",
    unit: "",
    floor: NET_FLOOR,
    sub: () => "",
    value: (s) => (s.download === null ? "–" : rate(s.download)),
    history: (p) => p.download,
  },
  gpu: {
    label: "GPU",
    unit: "%",
    floor: CPU_FLOOR,
    sub: () => "",
    value: (s) => (s.gpu === null ? "–" : String(s.gpu)),
    history: (p) => p.gpu,
  },
  upload: {
    label: "Upload",
    unit: "",
    floor: NET_FLOOR,
    sub: () => "",
    value: (s) => (s.upload === null ? "–" : rate(s.upload)),
    history: (p) => p.upload,
  },
};

/** One reading on a tile: its name (and at 2×2 and 4×2 a detail, like the clock speed), the number
 *  in dot type with its unit, and from 2×1 up its graph. */
function Reading(props: {
  label: string;
  sub: string;
  value: string;
  unit: string;
  values: number[];
  floor: number;
  size: Size;
}) {
  const tall = props.size === "2x2" || props.size === "4x2";
  return (
    <span className="reading">
      <span className="reading-text">
        <span className="reading-head">
          <span className="stat-chip-label">{props.label}</span>
          {tall && <span className="reading-sub">{props.sub}</span>}
        </span>
        <span className="stat-chip-value">
          <Num text={props.value} />
          {props.unit}
        </span>
      </span>
      {props.size !== "1x1" && (
        <span className="reading-graph">
          <Graph
            values={props.values}
            floor={props.floor}
            cols={tall ? 19 : 7}
            rows={tall ? 5 : 6}
          />
        </span>
      )}
    </span>
  );
}

export default function Panel() {
  const s = useSample();
  const [more, setMore] = useState(false);

  // Empty until the first sample after the panel opens.
  if (!s || s.memoryTotal === 0) return null;

  return (
    <>
      <Stat label="CPU" value={s.cpu === null ? "–" : `${s.cpu}%`}>
        <Graph values={s.history.map((p) => p.cpu)} floor={CPU_FLOOR} />
      </Stat>
      <Stat
        label="Network"
        value={
          s.download === null || s.upload === null
            ? "–"
            : `↓ ${rate(s.download)}  ↑ ${rate(s.upload)}`
        }
      >
        <Graph
          values={s.history.map((p) => p.download + p.upload)}
          floor={NET_FLOOR}
        />
        <button
          className="link-text stat-more"
          aria-expanded={more}
          onClick={() => setMore(!more)}
        >
          Details
          <span className={more ? "icon chevron open" : "icon chevron"} aria-hidden>
            {CHEVRON}
          </span>
        </button>
        {more && (
          <>
            <div className="row stat-extra">
              <span className="grow hint">Since boot</span>
              <span className="stat-value">
                ↓ {gib(s.downloadTotal)} ↑ {gib(s.uploadTotal)}
              </span>
            </div>
            {s.localIp && <LocalIp ip={s.localIp} />}
          </>
        )}
      </Stat>
      {/* The rest, quieter: no graphs, a thin bar where a fraction means something. */}
      <div className="stat-quiet">
        <Quiet
          label="Memory"
          value={`${gib(s.memoryUsed)} of ${gib(s.memoryTotal)}`}
          fraction={s.memoryUsed / s.memoryTotal}
        />
        {s.battery && <Quiet label="Battery" value={battery(s.battery)} />}
        <Quiet
          label="Disk"
          value={`${gib(s.diskFree)} free of ${gib(s.diskTotal)}`}
          fraction={1 - s.diskFree / s.diskTotal}
        />
      </div>
    </>
  );
}

/** One quiet line: its name, its value, and under it a thin bar of how full it is. */
function Quiet(props: { label: string; value: string; fraction?: number }) {
  return (
    <div className="quiet">
      <div className="row">
        <span className="grow hint">{props.label}</span>
        <span className="stat-value">{props.value}</span>
      </div>
      {props.fraction !== undefined && (
        <span className="meter" aria-hidden>
          <i style={{ width: `${Math.min(100, props.fraction * 100)}%` }} />
        </span>
      )}
    </div>
  );
}

/** The PC's address on the network, hidden until asked for (the panel may be on a shared screen): click to
 *  show it, click again to copy it. Plain text, not a pill. */
function LocalIp({ ip }: { ip: string }) {
  const [shown, setShown] = useState(false);
  const [copied, setCopied] = useState(false);
  // Hides itself again after a while (the page stays mounted while the panel is closed).
  useEffect(() => {
    if (!shown) return;
    const timer = setTimeout(() => setShown(false), 15000);
    return () => clearTimeout(timer);
  }, [shown]);
  return (
    <div className="row stat-extra">
      <span className="grow hint">Local IP</span>
      <button
        className="link-text stat-value ip"
        title={shown ? "Click to copy" : "Click to show"}
        onClick={() => {
          if (!shown) return setShown(true);
          navigator.clipboard.writeText(ip).then(() => {
            setCopied(true);
            setTimeout(() => setCopied(false), 1500);
          });
        }}
      >
        {shown ? (copied ? "copied" : ip) : "•••.•••.•••.•••"}
      </button>
    </div>
  );
}

function Stat({
  label,
  value,
  children,
}: {
  label: string;
  value: string;
  children?: React.ReactNode;
}) {
  return (
    <div className="stat">
      <div className="row">
        <span className="grow hint">{label}</span>
        <span className="stat-value">{value}</span>
      </div>
      {children}
    </div>
  );
}

/** The last 60 seconds, newest on the right, scaled to the highest reading (or `floor`): a line,
 *  and for the Dot look a dot matrix of `cols` × `rows` (each style hides the other). */
function Graph({
  values,
  also,
  floor,
  cols = 40,
  rows = 5,
}: {
  values: number[];
  /** A second line on the same scale (the network tile's upload). */
  also?: number[];
  floor: number;
  cols?: number;
  rows?: number;
}) {
  if (values.length < 2) return <svg className="graph" aria-hidden />;
  const top = Math.max(floor, ...values, ...(also ?? [])) * 1.1; // a little headroom above the peak
  // 60 seconds across 59 steps, newest on the right.
  const line = (vs: number[]) =>
    vs.map((v, i) => `${59 - (vs.length - 1 - i)},${20 - (v / top) * 20}`).join(" ");
  const points = line(values);
  // Each column is the highest reading in its slice of the minute; columns before the first reading stay dark.
  const per = 60 / cols;
  const level = (vs: number[], c: number) => {
    const slice = vs.slice(
      Math.max(0, vs.length - (cols - c) * per),
      vs.length - (cols - 1 - c) * per,
    );
    return slice.length === 0
      ? 0
      : Math.max(1, Math.round((Math.max(...slice) / top) * rows));
  };
  const dots = Array.from({ length: cols }, (_, c) => {
    const lit = Math.max(level(values, c), also ? level(also, c) : 0);
    const low = also ? level(also, c) : 0; // the second line's share, in the accent
    return Array.from({ length: rows }, (_, r) => (
      <circle
        key={r}
        cx={c * PITCH + PITCH / 2}
        cy={(rows - 1 - r) * PITCH + PITCH / 2}
        r={2}
        className={r >= lit ? "off" : r < low ? "up" : !also && c === cols - 1 ? "now" : undefined}
      />
    ));
  });
  return (
    <>
      <svg
        className="graph"
        viewBox="0 0 59 20"
        preserveAspectRatio="none"
        aria-hidden
      >
        <polyline points={points} />
        {also && <polyline className="also" points={line(also)} />}
      </svg>
      <svg
        className="graph-dots"
        viewBox={`0 0 ${cols * PITCH} ${rows * PITCH}`}
        aria-hidden
      >
        {dots}
      </svg>
    </>
  );
}

const gb = (mib: number) => Math.round(mib / 1024);
const gib = (mib: number) => `${(mib / 1024).toFixed(1)} GB`;

function rate(bytesPerSecond: number) {
  if (bytesPerSecond < 1024) return `${bytesPerSecond} B/s`;
  if (bytesPerSecond < 1024 * 1024)
    return `${(bytesPerSecond / 1024).toFixed(0)} KB/s`;
  return `${(bytesPerSecond / 1024 / 1024).toFixed(1)} MB/s`;
}
