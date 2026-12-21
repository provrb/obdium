const { listen, emit } = window.__TAURI__.event;
import {
  appendTerminalOutput,
  addNotification,
  clearObdView,
} from "./features.js";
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

  // update any graphs that might be using this
  emit("update-graphs", {
    name: event.payload.name,
    value: event.payload.value,
    unit: event.payload.unit,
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

// The USB adapter can stay connected while the car stops answering
// (ignition off). Show that instead of claiming a working connection.
function showVehicleState(payload, notify) {
  const status = document.getElementById("connection-details");
  const port = (payload.serialPort || "").toUpperCase();

  if (payload.vehicleResponding === false) {
    connectionLabel.textContent = "ELM327 CONNECTED · VEHICLE NOT RESPONDING";
    status.textContent =
      "ADAPTER CONNECTED THROUGH " +
      port +
      ", BUT THE VEHICLE IS NOT RESPONDING. IS THE IGNITION ON?";
    connectionIcon.src = "/assets/icons/connected.png";
    connectionIcon.classList.add("vehicle-quiet");
    if (notify) addNotification("VEHICLE NOT RESPONDING", payload.message);
  } else {
    connectionLabel.textContent = "ELM327 CONNECTED VIA " + port;
    status.textContent = "CONNECTED THROUGH SERIAL PORT " + port;
    connectionIcon.src = "/assets/icons/connected.png";
    connectionIcon.classList.remove("vehicle-quiet");
    if (notify) addNotification("VEHICLE RESPONDING", payload.message);
  }
}

let connectionEpoch = 0;

listen("connection-status", async (event) => {
  const protocolDropdown = document.getElementById("protocol-menu");
  const protocolSelected = document.getElementById("protocol-selected");
  const status = document.getElementById("connection-details");

  if (event.payload.connected) {
    if (window.disconnectPending) return;
    if (window.connected) {
      // Already connected: this is the vehicle starting or stopping to answer.
      showVehicleState(event.payload, true);
      return;
    }

    const epoch = ++connectionEpoch;
    const serialPort = event.payload.serialPort;
    const baudRate = event.payload.baudRate;
    const protocol = event.payload.protocol;

    showVehicleState(event.payload, false);
    window.connected = true;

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

    const stillCurrent = () => window.connected && !window.disconnectPending && epoch === connectionEpoch;
    await new Promise((r) => setTimeout(r, serialPort === "DEMO MODE" ? 15000 : 7000));
    if (!stillCurrent()) return;
    emit("get-pids");
    await new Promise((r) => setTimeout(r, 2000));
    if (!stillCurrent()) return;
    emit("get-readiness-tests");
  } else {
    ++connectionEpoch;
    window.disconnectPending = false;
    if (!window.connected) {
      // A connect attempt failed. Say why, and let the user try again
      // (CONNECT is disabled while an attempt is in progress).
      connectButton.disabled = false;
      if (event.payload.message) {
        status.textContent = event.payload.message.toUpperCase();
        addNotification("COULD NOT CONNECT", event.payload.message);
      }
      return;
    }

    connectionLabel.textContent = "ELM327 NOT CONNECTED";
    status.textContent = "NO CONNECTION ESTABLISHED";
    connectionIcon.src = "/assets/icons/not-connected.png";
    connectionIcon.classList.remove("vehicle-quiet");
    window.connected = false;
    clearObdView();

    // Clear vehicle identification and any decoded VIN details on disconnect.
    document.querySelector(".car-model").textContent = "UNAVAILABLE";
    document.querySelector(".vin").textContent = "VIN: ?????????????????";
    document.getElementById("vin-container").innerHTML = "";
    document.getElementById("vin-export").disabled = true;
    document.querySelector(".vin-input").value = "";

    recordResponses.disabled = true;
    replayResponses.disabled = true;
    connectButton.disabled = false;
    disconnectButton.disabled = true;

    addNotification("DISCONNECTED FROM ELM", event.payload.message);

    if (demoStatus.style.display !== "none") demoStatus.style.display = "none";
  }
});


// update-dtcs is handled by dtcs.js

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

  // Every port the computer has is listed, and every one says where it
  // stands: still being checked, answered as an ELM327 (these come first and
  // bring their baud rate with them), or gave no reply. A port that gave no
  // reply can still be picked, with the baud rate chosen by hand.
  const { ports, scanning, checked } = event.payload;

  for (const port of ports) {
    const portOption = document.createElement("li");
    portOption.textContent = port.name;
    portOption.dataset.value = port.name;
    if (scanning) portOption.classList.add("port-checking");
    else if (port.isElm) portOption.classList.add("port-elm");
    else if (checked) portOption.classList.add("port-no-reply");
    serialPortMenu.appendChild(portOption);

    portOption.addEventListener("click", () => {
      if (port.isElm) {
        setBaudRate(port.baudRate);
      } else {
        useDefaultBaudRateIfUnset();
      }
    });
  }

  // Last entry: a port the computer does not list, such as a virtual port
  // or a symlink. It looks like any other entry until it is clicked, then
  // becomes a field to type the name into.
  const otherOption = document.createElement("li");
  otherOption.className = "port-other";

  const otherLabel = document.createElement("span");
  otherLabel.textContent = "OTHER PORT";

  const otherInput = document.createElement("input");
  otherInput.type = "text";
  otherInput.placeholder = "PORT NAME";
  otherInput.spellcheck = false;
  otherInput.autocomplete = "off";

  otherOption.append(otherLabel, otherInput);
  serialPortMenu.appendChild(otherOption);

  const stopTyping = () => {
    otherInput.value = "";
    otherOption.classList.remove("typing");
  };

  // The menu treats a click on any entry as a pick, so keep this one to
  // itself and start typing instead.
  otherOption.addEventListener("click", (clickEvent) => {
    clickEvent.stopPropagation();
    otherOption.classList.add("typing");
    otherInput.focus();
  });

  otherInput.addEventListener("keydown", (keyEvent) => {
    if (keyEvent.key === "Escape") {
      stopTyping();
      return;
    }
    if (keyEvent.key !== "Enter") return;

    const port = otherInput.value.trim();
    if (!port) return;

    serialPortSelected.textContent = port;
    serialPortSelected.dataset.value = port;
    serialPortMenu.style.display = "none";
    useDefaultBaudRateIfUnset();
    stopTyping();
  });

  // Clicking away without typing anything puts the entry back as it was.
  otherInput.addEventListener("blur", () => {
    if (otherInput.value.trim() === "") stopTyping();
  });

  // The first list arrives straight away and a second one follows once
  // every port has been checked, so keep spinning until then.
  if (!scanning) {
    const refreshButton = document.getElementById("refresh-serial-ports");
    refreshButton.querySelector("svg").classList.remove("spinning");
  }
});

// Demo mode shows a baud rate of 0. When moving to a real port whose speed
// is not known, start from the most common ELM327 speed.
function useDefaultBaudRateIfUnset() {
  if (baudRateSelected.textContent.trim() === "0") setBaudRate(38400);
}

function setBaudRate(baudRate) {
  baudRateSelected.textContent = baudRate;
  baudRateSelected.dataset.value = baudRate;
}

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