// Preferences: rows in framed groups, like Agent access. Each row has a
// name, a line on what it does, and its control on the right.

import { useState, type ReactNode } from "react";
import { Switch } from "../components/Switch";
import { scrollFade } from "../lib/scrollFade";
import { createStore, useStore } from "../lib/store";
import { connection } from "../state/connection";
import { chooseProvider, currentProvider, dtcs } from "../state/dtcs";
import { saveUnitPreference, settings, updateSettings, type UnitPreferences } from "../state/settings";
import { chooseSavePath, emit, openInBrowser, sleep } from "../tauri";
import { Screen } from "./Screen";

const UNIT_CHOICES: { type: keyof UnitPreferences; label: string; items: { value: string; label: string }[] }[] = [
  {
    type: "speed",
    label: "Speed",
    items: [
      { value: "KilometersPerHour", label: "km/h" },
      { value: "MilesPerHour", label: "mph" },
    ],
  },
  {
    type: "distance",
    label: "Distance",
    items: [
      { value: "Meters", label: "m" },
      { value: "Kilometers", label: "km" },
      { value: "Miles", label: "mi" },
      { value: "Feet", label: "ft" },
    ],
  },
  {
    type: "temperature",
    label: "Temperature",
    items: [
      { value: "Celsius", label: "°C" },
      { value: "Fahrenheit", label: "°F" },
    ],
  },
  {
    type: "torque",
    label: "Torque",
    items: [
      { value: "NewtonMeters", label: "N·m" },
      { value: "FootPounds", label: "ft-lb" },
    ],
  },
  {
    type: "pressure",
    label: "Pressure",
    items: [
      { value: "Pascal", label: "Pa" },
      // The backend's unit is "KiloPascal"; "Kilopascal" was rejected.
      { value: "KiloPascal", label: "kPa" },
      { value: "PSI", label: "psi" },
    ],
  },
  {
    type: "flowRate",
    label: "Fuel flow",
    items: [
      { value: "LitresPerHour", label: "L/h" },
      { value: "GallonsPerHour", label: "gal/h" },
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

export function SettingsGroup({ title, className, children }: { title: string; className?: string; children: ReactNode }) {
  return (
    <section className={className ? `set-group ${className}` : "set-group"}>
      <div className="agent-heading">{title}</div>
      <div className="set-rows">{children}</div>
    </section>
  );
}

export function SettingsRow({ label, hint, children }: { label: string; hint?: ReactNode; children?: ReactNode }) {
  return (
    <div className="set-row">
      <div className="set-text">
        <span className="set-label">{label}</span>
        {hint && <span className="set-hint">{hint}</span>}
      </div>
      {children}
    </div>
  );
}

interface ToggleProps {
  id: string;
  label: string;
  hint: string;
  checked: boolean;
  disabled?: boolean;
  onChange: (checked: boolean) => void;
}

function ToggleRow({ id, label, hint, checked, disabled, onChange }: ToggleProps) {
  return (
    <SettingsRow label={label} hint={hint}>
      <Switch id={id} ariaLabel={label} checked={checked} disabled={disabled} onChange={onChange} />
    </SettingsRow>
  );
}

/** Every choice in view, one click each: there are at most four. */
function UnitRow({ type, label, items }: (typeof UNIT_CHOICES)[number]) {
  const saved = useStore(settings, (s) => s.values.unitPreferences[type]);
  const current = items.find((item) => item.value.toLowerCase() === saved?.toLowerCase()) ?? items[0];
  return (
    <SettingsRow label={label}>
      <div className="set-choice" role="radiogroup" aria-label={label}>
        {items.map((item) => (
          <button
            key={item.value}
            type="button"
            role="radio"
            aria-checked={item === current}
            className={item === current ? "on" : undefined}
            onClick={() => saveUnitPreference(type, item.value)}
          >
            {item.label}
          </button>
        ))}
      </div>
    </SettingsRow>
  );
}

/** `about` is the last group, for a shell that has something to say there. */
export function Settings({ about }: { about?: ReactNode }) {
  const values = useStore(settings, (s) => s.values);
  const logFilePath = useStore(settings, (s) => s.logFilePath);
  const canRecord = useStore(connection, (s) => s.recordReplayEnabled);
  const { recording, replaying } = useStore(recordReplay, (s) => s);

  const chooseLogFile = async () => {
    const path = await chooseSavePath({
      title: "Save as JSON",
      defaultPath: "requests.json",
      filters: [{ name: "JSON", extensions: ["json"] }],
    });
    if (path) settings.set({ logFilePath: path });
  };

  return (
    <Screen id="settings">
      <div id="settings-header" className="screen-label">
        Preferences
      </div>
      <div className="connection-details">Customize OBDium</div>

      <div className="set-scroll fades" ref={scrollFade}>
        <div className="set-columns">
          <div className="set-column">
            <SettingsGroup title="Units">
              {UNIT_CHOICES.map((choice) => (
                <UnitRow key={choice.type} {...choice} />
              ))}
            </SettingsGroup>

            <SettingsGroup title="Recording">
              <ToggleRow
                id="record-responses"
                label="Record responses"
                hint={canRecord ? "Saves what your car says so you can play it back later." : "Connect to your car first."}
                checked={recording}
                disabled={!canRecord}
                onChange={(checked) => setRecordReplay("record-responses", checked)}
              />
              <ToggleRow
                id="replay-responses"
                label="Replay saved responses"
                hint={canRecord ? "Plays your recording back instead of reading your car." : "Connect to your car first."}
                checked={replaying}
                disabled={!canRecord}
                onChange={(checked) => setRecordReplay("replay-responses", checked)}
              />
              <SettingsRow label="Recording file" hint={<span id="log-file-path">{logFilePath || "recording.json, in OBDium's app folder"}</span>}>
                <button type="button" className="agent-small-btn" id="log-file-button" onClick={chooseLogFile}>
                  Choose file
                </button>
              </SettingsRow>
            </SettingsGroup>

            {about}
          </div>

          <div className="set-column">
            <SettingsGroup title="Connection and codes">
              <ToggleRow
                id="auto-connect"
                label="Connect on startup"
                hint="Uses whatever adapter you had last time."
                checked={values.autoConnect}
                onChange={(autoConnect) => updateSettings({ autoConnect })}
              />
              <ToggleRow
                id="auto-check-codes"
                label="Check for codes on connect"
                hint="Runs a scan every time you connect."
                checked={values.autoCheckCodes}
                onChange={(autoCheckCodes) => updateSettings({ autoCheckCodes })}
              />
              <ToggleRow
                id="save-dtcs"
                label="Save trouble codes"
                hint="Saves every scan to dtc_log.json. The new one replaces the old one."
                checked={values.saveDtcs}
                onChange={(saveDtcs) => updateSettings({ saveDtcs })}
              />
              <ToggleRow
                id="hide-notifications"
                label="Hide notifications"
                hint="No popups in the corner. That includes errors."
                checked={values.hideNotifications}
                onChange={(hideNotifications) => updateSettings({ hideNotifications })}
              />
            </SettingsGroup>

            <SettingsGroup title="Privacy">
              <ToggleRow
                id="hide-vin"
                label="Show partial VIN"
                hint="Hides most of the VIN under your car's name. Good for screenshots."
                checked={values.showPartialVin}
                onChange={(showPartialVin) => updateSettings({ showPartialVin })}
              />
              <ToggleRow
                id="del-logs"
                label="Delete logs on exit"
                hint="Deletes your recording and saved codes when you close OBDium."
                checked={values.deleteLogsOnExit}
                onChange={(deleteLogsOnExit) => updateSettings({ deleteLogsOnExit })}
              />
              <ToggleRow
                id="hide-ai"
                label="Hide AI features"
                hint="No AI explanations, no Agent access, and the agent server shuts off."
                checked={values.hideAi}
                onChange={(hideAi) => updateSettings({ hideAi })}
              />
            </SettingsGroup>

            <AiSettings />
          </div>
        </div>
      </div>
    </Screen>
  );
}

function AiSettings() {
  const providers = useStore(dtcs, (s) => s.providers);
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
      ? `Your key's saved (${provider.keyHint}). It uses ${provider.model}, and each explanation costs you a few cents.`
      : `No ${provider.name} key yet. Explanations won't work without one.`;
  } else if (provider.ready) {
    status = `You've already got ${provider.name}, so there's nothing to set up. It can't see your files.`;
  } else if (provider.needsSignIn) {
    status = `You've got ${provider.name} but you're not signed in. Hit Explain on a code to sign in.`;
  } else {
    status = `You don't have ${provider.name} on this computer.`;
  }

  let statusClass = "ai-key-status";
  if (aiError) statusClass += " error";
  else if (provider.ready) statusClass += " ok";

  return (
    <SettingsGroup title="Code explanations" className="ai-settings">
      <SettingsRow
        label="Explained by"
        hint="It gets your codes and your car's year, make, model, engine and transmission. Never your VIN."
      >
        <select
          id="ai-provider"
          className="set-select"
          aria-label="Explained by"
          value={provider.id}
          onChange={(event) => chooseProvider(event.target.value)}
        >
          {providers.map((p) => (
            <option key={p.id} value={p.id}>
              {p.kind === "api" ? `${p.name} (API key)` : p.name}
            </option>
          ))}
        </select>
      </SettingsRow>
      <div className="set-row set-stack">
        {api && (
          <div className="set-key" id="ai-key-fields">
            <input
              type="password"
              id="ai-api-key"
              className="set-input"
              placeholder={`Paste your ${provider.name} API key`}
              aria-label={`${provider.name} API key`}
              autoComplete="off"
              spellCheck={false}
              value={key}
              onChange={(event) => setKey(event.target.value)}
              onKeyDown={(event) => {
                if (event.key === "Enter") saveKey();
              }}
            />
            <button type="button" className="btn" id="ai-key-save" disabled={key.trim() === ""} onClick={saveKey}>
              Save key
            </button>
            {provider.ready ? (
              <button
                type="button"
                className="btn"
                id="ai-key-remove"
                onClick={() => emit("clear-api-key", { provider: currentProvider().id })}
              >
                Remove
              </button>
            ) : (
              <button type="button" className="btn" id="ai-key-get" onClick={() => openInBrowser(currentProvider().keyUrl)}>
                Get a key
              </button>
            )}
          </div>
        )}
        <div className={statusClass} id="ai-key-status">
          {status}
        </div>
      </div>
    </SettingsGroup>
  );
}
