import { connectElm } from "./features.js";
const { emit } = window.__TAURI__.event;

const defaultUserSettings = {
      saveDtcs: false,
      autoCheckCodes: false,
      scanAllModules: false,
      autoConnect: false,
      autoRecord: true,
      engineDisplacement: 2.0,
      hideNotifications: false,
      connectionConfig: {
        protocol: 0,
        baudRate: "0",
        serialPort: "0",
      },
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

function importSettings() {
  let settings = JSON.parse(localStorage.getItem("userSettings"));
  if (!settings)
    settings = defaultUserSettings 

  if (!settings.connectionConfig) {
    settings.connectionConfig = window.connectionConfig;
  }

  // read from connectionConfig
  // if empty, we cannot connect
  if (settings.autoConnect && !window.connected && settings.connectionConfig) {
    connectElm(
      settings.connectionConfig.baudRate,
      settings.connectionConfig.serialPort,
      0,
    );
  }

  window.hideVin = settings.showPartialVin;
  window.deleteLogsOnExit = settings.deleteLogsOnExit;
  window.autoCheckCodes = settings.autoCheckCodes;
  window.scanAllModules = Boolean(settings.scanAllModules);
  window.autoSaveCodes = settings.saveDtcs;
  const displacement = settings.engineDisplacement ?? 2.0;
  document.getElementById("engine-displacement").value = displacement;
  emit("set-engine-displacement", displacement);
  const autoRecord = settings.autoRecord ?? true;
  document.getElementById("auto-record").checked = autoRecord;
  emit("set-auto-record", autoRecord);
  window.unitPreferences = settings.unitPreferences;
  window.hideNotifications = settings.hideNotifications;

  // show buttons depending on which are toggled
  document.getElementById("save-dtcs").checked = settings.saveDtcs;
  document.getElementById("auto-check-codes").checked = settings.autoCheckCodes;
  document.getElementById("scan-all-modules").checked = Boolean(settings.scanAllModules);
  document.getElementById("hide-notifications").checked = settings.hideNotifications;
  document.getElementById("auto-connect").checked = settings.autoConnect;
  document.getElementById("hide-vin").checked = settings.showPartialVin;
  document.getElementById("del-logs").checked = settings.deleteLogsOnExit;
  document.getElementById("hide-ai").checked = Boolean(settings.hideAi);
  if (settings.hideAi) applyHideAi(true);

  updateUnitConversionDropdowns();
}

// Hides everything AI: code explanations on the Trouble Codes screen, their
// settings, and the Agent (MCP) screen. The screens listen for "ai-hidden".
function applyHideAi(hidden) {
  window.hideAi = hidden;
  document.body.classList.toggle("no-ai", hidden);
  // An MCP server left running would have no screen to stop it from.
  if (hidden) emit("mcp-stop");
  window.dispatchEvent(new CustomEvent("ai-hidden", { detail: hidden }));
}

export function saveConnectionConfig() {
  let settings = JSON.parse(localStorage.getItem("userSettings"));
  if (!settings) {
    return;
  }

  if (window.connectionConfig) {
    settings.connectionConfig = window.connectionConfig;
    localStorage.setItem("userSettings", JSON.stringify(settings));
  }
}

export async function saveUnitPreference(unitType, unit) {
  if (!unitType || !window.unitPreferences[unitType]) return;
  window.unitPreferences[unitType] = unit;
  emit("set-unit-preferences", window.unitPreferences);

  // save setting
  let settings = JSON.parse(localStorage.getItem("userSettings"));
  if (!settings) settings = defaultUserSettings;

  settings.unitPreferences = window.unitPreferences;
  localStorage.setItem("userSettings", JSON.stringify(settings));

  updateUnitConversionDropdowns();
}

export async function updateUnitConversionDropdowns() {
  // update unit conversion dropdowns
  for (const [unitTypeKey, unitValue] of Object.entries(
    window.unitPreferences,
  )) {
    document.querySelectorAll("#unit-preference").forEach((dropdown) => {
      if (dropdown.getAttribute("data-target") == unitTypeKey) {
        const ul =
          dropdown.nextElementSibling &&
          dropdown.nextElementSibling.classList.contains("dropdown-menu")
            ? dropdown.nextElementSibling
            : null;
        if (ul) {
          ul.querySelectorAll("li").forEach((li) => {
            if (li.getAttribute("data-value") === unitValue) {
              dropdown.textContent = li.textContent;
            }
          });
        }
      }
    });
  }
}

async function settingChange(event) {
  // get existing settings
  let settings = JSON.parse(localStorage.getItem("userSettings"));
  if (!settings) settings = defaultUserSettings;

  // settings to save to localStorage
  // save dtcs
  // auto check for codes
  // auto connect startup
  // show partial vin
  // delete logs on exit
  const tId = event.target.id;
  const checked = event.target.checked;

  switch (tId) {
    case "engine-displacement": {
      const litres = Number.parseFloat(event.target.value);
      if (!(litres >= 0.5 && litres <= 10)) return;
      settings.engineDisplacement = litres;
      emit("set-engine-displacement", litres);
      break;
    }
    case "save-dtcs":
      settings.saveDtcs = checked;
      break;
    case "auto-check-codes":
      settings.autoCheckCodes = checked;
      break;
    case "scan-all-modules":
      // UDS service 19 scan of every module; CAN vehicles only.
      settings.scanAllModules = checked;
      window.scanAllModules = checked;
      break;
    case "auto-record":
      settings.autoRecord = event.target.checked;
      emit("set-auto-record", settings.autoRecord);
      break;
    case "auto-connect":
      // save connection config
      settings.autoConnect = checked;
      if (window.connectionConfig) {
        settings.connectionConfig = window.connectionConfig;
      }
      break;
    case "hide-vin":
      settings.showPartialVin = checked;
      break;
    case "del-logs":
      settings.deleteLogsOnExit = checked;
      break;
    case "hide-ai":
      settings.hideAi = checked;
      applyHideAi(checked);
      break;
    // the rest will have the frontend send an event
    // record response
    // replay response
    case "record-responses":
      // uncheck replay requests
      document.getElementById("replay-responses").checked = false;
      await new Promise((r) => setTimeout(r, 2000));
      emit("settings-changed", { tId: "replay-responses", checked: false });
      emit("settings-changed", { tId, checked, data: window.logFilePath });
      break;
    case "replay-responses":
      // uncheck record requests
      document.getElementById("record-responses").checked = false;
      await new Promise((r) => setTimeout(r, 2000));
      emit("settings-changed", { tId: "record-responses", checked: false });
      emit("settings-changed", { tId, checked });
      break;
    case "hide-notifications":
      settings.hideNotifications = checked;
      window.hideNotifications = settings.hideNotifications;
      break;
  }

  localStorage.setItem("userSettings", JSON.stringify(settings));
}

window.addEventListener("DOMContentLoaded", async () => {
  // sleep
  await new Promise((r) => setTimeout(r, 500));

  importSettings();

  document
    .getElementById("record-responses")
    .addEventListener("change", settingChange);
  document
    .getElementById("replay-responses")
    .addEventListener("change", settingChange);
  document
    .getElementById("hide-notifications")
    .addEventListener("change", settingChange);
  document
    .getElementById("save-dtcs")
    .addEventListener("change", settingChange);
  document
    .getElementById("auto-check-codes")
    .addEventListener("change", settingChange);
  document
    .getElementById("scan-all-modules")
    .addEventListener("change", settingChange);
  document
    .getElementById("auto-connect")
    .addEventListener("change", settingChange);
  document
    .getElementById("auto-record")
    .addEventListener("change", settingChange);
  document
    .getElementById("engine-displacement")
    .addEventListener("change", settingChange);
  document.getElementById("hide-vin").addEventListener("change", settingChange);
  document.getElementById("del-logs").addEventListener("change", settingChange);
  document.getElementById("hide-ai").addEventListener("change", settingChange);
});
