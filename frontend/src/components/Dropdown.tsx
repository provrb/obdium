import { useRef, type CSSProperties, type KeyboardEvent, type ReactNode } from "react";
import { useStore } from "../lib/store";
import { toggleDropdown, ui } from "../state/ui";

export interface DropdownItem {
  value: string;
  label: string;
  className?: string;
}

interface Props {
  /** Unique across the app: only one menu is open at a time. */
  menuKey: string;
  items: DropdownItem[];
  /** What the toggle shows. */
  text: string;
  onSelect: (value: string, label: string) => void;
  className?: string;
  id?: string;
  toggleId?: string;
  menuId?: string;
  style?: CSSProperties;
  /** Shown above the toggle: a label, or a label row. */
  header?: ReactNode;
  /** Entries after the items, such as the serial port's OTHER PORT field. */
  extra?: ReactNode;
  stopMenuClicks?: boolean;
  disabled?: boolean;
  /** A line under the toggle. */
  hint?: ReactNode;
}

/** The app's dropdown: a toggle button over a list (styles in buttons.css). */
export function Dropdown(props: Props) {
  const open = useStore(ui, (s) => s.openDropdown === props.menuKey);
  const root = useRef<HTMLDivElement>(null);
  const toggle = () => root.current?.querySelector<HTMLElement>(".dropdown-toggle");

  const pick = (item: DropdownItem) => {
    ui.set({ openDropdown: null });
    props.onSelect(item.value, item.label);
  };
  // Arrows open the list and move through it, Enter picks, Escape leaves.
  const onKeyDown = (event: KeyboardEvent) => {
    const { key } = event;
    if ((event.target as HTMLElement).closest("input")) return;
    if (key === "Escape" && open) {
      ui.set({ openDropdown: null });
      toggle()?.focus();
    } else if (key === "ArrowDown" || key === "ArrowUp") {
      if (props.disabled) return;
      if (!open) toggleDropdown(props.menuKey);
      // The list is only drawn, and focusable, after this.
      requestAnimationFrame(() => {
        const items = [...(root.current?.querySelectorAll<HTMLElement>("[role=option]") ?? [])];
        const at = items.indexOf(document.activeElement as HTMLElement);
        const next = at === -1 ? Math.max(0, items.findIndex((item) => item.ariaSelected === "true")) : at + (key === "ArrowDown" ? 1 : -1);
        items[Math.max(0, Math.min(items.length - 1, next))]?.focus();
      });
    } else return;
    event.preventDefault();
    event.stopPropagation();
  };

  return (
    <div ref={root} className={props.className ?? "dropdown"} id={props.id} style={props.style} onKeyDown={onKeyDown}>
      {props.header}
      <button
        type="button"
        className="dropdown-toggle"
        id={props.toggleId}
        disabled={props.disabled}
        aria-haspopup="listbox"
        aria-expanded={open}
        onClick={(event) => {
          event.stopPropagation();
          toggleDropdown(props.menuKey);
        }}
      >
        {props.text}
      </button>
      <ul
        className="dropdown-menu"
        role="listbox"
        id={props.menuId}
        style={{ display: open ? "block" : "none" }}
        onClick={(event) => {
          if (props.stopMenuClicks) event.stopPropagation();
        }}
      >
        {props.items.map((item) => (
          <li
            key={item.value}
            data-value={item.value}
            className={item.className}
            role="option"
            aria-selected={item.label === props.text}
            tabIndex={-1}
            onClick={() => pick(item)}
            onKeyDown={(event) => {
              if (event.key !== "Enter" && event.key !== " ") return;
              event.preventDefault();
              pick(item);
              toggle()?.focus();
            }}
          >
            {item.label}
          </li>
        ))}
        {props.extra}
      </ul>
      {props.hint && <div className="dropdown-hint">{props.hint}</div>}
    </div>
  );
}
