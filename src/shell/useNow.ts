import { useEffect, useState } from "react";

/** The current time, ticking every second while `ticking`. Paused while the panel is hidden, caught
 *  up when it shows. */
export function useNow(ticking: boolean) {
  const [now, setNow] = useState(Date.now());
  useEffect(() => {
    if (!ticking) return;
    let timer: number | undefined;
    const tick = () => setNow(Date.now());
    const visibility = () => {
      clearInterval(timer);
      if (document.hidden) return;
      tick();
      timer = window.setInterval(tick, 1000);
    };
    visibility();
    document.addEventListener("visibilitychange", visibility);
    return () => {
      clearInterval(timer);
      document.removeEventListener("visibilitychange", visibility);
    };
  }, [ticking]);
  return now;
}
