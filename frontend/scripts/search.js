// The search box in the app's header. It searches whichever screen is
// open: its placeholder says what it will search, and it hides itself on
// screens that have nothing to search.
//
// A screen makes itself searchable with registerSearch(). The dashboard,
// trouble code and VIN screens are simple enough to be handled here.

const container = document.getElementById("search-container");
const input = document.getElementById("search");
const countLabel = document.getElementById("search-count");
const clearButton = document.getElementById("search-clear");

// Searchable screens by their id (the sidebar buttons' data-screen):
// { placeholder, apply(query) -> number of matches }
const screens = new Map();

// The app opens on the dashboard.
let activeScreen = "dashboard";

function query() {
  return input.value.trim().toUpperCase();
}

/**
 * Makes a screen searchable from the header.
 *
 * `apply` is called with the upper-cased search text (empty to show
 * everything) and returns how many items match.
 */
export function registerSearch(screen, { placeholder, apply }) {
  screens.set(screen, { placeholder, apply });
  if (screen === activeScreen) showScreen();
}

/** The current search text if `screen` is the one being searched, else "". */
export function searchQuery(screen) {
  return screen === activeScreen ? query() : "";
}

/** Runs the search again, for a screen whose contents just changed. */
export function rerunSearch(screen) {
  if (screen === activeScreen) run();
}

function run() {
  const search = screens.get(activeScreen);
  if (!search) return;

  const text = query();
  const matches = search.apply(text);

  container.classList.toggle("has-text", input.value !== "");
  if (text === "" || typeof matches !== "number") {
    countLabel.textContent = "";
  } else if (matches === 0) {
    countLabel.textContent = "No matches";
  } else {
    countLabel.textContent = `${matches} ${matches === 1 ? "Match" : "Matches"}`;
  }
}

function showScreen() {
  const search = screens.get(activeScreen);
  container.classList.toggle("unavailable", !search);
  input.disabled = !search;
  input.placeholder = search ? search.placeholder : "";
  run();
}

function clear() {
  input.value = "";
  run();
}

// Changing screens starts a fresh search: the old screen is shown in full
// again and the box takes on the new screen's purpose.
for (const button of document.querySelectorAll(".sidebar-button")) {
  button.addEventListener("click", () => {
    if (button.dataset.screen === activeScreen) return;

    clear();
    activeScreen = button.dataset.screen;
    showScreen();
  });
}

input.addEventListener("input", run);

clearButton.addEventListener("click", () => {
  clear();
  input.focus();
});

document.addEventListener("keydown", (event) => {
  const typing = ["INPUT", "TEXTAREA"].includes(document.activeElement?.tagName);

  // Ctrl+F (or Cmd+F), or "/" when not already typing, jumps to the search.
  const findShortcut = (event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "f";
  if ((findShortcut || (event.key === "/" && !typing)) && !input.disabled) {
    event.preventDefault();
    input.focus();
    input.select();
    return;
  }

  if (event.key === "Escape" && document.activeElement === input) {
    clear();
    input.blur();
  }
});

// ------------------------------------------------- screens handled in here

// Shows the elements whose text contains the query and returns how many.
function filterElements(elements, text, textOf) {
  let matches = 0;
  for (const element of elements) {
    const match = textOf(element).toUpperCase().includes(text);
    element.style.display = match ? "" : "none";
    if (match) matches++;
  }
  return matches;
}

const dashboard = document.getElementById("dashboard-cards");

registerSearch("dashboard", {
  placeholder: "Search readings",
  apply: (text) =>
    filterElements(
      dashboard.querySelectorAll(".card"),
      text,
      (card) => card.querySelector("h3")?.textContent ?? "",
    ),
});

// Readings keep arriving while a search is active; keep new cards filtered.
new MutationObserver((changes) => {
  if (activeScreen !== "dashboard" || query() === "") return;
  if (changes.some((change) => change.addedNodes.length > 0)) run();
}).observe(dashboard, { childList: true, subtree: true });

registerSearch("view-dtcs", {
  placeholder: "Search trouble codes",
  apply: (text) =>
    filterElements(
      document.querySelectorAll("#dtc-list .dtc-row"),
      text,
      (row) => row.textContent,
    ),
});

registerSearch("vin", {
  placeholder: "Search vehicle details",
  apply: (text) =>
    filterElements(
      document.querySelectorAll("#vin-container .card"),
      text,
      (card) => card.textContent,
    ),
});

showScreen();
