/** The tab bar's drop: the lit tab comes loose, follows the pointer along the tab bar, picking each tab it
 *  passes, and settles again. In the Glass look (`liquid`) it lifts into a lens of clear glass on the way; in
 *  the other looks it keeps the lit tab's own size and style.
 *
 *  The lens shows a second copy of the icons, enlarged and bent towards its rim, and cuts the real ones away
 *  under itself so nothing is seen twice. Only the page's own icons are bent: the desktop behind the panel
 *  is drawn by Windows and never reaches the page. Nothing exists or runs while the drop is at rest. */

/** The drop's size when fully lifted, in px; how much it enlarges, and how far its rim bends (px). */
const WIDTH = 86;
const HEIGHT = 48;
/** Its corners, fully lifted (px); at rest it has the lit tab's. */
const RADIUS = 16;
const ZOOM = 1.28;
const BEND = 9.5;
/** How far the bar stretches at most when dragged past an end (px): the panel ends 10 px to its right. */
const PULL = 10;
/** How long it stays lifted after letting go, so a quick press still shows it travel. */
const LINGER_MS = 170;

export type Drop = { settle: () => void; remove: () => void };

const mix = (a: number, b: number, t: number) => a + (b - a) * t;
const clamp = (v: number, min: number, max: number) => Math.min(max, Math.max(min, v));

/** A value that swings to `to`, like a weight on a spring. */
function spring(stiffness: number, damping: number) {
  return {
    v: 0,
    to: 0,
    speed: 0,
    /** Moves on by `dt` seconds; false once it has come to rest. */
    step(dt: number): boolean {
      for (let i = 0; i < 4; i++) {
        this.speed += (((this.to - this.v) * stiffness - this.speed * damping) * dt) / 4;
        this.v += (this.speed * dt) / 4;
      }
      if (Math.abs(this.to - this.v) > 0.003 || Math.abs(this.speed) > 0.05) return true;
      this.v = this.to;
      this.speed = 0;
      return false;
    },
  };
}

/** The filter that bends: a picture whose red and green say how far each point looks sideways and down
 *  (towards the middle, more so nearer the rim), used three times, a touch stronger each time, so the
 *  colours part slightly at the edge. */
let filter: { set: (width: number, height: number, bend: number) => void } | null = null;
function bendFilter() {
  if (filter) return filter;
  // Drawn at twice the size. The bend follows rounder corners than the drop has: along its own, tighter
  // ones the direction would jump at the diagonals. It reaches in as far as the middle line.
  const [w, h, r] = [WIDTH * 2, HEIGHT * 2, HEIGHT];
  const canvas = Object.assign(document.createElement("canvas"), { width: w, height: h });
  const ctx = canvas.getContext("2d")!;
  const map = ctx.createImageData(w, h);
  for (let y = 0, i = 0; y < h; y++) {
    for (let x = 0; x < w; x++, i += 4) {
      // From the pill's middle line: how far out this point is (1 at the rim), and which way.
      const dx = x + 0.5 - clamp(x + 0.5, r, w - r);
      const dy = y + 0.5 - r;
      const far = Math.hypot(dx, dy) || 1;
      const bend = 127 * Math.min(1, far / r) ** 2;
      map.data.set([128 - (bend * dx) / far, 128 - (bend * dy) / far, 128, 255], i);
    }
  }
  ctx.putImageData(map, 0, 0);
  const only = ["1 0 0 0 0 0 0 0 0 0 0 0 0 0 0", "0 0 0 0 0 0 1 0 0 0 0 0 0 0 0", "0 0 0 0 0 0 0 0 0 0 0 0 1 0 0"];
  const holder = document.createElement("div");
  holder.innerHTML = `<svg width="0" height="0" style="position:absolute" aria-hidden="true"><filter id="drop-bend" filterUnits="userSpaceOnUse"
    primitiveUnits="userSpaceOnUse" color-interpolation-filters="sRGB" x="0" y="0"><feImage href="${canvas.toDataURL()}" preserveAspectRatio="none" x="0" y="0" result="map"/>
    ${only.map((channel, i) => `<feDisplacementMap in="SourceGraphic" in2="map" xChannelSelector="R" yChannelSelector="G" result="d${i}"/><feColorMatrix in="d${i}" values="${channel} 0 0 0 1 0" result="c${i}"/>`).join("")}
    <feBlend in="c0" in2="c1" mode="screen" result="rg"/><feBlend in="rg" in2="c2" mode="screen"/></filter></svg>`;
  document.body.append(holder.firstElementChild!);
  const el = document.getElementById("drop-bend")!;
  const sized = [el, el.querySelector("feImage")!];
  const maps = el.querySelectorAll("feDisplacementMap");
  filter = {
    set(width, height, bend) {
      for (const s of sized) {
        s.setAttribute("width", String(width));
        s.setAttribute("height", String(height));
      }
      maps.forEach((m, i) => m.setAttribute("scale", String(2 * bend * (0.95 + 0.05 * i))));
    },
  };
  return filter;
}

/** Gives `nav` (the tab bar) its drop. `pick` is called with each tab it is pressed on, dragged over or
 *  let go on. */
export function makeDrop(nav: HTMLElement, pick: (i: number) => void, liquid: boolean): Drop {
  const row = nav.firstElementChild as HTMLElement;
  const buttons = [...row.children] as HTMLElement[];
  const middle = (b: HTMLElement) => row.offsetLeft + b.offsetLeft + b.offsetWidth / 2;
  const lit = () => buttons.findIndex((b) => b.classList.contains("on"));
  const x = spring(420, 31);
  const lift = spring(330, 24);
  /** How far it is dragged past an end: the whole bar stretches after it. */
  const pull = spring(260, 17);
  let el: HTMLElement | null = null;
  let copy: HTMLElement;
  let target = 0;
  let frame = 0;
  let last = 0;
  let linger = 0;
  let held = false;
  /** The lit tab's corners. */
  let corner = 0;

  function draw() {
    if (!el) return;
    const small = buttons[target];
    const t = clamp(lift.v, 0, 1.2);
    const clear = Math.min(1, t);
    const fast = Math.min(0.3, Math.abs(x.speed) / 3200) * clear;
    const w = mix(small.offsetWidth, WIDTH, t) * (1 + fast);
    const h = mix(small.offsetHeight, HEIGHT, t) * (1 - fast * 0.55);
    const zoom = mix(1, ZOOM, t);
    const cy = nav.offsetHeight / 2;
    const left = x.v - w / 2;
    const top = cy - h / 2;
    el.style.cssText = `width:${w}px;height:${h}px;transform:translate(${left}px,${top}px);--clear:${clear}`;
    copy.style.width = `${row.offsetWidth}px`;
    copy.style.transform = `translate(${w / 2 - (x.v - row.offsetLeft) * zoom}px,${h / 2 - (cy - row.offsetTop) * zoom}px) scale(${zoom})`;
    if (liquid) bendFilter().set(w, h, BEND * t);
    // The real icons are cut away under it: the whole row, minus its outline.
    const r = mix(Math.min(corner, small.offsetHeight / 2), RADIUS, clear);
    el.style.borderRadius = `${r}px`;
    const [a, b, c, d] = [left - row.offsetLeft + r, left - row.offsetLeft + w - r, top - row.offsetTop, top - row.offsetTop + h];
    row.style.clipPath = `path(evenodd,"M-20-20H${row.offsetWidth + 20}V${row.offsetHeight + 20}H-20ZM${a} ${c}H${b}a${r} ${r} 0 0 1 ${r} ${r}V${d - r}a${r} ${r} 0 0 1 ${-r} ${r}H${a}a${r} ${r} 0 0 1 ${-r} ${-r}V${c + r}a${r} ${r} 0 0 1 ${r} ${-r}Z")`;
    nav.style.transformOrigin = pull.v < 0 ? "100% 50%" : "0% 50%";
    nav.style.scale = pull.v ? `${1 + Math.abs(pull.v) / nav.offsetWidth} ${1 - Math.abs(pull.v) / 400}` : "";
  }

  function tick(now: number) {
    const dt = Math.min(0.032, (now - last) / 1000);
    last = now;
    const moving = [x.step(dt), lift.step(dt), pull.step(dt)].some(Boolean);
    draw();
    frame = moving ? requestAnimationFrame(tick) : 0;
    if (!moving) settle();
  }
  function wake() {
    if (frame) return;
    last = performance.now();
    frame = requestAnimationFrame(tick);
  }

  /** Takes the drop away once it lies still on the tab that is lit: from then on that tab is all there is. */
  function settle() {
    if (!el || held || frame || lift.v > 0 || lit() !== target) return;
    drop();
  }
  function drop() {
    cancelAnimationFrame(frame);
    clearTimeout(linger);
    frame = 0;
    el?.remove();
    el = null;
    nav.classList.remove("lifted");
    row.style.clipPath = nav.style.scale = nav.style.transformOrigin = "";
  }

  function raise() {
    clearTimeout(linger);
    if (!el) {
      el = document.createElement("div");
      el.className = "drop";
      el.inert = true;
      // The lit tab as it always looks (a `button.on` in `.tabs`), fading into clear glass.
      el.innerHTML = '<button class="on"></button><div class="drop-view"><div class="drop-bent"></div></div><i></i>';
      copy = row.cloneNode(true) as HTMLElement;
      copy.style.clipPath = "";
      el.querySelector(".drop-bent")!.append(copy);
      nav.append(el);
      nav.classList.add("lifted");
      target = Math.max(0, lit());
      corner = parseFloat(getComputedStyle(buttons[target]).borderTopLeftRadius) || 0;
      x.v = x.to = middle(buttons[target]);
      x.speed = lift.v = lift.speed = pull.v = pull.speed = 0;
    }
    lift.to = liquid ? 1 : 0;
  }

  function down(e: PointerEvent) {
    if (e.button !== 0 || held || matchMedia("(prefers-reduced-motion: reduce)").matches) return;
    const edge = nav.getBoundingClientRect().left;
    const first = middle(buttons[0]);
    const end = middle(buttons[buttons.length - 1]);
    const nearest = (at: number) => buttons.reduce((best, b, i) => (Math.abs(middle(b) - at) < Math.abs(middle(buttons[best]) - at) ? i : best), 0);
    const width = nav.offsetWidth;
    // With the pointer captured, the click that follows goes to the bar, not to a button: `pick` below stands in for it.
    nav.setPointerCapture(e.pointerId);
    held = true;
    raise();
    target = nearest(e.clientX - edge);
    x.to = middle(buttons[target]);
    draw();
    wake();
    pick(target);
    let dragged = false;
    const move = (ev: PointerEvent) => {
      if (!dragged && Math.abs(ev.clientX - e.clientX) < 4) return;
      dragged = true;
      const at = ev.clientX - edge;
      const over = at < 0 ? at : at > width ? at - width : 0;
      if (liquid) pull.to = Math.sign(over) * PULL * (1 - 1 / (Math.abs(over) / 40 + 1));
      x.to = clamp(at, first, end) - pull.to * 1.2; // held back a little, so it stays inside the panel
      if (nearest(at) !== target) pick((target = nearest(at)));
      wake();
    };
    const up = (ev: PointerEvent) => {
      nav.removeEventListener("pointermove", move);
      nav.removeEventListener("pointerup", up);
      nav.removeEventListener("pointercancel", up);
      held = false;
      target = ev.type === "pointerup" ? nearest(ev.clientX - edge) : Math.max(0, lit());
      x.to = middle(buttons[target]);
      pull.to = 0;
      wake();
      linger = window.setTimeout(() => {
        lift.to = 0;
        wake();
      }, LINGER_MS);
      if (ev.type === "pointerup") pick(target);
    };
    nav.addEventListener("pointermove", move);
    nav.addEventListener("pointerup", up);
    nav.addEventListener("pointercancel", up);
  }

  nav.addEventListener("pointerdown", down);
  return {
    settle,
    remove() {
      nav.removeEventListener("pointerdown", down);
      drop();
    },
  };
}
