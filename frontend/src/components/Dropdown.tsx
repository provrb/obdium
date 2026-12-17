import type { CSSProperties, ReactNode } from "react";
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
}

/** The app's dropdown: a toggle button over a list (styles in buttons.css). */
export function Dropdown(props: Props) {
  const open = useStore(ui, (s) => s.openDropdown === props.menuKey);

  return (
    <div className={props.className ?? "dropdown"} id={props.id} style={props.style}>
      {props.header}
      <button
        type="button"
        className="dropdown-toggle"
        id={props.toggleId}
        onClick={(event) => {
          event.stopPropagation();
          toggleDropdown(props.menuKey);
        }}
      >
        {props.text}
      </button>
      <ul
        className="dropdown-menu"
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
            onClick={() => {
              ui.set({ openDropdown: null });
              props.onSelect(item.value, item.label);
            }}
          >
            {item.label}
          </li>
        ))}
        {props.extra}
      </ul>
    </div>
  );
}
