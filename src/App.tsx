import { getVersion } from "@tauri-apps/api/app";
import { startTransition, Suspense, useEffect, useLayoutEffect, useRef, useState } from "react";
import { commands, events, type ModuleId, type Settings } from "./bindings";
import { categories, modules, tileModule, type Category } from "./modules";
import { AddTiles, ChangeTile } from "./shell/AddTiles";
import { add, moveToPage, pack, resize, type Placed } from "./shell/board";
import { Guard } from "./shell/Guard";
import { Board, pagesToShow } from "./shell/HomeBoard";
import { ModulesPage } from "./shell/ModulesPage";
import { PageDots, Pages } from "./shell/Pages";
import { PagesOverview } from "./shell/PagesOverview";
import { FAILED } from "./shell/report";
import { Num } from "./shell/Tile";
import { SettingsPage, useSave } from "./shell/Settings";
import { SettingsContext } from "./shell/SettingsContext";
import { Setup } from "./shell/Setup";
import { Tabs } from "./shell/Tabs";
import { Title } from "./shell/Title";
import { UpdateNotice, WhatsNew } from "./shell/UpdateNotice";
import "./shell/liquid.css";
import "./shell/dot.css";
import "./shell/glass.css";
import "./shell/glass-widgets.css";
import type { TileOption } from "./shell/options";
import { PowerMenu } from "./shell/PowerMenu";
import { trackGlassShapes } from "./shell/glassShapes";
import { trackPresses } from "./shell/press";
import "./shell/island.css";
import { Pending, settled } from "./shell/useLive";

// Segoe Fluent Icons glyphs.
const HOME = String.fromCodePoint(0xe80f);
const GEAR = String.fromCodePoint(0xe713);
const POWER = String.fromCodePoint(0xe7e8);
const BACK = String.fromCodePoint(0xe72b);
const ADD = String.fromCodePoint(0xe710);
const RESET = String.fromCodePoint(0xe72c);
const EDIT = String.fromCodePoint(0xe70f);

/** Pages on the home board, at most. */
const MAX_PAGES = 5;

/** How long the mouse can be outside an edge-opened panel before it closes. */
const LEAVE_MS = 400;
/** …and how long it stays if the mouse never comes in (it rested on the edge, then went elsewhere). */
const NEVER_ENTERED_MS = 1500;
/** How long the line about a switch that didn't work stays. */
const FAILED_MS = 8000;

// The tiles' entrance (island.css) waits for the first open; Rust starts and clears it, and sets this again each time the panel hides.
document.documentElement.dataset.island = "pre";

function App() {
  const [settings, setSettings] = useState<Settings | null>(null);
  // Home, a category's tab, Settings, or the Modules page (opened from Settings).
  const [view, setView] = useState<"home" | Category | "settings" | "modules">("home");
  /** The module whose tile was tapped: its tab opens on it. */
  const [goTo, setGoTo] = useState<ModuleId | null>(null);
  // Edit mode on Home, its list of tiles to add, and its overview of pages.
  const [editing, setEditing] = useState(false);
  const [adding, setAdding] = useState(false);
  const [powerMenu, setPowerMenu] = useState(false);
  /** The id of the tile whose gallery (the resize button) is open. */
  const [changing, setChanging] = useState<string | null>(null);
  const [overview, setOverview] = useState(false);
  // Reset asks once more before it throws the layout away.
  const [confirmReset, setConfirmReset] = useState(false);
  // The home board's page on screen.
  const [page, setPage] = useState(0);

  const [version, setVersion] = useState("");
  // Why a tile's switch didn't work (shell/report.ts), until it times out or the panel opens again.
  const [failed, setFailed] = useState<{ text: string } | null>(null);

  useEffect(() => {
    const show = (e: Event) => setFailed({ text: (e as CustomEvent<string>).detail }); // (a new object, so the same line again gets its full time)
    window.addEventListener(FAILED, show);
    return () => window.removeEventListener(FAILED, show);
  }, []);
  useEffect(() => {
    if (!failed) return;
    const timer = setTimeout(() => setFailed(null), FAILED_MS);
    return () => clearTimeout(timer);
  }, [failed]);

  useEffect(() => {
    commands.getSettings().then(setSettings);
    getVersion().then(setVersion);
  }, []);

  useEffect(() => {
    // Opened from the screen's edge: close it once the mouse has left (and not come back, or
    // clicked in, within LEAVE_MS), or if it never comes in at all.
    // (A click in it keeps it, like a tray-opened panel. Not document.hasFocus(): WebView2 can
    // report focus for a window that was never clicked.)
    let leave: number | undefined;
    let clicked = false;
    const close = (after: number) => {
      // Rust says no while the pointer is beside it (still on the edge): try again shortly.
      leave = window.setTimeout(() => clicked || commands.hidePanel().then((hid) => hid || close(LEAVE_MS)), after);
    };
    const click = () => {
      clicked = true;
    };
    const left = () => close(LEAVE_MS);
    const back = () => clearTimeout(leave);
    const root = document.documentElement;
    const unlisten = events.panelShown.listen((e) => {
      const { backdrop, hover, no_blur } = e.payload;
      // Glass: Energy saver took the blur away (until the app restarts), so the tint goes solid.
      if (no_blur) root.dataset.solid = "1";
      // Transparent looks: how bright it is behind the panel (0–1), for the glass's strength.
      if (backdrop !== null) root.style.setProperty("--backdrop", String(backdrop / 100));
      window.dispatchEvent(new Event("tw-opened"));
      clearTimeout(leave);
      clicked = false;
      root.removeEventListener("mouseleave", left);
      root.removeEventListener("mouseenter", back);
      root.removeEventListener("pointerdown", click);
      if (hover) {
        root.addEventListener("mouseleave", left);
        root.addEventListener("mouseenter", back);
        root.addEventListener("pointerdown", click);
        close(NEVER_ENTERED_MS);
      }
      setView("home"); // every open starts on the main view, like Windows' own flyouts
      setPage(0);
      setPowerMenu(false);
      setEditing(false);
      setAdding(false);
      setChanging(null);
      setOverview(false);
      setFailed(null);
      // Report click-to-drawn time: two animation frames means the browser has really drawn.
      requestAnimationFrame(() => requestAnimationFrame(() => commands.panelPainted()));
      // The tiles come in once they all have their data (Rust waits for this, but not for long).
      settled().then(() => commands.panelReady());
    });
    return () => {
      unlisten.then((stop) => stop());
    };
  }, []);

  // The tray menu's Settings line: Rust opens the panel, then sends this.
  useEffect(() => {
    const unlisten = events.showSettings.listen(() => setView("settings"));
    return () => {
      unlisten.then((stop) => stop());
    };
  }, []);

  // Esc steps out: from the power menu, from the tray of tiles to add or the pages, then out of edit mode, then from a page
  // back to Home, and from Home it closes the panel. (A control that used Esc itself, like cancelling a
  // shortcut or closing a list, has already handled it.)
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "Escape" || e.defaultPrevented) return;
      if (powerMenu) setPowerMenu(false);
      else if (editing && changing) setChanging(null);
      else if (editing) (adding ? setAdding : overview ? setOverview : setEditing)(false);
      else if (view !== "home") setView("home");
      else commands.closePanel();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [editing, adding, changing, overview, view, powerMenu]);

  // The look's classes: on the panel, so cards and controls can use its colours (--accent), and on
  // html, so the page behind the panel (the scrollbar's strip) gets the same background.
  const lookClass =
    settings &&
    `look-${settings.look} bg-${settings.preset} accent-${settings.look === "glass" ? settings.glassAccent : settings.accent}${settings.transparent && settings.look === "dot" && !(view === "home" && editing) ? " clear" : ""}${settings.look === "glass" && settings.glassClear ? " glass-clear" : ""}${settings.look === "glass" && settings.glassVivid ? " glass-vivid" : ""}${settings.singleHue ? " flat" : ""}${settings.plainBackground ? " plain" : ""}${view === "home" && editing ? " editing" : ""}`;
  useEffect(() => {
    document.documentElement.className = lookClass ?? "";
  }, [lookClass]);

  // Glass: a lens under every tile, card and bar (shell/glassShapes.ts), and tiles that answer a press (shell/press.ts).
  const glass = settings?.look === "glass";
  useEffect(() => {
    if (!glass) return;
    const stop = [trackGlassShapes(), trackPresses()];
    return () => stop.forEach((s) => s());
  }, [glass]);

  // Picking or dragging along the tab bar goes through the pages, each sliding in from its side.
  const scroller = useRef<HTMLDivElement>(null);
  const slideFrom = useRef(0);
  useLayoutEffect(() => {
    const from = slideFrom.current;
    slideFrom.current = 0;
    if (!from || matchMedia("(prefers-reduced-motion: reduce)").matches) return;
    const page = scroller.current!;
    page.getAnimations().forEach((a) => a.cancel());
    page.animate([{ translate: `${from * 56}px 0`, opacity: 0 }, { translate: "0 0", opacity: 1 }], { duration: 260, easing: "cubic-bezier(0.23, 1, 0.32, 1)" });
    page.scrollTop = 0;
  }, [view]);

  // The very first start: the panel opens by itself, since Windows hides a new tray icon among the others.
  const firstRun = settings !== null && !settings.onboarded && settings.lastSeenVersion === null;
  useEffect(() => {
    if (firstRun) commands.openPanel();
  }, [firstRun]);

  const { save, error } = useSave({ onChange: setSettings });

  // A fresh install (setup not done yet) has nothing new to read about: note the version silently.
  // (A 0.3.0 file has no version yet but is onboarded, so its first update still shows the note.)
  const fresh = settings && !settings.onboarded && settings.lastSeenVersion !== version && version !== "";
  useEffect(() => {
    if (fresh) save({ ...settings, lastSeenVersion: version });
  }, [fresh]); // eslint-disable-line react-hooks/exhaustive-deps

  // The button that led here is gone from the page: the keyboard and a screen reader start at the new title.
  const heading = useRef<HTMLHeadingElement>(null);
  useEffect(() => {
    if (document.activeElement === document.body) heading.current?.focus();
  }, [view, editing]);

  // Settings arrive within milliseconds of startup, long before anyone opens the panel.
  if (!settings) return null;

  // The registry's order, not the order modules were switched on in.
  const enabled = (Object.keys(modules) as ModuleId[]).filter((id) => settings.enabledModules.includes(id));
  // Categories with a page to show. Quick toggles has none, so it only appears on Home.
  const tabs = (Object.keys(categories) as Category[]).filter((c) =>
    enabled.some((id) => modules[id].category === c && modules[id].Panel),
  );
  const auto = settings.autoArrange;
  const pages = pagesToShow(settings.pages, enabled, auto);
  // A page removed (or a settings file with fewer) leaves the last one on screen.
  const current = Math.min(page, pages.length - 1);
  const tiles = pages[current];
  /** `next` with the tiles of modules that are off, which aren't shown but come back with their module. */
  const withHidden = (next: Placed[][]) =>
    next.map((p, i) => [...p, ...(settings.pages?.[i] ?? []).filter((t) => !enabled.includes(tileModule(t.id)))]);
  /** The tile just added or changed, with what it shows (the two-reading tile). */
  const withReadings = (board: Placed[], id: string, readings?: TileOption["readings"]) =>
    board.map((t) => (t.id === id ? { ...t, readings: readings ?? null } : t));
  // Every change to the board is saved straight away, on the page on screen unless `at` says another.
  const setBoard = (board: Placed[], at = current) => save({ ...settings, pages: withHidden(pages.map((p, i) => (i === at ? board : p))) });
  /** Saves the pages and shows page `show`. */
  const setPages = (next: Placed[][], show: number) => {
    save({ ...settings, pages: next });
    setPage(show);
  };
  const showTile = (id: string) => {
    const i = pages.findIndex((p) => p.some((t) => t.id === id));
    if (i < 0) return;
    setView("home");
    setPage(i);
  };
  const editHome = view === "home" && editing;
  const tabbed = view !== "settings" && view !== "modules" && !editHome;
  // The welcome screen shows the name large instead.
  const title = editHome
    ? "Edit home"
    : view === "home"
      ? enabled.length > 0
        ? "Traywise"
        : ""
      : view === "settings"
        ? "Settings"
        : view === "modules"
          ? "Modules"
          : categories[view].name;

  const name = (
    <h1
      ref={heading}
      tabIndex={-1}
      className={view === "home" && enabled.length > 0 && !editHome ? "grow wordmark" : "grow"}
      title={editHome ? (pages.length > 1 ? "Drag to move, or to another page" : "Drag to move, corner to resize") : undefined}
    >
      {title}
    </h1>
  );

  const panelClass = `panel ${lookClass}`;

  if (!settings.onboarded) {
    return (
      <main className={panelClass}>
        <Setup settings={settings} onChange={setSettings} />
      </main>
    );
  }

  return (
    <SettingsContext.Provider value={{ settings, save, showTile }}>
    <main className={`${panelClass} fixed`}>
      {glass && settings.glassWallpaper === "tray" && <div className="glass-tray" />}
      <header className="row">
        {!tabbed && !editHome && (
          <button
            className="icon-button"
            aria-label="Back"
            title="Back"
            onClick={() => setView(view === "modules" ? "settings" : "home")}
          >
            {BACK}
          </button>
        )}
        {tabbed && enabled.length > 0 ? (
          <Title view={view} enabled={enabled} line={settings.titleLine}>
            {name}
          </Title>
        ) : (
          name
        )}
        {editHome && (
          <>
            <button className="add-tiles" title="Add tiles" onClick={() => setAdding(true)}>
              <span className="icon" aria-hidden>
                {ADD}
              </span>
              Add
            </button>
            <button className="primary" onClick={() => setEditing(false)}>
              Done
            </button>
          </>
        )}
        {tabbed && (
          <>
            {view === "home" && enabled.length > 0 && (
              <button className="icon-button" aria-label="Edit home" title="Edit home" onClick={() => setEditing(true)}>
                {EDIT}
              </button>
            )}
            <button className="icon-button" aria-label="Settings" title="Settings" onClick={() => setView("settings")}>
              {GEAR}
            </button>
            <button className="icon-button" aria-label="Power" title="Power" aria-haspopup="dialog" onClick={() => setPowerMenu(true)}>
              {POWER}
            </button>
          </>
        )}
      </header>

      {tabbed && tabs.length > 0 && (
        <Tabs
          tabs={[{ id: "home", name: "Home", icon: HOME }, ...tabs.map((t) => ({ id: t, ...categories[t] }))]}
          value={view}
          onPick={(t, side) => {
            slideFrom.current = side;
            startTransition(() => (setView(t as "home" | Category), setGoTo(null)));
          }}
          liquid={glass}
        />
      )}

      {editHome && (
        <div className="row edit-bar">
          <label className="row grow">
            <span className="grow">Auto-arrange</span>
            <input
              type="checkbox"
              checked={auto}
              onChange={(e) =>
                save({ ...settings, autoArrange: e.target.checked, pages: withHidden(e.target.checked ? pages.map(pack) : pages) })
              }
            />
          </label>
          <button
            className={confirmReset ? "on" : "icon-button"}
            aria-label={confirmReset ? undefined : "Reset"}
            title="Back to the tiles Traywise starts with"
            onBlur={() => setConfirmReset(false)}
            onClick={() => {
              if (!confirmReset) return setConfirmReset(true);
              setConfirmReset(false);
              save({ ...settings, pages: null, autoArrange: true }); // back to the default board, one page
            }}
          >
            {confirmReset ? "Reset all?" : RESET}
          </button>
          <button title="All pages" onClick={() => setOverview(true)}>
            Page <Num text={String(current + 1)} />/<Num text={String(pages.length)} />
          </button>
        </div>
      )}

      <div className="scroll" ref={scroller}>
      <UpdateNotice />
      {view === "home" && <WhatsNew version={version} />}
      {/* Around the whole page, with startTransition: the old page stays until the new one is loaded. A fallback
          inside each card would show it empty for 300 ms, React's least time between two loading steps. */}
      <Suspense fallback={<Pending />}>
      {view === "settings" ? (
        <SettingsPage settings={settings} onChange={setSettings} />
      ) : view === "modules" ? (
        <ModulesPage settings={settings} onChange={setSettings} />
      ) : view !== "home" ? (
        <CategoryPage ids={enabled.filter((id) => modules[id].category === view)} goTo={goTo} />
      ) : enabled.length === 0 ? (
        <div className="welcome">
          <p className="welcome-name">Traywise</p>
          <p className="hint">Pick the modules you want, and they'll show up here.</p>
          <button onClick={() => setView("modules")}>Choose modules</button>
        </div>
      ) : (
        <Pages
          count={pages.length}
          page={current}
          onPage={setPage}
          render={(i) =>
            pages[i].length === 0 ? (
              <div className="welcome">
                <p className="hint">{pages.length > 1 ? "This page is empty." : "Your home is empty."}</p>
                <button onClick={() => (setEditing(true), setAdding(true))}>Add tiles</button>
              </div>
            ) : (
              <Board
                tiles={pages[i]}
                open={(id) => startTransition(() => (setView(modules[id].category), setGoTo(id)))}
                editing={editing}
                auto={auto}
                onChange={(board) => setBoard(board, i)}
                onChangeTile={(t) => setChanging(t.id)}
                onLongPress={() => setEditing(true)}
                pages={pages.length}
                page={i}
                canAddPage={pages.length < MAX_PAGES}
                // A new page (`to` is one past the last) goes at the end.
                onMoveToPage={(id, to) => save({ ...settings, pages: withHidden(moveToPage([...pages, ...(to === pages.length ? [[]] : [])], id, current, to, auto)) })}
              />
            )
          }
        />
      )}
      </Suspense>
      {editHome && overview && (
        <PagesOverview
          pages={pages}
          current={current}
          canAdd={pages.length < MAX_PAGES}
          onGo={(i) => (setPage(i), setOverview(false))}
          onChange={setPages}
          onClose={() => setOverview(false)}
        />
      )}
      </div>
      {view === "home" && enabled.length > 0 && pages.length > 1 && <PageDots count={pages.length} page={current} onPage={setPage} />}
      {powerMenu && <PowerMenu onClose={() => setPowerMenu(false)} />}
      {editHome && adding && (
        <AddTiles
          enabled={enabled}
          tiles={pages.flat()}
          onAdd={({ id, size, readings }) => {
            const [w, h] = size.split("x").map(Number);
            setBoard(withReadings(add(tiles, id, w, h, auto), id, readings));
            setAdding(false);
            // It may land below what's on screen.
            requestAnimationFrame(() => document.querySelector(`[data-id="${CSS.escape(id)}"]`)?.scrollIntoView({ block: "nearest" }));
          }}
          onClose={() => setAdding(false)}
          openModules={() => (setAdding(false), setEditing(false), setView("modules"))}
        />
      )}
      {editHome && changing && tiles.some((t) => t.id === changing) && (
        <ChangeTile
          tile={tiles.find((t) => t.id === changing)!}
          tiles={pages.flat()}
          onPick={({ id, size, readings }) => {
            const [w, h] = size.split("x").map(Number);
            setBoard(withReadings(resize(tiles, changing, w, h, auto, id), id, readings));
            setChanging(null);
          }}
          onClose={() => setChanging(null)}
        />
      )}
      {view === "home" && error && <p className="error">{error}</p>}
      {failed && (
        <p className="error" role="alert">
          {failed.text}
        </p>
      )}
    </main>
    </SettingsContext.Provider>
  );
}

/** A category's tab: the page of each of its modules that's on, one card each. */
function CategoryPage({ ids, goTo }: { ids: ModuleId[]; goTo: ModuleId | null }) {
  const target = useRef<HTMLElement>(null);
  // Once the cards above have their data, or they'd push it down again.
  useEffect(() => {
    let here = true;
    settled().then(() => here && target.current?.scrollIntoView({ block: "start" }));
    return () => {
      here = false;
    };
  }, [goTo]);
  return ids.map((id) => {
    const { name, Panel } = modules[id];
    if (!Panel) return null;
    return (
      <section key={id} ref={id === goTo ? target : undefined}>
        <h2>{name}</h2>
        <Guard fallback={<p className="error">{name} couldn't be shown. Restarting Traywise may help.</p>}>
          <Panel />
        </Guard>
      </section>
    );
  });
}

export default App;
