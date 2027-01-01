/** The Glass look's answer to a click: the pressed tile lifts off the panel as a stronger lens, light spreads
 *  from where it was touched, it leans after the pointer, and it swings back when let go. The movement itself is
 *  in glass.css (`--lift`, on a spring), and the glass behind follows it (glassShapes.ts). Nothing runs in between. */

/** A quick click still shows the whole lift: it stays up at least this long. */
const LINGER_MS = 130;
/** How far a tile leans at most after a pointer that drags away while it is held (px). */
const LEAN = 7;

/** Pressing a small control in a tile (a slider, one of its buttons) only stirs the tile: the control moves by itself. */
function strength(tile: HTMLElement, target: Element) {
  const control = target.closest<HTMLElement>("button, input, [role=slider]");
  if (!control) return "full";
  return control.offsetWidth * control.offsetHeight > (tile.offsetWidth * tile.offsetHeight) / 2 ? "full" : "soft";
}

/** Starts answering clicks on tiles; returns the function that stops it. */
export function trackPresses(): () => void {
  let release: (() => void) | null = null;

  function press(tile: HTMLElement, how: string, x: number, y: number): () => void {
    const at = performance.now();
    // A data attribute, not a class: React writes the tile's classes anew when it switches on.
    tile.dataset.press = how;
    tile.style.setProperty("--px", `${x}px`);
    tile.style.setProperty("--py", `${y}px`);
    return () =>
      window.setTimeout(() => {
        if (tile.dataset.press) tile.dataset.press = "";
        tile.style.removeProperty("--lean-x");
        tile.style.removeProperty("--lean-y");
      }, Math.max(0, LINGER_MS - (performance.now() - at)));
  }

  const tileOf = (e: Event) => {
    const tile = e.target instanceof Element ? e.target.closest<HTMLElement>(".tile") : null;
    return tile && !tile.closest(".editing, .gallery") ? tile : null;
  };

  const down = (e: PointerEvent) => {
    const tile = tileOf(e);
    if (!tile || e.button !== 0) return;
    release?.();
    const how = strength(tile, e.target as Element);
    const box = tile.getBoundingClientRect();
    const letGo = press(tile, how, e.clientX - box.left, e.clientY - box.top);
    const lean = (d: number) => `${LEAN * Math.tanh(d / 90)}px`;
    const move = (ev: PointerEvent) => {
      tile.style.setProperty("--lean-x", lean(ev.clientX - e.clientX));
      tile.style.setProperty("--lean-y", lean(ev.clientY - e.clientY));
    };
    if (how === "full") window.addEventListener("pointermove", move);
    release = () => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
      window.removeEventListener("pointercancel", up);
      window.removeEventListener("blur", up);
      release = null;
      letGo();
    };
    const up = () => release?.();
    window.addEventListener("pointerup", up);
    window.addEventListener("pointercancel", up);
    window.addEventListener("blur", up);
  };
  // Enter or Space: from the middle of the tile. (A mouse click was already answered above.)
  const click = (e: MouseEvent) => {
    const tile = tileOf(e);
    if (tile && e.detail === 0) press(tile, strength(tile, e.target as Element), tile.offsetWidth / 2, tile.offsetHeight / 2)();
  };
  document.addEventListener("pointerdown", down, true);
  document.addEventListener("click", click, true);
  return () => {
    release?.();
    document.removeEventListener("pointerdown", down, true);
    document.removeEventListener("click", click, true);
  };
}
