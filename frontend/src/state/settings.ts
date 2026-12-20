// Preferences, saved in localStorage under "userSettings" exactly as the
// previous frontend saved them, so existing users keep theirs.

import { createStore } from "../lib/store";
import { applyTheme, DEFAULT_THEME } from "../lib/themes";
import { emit, invoke } from "../tauri";

export interface UnitPreferences {
  speed: string;
  distance: string;
  temperature: string;
  torque: string;
  pressure: string;
  flowRate: string;
}

export interface ConnectionConfig {
  serialPort: string;
  baudRate: string | number;
  protocol: number;
}

export interface UserSettings {
  /** A theme's id (lib/themes.ts). */
  theme: string;
  saveDtcs: boolean;
  autoCheckCodes: boolean;
  autoConnect: boolean;
  /** Only show notices about things that went wrong. */
  onlyProblems: boolean;
  connectionConfig: ConnectionConfig;
  showPartialVin: boolean;
  deleteLogsOnExit: boolean;
  hideAi: boolean;
  unitPreferences: UnitPreferences;
}

const SETTINGS_KEY = "userSettings";

const defaults: UserSettings = {
  theme: DEFAULT_THEME,
  saveDtcs: false,
  autoCheckCodes: false,
  autoConnect: false,
  onlyProblems: false,
  connectionConfig: { protocol: 0, baudRate: "0", serialPort: "0" },
  showPartialVin: false,
  deleteLogsOnExit: false,
  hideAi: false,
  unitPreferences: {
    speed: "KilometersPerHour",
    distance: "Kilometers",
    temperature: "Celsius",
    torque: "NewtonMeters",
    pressure: "KiloPascal",
    flowRate: "LitresPerHour",
  },
};

function load(): UserSettings {
  try {
    const saved = JSON.parse(localStorage.getItem(SETTINGS_KEY) ?? "null");
    if (saved && typeof saved === "object") {
      const unitPreferences = { ...defaults.unitPreferences, ...saved.unitPreferences };
      // Earlier versions saved KPA as "Kilopascal", which the backend's unit
      // names don't include, so every unit preference was rejected.
      if (unitPreferences.pressure === "Kilopascal") unitPreferences.pressure = "KiloPascal";
      return {
        ...defaults,
        ...saved,
        connectionConfig: saved.connectionConfig ?? defaults.connectionConfig,
        unitPreferences,
        hideAi: Boolean(saved.hideAi),
        // "Hide notifications", which hid errors too, became this.
        onlyProblems: Boolean(saved.onlyProblems ?? saved.hideNotifications),
      };
    }
  } catch {
    // Unreadable settings: start from the defaults.
  }
  return structuredClone(defaults);
}

export const settings = createStore({
  values: load(),
  /** Where recorded responses are saved; chosen on the Preferences screen. */
  logFilePath: "",
});

function persist() {
  try {
    localStorage.setItem(SETTINGS_KEY, JSON.stringify(settings.get().values));
  } catch {
    // Without storage, settings last until the app closes.
  }
}

export function updateSettings(patch: Partial<UserSettings>) {
  settings.set(({ values }) => ({ values: { ...values, ...patch } }));
  persist();
  if (patch.theme !== undefined) applyTheme(patch.theme);
  if ("hideAi" in patch) applyHideAi(Boolean(patch.hideAi));
  if ("deleteLogsOnExit" in patch) applyDeleteLogs();
}

/** The backend does the deleting, as the app closes (logs.rs). */
function applyDeleteLogs() {
  invoke("set_delete_logs_on_exit", { on: settings.get().values.deleteLogsOnExit }).catch((error) =>
    console.error("set_delete_logs_on_exit:", error),
  );
}

export function saveUnitPreference(unitType: keyof UnitPreferences, unit: string) {
  const unitPreferences = { ...settings.get().values.unitPreferences, [unitType]: unit };
  updateSettings({ unitPreferences });
  emit("set-unit-preferences", unitPreferences);
}

// Hides everything AI: code explanations on the Trouble Codes screen, their
// settings, and the Agent (MCP) screen (see body.no-ai in dtcs.css).
function applyHideAi(hidden: boolean) {
  document.body.classList.toggle("no-ai", hidden);
  // An MCP server left running would have no screen to stop it from.
  if (hidden) emit("mcp-stop");
}

/** Applies what must take effect when the app starts. */
export function applyStartupSettings() {
  applyTheme(settings.get().values.theme);
  if (settings.get().values.hideAi) applyHideAi(true);
  applyDeleteLogs();
}
