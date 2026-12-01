const { emit, listen } = window.__TAURI__.event;
const { save } = window.__TAURI__.dialog;
const { writeFile } = window.__TAURI__.fs;
const invoke = window.__TAURI__.invoke;
import { saveConnectionConfig } from "./settings.js";

const connectButton = document.getElementById("btn-connect");
const disconnectButton = document.getElementById("btn-disconnect");
const dtcList = document.getElementById("dtc-list");
const dtcHeader = document.getElementById("dtc-header");
const freezeFrameBar = document.getElementById("freeze-frame-status");
const obdGrid = document.getElementById("dashboard-cards");
const terminalOutput = document.getElementById("terminal-output");

export function clearDtcs() {
  addNotification(
    "TROUBLE CODES",
    "Cleared all pending diagnostic trouble codes.",
  );

  if (dtcList.innerHTML.trim() == "") {
    return;
  }

  // clear codes
  emit("clear-dtcs");
  dtcHeader.textContent = "DIAGNOSTIC TROUBLE CODES (0)";
  dtcList.innerHTML = ``;

  // get permanant codes
  // (codes that remain even after being cleared)
  emit("get-dtcs");
}

export async function exportDtcs(autoSave) {

  let totalJSON = [];
  let path = "./dtc_log.json";
  dtcList.childNodes.forEach((dtcRow) => {
    if (dtcRow.nodeType == 1) {
      const dtcJSON = {
        category: dtcRow.querySelector("#dtc-category").textContent.trim(),
        name: dtcRow.querySelector("#dtc-name").textContent.trim(),
        location: dtcRow.querySelector("#dtc-location").textContent.trim(),
        description: dtcRow
          .querySelector("#dtc-description")
          .textContent.trim(),
      };

      totalJSON.push(dtcJSON);
    }
  });

  if (!autoSave) {
    path = await save({
      title: "Save as JSON",
      defaultPath: "dtc_log.json",
      filters: [{ name: "JSON", extensions: ["json"] }],
    });

    if (!path) {
      return;
    }
  }

  await writeFile({ path, contents: JSON.stringify(totalJSON, null, 2) });
}

export async function connectElm(baudRate, serialPort, protocol) {
  if (window.connected) {
    return;
  }

  const status = document.getElementById("connection-details");

  connectButton.disabled = true;
  emit("connect-elm", {
    serialPort: serialPort,
    baudRate: parseInt(baudRate),
    protocol: parseInt(protocol),
  });
}

export async function disconnectElm() {
  connectButton.disabled = true;
  emit("disconnect-elm");
}

export function freezeFrameDisclaimer(show) {
  freezeFrameBar.style.display = show ? "flex" : "none";
}

export function clearObdView() {
  obdGrid.innerHTML = "";
}

export function appendTerminalOutput(msg) {
  const now = new Date();
  const timeStr =
    now.toLocaleTimeString("en-US", { hour12: false }) +
    ":" +
    now.getMilliseconds().toString().padStart(3, "0");
  terminalOutput.innerText += `${timeStr} ${msg}\n`;
  terminalOutput.scrollTop = terminalOutput.scrollHeight;
}

export function removeNotification(el) {
  el.style.transition = "opacity 0.2s";
  el.style.opacity = "0";
  setTimeout(() => el.remove(), 200);
}

export function addNotification(title, desc) {
  console.log("created notification", title, desc);
  if (window.hideNotifications) return; 

  const container = document.getElementById("notification-container");

  const notification = document.createElement("div");
  notification.className = "notification";
  notification.innerHTML = `
    <div class="notification-hint">NOTIFICATION</div>
    <button class="notification-close">
      <svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none"
        stroke="currentColor" stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round">
        <path d="M18 6 6 18" />
        <path d="m6 6 12 12" />
      </svg>
    </button>
    <div class="notification-title"></div>
    <div class="notification-desc"></div>
    <div class="notification-progress"></div>
  `;
  // Set as text, not HTML: messages can contain adapter output.
  notification.querySelector(".notification-title").textContent = title;
  const descEl = notification.querySelector(".notification-desc");
  descEl.textContent = desc;
  descEl.title = desc;

  notification
    .querySelector(".notification-close")
    .addEventListener("click", function () {
      removeNotification(notification);
    });

  container.appendChild(notification);

  // if there are more than 3 notifications present
  // remove the bottom one
  if (container.children.length > 3) {
    removeNotification(container.children[0]);
  }

  setTimeout(() => removeNotification(notification), 6000);
}

export function btnHoldToActivate(
  button,
  fillElement,
  onActivate,
  options = {},
) {
  const { holdTime = 1000, fillTransition = "width 0.3s" } = options;

  let interval;
  let progress = 0;
  let isActive = false;

  function resetButtonFill() {
    clearInterval(interval);
    fillElement.style.transition = fillTransition;
    fillElement.style.width = "0%";
    progress = 0;
    isActive = false;
  }

  button.addEventListener("mousedown", () => {
    progress = 0;
    isActive = true;
    fillElement.style.transition = "none";
    fillElement.style.width = "0%";
    const step = 100 / (holdTime / 10);

    interval = setInterval(() => {
      if (!isActive) return;
      progress += step;
      fillElement.style.width = Math.min(progress, 100) + "%";
      if (progress >= 100) {
        clearInterval(interval);
        resetButtonFill();
        onActivate();
      }
    }, 10);
  });

  button.addEventListener("mouseup", resetButtonFill);
  button.addEventListener("mouseleave", resetButtonFill);
}
