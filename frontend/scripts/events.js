const { listen, emit } = window.__TAURI__.event;
import {
  exportDtcs,
  addGraphDropdownOption,
  appendTerminalOutput,
  addNotification,
  listenExpandPID,
  stopGraphTracking,
  resumeGraphTracking,
} from "./features.js";
import { runConnectionQueries } from "./connection-lifecycle.mjs";
import { replaceReadinessSnapshot, readinessLabels } from "./readiness-state.mjs";
import {
  saveConnectionConfig,
  updateUnitConversionDropdowns,
} from "./settings.js";

const connectionLabel = document.getElementById("connection-label");
const connectionIcon = document.getElementById("connection-icon");
const replayResponses = document.getElementById("replay-responses");
const recordResponses = document.getElementById("record-responses");
const connectButton = document.getElementById("btn-connect");
const disconnectButton = document.getElementById("btn-disconnect");
const demoStatus = document.getElementById("demo-status");

listen("update-card", (event) => {
  const cards = document.querySelectorAll(".card");
  const exists = Array.from(cards).some((card) => {
    return card.textContent.includes(event.payload.name);
  });

  if (window.obdViewPaused) return;

  // update any graphs that might be using this
  emit("update-graphs", {
    name: event.payload.name,
    value: event.payload.value,
    unit: event.payload.unit,
  });

  // create card if it doesnt exist
  if (!exists) {
    const container = document.querySelector(".grid");
    if (!container) return;

    // create the card
    // has a header, value, and then unit
    const card = document.createElement("div");
    const h3 = document.createElement("h3");
    const valueDiv = document.createElement("div");
    const unitSpan = document.createElement("span");

    card.className = "card";
    valueDiv.className = "value";
    unitSpan.className = "unit";

    h3.textContent = event.payload.name;
    unitSpan.textContent =
      event.payload.unit.toLowerCase() === "no data" ? "" : event.payload.unit;

    // if the unit is no data meaning that scalar has 'no data'
    // (see backend docs), then display 'N/A' for value
    const valueText =
      event.payload.unit.toLowerCase() === "no data"
        ? "N/A"
        : event.payload.value.toString();

    // add value and unit to one div to align horizontally
    valueDiv.appendChild(document.createTextNode(valueText + " "));
    valueDiv.appendChild(unitSpan);

    // append elements to card
    card.appendChild(h3);
    card.appendChild(valueDiv);

    container.appendChild(card);

    return;
  }

  cards.forEach((card) => {
    // Don't update card data.
    if (card.classList.contains("dimmed")) {
      return;
    }

    const h3 = card.querySelector("h3");
    if (!h3) return;

    const title = h3.textContent?.toLowerCase();
    if (title == event.payload.name.toLowerCase()) {
      const valueElem = card.querySelector(".value");

      if (valueElem) {
        const textNode = Array.from(valueElem.childNodes).find(
          (node) => node.nodeType === Node.TEXT_NODE,
        );

        if (textNode) {
          textNode.textContent =
            event.payload.unit.toLowerCase() === "no data"
              ? "N/A "
              : event.payload.value.toString() + " ";

          const unitElem = valueElem.querySelector(".unit");
          unitElem.textContent =
            event.payload.unit.toLowerCase() === "no data"
              ? ""
              : event.payload.unit;
        }
      }
    }
  });

});

listen("vehicle-details", (event) => {
  const vin = document.querySelector(".vin");
  const makeModel = document.querySelector(".car-model");

  if (!hideVin) {
    vin.textContent = "VIN: " + event.payload.vin.toUpperCase();
  } else {
    vin.textContent =
      "VIN: " + event.payload.vin.toUpperCase().slice(0, 6) + "*".repeat(12);
  }

  makeModel.textContent = (
    event.payload.make +
    " " +
    event.payload.model
  ).toUpperCase();
});

let connectionGeneration = 0;
let lastPidCatalogSignature = null;

function clearPidCatalog() {
  lastPidCatalogSignature = null;
  const list = document.getElementById("pid-list");
  // Preserve custom PID editor rows; only remove catalog-owned entries.
  for (const row of list.querySelectorAll("[data-obd-catalog]")) {
    row.remove();
  }
  document.getElementById("pid-list-header").textContent = "VIEW PIDS (UNAVAILABLE)";
}

listen("connection-status", async (event) => {
  const protocolDropdown = document.getElementById("protocol-menu");
  const protocolSelected = document.getElementById("protocol-selected");
  const status = document.getElementById("connection-details");

  if (event.payload.connected) {
    if (window.connected) return;

    const serialPort = event.payload.serialPort;
    const baudRate = event.payload.baudRate;
    const protocol = event.payload.protocol;

    connectionLabel.textContent =
      "ELM327 CONNECTED VIA " + serialPort.toUpperCase();
    status.textContent =
      "CONNECTED THROUGH SERIAL PORT " + serialPort.toUpperCase();
    connectionIcon.src = "/assets/icons/connected.png";
    window.connected = true;
    replaceReadinessSnapshot([]);
    document.getElementById("readiness-tests-list").replaceChildren();
    clearPidCatalog();
    const generation = ++connectionGeneration;
    resumeGraphTracking();

    // Features only accessible in real mode
    if (serialPort !== "DEMO MODE") {
      recordResponses.disabled = false;
      replayResponses.disabled = false;
    } else
      // show demo mode status
      demoStatus.style.display = "flex";

    connectButton.disabled = true;
    disconnectButton.disabled = false;

    document.getElementById("baud-rate-selected").textContent = baudRate;
    document.getElementById("serial-port-selected").textContent = serialPort;
    protocolSelected.dataset.value = protocol;
    protocolSelected.textContent = protocolDropdown.querySelector(
      `li[data-value="${protocol}"]`,
    ).textContent;

    window.connectionConfig = {
      serialPort: serialPort,
      baudRate: baudRate,
      protocol: parseInt(protocol),
    };

    addNotification("CONNECTED VIA ELM", event.payload.message);

    saveConnectionConfig();

    if (window.autoCheckCodes) {
      emit("get-dtcs");
    }

    if (window.unitPreferences) {
      emit("set-unit-preferences", window.unitPreferences);
      updateUnitConversionDropdowns();
    }

    const isCurrent = () => window.connected && connectionGeneration === generation;
    try {
      await runConnectionQueries({
        isCurrent,
        delay: (ms) => new Promise((resolve) => setTimeout(resolve, ms)),
        emit,
        firstDelay: serialPort === "DEMO MODE" ? 15000 : 7000,
      });
    } catch (error) {
      if (isCurrent()) {
        addNotification("DIAGNOSTIC REQUEST FAILED", "Could not initialize diagnostic readings.");
        console.error("Connection initialization query failed", error);
      }
    }
  } else {
    const wasConnected = window.connected;

    connectionLabel.textContent = "ELM327 NOT CONNECTED";
    status.textContent = "NO CONNECTION ESTABLISHED";
    connectionIcon.src = "/assets/icons/not-connected.png";
    window.connected = false;
    replaceReadinessSnapshot([]);
    document.getElementById("readiness-tests-list").replaceChildren();
    clearPidCatalog();
    connectionGeneration++;
    stopGraphTracking();
    recordResponses.disabled = true;
    replayResponses.disabled = true;
    connectButton.disabled = false;
    disconnectButton.disabled = true;

    addNotification(
      wasConnected ? "DISCONNECTED FROM ELM" : "CONNECTION NOT ESTABLISHED",
      event.payload.message,
    );

    if (demoStatus.style.display !== "none") demoStatus.style.display = "none";
  }
});

listen("update-pids", (event) => {
  if (!window.connected) return;
  const pids = event?.payload;
  if (!Array.isArray(pids) || pids.length > 256 || !pids.every((entry) =>
    entry && typeof entry.supported === "boolean" &&
    entry.mode === "01" && typeof entry.pid === "string" &&
    /^[0-9a-fA-F]{2}$/.test(entry.pid) &&
    ["pidName", "unit", "formula"].every((key) => typeof entry[key] === "string")
  )) {
    clearPidCatalog();
    return;
  }
  if (pids.length === 0) {
    clearPidCatalog();
    return;
  }

  // Completion and explicit refresh may publish the same catalog.
  // Compare the validated display fields, not just the number of rows.
  const signature = JSON.stringify(pids.map(({ mode, pid, supported, pidName, unit, formula }) =>
    [mode, pid, supported, pidName, unit, formula]
  ));
  if (signature === lastPidCatalogSignature) return;
  clearPidCatalog();
  const pidList = document.getElementById("pid-list");
  for (const pidInfo of pids) {
    const pidGroup = document.createElement("div");
    pidGroup.className = "pid-group";
    pidGroup.dataset.obdCatalog = "";
    pidGroup.innerHTML = `
        <div class="pid-container">
            <div class="info-row">
            <button class="arrow-icon"><img src="/assets/icons/arrow-icon.png"></button>
            <span class="name"></span>
            </div>
            <div class="pid-details" style="display: none; height: 0;">
            <div class="pid-data-columns">
                <div class="pid-column">
                <div class="pid-label">MODE</div>
                <div class="pid-value"></div>
                </div>
                <div class="pid-column">
                <div class="pid-label">PID</div>
                <div class="pid-value"></div>
                </div>
                <div class="pid-column">
                <div class="pid-label">COMMAND</div>
                <div class="pid-value"></div>
                </div>
                <div class="pid-column">
                <div class="pid-label">EQUATION</div>
                <div class="pid-value"></div>
                </div>
                <div class="pid-column">
                <div class="pid-label">UNIT</div>
                <div class="pid-value"></div>
                </div>
            </div>
            <button class="pid-button" id="remove-pid">REMOVE</button>
            </div>
        </div>
        `;

    if (!pidInfo.supported) {
      pidGroup.querySelector(".pid-container").style.opacity = "0.15";
    }
    pidGroup.querySelector(".name").textContent =
      (pidInfo.supported ? "[SUPPORTED]" : "[UNSUPPORTED]") + "  " + pidInfo.pidName.toUpperCase();
    const values = pidGroup.querySelectorAll(".pid-value");
    ["$" + pidInfo.mode, pidInfo.pid, pidInfo.mode + pidInfo.pid,
      pidInfo.formula || "??", pidInfo.unit.toUpperCase() || "??"]
      .forEach((value, index) => { values[index].textContent = value; });
    pidList.appendChild(pidGroup);

    listenExpandPID(pidGroup);

    addGraphDropdownOption(
      pidInfo.pid,
      pidInfo.pidName,
      pidInfo.unit,
      pidInfo.formula,
    );
  }

  document.getElementById("pid-list-header").textContent = "VIEW PIDS (" + pids.length + ")";
  lastPidCatalogSignature = signature;
  addNotification("PID INDEX", "Updated list of supported parameter ID's.");
});

const dtcList = document.getElementById("dtc-list");
const dtcHeader = document.getElementById("dtc-header");

listen("update-dtcs", (event) => {
  const dtcs = event.payload;
  if (!dtcs) {
    dtcHeader.textContent = "DIAGNOSTIC TROUBLE CODES (0)";
    return;
  }

  dtcHeader.textContent = "DIAGNOSTIC TROUBLE CODES (" + dtcs.length + ")";

  // clear dtc list
  dtcList.innerHTML = ``;

  for (const troubleCode of dtcs) {
    const description = troubleCode.permanant
      ? troubleCode.description + " [PERMANANT CODE]"
      : troubleCode.description + " [PENDING CODE]";

    let dtcRow = document.createElement("div");
    dtcRow.className = "info-row";
    dtcRow.style = "height: 60px; position: relative;";
    dtcRow.innerHTML = `
          <div class="category" id="dtc-category" style="font-size: 40px; font-weight: 900; margin-left: 6px; min-width: 70px; text-align: center; display: inline-block;">
              ${troubleCode.category}
          </div>
          <div class="name" style="display: inline-block; vertical-align: top;">
              <span class="name" id="dtc-name" style="font-size: 25px; font-weight: 700;">${troubleCode.name}</span>
              <div class="name" id="dtc-location" style="color: #BDBDBD; font-size: 15px; margin-top: -5px; font-weight: 600;">
              ${troubleCode.location}
              </div>
          </div>
          
          <svg xmlns="http://www.w3.org/2000/svg" width="40" height="30" viewBox="0 0 24 24" fill="none"
              stroke="currentColor" stroke-width="3" stroke-linecap="round" stroke-linejoin="round"
              style="margin-left: 190px; position: absolute; top: 50%; transform: translateY(-50%);">
              <path d="M5 12h14" />
              <path d="m12 5 7 7-7 7" />
          </svg>
          
          <div class="name" id="dtc-description"
              style="position: absolute; color: #BDBDBD; left: 240px; top: 0; bottom: 0; max-width: 600px; overflow-wrap: break-word; display: flex; align-items: center; height: 100%;">
              ${description}
          </div>
          `;

    dtcList.appendChild(dtcRow);
  }

  if (window.autoSaveCodes) {
    exportDtcs(true);
  }
});

const serialPortMenu = document.getElementById("serial-port-dropdown-menu");
const serialPortSelected = document.getElementById("serial-port-selected");
const baudRateSelected = document.getElementById("baud-rate-selected");

listen("update-serial-ports", (event) => {
  serialPortMenu.innerHTML = "";

  const demoModePortOption = document.createElement("li"); 
  demoModePortOption.textContent = "DEMO MODE";
  demoModePortOption.dataset.value = "DEMO MODE";
  serialPortMenu.appendChild(demoModePortOption);

  demoModePortOption.addEventListener("click", () => {
    baudRateSelected.textContent = "0";
  })

  if (!event.payload) {
    return;
  }
  
  console.log("received serial ports:", event);

  for (const [port, baudRate] of event.payload) {
    // append serial port connect option
    const portOption = document.createElement("li");
    portOption.textContent = port;
    portOption.dataset.value = port;
    serialPortMenu.appendChild(portOption);

    portOption.addEventListener("click", () => {
      baudRateSelected.textContent = baudRate;
    });
  }

  const refreshButton = document.getElementById("refresh-serial-ports");
  const refreshIcon = refreshButton.querySelector("svg");

  refreshIcon.classList.remove("spinning");
});

const readinessTests = document.getElementById("readiness-tests-list");
listen("update-readiness-tests", (event) => {
  if (!window.connected) return;
  const tests = replaceReadinessSnapshot(event?.payload);
  readinessTests.replaceChildren();

  for (const test of tests) {
    const testRow = document.createElement("div");
    testRow.className = "info-row";
    testRow.style.justifyContent = "space-between";
    // Keep markup constant; diagnostic text is untrusted data.
    testRow.innerHTML = `
      <div class="name" id="test-name" style="flex: 2; font-weight: 700; color: #f7f3ff;"></div>
      <div class="name" id="test-availability" style="flex: 1; font-size: 0.97rem; font-weight: 500; text-transform: uppercase; color: #d4dadf;"></div>
      <div class="name" id="test-completeness" style="flex: 1; font-size: 0.97rem; font-weight: 500; text-transform: uppercase; color: #d4dadf;"></div>
    `;
    const labels = readinessLabels(test);
    testRow.querySelector("#test-name").textContent = "TEST: " + test.name;
    testRow.querySelector("#test-availability").textContent = labels.availability;
    testRow.querySelector("#test-completeness").textContent = labels.completeness;
    readinessTests.appendChild(testRow);
  }

  addNotification("READINESS TESTS", tests.length
    ? "Updated I/M readiness test information."
    : "Readiness information is unavailable.");
});

listen("update-command-output", (event) => {
  appendTerminalOutput(event.payload);
});

const exportButton = document.getElementById("vin-export");

// show vehicle info if no error
listen("decode-vin-result", (event) => {
  const data = event.payload;
  addNotification("VIN DECODING", data.error_msg);

  const container = document.getElementById("vin-container");
  if (!container) {
    return;
  }

  container.innerHTML = "";

  // show all fields
  for (const [key, value] of Object.entries(event.payload)) {
    if (key === "error_msg" || value == "N/A" || value == "-1") continue;

    const name = key.replaceAll("_", " ").toUpperCase();

    const card = document.createElement("div");
    const h3 = document.createElement("h3");
    const valueDiv = document.createElement("div");

    card.className = "card";
    valueDiv.className = "value";

    h3.textContent = name;
    valueDiv.textContent = value.toUpperCase();
    valueDiv.style.fontSize = "1.3rem";
    valueDiv.style.wordBreak = "break-word";
    valueDiv.style.whiteSpace = "normal";
    valueDiv.style.maxWidth = "320px";

    // append elements to card
    card.appendChild(h3);
    card.appendChild(valueDiv);

    container.appendChild(card);
  }

  exportButton.disabled = false;
});

listen("display-notification", (event) => {
  const title = event.payload.title;
  const desc = event.payload.description;
  console.log(title, desc);
  
  addNotification(title, desc);
});