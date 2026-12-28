// The Records screen: drives saved automatically while connected.

const { invoke } = window.__TAURI__.core;
const { save } = window.__TAURI__.dialog;
const { writeFile } = window.__TAURI__.fs;
import { addNotification } from "./features.js";

const list = document.getElementById("drive-list");

function element(tag, className, text) {
  const node = document.createElement(tag);
  if (className) node.className = className;
  if (text !== undefined) node.textContent = text;
  return node;
}

function duration(seconds) {
  const minutes = Math.floor(seconds / 60);
  return minutes > 0 ? `${minutes} min ${seconds % 60} s` : `${seconds} s`;
}

async function exportDrive(drive) {
  try {
    const csv = await invoke("drive_csv", { id: drive.id });
    const path = await save({
      title: "Save drive as CSV",
      defaultPath: drive.id,
      filters: [{ name: "CSV", extensions: ["csv"] }],
    });
    if (!path) return;
    await writeFile(path, new TextEncoder().encode(csv));
    addNotification("Drive exported", drive.id);
  } catch (error) {
    addNotification("Could not export the drive", String(error));
  }
}

function row(drive) {
  const item = element("li", "drive");
  const facts = [duration(drive.seconds)];
  if (drive.distance_km !== null) facts.push(`${drive.distance_km} km`);
  if (drive.fuel_l !== null) facts.push(`about ${drive.fuel_l} L of fuel`);

  const text = element("div", "drive-text");
  text.append(
    element("h3", "", new Date(drive.started_ms).toLocaleString()),
    element("p", "", facts.join(", ")),
  );

  const share = element("button", "btn", "Export");
  share.addEventListener("click", () => exportDrive(drive));

  // Deleting takes a second tap, so a slip does not lose a drive.
  const remove = element("button", "btn", "Delete");
  remove.addEventListener("click", async () => {
    if (!remove.classList.contains("confirm")) {
      remove.classList.add("confirm");
      remove.textContent = "Tap again";
      setTimeout(() => {
        remove.classList.remove("confirm");
        remove.textContent = "Delete";
      }, 3000);
      return;
    }
    await invoke("delete_drive", { id: drive.id });
    show();
  });

  item.append(text, share, remove);
  return item;
}

async function show() {
  const drives = await invoke("list_drives");
  list.replaceChildren(...drives.map(row));
}

document
  .querySelector('.sidebar-button[data-screen="records"]')
  .addEventListener("click", show);
