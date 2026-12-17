import { useState } from "react";
import { Dropdown } from "../components/Dropdown";
import { Switch } from "../components/Switch";
import { createStore, useStore } from "../lib/store";
import { connection } from "../state/connection";
import { currentProvider, dtcs } from "../state/dtcs";
import { saveUnitPreference, settings, updateSettings, type UnitPreferences } from "../state/settings";
import { chooseSavePath, emit, openInBrowser, sleep } from "../tauri";
import { ProviderDropdown } from "./Dtcs";
import { Screen } from "./Screen";

const UNIT_CHOICES: { type: keyof UnitPreferences; label: string; items: { value: string; label: string }[] }[] = [
  {
    type: "speed",
    label: "SPEED",
    items: [
      { value: "KilometersPerHour", label: "KMH" },
      { value: "MilesPerHour", label: "MPH" },
    ],
  },
  {
    type: "distance",
    label: "DISTANCE",
    items: [
      { value: "Meters", label: "METERS" },
      { value: "Kilometers", label: "KILOMETERS" },
      { value: "Miles", label: "MILES" },
      { value: "Feet", label: "FEET" },
    ],
  },
  {
    type: "temperature",
    label: "TEMPERATURE",
    items: [
      { value: "Celsius", label: "°C" },
      { value: "Fahrenheit", label: "°F" },
    ],
  },
  {
    type: "torque",
    label: "TORQUE",
    items: [
      { value: "NewtonMeters", label: "NM" },
      { value: "FootPounds", label: "FT-LB" },
    ],
  },
  {
    type: "pressure",
    label: "PRESSURE",
    items: [
      { value: "Pascal", label: "PA" },
      // The backend's unit is "KiloPascal"; "Kilopascal" was rejected.
      { value: "KiloPascal", label: "KPA" },
      { value: "PSI", label: "PSI" },
    ],
  },
  {
    type: "flowRate",
    label: "FLOW RATE",
    items: [
      { value: "LitresPerHour", label: "L/H" },
      { value: "GallonsPerHour", label: "GAL/H" },
    ],
  },
];

const recordReplay = createStore({ recording: false, replaying: false });

// Recording and replaying are each other's opposite: turning one on turns
// the other off. The backend is told after a pause, as before the port.
async function setRecordReplay(which: "record-responses" | "replay-responses", checked: boolean) {
  const other = which === "record-responses" ? "replay-responses" : "record-responses";
  const recording = which === "record-responses" ? checked : false;
  const replaying = which === "replay-responses" ? checked : false;
  recordReplay.set({ recording, replaying });

  await sleep(2000);
  emit("settings-changed", { tId: other, checked: false });
  if (which === "record-responses") {
    // No path chosen: the backend records to its own default file.
    emit("settings-changed", { tId: which, checked, data: settings.get().logFilePath || undefined });
  } else {
    emit("settings-changed", { tId: which, checked });
  }
}

export function Settings() {
  const values = useStore(settings, (s) => s.values);
  const logFilePath = useStore(settings, (s) => s.logFilePath);
  const canRecord = useStore(connection, (s) => s.recordReplayEnabled);
  const { recording, replaying } = useStore(recordReplay, (s) => s);

  const unitLabel = (type: keyof UnitPreferences, items: { value: string; label: string }[]) =>
    items.find((item) => item.value.toLowerCase() === values.unitPreferences[type]?.toLowerCase())?.label ?? items[0].label;

  return (
    <Screen id="settings">
      <div id="settings-header" className="screen-label">
        PREFERENCES
      </div>
      <div className="connection-details">CONFIGURE SAVED SETTINGS, OPTIONS, AND PREFERENCES</div>

      <div style={{ display: "flex" }}>
        <div>
          <div className="screen-label" style={{ marginBottom: 8 }}>
            LOGGING
          </div>
          <Switch
            label="RECORD OBD RESPONSES"
            id="record-responses"
            checked={recording}
            disabled={!canRecord}
            onChange={(checked) => setRecordReplay("record-responses", checked)}
          />
          <Switch
            label="REPLAY SAVED RESPONSES"
            id="replay-responses"
            checked={replaying}
            disabled={!canRecord}
            onChange={(checked) => setRecordReplay("replay-responses", checked)}
          />
          <Switch
            label="HIDE NOTIFICATIONS"
            id="hide-notifications"
            checked={values.hideNotifications}
            onChange={(hideNotifications) => updateSettings({ hideNotifications })}
          />

          <div style={{ display: "flex", alignItems: "center", gap: 10 }}>
            <label
              className="btn"
              id="log-file-button"
              style={{
                marginTop: 0,
                backgroundColor: "#1f1f1f",
                color: "#625e68",
                width: 145,
                fontWeight: 700,
                fontSize: "0.9rem",
                fontFamily: '"Montserrat"',
              }}
              onClick={async () => {
                const path = await chooseSavePath({
                  title: "Save as JSON",
                  defaultPath: "requests.json",
                  filters: [{ name: "JSON", extensions: ["json"] }],
                });
                if (!path) {
                  settings.set({ logFilePath: "./requests.json" });
                  return;
                }
                settings.set({ logFilePath: path });
              }}
            >
              Choose a file
            </label>
            <label className="settings-label">LOG FILE PATH</label>
          </div>
          <label id="log-file-path" className="settings-label" style={{ fontSize: "0.6rem", marginTop: 4, marginBottom: 20 }}>
            {logFilePath === "./requests.json" ? "" : logFilePath}
          </label>
        </div>

        <div style={{ marginLeft: 50 }}>
          <div className="screen-label" style={{ marginBottom: 8 }}>
            DIAGNOSTICS
          </div>
          <Switch label="SAVE TROUBLE CODES" id="save-dtcs" checked={values.saveDtcs} onChange={(saveDtcs) => updateSettings({ saveDtcs })} />
          <Switch
            label="AUTO. CHECK FOR CODES"
            id="auto-check-codes"
            checked={values.autoCheckCodes}
            onChange={(autoCheckCodes) => updateSettings({ autoCheckCodes })}
          />
          <Switch
            label="AUTO. CONNECT ON STARTUP"
            id="auto-connect"
            checked={values.autoConnect}
            onChange={(autoConnect) => updateSettings({ autoConnect })}
          />
        </div>

        <div style={{ marginLeft: 150 }}>
          <div className="screen-label" style={{ marginBottom: 8 }}>
            PRIVACY
          </div>
          <Switch
            label="SHOW PARTIAL VIN"
            id="hide-vin"
            checked={values.showPartialVin}
            onChange={(showPartialVin) => updateSettings({ showPartialVin })}
          />
          <Switch
            label="DELETE LOGS ON EXIT APP"
            id="del-logs"
            checked={values.deleteLogsOnExit}
            onChange={(deleteLogsOnExit) => updateSettings({ deleteLogsOnExit })}
          />
          <Switch
            label="HIDE AI FEATURES"
            id="hide-ai"
            title="Hides code explanations and the Agent (MCP) screen"
            checked={values.hideAi}
            onChange={(hideAi) => updateSettings({ hideAi })}
          />
        </div>
      </div>

      <div className="screen-label">UNIT CONVERSION</div>
      <div style={{ display: "flex" }}>
        {UNIT_CHOICES.map(({ type, label, items }) => (
          <Dropdown
            key={type}
            menuKey={`unit-${type}`}
            style={{ width: 150, marginBottom: 8 }}
            header={<div className="settings-label">{label}</div>}
            text={unitLabel(type, items)}
            items={items}
            onSelect={(unit) => saveUnitPreference(type, unit)}
          />
        ))}
      </div>

      <div className="screen-label ai-settings-label" style={{ marginTop: 14 }}>
        CODE EXPLANATIONS
      </div>
      <AiSettings />
    </Screen>
  );
}

function AiSettings() {
  useStore(dtcs, (s) => s.providers);
  useStore(dtcs, (s) => s.chosenProvider);
  const aiError = useStore(dtcs, (s) => s.aiError);
  const [key, setKey] = useState("");
  const provider = currentProvider();
  const api = provider.kind === "api";

  const saveKey = () => {
    const trimmed = key.trim();
    if (!trimmed) return;
    emit("set-api-key", { provider: currentProvider().id, key: trimmed });
    setKey("");
  };

  let status: string;
  if (aiError) status = aiError;
  else if (api) {
    status = provider.ready
      ? `${provider.name} key saved (${provider.keyHint}). Uses ${provider.model}. Each explanation costs a few cents on your ${provider.name} account.`
      : `No ${provider.name} key saved.`;
  } else if (provider.ready) {
    status = `${provider.name} is installed. OBDium runs it in the background with your existing sign-in, with no access to your files.`;
  } else if (provider.needsSignIn) {
    status = `${provider.name} is installed but not signed in. Press EXPLAIN on a trouble code to sign in.`;
  } else {
    status = `${provider.name} isn't installed on this computer.`;
  }

  let statusClass = "ai-key-status";
  if (aiError) statusClass += " error";
  else if (provider.ready) statusClass += " ok";

  return (
    <div className="ai-settings">
      <div className="ai-settings-text">
        Pick the AI that writes code explanations on the Trouble Codes screen. OBDium sends it the codes and your car's
        year, make, model, engine and transmission, never the VIN.
      </div>
      <div className="ai-key-row">
        <div id="ai-provider">
          <ProviderDropdown menuKey="settings-provider" />
        </div>
      </div>
      <div className="ai-key-row" id="ai-key-fields" style={{ display: api ? "flex" : "none" }}>
        <input
          type="password"
          id="ai-api-key"
          className="ai-key-input"
          placeholder={`Paste your ${provider.name} API key`}
          autoComplete="off"
          spellCheck={false}
          value={key}
          onChange={(event) => setKey(event.target.value)}
          onKeyDown={(event) => {
            if (event.key === "Enter") saveKey();
          }}
        />
        <button className="btn primary" id="ai-key-save" onClick={saveKey}>
          Save key
        </button>
        <button
          className="btn"
          id="ai-key-remove"
          disabled={!(api && provider.ready)}
          onClick={() => emit("clear-api-key", { provider: currentProvider().id })}
        >
          Remove
        </button>
        <button className="btn" id="ai-key-get" onClick={() => openInBrowser(currentProvider().keyUrl)}>
          Get a key
        </button>
      </div>
      <div className={statusClass} id="ai-key-status">
        {status}
      </div>
    </div>
  );
}
