import { ChevronDown } from "lucide-react";
import { useEffect, useId, useLayoutEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";

interface Option {
  value: string;
  label: string;
}

interface Props {
  options: Option[];
  value: string;
  onChange: (value: string) => void;
  label: string;
  id?: string;
  className?: string;
  disabled?: boolean;
}

/** A dropdown the app draws itself. It behaves as the native one does:
 *  arrows, Home, End and typing a letter move, Enter picks, Escape leaves. */
export function Select({ options, value, onChange, label, id, className, disabled }: Props) {
  const [open, setOpen] = useState(false);
  const [at, setAt] = useState(0);
  const [place, setPlace] = useState<{ host: Element; style: React.CSSProperties } | null>(null);
  const button = useRef<HTMLButtonElement>(null);
  const list = useRef<HTMLDivElement>(null);
  const listId = useId();
  const current = Math.max(0, options.findIndex((option) => option.value === value));

  useLayoutEffect(() => {
    if (!open || !button.current) return;
    const box = button.current.getBoundingClientRect();
    const below = window.innerHeight - box.bottom;
    const up = below < options.length * 30 + 20 && box.top > below;
    setPlace({
      // Inside an open dialog, anything outside it can't be clicked.
      host: button.current.closest("dialog") ?? document.body,
      style: {
        right: Math.max(8, window.innerWidth - box.right),
        minWidth: box.width,
        maxHeight: (up ? box.top : below) - 16,
        ...(up ? { bottom: window.innerHeight - box.top + 4 } : { top: box.bottom + 4 }),
      },
    });
  }, [open, options.length]);

  useEffect(() => {
    if (!open) return;
    const away = (event: Event) => {
      const target = event.target as Node;
      if (!list.current?.contains(target) && !button.current?.contains(target)) setOpen(false);
    };
    const close = () => setOpen(false);
    document.addEventListener("pointerdown", away, true);
    document.addEventListener("scroll", away, true);
    window.addEventListener("resize", close);
    window.addEventListener("blur", close);
    return () => {
      document.removeEventListener("pointerdown", away, true);
      document.removeEventListener("scroll", away, true);
      window.removeEventListener("resize", close);
      window.removeEventListener("blur", close);
    };
  }, [open]);

  useEffect(() => {
    if (open) list.current?.children[at]?.scrollIntoView({ block: "nearest" });
  }, [open, at, place]);

  const show = () => {
    setAt(current);
    setOpen(true);
  };
  const pick = (index: number) => {
    setOpen(false);
    if (options[index] && options[index].value !== value) onChange(options[index].value);
  };

  // Focus stays on the button throughout; the list says which option is on.
  const onKeyDown = (event: React.KeyboardEvent) => {
    const { key } = event;
    if (!open) {
      if (key === "ArrowDown" || key === "ArrowUp") {
        event.preventDefault();
        event.stopPropagation();
        show();
      }
      return;
    }
    const last = options.length - 1;
    const move: Record<string, number> = { ArrowDown: Math.min(last, at + 1), ArrowUp: Math.max(0, at - 1), Home: 0, End: last };
    if (key in move) setAt(move[key]);
    else if (key === "Enter" || key === " ") pick(at);
    else if (key === "Escape") setOpen(false);
    else if (key === "Tab") return setOpen(false);
    else if (key.length === 1) {
      const found = options.findIndex((_, i) => options[(at + 1 + i) % options.length].label.toLowerCase().startsWith(key.toLowerCase()));
      if (found !== -1) setAt((at + 1 + found) % options.length);
    } else return;
    event.preventDefault();
    event.stopPropagation();
  };

  return (
    <>
      <button
        ref={button}
        type="button"
        id={id}
        className={"select" + (className ? ` ${className}` : "")}
        role="combobox"
        aria-label={label}
        aria-haspopup="listbox"
        aria-expanded={open}
        aria-controls={open ? listId : undefined}
        aria-activedescendant={open ? `${listId}-${at}` : undefined}
        disabled={disabled}
        onClick={() => (open ? setOpen(false) : show())}
        onKeyDown={onKeyDown}
        onBlur={() => setOpen(false)}
      >
        <span>{options[current]?.label}</span>
        <ChevronDown size={13} aria-hidden="true" />
      </button>
      {open &&
        place &&
        createPortal(
          <div className="select-list" id={listId} role="listbox" aria-label={label} ref={list} style={place.style} onPointerDown={(event) => event.preventDefault()}>
            {options.map((option, i) => (
              <div
                key={option.value}
                id={`${listId}-${i}`}
                role="option"
                aria-selected={i === current}
                className={i === at ? "at" : undefined}
                onPointerMove={() => i !== at && setAt(i)}
                onClick={() => pick(i)}
              >
                {option.label}
              </div>
            ))}
          </div>,
          place.host,
        )}
    </>
  );
}
