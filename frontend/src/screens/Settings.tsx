// Preferences: rows in framed groups, like Agent access. Each row has a
// name, a line on what it does, and its control on the right.

import { createContext, useContext, useEffect, useRef, useState, type ReactNode } from "react";
import { Select } from "../components/Select";
import { Switch } from "../components/Switch";
import { scrollFade } from "../lib/scrollFade";
import { createStore, useStore } from "../lib/store";
import { findTheme, THEMES, type Theme } from "../lib/themes";
import { connection } from "../state/connection";
import { chooseProvider, currentProvider, dtcs } from "../state/dtcs";
import { saveUnitPreference, settings, updateSettings, type UnitPreferences } from "../state/settings";
import { reportMatches, useSearchQuery } from "../state/ui";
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

/** The group a row is in, so searching "units" finds all of them. */
const GroupTitle = createContext("");

/** Whether a row with this text matches the search: every word typed is in
 *  it, in any order. Rows that don't match aren't drawn, and a group with no
 *  rows left is hidden (settings.css). */
function useMatch(...text: string[]) {
  const query = useSearchQuery("settings");
  const all = [useContext(GroupTitle), ...text].join(" ").toUpperCase();
  return query.split(/\s+/).every((word) => all.includes(word));
}

export function SettingsGroup({ title, className, children }: { title: string; className?: string; children: ReactNode }) {
  return (
    <section className={className ? `set-group ${className}` : "set-group"}>
      <div className="agent-heading">{title}</div>
      <GroupTitle.Provider value={title}>
        <div className="set-rows">{children}</div>
      </GroupTitle.Provider>
    </section>
  );
}

/** `words`: what else the search finds the row by. */
export function SettingsRow({ label, hint, words = "", children }: { label: string; hint?: ReactNode; words?: string; children?: ReactNode }) {
  if (!useMatch(label, typeof hint === "string" ? hint : "", words)) return null;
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

/** A row that stacks what it holds instead of putting it on the right. */
function StackedRow({ words, children }: { words: string; children: ReactNode }) {
  return useMatch(words) ? <div className="set-row set-stack">{children}</div> : null;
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
    <SettingsRow label={label} words={items.map((item) => item.label).join(" ")}>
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

/** A theme as a small picture of itself: its sidebar, page and colours. */
function ThemeButton({ theme, chosen }: { theme: Theme; chosen: boolean }) {
  return (
    <button type="button" role="radio" aria-checked={chosen} className={chosen ? "set-theme on" : "set-theme"} onClick={() => updateSettings({ theme: theme.id })}>
      <span className="set-theme-look" style={{ background: theme.page }} aria-hidden="true">
        <span style={{ background: theme.panel }} />
        {[theme.accent, theme.good, theme.bad].map((colour, i) => (
          <i key={i} style={{ background: colour }} />
        ))}
      </span>
      <span className="set-theme-name">{theme.name}</span>
    </button>
  );
}

function ThemeRow({ label, themes }: { label: string; themes: Theme[] }) {
  const current = findTheme(useStore(settings, (s) => s.values.theme));
  return (
    <StackedRow words={`theme colors colours ${label} mode ${themes.map((theme) => theme.name).join(" ")}`}>
      <span className="set-label">{label}</span>
      <div className="set-themes" role="radiogroup" aria-label={`${label} themes`}>
        {themes.map((theme) => (
          <ThemeButton key={theme.id} theme={theme} chosen={theme === current} />
        ))}
      </div>
    </StackedRow>
  );
}

/** `about` is the last group, for a shell that has something to say there. */
export function Settings({ about }: { about?: ReactNode }) {
  const values = useStore(settings, (s) => s.values);
  const logFilePath = useStore(settings, (s) => s.logFilePath);
  const canRecord = useStore(connection, (s) => s.recordReplayEnabled);
  const { recording, replaying } = useStore(recordReplay, (s) => s);

  const query = useSearchQuery("settings");
  const columns = useRef<HTMLDivElement>(null);
  const [found, setFound] = useState(1);
  // Counted from what was drawn: the rows decide for themselves.
  useEffect(() => {
    const count = columns.current?.querySelectorAll(".set-row").length ?? 0;
    setFound(count);
    reportMatches("settings", count);
  }, [query]);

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
        {found === 0 && <div className="set-none">No preferences match.</div>}
        <div className={query ? "set-columns searching" : "set-columns"} ref={columns}>
          <div className="set-column">
            <SettingsGroup title="Appearance">
              <ThemeRow label="Dark" themes={THEMES.filter((theme) => !theme.light)} />
              <ThemeRow label="Light" themes={THEMES.filter((theme) => theme.light)} />
            </SettingsGroup>

            <SettingsGroup title="Units">
              {UNIT_CHOICES.map((choice) => (
                <UnitRow key={choice.type} {...choice} />
              ))}
            </SettingsGroup>

            <SettingsGroup title="Raw replies">
              <ToggleRow
                id="record-responses"
                label="Save raw replies"
                hint={canRecord ? "Saves what the adapter sends back, word for word. To record a drive, use Recordings." : "Connect to your car first."}
                checked={recording}
                disabled={!canRecord}
                onChange={(checked) => setRecordReplay("record-responses", checked)}
              />
              <ToggleRow
                id="replay-responses"
                label="Replay raw replies"
                hint={canRecord ? "Answers from the saved file instead of reading your car." : "Connect to your car first."}
                checked={replaying}
                disabled={!canRecord}
                onChange={(checked) => setRecordReplay("replay-responses", checked)}
              />
              <SettingsRow label="Raw reply file" words="save location folder path" hint={<span id="log-file-path">{logFilePath || "recording.json, in OBDium's app folder"}</span>}>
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
                hint="Uses the last adapter you connected to."
                checked={values.autoConnect}
                onChange={(autoConnect) => updateSettings({ autoConnect })}
              />
              <ToggleRow
                id="auto-check-codes"
                label="Check for codes on connect"
                hint="Scans for codes every time you connect."
                checked={values.autoCheckCodes}
                onChange={(autoCheckCodes) => updateSettings({ autoCheckCodes })}
              />
              <ToggleRow
                id="save-dtcs"
                label="Save trouble codes"
                hint="Saves each scan to dtc_log.json. A new scan replaces the last one."
                checked={values.saveDtcs}
                onChange={(saveDtcs) => updateSettings({ saveDtcs })}
              />
              <ToggleRow
                id="only-problems"
                label="Only show problems"
                hint="Hides notifications about things that worked. Errors still show."
                checked={values.onlyProblems}
                onChange={(onlyProblems) => updateSettings({ onlyProblems })}
              />
            </SettingsGroup>

            <SettingsGroup title="Privacy">
              <ToggleRow
                id="hide-vin"
                label="Show partial VIN"
                hint="Hides most of the VIN in the sidebar. Use it before you share a screenshot."
                checked={values.showPartialVin}
                onChange={(showPartialVin) => updateSettings({ showPartialVin })}
              />
              <ToggleRow
                id="del-logs"
                label="Delete logs on exit"
                hint="Deletes the raw reply file and saved codes when OBDium closes. Recordings stay."
                checked={values.deleteLogsOnExit}
                onChange={(deleteLogsOnExit) => updateSettings({ deleteLogsOnExit })}
              />
              <ToggleRow
                id="hide-ai"
                label="Hide AI features"
                hint="Removes AI explanations and Agent access, and stops the agent server."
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
      ? `Key saved (${provider.keyHint}). Uses ${provider.model}. Each explanation costs a few cents.`
      : `No ${provider.name} key. Explanations need one.`;
  } else if (provider.ready) {
    status = `${provider.name} is installed. No setup needed. It can't see your files.`;
  } else if (provider.needsSignIn) {
    status = `${provider.name} is installed but not signed in. Select Explain on a code to sign in.`;
  } else {
    status = `${provider.name} is not installed on this computer.`;
  }

  let statusClass = "ai-key-status";
  if (aiError) statusClass += " error";
  else if (provider.ready) statusClass += " ok";

  return (
    <SettingsGroup title="Code explanations" className="ai-settings">
      <SettingsRow
        label="Explained by"
        words="AI provider Claude ChatGPT OpenAI"
        hint="Sends your codes and your car's year, make, model, engine and transmission. Never your VIN."
      >
        <Select
          id="ai-provider"
          label="Explained by"
          value={provider.id}
          onChange={chooseProvider}
          options={providers.map((p) => ({ value: p.id, label: p.kind === "api" ? `${p.name} (API key)` : p.name }))}
        />
      </SettingsRow>
      <StackedRow words={`${provider.name} API key ${status}`}>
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
      </StackedRow>
    </SettingsGroup>
  );
}
