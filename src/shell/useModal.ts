import { useEffect, useLayoutEffect, useRef } from "react";

/** For a tray over the board: the keyboard goes into it and stays there (everything beside it is made
 *  inert), and back to what opened it when it closes. `step`: moving on inside it starts at its top again. */
export function useModal(step?: unknown) {
  const tray = useRef<HTMLElement>(null);
  useLayoutEffect(() => {
    const from = document.activeElement as HTMLElement | null;
    const rest: HTMLElement[] = [];
    for (let el: HTMLElement = tray.current!; el.tagName !== "MAIN"; el = el.parentElement!)
      for (const other of el.parentElement!.children as Iterable<HTMLElement>)
        if (other !== el && !other.inert && !other.matches(".scrim")) {
          other.inert = true;
          rest.push(other);
        }
    return () => {
      rest.forEach((el) => (el.inert = false));
      if (from?.isConnected) from.focus();
    };
  }, []);
  useEffect(() => tray.current!.focus(), [step]);
  return tray;
}
