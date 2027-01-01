import { useEffect, useRef, useState, type KeyboardEvent } from "react";

// Segoe Fluent Icons glyphs.
const CHEVRON = String.fromCodePoint(0xe70d);
const CHECK = String.fromCodePoint(0xe73e);

export type Choice = { id: string; label: string; icon?: string; /** Why it can't be picked, in a word. */ off?: string };

/** One of many, as a dropdown: a line with its name and what's picked, and above it, when opened, the list. */
export function Select({ label, choices, value, onChange }: { label: string; choices: Choice[]; value: string; onChange: (id: string) => void }) {
  const [open, setOpen] = useState(false);
  const box = useRef<HTMLDivElement>(null);
  const field = useRef<HTMLButtonElement>(null);
  const picked = choices.find((c) => c.id === value);
  // Opened: the keyboard goes to what's picked (which also scrolls it into view).
  useEffect(() => {
    if (open) box.current!.querySelector<HTMLElement>('[aria-selected="true"], [role="option"]:not(:disabled)')?.focus();
  }, [open]);
  const close = () => {
    setOpen(false);
    field.current?.focus();
  };
  function keys(e: KeyboardEvent) {
    const by = { ArrowDown: 1, ArrowUp: -1 }[e.key];
    if (!open) {
      if (by) (e.preventDefault(), setOpen(true));
      return;
    }
    if (e.key === "Escape") return e.preventDefault(), close(); // (handled: the tray stays open)
    if (e.key === "ArrowLeft" || e.key === "ArrowRight") return e.stopPropagation();
    if (!by) return;
    e.preventDefault();
    const rows = [...box.current!.querySelectorAll<HTMLElement>('[role="option"]:not(:disabled)')];
    rows[(rows.indexOf(document.activeElement as HTMLElement) + by + rows.length) % rows.length]?.focus();
  }
  return (
    <div
      ref={box}
      className="select"
      onKeyDown={keys}
      onBlur={(e) => {
        if (!box.current!.contains(e.relatedTarget)) setOpen(false);
      }}
    >
      <button ref={field} className="select-field" aria-haspopup="listbox" aria-expanded={open} aria-label={`${label}: ${picked?.label ?? ""}`} onClick={() => setOpen(!open)}>
        <span className="select-label">{label}</span>
        <span className="select-value">{picked?.label}</span>
        <span className="icon" aria-hidden>
          {CHEVRON}
        </span>
      </button>
      {open && (
        <div className="select-list" role="listbox" aria-label={label}>
          {choices.map((c) => (
            <button
              key={c.id}
              role="option"
              aria-selected={c.id === value}
              disabled={c.off !== undefined}
              onClick={() => {
                onChange(c.id);
                close();
              }}
            >
              {c.icon && (
                <span className="icon" aria-hidden>
                  {c.icon}
                </span>
              )}
              <span className="grow">{c.label}</span>
              {c.off ? (
                <span className="select-off">{c.off}</span>
              ) : (
                c.id === value && (
                  <span className="icon" aria-hidden>
                    {CHECK}
                  </span>
                )
              )}
            </button>
          ))}
        </div>
      )}
    </div>
  );
}
