import { commands } from "../bindings";

/** In the Glass look every tile, card and bar is a lens that Windows bends the desktop in
 *  (src-tauri/src/shell/glass.rs). This tells Rust where they are, and again whenever they move, fade or
 *  scroll. Nothing runs while nothing moves; during the open animation it follows every frame, then stops. */

const PIECES = ".glass-tray, .tile, section, .stats, .tabs, .page-dots, .panel > header, .look-glass.panel :is(.edit-bar, .welcome, .error)";

/** How visible an element is: its own opacity times its parents'. */
function visibility(el: Element | null): number {
  let v = 1;
  for (; el && el !== document.documentElement; el = el.parentElement) {
    v *= Number(getComputedStyle(el).opacity);
    if (v === 0) break;
  }
  return v;
}

/** What Rust was told last: nothing is sent while nothing moved. */
let sent = "";

function report() {
  const w = window.innerWidth;
  const h = window.innerHeight;
  const shapes = [];
  for (const el of document.querySelectorAll<HTMLElement>(PIECES)) {
    const opacity = visibility(el);
    if (opacity < 0.02) continue;
    const clip = el.closest<HTMLElement>(".scroll")?.getBoundingClientRect();
    const r = el.getBoundingClientRect();
    // How much of it is out of sight, so the glass is cut there but keeps its own corners and rim.
    const cut: [number, number, number, number] = [
      Math.max(0, (clip?.left ?? 0) - r.left),
      Math.max(0, (clip?.top ?? 0) - r.top),
      Math.max(0, r.right - (clip?.right ?? w)),
      Math.max(0, r.bottom - (clip?.bottom ?? h)),
    ];
    if (r.width - cut[0] - cut[2] < 1 || r.height - cut[1] - cut[3] < 1) continue;
    const style = getComputedStyle(el);
    const radius = parseFloat(style.borderTopLeftRadius) || 0;
    // How far a press has lifted it (press.ts, glass.css).
    const lift = Number(style.getPropertyValue("--lift")) || 0;
    shapes.push({ x: r.left, y: r.top, width: r.width, height: r.height, radius, opacity, cut, lift, tray: el.className === "glass-tray" });
  }
  const now = JSON.stringify(shapes);
  if (now === sent) return;
  sent = now;
  void commands.glassShapes(shapes);
}

/** Starts following the pieces; returns the function that stops it and removes the blur. */
export function trackGlassShapes(): () => void {
  let queued = 0;
  const update = () => {
    // One already on its way does (asking anew each time would put it off for as long as something moves).
    queued ||= requestAnimationFrame(() => {
      queued = 0;
      report();
      // While anything animates (the tiles coming in, a page sliding), keep following it.
      if (document.getAnimations().some((a) => a.playState === "running")) update();
    });
  };
  const watch = new MutationObserver(update);
  watch.observe(document.body, { childList: true, subtree: true, attributes: true, attributeFilter: ["class", "style", "data-island"] });
  window.addEventListener("resize", update);
  // The panel opened: the window may have a new size or place.
  // Sent again even if nothing moved, as after a setting is saved: the blur may not have existed the last time.
  const opened = () => {
    sent = "";
    update();
  };
  window.addEventListener("tw-opened", opened);
  window.addEventListener("tw-saved", opened);
  document.addEventListener("scroll", update, { capture: true, passive: true });
  document.addEventListener("animationstart", update, true);
  document.addEventListener("transitionstart", update, true);
  update();
  return () => {
    cancelAnimationFrame(queued);
    watch.disconnect();
    window.removeEventListener("resize", update);
    window.removeEventListener("tw-opened", opened);
    window.removeEventListener("tw-saved", opened);
    document.removeEventListener("scroll", update, true);
    document.removeEventListener("animationstart", update, true);
    document.removeEventListener("transitionstart", update, true);
    sent = "";
    void commands.glassShapes([]);
  };
}
