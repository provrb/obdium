// The header: connection, car and VIN on the left, and the search box,
// which searches whichever screen is open.

import { useEffect, useRef } from "react";
import { useStore } from "../lib/store";
import { connection, vehicle } from "../state/connection";
import { settings } from "../state/settings";
import { SEARCH_PLACEHOLDERS, ui } from "../state/ui";

function vinText(vin: string | undefined, partial: boolean) {
  if (!vin) return "VIN: ?????????????????";
  const upper = vin.toUpperCase();
  return "VIN: " + (partial ? upper.slice(0, 6) + "*".repeat(12) : upper);
}

export function Header() {
  const label = useStore(connection, (s) => s.headerLabel);
  const icon = useStore(connection, (s) => s.headerIcon);
  const quiet = useStore(connection, (s) => s.vehicleQuiet);
  const details = useStore(vehicle, (s) => s.details);
  const partialVin = useStore(settings, (s) => s.values.showPartialVin);

  return (
    <div className="header">
      <div className="info">
        <div className="connection">
          <img id="connection-icon" className={quiet ? "vehicle-quiet" : undefined} src={icon} alt="Connectivity" />
          <span id="connection-label">{label}</span>
        </div>
        <div className="car-model">
          {details ? `${details.make} ${details.model}`.toUpperCase() : "UNAVAILABLE"}
        </div>
        <div className="vin">{vinText(details?.vin, partialVin)}</div>
      </div>
      <SearchBox />
    </div>
  );
}

export function SearchBox() {
  const screen = useStore(ui, (s) => s.screen);
  const text = useStore(ui, (s) => s.searchText);
  const matches = useStore(ui, (s) => s.matches);
  const input = useRef<HTMLInputElement>(null);

  const placeholder = SEARCH_PLACEHOLDERS[screen];
  const available = placeholder !== undefined;
  const query = text.trim();

  let count = "";
  if (query !== "" && typeof matches === "number") {
    count = matches === 0 ? "No matches" : `${matches} ${matches === 1 ? "match" : "matches"}`;
  }

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      const field = input.current;
      if (!field) return;
      const typing = ["INPUT", "TEXTAREA"].includes(document.activeElement?.tagName ?? "");

      // Ctrl+F (or Cmd+F), or "/" when not already typing, jumps to the search.
      const findShortcut = (event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "f";
      if ((findShortcut || (event.key === "/" && !typing)) && !field.disabled) {
        event.preventDefault();
        field.focus();
        field.select();
        return;
      }

      if (event.key === "Escape" && document.activeElement === field) {
        ui.set({ searchText: "" });
        field.blur();
      }
    };
    document.addEventListener("keydown", onKey);
    return () => document.removeEventListener("keydown", onKey);
  }, []);

  const classes = ["search-container"];
  if (!available) classes.push("unavailable");
  if (text !== "") classes.push("has-text");

  return (
    <div className={classes.join(" ")} id="search-container">
      <svg
        className="search-icon"
        xmlns="http://www.w3.org/2000/svg"
        width="16"
        height="16"
        viewBox="0 0 24 24"
        fill="none"
        stroke="currentColor"
        strokeWidth="2.4"
        strokeLinecap="round"
        strokeLinejoin="round"
      >
        <circle cx="11" cy="11" r="7" />
        <path d="m20 20-3.5-3.5" />
      </svg>
      <input
        ref={input}
        className="search"
        id="search"
        type="text"
        placeholder={placeholder ?? ""}
        disabled={!available}
        spellCheck={false}
        autoComplete="off"
        value={text}
        onChange={(event) => ui.set({ searchText: event.target.value })}
      />
      <span className="search-count" id="search-count">
        {count}
      </span>
      <button
        className="search-clear"
        id="search-clear"
        title="Clear search"
        onClick={() => {
          ui.set({ searchText: "" });
          input.current?.focus();
        }}
      >
        &times;
      </button>
    </div>
  );
}
