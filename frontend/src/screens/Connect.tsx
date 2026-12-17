import { useState } from "react";
import { Dropdown } from "../components/Dropdown";
import { useStore } from "../lib/store";
import {
  BAUD_RATES,
  PROTOCOLS,
  chooseSerialPort,
  connectWithChoices,
  connection,
  disconnectElm,
  refreshSerialPorts,
} from "../state/connection";
import { ui } from "../state/ui";
import { Screen } from "./Screen";

export function Connect() {
  const s = useStore(connection, (state) => state);
  const protocolLabel = PROTOCOLS.find((p) => p.value === s.protocol)?.label ?? "AUTOMATIC";

  // Every port the computer has is listed, and every one says where it
  // stands: still being checked, answered as an ELM327 (these come first and
  // bring their baud rate with them), or gave no reply. A port that gave no
  // reply can still be picked, with the baud rate chosen by hand.
  const portItems = [{ value: "DEMO MODE", label: "DEMO MODE" }];
  if (s.ports) {
    for (const port of s.ports.ports) {
      let className: string | undefined;
      if (s.ports.scanning) className = "port-checking";
      else if (port.isElm) className = "port-elm";
      else if (s.ports.checked) className = "port-no-reply";
      portItems.push({ value: port.name, label: port.name, className } as (typeof portItems)[number]);
    }
  }

  return (
    <Screen id="connect-settings">
      <div id="connect-header" className="screen-label">
        CONNECTION SETTINGS
      </div>

      <div className="connection-details" id="connection-details">
        {s.details}
      </div>

      <div className="form-row">
        <Dropdown
          menuKey="protocol"
          id="protocol-dropdown"
          toggleId="protocol-selected"
          menuId="protocol-menu"
          header={<label>OBD-II PROTOCOL</label>}
          text={protocolLabel}
          items={PROTOCOLS}
          onSelect={(protocol) => connection.set({ protocol })}
        />

        <Dropdown
          menuKey="serial-port"
          id="serial-port-dropdown"
          toggleId="serial-port-selected"
          menuId="serial-port-dropdown-menu"
          header={
            <div className="label-row">
              <label>SERIAL PORT COM</label>
              <button className="refresh" id="refresh-serial-ports" onClick={refreshSerialPorts}>
                <svg
                  xmlns="http://www.w3.org/2000/svg"
                  width="17"
                  height="17"
                  viewBox="0 0 24 24"
                  fill="none"
                  stroke="#f3f3f2"
                  strokeWidth="2.5"
                  strokeLinecap="round"
                  strokeLinejoin="round"
                  className={
                    s.refreshingPorts
                      ? "lucide lucide-refresh-cw-icon lucide-refresh-cw spinning"
                      : "lucide lucide-refresh-cw-icon lucide-refresh-cw"
                  }
                  onAnimationEnd={() => connection.set({ refreshingPorts: false })}
                >
                  <path d="M3 12a9 9 0 0 1 9-9 9.75 9.75 0 0 1 6.74 2.74L21 8" />
                  <path d="M21 3v5h-5" />
                  <path d="M21 12a9 9 0 0 1-9 9 9.75 9.75 0 0 1-6.74-2.74L3 16" />
                  <path d="M8 16H3v5" />
                </svg>
              </button>
            </div>
          }
          text={s.serialPort}
          items={portItems}
          onSelect={chooseSerialPort}
          extra={s.ports ? <OtherPort /> : null}
        />

        <Dropdown
          menuKey="baud-rate"
          id="baud-rate-dropdown"
          toggleId="baud-rate-selected"
          menuId="baud-rate-menu"
          header={<label>BAUD RATE</label>}
          text={s.baudRate}
          items={BAUD_RATES.map((rate) => ({ value: rate, label: rate }))}
          onSelect={(baudRate) => connection.set({ baudRate })}
        />
      </div>

      <div className="button-row">
        <button className="btn connect primary" id="btn-connect" disabled={s.connectDisabled} onClick={connectWithChoices}>
          Connect
        </button>
        <button className="btn disconnect" id="btn-disconnect" disabled={!s.connected} onClick={disconnectElm}>
          Disconnect
        </button>
      </div>

      <div className="text-hint" style={{ display: "flex" }}>
        <svg
          xmlns="http://www.w3.org/2000/svg"
          width="15"
          height="15"
          viewBox="0 0 24 24"
          fill="none"
          stroke="currentColor"
          strokeWidth="2"
          strokeLinecap="round"
          strokeLinejoin="round"
        >
          <circle cx="12" cy="12" r="10" />
          <path d="M12 16v-4" />
          <path d="M12 8h.01" />
        </svg>
        CHOOSE A SERIAL PORT AND CLICK 'CONNECT'. IF YOUR ADAPTER'S PORT SAYS 'NO REPLY', YOU CAN STILL PICK IT AND SET
        THE BAUD RATE YOURSELF.
      </div>
    </Screen>
  );
}

// Last entry: a port the computer does not list, such as a virtual port or
// a symlink. It looks like any other entry until it is clicked, then becomes
// a field to type the name into.
function OtherPort() {
  const [typing, setTyping] = useState(false);
  const [name, setName] = useState("");

  const stopTyping = () => {
    setName("");
    setTyping(false);
  };

  return (
    <li
      className={typing ? "port-other typing" : "port-other"}
      onClick={(event) => {
        // The menu treats a click on any entry as a pick; this one starts typing.
        event.stopPropagation();
        setTyping(true);
        (event.currentTarget.querySelector("input") as HTMLInputElement | null)?.focus();
      }}
    >
      <span>OTHER PORT</span>
      <input
        type="text"
        placeholder="PORT NAME"
        spellCheck={false}
        autoComplete="off"
        value={name}
        onChange={(event) => setName(event.target.value)}
        onKeyDown={(event) => {
          if (event.key === "Escape") {
            stopTyping();
            return;
          }
          if (event.key !== "Enter") return;
          const port = name.trim();
          if (!port) return;
          chooseSerialPort(port);
          ui.set({ openDropdown: null });
          stopTyping();
        }}
        onBlur={() => {
          // Clicking away without typing anything puts the entry back.
          if (name.trim() === "") stopTyping();
        }}
      />
    </li>
  );
}
