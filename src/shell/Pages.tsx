import { useEffect, useLayoutEffect, useRef, type ReactNode } from "react";

const reducedMotion = () => matchMedia("(prefers-reduced-motion: reduce)").matches;

/** A pause in the wheel this long (ms) ends one turn of it. */
const QUIET_MS = 180;

/** The home board's pages, side by side in a row that scrolls sideways and snaps to each page. The
 *  scrolling is the browser's own, so a touchpad, a touchscreen or Shift with the mouse wheel moves
 *  the pages under the fingers, smoothly; the plain wheel goes on from a page's end, and Ctrl+←/→, PageUp/PageDown and the dots underneath scroll
 *  to a page. Only the page on screen and its neighbours are drawn (`render`), so the next one is
 *  ready as it slides in and the rest cost nothing. */
export function Pages({
  count,
  page,
  onPage,
  render,
}: {
  count: number;
  page: number;
  onPage: (page: number) => void;
  render: (page: number) => ReactNode;
}) {
  const row = useRef<HTMLDivElement>(null);
  const lastCount = useRef<number | undefined>(undefined);
  // The panel just opened: its first page is there at once, not slid to.
  const opened = useRef(false);
  useEffect(() => {
    const open = () => {
      opened.current = true;
    };
    window.addEventListener("tw-opened", open);
    return () => window.removeEventListener("tw-opened", open);
  }, []);

  /** The page the row is scrolled to (or nearest to). */
  const shown = () => Math.round(row.current!.scrollLeft / row.current!.clientWidth);
  const go = (to: number) => {
    const el = row.current!;
    if (to < 0 || to >= count) return;
    el.scrollTo({ left: to * el.clientWidth, behavior: reducedMotion() ? "instant" : "smooth" });
  };

  // A page picked from outside (opening the panel, adding or removing a page) is shown at once; a
  // dot slides to it.
  useLayoutEffect(() => {
    const el = row.current!;
    const slide = lastCount.current === count && !opened.current && !reducedMotion();
    opened.current = false;
    lastCount.current = count;
    if (shown() !== page) el.scrollTo({ left: page * el.clientWidth, behavior: slide ? "smooth" : "instant" });
  }, [page, count]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const arrow = e.ctrlKey && { ArrowLeft: -1, ArrowRight: 1 }[e.key];
      const by = arrow || { PageUp: -1, PageDown: 1 }[e.key];
      // (Nor behind an open tray, like the one for changing a tile.)
      if (!by || (e.target as Element).closest("input, textarea") || document.querySelector(".tray")) return;
      if (!row.current) return; // another tab is just taking over
      e.preventDefault();
      go(shown() + by);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  });

  // The mouse wheel goes on to the next page from the end of this one (or back from its top). Once for each
  // turn of the wheel or swipe, and only one that starts there, so scrolling down a long page stops at its end.
  useEffect(() => {
    const scroller = row.current!.closest<HTMLElement>(".scroll");
    if (!scroller || count < 2) return;
    let last = 0;
    let ready = false;
    const onWheel = (e: WheelEvent) => {
      // (Sideways is the row's own; a dial or slider under the pointer has used the wheel itself.)
      if (e.defaultPrevented || e.ctrlKey || e.shiftKey || Math.abs(e.deltaY) <= Math.abs(e.deltaX)) return;
      const by = Math.sign(e.deltaY);
      const fresh = e.timeStamp - last > QUIET_MS;
      last = e.timeStamp;
      if (fresh) {
        // The end of this page's tiles: the row is as tall as the tallest page.
        const end = row.current!.children[shown()]?.firstElementChild?.getBoundingClientRect().bottom ?? 0;
        ready = by > 0 ? end <= scroller.getBoundingClientRect().bottom + 1 : scroller.scrollTop <= 0;
      }
      const to = shown() + by;
      if (!ready || to < 0 || to >= count) return;
      ready = false;
      e.preventDefault();
      scroller.scrollTop = 0;
      go(to);
    };
    scroller.addEventListener("wheel", onWheel, { passive: false });
    return () => scroller.removeEventListener("wheel", onWheel);
  }, [count]); // eslint-disable-line react-hooks/exhaustive-deps

  return (
    <div
      ref={row}
      className="pages"
      // Once the row comes to rest on a page, that's the page on screen.
      onScrollEnd={() => shown() !== page && onPage(shown())}
    >
      {Array.from({ length: count }, (_, i) => (
        <div key={i} className="page" aria-hidden={i !== page || undefined} inert={i !== page}>
          {Math.abs(i - page) <= 1 && render(i)}
        </div>
      ))}
    </div>
  );
}

/** The dots under the board, outside what scrolls: one per page, the current one lit. */
export function PageDots({ count, page, onPage }: { count: number; page: number; onPage: (page: number) => void }) {
  return (
    <nav className="page-dots" aria-label="Pages">
      {Array.from({ length: count }, (_, i) => (
        <button
          key={i}
          aria-label={`Page ${i + 1}`}
          title={`Page ${i + 1}`}
          aria-current={i === page ? "page" : undefined}
          onClick={() => onPage(i)}
        />
      ))}
    </nav>
  );
}
