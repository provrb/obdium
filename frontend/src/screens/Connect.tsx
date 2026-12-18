// Connection: pick the adapter, connect, and what to do before and after.
// The adapter comes first and is picked automatically when one answers, so
// most people only press Connect.

import { ChevronRight, RefreshCw } from "lucide-react";
import { useState, type ReactNode } from "react";
import { Dropdown, type DropdownItem } from "../components/Dropdown";
import { scrollFade } from "../lib/scrollFade";
import { useStore } from "../lib/store";
import {
  BAUD_RATES,
  DEMO_PORT,
  PROTOCOLS,
  adapterKind,
  chooseSerialPort,
  connectWithChoices,
  connection,
  disconnectElm,
  portLabel,
  refreshSerialPorts,
  startDemo,
  type SerialPortList,
} from "../state/connection";
import { showScreen, ui, type ScreenId } from "../state/ui";
import { Screen } from "./Screen";

/** Where the port check stands, in one line. */
function adapterHint(list: SerialPortList | null, chosen: string) {
  if (chosen === DEMO_PORT) return "Recorded example data, not your car.";
  if (!list || list.scanning) return "Looking for USB, Wi-Fi and Bluetooth adapters. This takes a few seconds.";
  const found = list.ports.filter((port) => port.isElm);
  if (found.some((port) => port.name === chosen)) return "Adapter found.";
  if (list.ports.some((port) => port.kind === "bluetooth" && port.name === chosen)) return "Nearby. It is checked when you connect.";
  if (found.length > 0) return `Adapter found on ${found.map((port) => portLabel(port.name)).join(", ")}.`;
  if (list.ports.some((port) => port.kind === "bluetooth")) return "Bluetooth adapters found nearby. Pick yours.";
  if (list.ports.length === 0) return "No adapter found. Give it power, then refresh.";
  return list.checked ? "No adapter answered. You can still pick a port." : "";
}

export function Connect() {
  const s = useStore(connection, (state) => state);
  const protocolLabel = PROTOCOLS.find((p) => p.value === s.protocol)?.label ?? "Automatic";
  const connecting = s.connectDisabled && !s.connected;
  const locked = s.connectDisabled;
  const demoChosen = s.serialPort === DEMO_PORT;
  const wireless = adapterKind(s.serialPort) !== "serial";
  const answered = s.ports?.ports.some((port) => port.isElm && port.name === s.serialPort);

  // Every port the computer has is listed, and every one says where it
  // stands: still being checked, answered as an ELM327 (these come first and
  // bring their baud rate with them), or gave no reply. A port that gave no
  // reply can still be picked, with the baud rate chosen by hand.
  const portItems: DropdownItem[] = (s.ports?.ports ?? []).map((port) => {
    let className: string | undefined;
    if (s.ports!.scanning) className = "port-checking";
    else if (port.isElm) className = "port-elm";
    else if (port.kind === "bluetooth") className = "port-nearby";
    else if (s.ports!.checked) className = "port-no-reply";
    return { value: port.name, label: portLabel(port.name), className };
  });
  portItems.push({ value: DEMO_PORT, label: portLabel(DEMO_PORT) });

  let baudHint = "Most adapters use 38400.";
  if (demoChosen) baudHint = "Not used in demo mode.";
  else if (wireless) baudHint = "Not used over Wi-Fi or Bluetooth LE.";
  else if (answered) baudHint = "Detected from the adapter.";

  return (
    <Screen id="connect-settings">
      <div id="connect-header" className="screen-label">
        Connection
      </div>

      <div className={s.failed ? "connection-details failed" : "connection-details"} id="connection-details" role="status">
        {s.details}
      </div>

      <div className="connect-scroll fades" ref={scrollFade}>
        <div className="form-row">
          <Dropdown
            menuKey="serial-port"
            id="serial-port-dropdown"
            toggleId="serial-port-selected"
            menuId="serial-port-dropdown-menu"
            header={
              <div className="label-row">
                <label>Adapter</label>
                <button
                  type="button"
                  className="refresh"
                  id="refresh-serial-ports"
                  title="Check ports again"
                  aria-label="Check ports again"
                  disabled={locked}
                  onClick={refreshSerialPorts}
                >
                  <RefreshCw size={15} className={s.refreshingPorts ? "spinning" : undefined} />
                </button>
              </div>
            }
            text={s.serialPort ? portLabel(s.serialPort) : "Select a port"}
            items={portItems}
            onSelect={chooseSerialPort}
            extra={s.ports ? <OtherPort /> : null}
            disabled={locked}
            hint={s.connected && !s.demo ? "" : adapterHint(s.ports, s.serialPort)}
          />

          <Dropdown
            menuKey="baud-rate"
            id="baud-rate-dropdown"
            toggleId="baud-rate-selected"
            menuId="baud-rate-menu"
            header={<label>Baud rate</label>}
            text={demoChosen || wireless ? "None" : s.baudRate}
            items={BAUD_RATES.map((rate) => ({ value: rate, label: rate }))}
            onSelect={(baudRate) => connection.set({ baudRate })}
            disabled={locked || demoChosen || wireless}
            hint={s.connected && !s.demo ? "" : baudHint}
          />

          <Dropdown
            menuKey="protocol"
            id="protocol-dropdown"
            toggleId="protocol-selected"
            menuId="protocol-menu"
            header={<label>OBD-II protocol</label>}
            text={protocolLabel}
            items={PROTOCOLS}
            onSelect={(protocol) => connection.set({ protocol })}
            disabled={locked || demoChosen}
            hint={demoChosen ? "Not used in demo mode." : s.connected ? "" : "Leave this on Automatic unless connecting fails."}
          />
        </div>

        <div className="button-row">
          <button
            className="btn connect primary"
            id="btn-connect"
            disabled={locked || s.serialPort === ""}
            onClick={connectWithChoices}
          >
            {connecting ? "Connecting" : "Connect"}
          </button>
          <button className="btn disconnect" id="btn-disconnect" disabled={!s.connected} onClick={disconnectElm}>
            Disconnect
          </button>
        </div>

        {s.connected ? <Next quiet={s.vehicleQuiet} /> : <Before busy={connecting} />}
      </div>
    </Screen>
  );
}

function Guide({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className="connect-guide">
      <div className="agent-heading">{title}</div>
      <div className="set-rows">{children}</div>
    </section>
  );
}

function Step({ number, label, hint }: { number: number; label: string; hint: string }) {
  return (
    <div className="set-row">
      <span className="connect-number">{number}</span>
      <div className="set-text">
        <span className="set-label">{label}</span>
        <span className="set-hint">{hint}</span>
      </div>
    </div>
  );
}

function Before({ busy }: { busy: boolean }) {
  return (
    <Guide title="Before you connect">
      <Step number={1} label="Plug the adapter into your car" hint="The port is usually under the dashboard, on the driver's side." />
      <Step number={2} label="Turn the ignition on" hint="The engine can be running or off." />
      <Step
        number={3}
        label="Link the adapter to this computer"
        hint="USB: plug in the cable. Wi-Fi: join the adapter's network. Bluetooth: if it is not listed, pair it in your computer's settings."
      />
      <div className="set-row">
        <span className="connect-number" />
        <div className="set-text">
          <span className="set-label">No adapter?</span>
          <span className="set-hint">Demo mode shows recorded example data, so you can look around.</span>
        </div>
        <button type="button" className="agent-small-btn" id="start-demo" disabled={busy} onClick={startDemo}>
          Start demo
        </button>
      </div>
    </Guide>
  );
}

function Go({ screen, label, hint }: { screen: ScreenId; label: string; hint: string }) {
  return (
    <button type="button" className="set-row connect-go" onClick={() => showScreen(screen)}>
      <div className="set-text">
        <span className="set-label">{label}</span>
        <span className="set-hint">{hint}</span>
      </div>
      <ChevronRight size={16} />
    </button>
  );
}

function Next({ quiet }: { quiet: boolean }) {
  if (quiet) {
    return (
      <Guide title="Your car is not answering">
        <Step number={1} label="Turn the ignition on" hint="OBDium keeps trying. Readings start when the car answers." />
        <Step number={2} label="Push the adapter all the way in" hint="A loose adapter can have power and still not reach the car." />
        <Step number={3} label="Try another protocol" hint="Disconnect first. Only needed if the ignition is on and nothing answers." />
      </Guide>
    );
  }
  return (
    <Guide title="What to do next">
      <Go screen="view-dtcs" label="Check engine light on?" hint="Scan for trouble codes and see what they mean." />
      <Go screen="dashboard" label="Live data" hint="See what your car's sensors report right now." />
      <Go screen="library" label="Spaces" hint="Build a page with only the readings you want." />
    </Guide>
  );
}

// Last entry: a port the computer does not list, such as a virtual port or
// a symlink, or a Wi-Fi adapter at an unusual address. It looks like any other entry until it is clicked, then becomes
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
      <span>Other port or IP address</span>
      <input
        type="text"
        placeholder="COM3 or 192.168.0.10"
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
