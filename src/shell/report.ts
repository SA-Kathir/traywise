/** Sent on `window` with a line to show for a moment (App.tsx draws it at the bottom of the panel). */
export const FAILED = "tw-failed";

/** For a switch with nowhere of its own to say it didn't work (a tile): shows why at the bottom of the panel. */
export async function report(name: string, call: Promise<{ status: "ok" } | { status: "error"; error: string }>) {
  const r = await call;
  if (r.status === "error") window.dispatchEvent(new CustomEvent(FAILED, { detail: `${name}: ${r.error}` }));
}
